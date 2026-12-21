//! The pack's examples, golden words and held-out list.

use std::error::Error;

use edeng::{Input, Sentence};
use edeng_testkit::{accuracy, run_examples};

const GOLDEN: &str = include_str!("golden_words.tsv");
const HELD_OUT: &str = include_str!("held_out.tsv");

#[test]
fn every_example_of_the_pack_passes() -> Result<(), Box<dyn Error>> {
    let report = run_examples(&edeng_template::pack())?;
    assert!(report.checked > 0);
    assert_eq!(report.failures, []);
    Ok(())
}

#[test]
fn every_golden_word_matches() -> Result<(), Box<dyn Error>> {
    let engine = edeng_template::phonemizer()?;
    let rows: Vec<_> = GOLDEN
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t'))
        .collect();
    assert!(!rows.is_empty() && rows.len() == GOLDEN.lines().count() - 1);
    for (word, want) in rows {
        let out = engine.phonemize(&Input::text(word));
        let said: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
        assert_eq!(said.join(" ").trim_end_matches('.'), want, "{word}");
    }
    Ok(())
}

#[test]
fn the_held_out_list_parses() -> Result<(), Box<dyn Error>> {
    let engine = edeng_template::phonemizer()?;
    let score = accuracy(&engine, HELD_OUT)?;
    println!("held out: {} wrong of {}", score.errors, score.reviewed);
    Ok(())
}
