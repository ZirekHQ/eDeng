//! Finds the file and line of a fault in the manifest, which the build script
//! joins from the English pack, an empty line and `list/data.toml`.

/// The file and line in that file of `line` of the joined manifest, where
/// `base` is the text of the pack, which ends in a newline.
pub(crate) fn source(line: usize, base: &str) -> (&'static str, usize) {
    let start = base.matches('\n').count() + 2;
    match line.checked_sub(start) {
        Some(past) => ("list/data.toml", past + 1),
        None => ("../edeng-eng/pack/language.toml", line),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use edeng::Phonemizer;

    use super::source;

    fn place(data: &str) -> Result<(&'static str, usize), Box<dyn Error>> {
        let manifest = format!("{}\n{data}", edeng_eng::MANIFEST);
        let loaded = Phonemizer::from_toml_named("language.toml", &manifest);
        let error = loaded.err().ok_or("the manifest loaded")?;
        Ok(source(error.line, edeng_eng::MANIFEST))
    }

    #[test]
    fn a_fault_in_the_word_list_data_is_reported_there() -> Result<(), Box<dyn Error>> {
        assert_eq!(place("[[data")?, ("list/data.toml", 1));
        assert_eq!(place("\n\n[[data")?, ("list/data.toml", 3));
        Ok(())
    }

    #[test]
    fn a_line_of_the_pack_keeps_its_number() {
        let pack = "../edeng-eng/pack/language.toml";
        assert_eq!(source(1, "a = 1\nb = 2\n"), (pack, 1));
        assert_eq!(source(2, "a = 1\nb = 2\n"), (pack, 2));
        assert_eq!(source(4, "a = 1\nb = 2\n"), ("list/data.toml", 1));
    }
}
