//! The `zxx` language pack for eDeng.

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
