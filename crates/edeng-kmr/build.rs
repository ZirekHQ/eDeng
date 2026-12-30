//! Compiles the word lists of the pack, so that loading it parses no text.

use std::path::Path;

fn main() -> Result<(), String> {
    edeng::Phonemizer::build_folder(Path::new("pack"))
}
