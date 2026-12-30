//! Joins the English pack with the word lists and compiles them into one list,
//! so that loading it parses no text.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use edeng::{Pack, Phonemizer};

#[path = "src/declared.rs"]
mod declared;
#[path = "src/places.rs"]
mod places;

const LISTS: &str = "list";
const DATA: &str = "list/data.toml";
const WORDS: &str = "list/words.tsv";
const WORDS_HEADER: &str = "written\tsay\tnote";
const HOMOGRAPHS: &str = "list/homographs.tsv";
const VOLUNTEERS: &str = "list/volunteers.tsv";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={LISTS}");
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

/// The volunteer list, or `None` without the file.
fn volunteers() -> Result<Option<Vec<u8>>, String> {
    match fs::read(VOLUNTEERS) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read
            .map(Some)
            .map_err(|error| format!("{VOLUNTEERS}: {error}")),
    }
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
    let homographs = read(HOMOGRAPHS)?;
    let words = format!("{homographs}{}", word_rows(&read(WORDS)?)?);
    let volunteers = volunteers()?;
    let mut files = vec![
        ("language.toml", manifest.as_bytes()),
        ("words.tsv", words.as_bytes()),
    ];
    files.extend(volunteers.as_deref().map(|rows| ("volunteers.tsv", rows)));
    let lists: Vec<&str> = files.iter().skip(1).map(|(name, _)| *name).collect();
    if let Some(fault) = declared::undeclared(manifest.as_bytes(), &lists) {
        return Err(fault.into());
    }
    pack_compiled(&files, homographs.lines().count())
}

/// The compiled lists of the pack in `files`, where `first` counts the lines of
/// the homograph list.
fn pack_compiled(files: &[(&str, &[u8])], first: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    Phonemizer::compile_pack(&Pack::new(files)).map_err(|errors| {
        for error in &errors {
            let place = (error.file.as_str(), error.line);
            let found = places::located(place, &error.message, edeng_eng::MANIFEST, first);
            eprintln!("{found}");
        }
        format!("the word lists have {} faults", errors.len()).into()
    })
}
