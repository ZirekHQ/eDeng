//! Joins the English pack with the word lists and compiles them into one list,
//! so that loading it parses no text.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs};

use edeng::Phonemizer;

#[path = "src/places.rs"]
mod places;

const DATA: &str = "list/data.toml";
const WORDS: &str = "list/words.tsv";
const WORDS_HEADER: &str = "written\tsay\tnote";
const HOMOGRAPHS: &str = "list/homographs.tsv";

fn main() -> Result<(), Box<dyn Error>> {
    for file in [DATA, WORDS, HOMOGRAPHS] {
        println!("cargo::rerun-if-changed={file}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?);
    let manifest = format!("{}\n{}", edeng_eng::MANIFEST, read(DATA)?);
    write(&out.join("words.bin"), &compiled(&manifest)?)?;
    write(&out.join("language.toml"), manifest.as_bytes())?;
    Ok(())
}

fn read(file: &str) -> Result<String, String> {
    fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))
}

fn write(file: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(file, bytes).map_err(|error| format!("{}: {error}", file.display()))
}

/// The rows of the word list after its header line. Errors when the header is
/// not `WORDS_HEADER`.
fn word_rows(words: &str) -> Result<&str, String> {
    let (header, rows) = words.split_once('\n').unwrap_or((words, ""));
    (header.trim_end_matches('\r') == WORDS_HEADER)
        .then_some(rows)
        .ok_or_else(|| format!("{WORDS}:1: the header is not `{WORDS_HEADER}`"))
}

/// The homograph rows come first: a reading with a condition must precede the
/// reading of the same word without one. So the header of the homograph list
/// heads the joined list, and that list must end in a newline.
fn compiled(manifest: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", manifest).map_err(|error| {
        let (file, line) = places::source(error.line, edeng_eng::MANIFEST);
        format!("{file}:{line}: {}", error.message)
    })?;
    let homographs = read(HOMOGRAPHS)?;
    let words = read(WORDS)?;
    let rows = word_rows(&words)?;
    let compiled = engine.compile_lexicon(&format!("{homographs}{rows}"));
    compiled.map_err(|errors| {
        let first = homographs.lines().count();
        for error in &errors {
            report(error.line, first, &error.message);
        }
        format!("the word lists have {} faulty lines", errors.len()).into()
    })
}

fn report(line: usize, first: usize, message: &str) {
    let (file, line) = source(line, first);
    eprintln!("{file}:{line}: {message}");
}

/// The file and line of `line` in the joined list, whose first `first` lines
/// are the homograph list.
fn source(line: usize, first: usize) -> (&'static str, usize) {
    if line > first {
        (WORDS, line - first + 1)
    } else {
        (HOMOGRAPHS, line)
    }
}
