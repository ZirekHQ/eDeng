use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use crate::fold::{lower, Classes};
use crate::load::format;
use crate::load::Sounds;
use crate::trace::Origin;
use crate::Phoneme;

/// Index of a rule in its pass.
pub(crate) type RuleId = usize;

/// One rule that fired.
#[derive(Debug)]
pub(crate) struct Applied {
    pub phonemes: Vec<Phoneme>,
    pub rule: RuleId,
    /// Bytes of the word the rule read.
    pub at: Range<usize>,
}

/// A `letters` pass, compiled. Rules are indexed by their first letter,
/// longest match first and then in file order.
#[derive(Debug)]
pub(crate) struct LettersPass {
    rules: Vec<Rule>,
    by_first: HashMap<char, Vec<usize>>,
    pub(crate) origin: Origin,
}

#[derive(Debug)]
struct Rule {
    pattern: String,
    left: Vec<Item>,
    right: Vec<Item>,
    scoped: bool,
    phonemes: Vec<Phoneme>,
}

/// Alternatives.
pub(crate) type Item = Vec<Atom>;

#[derive(Debug)]
pub(crate) enum Atom {
    Literal(String),
    In(Arc<HashSet<char>>),
    NotIn(Arc<HashSet<char>>),
    Edge,
}

impl LettersPass {
    pub(crate) fn new(
        pass: &format::Pass,
        classes: &Classes,
        sounds: &Sounds<'_>,
        origin: Origin,
    ) -> Self {
        let rules = Self::compiled(pass, classes, sounds);
        let by_first = index(&pass.rules, &rules);
        Self {
            rules,
            by_first,
            origin,
        }
    }

    fn compiled(pass: &format::Pass, classes: &Classes, sounds: &Sounds<'_>) -> Vec<Rule> {
        let specs = pass.rules.iter();
        let rules = specs.map(|rule| Rule::new(rule.get_ref(), classes, sounds));
        rules.collect()
    }

    /// The first rule that holds at byte `at`.
    fn matching(&self, word: &str, at: usize, context_end: usize) -> Option<Applied> {
        let first = word.get(at..)?.chars().next()?;
        let mut ids = self.by_first.get(&first)?.iter();
        ids.find_map(|&id| {
            crate::steps::add(1);
            let rule = self.rules.get(id)?;
            let end = rule.end(word, at, context_end)?;
            Some(Applied {
                phonemes: rule.phonemes.clone(),
                rule: id,
                at: at..end,
            })
        })
    }
}

fn index(specs: &[toml::Spanned<format::Rule>], rules: &[Rule]) -> HashMap<char, Vec<usize>> {
    let mut by_first: HashMap<char, Vec<usize>> = HashMap::new();
    let mut longest = can_fire(specs, rules);
    longest.sort_by_key(|(_, rule)| std::cmp::Reverse(rule.pattern.len()));
    for (id, rule) in longest {
        if let Some(first) = rule.pattern.chars().next() {
            by_first.entry(first).or_default().push(id);
        }
    }
    by_first
}

/// Each rule that no earlier rule with the same condition hides.
fn can_fire<'r>(
    specs: &[toml::Spanned<format::Rule>],
    rules: &'r [Rule],
) -> Vec<(usize, &'r Rule)> {
    let mut seen = HashSet::new();
    let first = specs
        .iter()
        .map(|spec| seen.insert(spec.get_ref().condition()));
    let numbered = rules.iter().enumerate().zip(first);
    numbered
        .filter_map(|(rule, first)| first.then_some(rule))
        .collect()
}

impl Rule {
    fn new(spec: &format::Rule, classes: &Classes, sounds: &Sounds<'_>) -> Self {
        Self {
            pattern: lower(spec.pattern.get_ref()),
            left: items(&spec.left, classes),
            right: items(&spec.right, classes),
            scoped: spec.scope.is_some(),
            phonemes: sounds.segment(spec.sounds.get_ref()).unwrap_or_default(),
        }
    }

    /// Where the match ends, if the rule holds at byte `at`.
    fn end(&self, word: &str, at: usize, context_end: usize) -> Option<usize> {
        if !word.get(at..)?.starts_with(&self.pattern) {
            return None;
        }
        let end = at + self.pattern.len();
        let limit = if self.scoped && at < context_end {
            context_end
        } else {
            word.len()
        };
        let before = word.get(..at)?;
        let after = word.get(end..limit)?;
        let left = ends_with(before, &self.left);
        (left && walk(after, &self.right, Atom::after)).then_some(end)
    }
}

