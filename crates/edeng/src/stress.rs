use std::collections::HashSet;

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Deserialize;

use crate::boundary::{cut_keeping_vowel, Boundary, Cut};
use crate::fold::{fold, Classes};
use crate::letters::{joined, Applied};
use crate::load::format::{self, BoundaryName, Manifest, Strategy};
use crate::token::TokenFormat;
use crate::{Phoneme, Stress};

/// The stress pass of a pack, compiled.
#[derive(Debug)]
pub(crate) enum StressPass {
    SuffixFinal(Box<SuffixFinal>),
    FirstFull(FirstFull),
    SyllableWeight(SyllableWeight),
}

impl StressPass {
    /// `None` if the manifest has no complete stress pass.
    pub(crate) fn new(
        manifest: &Manifest,
        classes: &Classes,
        tokens: &TokenFormat,
    ) -> Option<Self> {
        let mut passes = manifest.passes.iter();
        let spec = passes.find(|pass| *pass.kind.get_ref() == format::PassKind::Stress)?;
        match spec.strategy.as_ref()?.get_ref() {
            Strategy::SuffixFinal => {
                let pass = SuffixFinal::new(manifest, spec, classes, tokens)?;
                Some(Self::SuffixFinal(Box::new(pass)))
            }
            Strategy::FirstFull => Some(Self::FirstFull(FirstFull::new(manifest, spec))),
            Strategy::SyllableWeight => {
                Some(Self::SyllableWeight(SyllableWeight::new(manifest, spec)))
            }
        }
    }
}

/// The `first-full` stress pass, compiled.
#[derive(Debug)]
pub(crate) struct FirstFull {
    vowels: HashSet<String>,
    reduced: HashSet<String>,
}

impl FirstFull {
    fn new(manifest: &Manifest, spec: &format::Pass) -> Self {
        let reduced = spec.reduced.iter().flat_map(|list| list.get_ref());
        Self {
            vowels: inventory_vowels(manifest),
            reduced: reduced.map(|v| v.get_ref().clone()).collect(),
        }
    }

    /// Primary on the first vowel that is not reduced, or on the first vowel
    /// when all are. No other sound keeps a primary mark.
    fn mark(&self, phonemes: &mut [Phoneme]) {
        let full =
            |p: &Phoneme| self.vowels.contains(&p.symbol) && !self.reduced.contains(&p.symbol);
        let at = phonemes.iter().position(full).or_else(|| {
            phonemes
                .iter()
                .position(|p| self.vowels.contains(&p.symbol))
        });
        primary_at(phonemes, at);
    }
}

/// The `syllable-weight` stress pass, compiled.
#[derive(Debug)]
pub(crate) struct SyllableWeight {
    vowels: HashSet<String>,
    long: HashSet<String>,
}

/// The weight of one syllable: whether its vowel is long, and how many
/// consonants close it.
#[derive(Clone, Copy)]
struct Syllable {
    long: bool,
    coda: usize,
}

impl Syllable {
    fn heavy(self) -> bool {
        self.long || self.coda > 0
    }

    fn superheavy(self) -> bool {
        (self.long && self.coda > 0) || self.coda > 1
    }
}

impl SyllableWeight {
    fn new(manifest: &Manifest, spec: &format::Pass) -> Self {
        let long = spec.long.iter().flat_map(|list| list.get_ref());
        Self {
            vowels: inventory_vowels(manifest),
            long: long.map(|v| v.get_ref().clone()).collect(),
        }
    }

    /// Primary on the only syllable or a final superheavy one, else on the
    /// first of two syllables, else on a heavy penult, else on the antepenult.
    /// No other sound keeps a primary mark.
    fn mark(&self, phonemes: &mut [Phoneme]) {
        let nuclei: Vec<usize> = phonemes
            .iter()
            .enumerate()
            .filter(|(_, p)| self.vowels.contains(&p.symbol))
            .map(|(at, _)| at)
            .collect();
        let syllables = self.syllables(phonemes, &nuclei);
        let at = stressed(&syllables).and_then(|index| nuclei.get(index).copied());
        primary_at(phonemes, at);
    }

    /// One consonant between two vowels opens the second syllable; the
    /// others close the first. Consonants after the last vowel close it.
    fn syllables(&self, phonemes: &[Phoneme], nuclei: &[usize]) -> Vec<Syllable> {
        let ends = nuclei.iter().skip(1).map(|next| next.saturating_sub(1));
        let ends = ends.chain(std::iter::once(phonemes.len()));
        nuclei
            .iter()
            .zip(ends)
            .map(|(&at, end)| Syllable {
                long: phonemes
                    .get(at)
                    .is_some_and(|p| self.long.contains(&p.symbol)),
                coda: end.saturating_sub(at + 1),
            })
            .collect()
    }
}

