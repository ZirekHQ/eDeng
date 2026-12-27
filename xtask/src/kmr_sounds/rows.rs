//! The audit of the lists that native speakers fill.

use std::error::Error;
use std::fs;
use std::iter;
use std::path::Path;

use super::{checked_commit, table, DIR, LICENCE, SOURCE};
use crate::provenance::is_date;
use crate::schema::root;

const SOURCE_FILE: &str = "source.toml";
/// Each list and the name of its first column.
const LISTS: [(&str, &str); 2] = [("words.tsv", "word"), ("sentences.tsv", "sentence")];
/// Names of sources that no row may come from, as `plain` writes them.
const FORBIDDEN: [&str; 4] = ["espeak", "libespeak", "dengjen", "edeng"];

/// Fails with one line for each fault in the lists and their source file.
pub fn audit() -> Result<(), Box<dyn Error>> {
    let faults = faults_in(&root().join(DIR))?;
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults.join("\n").into())
    }
}

fn faults_in(dir: &Path) -> Result<Vec<String>, String> {
    let mut faults = source_faults(&read(dir, SOURCE_FILE)?);
    for (file, first) in LISTS {
        let found = list_faults(&read(dir, file)?, first).into_iter();
        faults.extend(found.map(|(line, fault)| format!("{DIR}/{file}:{line}: {fault}")));
    }
    Ok(faults)
}

fn read(dir: &Path, file: &str) -> Result<String, String> {
    fs::read_to_string(dir.join(file)).map_err(|error| format!("{DIR}/{file}: {error}"))
}

fn source_faults(text: &str) -> Vec<String> {
    match toml::from_str(text) {
        Ok(table) => wrong_keys(&table),
        Err(error) => vec![format!("{DIR}/{SOURCE_FILE}: {error}")],
    }
}

fn wrong_keys(table: &toml::Table) -> Vec<String> {
    let value = |key: &str| table.get(key).and_then(toml::Value::as_str);
    let commit = value("commit").is_some_and(|id| checked_commit(id).is_ok());
    let checks = [
        ("source", value("source") == Some(SOURCE)),
        ("licence", value("licence") == Some(LICENCE)),
        ("commit", commit),
    ];
    let wrong = checks.iter().filter(|(_, valid)| !valid);
    wrong.map(|(key, _)| key_fault(key)).collect()
}

fn key_fault(key: &str) -> String {
    format!("{DIR}/{SOURCE_FILE}: `{key}` is not the one that `cargo xtask kmr-sounds` writes")
}

/// The faults of a list whose first column is `first`, each with its line.
fn list_faults(text: &str, first: &str) -> Vec<(usize, String)> {
    let header = header_fault(text, first).map(|fault| (1, fault));
    let rows = (1..).zip(text.lines()).skip(1);
    let rows = rows.filter_map(|(line, row)| Some((line, row_fault(row)?)));
    header.into_iter().chain(rows).collect()
}

/// The fault of the first line of a list whose first column is `first`.
pub fn header_fault(text: &str, first: &str) -> Option<String> {
    let header = table(first, &[]);
    let header = header.trim_end();
    (text.lines().next() != Some(header)).then(|| format!("the header is not `{header}`"))
}

/// The cells of a row, without the space around them. Fails unless the row has
/// four, with tabs between them.
pub fn columns(row: &str) -> Result<[&str; 4], String> {
    let cells: Vec<&str> = row.split('\t').map(str::trim).collect();
    let count = cells.len();
    <[&str; 4]>::try_from(cells).map_err(|_| format!("the row has {count} columns, not 4"))
}

/// The fault of a row, or `None` for a row that is valid or not filled.
fn row_fault(row: &str) -> Option<String> {
    columns(row).map_or_else(Some, cells_fault)
}

fn cells_fault([text, sounds, reviewer, date]: [&str; 4]) -> Option<String> {
    if text.is_empty() {
        return Some("the first column is empty".to_owned());
    }
    if [sounds, reviewer, date].iter().all(|cell| cell.is_empty()) {
        return None;
    }
    filled_fault(sounds, reviewer, date)
}

fn filled_fault(sounds: &str, reviewer: &str, date: &str) -> Option<String> {
    if sounds.is_empty() {
        return Some("`sounds` is empty in a filled row".to_owned());
    }
    if !reviewer.chars().any(char::is_alphabetic) {
        return Some("`reviewer` does not name who transcribed the row".to_owned());
    }
    if let Some(name) = forbidden(reviewer).or_else(|| forbidden(sounds)) {
        return Some(format!("the row names the forbidden source `{name}`"));
    }
    (!is_date(date)).then(|| format!("`date` is `{date}`, not a day as YYYY-MM-DD"))
}

fn forbidden(cell: &str) -> Option<&'static str> {
    let named = |name: &&str| cell.split_whitespace().any(|token| names(token, name));
    FORBIDDEN.into_iter().find(named)
}

