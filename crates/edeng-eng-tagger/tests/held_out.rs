//! The tagger beats the default readings on sentences it was not trained on.
//!
//! `held_out.tsv` holds the held-out sentences of the Wikipedia homograph data
//! of Google, under the Apache License 2.0. `start` and `end` are the bytes of
//! the marked word.

use std::collections::BTreeMap;
use std::error::Error;

use edeng::{Input, Model, Part, Phonemizer};

const HELD_OUT: &str = include_str!("held_out.tsv");
const TYPES: &str = include_str!("../types.tsv");

/// The share of held-out sentences that the most common training reading of
/// each word gets right.
const MOST_COMMON_READING: f64 = 0.8402;

#[test]
fn the_model_file_is_at_most_one_megabyte() {
    assert!(include_bytes!("../model/model.tsv").len() <= 1_000_000);
}

#[derive(Debug)]
struct Always(String);

impl Model for Always {
    fn word_types(&self, words: &[&str]) -> Vec<Option<String>> {
        words.iter().map(|_| Some(self.0.clone())).collect()
    }
}

struct Case<'a> {
    kind: &'a str,
    marked: (usize, usize),
    sentence: &'a str,
}

fn case<'a>(row: &'a str, types: &BTreeMap<&str, &'a str>) -> Option<Case<'a>> {
    let mut cells = row.splitn(4, '\t');
    let kind = types.get(cells.next()?).copied()?;
    let marked = (cells.next()?.parse().ok()?, cells.next()?.parse().ok()?);
    let sentence = cells.next()?;
    Some(Case {
        kind,
        marked,
        sentence,
    })
}

/// What `engine` says for the marked word of `case`.
fn said(engine: &Phonemizer, case: &Case<'_>) -> Vec<Part> {
    let out = engine.phonemize(&Input::text(case.sentence));
    let clauses = out.sentences.into_iter().flat_map(|s| s.clauses);
    let (start, end) = case.marked;
    clauses
        .flat_map(|clause| clause.words)
        .filter(|word| word.span.start < end && start < word.span.end)
        .flat_map(|word| word.parts)
        .collect()
}

fn typed_engines<'a>(cases: &[Case<'a>]) -> Result<BTreeMap<&'a str, Phonemizer>, Box<dyn Error>> {
    let mut engines = BTreeMap::new();
    for case in cases {
        if !engines.contains_key(case.kind) {
            let model = Box::new(Always(case.kind.to_string()));
            engines.insert(case.kind, edeng_eng_words::phonemizer()?.with_model(model));
        }
    }
    Ok(engines)
}

fn share(right: usize, all: usize) -> Result<f64, Box<dyn Error>> {
    Ok(f64::from(u32::try_from(right)?) / f64::from(u32::try_from(all)?))
}

fn cases() -> Vec<Case<'static>> {
    let rows = TYPES.lines().skip(1);
    let types: BTreeMap<_, _> = rows.filter_map(|r| r.split_once('\t')).collect();
    let rows = HELD_OUT.lines().skip(1);
    rows.filter_map(|r| case(r, &types)).collect()
}

/// The shares of `cases` read right without and with the tagger.
fn shares(cases: &[Case<'_>]) -> Result<(f64, f64), Box<dyn Error>> {
    let typed = typed_engines(cases)?;
    let plain = edeng_eng_words::phonemizer()?;
    let tagger = Box::new(edeng_eng_tagger::tagger()?);
    let tagged = edeng_eng_words::phonemizer()?.with_model(tagger);
    let mut right = (0, 0);
    for case in cases {
        let want = said(typed.get(case.kind).ok_or("no engine for a type")?, case);
        assert!(!want.is_empty(), "no marked word in {}", case.sentence);
        right.0 += usize::from(said(&plain, case) == want);
        right.1 += usize::from(said(&tagged, case) == want);
    }
    Ok((share(right.0, cases.len())?, share(right.1, cases.len())?))
}

#[test]
fn the_tagger_beats_the_default_readings_on_held_out_sentences() -> Result<(), Box<dyn Error>> {
    let cases = cases();
    assert_eq!(cases.len(), HELD_OUT.lines().count() - 1);
    assert_eq!(cases.len(), 1615);
    let (without, with) = shares(&cases)?;
    println!("without the tagger {without:.4}, with it {with:.4}");
    assert!(with > without, "{with} is not above {without}");
    assert!(with > MOST_COMMON_READING, "{with}");
    Ok(())
}
