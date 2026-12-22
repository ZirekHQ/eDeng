use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::load::format::{self, List};
use crate::load::Sounds;
use crate::Phoneme;

/// The sets of the `[sound_classes]` section, built once and shared.
#[derive(Debug, Default)]
pub(crate) struct SoundClasses(HashMap<String, Arc<HashSet<String>>>);

impl SoundClasses {
    pub(crate) fn new(classes: Option<&BTreeMap<String, List>>) -> Self {
        let sets = classes.into_iter().flatten();
        let symbols = |list: &List| list.get_ref().iter().map(|s| s.get_ref().clone()).collect();
        Self(
            sets.map(|(name, list)| (name.clone(), Arc::new(symbols(list))))
                .collect(),
        )
    }

    /// The symbols of the class `name`. An unknown class has none.
    fn members(&self, name: &str) -> Arc<HashSet<String>> {
        self.0.get(name).cloned().unwrap_or_default()
    }
}

/// A `sounds` pass, compiled. Rules are indexed by their first symbol,
/// longest match first and then in file order.
#[derive(Debug)]
pub(crate) struct SoundPass {
    rules: Vec<Rule>,
    by_first: HashMap<String, Vec<usize>>,
}

#[derive(Debug)]
struct Rule {
    pattern: Vec<String>,
    left: Vec<Item>,
    right: Vec<Item>,
    sounds: Vec<Phoneme>,
    /// For each written sound, the matched sound whose stress it takes.
    stress_from: Vec<Option<usize>>,
}

/// Alternatives.
type Item = Vec<Atom>;

#[derive(Debug)]
enum Atom {
    Symbols(Vec<String>),
    In(Arc<HashSet<String>>),
    NotIn(Arc<HashSet<String>>),
    Edge,
}

impl SoundPass {
    pub(crate) fn new(pass: &format::Pass, classes: &SoundClasses, sounds: &Sounds<'_>) -> Self {
        let specs = pass.rules.iter().map(|spec| spec.get_ref());
        let rules: Vec<Rule> = specs.map(|spec| Rule::new(spec, classes, sounds)).collect();
        let by_first = index(&pass.rules, &rules);
        Self { rules, by_first }
    }

    /// `phonemes` read once from left to right, and the rules that fired in
    /// order. Contexts read `phonemes`, never the output. A sound that no rule
    /// matches is copied.
    pub(crate) fn run(&self, phonemes: &[Phoneme]) -> (Vec<Phoneme>, Vec<usize>) {
        let mut output = Vec::with_capacity(phonemes.len());
        let mut fired = Vec::new();
        let mut at = 0;
        while let Some(phoneme) = phonemes.get(at) {
            match self.matching(phonemes, at) {
                Some((id, rule, end)) => {
                    output.extend(rule.written(phonemes.get(at..end).unwrap_or_default()));
                    fired.push(id);
                    at = end;
                }
                None => {
                    output.push(phoneme.clone());
                    at += 1;
                }
            }
        }
        (output, fired)
    }

    /// The first rule that holds at `at`, and where its match ends.
    fn matching(&self, phonemes: &[Phoneme], at: usize) -> Option<(usize, &Rule, usize)> {
        let first = &phonemes.get(at)?.symbol;
        let mut ids = self.by_first.get(first)?.iter();
        ids.find_map(|&id| {
            crate::steps::add(1);
            let rule = self.rules.get(id)?;
            Some((id, rule, rule.end(phonemes, at)?))
        })
    }
}

fn index(specs: &[toml::Spanned<format::Rule>], rules: &[Rule]) -> HashMap<String, Vec<usize>> {
    let mut seen = HashSet::new();
    let first = specs
        .iter()
        .map(|spec| seen.insert(spec.get_ref().condition()));
    let kept = rules.iter().enumerate().zip(first);
    let kept = kept.filter_map(|(rule, first)| first.then_some(rule));
    let mut kept: Vec<(usize, &Rule)> = kept.collect();
    kept.sort_by_key(|(_, rule)| std::cmp::Reverse(rule.pattern.len()));
    let mut by_first: HashMap<String, Vec<usize>> = HashMap::new();
    for (id, rule) in kept {
        if let Some(first) = rule.pattern.first() {
            by_first.entry(first.clone()).or_default().push(id);
        }
    }
    by_first
}

