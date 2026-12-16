//! Checks the form of the golden and held-out lists.

use std::collections::BTreeSet;
use std::error::Error;

use edeng_testkit::{accuracy, Accuracy};

const GOLDEN: &str = include_str!("golden_words.tsv");
const HELD_OUT: &str = include_str!("held_out.tsv");

fn rows(list: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    list.lines().skip(1).map(|line| line.split('\t').collect())
}

fn words(list: &'static str) -> BTreeSet<&'static str> {
    rows(list).filter_map(|row| row.first().copied()).collect()
}

#[test]
fn each_golden_row_has_word_sounds_and_source() {
    assert_eq!(GOLDEN.lines().next(), Some("word\tsounds\tsource"));
    for row in rows(GOLDEN) {
        assert_eq!(row.len(), 3, "{row:?}");
        assert!(row.iter().all(|cell| !cell.is_empty()), "{row:?}");
    }
    assert_eq!(rows(GOLDEN).count(), 291);
}

#[test]
fn each_held_out_row_has_word_sounds_and_source() {
    let header = "word\tsounds\treviewer\tdate\tsource";
    assert_eq!(HELD_OUT.lines().next(), Some(header));
    for row in rows(HELD_OUT) {
        let filled: Vec<_> = row.iter().map(|cell| !cell.is_empty()).collect();
        assert_eq!(filled, [true, true, false, false, true], "{row:?}");
    }
}

#[test]
fn every_sound_of_the_lists_is_in_the_sound_set() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let letters = 'a'..='z';
    let keys = letters.clone().flat_map(move |a| {
        let pairs = ('a'..='z').map(move |b| format!("{a}{b}"));
        pairs.flat_map(|pair| ('a'..='z').map(move |c| format!("{pair}{c}")))
    });
    let sounds = rows(GOLDEN).chain(rows(HELD_OUT));
    let rows: String = keys
        .zip(sounds.filter_map(|row| row.get(1).copied()))
        .map(|(key, sounds)| format!("{key}\t/{sounds}/\t\n"))
        .collect();
    let source = format!("written\tsay\tnote\n{rows}");
    let errors = engine.parse_lexicon(&source).err().unwrap_or_default();
    assert!(errors.is_empty(), "{errors:?}");
    Ok(())
}

#[test]
fn no_word_is_listed_twice() {
    let listed = rows(GOLDEN).count() + rows(HELD_OUT).count();
    let distinct: BTreeSet<_> = words(GOLDEN).union(&words(HELD_OUT)).copied().collect();
    assert_eq!(distinct.len(), listed);
}

#[test]
fn the_held_out_list_has_1000_unreviewed_words() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    assert_eq!(accuracy(&engine, HELD_OUT)?, Accuracy::new(0, 0));
    assert_eq!(words(HELD_OUT).len(), 1000);
    Ok(())
}
