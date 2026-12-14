//! Refuses a record that breaks a rule of the word-list parser.

use std::str;

use super::read::record;
use super::{Checks, Compiled, Fault, Table};
use crate::lexicon::{check_length, respelling_fault, Say, MAX_SAY_CHARS};
use crate::load::Sounds;
use crate::{Part, Phoneme};

/// The longest key a written word can give.
const MAX_KEY_BYTES: usize = 8192;
const UNEXPECTED: &str = "unexpected bytes";

/// How far the records are read: where the last one ends, and its number.
#[derive(Clone, Copy)]
struct Place {
    at: usize,
    entry: usize,
}

/// One record, and where it ends.
struct Record<'a> {
    key: &'a str,
    say: Say,
    end: usize,
}

/// Checks the records of one table and then the other. Each one starts where
/// the last one ended, from `start` to the end of the list.
pub(super) fn records(list: &Compiled, checks: &Checks<'_>, start: usize) -> Result<(), Fault> {
    let first = Place {
        at: start,
        entry: 0,
    };
    let exact = table_records(list, checks, (list.exact, true), first)?;
    let folded = table_records(list, checks, (list.folded, false), exact)?;
    if folded.at == list.bytes.len() {
        Ok(())
    } else {
        Err(Fault::file(UNEXPECTED))
    }
}

/// `capitals` is whether the keys of `table` are those with an uppercase letter.
fn table_records(
    list: &Compiled,
    checks: &Checks<'_>,
    (table, capitals): (Table, bool),
    mut place: Place,
) -> Result<Place, Fault> {
    let mut last = None;
    for index in 0..table.count {
        place.entry += 1;
        let fault = |message| Fault::entry(place.entry, message);
        let record = decoded(list, table, index, place.at).map_err(fault)?;
        check(&record, last, capitals, checks).map_err(fault)?;
        (last, place.at) = (Some(record.key), record.end);
    }
    Ok(place)
}

fn decoded(list: &Compiled, table: Table, index: usize, at: usize) -> Result<Record<'_>, String> {
    let damaged = || "the record is damaged".to_string();
    let mut cursor = record(&list.bytes, table, index).ok_or_else(damaged)?;
    if cursor.at() != at {
        return Err(UNEXPECTED.into());
    }
    let key = cursor.key().and_then(|key| str::from_utf8(key).ok());
    let key = key.ok_or_else(damaged)?;
    let say = cursor.say(&list.symbols).ok_or_else(damaged)?;
    let end = cursor.at();
    Ok(Record { key, say, end })
}

fn check(
    record: &Record<'_>,
    last: Option<&str>,
    capitals: bool,
    checks: &Checks<'_>,
) -> Result<(), String> {
    if let Some(fault) = key_fault(record.key, last, capitals) {
        return Err(fault.into());
    }
    say_fault(&record.say, checks).map_or(Ok(()), Err)
}

fn key_fault(key: &str, last: Option<&str>, capitals: bool) -> Option<&'static str> {
    if key.is_empty() || key.len() > MAX_KEY_BYTES {
        return Some("bad key length");
    }
    if last.is_some_and(|last| last >= key) {
        return Some("keys are not in order");
    }
    let placed = if capitals {
        key.chars().any(char::is_uppercase)
    } else {
        key.chars().all(|c| c.to_lowercase().eq([c]))
    };
    (!placed).then_some("key is in the wrong table")
}

fn say_fault(say: &Say, checks: &Checks<'_>) -> Option<String> {
    match say {
        Say::Respelling(text) => check_length("say", text, MAX_SAY_CHARS)
            .err()
            .or_else(|| respelling_fault(text, checks.fold_table)),
        Say::Phonemes(parts) => ipa_fault(parts, &checks.sounds),
    }
}

fn ipa_fault(parts: &[Part], sounds: &Sounds<'_>) -> Option<String> {
    let mut phonemes = parts.iter().flat_map(|part| &part.phonemes);
    let stressed = |p: &Phoneme| p.stress.is_some() && !sounds.is_vowel(&p.symbol);
    if parts.is_empty() || parts.iter().any(|part| part.phonemes.is_empty()) {
        Some("`say` has no phonemes".into())
    } else if phonemes.any(stressed) {
        Some("stress on a consonant".into())
    } else {
        let long = written_length(parts) > MAX_SAY_CHARS;
        long.then(|| format!("`say` is longer than {MAX_SAY_CHARS} characters"))
    }
}