/// The index of the syllable that takes primary stress.
fn stressed(syllables: &[Syllable]) -> Option<usize> {
    let last = syllables.len().checked_sub(1)?;
    let heavy = |index: usize| syllables.get(index).is_some_and(|s| s.heavy());
    if last == 0 || syllables.get(last).is_some_and(|s| s.superheavy()) {
        Some(last)
    } else if last == 1 || heavy(last - 1) {
        Some(last - 1)
    } else {
        Some(last - 2)
    }
}

/// Primary on the phoneme at `at` and on no other.
fn primary_at(phonemes: &mut [Phoneme], at: Option<usize>) {
    for phoneme in phonemes.iter_mut() {
        phoneme.stress = phoneme.stress.filter(|stress| *stress != Stress::Primary);
    }
    if let Some(vowel) = at.and_then(|at| phonemes.get_mut(at)) {
        vowel.stress = Some(Stress::Primary);
    }
}

fn inventory_vowels(manifest: &Manifest) -> HashSet<String> {
    let vowels = manifest.inventory.vowels.iter();
    vowels.map(|v| v.get_ref().clone()).collect()
}

/// The `suffix-final` stress pass, compiled.
#[derive(Debug)]
pub(crate) struct SuffixFinal {
    boundary: Boundary,
    vowels: HashSet<String>,
    plural: Option<String>,
    unstressed: HashSet<String>,
    unless_final: HashSet<String>,
    initial: HashSet<String>,
}

/// The branch that placed the stress of a word, in the order they are tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub(crate) enum StressRule {
    Unstressed,
    ListedSuffix,
    ListedPlural,
    Initial,
    Default,
}

impl SuffixFinal {
    fn new(
        manifest: &Manifest,
        spec: &format::Pass,
        classes: &Classes,
        tokens: &TokenFormat,
    ) -> Option<Self> {
        let name = spec.boundary.as_ref()?.get_ref();
        let boundary = Boundary::new(named_boundary(manifest, name)?, classes);
        let vowels = inventory_vowels(manifest);
        Some(Self::compile(spec, boundary, vowels, tokens))
    }

    fn compile(
        spec: &format::Pass,
        boundary: Boundary,
        vowels: HashSet<String>,
        tokens: &TokenFormat,
    ) -> Self {
        Self {
            boundary,
            vowels,
            plural: Self::folded_plural(spec, tokens),
            unstressed: word_set(spec.unstressed.as_ref(), tokens),
            unless_final: word_set(spec.unless_final.as_ref(), tokens),
            initial: word_set(spec.initial.as_ref(), tokens),
        }
    }

    fn folded_plural(spec: &format::Pass, tokens: &TokenFormat) -> Option<String> {
        let plural = spec.plural.as_ref();
        plural.map(|p| fold(p.get_ref(), tokens.fold_table()))
    }

    fn listed(&self, word: &str, clause_final: bool) -> bool {
        self.unstressed.contains(word) || (!clause_final && self.unless_final.contains(word))
    }

    fn without_plural<'w>(&self, word: &'w str) -> Option<&'w str> {
        word.strip_suffix(self.plural.as_deref()?)
    }

    fn starts_initial(&self, stem: &str) -> bool {
        let singular = self.without_plural(stem);
        self.initial.contains(stem) || singular.is_some_and(|s| self.initial.contains(s))
    }

    /// The first branch that matches `word`.
    fn rule(&self, word: &str, cut: Cut, clause_final: bool) -> StressRule {
        let stem = word.get(..cut.end).unwrap_or(word);
        let listed = |word: &str| self.listed(word, clause_final);
        if listed(word) {
            StressRule::Unstressed
        } else if cut.removed == 1 && listed(stem) {
            StressRule::ListedSuffix
        } else if self.without_plural(word).is_some_and(listed) {
            StressRule::ListedPlural
        } else if self.starts_initial(stem) {
            StressRule::Initial
        } else {
            StressRule::Default
        }
    }

    fn is_vowel(&self, phoneme: &Phoneme) -> bool {
        self.vowels.contains(&phoneme.symbol)
    }
}

fn named_boundary<'m>(manifest: &'m Manifest, name: &BoundaryName) -> Option<&'m format::Boundary> {
    let boundaries = manifest.boundary.as_ref()?;
    match name {
        BoundaryName::Context => boundaries.context.as_ref(),
        BoundaryName::Stress => boundaries.stress.as_ref(),
    }
}

