//! Compiles the British word list, so that loading the pack parses no
//! word list text.

use std::error::Error;
use std::path::PathBuf;
use std::{env, fs};

use edeng::Phonemizer;

const MANIFEST: &str = "pack/language.toml";
const WORDS: &str = "pack/words.tsv";

fn main() -> Result<(), Box<dyn Error>> {
    for file in [MANIFEST, WORDS] {
        println!("cargo::rerun-if-changed={file}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?);
    fs::write(out.join("words.bin"), compiled()?)?;
    Ok(())
}

fn read(file: &str) -> Result<String, String> {
    fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))
}

fn compiled() -> Result<Vec<u8>, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named(MANIFEST, &read(MANIFEST)?)?;
    engine.compile_lexicon(&read(WORDS)?).map_err(|errors| {
        for error in &errors {
            eprintln!("{WORDS}:{}: {}", error.line, error.message);
        }
        format!("{WORDS} has {} faulty lines", errors.len()).into()
    })
}
