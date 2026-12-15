//! A compiled list reads every text as its source does.

mod synthetic;

use std::collections::BTreeMap;
use std::error::Error;

use edeng::{Input, Phonemization, Phonemizer};
use proptest::prelude::*;
use synthetic::{compiled, parsed};

const LETTERS: [char; 6] = ['a', 'e', 'k', 't', 'q', 'x'];
const SOUNDS: [char; 4] = ['a', 'e', 'k', 't'];

fn letters(of: &'static [char], count: std::ops::Range<usize>) -> impl Strategy<Value = String> {
    let chosen = prop::collection::vec(prop::sample::select(of), count);
    chosen.prop_map(|all| all.into_iter().collect())
}

/// A written word, sometimes capitalised, sometimes with an apostrophe.
fn written() -> impl Strategy<Value = String> {
    let parts = (letters(&LETTERS, 1..4), any::<bool>(), 0..3usize);
    parts.prop_map(|(word, capital, apostrophe)| {
        let mut word = match apostrophe {
            0 => format!("{word}'a"),
            _ => word,
        };
        if capital {
            word = capitalised(&word);
        }
        word
    })
}

fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    let first = chars.next().into_iter().flat_map(char::to_uppercase);
    first.chain(chars).collect()
}

/// IPA between slashes, or a respelling.
fn say() -> impl Strategy<Value = String> {
    let ipa = letters(&SOUNDS, 1..5).prop_map(|sounds| format!("/{sounds}/"));
    prop_oneof![ipa, letters(&LETTERS, 1..4)]
}

/// Rows that the parser accepts: no word twice, after folding for a word with
/// no capital.
fn rows() -> impl Strategy<Value = Vec<(String, String)>> {
    let row = (written(), say());
    prop::collection::vec(row, 1..12).prop_map(|rows| {
        let mut once = BTreeMap::new();
        for (word, say) in rows {
            let folded = match word.chars().any(char::is_uppercase) {
                true => word.clone(),
                false => word.replace('q', "k"),
            };
            once.insert(folded, (word, say));
        }
        once.into_values().collect()
    })
}

fn table(rows: &[(String, String)]) -> String {
    let lines = rows.iter().map(|(word, say)| format!("{word}\t{say}\n"));
    lines.collect()
}

/// A listed word, or a text close to one.
fn text(word: &str, other: &str, form: u8) -> String {
    match form {
        0 => word.to_string(),
        1 => word.to_uppercase(),
        2 => word.to_lowercase(),
        3 => capitalised(word),
        4 => format!("{word}-{other}"),
        5 => format!("{word}{}", capitalised(other)),
        _ => format!("{word}t"),
    }
}

fn read(engine: &Phonemizer, texts: &[String]) -> Vec<Phonemization> {
    let inputs = texts.iter().map(|text| Input::text(text.as_str()));
    inputs.map(|input| engine.phonemize(&input)).collect()
}

fn both(rows: &str, texts: &[String]) -> Result<[Vec<Phonemization>; 2], Box<dyn Error>> {
    let parsed = read(&parsed(rows)?, texts);
    Ok([parsed, read(&compiled(rows)?, texts)])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn compiled_and_parsed_lists_read_alike(
        rows in rows(),
        queries in prop::collection::vec((any::<prop::sample::Index>(), any::<prop::sample::Index>(), 0..7u8), 1..6),
    ) {
        let word = |at: &prop::sample::Index| at.get(&rows).0.as_str();
        let texts = queries.iter().map(|(a, b, form)| text(word(a), word(b), *form));
        let texts: Vec<String> = texts.collect();
        let [parsed, compiled] = both(&table(&rows), &texts)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(parsed, compiled);
    }
}

#[test]
fn both_tables_and_a_respelling_chain_read_alike() -> Result<(), Box<dyn Error>> {
    let rows = "Ta\t/a/\nta\t/e/\nke\tta\n";
    let texts = ["Ta", "ta", "TA", "ke", "Ke"].map(str::to_string);
    let [parsed, compiled] = both(rows, &texts)?;
    assert_eq!(parsed, compiled);
    Ok(())
}

#[test]
fn compiled_lookups_are_counted() -> Result<(), Box<dyn Error>> {
    let listed = (1..=30).map(|i| format!("{}\t/a/\n", "ka".repeat(i)));
    let engine = compiled(&listed.collect::<String>())?;
    let unlisted = |count: usize| Input::text("te xe ".repeat(count));
    let [small, large] = [500, 1000].map(|count| engine.step_count(&unlisted(count)));
    assert!(small > compiled("")?.step_count(&unlisted(500)));
    let ratio = large as f64 / small as f64;
    assert!((1.8..2.2).contains(&ratio), "{small} and {large}");
    Ok(())
}
