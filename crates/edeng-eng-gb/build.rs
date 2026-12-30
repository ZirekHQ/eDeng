//! Compiles the British word lists, so that loading the pack parses no
//! word list text.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs};

use edeng::Phonemizer;

const PACK: &str = "pack";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={PACK}");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?);
    let words = Phonemizer::compile_folder(Path::new(PACK)).map_err(|errors| {
        for error in &errors {
            eprintln!("{error}");
        }
        format!("`{PACK}` has {} faults", errors.len())
    })?;
    fs::write(out.join("words.bin"), words)?;
    Ok(())
}
