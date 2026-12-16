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
    assert_eq!(got, ["skˈiɪŋ", "tɹˈaɪɪŋ", "tɹˈaɪd"]);
    Ok(())
}

#[test]
fn every_golden_word_matches() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let lines: Vec<&str> = GOLDEN.lines().skip(1).collect();
    let cells = |row: &'static str| {
        let mut cells = row.split('\t');
        Some((cells.next()?, cells.next()?))
    };
    let rows: Vec<_> = lines.iter().copied().filter_map(cells).collect();
    assert!(!rows.is_empty() && rows.len() == lines.len());
    let differs: Vec<String> = rows
        .into_iter()
        .filter_map(|(word, want)| {
            let got = read(&engine, word);
            (got != want).then(|| format!("{word}: got {got} want {want}"))
        })
        .collect();
    assert_eq!(differs, Vec::<String>::new());
    Ok(())
}

#[test]
fn an_s_after_a_silent_e_stays_voiceless() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let words = ["kate's", "wife's", "state's", "hope's", "jake's"];
    let voiced: Vec<String> = words
        .iter()
        .map(|word| read(&engine, word))
        .filter(|said| !said.ends_with('s'))
        .collect();
    assert_eq!(voiced, Vec::<String>::new());
    Ok(())
}

#[test]
fn the_word_before_an_s_is_read_as_a_word_of_its_own() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let got = [
        "Kate's", "wife's", "hope's", "page's", "home’s", "it's", "he's",
    ]
    .map(|word| read(&engine, word));
    let want = [
        "kˈeɪts",
        "wˈaɪfs",
        "hˈoʊps",
        "pˈeɪdʒəz",
        "hˈoʊmz",
        "ˈɪts",
        "hˈiz",
    ];
    assert_eq!(got, want);
    Ok(())
}

#[test]
fn a_stem_that_ends_in_i_keeps_it_before_ed() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let got = ["skied", "taxied", "tried", "carried"].map(|word| read(&engine, word));
    assert_eq!(got, ["skˈid", "tˈæksid", "tɹˈaɪd", "kˈæɹid"]);
    Ok(())
}

#[test]
fn regular_spellings_outside_the_golden_list_are_read() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let words = [
        ("don't", "dˈoʊnt"),
        ("won’t", "wˈoʊnt"),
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
        ("he's", "hˈiz"),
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