pub(crate) fn items(context: &[toml::Spanned<format::Item>], classes: &Classes) -> Vec<Item> {
    let items = context.iter().map(|i| item(i.get_ref(), classes));
    items.collect()
}

/// Whether `text` ends as `left` says, the items in text order.
pub(crate) fn ends_with(text: &str, left: &[Item]) -> bool {
    walk(text, left.iter().rev(), Atom::before)
}

fn item(spec: &format::Item, classes: &Classes) -> Item {
    match spec {
        format::Item::One(text) => vec![atom(text, classes)],
        format::Item::Any(any) => any.iter().map(|t| atom(t.get_ref(), classes)).collect(),
    }
}

fn atom(text: &str, classes: &Classes) -> Atom {
    if matches!(text, "^" | "$") {
        Atom::Edge
    } else if let Some(name) = text.strip_prefix("!@") {
        Atom::NotIn(classes.members(name))
    } else if let Some(name) = text.strip_prefix('@') {
        Atom::In(classes.members(name))
    } else {
        Atom::Literal(lower(text))
    }
}

type Take<'t> = fn(&Atom, &'t str) -> Option<&'t str>;

/// Whether the items read `text` one after another.
fn walk<'t, 'i>(text: &'t str, items: impl IntoIterator<Item = &'i Item>, take: Take<'t>) -> bool {
    let rests = items.into_iter();
    let rests = rests.fold(vec![text], |rests, item| step(&rests, item, take));
    !rests.is_empty()
}

/// What is left after any alternative of `item`, one for each length.
fn step<'t>(rests: &[&'t str], item: &Item, take: Take<'t>) -> Vec<&'t str> {
    let next = |&rest: &&'t str| item.iter().filter_map(move |atom| take(atom, rest));
    let mut rests: Vec<&str> = rests.iter().flat_map(next).collect();
    rests.sort_unstable_by_key(|rest| rest.len());
    rests.dedup_by_key(|rest| rest.len());
    rests
}

impl Atom {
    /// What is left of `text` after the atom reads its start.
    fn after<'t>(&self, text: &'t str) -> Option<&'t str> {
        let mut rest = text.chars();
        match self {
            Self::Literal(literal) => text.strip_prefix(literal.as_str()),
            Self::In(set) => set.contains(&rest.next()?).then_some(rest.as_str()),
            Self::NotIn(set) => (!set.contains(&rest.next()?)).then_some(rest.as_str()),
            Self::Edge => text.is_empty().then_some(text),
        }
    }

    /// What is left of `text` after the atom reads its end.
    fn before<'t>(&self, text: &'t str) -> Option<&'t str> {
        let mut rest = text.chars();
        match self {
            Self::Literal(literal) => text.strip_suffix(literal.as_str()),
            Self::In(set) => set.contains(&rest.next_back()?).then_some(rest.as_str()),
            Self::NotIn(set) => (!set.contains(&rest.next_back()?)).then_some(rest.as_str()),
            Self::Edge => text.is_empty().then_some(text),
        }
    }
}

/// The sounds of the rules that fired, in order.
pub(crate) fn joined(applied: Vec<Applied>) -> Vec<Phoneme> {
    applied.into_iter().flat_map(|one| one.phonemes).collect()
}

