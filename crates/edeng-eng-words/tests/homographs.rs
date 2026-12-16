//! A word typed by a model says the reading of that type.

use std::error::Error;

use edeng::{Input, Model, Phonemizer, Sentence};

const LIST: &str = include_str!("../list/homographs.tsv");

#[derive(Debug)]
struct Always(String);

impl Model for Always {
    fn word_types(&self, words: &[&str]) -> Vec<Option<String>> {
        words.iter().map(|_| Some(self.0.clone())).collect()
    }
}

fn read(engine: &Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    let joined = texts.join(" ");
    joined.strip_suffix('.').unwrap_or(&joined).to_string()
}

fn typed(kind: &str) -> Result<Phonemizer, Box<dyn Error>> {
    let model = Box::new(Always(kind.to_string()));
    Ok(edeng_eng_words::phonemizer()?.with_model(model))
}

fn conditioned(row: &str) -> Option<(&str, &str, &str)> {
    let mut cells = row.split('\t');
    let word = cells.next()?;
    let ipa = cells.next()?.strip_prefix('/')?.strip_suffix('/')?;
    let kind = cells.nth(1)?.strip_prefix("type=")?;
    Some((word, ipa, kind))
}

#[test]
fn every_conditioned_row_is_said_for_its_type() -> Result<(), Box<dyn Error>> {
    let rows: Vec<_> = LIST.lines().skip(1).filter_map(conditioned).collect();
    assert!(rows.len() > 150, "{}", rows.len());
    for (word, want, kind) in rows {
        assert_eq!(read(&typed(kind)?, word), want, "{word} {kind}");
    }
    Ok(())
}

/// Word, noun and verb: the noun stresses the first syllable.
const STRESS_PAIRS: [(&str, &str, &str); 11] = [
    ("impact", "ˈɪmpækt", "ˌɪmpˈækt"),
    ("implant", "ˈɪmplˌænt", "ˌɪmplˈænt"),
    ("import", "ˈɪmpˌɔɹt", "ˌɪmpˈɔɹt"),
    ("incense", "ˈɪnsˌɛns", "ˌɪnsˈɛns"),
    ("incline", "ˈɪnklaɪn", "ˌɪnklˈaɪn"),
    ("increase", "ˈɪnkɹˌis", "ˌɪnkɹˈis"),
    ("insert", "ˈɪnsˌɝt", "ˌɪnsˈɝt"),
    ("insult", "ˈɪnsˌʌlt", "ˌɪnsˈʌlt"),
    ("intrigue", "ˈɪntɹiɡ", "ˌɪntɹˈiɡ"),
    ("invert", "ˈɪnvˌɝt", "ˌɪnvˈɝt"),
    ("invite", "ˈɪnvˌaɪt", "ˌɪnvˈaɪt"),
];

#[test]
fn a_noun_stresses_the_first_syllable_and_its_verb_the_second() -> Result<(), Box<dyn Error>> {
    let (noun, verb) = (typed("noun")?, typed("verb")?);
    for (word, as_noun, as_verb) in STRESS_PAIRS {
        assert_eq!(read(&noun, word), as_noun, "{word}");
        assert_eq!(read(&verb, word), as_verb, "{word}");
    }
    Ok(())
}

#[test]
fn a_word_of_another_type_or_of_none_says_its_listed_word() -> Result<(), Box<dyn Error>> {
    let plain = edeng_eng_words::phonemizer()?;
    for word in ["read", "lead", "record", "pasty", "rerelease"] {
        assert_eq!(read(&typed("other")?, word), read(&plain, word), "{word}");
    }
    assert_eq!(read(&plain, "read"), "ɹˈɛd");
    assert_eq!(read(&typed("present")?, "read"), "ɹˈid");
    assert_eq!(read(&plain, "pasty"), "pˈeɪsti");
    Ok(())
}
