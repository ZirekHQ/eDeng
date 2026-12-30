//! Moves a draft pack into a new language crate.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs::{self, DirEntry};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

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
/// error, and so is a `drafts/<code>.moving` that an interrupted run left. A
/// failure before the crate is complete leaves the draft and no new
/// crate. A draft that no longer holds what was copied is kept beside the
/// complete crate, and that is an error.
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
    refuse_leftover(&krate, &draft)?;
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

/// Where [`take`] puts the draft while it compares and removes it.
fn aside_of(draft: &Path) -> PathBuf {
    draft.with_extension("moving")
}

/// Fails when an interrupted run left the draft aside.
fn refuse_leftover(krate: &Path, draft: &Path) -> Result<(), String> {
    let aside = aside_of(draft);
    if !present(&aside)? {
        return Ok(());
    }
    let into = match present(krate)? {
        true => krate.join("pack"),
        false => draft.to_path_buf(),
    };
    let (aside, into) = (aside.display(), into.display());
    Err(format!(
        "{aside} is left from an interrupted run: nothing changed\n\
         Copy what you need from it into {into}, then delete {aside}"
    ))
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
    let Some(files) = files else {
        return Ok(Done::Template);
    };
    remove(&root.join("drafts").join(code), &krate, &files).map(|()| Done::Moved)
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

/// Removes the draft when it still holds exactly the `files` that the crate got.
fn remove(draft: &Path, krate: &Path, files: &PackFiles) -> Result<(), String> {
    take(draft, files).map_err(|(kept, error)| {
        let (krate, kept) = (krate.display(), kept.display());
        format!(
            "{krate} is complete, but {kept} could not be removed: {error}\n\
             Copy any change into {krate}/pack first. Delete {kept} yourself"
        )
    })
}

/// Renames the draft before it reads it, so that no later save by its path can
/// land in what is removed. An error names the folder that holds the draft.
fn take(draft: &Path, files: &PackFiles) -> Result<(), (PathBuf, io::Error)> {
    let aside = aside_of(draft);
    fs::rename(draft, &aside).map_err(|error| (draft.to_path_buf(), error))?;
    remove_copied(&aside, files).map_err(|error| {
        let restored = fs::rename(&aside, draft).is_ok();
        let kept = if restored { draft.to_path_buf() } else { aside };
        (kept, error)
    })
}

fn remove_copied(dir: &Path, files: &PackFiles) -> io::Result<()> {
    if !holds_only(dir, files)? {
        return Err(io::Error::other("it no longer holds what was copied"));
    }
    delete(dir, files)
}

/// Removes the copied files by name, then `dir`, which fails and keeps what
/// else is in it.
fn delete(dir: &Path, files: &PackFiles) -> io::Result<()> {
    let mut copied = files.named().into_iter();
    copied.try_for_each(|(name, _)| fs::remove_file(dir.join(name)))?;
    fs::remove_dir(dir)
}

/// Whether `dir` holds each of `files` with its bytes, and nothing else.
fn holds_only(dir: &Path, files: &PackFiles) -> io::Result<bool> {
    let copied: BTreeMap<_, _> = files.named().into_iter().collect();
    let mut found = 0;
    for entry in fs::read_dir(dir)? {
        if !is_copy(&entry?, &copied)? {
            return Ok(false);
        }
        found += 1;
    }
    Ok(found == copied.len())
}

fn is_copy(entry: &DirEntry, copied: &BTreeMap<&str, &[u8]>) -> io::Result<bool> {
    let name = entry.file_name();
    let Some(&bytes) = name.to_str().and_then(|name| copied.get(name)) else {
        return Ok(false);
    };
    Ok(entry.file_type()?.is_file() && fs::read(entry.path())? == bytes)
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
        match fs::remove_dir_all(root.join("drafts")) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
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

    /// Runs the command with a save that lands while the workspace is locked, and
    /// asserts that the draft stays as the save left it.
    fn assert_kept(test: &str, save: fn(&Path) -> io::Result<()>) -> Result<(), Box<dyn Error>> {
        let root = with_list(test)?;
        let draft = root.path().join("drafts/xyz");
        let mut saved = BTreeMap::new();
        let result = add(root.path(), "xyz", || {
            save(&draft)?;
            saved = snapshot(&draft)?;
            Ok(())
        });
        let krate = root.path().join("crates/edeng-xyz");
        let paths = [&draft, &krate].map(|path| path.display().to_string());
        let holds = |error: &String| paths.iter().all(|path| error.contains(path));
        assert!(result.as_ref().is_err_and(holds), "{result:?}");
        assert_eq!(snapshot(&draft)?, saved);
        assert_eq!(fs::read_dir(root.path().join("drafts"))?.count(), 1);
        Ok(())
    }

    #[test]
    fn a_file_saved_during_the_move_keeps_the_draft() -> Result<(), Box<dyn Error>> {
        assert_kept("new-language-saved", |draft| {
            fs::write(draft.join("words.tsv"), "written\tsay\tnote\n")
        })
    }

    #[test]
    fn a_file_added_during_the_move_keeps_the_draft() -> Result<(), Box<dyn Error>> {
        assert_kept("new-language-added", |draft| {
            fs::write(draft.join("notes.txt"), "new")
        })
    }

    #[test]
    fn a_folder_added_during_the_move_keeps_the_draft() -> Result<(), Box<dyn Error>> {
        assert_kept("new-language-folder", |draft| {
            fs::create_dir(draft.join("audio"))
        })
    }

    #[test]
    fn a_file_removed_during_the_move_keeps_the_draft() -> Result<(), Box<dyn Error>> {
        assert_kept("new-language-removed", |draft| {
            fs::remove_file(draft.join("words.tsv"))
        })
    }

    #[test]
    fn a_file_added_after_the_comparison_is_not_removed() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-late")?;
        let draft = root.path().join("drafts/xyz");
        let files = checked_draft(root.path(), "xyz")?.ok_or("no draft")?;
        fs::write(draft.join("notes.txt"), "new")?;
        assert!(delete(&draft, &files).is_err());
        assert_eq!(fs::read_to_string(draft.join("notes.txt"))?, "new");
        Ok(())
    }

    #[test]
    fn a_draft_with_a_folder_is_refused_before_anything_is_created() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-subfolder")?;
        fs::create_dir(root.path().join("drafts/xyz/audio"))?;
        assert_refused(root.path(), &["drafts/xyz/audio: a folder"])?;
        Ok(())
    }

    fn leftover(root: &Path) -> io::Result<String> {
        let aside = root.join("drafts/xyz.moving");
        fs::create_dir_all(&aside)?;
        fs::write(aside.join("words.tsv"), LIST)?;
        Ok(aside.display().to_string())
    }

    #[test]
    fn a_leftover_folder_beside_the_crate_is_an_error() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-leftover-crate")?;
        assert_eq!(locked(root.path())?, Done::Moved);
        let aside = leftover(root.path())?;
        let pack = root.path().join("crates/edeng-xyz/pack");
        let pack = pack.display().to_string();
        assert_refused(root.path(), &[&aside, &pack, "delete"])?;
        Ok(())
    }

    #[test]
    fn a_leftover_folder_beside_a_new_draft_is_named() -> Result<(), Box<dyn Error>> {
        let root = with_list("new-language-leftover-draft")?;
        let aside = leftover(root.path())?;
        let draft = root.path().join("drafts/xyz").display().to_string();
        assert_refused(root.path(), &[&aside, &draft, "delete"])?;
        Ok(())
    }

    #[test]
    fn the_command_takes_one_code() {
        let two = ["tur".to_string(), "fas".to_string()];
        assert!(run(&two).is_err());
        assert!(run(&[]).is_err());
    }
}
