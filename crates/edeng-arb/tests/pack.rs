//! The pack's examples, golden words and held-out list.

use std::collections::HashSet;
use std::error::Error;

use edeng::{Input, Sentence};
use edeng_testkit::{accuracy, run_examples};

const GOLDEN: &str = include_str!("golden_words.tsv");
const HELD_OUT: &str = include_str!("held_out.tsv");

#[test]
fn every_example_of_the_pack_passes() -> Result<(), Box<dyn Error>> {
    let report = run_examples(&edeng_arb::pack())?;
    assert!(report.checked > 0);
    assert_eq!(report.failures, []);
    Ok(())
}

#[test]
fn every_golden_word_matches() -> Result<(), Box<dyn Error>> {
    let engine = edeng_arb::phonemizer()?;
    assert_eq!(GOLDEN.lines().next(), Some("word\tsounds\tsource"));
    let rows: Vec<_> = rows(GOLDEN).collect();
    assert!(!rows.is_empty() && rows.len() == GOLDEN.lines().count() - 1);
    for [word, want, source] in rows {
        assert!(!source.is_empty(), "{word} names no source");
        assert_eq!(read(&engine, word), want, "{word}");
    }
    Ok(())
}

#[test]
fn the_rules_read_all_but_one_held_out_word_as_the_lexicon() -> Result<(), Box<dyn Error>> {
    let engine = edeng_arb::phonemizer()?;
    let wrong: Vec<&str> = rows(HELD_OUT)
        .filter(|[word, want, _]| read(&engine, word) != *want)
        .map(|[word, ..]| word)
        .collect();
    assert_eq!(wrong, ["وَالْمْنْفْلْت"]);
    Ok(())
}

#[test]
fn a_word_that_only_starts_like_hadha_keeps_its_short_vowel() -> Result<(), Box<dyn Error>> {
    let engine = edeng_arb::phonemizer()?;
    assert_eq!(read(&engine, "هَذَرَ"), "haðara");
    assert_eq!(read(&engine, "وَهَذَرَ"), "wahaðara");
    assert_eq!(read(&engine, "وَبِهَذَرٍ"), "wabihaðarin");
    Ok(())
}

#[test]
fn a_word_that_only_starts_like_allah_keeps_its_short_vowel() -> Result<(), Box<dyn Error>> {
    let engine = edeng_arb::phonemizer()?;
    assert_eq!(read(&engine, "اللَّهَبِ"), "ʔallahabi");
    assert_eq!(read(&engine, "بِاللَّهَبِ"), "billahabi");
    assert_eq!(read(&engine, "لِلَّهَبِ"), "lillahabi");
    Ok(())
}

/// The reading of `word` without stress marks, which the QCRI lexicon does not
/// write. The stress examples of the pack check stress.
fn read(engine: &edeng::Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let said: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    let said = said.join(" ").replace(['ˈ', 'ˌ'], "");
    said.trim_end_matches('.').to_owned()
}

fn rows(list: &str) -> impl Iterator<Item = [&str; 3]> {
    list.lines().skip(1).filter_map(|line| {
        let cells: Vec<&str> = line.split('\t').collect();
        Some([*cells.first()?, *cells.get(1)?, *cells.get(2..)?.last()?])
    })
}

#[test]
fn no_golden_word_is_held_out() {
    let held_out: HashSet<&str> = rows(HELD_OUT).map(|[word, ..]| word).collect();
    let shared: Vec<&str> = rows(GOLDEN)
        .map(|[word, ..]| word)
        .filter(|word| held_out.contains(word))
        .collect();
    assert_eq!(shared, Vec::<&str>::new());
}

#[test]
fn every_held_out_row_names_its_source() {
    assert_eq!(
        HELD_OUT.lines().next(),
        Some("word\tsounds\treviewer\tdate\tsource")
    );
    let rows: Vec<_> = rows(HELD_OUT).collect();
    assert_eq!(rows.len(), 1000);
    assert_eq!(rows.len(), HELD_OUT.lines().count() - 1);
    assert!(rows.iter().all(|[_, _, source]| !source.is_empty()));
}

#[test]
fn the_held_out_list_parses() -> Result<(), Box<dyn Error>> {
    accuracy(&edeng_arb::phonemizer()?, HELD_OUT)?;
    Ok(())
}