fn word_set(list: Option<&format::List>, tokens: &TokenFormat) -> HashSet<String> {
    let words = list.into_iter().flat_map(|list| list.get_ref());
    words
        .map(|word| fold(word.get_ref(), tokens.fold_table()))
        .collect()
}

/// How many vowel sounds a word has, and how many of them come from rules
/// that start in its suffixes.
#[derive(Clone, Copy)]
struct Shape {
    vowels: usize,
    suffixed: usize,
}

impl Shape {
    fn of(phonemes: &[Phoneme], pass: &SuffixFinal, suffixed: usize) -> Self {
        let vowels = phonemes.iter().filter(|p| pass.is_vowel(p)).count();
        Self { vowels, suffixed }
    }

    /// The mark of the vowel at `index`.
    fn mark(self, rule: StressRule, index: usize) -> Option<Stress> {
        match rule {
            StressRule::Unstressed => None,
            StressRule::ListedSuffix => (index == 0).then_some(Stress::Secondary),
            StressRule::ListedPlural => (index + 1 == self.vowels).then_some(Stress::Secondary),
            StressRule::Initial => self.initial(index),
            StressRule::Default => self.last(index),
        }
    }

    fn stem(self) -> usize {
        self.vowels.saturating_sub(self.suffixed)
    }

    /// Primary on the word's first vowel, even when the stem has none. Secondary
    /// on every second stem vowel after.
    fn initial(self, index: usize) -> Option<Stress> {
        let marked = index < self.stem().max(1) && index % 2 == 0;
        marked.then_some(if index == 0 {
            Stress::Primary
        } else {
            Stress::Secondary
        })
    }

    /// Primary on the last stem vowel, or on the word's first vowel when the stem
    /// has none. Secondary on every second vowel before it, counting from the
    /// first.
    fn last(self, index: usize) -> Option<Stress> {
        if index == self.stem().saturating_sub(1) {
            return Some(Stress::Primary);
        }
        (index % 2 == 0 && index + 2 < self.stem()).then_some(Stress::Secondary)
    }
}

/// Marks the vowels of `word`, a folded word that the rules read as `applied`.
pub(crate) fn assign_stress(
    word: &str,
    applied: Vec<Applied>,
    pass: &StressPass,
    clause_final: bool,
) -> (Vec<Phoneme>, StressRule) {
    match pass {
        StressPass::SuffixFinal(pass) => {
            let cut = cut_keeping_vowel(word, &pass.boundary);
            let rule = pass.rule(word, cut, clause_final);
            (marked(applied, pass, cut, rule), rule)
        }
        StressPass::FirstFull(pass) => (marked_by(applied, |p| pass.mark(p)), StressRule::Default),
        StressPass::SyllableWeight(pass) => {
            (marked_by(applied, |p| pass.mark(p)), StressRule::Default)
        }
    }
}

/// Marks the vowels of `word` as if no word list of the pass had it.
pub(crate) fn default_stress(word: &str, applied: Vec<Applied>, pass: &StressPass) -> Vec<Phoneme> {
    match pass {
        StressPass::SuffixFinal(pass) => {
            let cut = cut_keeping_vowel(word, &pass.boundary);
            marked(applied, pass, cut, StressRule::Default)
        }
        StressPass::FirstFull(pass) => marked_by(applied, |p| pass.mark(p)),
        StressPass::SyllableWeight(pass) => marked_by(applied, |p| pass.mark(p)),
    }
}

fn marked_by(applied: Vec<Applied>, mark: impl Fn(&mut [Phoneme])) -> Vec<Phoneme> {
    let mut phonemes = joined(applied);
    mark(&mut phonemes);
    phonemes
}

/// A sound belongs to the part of the word where its rule starts to read.
fn marked(applied: Vec<Applied>, pass: &SuffixFinal, cut: Cut, rule: StressRule) -> Vec<Phoneme> {
    let suffix = applied.iter().filter(|one| one.at.start >= cut.end);
    let sounds = suffix.flat_map(|one| &one.phonemes);
    let suffixed = sounds.filter(|phoneme| pass.is_vowel(phoneme)).count();
    let mut phonemes = joined(applied);
    mark_vowels(&mut phonemes, pass, suffixed, rule);
    phonemes
}

fn mark_vowels(phonemes: &mut [Phoneme], pass: &SuffixFinal, suffixed: usize, rule: StressRule) {
    let shape = Shape::of(phonemes, pass, suffixed);
    let vowels = phonemes.iter_mut().filter(|p| pass.is_vowel(p));
    for (index, vowel) in vowels.enumerate() {
        vowel.stress = shape.mark(rule, index);
    }
}
