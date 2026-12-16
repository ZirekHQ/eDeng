//! The American English language pack for eDeng.
//!
//! The pack holds the sound set only. It reads no words yet.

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