/// Reads `word` from left to right. A scoped rule that starts before byte
/// `context_end` sees right context up to it only. A letter without a rule is
/// silent.
pub(crate) fn apply_letters(word: &str, pass: &LettersPass, context_end: usize) -> Vec<Applied> {
    let mut applied = Vec::new();
    let mut at = 0;
    while let Some(c) = word.get(at..).and_then(|rest| rest.chars().next()) {
        match pass.matching(word, at, context_end) {
            Some(one) => {
                at = one.at.end;
                applied.push(one);
            }
            None => at += c.len_utf8(),
        }
    }
    applied
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use edeng_testkit::check_linear;

    use super::*;
    use crate::{Input, LoadError, Phonemizer};

    const PACK: &str = r#"
schema = 1
min_engine = "0.1.0"
language = "toy"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"
pass = [{ type = "letters", rule = [
  { match = "t", sounds = "t", examples = [["t", "t"]] },
  { match = "t", left = ["^"], right = ["$"], sounds = "d", examples = [["t", "d"]] },
  { match = "th", sounds = "s", examples = [["th", "s"]] },
  { match = "a", right = ["!@V", "e", "$"], sounds = "e", examples = [["ate", "e"]] },
  { match = "a", sounds = "a", examples = [["a", "a"]] },
  { match = "e", right = ["$"], sounds = "", examples = [["ate", ""]] },
  { match = "k", right = [["o", "xy", "x"], "y"], scope = "context", sounds = "s", examples = [["kxyy", "s"]] },
  { match = "k", sounds = "k", examples = [["k", "k"]] },
  { match = "o", sounds = "o", examples = [["o", "o"]] },
  { match = "y", sounds = "i", examples = [["y", "i"]] },
] }]

[inventory]
vowels = ["a", "e", "i", "o"]
consonants = ["t", "d", "s", "k"]

[classes]
V = ["a", "e", "o"]

[boundary.context]
suffixes = ["kxy", "y"]
min_vowels = 1
repeat = true

[tokens]
joiners = "-'"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = ["..."]
dashes = "–—"
brackets = "()\""
minus = "−"
hyphen_minus = "-"
minus_after = "("
lowercase_continues = true
camel_split = true
"#;

    fn toy() -> Result<Phonemizer, LoadError> {
        Phonemizer::from_toml_named("language.toml", PACK)
    }

    fn read(engine: &Phonemizer, text: &str) -> String {
        let out = engine.phonemize(&Input::text(text));
        out.sentences.iter().map(crate::Sentence::text).collect()
    }

    #[test]
    fn the_longest_match_wins_then_file_order() -> Result<(), LoadError> {
        let engine = toy()?;
        assert_eq!(read(&engine, "th ta t"), "s ta t.");
        Ok(())
    }

    #[test]
    fn contexts_read_classes_anchors_and_alternatives() -> Result<(), LoadError> {
        let engine = toy()?;
        assert_eq!(read(&engine, "ate aoe kxyyo koy"), "et ao siio koi.");
        Ok(())
    }

    #[test]
    fn a_scoped_match_past_the_stem_end_does_not_fire() -> Result<(), LoadError> {
        let rule = r#"{ match = "kk", right = ["$"], scope = "context", sounds = "t", examples = [["kk", "t"]] },
  { match = "k", sounds"#;
        let pack = PACK.replacen(r#"{ match = "k", sounds"#, rule, 1);
        let engine = Phonemizer::from_toml_named("language.toml", &pack)?;
        assert_eq!(read(&engine, "akk"), read(&toy()?, "at"));
        assert_eq!(read(&engine, "akkxy"), read(&toy()?, "akkxy"));
        Ok(())
    }

    #[test]
    fn a_scoped_right_context_stops_at_the_stem_end() -> Result<(), LoadError> {
        let engine = toy()?;
        assert_eq!(read(&engine, "koy kay"), "koi kai.");
        assert_eq!(read(&engine, "ky kxy"), "ki si.");
        assert_eq!(read(&engine, "okxy"), "osi.");
        assert_eq!(read(&engine, "aky aoy"), "aki aoi.");
        Ok(())
    }

    #[test]
    fn a_letter_without_a_rule_is_silent_and_blocks_a_context() -> Result<(), LoadError> {
        let engine = toy()?;
        assert_eq!(read(&engine, "k'oy tb-t kx'y"), "koi tt ki.");
        Ok(())
    }

    #[test]
    fn each_match_reports_its_rule_and_bytes() -> Result<(), LoadError> {
        let engine = toy()?;
        let Some(pass) = engine.letters() else {
            return Ok(());
        };
        let found = apply_letters("tha", pass, 3);
        let found: Vec<_> = found.iter().map(|a| (a.rule, a.at.clone())).collect();
        assert_eq!(found, [(2, 0..2), (4, 2..3)]);
        Ok(())
    }

    #[test]
    fn a_rule_that_can_never_fire_is_not_indexed() -> Result<(), LoadError> {
        let first = r#"{ match = "t", sounds = "t", examples = [["t", "t"]] },"#;
        let again = r#"{ match = "t", sounds = "d", examples = [["t", "d"]] },"#;
        let pack = PACK.replace(first, &format!("{first}\n  {again}"));
        let engine = Phonemizer::from_toml_named("language.toml", &pack)?;
        let indexed = engine
            .letters()
            .and_then(|pass| pass.by_first.get(&'t').map(Vec::len));
        assert_eq!(indexed, Some(3));
        assert_eq!(read(&engine, "t"), "t.");
        Ok(())
    }

    #[test]
    fn a_long_word_is_read_in_linear_time() -> Result<(), Box<dyn Error>> {
        let engine = toy()?;
        for unit in ["y", "a", "k", "th", "a\u{ad}", "a?", "a\u{301}"] {
            let input = |size| Input::text(unit.repeat(size));
            check_linear(16_000, input, |input| engine.phonemize(input))
                .map_err(|error| format!("{unit:?}: {error}"))?;
        }
        Ok(())
    }
}
