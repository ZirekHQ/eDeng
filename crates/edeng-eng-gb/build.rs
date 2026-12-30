//! Compiles the British word lists, so that loading the pack parses no
//! word list text.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use edeng::{Pack, Phonemizer};

const PACK: &str = "pack";
const FILES: [&str; 3] = ["language.toml", "words.tsv", "volunteers.tsv"];

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={PACK}");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?);
    fs::write(out.join("words.bin"), compiled()?)?;
    Ok(())
}

/// The file `name` of the pack, or `None` without the file.
fn file(name: &'static str) -> Result<Option<(&'static str, Vec<u8>)>, String> {
    match fs::read(Path::new(PACK).join(name)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read
            .map(|bytes| Some((name, bytes)))
            .map_err(|error| format!("{PACK}/{name}: {error}")),
    }
}

fn compiled() -> Result<Vec<u8>, Box<dyn Error>> {
    let files = FILES.into_iter().filter_map(|name| file(name).transpose());
    let files = files.collect::<Result<Vec<_>, _>>()?;
    let files: Vec<_> = files
        .iter()
        .map(|(name, bytes)| (*name, &**bytes))
        .collect();
    Phonemizer::compile_pack(&Pack::new(&files)).map_err(|errors| {
        for error in &errors {
            eprintln!("{PACK}/{error}");
        }
        format!("`{PACK}` has {} faults", errors.len()).into()
    })
}
