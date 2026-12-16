//! Refuses a record that breaks a rule of the word-list parser.

use std::str;

use super::read::{phoneme, record, Parts, Stored};
use super::respelling::Respellings;
use super::{Checks, Compiled, Fault, Table};
use crate::lexicon::{check_length, MAX_SAY_CHARS};
use crate::when::Terms;

/// The longest key, in bytes, that a record may hold. The loader refuses a
/// longer one.
const MAX_KEY_BYTES: usize = 192 * 192;
const UNEXPECTED: &str = "unexpected bytes";
const DAMAGED: &str = "the record is damaged";

/// What the checks need of one symbol of a list.
struct Symbol {
    vowel: bool,
    chars: usize,
}

/// A list, and what its records are checked against.
struct Checked<'a> {
    list: &'a Compiled,
    symbols: Vec<Symbol>,
    used: Vec<bool>,
    respellings: Respellings<'a>,
}

/// How far the records are read: where the last one ends, and its number.
#[derive(Clone, Copy)]
struct Place {
    at: usize,
    entry: usize,
}

/// One record, and where it ends.
struct Record<'a> {
    key: &'a str,
    terms: Terms<'a>,
    rank: usize,
    say: Stored<'a>,
    end: usize,
}

/// Checks the exact table, then the folded one. The first record starts at
/// `start`, and no byte follows the last one.
pub(super) fn records(list: &Compiled, checks: &Checks<'_>, start: usize) -> Result<(), Fault> {
    let first = Place {
        at: start,
        entry: 0,
    };
    let mut checked = Checked::new(list, checks);
    let exact = checked.table((list.exact, true), first)?;
    let folded = checked.table((list.folded, false), exact)?;
    if folded.at != list.bytes.len() {
        return Err(Fault::file(UNEXPECTED));
    }
    checked.unused().map_or(Ok(()), |symbol| {
        Err(Fault::file(format!(
            "symbol `{symbol}` is used by no entry"
        )))
    })
}

impl<'a> Checked<'a> {
    fn new(list: &'a Compiled, checks: &Checks<'a>) -> Self {
        let symbols = list.symbols.iter().map(|symbol| Symbol {
            vowel: checks.sounds.is_vowel(symbol),
            chars: symbol.chars().count(),
        });
        Self {
            list,
            symbols: symbols.collect(),
            used: vec![false; list.symbols.len()],
            respellings: Respellings::new(checks.fold_table),
        }
    }

    /// `capitals` is true for the exact table, whose keys each hold an
    /// uppercase letter. The keys of the folded table are in lowercase.
    fn table(
        &mut self,
        (table, capitals): (Table, bool),
        mut place: Place,
    ) -> Result<Place, Fault> {
        let mut last: Option<(&str, Terms<'_>)> = None;
        let mut run = Run::default();
        for index in 0..table.count {
            place.entry += 1;
            let fault = |message| Fault::entry(place.entry, message);
            let record = self.record(table, index, place.at).map_err(fault)?;
            if let Some(message) = key_fault(record.key, last, capitals, record.terms) {
                return Err(fault(message.into()));
            }
            if last.is_none_or(|(key, _)| key != record.key) {
                run.close()?;
            }
            let when = record.terms.to_when();
            if let Some(message) = when.fault(&self.list.fold_table) {
                return Err(fault(message));
            }
            run.add(place.entry, record.rank, when.always());
            self.say(&record.say).map_err(fault)?;
            crate::steps::add(record.end - place.at);
            place.at = record.end;
            last = Some((record.key, record.terms));
        }
        run.close()?;
        Ok(place)
    }

    fn unused(&self) -> Option<&'a str> {
        let unused = self.used.iter().position(|&used| !used)?;
        self.list.symbols.get(unused).map(String::as_str)
    }

