use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use toml::Spanned;

use crate::fold::{lower, Classes};
use crate::letters::{ends_with, items, Applied, Item};
use crate::load::format::{self, Manifest};
use crate::load::{Lines, Sounds};
use crate::trace::TraceStep;
use crate::Phoneme;

const SUFFIX: &str = "suffix";

/// The `[[suffix]]` sections, compiled, in file order.
#[derive(Debug)]
pub(crate) struct Suffixes {
    list: Vec<Suffix>,
    file: String,
}

#[derive(Debug)]
pub(crate) struct Suffix {
    spelling: String,
    min_stem: usize,
    needs: Option<Arc<HashSet<char>>>,
    left: Vec<Item>,
    repairs: Arc<Vec<Repair>>,
    forms: Vec<Form>,
    /// Line of the section, counted from 1.
    line: usize,
}

#[derive(Debug)]
struct Repair {
    ends: String,
    becomes: String,
    left: Vec<Item>,
    /// Line of the section, counted from 1.
    line: usize,
}

#[derive(Debug)]
struct Form {
    after: Vec<String>,
    phonemes: Vec<Phoneme>,
}

/// What compiling each suffix of a pack reads.
struct Context<'a> {
    classes: &'a Classes,
    sounds: Sounds<'a>,
    repairs: HashMap<&'a str, Arc<Vec<Repair>>>,
    lines: Lines,
}

impl Suffixes {
    pub(crate) fn new(
        manifest: &Manifest,
        classes: &Classes,
        sounds: Sounds<'_>,
        (name, source): (&str, &str),
    ) -> Self {
        let lines = Lines::new(source);
        let repairs = manifest.repairs.iter();
        let context = Context {
            classes,
            sounds,
            repairs: repairs
                .map(|(name, list)| (name.as_str(), compiled_repairs(list, classes, &lines)))
                .collect(),
            lines,
        };
        let list = manifest.suffixes.iter();
        Self {
            list: list.map(|spec| Suffix::new(spec, &context)).collect(),
            file: name.to_string(),
        }
    }

    /// The first suffix that holds for `word`, and the repaired stem.
    pub(crate) fn split(&self, word: &str) -> Option<(&Suffix, String)> {
        self.list.iter().find_map(|suffix| {
            crate::steps::add(1);
            let stem = suffix.stem(word)?;
            Some((suffix, suffix.repaired(stem).0))
        })
    }

    /// Where the reading of `word` holds each U+0307 at `dots`. A repair moves
    /// the letters after it, and its n-th U+0307 stands for the n-th one that
    /// it replaces.
    pub(crate) fn moved_dots(&self, word: &str, dots: HashSet<usize>) -> HashSet<usize> {
        let found = self
            .list
            .iter()
            .find_map(|suffix| Some((suffix, suffix.stem(word)?)));
        let repaired = found.and_then(|(suffix, stem)| Some((stem, suffix.repair(stem)?)));
        match repaired {
            Some((stem, (rest, repair))) => repair.moved_dots(rest.len()..stem.len(), dots),
            None => dots,
        }
    }

    /// Lines of the suffix and the repair that read `word`.
    pub(crate) fn sections(&self, word: &str) -> impl Iterator<Item = usize> + '_ {
        let found = self
            .list
            .iter()
            .find_map(|suffix| Some((suffix, suffix.stem(word)?)));
        let lines = found.map(|(suffix, stem)| [Some(suffix.line), suffix.repaired(stem).1]);
        lines.into_iter().flatten().flatten()
    }

    pub(crate) fn step(&self, suffix: &Suffix, word: &str, applied: Applied) -> TraceStep {
        let sounds = applied.phonemes.into_iter();
        TraceStep {
            pass: SUFFIX.to_string(),
            file: self.file.clone(),
            line: suffix.line,
            input: word.get(applied.at).unwrap_or_default().to_string(),
            output: sounds.map(|phoneme| phoneme.symbol).collect(),
        }
    }
}

impl Repair {
    /// [`Suffixes::moved_dots`] for a repair of the bytes `replaced`.
    fn moved_dots(&self, replaced: Range<usize>, dots: HashSet<usize>) -> HashSet<usize> {
        let start = replaced.start;
        let new_end = start + self.becomes.len();
        let pairs = dot_offsets(&self.ends).zip(dot_offsets(&self.becomes));
        let written = pairs.filter(|(old, _)| dots.contains(&(start + old)));
        let outside = dots.iter().filter_map(|&at| match at {
            _ if at < start => Some(at),
            _ if at >= replaced.end => Some(at - replaced.end + new_end),
            _ => None,
        });
        outside.chain(written.map(|(_, new)| start + new)).collect()
    }
}

