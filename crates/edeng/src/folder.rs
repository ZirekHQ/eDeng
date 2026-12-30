//! Compiling the word lists of a pack folder, for build scripts.

use std::path::{Path, PathBuf};
use std::{env, fs, io, iter};

use crate::lexicon::WORD_LISTS;
use crate::load::{LoadError, Pack, PACK_MANIFEST};
use crate::Phonemizer;

type File = (&'static str, Vec<u8>);

impl Phonemizer {
    /// Reads `language.toml` and the word lists `words.tsv` and
    /// `volunteers.tsv` from `folder`, and compiles them as
    /// [`Phonemizer::compile_pack`] does. A word list that `language.toml` does
    /// not declare may be missing, and no other file is read. Each error names
    /// its file with `folder` before it.
    /// Needs the feature `pack-folder`.
    pub fn compile_folder(folder: &Path) -> Result<Vec<u8>, Vec<LoadError>> {
        let files = pack_files(folder).map_err(|error| vec![error])?;
        let files: Vec<_> = files
            .iter()
            .map(|(name, bytes)| (*name, &**bytes))
            .collect();
        Self::compile_pack(&Pack::new(&files)).map_err(|errors| {
            let located = |error: LoadError| LoadError {
                file: located(folder, &error.file),
                ..error
            };
            errors.into_iter().map(located).collect()
        })
    }

    /// Does the work of the build script of a language crate. It tells Cargo to
    /// run the script again when `folder` changes, compiles `folder` as
    /// [`Phonemizer::compile_folder`] does, and writes `words.bin` to
    /// `OUT_DIR`. It prints each fault of the pack on its own line of standard
    /// error. The error names the fault count, the unset `OUT_DIR`, or the path
    /// of `words.bin` when it cannot be written.
    /// Needs the feature `pack-folder`.
    pub fn build_folder(folder: &Path) -> Result<(), String> {
        println!("cargo::rerun-if-changed={}", folder.display());
        let out = env::var_os("OUT_DIR").ok_or("`OUT_DIR` is not set")?;
        let words = Self::compile_folder(folder).map_err(|errors| listed(folder, &errors))?;
        let file = PathBuf::from(out).join("words.bin");
        fs::write(&file, words).map_err(|error| format!("{}: {error}", file.display()))
    }
}

/// Prints each of `errors` on its own line and returns the error that names
/// `folder` and the number of faults.
fn listed(folder: &Path, errors: &[LoadError]) -> String {
    for error in errors {
        eprintln!("{error}");
    }
    format!("`{}` has {} faults", folder.display(), errors.len())
}

fn located(folder: &Path, file: &str) -> String {
    format!("{}/{file}", folder.display())
}

fn pack_files(folder: &Path) -> Result<Vec<File>, LoadError> {
    let names = iter::once(PACK_MANIFEST).chain(WORD_LISTS);
    names
        .filter_map(|name| pack_file(folder, name).transpose())
        .collect()
}

/// The file `name` of `folder`, or `None` without the file.
fn pack_file(folder: &Path, name: &'static str) -> Result<Option<File>, LoadError> {
    match fs::read(folder.join(name)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read
            .map(|bytes| Some((name, bytes)))
            .map_err(|error| LoadError::new(&located(folder, name), 1, error.to_string())),
    }
}
