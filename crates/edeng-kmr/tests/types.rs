//! The Kurmanji readings in `fixtures/types.tsv` fit the types.

#[path = "../../edeng-normalize/tests/support/mod.rs"]
mod support;

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};
use support::{count, rows, value_of};

const KMR: &str = include_str!("fixtures/types.tsv");

fn say(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

#[test]
fn the_pack_reads_each_row_as_its_spoken_form() -> Result<(), Box<dyn Error>> {
    let engine = edeng_kmr::phonemizer()?;
    let differs = rows("types.tsv", KMR)?.into_iter().filter_map(|row| {
        let got = say(&engine, row.input);
        let want = say(&engine, row.spoken);
        (got != want).then(|| format!("{}: got {got:?} want {want:?}", row.input))
    });
    assert_eq!(differs.collect::<Vec<_>>().join("\n"), "");
    Ok(())
}

/// The fewest rows the table must have for each type it covers.
const MINIMUM: &[(&str, usize)] = &[
    ("cardinal", 3),
    ("ordinal", 3),
    ("date", 3),
    ("clock", 3),
    ("money", 3),
    ("unit", 3),
    ("abbreviation", 2),
];

#[test]
fn every_row_fits_one_value() -> Result<(), Box<dyn Error>> {
    for row in rows("types.tsv", KMR)? {
        let place = format!("{}:{}", row.file, row.line);
        assert!(value_of(&row).is_some(), "{place}: {row:?}");
        assert!(!row.input.is_empty(), "{row:?}");
    }
    Ok(())
}

#[test]
fn every_reading_is_words() -> Result<(), Box<dyn Error>> {
    for row in rows("types.tsv", KMR)? {
        let words = |c: char| c.is_alphabetic() || c == ' ';
        assert!(
            !row.spoken.is_empty() && row.spoken.chars().all(words),
            "{row:?}"
        );
    }
    Ok(())
}

#[test]
fn the_table_covers_the_types_kurmanji_uses() -> Result<(), Box<dyn Error>> {
    let rows = rows("types.tsv", KMR)?;
    for (kind, minimum) in MINIMUM {
        assert!(count(&rows, kind) >= *minimum, "{kind}");
    }
    Ok(())
}
