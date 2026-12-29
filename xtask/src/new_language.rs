//! Moves a draft pack into a new language crate.

use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::audit::PackFiles;
use crate::drafts::checked_draft;
use crate::new_pack;
use crate::schema::{self, MANIFEST};

const USAGE: &str = "usage: cargo xtask new-language <three-letter ISO 639-3 code>";
const NEXT: &str = "`cargo xtask check` fails until you finish the steps of the guide \
    \"Add a language pack\": docs/modules/ROOT/pages/new-language.adoc";
const FILES: &str = r#"const FILES: &[(&str, &[u8])] = &[("language.toml", MANIFEST.as_bytes())];"#;

#[derive(Debug, PartialEq)]
enum Done {
    Moved,
    Template,
    Nothing,
}

/// Runs [`new_language`] in this repository for the one code in `args`.
pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [code] = args else {
        return Err(USAGE.into());
    };
    Ok(new_language(&schema::root(), code)?)
}

/// Creates `crates/edeng-<code>` in the workspace at `root`, moves the pack of
/// `drafts/<code>/` into it when that draft exists, and prints what it did. An
/// existing crate without a draft is left unchanged; with a draft it is an
/// error. A failure before the draft is removed leaves the draft and no new
/// crate.
pub fn new_language(root: &Path, code: &str) -> Result<(), String> {
    let done = add(root, code, || new_pack::lock(root))?;
    writeln!(io::stdout(), "{}", report(&done, code)).map_err(|error| error.to_string())
}

fn report(done: &Done, code: &str) -> String {
    let krate = format!("crates/edeng-{code}");
    match done {
        Done::Moved => format!("created {krate} with the pack of drafts/{code}/\n{NEXT}"),
        Done::Template => format!("created {krate} with the template pack\n{NEXT}"),
        Done::Nothing => format!("{krate} exists and there is no draft: nothing changed"),
    }
}

fn add(
    root: &Path,
    code: &str,
    lock: impl FnOnce() -> Result<(), Box<dyn Error>>,
) -> Result<Done, String> {
    new_pack::check_code(code).map_err(|_| format!("`{code}` is not a language code\n{USAGE}"))?;
    let krate = root.join("crates").join(format!("edeng-{code}"));
    let draft = root.join("drafts").join(code);
    match (present(&krate)?, present(&draft)?) {
        (true, true) => Err(format!(
            "{} and {} both exist: nothing changed",
            krate.display(),
            draft.display()
        )),
        (true, false) => Ok(Done::Nothing),
        (false, _) => create(root, code, lock),
    }
}

