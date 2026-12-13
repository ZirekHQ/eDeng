//! The Kurmanji language pack for eDeng.

use edeng::{LoadError, Pack, Phonemizer};

const FILES: &[(&str, &[u8])] = &[
    ("language.toml", include_bytes!("../pack/language.toml")),
    ("words.tsv", include_bytes!("../pack/words.tsv")),
];

/// The files of the Kurmanji pack.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the Kurmanji pack loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}
