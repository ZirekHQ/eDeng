//! The Standard Southern British English language pack for eDeng.
//!
//! The pack writes the British sound set in traditional symbols. A listed word says the
//! sound of its row, which rules made from the American word list. A British spelling such
//! as `colour` has the reading of its American word, unless its row has a note. Any other word is read
//! by the letter rules, which put primary stress on the first vowel that is not reduced.
//! A sounds pass drops an `r` that no vowel follows, in the word or at the start of the
//! next one. It also adds an `r` that is not written after a word that ends in the sound
//! `ə`, `ɑː` or `ɔː`, when the next word of the same phrase starts with a vowel, as in
//! `law and order`. `the` and `a` never take it. `the` reads `ði` before a vowel sound of
//! the same phrase and `ðə` elsewhere. The notation `modern` shows the sounds in newer
//! symbols. The pack reads numbers, dates, times, money and units as words, the British
//! way. A word with `'s` that has no row says its stem and the ending. The pack has no
//! other suffix yet, so it reads many unlisted words wrong.

use edeng::{LoadError, Pack, Phonemizer};

/// The `language.toml` of the British English pack. An engine loaded from it alone reads
/// every word by the letter rules.
pub const MANIFEST: &str = include_str!("../pack/language.toml");

const FILES: &[(&str, &[u8])] = &[
    ("language.toml", MANIFEST.as_bytes()),
    (
        "words.bin",
        include_bytes!(concat!(env!("OUT_DIR"), "/words.bin")),
    ),
];

/// The files of the British English pack with its word list.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the British English pack and its word list loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}
