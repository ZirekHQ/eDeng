//! A small pack of four letters, with its word list in either form.

use std::error::Error;

use edeng::{LoadError, Pack, Phonemizer};

/// The pack without the `[[data]]` entry of its word list.
pub const MANIFEST: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
pass = [{ type = "letters", rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
  { match = "e", sounds = "e", examples = [["e", "e"]] },
  { match = "k", sounds = "k", examples = [["k", "k"]] },
  { match = "t", sounds = "t", examples = [["t", "t"]] },
] }]

[inventory]
vowels = ["a", "e"]
consonants = ["k", "t"]

[fold]
alphabet = "aektxz"
map = { q = "k" }

[tokens]
joiners = "-'"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = ["..."]
dashes = "–"
brackets = "()"
minus = "−"
hyphen_minus = "-"
minus_after = "("
lowercase_continues = true
camel_split = true
"#;

const DATA: &str = r#"
[[data]]
file = "words.tsv"
licence = "MIT"
source = "test"
"#;

pub fn manifest() -> String {
    format!("{MANIFEST}{DATA}")
}

pub fn source(rows: &str) -> String {
    format!("written\tsay\tnote\n{rows}")
}

pub fn load(manifest: &str, files: &[(&str, &[u8])]) -> Result<Phonemizer, LoadError> {
    let mut all = vec![("language.toml", manifest.as_bytes())];
    all.extend_from_slice(files);
    Phonemizer::from_pack(&Pack::new(&all))
}

pub fn compile(source: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", &manifest())?;
    let bytes = engine.compile_lexicon(source);
    Ok(bytes.map_err(|all| format!("{all:?}"))?)
}

pub fn parsed(rows: &str) -> Result<Phonemizer, LoadError> {
    load(&manifest(), &[("words.tsv", source(rows).as_bytes())])
}

pub fn compiled(rows: &str) -> Result<Phonemizer, Box<dyn Error>> {
    let bytes = compile(&source(rows))?;
    Ok(load(&manifest(), &[("words.bin", &bytes)])?)
}
