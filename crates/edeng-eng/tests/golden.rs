//! The golden list, the pack's examples and ordinary spellings.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};
use edeng_testkit::run_examples;

const GOLDEN: &str = include_str!("golden_words.tsv");

fn read(engine: &Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    let joined = texts.join(" ");
    joined.strip_suffix('.').unwrap_or(&joined).to_string()
}

#[test]
fn a_stem_that_ends_in_i_keeps_it_before_ing() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let got = ["skiing", "trying", "tried"].map(|word| read(&engine, word));
    assert_eq!(got, ["skˈɪɪŋ", "tɹˈaɪɪŋ", "tɹˈaɪd"]);
    Ok(())
}

#[test]
fn every_golden_word_matches() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let rows = GOLDEN.lines().skip(1);
    let differs: Vec<String> = rows
        .filter_map(|row| {
            let mut cells = row.split('\t');
            let (word, want) = (cells.next()?, cells.next()?);
            let got = read(&engine, word);
            (got != want).then(|| format!("{word}: got {got} want {want}"))
        })
        .collect();
    assert_eq!(differs, Vec::<String>::new());
    Ok(())
}

#[test]
fn regular_spellings_outside_the_golden_list_are_read() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let words = [
        ("don't", "dˈɑnt"),
        ("it’s", "ˈɪts"),
        ("she", "ʃˈi"),
        ("we", "wˈi"),
        ("try", "tɹˈaɪ"),
        ("why", "wˈaɪ"),
        ("fizz", "fˈɪz"),
        ("hiccup", "hˈɪkʌp"),
        ("very", "vˈɛɹi"),
        ("story", "stˈɔɹi"),
        ("her", "hˈɝ"),
        ("away", "əwˈeɪ"),
        ("blue", "blˈu"),
        ("tie", "tˈaɪ"),
        ("toe", "tˈoʊ"),
        ("page", "pˈeɪdʒ"),
        ("title", "tˈaɪtəl"),
        ("noble", "nˈoʊbəl"),
        ("pew", "pjˈu"),
        ("he's", "hˈis"),
        ("she'll", "ʃˈil"),
        ("fringe", "fɹˈɪndʒ"),
    ];
    let got: Vec<(&str, String)> = words
        .iter()
        .map(|(word, _)| (*word, read(&engine, word)))
        .collect();
    let want: Vec<(&str, String)> = words
        .iter()
        .map(|(word, sounds)| (*word, (*sounds).to_string()))
        .collect();
    assert_eq!(got, want);
    Ok(())
}

#[test]
fn every_example_of_the_pack_passes() -> Result<(), Box<dyn Error>> {
    let report = run_examples(&edeng_eng::pack())?;
    assert!(report.checked > 0);
    assert_eq!(report.failures, []);
    Ok(())
}
