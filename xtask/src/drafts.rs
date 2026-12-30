//! Draft packs in `drafts/<code>/`, which no release ships.

use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;

use edeng::{LoadError, Pack};
use edeng_testkit::{run_examples, Failure};

use crate::audit::{self, printable, Notice, PackFiles};
use crate::new_language::present;
use crate::new_pack::{check_code, is_code};
use crate::schema::MANIFEST;

const DRAFTS: &str = "drafts";
const README: &str = "README.md";
const LICENCES: [&str; 2] = ["CC0-1.0", "MPL-2.0"];
const PLACEHOLDER_SOURCE: &str = "REPLACE";

/// One message for each entry of `drafts/` under `root` that is not a draft
/// pack that passes, in name order, each on one line. `drafts/README.md` is no
/// entry unless it is a folder or a symbolic link, and a missing `drafts/` has
/// none.
pub fn check_drafts(root: &Path) -> Vec<String> {
    let failures = match names_in(&root.join(DRAFTS)) {
        Ok(names) => names.iter().filter_map(|n| failure(root, n)).collect(),
        Err(error) => vec![format!("{DRAFTS}: {error}")],
    };
    failures.iter().map(|failure| printable(failure)).collect()
}

/// The names in `drafts`, which must not be a symbolic link.
fn names_in(drafts: &Path) -> io::Result<Vec<OsString>> {
    match fs::symlink_metadata(drafts) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Ok(found) if found.is_symlink() => Err(io::Error::other("a symbolic link")),
        _ => in_order(fs::read_dir(drafts)?.map(|entry| Ok(entry?.file_name()))),
    }
}

fn in_order(names: impl Iterator<Item = io::Result<OsString>>) -> io::Result<Vec<OsString>> {
    let mut names = names.collect::<io::Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

/// The files of the draft `code` under `root`, or `None` without that draft. A
/// draft that [`check_drafts`] refuses is an error with its message.
pub(crate) fn checked_draft(root: &Path, code: &str) -> Result<Option<PackFiles>, String> {
    let names = names_in(&root.join(DRAFTS)).map_err(|error| format!("{DRAFTS}: {error}"))?;
    if !names.iter().any(|name| name == code) {
        return Ok(None);
    }
    let files = passed(root, code);
    files.map(Some).map_err(|failure| printable(&failure))
}

fn failure(root: &Path, entry: &OsString) -> Option<String> {
    let path = root.join(DRAFTS).join(entry);
    let name = entry.to_string_lossy();
    let readme = name == README
        && fs::symlink_metadata(&path).is_ok_and(|found| !found.is_symlink() && !found.is_dir());
    (!readme).then(|| passed(root, &name).err()).flatten()
}

/// The files of the draft `name` under `root`, or why that entry of `drafts/` is
/// no draft that passes.
fn passed(root: &Path, name: &str) -> Result<PackFiles, String> {
    let path = &root.join(DRAFTS).join(name);
    let found = fs::symlink_metadata(path);
    let found = found.map_err(|error| format!("{DRAFTS}/{name}: {error}"))?;
    if found.is_symlink() {
        return Err(format!("{DRAFTS}/{name}: a symbolic link"));
    }
    if !found.is_dir() || !is_code(name) {
        let want = "not a folder named with three lowercase letters";
        return Err(format!("{DRAFTS}/{name}: {want}"));
    }
    open_code(root, name).map_err(|why| format!("{DRAFTS}/{name}: {why}"))?;
    checked(path, name).map_err(|faults| format!("{DRAFTS}/{name}/{}", faults.join("; ")))
}

/// Fails when no draft may have the three-letter `code`.
fn open_code(root: &Path, code: &str) -> Result<(), String> {
    check_code(code).map_err(|_| {
        format!("`{code}` means no linguistic content and belongs to the template pack")
    })?;
    let krate = format!("crates/edeng-{code}");
    if !present(&root.join(&krate))? {
        return Ok(());
    }
    Err(format!(
        "eDeng already ships this language as {krate}. \
         Move your changes into {krate}/pack, then delete {DRAFTS}/{code}"
    ))
}

/// The files of a pack that passes the data audit and then the rules for drafts.
fn checked(draft: &Path, code: &str) -> Result<PackFiles, Vec<String>> {
    let files = audit::audited(draft, Notice::Ignore)?;
    let mut faults = draft_faults(&files, code);
    faults.extend(folder_faults(draft));
    match faults.is_empty() {
        true => Ok(files),
        false => Err(faults),
    }
}

/// One fault for each folder in the draft, which [`crate::new_language`] could
/// not move.
fn folder_faults(draft: &Path) -> Vec<String> {
    let names = match names_in(draft) {
        Ok(names) => names,
        Err(error) => return vec![error.to_string()],
    };
    let folders = names.iter().filter(|name| draft.join(name).is_dir());
    let fault = |name: &OsString| {
        let name = name.to_string_lossy();
        format!("{name}: a folder, and a draft holds files only")
    };
    folders.map(fault).collect()
}

/// The faults of the rules for drafts, or why they could not be checked.
fn draft_faults(files: &PackFiles, code: &str) -> Vec<String> {
    read_faults(files, code).unwrap_or_else(|error| vec![error.to_string()])
}

fn read_faults(files: &PackFiles, code: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let mut faults = manifest_faults(&toml::from_str(&files.manifest)?, code);
    faults.extend(example_faults(files)?);
    Ok(faults)
}

fn manifest_faults(manifest: &toml::Table, code: &str) -> Vec<String> {
    let language = text(manifest, "language");
    let language = (language != code)
        .then(|| format!("`language` is `{language}`, not the folder name `{code}`"));
    let data = manifest.get("data").and_then(toml::Value::as_array);
    let data = data.into_iter().flatten();
    let data = data.filter_map(toml::Value::as_table).flat_map(|entry| {
        let of = format!(" of `{}`", text(entry, "file"));
        rights_faults(entry, &of)
    });
    let faults = language.into_iter().chain(rights_faults(manifest, ""));
    let faults = faults.chain(data);
    faults.map(|fault| format!("{MANIFEST}: {fault}")).collect()
}

fn text<'a>(table: &'a toml::Table, key: &str) -> &'a str {
    let value = table.get(key).and_then(toml::Value::as_str);
    value.unwrap_or_default()
}

