//! Checks that need more than the shape of the manifest.

mod cost;
mod english;
mod notation;
mod sounds;
mod spelling;
mod stress;
mod suffix;
mod values;

use std::collections::{BTreeMap, HashMap, HashSet};

use toml::Spanned;

use super::format::{Boundary, DataFile, Item, List, Manifest, Pass, PassKind, Rule, Scope, Words};
use super::{format, Sounds, Source, PACK_MANIFEST};
use crate::boundary::VOWEL_CLASS;
use crate::fold::lower;
use crate::LoadError;

const CONTEXT_MARKS: [char; 4] = ['!', '@', '^', '$'];
const SYMBOL_MARKS: [char; 3] = ['ˈ', 'ˌ', '#'];

struct Checker<'a, 's> {
    source: &'a Source<'s>,
    sounds: &'a Sounds<'a>,
    /// The symbols of the inventory that cannot be read.
    faulty: &'a [&'a str],
    classes: Option<&'a BTreeMap<String, List>>,
    sound_classes: Option<&'a BTreeMap<String, List>>,
    context_boundary: bool,
}

/// The first faults of each section, one for each part that stands alone, in
/// the order the sections are checked. `faulty` holds the symbols of the
/// inventory that cannot be read, see [`Checker::holds_faulty`].
pub(super) fn sections(
    source: &Source<'_>,
    manifest: &Manifest,
    sounds: &Sounds<'_>,
    faulty: &[&str],
) -> Vec<LoadError> {
    let boundary = manifest.boundary.as_ref();
    let checker = Checker {
        source,
        sounds,
        faulty,
        classes: manifest.classes.as_ref(),
        sound_classes: manifest.sound_classes.as_ref(),
        context_boundary: boundary.is_some_and(|b| b.context.is_some()),
    };
    [
        checker.declarations(manifest),
        checker.rule_sections(manifest),
        checker.readings(manifest),
    ]
    .concat()
}

impl Checker<'_, '_> {
    fn declarations(&self, manifest: &Manifest) -> Vec<LoadError> {
        // A notation is checked against the symbols, so its faults would follow.
        let readable = self.faulty.is_empty();
        let notations = readable.then(|| self.notations(manifest));
        let classes = self.classes.into_iter().flatten();
        let classes = classes.map(|(name, members)| self.class(name, members));
        let tokens = self.token_marks(manifest);
        let fold = std::iter::once_with(|| self.folding(manifest));
        let first = notations.into_iter().chain(fold).chain(classes);
        self.source.faults(first.chain([tokens]))
    }

    fn rule_sections(&self, manifest: &Manifest) -> Vec<LoadError> {
        [
            self.sound_class_members(),
            self.boundaries(manifest),
            self.passes(manifest),
            self.endings(manifest),
        ]
        .concat()
    }

    fn readings(&self, manifest: &Manifest) -> Vec<LoadError> {
        // These read the fold table and the marks, so a fault there would follow.
        let spelling = self.folding(manifest).is_ok();
        let spelling = spelling.then(|| self.spelling(manifest));
        let numbers = self.token_marks(manifest).is_ok();
        let numbers = numbers.then(|| self.numbers(manifest));
        let sections = spelling.into_iter().chain([self.acronym(manifest)]);
        let mut found = self.source.faults(sections.chain(numbers));
        found.extend(self.chain_examples(&manifest.examples));
        found.extend(self.data(&manifest.data));
        found
    }

    fn chain_examples(&self, examples: &[Spanned<format::Example>]) -> Vec<LoadError> {
        self.source.faults(examples.iter().map(|example| {
            self.filled(&example.get_ref().text, "text")?;
            self.filled(&example.get_ref().out, "out")
        }))
    }

    fn folding(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let Some(fold) = &manifest.fold else {
            return Ok(());
        };
        self.filled(&fold.alphabet, "alphabet")?;
        self.words(&fold.map, "map")?;
        self.map_keys(&fold.map)?;
        self.map_values(&fold.map)
    }

    fn token_marks(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let tokens = manifest.tokens.as_ref();
        tokens.map_or(Ok(()), |tokens| self.tokens(tokens))
    }

