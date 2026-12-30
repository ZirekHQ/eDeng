//! Compiles the British word lists, so that loading the pack parses no
//! word list text.

use std::path::Path;

fn main() -> Result<(), String> {
    edeng::Phonemizer::build_folder(Path::new("pack"))
}