/// Whether `token`, or what follows a mark in it, starts with `name`.
fn names(token: &str, name: &str) -> bool {
    iter::successors(Some(token), |rest| after_mark(rest)).any(|rest| plain(rest).starts_with(name))
}

fn after_mark(token: &str) -> Option<&str> {
    let (_, rest) = token.split_once(|c: char| !c.is_alphanumeric())?;
    Some(rest)
}

/// The letters and digits of `text` in lower case, so that `e-Speak NG` is
/// `espeakng`.
fn plain(text: &str) -> String {
    let kept = text.chars().filter(|c| c.is_alphanumeric());
    kept.flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::super::source;
    use super::*;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    fn fault(row: &str) -> String {
        row_fault(row).unwrap_or_default()
    }

    #[test]
    fn the_lists_in_the_repository_have_no_fault() -> Result<(), Box<dyn Error>> {
        audit()
    }

    #[test]
    fn a_row_is_empty_or_names_its_reviewer_and_its_day() {
        assert_eq!(row_fault("av\t\t\t"), None);
        assert_eq!(row_fault("av\tɑːv\tA. Speaker\t2026-12-27"), None);
    }

    #[test]
    fn a_row_that_names_a_forbidden_source_is_a_fault() {
        for name in [
            "eSpeak NG",
            "e-speak",
            "ESPEAK",
            "dengjen",
            "eDeng",
            "edeng-kmr",
        ] {
            let found = fault(&format!("av\tɑːv\t{name}\t2026-12-27"));
            assert!(found.contains("forbidden source"), "{name}: {found}");
        }
        let found = fault("av\tɑːv (espeak)\tA. Speaker\t2026-12-27");
        assert!(found.contains("`espeak`"), "{found}");
    }

    #[test]
    fn a_forbidden_source_is_found_at_the_start_of_each_part_of_a_word() {
        for name in ["(espeak)", "via:espeak", "kurmanji-espeak", "my_e-speak"] {
            assert_eq!(forbidden(name), Some("espeak"), "{name}");
        }
        assert_eq!(forbidden("libespeak-ng"), Some("libespeak"));
    }

    #[test]
    fn a_name_or_sounds_that_only_contain_the_letters_of_a_source_are_valid() {
        assert_eq!(row_fault("av\tɑːv\tJames Peake\t2026-12-27"), None);
        assert_eq!(row_fault("av\tɑːv\tBedeng Yildiz\t2026-12-27"), None);
        assert_eq!(row_fault("Ne deng.\tne deng\tA. Speaker\t2026-12-27"), None);
    }

    #[test]
    fn a_row_that_is_filled_in_part_is_a_fault() {
        assert!(fault("av\tɑːv\t\t2026-12-27").contains("`reviewer`"));
        assert!(fault("av\tɑːv\t?\t2026-12-27").contains("`reviewer`"));
        assert!(fault("av\tɑːv\tA. Speaker\t").contains("`date`"));
        assert!(fault("av\tɑːv\tA. Speaker\t2026-02-30").contains("`date`"));
        assert!(fault("av\t\tA. Speaker\t2026-12-27").contains("`sounds`"));
    }

    #[test]
    fn a_row_with_other_columns_or_no_text_is_a_fault() {
        assert!(fault("av\tɑːv").contains("2 columns"));
        assert!(fault("av\t\t\t\t").contains("5 columns"));
        assert!(fault("\t\t\t").contains("first column"));
        assert!(fault("").contains("1 columns"));
    }

    #[test]
    fn a_fault_of_a_list_has_its_line() {
        let list = table("word", &["av".to_owned(), "nan".to_owned()]);
        assert!(list_faults(&list, "word").is_empty());
        let list = list.replace("nan\t\t\t", "nan\tnɑːn\teSpeak\t2026-12-27");
        let lines: Vec<usize> = list_faults(&list, "word").iter().map(|(l, _)| *l).collect();
        assert_eq!(lines, [3]);
        let lines: Vec<usize> = list_faults("", "word").iter().map(|(l, _)| *l).collect();
        assert_eq!(lines, [1]);
    }

    #[test]
    fn the_source_file_names_the_corpus_its_licence_and_a_commit() {
        let good = source(COMMIT);
        assert!(source_faults(&good).is_empty());
        let changes = [
            (SOURCE, "crates/edeng-kmr/tests"),
            (LICENCE, "GPL"),
            (COMMIT, "main"),
        ];
        for (from, to) in changes {
            assert_eq!(source_faults(&good.replace(from, to)).len(), 1, "{to}");
        }
        assert_eq!(source_faults("").len(), 3);
        assert_eq!(source_faults("source =").len(), 1);
    }

    #[test]
    fn a_missing_list_is_an_error_that_names_it() {
        let error = faults_in(Path::new("no-such-folder")).err();
        assert!(error.is_some_and(|e| e.contains(SOURCE_FILE)));
    }
}
