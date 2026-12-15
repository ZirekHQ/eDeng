#![no_main]
#![forbid(unsafe_code)]

use edeng::{Input, Pack, Phonemizer};
use libfuzzer_sys::fuzz_target;

/// A small pack, because each input loads it and its examples are validated at load.
const MANIFEST: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "fuzz"
pass = [{ type = "letters", rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
] }]

[fold]
alphabet = "abê'"
map = { c = "ab" }

[inventory]
vowels = ["a", "ɛ"]
consonants = ["b", "pʰ"]

[[data]]
file = "words.tsv"
licence = "MIT"
source = "fuzz"
"#;
/// The magic bytes, the version and the fingerprint of `words.bin`.
const HEADER_BYTES: usize = 14;
const TEXT: &str = "a b ab ba, A AB Ab. ê c a'b ab-ba";

thread_local! {
    static HEADER: Vec<u8> = header();
}

// The input follows a valid header, so that it passes the magic, version and
// fingerprint checks.
fuzz_target!(|body: &[u8]| {
    let words = HEADER.with(|header| [header, body].concat());
    let files = [
        ("language.toml", MANIFEST.as_bytes()),
        ("words.bin", words.as_slice()),
    ];
    if let Ok(engine) = Phonemizer::from_pack(&Pack::new(&files)) {
        engine.phonemize(&Input::text(TEXT));
    }
});

/// Exits the process when the fuzz pack or its empty word list does not build.
fn header() -> Vec<u8> {
    let engine = Phonemizer::from_toml_named("language.toml", MANIFEST).unwrap_or_else(|error| {
        eprintln!("the fuzz pack does not load: {error}");
        std::process::exit(1)
    });
    let empty = engine
        .compile_lexicon("written\tsay\tnote\n")
        .unwrap_or_else(|errors| {
            eprintln!("an empty word list does not compile: {errors:?}");
            std::process::exit(1)
        });
    let header = empty.get(..HEADER_BYTES).map(<[u8]>::to_vec);
    header.unwrap_or_else(|| {
        eprintln!("an empty word list is shorter than its header");
        std::process::exit(1)
    })
}