    fn map_keys(&self, map: &Words) -> Result<(), LoadError> {
        let mut seen = HashSet::new();
        map.iter().try_for_each(|(key, value)| {
            let read = lower(key);
            let fault = match read.chars().count() {
                1 if seen.insert(read) => return Ok(()),
                1 => "reads the same letter as another key",
                _ => "is not one letter",
            };
            let message = format!("`{key}` in `map` {fault}");
            Err(self.source.reject(value, message))
        })
    }

    fn map_values(&self, map: &Words) -> Result<(), LoadError> {
        map.values()
            .try_for_each(|value| self.short(value.get_ref(), value.span().start))
    }

    fn class(&self, name: &str, members: &List) -> Result<(), LoadError> {
        if members.get_ref().is_empty() {
            let message = format!("class `{name}` is empty");
            return Err(self.source.reject(members, message));
        }
        let mut members = members.get_ref().iter();
        members.try_for_each(|member| {
            if lower(member.get_ref()).chars().count() == 1 {
                return Ok(());
            }
            let message = format!("class `{name}` needs one letter in each member");
            Err(self.source.reject(member, message))
        })
    }

    fn boundaries(&self, manifest: &Manifest) -> Vec<LoadError> {
        let all = manifest.boundary.iter();
        let all = all.flat_map(|one| [&one.context, &one.stress]).flatten();
        self.source
            .faults(all.map(|boundary| self.suffixes(boundary)))
    }

    fn suffixes(&self, boundary: &Boundary) -> Result<(), LoadError> {
        boundary
            .suffixes
            .iter()
            .try_for_each(|suffix| self.filled(suffix, "suffix"))?;
        self.vowel_class(boundary)
    }

    fn vowel_class(&self, boundary: &Boundary) -> Result<(), LoadError> {
        let vowels = self.has_class(VOWEL_CLASS);
        let first = boundary.suffixes.first();
        if let Some(suffix) = first.filter(|_| boundary.min_vowels > 0 && !vowels) {
            let message = format!("`min_vowels` needs the class `{VOWEL_CLASS}`");
            return Err(self.source.reject(suffix, message));
        }
        Ok(())
    }

    fn has_class(&self, name: &str) -> bool {
        self.classes
            .is_some_and(|classes| classes.contains_key(name))
    }

    fn passes(&self, manifest: &Manifest) -> Vec<LoadError> {
        let order = std::iter::once_with(|| self.pass_order(&manifest.passes));
        let each = manifest.passes.iter();
        let each = each.flat_map(|pass| self.pass(manifest, pass));
        let found = self.source.faults(order).into_iter().chain(each);
        let found: Vec<_> = found.take(self.source.limit).collect();
        // The growth of a faulty rule is unknown.
        if found.is_empty() {
            return self.source.faults([self.sounds_growth(&manifest.passes)]);
        }
        found
    }

    fn pass(&self, manifest: &Manifest, pass: &Pass) -> Vec<LoadError> {
        let head = self.pass_scope(pass);
        let head = head.and_then(|()| self.pass_head(pass));
        let body = match pass.kind.get_ref() {
            PassKind::Letters => self.rules(&pass.rules),
            PassKind::Stress => self.source.faults([self.stress(manifest, pass)]),
            PassKind::Sounds => self.sound_rules(pass),
        };
        let head = self.source.faults([head]);
        head.into_iter().chain(body).collect()
    }

    /// The faults of a pass that are not in one of its rules.
    fn pass_head(&self, pass: &Pass) -> Result<(), LoadError> {
        let kind = pass.kind.get_ref();
        let no_rules = |message| Err(self.source.reject(&pass.kind, message));
        match kind {
            PassKind::Letters if pass.rules.is_empty() => no_rules("a letters pass has no rules"),
            PassKind::Letters => self.letters_keys(pass),
            PassKind::Stress => Ok(()),
            PassKind::Sounds => self.letters_keys(pass).and_then(|()| {
                if pass.rules.is_empty() {
                    no_rules("a sounds pass has no rules")
                } else {
                    Ok(())
                }
            }),
        }
    }

