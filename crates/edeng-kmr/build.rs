//! Compiles the word list of the pack, so that loading it parses no text.

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

use edeng::Phonemizer;

const MANIFEST: &str = "pack/language.toml";
const WORDS: &str = "pack/words.tsv";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={MANIFEST}");
    println!("cargo::rerun-if-changed={WORDS}");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?);
    fs::write(out.join("words.bin"), compiled()?)?;
    Ok(())
}

fn compiled() -> Result<Vec<u8>, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named(MANIFEST, &fs::read_to_string(MANIFEST)?)?;
    let compiled = engine.compile_lexicon(&fs::read_to_string(WORDS)?);
    compiled.map_err(|errors| {
        for error in &errors {
            eprintln!("{WORDS}:{}: {}", error.line, error.message);
        }
        format!("`{WORDS}` has {} faulty lines", errors.len()).into()
    })
}