/// The faults of the `source` and `licence` of the manifest or of one `[[data]]`
/// entry, which `of` names.
fn rights_faults(table: &toml::Table, of: &str) -> Vec<String> {
    let source = source_fault(text(table, "source"));
    let source = source.map(|fault| format!("`source`{of} {fault}"));
    let licence = text(table, "licence");
    let licence = (!LICENCES.contains(&licence)).then(|| {
        let allowed = LICENCES.join(" or ");
        format!("`licence`{of} is `{licence}`, not {allowed}")
    });
    source.into_iter().chain(licence).collect()
}

fn source_fault(source: &str) -> Option<String> {
    let words = source.trim_start_matches(|c: char| !c.is_alphanumeric());
    if words.is_empty() {
        return Some("has no letter or digit".to_string());
    }
    let first = words.split(|c: char| !c.is_alphanumeric()).next();
    let placeholder = words.starts_with(PLACEHOLDER_SOURCE)
        || first.is_some_and(|word| word.eq_ignore_ascii_case(PLACEHOLDER_SOURCE));
    placeholder.then(|| format!("still starts with `{PLACEHOLDER_SOURCE}`"))
}

fn example_faults(files: &PackFiles) -> Result<Vec<String>, LoadError> {
    let report = run_examples(&Pack::new(&files.named()))?;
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
pub(crate) mod tests {
    use std::error::Error;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;

    use super::*;
    use crate::temp_dir::TempDir;

    pub(crate) const VALID: &str = r#"schema = 1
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
    fn a_folder_in_a_draft_fails() -> Result<(), Box<dyn Error>> {
        let root = root("draft-subfolder", &[("xyz", VALID)])?;
        fs::create_dir(root.path().join("drafts/xyz/audio"))?;
        let want = "drafts/xyz/audio: a folder, and a draft holds files only";
        assert_eq!(check_drafts(root.path()), [want]);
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
    fn a_draft_of_no_linguistic_content_is_refused() -> Result<(), Box<dyn Error>> {
        let manifest = VALID.replace(r#""xyz""#, r#""zxx""#);
        let root = root("draft-zxx", &[("zxx", &manifest)])?;
        let messages = check_drafts(root.path());
        assert_one(&messages, &["drafts/zxx: ", "no linguistic content"]);
        Ok(())
    }

    #[test]
    fn a_draft_of_a_shipped_language_is_refused() -> Result<(), Box<dyn Error>> {
        let root = root("draft-shipped", &[("xyz", VALID)])?;
        fs::create_dir_all(root.path().join("crates/edeng-xyz"))?;
        let want = "drafts/xyz: eDeng already ships this language as crates/edeng-xyz. \
            Move your changes into crates/edeng-xyz/pack, then delete drafts/xyz";
        assert_eq!(check_drafts(root.path()), [want]);
        let error = checked_draft(root.path(), "xyz").err();
        assert_eq!(error.as_deref(), Some(want));
        Ok(())
    }

    #[test]
    fn a_draft_without_a_licence_key_fails() -> Result<(), Box<dyn Error>> {
        let manifest = VALID.replace("licence = \"CC0-1.0\"\n", "");
        let messages = check_one("draft-no-licence-key", &manifest)?;
        let want = "drafts/xyz/language.toml:1: missing field `licence`";
        assert_eq!(messages, [want]);
        Ok(())
    }

    #[test]
    fn a_draft_without_a_source_key_fails() -> Result<(), Box<dyn Error>> {
        let manifest = VALID.replace("source = \"Words invented for this test\"\n", "");
        let messages = check_one("draft-no-source-key", &manifest)?;
        let want = "drafts/xyz/language.toml:1: missing field `source`";
        assert_eq!(messages, [want]);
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

    pub(crate) const WORD_LIST: &str = r#"
[[data]]
file = "words.tsv"
licence = "CC0-1.0"
source = "Words invented for this test"

[[example]]
text = "kak"
out = "a."
"#;

    fn with_word_list(test: &str, entry: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let manifest = format!("{VALID}{entry}");
        let root = root(test, &[("xyz", &manifest)])?;
        let list = "written\tsay\tnote\nkak\t/a/\t\n";
        fs::write(root.path().join("drafts/xyz/words.tsv"), list)?;
        Ok(check_drafts(root.path()))
    }

    #[test]
    fn a_draft_with_a_word_list_reads_its_examples_with_it() -> Result<(), Box<dyn Error>> {
        let messages = with_word_list("draft-list", WORD_LIST)?;
        assert_eq!(messages, Vec::<String>::new());
        Ok(())
    }

    pub(crate) const VOLUNTEER_LIST: &str = r#"
[[data]]
file = "volunteers.tsv"
licence = "CC0-1.0"
source = "Words volunteered for this test"

[[example]]
text = "kk"
out = "a."
"#;

    fn with_both_lists(test: &str, entry: &str, list: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let manifest = format!("{VALID}{WORD_LIST}{entry}");
        let root = root(test, &[("xyz", &manifest)])?;
        let draft = root.path().join("drafts/xyz");
        fs::write(draft.join("words.tsv"), "written\tsay\tnote\nkak\t/a/\t\n")?;
        fs::write(draft.join("volunteers.tsv"), list)?;
        Ok(check_drafts(root.path()))
    }

    #[test]
    fn a_draft_with_both_lists_reads_its_examples_with_them() -> Result<(), Box<dyn Error>> {
        let list = "written\tsay\tnote\nkk\t/a/\t\n";
        let messages = with_both_lists("draft-both", VOLUNTEER_LIST, list)?;
        assert_eq!(messages, Vec::<String>::new());
        Ok(())
    }

    #[test]
    fn a_volunteer_entry_has_its_own_licence_and_source_check() -> Result<(), Box<dyn Error>> {
        let entry = VOLUNTEER_LIST
            .replace("CC0-1.0", "GPL-3.0")
            .replace("Words volunteered for this test", "replace me");
        let list = "written\tsay\tnote\nkk\t/a/\t\n";
        let messages = with_both_lists("draft-both-rights", &entry, list)?;
        let parts = [
            "`licence` of `volunteers.tsv` is `GPL-3.0`",
            "`source` of `volunteers.tsv`",
        ];
        assert_one(&messages, &parts);
        Ok(())
    }

    #[test]
    fn a_word_in_both_lists_of_a_draft_names_both_files() -> Result<(), Box<dyn Error>> {
        let list = "written\tsay\tnote\nkak\t/a/\t\n";
        let messages = with_both_lists("draft-both-twice", VOLUNTEER_LIST, list)?;
        assert_one(&messages, &["volunteers.tsv:2:", "line 2 of words.tsv"]);
        Ok(())
    }

    #[test]
    fn a_data_entry_needs_a_licence_and_a_source_of_a_draft() -> Result<(), Box<dyn Error>> {
        let entry = WORD_LIST
            .replace("CC0-1.0", "GPL-3.0")
            .replace("Words invented for this test", "replace me");
        let messages = with_word_list("draft-list-rights", &entry)?;
        let parts = [
            "`licence` of `words.tsv` is `GPL-3.0`",
            "`source` of `words.tsv`",
        ];
        assert_one(&messages, &parts);
        Ok(())
    }

    #[test]
    fn a_source_that_names_nothing_or_starts_with_replace_fails() -> Result<(), Box<dyn Error>> {
        let sources = [" REPLACE me", "replace me", "(Replace) it", "\u{200b}", "-"];
        for (at, source) in sources.iter().enumerate() {
            let manifest = VALID.replace("Words invented for this test", source);
            let messages = check_one(&format!("draft-source-{at}"), &manifest)?;
            assert_one(&messages, &["language.toml: `source`"]);
        }
        Ok(())
    }

    #[test]
    fn a_source_that_only_mentions_replacing_passes() -> Result<(), Box<dyn Error>> {
        let manifest = VALID.replace("Words invented", "Replacement words invented");
        assert_eq!(
            check_one("draft-replacement", &manifest)?,
            Vec::<String>::new()
        );
        Ok(())
    }

    #[test]
    fn a_pack_value_cannot_start_a_line_of_the_log() -> Result<(), Box<dyn Error>> {
        let spoof = VALID.replace("CC0-1.0", "x\\n::error::spoof\\u001b");
        let messages = check_one("draft-spoof", &spoof)?;
        assert_one(&messages, &["x\\n::error::spoof\\u{1b}"]);
        assert!(!messages.concat().contains(char::is_control));
        Ok(())
    }

    #[test]
    fn a_file_name_cannot_start_a_line_of_the_log() -> Result<(), Box<dyn Error>> {
        let root = root("draft-spoof-name", &[])?;
        fs::create_dir(root.path().join("drafts"))?;
        fs::write(root.path().join("drafts/x\n::error::spoof"), "")?;
        let messages = check_drafts(root.path());
        assert_one(&messages, &["drafts/x\\n::error::spoof: "]);
        Ok(())
    }

    #[test]
    fn a_manifest_that_is_not_utf8_is_named() -> Result<(), Box<dyn Error>> {
        let root = root("draft-bytes", &[("xyz", VALID)])?;
        fs::write(root.path().join("drafts/xyz/language.toml"), [0xff])?;
        assert_one(
            &check_drafts(root.path()),
            &["drafts/xyz/language.toml: the file is not UTF-8"],
        );
        Ok(())
    }

    #[test]
    fn a_folder_in_place_of_the_manifest_is_named() -> Result<(), Box<dyn Error>> {
        let root = root("draft-manifest-folder", &[])?;
        fs::create_dir_all(root.path().join("drafts/xyz/language.toml"))?;
        assert_one(
            &check_drafts(root.path()),
            &["drafts/xyz/language.toml: not a regular file"],
        );
        Ok(())
    }

    #[test]
    fn a_data_file_that_is_not_a_regular_file_is_not_read() -> Result<(), Box<dyn Error>> {
        let manifest = format!("{VALID}{WORD_LIST}");
        let root = root("draft-socket", &[("xyz", &manifest)])?;
        let list = root.path().join("drafts/xyz/words.tsv");
        let _socket = UnixListener::bind(list)?;
        assert_one(
            &check_drafts(root.path()),
            &["words.tsv: not a regular file"],
        );
        Ok(())
    }

    #[test]
    fn a_linked_manifest_is_refused_before_it_is_read() -> Result<(), Box<dyn Error>> {
        let root = root("draft-linked-manifest", &[])?;
        let draft = root.path().join("drafts/xyz");
        fs::create_dir_all(&draft)?;
        fs::write(root.path().join("target"), "not a pack")?;
        symlink(root.path().join("target"), draft.join("language.toml"))?;
        let want = "drafts/xyz/language.toml: a symbolic link";
        assert_eq!(check_drafts(root.path()), [want]);
        Ok(())
    }

    #[test]
    fn a_linked_entry_says_that_it_is_a_link() -> Result<(), Box<dyn Error>> {
        let root = root("draft-linked-entry", &[("xyz", VALID)])?;
        let drafts = root.path().join("drafts");
        symlink("xyz", drafts.join("abc"))?;
        symlink("nowhere", drafts.join("README.md"))?;
        let want = [
            "drafts/README.md: a symbolic link",
            "drafts/abc: a symbolic link",
        ];
        assert_eq!(check_drafts(root.path()), want);
        Ok(())
    }

    #[test]
    fn a_linked_drafts_folder_is_reported() -> Result<(), Box<dyn Error>> {
        for (test, target) in [("draft-dangling", "nowhere"), ("draft-folder-link", ".")] {
            let root = root(test, &[])?;
            symlink(target, root.path().join("drafts"))?;
            assert_eq!(check_drafts(root.path()), ["drafts: a symbolic link"]);
        }
        Ok(())
    }

    #[test]
    fn the_notice_of_the_drafts_folder_is_not_read() -> Result<(), Box<dyn Error>> {
        let root = root("draft-notice", &[("xyz", VALID)])?;
        fs::write(root.path().join("target"), "REPLACE: name")?;
        symlink(
            root.path().join("target"),
            root.path().join("drafts/NOTICE"),
        )?;
        let want = "drafts/NOTICE: a symbolic link";
        assert_eq!(check_drafts(root.path()), [want]);
        Ok(())
    }

    #[test]
    fn a_source_that_starts_with_the_placeholder_fails() -> Result<(), Box<dyn Error>> {
        let sources = [
            "REPLACEME",
            "REPLACE2 this",
            "(REPLACEME)",
            "Replace2 it",
            "rePlace",
        ];
        let refused = sources.map(|source| source_fault(source).is_some());
        assert_eq!(refused, [true, true, true, false, true]);
        assert_eq!(source_fault("Replacement dictionary, 2019"), None);
        Ok(())
    }

    #[test]
    fn a_pack_whose_examples_cannot_run_is_reported() {
        let files = PackFiles {
            manifest: "schema = 1".to_string(),
            data: Vec::new(),
        };
        assert_one(&draft_faults(&files, "xyz"), &["language.toml:1: "]);
    }

    #[test]
    fn names_are_put_in_order() -> io::Result<()> {
        let names = ["zzz", "README.md", "abc"].map(|name| Ok(OsString::from(name)));
        assert_eq!(in_order(names.into_iter())?, ["README.md", "abc", "zzz"]);
        Ok(())
    }

    #[test]
    fn the_data_audit_checks_the_drafts_of_its_root() -> Result<(), Box<dyn Error>> {
        let wrong = VALID.replace(r#"[["k", "k"]]"#, r#"[["k", "a"]]"#);
        let root = root("draft-wired", &[("xyz", &wrong)])?;
        fs::create_dir(root.path().join("crates"))?;
        let findings = audit::audit_packs(root.path()).err().map(|e| e.to_string());
        let want = "drafts/xyz/language.toml:27: example `k`";
        assert!(findings.is_some_and(|findings| findings.contains(want)));
        Ok(())
    }

    #[test]
    fn a_folder_named_as_the_readme_is_not_skipped() -> Result<(), Box<dyn Error>> {
        let root = root("draft-readme-folder", &[])?;
        fs::create_dir_all(root.path().join("drafts/README.md"))?;
        assert_one(
            &check_drafts(root.path()),
            &["drafts/README.md: not a folder"],
        );
        Ok(())
    }

    #[test]
    fn a_file_named_as_a_language_code_is_not_a_draft() -> Result<(), Box<dyn Error>> {
        let root = root("draft-code-file", &[])?;
        fs::create_dir(root.path().join("drafts"))?;
        fs::write(root.path().join("drafts/abc"), "")?;
        assert_one(&check_drafts(root.path()), &["drafts/abc: not a folder"]);
        Ok(())
    }

    #[test]
    fn an_empty_source_and_a_failing_text_example_fail() -> Result<(), Box<dyn Error>> {
        let empty = VALID.replace("Words invented for this test", "");
        let messages = check_one("draft-no-source", &empty)?;
        assert_one(&messages, &["language.toml:6: `source` is empty"]);
        let text = format!("{VALID}\n[[example]]\ntext = \"ak\"\nout = \"a.\"\n");
        let messages = check_one("draft-text", &text)?;
        assert_one(&messages, &["example `ak`: expected `a.`, got `ak.`"]);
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
