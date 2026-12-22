//! The Standard Southern British English language pack for eDeng.
//!
//! The pack writes the British sound set in traditional symbols. Its letter rules read
//! common spelling patterns and put primary stress on the first vowel that is not reduced.
//! A sounds pass drops an `r` that no vowel follows. It has no word list, suffixes or
//! number words yet, so many words are read wrong.

use edeng::{LoadError, Pack, Phonemizer};

/// The `language.toml` of the British English pack. It declares no word list.
pub const MANIFEST: &str = include_str!("../pack/language.toml");

const FILES: &[(&str, &[u8])] = &[("language.toml", MANIFEST.as_bytes())];

/// The files of the British English pack.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the British English pack loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}
