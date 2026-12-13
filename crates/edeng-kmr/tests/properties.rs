//! Properties that hold for any input.

use std::sync::OnceLock;

use edeng::{Input, LoadError, Phonemization, Phonemizer};
use proptest::prelude::*;

fn kmr() -> Result<&'static Phonemizer, TestCaseError> {
    static ENGINE: OnceLock<Result<Phonemizer, LoadError>> = OnceLock::new();
    let engine = ENGINE.get_or_init(edeng_kmr::phonemizer);
    engine
        .as_ref()
        .map_err(|error| TestCaseError::fail(error.to_string()))
}

fn symbols(out: &Phonemization) -> impl Iterator<Item = &str> {
    let clauses = out.sentences.iter().flat_map(|s| &s.clauses);
    let parts = clauses.flat_map(|c| &c.words).flat_map(|w| &w.parts);
    parts.flat_map(|p| &p.phonemes).map(|p| p.symbol.as_str())
}

fn in_inventory(engine: &Phonemizer, symbol: &str) -> bool {
    let inventory = engine.inventory();
    let mut all = inventory.vowels.iter().chain(inventory.consonants);
    all.any(|one| one == symbol)
}

fn check(text: String) -> Result<(), TestCaseError> {
    let engine = kmr()?;
    let first = engine.phonemize(&Input::text(text.clone()));
    prop_assert_eq!(&first, &engine.phonemize(&Input::text(text)));
    prop_assert!(symbols(&first).all(|s| in_inventory(engine, s)));
    Ok(())
}

/// Letters, marks, digits and invisible characters that the pack reacts to.
fn kurmanji_like() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        12 => "[abcçdeêfghiîjklmnopqrsştuûvwxyz]",
        3 => "[ABCÇDEÊFGHIÎJKLMNOPQRSŞTUÛVWXYZİöü]",
        4 => "[ \n]",
        3 => "[.,:;?!…()–—−]",
        2 => "[0-9٠-٩]",
        2 => "['’‘\\-]",
        1 => "[\u{ad}\u{34f}\u{200b}\u{200f}\u{2060}\u{feff}\u{301}\u{302}]",
    ];
    prop::collection::vec(piece, 0..200).prop_map(|pieces| pieces.concat())
}

proptest! {
    #[test]
    fn any_text_is_safe_repeatable_and_in_inventory(text in "(?s).{0,200}") {
        check(text)?;
    }

    #[test]
    fn pack_like_text_is_safe_repeatable_and_in_inventory(text in kurmanji_like()) {
        check(text)?;
    }
}
