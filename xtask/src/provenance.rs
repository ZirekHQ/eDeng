use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;
use toml::Spanned;

use crate::audit::{add_files, Links};

/// The file name of the provenance log, at the root of a pack crate.
pub const LOG: &str = "provenance.toml";

/// The folder of prompt logs, at the root of a pack crate.
const PROMPTS: &str = "provenance/";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    complete: Option<Spanned<bool>>,
    #[serde(default)]
    file: Vec<Entry>,
    similarity: Option<Similarity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: Spanned<String>,
    author: Spanned<String>,
    model: Option<Spanned<String>>,
    saw: Spanned<Vec<String>>,
    prompts: Option<Spanned<String>>,
    date: Spanned<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Similarity {
    tool: Spanned<String>,
    against: Spanned<String>,
    date: Spanned<String>,
    result: Spanned<String>,
}

/// Each fault of the log of the crate at `krate`, with paths from the crate
/// root. A crate without a log has none. A symbolic link to a file outside the
/// crate needs no entry. These are errors: a log that is a symbolic link or
/// cannot be read, a crate file that cannot be listed, and a symbolic link
/// into the crate, to a folder, or to nothing.
pub fn audit(krate: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let log = krate.join(LOG);
    if !present(&log)? {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(log).map_err(|error| format!("{LOG}: {error}"))?;
    let root = fs::canonicalize(krate).map_err(|error| format!("{}: {error}", krate.display()))?;
    let mut files = BTreeSet::new();
    add_files(krate, "", Links::OutOfCrate(&root), &mut files)?;
    Ok(check(&text, &files))
}

/// Whether anything is at `log`. A symbolic link there is an error, also one
/// whose target is missing.
fn present(log: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(log) {
        Ok(found) if found.file_type().is_symlink() => Err(format!("{LOG}: a symbolic link")),
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("{LOG}: {error}")),
    }
}

/// Each fault of the log `text` of a crate that holds `files`, named by their
/// paths from the crate root. A log that does not parse has one fault, at the
/// line of the parse error.
pub fn check(text: &str, files: &BTreeSet<String>) -> Vec<String> {
    match toml::from_str::<Log>(text) {
        Ok(log) => Faults { text, files }.of(&log),
        Err(error) => {
            let start = error.span().map_or(0, |span| span.start);
            vec![format!("{LOG}:{}: {}", line(text, start), error.message())]
        }
    }
}

struct Faults<'a> {
    text: &'a str,
    files: &'a BTreeSet<String>,
}