fn dot_offsets(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.match_indices('\u{307}').map(|(at, _)| at)
}

impl Suffix {
    fn new(spanned: &Spanned<format::Suffix>, context: &Context<'_>) -> Self {
        let spec = spanned.get_ref();
        let needs = spec.stem_needs.as_ref();
        let needs = needs.and_then(|needs| needs.get_ref().strip_prefix('@'));
        let repairs = spec.repair.as_ref();
        let repairs = repairs.and_then(|name| context.repairs.get(name.get_ref().as_str()));
        let forms = spec.forms.get_ref().iter();
        Self {
            spelling: lower(spec.spelling.get_ref()),
            min_stem: *spec.min_stem.get_ref() as usize,
            needs: needs.map(|name| context.classes.members(name)),
            left: items(&spec.left, context.classes),
            repairs: repairs.cloned().unwrap_or_default(),
            forms: forms.map(|form| Form::new(form, &context.sounds)).collect(),
            line: context.lines.of(spanned.span().start),
        }
    }

    /// `word` without the suffix, when its spelling, `min_stem`, `stem_needs`
    /// and `left` all hold.
    fn stem<'w>(&self, word: &'w str) -> Option<&'w str> {
        let stem = word.strip_suffix(self.spelling.as_str())?;
        let long = stem.chars().take(self.min_stem).count() == self.min_stem;
        let needed = |set: &Arc<HashSet<char>>| stem.chars().any(|c| set.contains(&c));
        let needs = self.needs.as_ref().is_none_or(needed);
        (long && needs && ends_with(stem, &self.left)).then_some(stem)
    }

    /// `stem` with the first repair that holds, and the line of that repair.
    fn repaired(&self, stem: &str) -> (String, Option<usize>) {
        let repaired = self.repair(stem).map(|(rest, repair)| {
            let word = format!("{rest}{}", repair.becomes);
            (word, Some(repair.line))
        });
        repaired.unwrap_or_else(|| (stem.to_string(), None))
    }

    /// The first repair that holds for `stem`, and what it leaves of `stem`.
    fn repair<'s>(&self, stem: &'s str) -> Option<(&'s str, &Repair)> {
        self.repairs.iter().find_map(|repair| {
            let rest = stem.strip_suffix(repair.ends.as_str())?;
            ends_with(rest, &repair.left).then_some((rest, repair))
        })
    }

    /// The sounds of the ending: those of the first form that holds for `last`,
    /// the last sound of the stem, and none when no form holds.
    pub(crate) fn ending(&self, last: Option<&Phoneme>) -> Vec<Phoneme> {
        let holds = |form: &&Form| form.holds(last.map(|phoneme| phoneme.symbol.as_str()));
        let form = self.forms.iter().find(holds);
        form.map(|form| form.phonemes.clone()).unwrap_or_default()
    }

    /// Appends the spelling to the stem `word` and the [`Self::ending`] to the
    /// readings of the stem.
    pub(crate) fn appended(&self, mut word: String, stem: &mut Vec<Applied>) -> String {
        let start = word.len();
        word.push_str(&self.spelling);
        let last = stem.iter().rev().find_map(|one| one.phonemes.last());
        stem.push(Applied {
            phonemes: self.ending(last),
            rule: 0,
            at: start..word.len(),
        });
        word
    }
}

impl Form {
    fn new(spec: &format::Form, sounds: &Sounds<'_>) -> Self {
        let after = spec.after.iter();
        Self {
            after: after.map(|sound| sound.get_ref().clone()).collect(),
            phonemes: sounds.segment(spec.sounds.get_ref()).unwrap_or_default(),
        }
    }

    fn holds(&self, last: Option<&str>) -> bool {
        self.after.is_empty() || self.after.iter().any(|sound| Some(sound.as_str()) == last)
    }
}

fn compiled_repairs(
    list: &[Spanned<format::Repair>],
    classes: &Classes,
    lines: &Lines,
) -> Arc<Vec<Repair>> {
    let repairs = list.iter().map(|spanned| {
        let spec = spanned.get_ref();
        Repair {
            ends: lower(spec.ends.get_ref()),
            becomes: lower(spec.becomes.get_ref()),
            left: items(&spec.left, classes),
            line: lines.of(spanned.span().start),
        }
    });
    Arc::new(repairs.collect())
}