    /// One letters pass, then at most one stress pass, then any sounds passes.
    fn pass_order(&self, passes: &[Pass]) -> Result<(), LoadError> {
        let kinds = passes.iter().map(|pass| pass.kind.get_ref());
        let previous = std::iter::once(None).chain(kinds.map(Some));
        let mut faults = passes.iter().zip(previous).filter_map(|(pass, previous)| {
            let fault = order_fault(previous, pass.kind.get_ref())?;
            Some(self.source.reject(&pass.kind, fault))
        });
        faults.next().map_or(Ok(()), Err)?;
        self.clause_passes_last(passes)
    }

    fn rules(&self, rules: &[Spanned<Rule>]) -> Vec<LoadError> {
        let each = rules.iter();
        let each = each.map(|rule| self.rule(rule).map_err(|e| at_fault(e, rule)));
        let found = self.source.faults(each);
        self.or_over_budget(found, rules, "letter")
    }

    /// `found`, or the budget fault of rules that have no fault of their own.
    fn or_over_budget(
        &self,
        found: Vec<LoadError>,
        rules: &[Spanned<Rule>],
        unit: &str,
    ) -> Vec<LoadError> {
        if found.is_empty() {
            return self.source.faults([self.context_budget(rules, unit)]);
        }
        found
    }

    /// Charges each repeated condition once. The rules whose match starts with
    /// one character share one budget. The error calls that character a `unit`,
    /// such as `letter`.
    fn context_budget(&self, rules: &[Spanned<Rule>], unit: &str) -> Result<(), LoadError> {
        let mut seen = HashSet::new();
        let mut spent = HashMap::new();
        let mut distinct = rules
            .iter()
            .filter(|rule| seen.insert(rule.get_ref().condition()));
        distinct.try_for_each(|rule| self.charge(rule, &mut spent, unit))
    }

    fn charge(
        &self,
        rule: &Spanned<Rule>,
        spent: &mut HashMap<Option<char>, usize>,
        unit: &str,
    ) -> Result<(), LoadError> {
        let first = lower(rule.get_ref().pattern.get_ref()).chars().next();
        let total = spent.entry(first).or_default();
        *total += cost::context(rule.get_ref());
        if *total <= Self::CONTEXT_COST {
            return Ok(());
        }
        let limit = Self::CONTEXT_COST;
        let message = format!("context cost of one first {unit} is over {limit}");
        Err(at_fault(self.source.reject(rule, message), rule))
    }

    const CONTEXT_COST: usize = 4096;
    const CONTEXT_ITEMS: usize = 8;
    const ALTERNATIVES: usize = 32;
    const LITERAL_CHARS: usize = 16;
    const RULE_PHONEMES: usize = 16;

    fn rule(&self, spanned: &Spanned<Rule>) -> Result<(), LoadError> {
        let rule = spanned.get_ref();
        self.filled(&rule.pattern, "match")?;
        self.short(rule.pattern.get_ref(), rule.pattern.span().start)?;
        self.context(&rule.left, "^")?;
        self.context(&rule.right, "$")?;
        self.scope(rule)?;
        self.rule_sounds(&rule.sounds)?;
        if rule.examples.is_empty() {
            return Err(self.source.reject(spanned, "rule has no examples"));
        }
        let mut examples = rule.examples.iter();
        examples.try_for_each(|example| self.example(rule, example))
    }

    fn scope(&self, rule: &Rule) -> Result<(), LoadError> {
        let Some(scope) = &rule.scope else {
            return Ok(());
        };
        let fault = match scope.get_ref() {
            Scope::Context if rule.right.is_empty() => "`scope` needs a right context",
            Scope::Context if !self.context_boundary => "`scope` needs [boundary.context]",
            Scope::Context => return Ok(()),
        };
        Err(self.source.reject(scope, fault))
    }

    fn example(&self, rule: &Rule, example: &List) -> Result<(), LoadError> {
        let [word, out] = example.get_ref().as_slice() else {
            let message = "an example is a word and its output";
            return Err(self.source.reject(example, message));
        };
        self.filled(word, "example word")?;
        if out.get_ref().is_empty() && !rule.sounds.get_ref().is_empty() {
            let message = "empty example output in a rule that is not silent";
            return Err(self.source.reject(out, message));
        }
        self.example_output(out)
    }