impl Faults<'_> {
    fn of(&self, log: &Log) -> Vec<String> {
        let mut found: Vec<String> = log.file.iter().flat_map(|e| self.entry(e)).collect();
        found.extend(log.similarity.iter().flat_map(|s| self.similarity(s)));
        found.extend(self.unchecked(log));
        found.extend(self.unnamed(log));
        found
    }

    /// A complete log holds the similarity check.
    fn unchecked(&self, log: &Log) -> Option<String> {
        let complete = log.complete.as_ref().filter(|complete| *complete.get_ref());
        let message = "`complete` needs `[similarity]`";
        complete
            .filter(|_| log.similarity.is_none())
            .map(|complete| self.at(complete, message))
    }

    fn entry(&self, entry: &Entry) -> Vec<String> {
        let mut found = Vec::new();
        found.extend(self.empty(&entry.path, "path"));
        found.extend(self.missing(entry));
        found.extend(self.empty(&entry.author, "author"));
        found.extend(self.saw(&entry.saw));
        found.extend(self.date(&entry.date));
        found.extend(self.session(entry));
        found
    }

    fn similarity(&self, check: &Similarity) -> Vec<String> {
        let mut found = Vec::new();
        found.extend(self.empty(&check.tool, "tool"));
        found.extend(self.empty(&check.against, "against"));
        found.extend(self.date(&check.date));
        found.extend(self.empty(&check.result, "result"));
        found
    }

    /// Each file of the crate other than the log that has no entry, and each
    /// prompt log that no entry names.
    fn unnamed(&self, log: &Log) -> Vec<String> {
        let paths: BTreeSet<&String> = log.file.iter().map(|e| e.path.get_ref()).collect();
        let prompts = log.file.iter().filter_map(|entry| entry.prompts.as_ref());
        let prompts: BTreeSet<&String> = prompts.map(Spanned::get_ref).collect();
        let say = |file: &String| {
            if file.starts_with(PROMPTS) {
                (!prompts.contains(file)).then(|| format!("{file}: no entry in {LOG} names it"))
            } else {
                (file != LOG && !paths.contains(file)).then(|| format!("{file}: no entry in {LOG}"))
            }
        };
        self.files.iter().filter_map(say).collect()
    }

    fn missing(&self, entry: &Entry) -> Option<String> {
        let path = entry.path.get_ref();
        let message = if path == LOG || path.starts_with(PROMPTS) {
            format!("`path` may not name the log or a prompt log: {path}")
        } else if !path.trim().is_empty() && !self.files.contains(path) {
            format!("`path` names no file of the crate: {path}")
        } else {
            return None;
        };
        Some(self.at(&entry.path, &message))
    }

    fn saw(&self, saw: &Spanned<Vec<String>>) -> Option<String> {
        let items = saw.get_ref();
        let message = if items.is_empty() {
            "`saw` is empty"
        } else if items.iter().any(|item| item.trim().is_empty()) {
            "`saw` holds an empty item"
        } else {
            return None;
        };
        Some(self.at(saw, message))
    }

    /// An entry has both `model` and `prompts`, or neither.
    fn session(&self, entry: &Entry) -> Vec<String> {
        match (&entry.model, &entry.prompts) {
            (Some(model), None) => vec![self.at(model, "`model` needs `prompts`")],
            (None, Some(prompts)) => vec![self.at(prompts, "`prompts` needs `model`")],
            (Some(model), Some(prompts)) => {
                let empty = self.empty(model, "model");
                empty.into_iter().chain(self.prompts(prompts)).collect()
            }
            (None, None) => Vec::new(),
        }
    }

    fn prompts(&self, prompts: &Spanned<String>) -> Option<String> {
        let path = prompts.get_ref();
        let found = path.starts_with(PROMPTS) && self.files.contains(path);
        let message = format!("`prompts` names no file in {PROMPTS}: {path}");
        (!found).then(|| self.at(prompts, &message))
    }

    fn date(&self, date: &Spanned<String>) -> Option<String> {
        let message = "`date` is not a date in the form YYYY-MM-DD";
        (!is_date(date.get_ref())).then(|| self.at(date, message))
    }

    fn empty(&self, value: &Spanned<String>, key: &str) -> Option<String> {
        let message = format!("`{key}` is empty");
        value
            .get_ref()
            .trim()
            .is_empty()
            .then(|| self.at(value, &message))
    }

    fn at<T>(&self, value: &Spanned<T>, message: &str) -> String {
        format!("{LOG}:{}: {message}", line(self.text, value.span().start))
    }
}

fn line(text: &str, offset: usize) -> usize {
    let before = text.as_bytes().get(..offset).unwrap_or_default();
    before.iter().filter(|byte| **byte == b'\n').count() + 1
}

/// Whether `text` is a day of the Gregorian calendar, as `YYYY-MM-DD`.
pub fn is_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    let year = number(year, 4).filter(|year| *year >= 1);
    let days = year.zip(number(month, 2)).and_then(|(y, m)| days_in(y, m));
    days.zip(number(day, 2))
        .is_some_and(|(days, day)| (1..=days).contains(&day))
}

fn days_in(year: u32, month: u32) -> Option<u32> {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    match month {
        2 if leap => Some(29),
        2 => Some(28),
        4 | 6 | 9 | 11 => Some(30),
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        _ => None,
    }
}