/// Whether anything, a symbolic link included, is at `path`.
fn present(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn create(
    root: &Path,
    code: &str,
    lock: impl FnOnce() -> Result<(), Box<dyn Error>>,
) -> Result<Done, String> {
    let files = checked_draft(root, code)?;
    let krate = root.join("crates").join(format!("edeng-{code}"));
    let finish = || {
        files.as_ref().map_or(Ok(()), |files| fill(&krate, files))?;
        lock()
    };
    new_pack::add(root, code, finish).map_err(|error| error.to_string())?;
    let Some(_) = files else {
        return Ok(Done::Template);
    };
    remove(&root.join("drafts").join(code), &krate).map(|()| Done::Moved)
}

fn fill(krate: &Path, files: &PackFiles) -> Result<(), Box<dyn Error>> {
    let pack = krate.join("pack");
    fs::write(pack.join(MANIFEST), &files.manifest)?;
    files
        .data
        .iter()
        .try_for_each(|(name, data)| fs::write(pack.join(name), data))?;
    embed(&krate.join("src/lib.rs"), &files.data)
}

/// Adds the data files to the files that the crate embeds.
fn embed(lib: &Path, data: &[(String, Vec<u8>)]) -> Result<(), Box<dyn Error>> {
    if data.is_empty() {
        return Ok(());
    }
    let source = fs::read_to_string(lib)?;
    if !source.contains(FILES) {
        let want = "no `FILES` line to add the data files to";
        return Err(format!("{}: {want}", lib.display()).into());
    }
    fs::write(lib, source.replacen(FILES, &files_constant(data), 1))?;
    Ok(())
}

fn files_constant(data: &[(String, Vec<u8>)]) -> String {
    let entries: Vec<_> = data.iter().map(|(name, _)| file_entry(name)).collect();
    format!(
        "const FILES: &[(&str, &[u8])] = &[\n    (\"language.toml\", MANIFEST.as_bytes()),\n{}];",
        entries.concat()
    )
}

fn file_entry(name: &str) -> String {
    let path = format!("../pack/{name}");
    format!("    ({name:?}, include_bytes!({path:?})),\n")
}

fn remove(draft: &Path, krate: &Path) -> Result<(), String> {
    fs::remove_dir_all(draft).map_err(|error| {
        let (krate, draft) = (krate.display(), draft.display());
        format!(
            "{krate} is complete, but {draft} could not be removed: {error}\n\
             Delete {draft} yourself"
        )
    })
}

#[cfg(all(test, unix))]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::io;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    use super::*;
    use crate::drafts::tests::{VALID, WORD_LIST};
    use crate::new_pack::tests::workspace;
    use crate::temp_dir::TempDir;

    /// The notes and the source name what the copy of the template replaces.
    const LIST: &str = "written\tsay\tnote\nkak\t/a/\tzxx edeng-template edeng_template\n";

    fn listed_manifest() -> String {
        let manifest = format!("{VALID}{WORD_LIST}");
        manifest.replace("invented for", "zxx edeng-template edeng_template for")
    }

    fn draft(root: &Path, manifest: &str) -> io::Result<PathBuf> {
        let draft = root.join("drafts/xyz");
        // A directory left by an earlier run with the same process id.
        let _ = fs::remove_dir_all(root.join("drafts"));
        fs::create_dir_all(&draft)?;
        fs::write(draft.join("language.toml"), manifest)?;
        Ok(draft)
    }

    fn with_list(test: &str) -> Result<TempDir, Box<dyn Error>> {
        let root = workspace(test)?;
        let draft = draft(root.path(), &listed_manifest())?;
        fs::write(draft.join("words.tsv"), LIST)?;
        Ok(root)
    }

    /// Every path under `dir`, with the bytes of a file or the target of a link.
    fn snapshot(dir: &Path) -> io::Result<BTreeMap<PathBuf, Vec<u8>>> {
        let mut found = BTreeMap::new();
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                found.extend(snapshot(&path)?);
                found.insert(path, Vec::new());
            } else if kind.is_symlink() {
                let target = fs::read_link(&path)?;
                found.insert(path, target.into_os_string().into_encoded_bytes());
            } else {
                let bytes = fs::read(&path)?;
                found.insert(path, bytes);
            }
        }
        Ok(found)
    }

    fn locked(root: &Path) -> Result<Done, String> {
        add(root, "xyz", || Ok(()))
    }

    fn assert_refused(root: &Path, parts: &[&str]) -> io::Result<()> {
        let before = snapshot(root)?;
        let result = add(root, "xyz", || Err("the lock ran".into()));
        let holds = |error: &String| parts.iter().all(|part| error.contains(part));
        assert!(result.as_ref().is_err_and(holds), "{result:?}");
        assert_eq!(snapshot(root)?, before);
        Ok(())
    }

    #[test]
    fn moves_the_draft_into_the_new_crate() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-move")?;
        assert_eq!(locked(root.path())?, Done::Moved);
        let krate = root.path().join("crates/edeng-xyz");
        let manifest = fs::read_to_string(krate.join("pack/language.toml"))?;
        assert_eq!(manifest, listed_manifest());
        assert_eq!(fs::read_to_string(krate.join("pack/words.tsv"))?, LIST);
        let package = fs::read_to_string(krate.join("Cargo.toml"))?;
        assert!(package.contains("name = \"edeng-xyz\""), "{package}");
        let lib = fs::read_to_string(krate.join("src/lib.rs"))?;
        let entry = r#"("words.tsv", include_bytes!("../pack/words.tsv")),"#;
        assert!(lib.contains(entry), "{lib}");
        assert!(!root.path().join("drafts/xyz").exists());
        Ok(())
    }

    #[test]
    fn without_a_draft_keeps_the_template_pack() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-language-template")?;
        assert_eq!(locked(root.path())?, Done::Template);
        let krate = root.path().join("crates/edeng-xyz");
        let manifest = fs::read_to_string(krate.join("pack/language.toml"))?;
        assert!(manifest.contains("source = \"REPLACE:"), "{manifest}");
        assert!(manifest.contains("language = \"xyz\""), "{manifest}");
        Ok(())
    }

    #[test]
    fn second_run_changes_nothing() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-twice")?;
        locked(root.path())?;
        let before = snapshot(root.path())?;
        let result = add(root.path(), "xyz", || Err("the lock ran".into()));
        assert_eq!(result, Ok(Done::Nothing));
        new_language(root.path(), "xyz")?;
        assert_eq!(snapshot(root.path())?, before);
        Ok(())
    }

    #[test]
    fn rejects_a_code_that_is_not_three_lowercase_letters() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-language-code")?;
        let before = snapshot(root.path())?;
        for code in ["", "tu", "turk", "TUR", "tü", "../", "a-b", "zxx"] {
            let result = new_language(root.path(), code);
            let usage = |error: &String| error.contains("cargo xtask new-language");
            assert!(result.as_ref().is_err_and(usage), "{code}: {result:?}");
        }
        assert_eq!(snapshot(root.path())?, before);
        Ok(())
    }

    #[test]
    fn a_draft_that_fails_the_check_is_refused_before_any_write() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-language-bad")?;
        let wrong = VALID.replace("CC0-1.0", "CC-BY-4.0");
        draft(root.path(), &wrong)?;
        assert_refused(root.path(), &["drafts/xyz/", "`CC-BY-4.0`"])?;
        Ok(())
    }

    #[test]
    fn a_link_in_a_draft_is_not_followed() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-link")?;
        let list = root.path().join("drafts/xyz/words.tsv");
        fs::write(root.path().join("secret"), LIST)?;
        fs::remove_file(&list)?;
        symlink(root.path().join("secret"), list)?;
        assert_refused(root.path(), &["words.tsv: a symbolic link"])?;
        Ok(())
    }

    #[test]
    fn a_linked_draft_or_drafts_folder_is_not_followed() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-language-linked-draft")?;
        let real = draft(root.path(), VALID)?;
        let moved = root.path().join("real");
        fs::rename(&real, &moved)?;
        symlink(&moved, &real)?;
        assert_refused(root.path(), &["drafts/xyz: a symbolic link"])?;
        fs::remove_file(&real)?;
        fs::rename(&moved, &real)?;
        fs::rename(root.path().join("drafts"), &moved)?;
        symlink(&moved, root.path().join("drafts"))?;
        assert_refused(root.path(), &["drafts: a symbolic link"])?;
        Ok(())
    }

    #[test]
    fn a_failed_lock_keeps_the_draft_and_leaves_no_crate() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-lock")?;
        let before = snapshot(root.path())?;
        let result = add(root.path(), "xyz", || Err("no lock".into()));
        assert_eq!(result, Err("no lock".to_string()));
        assert_eq!(snapshot(root.path())?, before);
        Ok(())
    }

    #[test]
    fn a_crate_with_a_draft_is_left_unchanged() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-both")?;
        let krate = root.path().join("crates/edeng-xyz");
        fs::create_dir(&krate)?;
        let paths = [krate, root.path().join("drafts/xyz")];
        let [krate, draft] = paths.map(|path| path.display().to_string());
        assert_refused(root.path(), &[&krate, &draft])?;
        Ok(())
    }

    #[test]
    fn a_template_without_the_files_line_leaves_the_draft() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-files")?;
        fs::write(root.path().join("crates/edeng-template/src/lib.rs"), "")?;
        let before = snapshot(root.path())?;
        let result = locked(root.path());
        assert!(
            result.as_ref().is_err_and(|e| e.contains("`FILES`")),
            "{result:?}"
        );
        assert_eq!(snapshot(root.path())?, before);
        Ok(())
    }

    #[test]
    fn a_draft_that_cannot_be_removed_is_to_be_deleted_by_hand() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-stays")?;
        let draft = root.path().join("drafts/xyz");
        // A file in place of the folder fails the removal for every user, root included.
        let result = add(root.path(), "xyz", || {
            fs::remove_dir_all(&draft)?;
            Ok(fs::write(&draft, "")?)
        });
        let want = format!("Delete {} yourself", draft.display());
        let holds = |error: &String| error.contains("is complete") && error.contains(&want);
        assert!(result.as_ref().is_err_and(holds), "{result:?}");
        assert!(root
            .path()
            .join("crates/edeng-xyz/pack/words.tsv")
            .is_file());
        Ok(())
    }

    #[test]
    fn the_command_takes_one_code() {
        let two = ["tur".to_string(), "fas".to_string()];
        assert!(run(&two).is_err());
        assert!(run(&[]).is_err());
    }
}