impl Rule {
    fn new(spec: &format::Rule, classes: &SoundClasses, sounds: &Sounds<'_>) -> Self {
        let symbols = |text: &str| symbols(text, sounds);
        let pattern = symbols(spec.pattern.get_ref());
        let written = sounds.segment(spec.sounds.get_ref()).unwrap_or_default();
        let stress_from = stress_sources(&pattern, &written, sounds);
        Self {
            left: items(&spec.left, classes, sounds),
            right: items(&spec.right, classes, sounds),
            pattern,
            sounds: written,
            stress_from,
        }
    }

    /// Where the match ends, if the rule holds at `at`.
    fn end(&self, phonemes: &[Phoneme], at: usize) -> Option<usize> {
        let end = at + self.pattern.len();
        let read = phonemes.get(at..end)?;
        if !same(read, &self.pattern) {
            return None;
        }
        let left = walk(phonemes, at, self.left.iter().rev(), Atom::before);
        (left && walk(phonemes, end, &self.right, Atom::after)).then_some(end)
    }

    /// The written sounds. The k-th written vowel takes the stress of the k-th
    /// vowel of `read`, or none when `read` has no k-th vowel.
    fn written(&self, read: &[Phoneme]) -> Vec<Phoneme> {
        let sounds = self.sounds.iter().zip(&self.stress_from);
        let stress = |from: &Option<usize>| from.and_then(|i| read.get(i)?.stress);
        let written = sounds.map(|(sound, from)| Phoneme {
            symbol: sound.symbol.clone(),
            stress: stress(from),
        });
        written.collect()
    }
}

fn symbols(text: &str, sounds: &Sounds<'_>) -> Vec<String> {
    let phonemes = sounds.segment(text).unwrap_or_default();
    phonemes.into_iter().map(|phoneme| phoneme.symbol).collect()
}

/// For each sound of `written`, the index in `pattern` of the vowel whose
/// stress it takes.
fn stress_sources(
    pattern: &[String],
    written: &[Phoneme],
    sounds: &Sounds<'_>,
) -> Vec<Option<usize>> {
    let vowels = pattern
        .iter()
        .enumerate()
        .filter(|(_, s)| sounds.is_vowel(s));
    let mut vowels = vowels.map(|(index, _)| index);
    let source = |phoneme: &Phoneme| {
        let vowel = sounds.is_vowel(&phoneme.symbol);
        vowel.then(|| vowels.next()).flatten()
    };
    written.iter().map(source).collect()
}

fn same(read: &[Phoneme], symbols: &[String]) -> bool {
    read.iter().map(|phoneme| &phoneme.symbol).eq(symbols)
}

fn items(
    context: &[toml::Spanned<format::Item>],
    classes: &SoundClasses,
    sounds: &Sounds<'_>,
) -> Vec<Item> {
    let atom = |text: &str| atom(text, classes, sounds);
    let item = |spec: &toml::Spanned<format::Item>| match spec.get_ref() {
        format::Item::One(text) => vec![atom(text)],
        format::Item::Any(any) => any.iter().map(|t| atom(t.get_ref())).collect(),
    };
    context.iter().map(item).collect()
}

fn atom(text: &str, classes: &SoundClasses, sounds: &Sounds<'_>) -> Atom {
    if matches!(text, "^" | "$") {
        Atom::Edge
    } else if let Some(name) = text.strip_prefix("!@") {
        Atom::NotIn(classes.members(name))
    } else if let Some(name) = text.strip_prefix('@') {
        Atom::In(classes.members(name))
    } else {
        Atom::Symbols(symbols(text, sounds))
    }
}

type Take = fn(&Atom, &[Phoneme], usize) -> Option<usize>;

/// Whether the items read `phonemes` one after another from `start`, in the
/// direction that `take` reads.
fn walk<'i>(
    phonemes: &[Phoneme],
    start: usize,
    items: impl IntoIterator<Item = &'i Item>,
    take: Take,
) -> bool {
    let mut items = items.into_iter();
    let ends = items.try_fold(vec![start], |ends, item| {
        let next = step(phonemes, &ends, item, take);
        (!next.is_empty()).then_some(next)
    });
    ends.is_some()
}

