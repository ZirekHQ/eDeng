use std::path::Path;
use std::{fs, io};

/// The word list at `path`, or `None` without the file.
///
/// # Errors
///
/// Any other failure to read the file as UTF-8 text.
pub fn optional_list(path: impl AsRef<Path>) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

/// Each filled row of the word list `list` after its header, with its place as `file:line`.
pub fn rows<'a>(file: &'a str, list: &'a str) -> impl Iterator<Item = (String, &'a str)> {
    let numbered = list.lines().enumerate().skip(1);
    let filled = numbered.filter(|(_, row)| !row.is_empty());
    filled.map(move |(at, row)| (format!("{file}:{}", at + 1), row))
}

/// Whether a word list row has a condition, so the word alone does not say its reading.
#[must_use]
pub fn conditional(row: &str) -> bool {
    row.split('\t').nth(3).is_some_and(|when| !when.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{conditional, optional_list, rows};

    #[test]
    fn a_missing_list_is_none() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/no-such-list.tsv");
        assert!(matches!(optional_list(path), Ok(None)));
    }

    #[test]
    fn a_list_that_exists_is_its_text() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/words.rs");
        assert!(matches!(optional_list(path), Ok(Some(text)) if text == include_str!("words.rs")));
    }

    #[test]
    fn a_path_that_is_no_file_is_an_error() {
        assert!(optional_list(env!("CARGO_MANIFEST_DIR")).is_err());
    }

    #[test]
    fn each_filled_row_after_the_header_has_its_line() {
        let got: Vec<_> = rows("words.tsv", "written\tsay\na\t/a/\n\nb\t/b/\n").collect();
        let want = [("words.tsv:2", "a\t/a/"), ("words.tsv:4", "b\t/b/")];
        assert_eq!(got, want.map(|(place, row)| (place.to_owned(), row)));
    }

    #[test]
    fn only_a_row_with_a_filled_condition_is_conditional() {
        assert!(conditional("ser\t/sˈɛr/\t\tnext=av"));
        assert!(!conditional("ser\t/sˈɛr/\t\t"));
        assert!(!conditional("ser\t/sˈɛr/"));
    }
}
