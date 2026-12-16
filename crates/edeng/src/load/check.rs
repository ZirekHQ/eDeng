//! Checks that need more than the shape of the manifest.

mod cost;
mod english;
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

struct Checker<'a, 's> {
    source: &'a Source<'s>,
    sounds: &'a Sounds<'a>,
    classes: Option<&'a BTreeMap<String, List>>,
    context_boundary: bool,
}

pub(super) fn sections(
    source: &Source<'_>,
    manifest: &Manifest,
    sounds: &Sounds<'_>,
) -> Result<(), LoadError> {
    let boundary = manifest.boundary.as_ref();
    Checker {
        source,
        sounds,
        classes: manifest.classes.as_ref(),
        context_boundary: boundary.is_some_and(|b| b.context.is_some()),
    }
    .manifest(manifest)
}

impl Checker<'_, '_> {
    fn manifest(&self, manifest: &Manifest) -> Result<(), LoadError> {
        self.letters(manifest)?;
        self.boundaries(manifest)?;
        self.passes(manifest)?;
        self.endings(manifest)?;
        self.spelling(manifest)?;
        self.acronym(manifest)?;
        self.numbers(manifest)?;
        self.chain_examples(&manifest.examples)?;
        self.data(&manifest.data)
    }

    fn chain_examples(&self, examples: &[Spanned<format::Example>]) -> Result<(), LoadError> {
        examples.iter().try_for_each(|example| {
            self.filled(&example.get_ref().text, "text")?;
            self.filled(&example.get_ref().out, "out")
        })
    }

    fn letters(&self, manifest: &Manifest) -> Result<(), LoadError> {
        if let Some(fold) = &manifest.fold {
            self.filled(&fold.alphabet, "alphabet")?;
            self.words(&fold.map, "map")?;
            self.map_keys(&fold.map)?;
            self.map_values(&fold.map)?;
        }
        let mut classes = self.classes.into_iter().flatten();
        classes.try_for_each(|(name, members)| self.class(name, members))?;
        manifest
            .tokens
            .as_ref()
            .map_or(Ok(()), |tokens| self.tokens(tokens))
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

    fn boundaries(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let Some(boundaries) = &manifest.boundary else {
            return Ok(());
        };
        [&boundaries.context, &boundaries.stress]
            .into_iter()
            .flatten()
            .try_for_each(|boundary| self.suffixes(boundary))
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

    fn passes(&self, manifest: &Manifest) -> Result<(), LoadError> {
        self.pass_order(&manifest.passes)?;
        let mut passes = manifest.passes.iter();
        passes.try_for_each(|pass| self.pass(manifest, pass))
    }

    fn pass(&self, manifest: &Manifest, pass: &Pass) -> Result<(), LoadError> {
        match pass.kind.get_ref() {
            PassKind::Letters if pass.rules.is_empty() => Err(self
                .source
                .reject(&pass.kind, "a letters pass has no rules")),
            PassKind::Letters => {
                self.letters_keys(pass)?;
                self.rules(&pass.rules)
            }
            PassKind::Stress => self.stress(manifest, pass),
        }
    }

    /// One letters pass, then at most one stress pass.
    fn pass_order(&self, passes: &[Pass]) -> Result<(), LoadError> {
        let wanted = [PassKind::Letters, PassKind::Stress];
        let misplaced = passes
            .iter()
            .enumerate()
            .find(|(at, pass)| wanted.get(*at) != Some(pass.kind.get_ref()));
        let Some((at, pass)) = misplaced else {
            return Ok(());
        };
        let message = order_fault(at, pass.kind.get_ref());
        Err(self.source.reject(&pass.kind, message))
    }

    fn rules(&self, rules: &[Spanned<Rule>]) -> Result<(), LoadError> {
        rules.iter().try_for_each(|rule| self.rule(rule))?;
        self.context_budget(rules)
    }

    /// Charges each repeated condition once. The rules of a first letter share
    /// one budget.
    fn context_budget(&self, rules: &[Spanned<Rule>]) -> Result<(), LoadError> {
        let mut seen = HashSet::new();
        let mut spent = HashMap::new();
        let mut distinct = rules
            .iter()
            .filter(|rule| seen.insert(rule.get_ref().condition()));
        distinct.try_for_each(|rule| self.charge(rule, &mut spent))
    }

    fn charge(
        &self,
        rule: &Spanned<Rule>,
        spent: &mut HashMap<Option<char>, usize>,
    ) -> Result<(), LoadError> {
        let first = lower(rule.get_ref().pattern.get_ref()).chars().next();
        let total = spent.entry(first).or_default();
        *total += cost::context(rule.get_ref());
        if *total <= Self::CONTEXT_COST {
            return Ok(());
        }
        let limit = Self::CONTEXT_COST;
        let message = format!("context cost of one first letter is over {limit}");
        Err(self.source.reject(rule, message))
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
        self.ipa(out)
    }

    fn context(&self, items: &[Spanned<Item>], anchor: &str) -> Result<(), LoadError> {
        if let Some(extra) = items.get(Self::CONTEXT_ITEMS) {
            let limit = Self::CONTEXT_ITEMS;
            let message = format!("more than {limit} context items on one side");
            return Err(self.source.reject(extra, message));
        }
        items.iter().try_for_each(|item| self.item(item, anchor))
    }

    fn item(&self, item: &Spanned<Item>, anchor: &str) -> Result<(), LoadError> {
        match item.get_ref() {
            Item::One(text) => self.context_text(text, item.span().start, anchor),
            Item::Any(any) if any.is_empty() => {
                Err(self.source.reject(item, "no alternatives in the list"))
            }
            Item::Any(any) => self.alternatives(any, anchor),
        }
    }

    fn alternatives(&self, any: &[Spanned<String>], anchor: &str) -> Result<(), LoadError> {
        if let Some(extra) = any.get(Self::ALTERNATIVES) {
            let limit = Self::ALTERNATIVES;
            let message = format!("more than {limit} alternatives in one item");
            return Err(self.source.reject(extra, message));
        }
        any.iter()
            .try_for_each(|text| self.context_text(text.get_ref(), text.span().start, anchor))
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

    fn data(&self, data: &[DataFile]) -> Result<(), LoadError> {
        let mut seen = HashSet::new();
        data.iter().try_for_each(|entry| {
            self.filled(&entry.licence, "licence")?;
            self.filled(&entry.source, "source")?;
            self.data_file(&entry.file, &mut seen)
        })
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
        if self.phonemes(value)? <= limit {
            return Ok(());
        }
        let message = format!("more than {limit} phonemes in `sounds`");
        Err(self.source.reject(value, message))
    }

    fn ipa(&self, value: &Spanned<String>) -> Result<(), LoadError> {
        self.phonemes(value).map(drop)
    }

    /// How many phonemes `value` holds.
    fn phonemes(&self, value: &Spanned<String>) -> Result<usize, LoadError> {
        let ipa = value.get_ref();
        let segmented = self.sounds.segment(ipa);
        segmented.map(|phonemes| phonemes.len()).map_err(|e| {
            self.source
                .reject(value, format!("bad sounds `{ipa}`: {e}"))
        })
    }
}

/// Why the pass at index `at` is out of place.
fn order_fault(at: usize, kind: &PassKind) -> &'static str {
    match (at, kind) {
        (0, _) => "a stress pass follows the letters pass",
        (_, PassKind::Letters) => "a pack has one letters pass",
        (_, PassKind::Stress) => "a pack has one stress pass",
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
