//! The American English word list for eDeng.
//!
//! The pack of `edeng-eng` with the word sounds of CMUdict. A listed word says
//! the sound of its row: the CMUdict pronunciation, or a correction by hand.
//! An unlisted word with a listed stem, such as a plural, says the stem and
//! the ending. Any other word is read by the letter rules.

use edeng::{LoadError, Pack, Phonemizer};

#[cfg(test)]
mod declared;
#[cfg(test)]
mod places;

const FILES: &[(&str, &[u8])] = &[
    (
        "language.toml",
        include_bytes!(concat!(env!("OUT_DIR"), "/language.toml")),
    ),
    (
        "words.bin",
        include_bytes!(concat!(env!("OUT_DIR"), "/words.bin")),
    ),
];

/// The files of the American English pack with its word list.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the American English pack and its word list loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}
