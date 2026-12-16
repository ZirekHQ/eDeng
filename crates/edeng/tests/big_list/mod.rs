//! A generated list of the size a large language needs.

use std::error::Error;

use edeng::{LoadError, Pack, Phonemizer};

pub const LARGE: usize = 135_000;

const CONSONANTS: [char; 15] = [
    'b', 'd', 'f', 'g', 'h', 'j', 'k', 'l', 'm', 'n', 'p', 'r', 's', 't', 'v',
];
const VOWELS: [char; 5] = ['a', 'e', 'i', 'o', 'u'];
/// How many words of four syllables there are.
const WORDS: usize = 75 * 75 * 75 * 75;
/// Shares no factor with [`WORDS`], so that no word comes twice.
const SPREAD: usize = 7_919;

const MANIFEST: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
pass = [{ type = "letters", rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
] }]

[inventory]
vowels = ["a", "e", "i", "o", "u"]
consonants = ["b", "d", "f", "g", "h", "j", "k", "l", "m", "n", "p", "r", "s", "t", "v"]

[[data]]
file = "words.tsv"
licence = "MIT"
source = "test"
"#;

/// The letters of word `index`, a consonant and a vowel in turn.
fn word(index: usize) -> [char; 8] {
    let mut rest = index * SPREAD % WORDS;
    let mut letters = ['a'; 8];
    for (at, letter) in letters.iter_mut().enumerate() {
        let set: &[char] = if at % 2 == 0 { &CONSONANTS } else { &VOWELS };
        *letter = set.get(rest % set.len()).copied().unwrap_or('a');
        rest /= set.len();
    }
    letters
}

/// A source of `count` words, each read as `say` of its spelling.
pub fn rows(count: usize, say: fn(&str) -> String) -> String {
    let mut out = String::from("written\tsay\tnote\n");
    for letters in (0..count).map(word) {
        let written: String = letters.iter().collect();
        out.push_str(&format!("{written}\t{}\n", say(&written)));
    }
    out
}

/// A source of `count` words, each with eight phonemes of IPA.
pub fn tsv(count: usize) -> String {
    rows(count, |written| {
        let (onset, rest) = written.split_at(1);
        format!("/{onset}ˈ{rest}/")
    })
}

pub fn compile(source: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", MANIFEST)?;
    let bytes = engine.compile_lexicon(source);
    Ok(bytes.map_err(|all| format!("{all:?}"))?)
}

/// The engine of a compiled list, and the steps its load took.
pub fn load(bytes: &[u8]) -> Result<(Phonemizer, u64), LoadError> {
    let files = [("language.toml", MANIFEST.as_bytes()), ("words.bin", bytes)];
    let (loaded, steps) = Phonemizer::from_pack_step_count(&Pack::new(&files));
    loaded.map(|engine| (engine, steps))
}
