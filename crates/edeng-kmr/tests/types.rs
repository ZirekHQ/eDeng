//! The Kurmanji readings, taken from `dengjen`'s `divergence.tsv`, fit the types.

#[path = "../../edeng-normalize/tests/support/mod.rs"]
mod support;

use std::error::Error;

use support::{count, rows, value_of};

const KMR: &str = include_str!("fixtures/types.tsv");

/// The number of rows the source table supports for each type it covers.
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