    fn record(&self, table: Table, index: usize, at: usize) -> Result<Record<'a>, String> {
        let damaged = || DAMAGED.to_string();
        let mut cursor = record(&self.list.bytes, table, index).ok_or_else(damaged)?;
        if cursor.at() != at {
            return Err(UNEXPECTED.into());
        }
        let key = cursor.key().and_then(|key| str::from_utf8(key).ok());
        let key = key.ok_or_else(damaged)?;
        let terms = cursor.terms().ok_or_else(damaged)?;
        let rank = cursor.rank().ok_or_else(damaged)?;
        let say = cursor.stored().ok_or_else(damaged)?;
        let end = cursor.at();
        Ok(Record {
            key,
            terms,
            rank,
            say,
            end,
        })
    }

    fn say(&mut self, say: &Stored<'_>) -> Result<(), String> {
        let fault = match *say {
            Stored::Respelling(text) => check_length("say", text, MAX_SAY_CHARS)
                .err()
                .or_else(|| self.respellings.fault(text)),
            Stored::Phonemes(parts) => ipa_fault(&self.tally(parts).ok_or(DAMAGED)?),
        };
        fault.map_or(Ok(()), Err)
    }

    /// `None` when a code has a stress value above 2 or names no symbol.
    fn tally(&mut self, parts: Parts<'_>) -> Option<Tally> {
        let mut tally = Tally::default();
        for codes in parts.codes() {
            let mut count = 0;
            for code in codes {
                let (stress, index) = phoneme(code)?;
                tally.add(self.symbols.get(index)?, stress.is_some());
                *self.used.get_mut(index)? = true;
                count += 1;
            }
            tally.parts += 1;
            tally.empty |= count == 0;
        }
        Some(tally)
    }
}

/// What an IPA reading holds.
#[derive(Default)]
struct Tally {
    parts: usize,
    empty: bool,
    stressed_consonant: bool,
    /// The characters of the phonemes and their stress marks.
    chars: usize,
}

impl Tally {
    fn add(&mut self, symbol: &Symbol, stressed: bool) {
        self.stressed_consonant |= stressed && !symbol.vowel;
        self.chars += symbol.chars + usize::from(stressed);
    }
}

/// The readings of one key, as the records number them.
#[derive(Default)]
struct Run {
    /// The rank and the entry of each record.
    ranked: Vec<(usize, usize)>,
    always: Option<usize>,
}

impl Run {
    fn add(&mut self, entry: usize, rank: usize, always: bool) {
        self.ranked.push((rank, entry));
        if always {
            self.always = Some(rank);
        }
    }

    /// Ends the run. The ranks have to number the readings from 0 in the order
    /// of the file, and a reading that always holds has to come last.
    fn close(&mut self) -> Result<(), Fault> {
        crate::steps::add(self.ranked.len());
        self.ranked.sort_unstable();
        let always = self.always.take();
        let ranked = std::mem::take(&mut self.ranked);
        let numbered = ranked.iter().map(|&(rank, _)| rank).eq(0..ranked.len());
        let Some(&(last, entry)) = ranked.last() else {
            return Ok(());
        };
        if !numbered {
            return Err(Fault::entry(entry, "keys are not in order"));
        }
        match always {
            Some(rank) if rank != last => Err(Fault::entry(
                entry,
                "a reading follows one that always holds",
            )),
            _ => Ok(()),
        }
    }
}

/// `last` is the key and condition of the record before. A key repeats for
/// each reading of a word, in the order of the conditions, and the loader lets
/// none repeat a condition.
fn key_fault(
    key: &str,
    last: Option<(&str, Terms<'_>)>,
    capitals: bool,
    terms: Terms<'_>,
) -> Option<&'static str> {
    if key.is_empty() || key.len() > MAX_KEY_BYTES {
        return Some("bad key length");
    }
    if last.is_some_and(|last| last >= (key, terms)) {
        return Some("keys are not in order");
    }
    let lowercase = |c: char| c.to_lowercase().eq([c]);
    let placed = if capitals {
        key.chars().any(|c| c.is_uppercase() || !lowercase(c))
    } else {
        key.chars().all(lowercase)
    };
    (!placed).then_some("key is in the wrong table")
}

