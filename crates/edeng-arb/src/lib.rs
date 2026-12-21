//! The Modern Standard Arabic language pack for eDeng. It reads text written with all its vowel
//! marks, and marks stress by syllable weight. It does not add missing marks.

use edeng::{LoadError, Pack, Phonemizer};

/// The `language.toml` of the pack.
pub const MANIFEST: &str = include_str!("../pack/language.toml");

const FILES: &[(&str, &[u8])] = &[("language.toml", MANIFEST.as_bytes())];

/// The files of the pack.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the pack loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}