/// The characters of the shortest IPA `say` that gives `parts`: two slashes,
/// a space between parts, and a mark for each stress.
fn written_length(parts: &[Part]) -> usize {
    let phonemes = parts.iter().flat_map(|part| &part.phonemes);
    let sounds = phonemes.map(|p| p.symbol.chars().count() + usize::from(p.stress.is_some()));
    sounds.sum::<usize>() + parts.len() + 1
}

#[cfg(test)]
mod tests {
    use std::iter;

    use crate::compiled::{write::encode, Compiled, Image};
    use crate::lexicon::{Say, Sorted};
    use crate::{LoadError, Part, Phoneme, Phonemizer, Stress};

    const MANIFEST: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
pass = [{ type = "letters", rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
] }]

[inventory]
vowels = ["a", "e"]
consonants = ["k", "t"]

[fold]
alphabet = "aektxz"
map = { q = "k" }
"#;

    type Found = Option<(Option<usize>, String)>;

    fn engine() -> Result<Phonemizer, LoadError> {
        Phonemizer::from_toml_named("language.toml", MANIFEST)
    }

    fn part(sounds: &[(&str, Option<Stress>)]) -> Part {
        let phonemes = sounds.iter().map(|&(symbol, stress)| Phoneme {
            symbol: symbol.into(),
            stress,
        });
        Part {
            phonemes: phonemes.collect(),
        }
    }

    fn ipa(count: usize) -> Say {
        let parts = iter::repeat_with(|| part(&[("a", None)])).take(count);
        Say::Phonemes(parts.collect())
    }

    fn spelled(text: &str) -> Say {
        Say::Respelling(text.into())
    }

    fn entries(rows: &[(&str, Say)]) -> Sorted {
        let owned = rows.iter().map(|(key, say)| (key.to_string(), say.clone()));
        owned.collect()
    }

    fn image(exact: &[(&str, Say)], folded: &[(&str, Say)]) -> Result<Image, LoadError> {
        Ok(Image {
            fingerprint: engine()?.fingerprint(),
            symbols: vec!["a".into(), "k".into()],
            exact: entries(exact),
            folded: entries(folded),
        })
    }

    fn fault(bytes: &[u8]) -> Result<Found, LoadError> {
        let engine = engine()?;
        let error = Compiled::load(bytes, &engine.checks()).err();
        Ok(error.map(|fault| (fault.entry, fault.message)))
    }

    fn of_file(message: &str) -> Found {
        Some((None, message.to_string()))
    }

    fn of_entry(entry: usize, message: &str) -> Found {
        Some((Some(entry), message.to_string()))
    }

    /// The fault of a list whose one folded entry is `key` with `say`.
    fn folded(key: &str, say: Say) -> Result<Found, LoadError> {
        fault(&encode(&image(&[], &[(key, say)])?))
    }

    fn good() -> Result<Vec<u8>, LoadError> {
        let folded = [("ka", ipa(1)), ("ta", spelled("ka"))];
        Ok(encode(&image(&[("Ka", ipa(1))], &folded)?))
    }

    fn set(bytes: &mut [u8], at: usize, value: u8) {
        if let Some(byte) = bytes.get_mut(at) {
            *byte = value;
        }
    }

    #[test]
    fn a_good_image_loads() -> Result<(), LoadError> {
        assert_eq!(fault(&good()?)?, None);
        Ok(())
    }

    #[test]
    fn another_magic_or_version_is_refused() -> Result<(), LoadError> {
        let mut other = good()?;
        set(&mut other, 0, b'x');
        assert_eq!(fault(&other)?, of_file("not a compiled word list"));
        let mut newer = good()?;
        set(&mut newer, 4, 2);
        let message = "format version 2 is not supported";
        assert_eq!(fault(&newer)?, of_file(message));
        Ok(())
    }

    #[test]
    fn another_fingerprint_is_refused() -> Result<(), LoadError> {
        let mut stale = image(&[], &[])?;
        stale.fingerprint ^= 1;
        let message = "compiled for another fold table or inventory; compile it again";
        assert_eq!(fault(&encode(&stale))?, of_file(message));
        Ok(())
    }

    #[test]
    fn keys_rise_strictly() -> Result<(), LoadError> {
        for second in ["ka", "ta"] {
            let rows = [("ta", ipa(1)), (second, ipa(1))];
            let found = fault(&encode(&image(&[], &rows)?))?;
            assert_eq!(found, of_entry(2, "keys are not in order"));
        }
        Ok(())
    }

    #[test]
    fn a_key_has_a_length_the_parser_can_give() -> Result<(), LoadError> {
        let bad = of_entry(1, "bad key length");
        assert_eq!(folded("", ipa(1))?, bad);
        assert_eq!(folded(&"a".repeat(8193), ipa(1))?, bad);
        assert_eq!(folded(&"a".repeat(8192), ipa(1))?, None);
        Ok(())
    }

    #[test]
    fn a_key_is_in_the_table_its_capitals_name() -> Result<(), LoadError> {
        let wrong = of_entry(1, "key is in the wrong table");
        assert_eq!(folded("Ka", ipa(1))?, wrong);
        let exact = image(&[("ka", ipa(1))], &[])?;
        assert_eq!(fault(&encode(&exact))?, wrong);
        Ok(())
    }

    #[test]
    fn a_consonant_has_no_stress() -> Result<(), LoadError> {
        let say = Say::Phonemes(vec![part(&[("k", Some(Stress::Primary))])]);
        assert_eq!(folded("ka", say)?, of_entry(1, "stress on a consonant"));
        Ok(())
    }

    #[test]
    fn an_ipa_entry_has_phonemes_in_every_part() -> Result<(), LoadError> {
        let empty = of_entry(1, "`say` has no phonemes");
        assert_eq!(folded("ka", Say::Phonemes(Vec::new()))?, empty);
        assert_eq!(folded("ka", Say::Phonemes(vec![part(&[])]))?, empty);
        Ok(())
    }

    #[test]
    fn an_ipa_entry_is_no_longer_than_its_line_can_be() -> Result<(), LoadError> {
        let long = of_entry(1, "`say` is longer than 128 characters");
        assert_eq!(folded("ka", ipa(64))?, long);
        let mut parts = vec![part(&[("a", None)]); 62];
        parts.push(part(&[("a", Some(Stress::Secondary))]));
        assert_eq!(folded("ka", Say::Phonemes(parts))?, None);
        Ok(())
    }

    #[test]
    fn a_respelling_is_one_the_parser_accepts() -> Result<(), LoadError> {
        let cases = [
            ("a".repeat(129), "`say` is longer than 128 characters"),
            (String::new(), "`say` is empty"),
            (
                "a/k".into(),
                "`say` has a `/` but is not IPA, which starts and ends with one",
            ),
            ("aβ".into(), "`say` has `β`, which the pack cannot read"),
        ];
        for (text, message) in cases {
            assert_eq!(folded("ka", spelled(&text))?, of_entry(1, message));
        }
        Ok(())
    }

    #[test]
    fn a_phoneme_names_a_symbol_of_the_inventory() -> Result<(), LoadError> {
        let missing = Say::Phonemes(vec![part(&[("t", None)])]);
        let damaged = of_entry(1, "the record is damaged");
        assert_eq!(folded("ka", missing)?, damaged);
        let mut foreign = image(&[], &[])?;
        foreign.symbols = vec!["p".into()];
        let message = "symbol `p` is not in the inventory";
        assert_eq!(fault(&encode(&foreign))?, of_file(message));
        Ok(())
    }

    #[test]
    fn nothing_follows_the_last_record() -> Result<(), LoadError> {
        let mut longer = good()?;
        longer.push(0);
        assert_eq!(fault(&longer)?, of_file("unexpected bytes"));
        Ok(())
    }

    #[test]
    fn nothing_lies_between_two_records() -> Result<(), LoadError> {
        let rows = [("ka", ipa(1)), ("ta", ipa(1))];
        let mut bytes = encode(&image(&[], &rows)?);
        // 14 header, 6 symbols, two counts, then the offset of the second key.
        let offset = 14 + 6 + 4 + 4 + 4;
        let second = bytes.get(offset).copied().unwrap_or_default();
        set(&mut bytes, offset, second + 1);
        bytes.insert(second.into(), 0);
        assert_eq!(fault(&bytes)?, of_entry(2, "unexpected bytes"));
        Ok(())
    }
}
