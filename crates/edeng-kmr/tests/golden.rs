//! Golden words of the Kurmanji pack: letters, sounds and stress.

use edeng::{Input, LoadError, Phonemizer};

const WORDS: &str = include_str!("golden_words.tsv");
const STRESS: &str = include_str!("golden_stress.tsv");

#[test]
fn stress_golden_matches() -> Result<(), LoadError> {
    let engine = edeng_kmr::phonemizer()?;
    let rows: Vec<_> = STRESS.lines().filter_map(|l| l.split_once('\t')).collect();
    assert!(!rows.is_empty() && rows.len() == STRESS.lines().count());
    let differs = rows.into_iter().filter_map(|(text, want)| {
        let out = engine.phonemize(&Input::text(text));
        let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
        let got = plain(&texts.join(" "));
        (got != want).then_some(text)
    });
    assert_eq!(differs.collect::<Vec<_>>(), Vec::<&str>::new());
    Ok(())
}

fn without_stress(phonemes: &str) -> String {
    phonemes.replace(['ˈ', 'ˌ'], "")
}

fn plain(phonemes: &str) -> String {
    let spaced = phonemes.replace([',', '.', '?', '!'], " ");
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn read(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
    without_stress(&plain(&texts.join(" ")))
}

fn mismatches(rows: &[(&str, &str)]) -> Result<Vec<String>, LoadError> {
    let engine = edeng_kmr::phonemizer()?;
    let differs = rows.iter().filter_map(|(word, want)| {
        let (got, want) = (read(&engine, word), without_stress(want));
        (got != want).then(|| format!("{word}: got {got} want {want}"))
    });
    Ok(differs.collect())
}

#[test]
fn words_match_exactly() -> Result<(), LoadError> {
    let engine = edeng_kmr::phonemizer()?;
    let rows: Vec<_> = WORDS.lines().filter_map(|l| l.split_once('\t')).collect();
    assert!(!rows.is_empty() && rows.len() == WORDS.lines().count());
    let differs = rows.into_iter().filter_map(|(word, want)| {
        let out = engine.phonemize(&Input::text(word));
        let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
        let got = plain(&texts.join(" "));
        (got != want).then(|| format!("{word}: got {got} want {want}"))
    });
    assert_eq!(differs.collect::<Vec<_>>(), Vec::<String>::new());
    Ok(())
}

#[test]
fn words_match_without_stress() -> Result<(), LoadError> {
    let rows: Vec<_> = WORDS.lines().filter_map(|l| l.split_once('\t')).collect();
    assert_eq!(rows.len(), WORDS.lines().count());
    assert_eq!(mismatches(&rows)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn r_flaps_between_vowels_inside_the_stem_only() -> Result<(), LoadError> {
    let rows = [
        ("pori", "poɾɪ"),
        ("paru", "paɾʊ"),
        ("bareb", "baɾɛb"),
        ("para", "para"),
        ("parê", "pare"),
        ("pro", "pro"),
    ];
    assert_eq!(mismatches(&rows)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn r_before_the_plural_suffix_is_a_trill_but_flaps_before_a_stripped_outer_suffix(
) -> Result<(), LoadError> {
    let rows = [("baran", "baran"), ("baranê", "baɾane")];
    assert_eq!(mismatches(&rows)?, Vec::<String>::new());
    Ok(())
}

const FOLDED: &[(&str, &str)] = &[
    ("Qur'anê", "qʊrane"),
    ("Qur’anê", "qʊrane"),
    ("s\u{327}ev", "ʃɛv"),
    ("ß æ a", "a"),
    ("ß-a aß", "a a"),
    ("é ı ł ø", "ɛ ɪ le o"),
    (
        "a\u{ad}b a\u{200c}b a\u{200d}b a\u{200b}b \u{feff}ab",
        "ab ab ab ab ab",
    ),
    ("a?B", "a be"),
    ("ew-anji", "eʊanʒɪ"),
];

#[test]
fn folding_and_the_apostrophe() -> Result<(), LoadError> {
    assert_eq!(mismatches(FOLDED)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_part_without_sounds_leaves_no_space() -> Result<(), LoadError> {
    let engine = edeng_kmr::phonemizer()?;
    let out = engine.phonemize(&Input::text("aΩ b"));
    let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
    assert_eq!(texts, ["a bˈe."]);
    Ok(())
}

#[test]
fn symbols_without_a_letter_are_skipped_not_words() -> Result<(), LoadError> {
    let engine = edeng_kmr::phonemizer()?;
    let out = engine.phonemize(&Input::text("ez ❤️"));
    assert_eq!(out.skipped.len(), 1, "{:?}", out.skipped);
    assert_eq!(read(&engine, "ez ❤️"), "ɛz");
    let silent = engine.phonemize(&Input::text("a\u{ad} \u{200b} b\u{feff}"));
    assert_eq!(silent.skipped, []);
    Ok(())
}
