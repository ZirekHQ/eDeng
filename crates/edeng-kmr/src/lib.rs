//! The Kurmanji language pack for eDeng.

use edeng::{LoadError, Pack, Phonemizer};

const FILES: &[(&str, &[u8])] = &[
    ("language.toml", include_bytes!("../pack/language.toml")),
    (
        "words.bin",
        include_bytes!(concat!(env!("OUT_DIR"), "/words.bin")),
    ),
];

/// The files of the Kurmanji pack.
pub fn pack() -> Pack<'static> {
    Pack::new(FILES)
}

/// The engine with the Kurmanji pack loaded.
pub fn phonemizer() -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&pack())
}

#[cfg(test)]
mod tests {
    use super::FILES;

    #[test]
    fn the_pack_ships_the_compiled_list() {
        let names: Vec<_> = FILES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["language.toml", "words.bin"]);
    }
}