fn ipa_fault(tally: &Tally) -> Option<String> {
    if tally.parts == 0 || tally.empty {
        Some("`say` has no phonemes".into())
    } else if tally.stressed_consonant {
        Some("stress on a consonant".into())
    } else {
        // The shortest `say` that gives these parts has two slashes and a
        // space between parts.
        let long = tally.chars + tally.parts + 1 > MAX_SAY_CHARS;
        long.then(|| format!("`say` is longer than {MAX_SAY_CHARS} characters"))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::iter;

    use crate::compiled::{write::encode, Compiled, Image};
    use crate::lexicon::{Listed, Say, Sorted};
    use crate::when::When;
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
        let owned = rows.iter().map(|(key, say)| Listed {
            key: key.to_string(),
            when: When::default(),
            rank: 0,
            say: say.clone(),
        });
        owned.collect()
    }

    fn image(exact: &[(&str, Say)], folded: &[(&str, Say)]) -> Result<Image, LoadError> {
        let (exact, folded) = (entries(exact), entries(folded));
        let says = exact.iter().chain(&folded).map(|listed| &listed.say);
        let used: BTreeSet<&str> = says.flat_map(Say::symbols).collect();
        Ok(Image {
            fingerprint: engine()?.fingerprint(),
            symbols: used.into_iter().map(str::to_string).collect(),
            exact,
            folded,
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
        set(&mut newer, 4, 3);
        let message = "format version 3 is not supported";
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

    fn after(prev: &str) -> When {
        When {
            prev: Some(prev.into()),
            ..When::default()
        }
    }

    /// The readings of `rows`, given in the order of the file, as a compiled
    /// list stores them.
    fn stored(rows: Vec<(&str, When)>) -> Sorted {
        let mut seen: Vec<&str> = Vec::new();
        let mut listed = Vec::new();
        for (key, when) in rows {
            let rank = seen.iter().filter(|&&earlier| earlier == key).count();
            seen.push(key);
            listed.push(Listed {
                key: key.to_string(),
                when,
                rank,
                say: ipa(1),
            });
        }
        listed.sort_by(|a, b| a.key.cmp(&b.key).then_with(|| a.when.cmp(&b.when)));
        listed
    }

    /// The fault of a list whose folded entries are `rows`, of one symbol.
    fn readings(rows: Vec<(&str, When)>) -> Result<Found, LoadError> {
        let mut list = image(&[], &[])?;
        list.symbols = vec!["a".into()];
        list.folded = stored(rows);
        fault(&encode(&list))
    }

    #[test]
    fn the_ranks_of_a_key_number_its_readings_from_zero() -> Result<(), LoadError> {
        for (first, second) in [(0, 2), (1, 1), (1, 2)] {
            let mut list = image(&[], &[])?;
            list.symbols = vec!["a".into()];
            list.folded = stored(vec![("ka", after("ka")), ("ka", after("ta"))]);
            for (listed, rank) in list.folded.iter_mut().zip([first, second]) {
                listed.rank = rank;
            }
            assert_eq!(fault(&encode(&list))?, of_entry(2, "keys are not in order"));
        }
        Ok(())
    }

    #[test]
    fn a_key_repeats_for_each_condition_up_to_one_that_always_holds() -> Result<(), LoadError> {
        let run = vec![
            ("ka", after("ta")),
            ("ka", after("ka")),
            ("ka", When::default()),
        ];
        assert_eq!(readings(run)?, None);
        Ok(())
    }

    #[test]
    fn nothing_follows_a_reading_that_always_holds() -> Result<(), LoadError> {
        let run = vec![("ka", When::default()), ("ka", after("ta"))];
        let message = "a reading follows one that always holds";
        assert_eq!(readings(run)?, of_entry(2, message));
        Ok(())
    }

    #[test]
    fn a_condition_is_not_stored_twice() -> Result<(), LoadError> {
        let run = vec![("ka", after("ta")), ("ka", after("ta"))];
        assert_eq!(readings(run)?, of_entry(2, "keys are not in order"));
        Ok(())
    }

    #[test]
    fn a_condition_is_not_stored_twice_in_a_run() -> Result<(), LoadError> {
        let run = vec![
            ("ka", after("ta")),
            ("ka", after("ka")),
            ("ka", after("ta")),
        ];
        assert_eq!(readings(run)?, of_entry(3, "keys are not in order"));
        let apart = vec![("ka", after("ta")), ("ta", after("ta"))];
        assert_eq!(readings(apart)?, None);
        Ok(())
    }

    #[test]
    fn a_condition_holds_words_as_folding_writes_them() -> Result<(), LoadError> {
        let message = "`prev` is not a folded word";
        assert_eq!(readings(vec![("ka", after("Ta"))])?, of_entry(1, message));
        assert_eq!(readings(vec![("ka", after("q"))])?, of_entry(1, message));
        let empty = "`prev` is empty or longer than 64 characters";
        assert_eq!(readings(vec![("ka", after(""))])?, of_entry(1, empty));
        Ok(())
    }

    #[test]
    fn a_condition_has_a_size_and_a_type_the_parser_can_give() -> Result<(), LoadError> {
        let long = "a".repeat(65);
        let empty = "`prev` is empty or longer than 64 characters";
        assert_eq!(readings(vec![("ka", after(&long))])?, of_entry(1, empty));
        assert_eq!(readings(vec![("ka", after(&long[..64]))])?, None);
        let kind = |kind: &str| When {
            kind: Some(kind.into()),
            ..When::default()
        };
        let message = "`type` is 1 to 16 of a to z, 0 to 9 and `_`";
        assert_eq!(readings(vec![("ka", kind("Noun"))])?, of_entry(1, message));
        assert_eq!(readings(vec![("ka", kind("noun"))])?, None);
        Ok(())
    }

    #[test]
    fn a_flag_byte_names_only_conditions_that_exist() -> Result<(), LoadError> {
        let mut bytes = encode(&image(&[], &[("ka", ipa(1))])?);
        let at = bytes.len() - 10;
        assert_eq!(bytes.get(at).copied(), Some(0));
        set(&mut bytes, at, 8);
        assert_eq!(fault(&bytes)?, of_entry(1, "the record is damaged"));
        Ok(())
    }

    #[test]
    fn a_key_has_a_length_the_parser_can_give() -> Result<(), LoadError> {
        let bad = of_entry(1, "bad key length");
        assert_eq!(folded("", ipa(1))?, bad);
        assert_eq!(folded(&"a".repeat(36_865), ipa(1))?, bad);
        assert_eq!(folded(&"a".repeat(36_864), ipa(1))?, None);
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
    fn an_exact_key_may_hold_a_titlecase_letter() -> Result<(), LoadError> {
        let titlecase = image(&[("\u{1F88}", ipa(1))], &[])?;
        assert_eq!(fault(&encode(&titlecase))?, None);
        assert_eq!(
            folded("\u{1F88}", ipa(1))?,
            of_entry(1, "key is in the wrong table")
        );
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
        let mut list = image(&[], &[("ka", missing)])?;
        list.symbols = vec!["a".into()];
        assert_eq!(fault(&encode(&list))?, damaged);
        let mut foreign = image(&[], &[])?;
        foreign.symbols = vec!["p".into()];
        let message = "symbol `p` is not in the inventory";
        assert_eq!(fault(&encode(&foreign))?, of_file(message));
        Ok(())
    }

    #[test]
    fn symbols_rise_strictly() -> Result<(), LoadError> {
        let row = Say::Phonemes(vec![part(&[("a", None), ("k", None)])]);
        for (first, second) in [("k", "a"), ("a", "a")] {
            let mut list = image(&[], &[("ka", row.clone())])?;
            list.symbols = vec![first.into(), second.into()];
            let message = format!("symbol `{second}` does not follow `{first}` in rising order");
            assert_eq!(fault(&encode(&list))?, of_file(&message));
        }
        Ok(())
    }

    #[test]
    fn a_symbol_is_used_by_an_entry() -> Result<(), LoadError> {
        let mut list = image(&[], &[("ka", ipa(1))])?;
        list.symbols = vec!["a".into(), "k".into()];
        let message = "symbol `k` is used by no entry";
        assert_eq!(fault(&encode(&list))?, of_file(message));
        Ok(())
    }

    #[test]
    fn a_symbol_at_any_index_is_used_by_an_entry() -> Result<(), LoadError> {
        let cases = [("a", ["k", "t"]), ("k", ["a", "t"])];
        for (unused, used) in cases {
            let sound = |symbol: &str| Say::Phonemes(vec![part(&[(symbol, None)])]);
            let rows = [("ka", sound(used[0])), ("ta", sound(used[1]))];
            let mut list = image(&[], &rows)?;
            list.symbols = vec!["a".into(), "k".into(), "t".into()];
            let message = format!("symbol `{unused}` is used by no entry");
            assert_eq!(fault(&encode(&list))?, of_file(&message));
        }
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
        let with_k = Say::Phonemes(vec![part(&[("k", None)])]);
        let rows = [("ka", ipa(1)), ("ta", with_k)];
        let mut bytes = encode(&image(&[], &rows)?);
        // Header (14 bytes), symbol section (6 bytes for this image), two table
        // counts, the offset of the first record, then that of the second.
        let offset = 14 + 6 + 4 + 4 + 4;
        let second = bytes.get(offset).copied().unwrap_or_default();
        set(&mut bytes, offset, second + 1);
        bytes.insert(second.into(), 0);
        assert_eq!(fault(&bytes)?, of_entry(2, "unexpected bytes"));
        Ok(())
    }
}