/// Each place where an alternative of `item` ends, read from any of `ends`.
fn step(phonemes: &[Phoneme], ends: &[usize], item: &Item, take: Take) -> Vec<usize> {
    let next = |&end: &usize| {
        item.iter()
            .filter_map(move |atom| take(atom, phonemes, end))
    };
    let mut ends: Vec<usize> = ends.iter().flat_map(next).collect();
    ends.sort_unstable();
    ends.dedup();
    ends
}

impl Atom {
    /// Where the atom ends when it reads forward from `at`.
    fn after(&self, phonemes: &[Phoneme], at: usize) -> Option<usize> {
        let next = phonemes.get(at).map(|phoneme| &phoneme.symbol);
        match self {
            Self::Symbols(symbols) => {
                let end = at + symbols.len();
                same(phonemes.get(at..end)?, symbols).then_some(end)
            }
            Self::In(set) => set.contains(next?).then_some(at + 1),
            Self::NotIn(set) => (!set.contains(next?)).then_some(at + 1),
            Self::Edge => (at == phonemes.len()).then_some(at),
        }
    }

    /// Where the atom starts when it reads back from `at`.
    fn before(&self, phonemes: &[Phoneme], at: usize) -> Option<usize> {
        let start = at.checked_sub(1);
        let last = start
            .and_then(|i| phonemes.get(i))
            .map(|phoneme| &phoneme.symbol);
        match self {
            Self::Symbols(symbols) => {
                let start = at.checked_sub(symbols.len())?;
                same(phonemes.get(start..at)?, symbols).then_some(start)
            }
            Self::In(set) => set.contains(last?).then_some(start?),
            Self::NotIn(set) => (!set.contains(last?)).then_some(start?),
            Self::Edge => (at == 0).then_some(at),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{LoadError, Part, Phonemizer};

    const PACK: &str = r#"
schema = 1
min_engine = "0.1.0"
language = "toy"
inventory_version = 1
licence = "MIT"
source = "test"

[inventory]
vowels = ["a", "e", "o"]
consonants = ["k", "r", "s", "t"]

[sound_classes]
V = ["a", "e", "o"]

[[pass]]
type = "letters"
rule = [{ match = "a", sounds = "a", examples = [["a", "a"]] }]

[[pass]]
type = "sounds"
rule = [
  { match = "ao", sounds = "e", examples = [["ao", "e"]] },
  { match = "ka", sounds = "kae", examples = [["ka", "kae"]] },
  { match = "t", left = [["a", "o"], "r"], sounds = "s", examples = [["art", "ars"]] },
  { match = "s", right = ["!@V"], sounds = "", examples = [["sk", "k"]] },
]
"#;

    fn run(ipa: &str) -> Result<(String, Vec<usize>), LoadError> {
        let engine = Phonemizer::from_toml_named("language.toml", PACK)?;
        let phonemes = engine
            .exact(ipa)
            .into_iter()
            .flatten()
            .flat_map(|p| p.phonemes);
        let phonemes: Vec<_> = phonemes.collect();
        let Some((_, pass)) = engine.sound_pass(1) else {
            return Ok((String::new(), Vec::new()));
        };
        let (output, fired) = pass.run(&phonemes);
        Ok((Part::joined([Part { phonemes: output }].iter()), fired))
    }

    #[test]
    fn the_kth_written_vowel_takes_the_stress_of_the_kth_matched_vowel() -> Result<(), LoadError> {
        assert_eq!(run("tˈao")?.0, "tˈe");
        assert_eq!(run("taˈo")?.0, "te");
        assert_eq!(run("kˈa")?.0, "kˈae");
        Ok(())
    }

    #[test]
    fn a_context_reads_alternatives_and_negated_classes() -> Result<(), LoadError> {
        assert_eq!(run("art")?, ("ars".to_string(), vec![2]));
        assert_eq!(run("ort")?, ("ors".to_string(), vec![2]));
        assert_eq!(run("ert")?, ("ert".to_string(), vec![]));
        assert_eq!(run("sk")?, ("k".to_string(), vec![3]));
        assert_eq!(run("sa")?, ("sa".to_string(), vec![]));
        assert_eq!(run("as")?, ("as".to_string(), vec![]));
        Ok(())
    }
}