    /// Checks each space-separated part of a rule example's output: a word
    /// list reading or a camel-case word has several parts. A part with a
    /// faulty symbol is left out, and so is the whole output when that symbol
    /// has a space.
    fn example_output(&self, out: &Spanned<String>) -> Result<(), LoadError> {
        let text = out.get_ref();
        let mut spaced = self.faulty.iter().filter(|symbol| symbol.contains(' '));
        if spaced.any(|symbol| holds(text, symbol)) {
            return Ok(());
        }
        let mut parts = text.split(' ').filter(|part| !self.holds_faulty(part));
        parts.try_for_each(|part| {
            let segmented = self.sounds.segment(part).map(drop);
            segmented.map_err(|e| self.source.reject(out, format!("bad sounds `{text}`: {e}")))
        })
    }

    fn context(&self, items: &[Spanned<Item>], anchor: &str) -> Result<(), LoadError> {
        self.items(items, |text, at| self.context_text(text, at, anchor))
    }

    fn items(
        &self,
        items: &[Spanned<Item>],
        text: impl Fn(&str, usize) -> Result<(), LoadError>,
    ) -> Result<(), LoadError> {
        self.context_size(items)?;
        items.iter().try_for_each(|item| self.item(item, &text))
    }

    fn context_size(&self, items: &[Spanned<Item>]) -> Result<(), LoadError> {
        items.get(Self::CONTEXT_ITEMS).map_or(Ok(()), |extra| {
            let limit = Self::CONTEXT_ITEMS;
            let message = format!("more than {limit} context items on one side");
            Err(self.source.reject(extra, message))
        })
    }

    fn item(
        &self,
        item: &Spanned<Item>,
        text: &impl Fn(&str, usize) -> Result<(), LoadError>,
    ) -> Result<(), LoadError> {
        match item.get_ref() {
            Item::One(one) => text(one, item.span().start),
            Item::Any(any) if any.is_empty() => {
                Err(self.source.reject(item, "no alternatives in the list"))
            }
            Item::Any(any) => {
                self.alternatives_size(any)?;
                any.iter()
                    .try_for_each(|one| text(one.get_ref(), one.span().start))
            }
        }
    }

    fn alternatives_size(&self, any: &[Spanned<String>]) -> Result<(), LoadError> {
        any.get(Self::ALTERNATIVES).map_or(Ok(()), |extra| {
            let limit = Self::ALTERNATIVES;
            let message = format!("more than {limit} alternatives in one item");
            Err(self.source.reject(extra, message))
        })
    }

    fn context_text(&self, text: &str, at: usize, anchor: &str) -> Result<(), LoadError> {
        if text.is_empty() {
            return Err(self.source.error(at, "empty context item"));
        }
        if text == anchor {
            return Ok(());
        }
        match text.strip_prefix('!').unwrap_or(text).strip_prefix('@') {
            Some(name) => self.known_class(name, at),
            None => self.literal(text, at),
        }
    }

    fn literal(&self, text: &str, at: usize) -> Result<(), LoadError> {
        if text.contains(CONTEXT_MARKS) {
            let message = format!("misplaced mark in context item `{text}`");
            return Err(self.source.error(at, message));
        }
        self.short(text, at)
    }

    fn short(&self, text: &str, at: usize) -> Result<(), LoadError> {
        if text.chars().count() <= Self::LITERAL_CHARS {
            return Ok(());
        }
        let limit = Self::LITERAL_CHARS;
        let message = format!("`{text}` is longer than {limit} characters");
        Err(self.source.error(at, message))
    }

    fn known_class(&self, name: &str, at: usize) -> Result<(), LoadError> {
        if self.has_class(name) {
            return Ok(());
        }
        Err(self.source.error(at, format!("unknown class `@{name}`")))
    }

    fn data(&self, data: &[DataFile]) -> Vec<LoadError> {
        let mut seen = HashSet::new();
        self.source.faults(data.iter().map(|entry| {
            self.filled(&entry.licence, "licence")?;
            self.filled(&entry.source, "source")?;
            self.data_file(&entry.file, &mut seen)
        }))
    }

