//! The pack's sound set, examples and golden words.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};
use edeng_testkit::run_examples;

const GOLDEN: &str = include_str!("golden_words.tsv");

const VOWELS: [&str; 21] = [
    "iː", "ɪ", "ɛ", "æ", "ɑː", "ɒ", "ɔː", "ʊ", "uː", "ʌ", "ɜː", "ə", "i", "eɪ", "aɪ", "ɔɪ", "əʊ",
    "aʊ", "ɪə", "eə", "ʊə",
];

fn read(word: &str) -> Result<String, Box<dyn Error>> {
    Ok(read_with(&edeng_eng_gb::phonemizer()?, word))
}

fn read_with(engine: &Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let said: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    said.join(" ").trim_end_matches('.').to_owned()
}

#[test]
fn the_pack_declares_british_english_and_version_1() -> Result<(), Box<dyn Error>> {
    let manifest = edeng_eng_gb::MANIFEST;
    assert!(manifest
        .lines()
        .any(|line| line == r#"language = "eng-GB""#));
    assert_eq!(edeng_eng_gb::phonemizer()?.inventory().version, 1);
    Ok(())
}

#[test]
fn the_vowels_are_the_traditional_british_set() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let vowels: Vec<_> = engine
        .inventory()
        .vowels
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(vowels, VOWELS);
    Ok(())
}

#[test]
fn the_consonants_are_the_american_ones() -> Result<(), Box<dyn Error>> {
    let british = edeng_eng_gb::phonemizer()?;
    let american = edeng_eng::phonemizer()?;
    assert_eq!(
        british.inventory().consonants,
        american.inventory().consonants
    );
    Ok(())
}

#[test]
fn happy_and_cure_keep_their_own_vowels() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("happy")?, "hˈæpi");
    assert_eq!(read("sea")?, "sˈiː");
    assert_eq!(read("cure")?, "kjˈʊə");
    assert_eq!(read("force")?, "fˈɔːs");
    Ok(())
}

#[test]
fn an_r_that_no_vowel_follows_is_dropped() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("farm")?, "fˈɑːm");
    assert_eq!(read("her")?, "hˈɜː");
    assert_eq!(read("care")?, "kˈeə");
    assert_eq!(read("carry")?, "kˈæɹi");
    Ok(())
}

#[test]
fn every_example_of_the_pack_passes() -> Result<(), Box<dyn Error>> {
    let report = run_examples(&edeng_eng_gb::pack())?;
    assert!(report.checked > 0);
    assert_eq!(report.failures, []);
    Ok(())
}

#[test]
fn every_golden_word_matches_with_and_without_the_list() -> Result<(), Box<dyn Error>> {
    let rows: Vec<_> = GOLDEN
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once('\t'))
        .collect();
    assert!(!rows.is_empty() && rows.len() == GOLDEN.lines().count() - 1);
    let letters = Phonemizer::from_toml_named("language.toml", edeng_eng_gb::MANIFEST)?;
    for (word, want) in rows {
        assert_eq!(read(word)?, want, "{word}");
        assert_eq!(
            read_with(&letters, word),
            want,
            "{word} by the letter rules"
        );
    }
    Ok(())
}

#[test]
fn an_r_links_to_a_vowel_of_the_next_word_only() -> Result<(), Box<dyn Error>> {
    assert_eq!(read("far away")?, "fˈɑːɹ əwˈeɪ");
    assert_eq!(read("far gone")?, "fˈɑː ɡˈɒn");
    assert_eq!(read("far, away")?, "fˈɑː,əwˈeɪ");
    assert_eq!(read("far")?, "fˈɑː");
    Ok(())
}
