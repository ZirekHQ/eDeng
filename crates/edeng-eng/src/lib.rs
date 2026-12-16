//! The American English language pack for eDeng.
//!
//! The pack reads common spelling patterns and puts primary stress on the first
//! vowel that is not reduced. It has no exception lists, so many words are read wrong.

use edeng::{LoadError, Pack, Phonemizer};

const FILES: &[(&str, &[u8])] = &[("language.toml", include_bytes!("../pack/language.toml"))];

/// The files of the American English pack.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the American English pack loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}