    fn data_file<'d>(
        &self,
        file: &'d Spanned<String>,
        seen: &mut HashSet<&'d str>,
    ) -> Result<(), LoadError> {
        self.filled(file, "file")?;
        let name = file.get_ref().as_str();
        let repeat = || (!seen.insert(name)).then_some("is listed twice");
        path_fault(name).or_else(repeat).map_or(Ok(()), |fault| {
            Err(self.source.reject(file, format!("`{name}` {fault}")))
        })
    }

    fn words(&self, words: &Words, key: &str) -> Result<(), LoadError> {
        words.iter().try_for_each(|(name, word)| {
            if name.trim().is_empty() {
                let message = format!("empty name in `{key}`");
                return Err(self.source.reject(word, message));
            }
            self.spoken_text(word, key)
        })
    }

    fn filled(&self, value: &Spanned<String>, key: &str) -> Result<(), LoadError> {
        if value.get_ref().trim().is_empty() {
            return Err(self.source.reject(value, format!("`{key}` is empty")));
        }
        Ok(())
    }

    fn rule_sounds(&self, value: &Spanned<String>) -> Result<(), LoadError> {
        let limit = Self::RULE_PHONEMES;
        if self.phonemes(value)?.is_none_or(|count| count <= limit) {
            return Ok(());
        }
        let message = format!("more than {limit} phonemes in `sounds`");
        Err(self.source.reject(value, message))
    }

    fn ipa(&self, value: &Spanned<String>) -> Result<(), LoadError> {
        self.phonemes(value).map(drop)
    }

    /// Whether `text` holds a symbol that cannot be read, see [`holds`].
    fn holds_faulty(&self, text: &str) -> bool {
        self.faulty.iter().any(|symbol| holds(text, symbol))
    }

    /// How many phonemes `value` holds, or `None` when it holds a symbol that
    /// cannot be read.
    fn phonemes(&self, value: &Spanned<String>) -> Result<Option<usize>, LoadError> {
        let ipa = value.get_ref();
        if self.holds_faulty(ipa) {
            return Ok(None);
        }
        let segmented = self.sounds.segment(ipa);
        segmented.map(|phonemes| Some(phonemes.len())).map_err(|e| {
            self.source
                .reject(value, format!("bad sounds `{ipa}`: {e}"))
        })
    }
}

/// Whether `text` holds `symbol`. A symbol of marks alone counts only when it
/// is the whole text, and an empty one never counts.
fn holds(text: &str, symbol: &str) -> bool {
    match symbol.trim_matches(SYMBOL_MARKS) {
        "" => !symbol.is_empty() && text == symbol,
        _ => text.contains(symbol),
    }
}

fn at_fault(error: LoadError, rule: &Spanned<Rule>) -> LoadError {
    error.in_rule(rule.get_ref().pattern.get_ref())
}

/// Why a pass of `kind` cannot follow a pass of `previous`, or start the list
/// when `previous` is `None`.
fn order_fault(previous: Option<&PassKind>, kind: &PassKind) -> Option<&'static str> {
    match (previous, kind) {
        (None, PassKind::Letters) => None,
        (None, PassKind::Stress) => Some("a stress pass follows the letters pass"),
        (None, PassKind::Sounds) => Some("a sounds pass follows the letters pass"),
        (Some(_), PassKind::Letters) => Some("a pack has one letters pass"),
        (Some(PassKind::Letters), PassKind::Stress) | (Some(_), PassKind::Sounds) => None,
        (Some(PassKind::Stress), PassKind::Stress) => Some("a pack has one stress pass"),
        (Some(PassKind::Sounds), PassKind::Stress) => {
            Some("a stress pass comes before any sounds pass")
        }
    }
}

/// Why a `[[data]]` path does not name another file of the pack. It must not
/// be absolute, have a `.`, `..` or empty part, or hold a `:`.
fn path_fault(path: &str) -> Option<&'static str> {
    if path == PACK_MANIFEST {
        return Some("is the manifest");
    }
    path.split(['/', '\\'])
        // On Windows a `:` names a drive or a file stream.
        .any(|part| matches!(part, "" | "." | "..") || part.contains(':'))
        .then_some("is not a plain path inside the pack")
}
