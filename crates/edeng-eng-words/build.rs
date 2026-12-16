//! Joins the English pack with the word list and compiles the list, so that
//! loading it parses no text.

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

use edeng::Phonemizer;

const DATA: &str = "list/data.toml";
const WORDS: &str = "list/words.tsv";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={DATA}");
    println!("cargo::rerun-if-changed={WORDS}");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?);
    let manifest = format!("{}\n{}", edeng_eng::MANIFEST, fs::read_to_string(DATA)?);
    fs::write(out.join("words.bin"), compiled(&manifest)?)?;
    fs::write(out.join("language.toml"), manifest)?;
    Ok(())
}

fn compiled(manifest: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", manifest)?;
    let compiled = engine.compile_lexicon(&fs::read_to_string(WORDS)?);
    compiled.map_err(|errors| {
        for error in &errors {
            eprintln!("{WORDS}:{}: {}", error.line, error.message);
        }
        format!("`{WORDS}` has {} faulty lines", errors.len()).into()
    })
}
