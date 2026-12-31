//! A listed word says its entry.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};
use edeng_testkit::{conditional, optional_list, rows};

const LIST: &str = include_str!("../list/words.tsv");
const VOLUNTEERS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/list/volunteers.tsv");
const LIMIT: usize = 10 * 1024 * 1024;

fn read(engine: &Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    let joined = texts.join(" ");
    joined.strip_suffix('.').unwrap_or(&joined).to_string()
}

fn entry(row: &str) -> Option<(&str, &str)> {
    let mut cells = row.split('\t');
    let word = cells.next()?;
    let ipa = cells.next()?.strip_prefix('/')?.strip_suffix('/')?;
    Some((word, ipa))
}

/// How `row` differs from what the engine says. A respelling names no sounds to compare.
fn fault(engine: &Phonemizer, place: &str, row: &str) -> Option<String> {
    let (word, want) = entry(row)?;
    if conditional(row) {
        return None;
    }
    let got = read(engine, word);
    (got != want).then(|| format!("{place}: {word}: got {got} want {want}"))
}

#[test]
fn every_listed_word_says_its_entry() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_words::phonemizer()?;
    let entries = LIST.lines().skip(1).filter_map(entry).count();
    assert!(entries > 100_000, "{entries}");
    assert_eq!(entries, LIST.lines().count() - 1);
    let volunteered = optional_list(VOLUNTEERS)?.unwrap_or_default();
    let differs: Vec<String> = rows("words.tsv", LIST)
        .chain(rows("volunteers.tsv", &volunteered))
        .filter_map(|(place, row)| fault(&engine, &place, row))
        .take(20)
        .collect();
    assert_eq!(differs, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_volunteer_row_with_sounds_is_checked_unless_it_has_a_condition() -> Result<(), Box<dyn Error>>
{
    let engine = edeng_eng_words::phonemizer()?;
    let found = |row| fault(&engine, "volunteers.tsv:2", row).is_some();
    assert!(found("colonel\t/ə/\t"));
    assert!(found("colonel\t/ə/\t\t"));
    assert!(!found("colonel\t/ə/\t\tprev=to"));
    assert!(!found("colonel\tkernel\t"));
    Ok(())
}

#[test]
fn a_listed_word_is_found_in_lower_title_and_upper_case() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_words::phonemizer()?;
    let got = ["colonel", "Colonel", "COLONEL", "don’t"].map(|word| read(&engine, word));
    assert_eq!(got, ["kˈɝnəl", "kˈɝnəl", "kˈɝnəl", "dˈoʊnt"]);
    Ok(())
}

#[test]
fn a_listed_word_with_inner_capitals_says_its_entry() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_words::phonemizer()?;
    for word in ["McDonald", "YouTube", "iPhone", "eBay"] {
        let lower = word.to_lowercase();
        assert_eq!(read(&engine, word), read(&engine, &lower), "{word}");
    }
    Ok(())
}

#[test]
fn an_unlisted_suffixed_word_keeps_the_sound_of_its_listed_stem() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_words::phonemizer()?;
    for (word, stem, ending) in [
        ("podcasters", "podcaster", "z"),
        ("hashtags", "hashtag", "z"),
        ("YouTubes", "youtube", "z"),
    ] {
        let want = format!("{}{ending}", read(&engine, stem));
        assert_eq!(read(&engine, word), want, "{word}");
    }
    Ok(())
}

#[test]
fn the_compiled_list_stays_under_10_mb() -> Result<(), Box<dyn Error>> {
    let compiled = edeng_eng::phonemizer()?.compile_lexicon(LIST);
    let bytes = compiled.map_err(|errors| format!("{:?}", errors.first()))?;
    assert!(bytes.len() < LIMIT, "{}", bytes.len());
    Ok(())
}