fn number(text: &str, digits: usize) -> Option<u32> {
    let all_digits = text.len() == digits && text.bytes().all(|byte| byte.is_ascii_digit());
    all_digits.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTRY: &str = r#"
[[file]]
path = "pack/language.toml"
author = "Claude Code"
model = "claude-opus-5-5"
saw = ["docs/kurmanji.md"]
prompts = "provenance/rules.md"
date = "2026-12-21"
"#;

    fn files(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    fn crate_files() -> BTreeSet<String> {
        files(&[LOG, "pack/language.toml", "provenance/rules.md"])
    }

    #[test]
    fn check_accepts_a_log_with_an_entry_for_each_file() {
        assert_eq!(check(ENTRY, &crate_files()), Vec::<String>::new());
    }

    #[test]
    fn check_accepts_an_entry_by_a_person_without_prompts() {
        let log = r#"
[[file]]
path = "pack/language.toml"
author = "A. Person"
saw = ["docs/kurmanji.md"]
date = "2026-12-21"
"#;
        assert_eq!(
            check(log, &files(&[LOG, "pack/language.toml"])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn check_reports_a_file_without_an_entry() {
        let mut present = crate_files();
        present.insert("src/lib.rs".to_string());
        assert_eq!(
            check(ENTRY, &present),
            ["src/lib.rs: no entry in provenance.toml"]
        );
    }

    #[test]
    fn check_reports_a_prompt_log_that_no_entry_names() {
        let mut present = crate_files();
        present.insert("provenance/old.md".to_string());
        assert_eq!(
            check(ENTRY, &present),
            ["provenance/old.md: no entry in provenance.toml names it"]
        );
    }

    #[test]
    fn check_reports_an_entry_for_a_file_that_is_missing() {
        assert_eq!(
            check(ENTRY, &files(&[LOG, "provenance/rules.md"])),
            ["provenance.toml:3: `path` names no file of the crate: pack/language.toml"]
        );
    }

    #[test]
    fn check_reports_an_entry_for_the_log_or_a_prompt_log() {
        for path in [LOG, "provenance/rules.md"] {
            let log = format!("{ENTRY}{}", ENTRY.replace("pack/language.toml", path));
            assert_eq!(
                check(&log, &crate_files()),
                [format!(
                    "provenance.toml:11: `path` may not name the log or a prompt log: {path}"
                )],
                "{path}"
            );
        }
    }

    #[test]
    fn check_reports_a_prompt_log_that_is_missing() {
        assert_eq!(
            check(ENTRY, &files(&[LOG, "pack/language.toml"])),
            ["provenance.toml:7: `prompts` names no file in provenance/: provenance/rules.md"]
        );
    }

    #[test]
    fn check_reports_a_prompt_log_outside_the_prompt_folder() {
        let log = ENTRY.replace("provenance/rules.md", "pack/language.toml");
        assert_eq!(
            check(&log, &files(&[LOG, "pack/language.toml"])),
            ["provenance.toml:7: `prompts` names no file in provenance/: pack/language.toml"]
        );
    }

    #[test]
    fn check_reports_empty_fields() {
        let log = ENTRY
            .replace("\"Claude Code\"", "\" \"")
            .replace("[\"docs/kurmanji.md\"]", "[]");
        assert_eq!(
            check(&log, &crate_files()),
            [
                "provenance.toml:4: `author` is empty",
                "provenance.toml:6: `saw` is empty"
            ]
        );
    }

    #[test]
    fn check_reports_an_empty_item_of_saw() {
        let log = ENTRY.replace("[\"docs/kurmanji.md\"]", "[\"a\", \"\"]");
        assert_eq!(
            check(&log, &crate_files()),
            ["provenance.toml:6: `saw` holds an empty item"]
        );
    }

    #[test]
    fn check_reports_a_date_that_is_not_a_calendar_date() {
        for date in [
            "2026-13-01",
            "2026-12-32",
            "26-12-21",
            "2026-12-21T10:00",
            "today",
            "2026-02-29",
            "2026-04-31",
            "1900-02-29",
            "0000-01-01",
        ] {
            let log = ENTRY.replace("2026-12-21", date);
            assert_eq!(
                check(&log, &crate_files()),
                ["provenance.toml:8: `date` is not a date in the form YYYY-MM-DD"],
                "{date}"
            );
        }
    }

    #[test]
    fn check_accepts_a_leap_day() {
        for date in ["2028-02-29", "2000-02-29"] {
            let log = ENTRY.replace("2026-12-21", date);
            assert_eq!(check(&log, &crate_files()), Vec::<String>::new(), "{date}");
        }
    }

    #[test]
    fn check_reports_an_empty_model() {
        let log = ENTRY.replace("\"claude-opus-5-5\"", "\" \"");
        assert_eq!(
            check(&log, &crate_files()),
            ["provenance.toml:5: `model` is empty"]
        );
    }

    #[test]
    fn check_accepts_a_crate_with_only_an_empty_log() {
        assert_eq!(check("", &files(&[LOG])), Vec::<String>::new());
    }

    #[test]
    fn check_reports_a_model_without_prompts() {
        let log = ENTRY.replace("prompts = \"provenance/rules.md\"\n", "");
        assert_eq!(
            check(&log, &files(&[LOG, "pack/language.toml"])),
            ["provenance.toml:5: `model` needs `prompts`"]
        );
    }

    #[test]
    fn check_reports_prompts_without_a_model() {
        let log = ENTRY.replace("model = \"claude-opus-5-5\"\n", "");
        assert_eq!(
            check(&log, &crate_files()),
            ["provenance.toml:6: `prompts` needs `model`"]
        );
    }

    #[test]
    fn check_names_the_line_of_a_missing_field() {
        let log = ENTRY.replace("author = \"Claude Code\"\n", "");
        let findings = check(&log, &crate_files());
        assert_eq!(findings.len(), 1);
        let finding = findings.join("");
        assert!(finding.starts_with("provenance.toml:2: "), "{finding}");
        assert!(finding.contains("missing field `author`"), "{finding}");
    }

    #[test]
    fn check_names_the_line_of_an_unknown_field() {
        let log = format!("{ENTRY}note = \"x\"\n");
        let finding = check(&log, &crate_files()).join("");
        assert!(finding.starts_with("provenance.toml:9: "), "{finding}");
    }

    #[test]
    fn check_accepts_a_complete_similarity_check() {
        let log = format!(
            "{ENTRY}{}",
            r#"
[similarity]
tool = "dolos 2.9"
against = "eSpeak NG ku_rules and ku_list at 1.52.0"
date = "2026-12-22"
result = "no shared passage of 5 lines or more"
"#
        );
        assert_eq!(check(&log, &crate_files()), Vec::<String>::new());
    }

    #[test]
    fn check_reports_a_complete_log_without_a_similarity_check() {
        let log = format!("complete = true\n{ENTRY}");
        assert_eq!(
            check(&log, &crate_files()),
            ["provenance.toml:1: `complete` needs `[similarity]`"]
        );
    }

    #[test]
    fn check_accepts_a_log_that_is_not_complete_without_a_similarity_check() {
        let log = format!("complete = false\n{ENTRY}");
        assert_eq!(check(&log, &crate_files()), Vec::<String>::new());
    }

    #[test]
    fn check_reports_an_incomplete_similarity_check() {
        let log = format!(
            "{ENTRY}{}",
            r#"
[similarity]
tool = "dolos 2.9"
against = "eSpeak NG ku_rules and ku_list at 1.52.0"
date = "soon"
result = ""
"#
        );
        assert_eq!(
            check(&log, &crate_files()),
            [
                "provenance.toml:13: `date` is not a date in the form YYYY-MM-DD",
                "provenance.toml:14: `result` is empty"
            ]
        );
    }
}
