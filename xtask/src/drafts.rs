//! Draft packs in `drafts/<code>/`, which no release ships.

use std::error::Error;
use std::fs::{self, DirEntry};
use std::io;
use std::path::Path;

use edeng::{LoadError, Pack};
use edeng_testkit::{run_examples, Failure};

use crate::audit;
use crate::new_pack::is_code;
use crate::schema::MANIFEST;

const DRAFTS: &str = "drafts";
const README: &str = "README.md";
const LICENCES: [&str; 2] = ["CC0-1.0", "MPL-2.0"];
const PLACEHOLDER_SOURCE: &str = "REPLACE";

/// One message for each entry of `drafts/` under `root` that is not a draft
/// pack that passes, in name order. `drafts/README.md` is no entry, and a
/// missing `drafts/` has none.
pub fn check_drafts(root: &Path) -> Vec<String> {
    match entries(&root.join(DRAFTS)) {
        Ok(entries) => entries.iter().filter_map(failure).collect(),
        Err(error) => vec![format!("{DRAFTS}: {error}")],
    }
}

fn entries(drafts: &Path) -> io::Result<Vec<DirEntry>> {
    let found = match fs::read_dir(drafts) {
        Ok(found) => found,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut entries = found.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(DirEntry::file_name);
    Ok(entries)
}

fn failure(entry: &DirEntry) -> Option<String> {
    let name = entry.file_name().to_string_lossy().into_owned();
    let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
    if name == README && !folder {
        return None;
    }
    if !folder || !is_code(&name) {
        let want = "not a folder named with three lowercase letters";
        return Some(format!("{DRAFTS}/{name}: {want}"));
    }
    let faults = faults(&entry.path(), &name);
    (!faults.is_empty()).then(|| format!("{DRAFTS}/{name}/{}", faults.join("; ")))
}

/// The findings of the data audit, or else those of the rules for drafts.
fn faults(draft: &Path, code: &str) -> Vec<String> {
    let audited = audit::audit(draft);
    if !audited.is_empty() {
        return audited;
    }
    draft_faults(draft, code).unwrap_or_else(|error| vec![error.to_string()])
}

fn draft_faults(draft: &Path, code: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let text = fs::read_to_string(draft.join(MANIFEST))?;
    let mut faults = manifest_faults(&toml::from_str(&text)?, code);
    faults.extend(example_faults(&text)?);
    Ok(faults)
}

fn manifest_faults(manifest: &toml::Table, code: &str) -> Vec<String> {
    let value = |key| manifest.get(key).and_then(toml::Value::as_str);
    let [language, source, licence] =
        ["language", "source", "licence"].map(|key| value(key).unwrap_or_default());
    let language = (language != code)
        .then(|| format!("`language` is `{language}`, not the folder name `{code}`"));
    let source = source
        .starts_with(PLACEHOLDER_SOURCE)
        .then(|| format!("`source` still starts with `{PLACEHOLDER_SOURCE}`"));
    let licence = (!LICENCES.contains(&licence))
        .then(|| format!("`licence` is `{licence}`, not {}", LICENCES.join(" or ")));
    let faults = [language, source, licence].into_iter().flatten();
    faults.map(|fault| format!("{MANIFEST}: {fault}")).collect()
}

fn example_faults(manifest: &str) -> Result<Vec<String>, LoadError> {
    let files = [(MANIFEST, manifest.as_bytes())];
    let report = run_examples(&Pack::new(&files))?;
    Ok(report.failures.iter().map(failed).collect())
}

fn failed(failure: &Failure) -> String {
    let unfired = ", and the rule under test did not fire";
    format!(
        "{}:{}: example `{}`: expected `{}`, got `{}`{}",
        failure.file,
        failure.line,
        failure.word,
        failure.expected,
        failure.got,
        if failure.fired { "" } else { unfired },
    )
}

#[cfg(all(test, unix))]
mod tests {
    use std::error::Error;
    use std::fs;

    use super::*;
    use crate::temp_dir::TempDir;

    const VALID: &str = r#"schema = 1
min_engine = "0.2.0-alpha.1"
language = "xyz"
inventory_version = 1
licence = "CC0-1.0"
source = "Words invented for this test"

[inventory]
vowels = ["a"]
consonants = ["k"]

[fold]
alphabet = "ak"
map = {}

[[pass]]
type = "letters"

[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]

[[pass.rule]]
match = "k"
sounds = "k"
examples = [["k", "k"]]
"#;

    const DEVANAGARI: &str = r#"schema = 1
min_engine = "0.2.0-alpha.1"
language = "xyz"
inventory_version = 1
licence = "CC0-1.0"
source = "Letters chosen for this test"

[inventory]
vowels = ["a"]
consonants = ["k"]

[fold]
alphabet = "क्"
map = {}

[[pass]]
type = "letters"

[[pass.rule]]
match = "क्"
sounds = "k"
examples = [["क्", "k"]]

[[pass.rule]]
match = "क"
sounds = "ka"
examples = [["क", "ka"]]
"#;

    fn root(test: &str, drafts: &[(&str, &str)]) -> Result<TempDir, Box<dyn Error>> {
        let root = TempDir::new(test)?;
        for (code, manifest) in drafts {
            let draft = root.path().join("drafts").join(code);
            fs::create_dir_all(&draft)?;
            fs::write(draft.join("language.toml"), manifest)?;
        }
        Ok(root)
    }

    fn check_one(test: &str, manifest: &str) -> Result<Vec<String>, Box<dyn Error>> {
        Ok(check_drafts(root(test, &[("xyz", manifest)])?.path()))
    }

    fn assert_one(messages: &[String], parts: &[&str]) {
        let holds = |only: &String| parts.iter().all(|part| only.contains(part));
        assert!(
            matches!(messages, [only] if holds(only)),
            "{parts:?}: {messages:?}"
        );
    }

    #[test]
    fn valid_draft_passes() -> Result<(), Box<dyn Error>> {
        assert_eq!(check_one("draft-valid", VALID)?, Vec::<String>::new());
        let mpl = VALID.replace("CC0-1.0", "MPL-2.0");
        assert_eq!(check_one("draft-mpl", &mpl)?, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn failing_example_names_the_draft_and_the_rule() -> Result<(), Box<dyn Error>> {
        let wrong = VALID.replace(r#"[["k", "k"]]"#, r#"[["k", "a"]]"#);
        let messages = check_one("draft-example", &wrong)?;
        let want = "drafts/xyz/language.toml:27: example `k`: expected `a`, got `k`";
        assert_eq!(messages, [want]);
        Ok(())
    }

    #[test]
    fn an_example_whose_rule_does_not_fire_fails() -> Result<(), Box<dyn Error>> {
        let silent = VALID.replace(r#"[["k", "k"]]"#, r#"[["a", "a"]]"#);
        let messages = check_one("draft-unfired", &silent)?;
        assert_one(&messages, &["language.toml:27:", "did not fire"]);
        Ok(())
    }

    #[test]
    fn every_fault_of_a_draft_is_in_one_message() -> Result<(), Box<dyn Error>> {
        let wrong = VALID
            .replace(r#"[["k", "k"]]"#, r#"[["k", "a"]]"#)
            .replace("CC0-1.0", "CC-BY-4.0");
        let messages = check_one("draft-many", &wrong)?;
        assert_one(&messages, &["CC-BY-4.0", "; language.toml:27:"]);
        Ok(())
    }

    #[test]
    fn a_load_error_names_the_file_and_the_line() -> Result<(), Box<dyn Error>> {
        let unknown = VALID.replace(r#"sounds = "k""#, r#"sounds = "q""#);
        let messages = check_one("draft-load", &unknown)?;
        assert_one(&messages, &["drafts/xyz/language.toml:26:"]);
        Ok(())
    }

    #[test]
    fn language_other_than_the_folder_name_fails() -> Result<(), Box<dyn Error>> {
        let other = VALID.replace(r#"language = "xyz""#, r#"language = "abc""#);
        let messages = check_one("draft-language", &other)?;
        assert_one(&messages, &["drafts/xyz/", "`abc`", "`xyz`"]);
        Ok(())
    }

    #[test]
    fn placeholder_source_fails() -> Result<(), Box<dyn Error>> {
        for (test, source) in [("draft-todo", "REPLACE: it"), ("draft-bare", "REPLACE")] {
            let manifest = VALID.replace("Words invented for this test", source);
            let messages = check_one(test, &manifest)?;
            assert_one(&messages, &["drafts/xyz/language.toml", "REPLACE"]);
        }
        Ok(())
    }

    #[test]
    fn unknown_licence_fails() -> Result<(), Box<dyn Error>> {
        let other = VALID.replace("CC0-1.0", "CC-BY-4.0");
        let messages = check_one("draft-licence", &other)?;
        assert_one(&messages, &["drafts/xyz/", "`CC-BY-4.0`"]);
        Ok(())
    }

    #[test]
    fn empty_drafts_folder_passes() -> Result<(), Box<dyn Error>> {
        let root = root("draft-empty", &[])?;
        assert_eq!(check_drafts(root.path()), Vec::<String>::new());
        fs::create_dir(root.path().join("drafts"))?;
        fs::write(root.path().join("drafts/README.md"), "drafts")?;
        assert_eq!(check_drafts(root.path()), Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn every_failing_draft_is_reported_in_name_order() -> Result<(), Box<dyn Error>> {
        let drafts = [("zzz", VALID), ("xyz", VALID), ("abc", VALID)];
        let root = root("draft-all", &drafts)?;
        let messages = check_drafts(root.path());
        assert!(
            matches!(messages.as_slice(), [first, last]
                if first.starts_with("drafts/abc/") && last.starts_with("drafts/zzz/")),
            "{messages:?}"
        );
        Ok(())
    }

    #[test]
    fn a_folder_that_is_not_a_language_code_fails() -> Result<(), Box<dyn Error>> {
        for (test, name) in [("draft-long", "xyzw"), ("draft-upper", "XYZ")] {
            let root = root(test, &[(name, VALID)])?;
            let messages = check_drafts(root.path());
            assert_one(&messages, &[name, "three lowercase letters"]);
        }
        Ok(())
    }

    #[test]
    fn a_file_in_the_drafts_folder_fails() -> Result<(), Box<dyn Error>> {
        let root = root("draft-stray", &[("xyz", VALID)])?;
        fs::write(root.path().join("drafts/abc.toml"), VALID)?;
        assert_one(&check_drafts(root.path()), &["drafts/abc.toml"]);
        Ok(())
    }

    #[test]
    fn a_draft_without_a_manifest_fails() -> Result<(), Box<dyn Error>> {
        let root = root("draft-bare-folder", &[])?;
        fs::create_dir_all(root.path().join("drafts/xyz"))?;
        let messages = check_drafts(root.path());
        assert_one(&messages, &["drafts/xyz/language.toml: missing"]);
        Ok(())
    }

    #[test]
    fn a_file_that_the_draft_does_not_list_fails() -> Result<(), Box<dyn Error>> {
        let root = root("draft-extra", &[("xyz", VALID)])?;
        fs::write(root.path().join("drafts/xyz/words.tsv"), "")?;
        assert_one(&check_drafts(root.path()), &["words.tsv: not listed"]);
        Ok(())
    }

    #[test]
    fn a_drafts_path_that_cannot_be_listed_fails() -> Result<(), Box<dyn Error>> {
        let root = root("draft-not-folder", &[])?;
        fs::write(root.path().join("drafts"), "")?;
        assert_one(&check_drafts(root.path()), &["drafts: "]);
        Ok(())
    }

    #[test]
    fn a_draft_with_combining_marks_passes_when_its_examples_hold() -> Result<(), Box<dyn Error>> {
        let messages = check_one("draft-virama", DEVANAGARI)?;
        assert_eq!(messages, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn a_failing_example_with_a_combining_mark_is_reported() -> Result<(), Box<dyn Error>> {
        let wrong = DEVANAGARI.replace(r#"[["क्", "k"]]"#, r#"[["क्", "ka"]]"#);
        let messages = check_one("draft-virama-wrong", &wrong)?;
        assert_one(&messages, &["`क्`", "expected `ka`, got `k`"]);
        Ok(())
    }
}
