//! Compiles the British word lists, so that loading the pack parses no
//! word list text.

use std::error::Error;
use std::fs::{self, DirEntry};
use std::path::PathBuf;
use std::{env, io};

use edeng::{Pack, Phonemizer};

const PACK: &str = "pack";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={PACK}");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?);
    fs::write(out.join("words.bin"), compiled()?)?;
    Ok(())
}

fn file(entry: io::Result<DirEntry>) -> Result<(String, Vec<u8>), String> {
    let path = entry.map_err(|error| format!("{PACK}: {error}"))?.path();
    let name = path.file_name().and_then(|name| name.to_str());
    let name = name.ok_or_else(|| format!("{}: the name is not UTF-8", path.display()))?;
    let bytes = fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok((name.to_string(), bytes))
}

fn compiled() -> Result<Vec<u8>, Box<dyn Error>> {
    let entries = fs::read_dir(PACK).map_err(|error| format!("{PACK}: {error}"))?;
    let files = entries.map(file).collect::<Result<Vec<_>, _>>()?;
    let files = files.iter().map(|(name, bytes)| (&**name, &**bytes));
    let files: Vec<_> = files.collect();
    Phonemizer::compile_pack(&Pack::new(&files)).map_err(|errors| {
        for error in &errors {
            eprintln!("{PACK}/{error}");
        }
        format!("`{PACK}` has {} faults", errors.len()).into()
    })
}
