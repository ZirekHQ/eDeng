//! The American English language pack for eDeng.
//!
//! The pack reads common spelling patterns and puts primary stress on the first
//! vowel that is not reduced. It has no exception lists, so many words are read wrong.
//! It reads numbers, dates, times, money and units as words, the American way.

use edeng::{LoadError, Pack, Phonemizer};

/// The `language.toml` of the American English pack. It declares no word list.
pub const MANIFEST: &str = include_str!("../pack/language.toml");

const FILES: &[(&str, &[u8])] = &[("language.toml", MANIFEST.as_bytes())];

/// The files of the American English pack.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the American English pack loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}
