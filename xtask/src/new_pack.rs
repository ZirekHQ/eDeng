use std::error::Error;
use std::fmt;
use std::fs::{self, DirEntry};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::{schema, Step};

pub const TEMPLATE: &str = "edeng-template";
const PLACEHOLDER: &str = "zxx";
const USAGE: &str = "usage: cargo xtask new-pack <three-letter ISO 639-3 code>";
const LOCK: &[&str] = &["update", "--workspace", "--offline"];

#[derive(Debug)]
pub(crate) enum NewPackError {
    Code(String),
    Exists(PathBuf),
    Copy(io::Error),
}

impl fmt::Display for NewPackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Code(code) => write!(f, "`{code}` is not a language code\n{USAGE}"),
            Self::Exists(path) => write!(f, "{}: already exists", path.display()),
            Self::Copy(source) => write!(f, "could not copy {TEMPLATE}: {source}"),
        }
    }
}

impl Error for NewPackError {}

/// Creates `crates/edeng-<code>` for the one code in `args` and adds it to
/// `Cargo.lock`. When the copy or the lock fails, no new crate stays, or the
/// error names the crate that could not be removed.
pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [code] = args else {
        return Err(USAGE.into());
    };
    let root = schema::root();
    add(&root, code, || lock(&root))?;
    writeln!(io::stdout(), "created crates/edeng-{code}")?;
    Ok(())
}

/// Adds the new members of the workspace at `root` to its `Cargo.lock`.
pub(crate) fn lock(root: &Path) -> Result<(), Box<dyn Error>> {
    Ok(Step::cargo("lock", LOCK).run_in(root)?)
}

/// Copies the template to `crates/edeng-<code>` and runs `finish`. If `finish`
/// fails, the new crate is removed.
pub(crate) fn add(
    root: &Path,
    code: &str,
    finish: impl FnOnce() -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let pack = create(root, code)?;
    finish().map_err(|error| undone(&pack, error.to_string()).into())
}

fn undone(target: &Path, error: String) -> String {
    match fs::remove_dir_all(target) {
        Ok(()) => error,
        Err(cleanup) => format!("{error}\n{} stays: {cleanup}", target.display()),
    }
}

fn create(root: &Path, code: &str) -> Result<PathBuf, NewPackError> {
    check_code(code)?;
    let crates = root.join("crates");
    let target = crates.join(format!("edeng-{code}"));
    fs::create_dir(&target).map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => NewPackError::Exists(target.clone()),
        _ => NewPackError::Copy(error),
    })?;
    copy(&crates.join(TEMPLATE), &target, code).map_err(|error| {
        let message = undone(&target, error.to_string());
        NewPackError::Copy(io::Error::new(error.kind(), message))
    })?;
    Ok(target)
}

/// Whether `code` is three lowercase letters.
pub fn is_code(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_lowercase())
}

/// Fails unless `code` names a language: [`is_code`] and not the template's.
pub(crate) fn check_code(code: &str) -> Result<(), NewPackError> {
    if is_code(code) && code != PLACEHOLDER {
        Ok(())
    } else {
        Err(NewPackError::Code(code.to_string()))
    }
}

fn copy(from: &Path, to: &Path, code: &str) -> io::Result<()> {
    fs::read_dir(from)?.try_for_each(|entry| {
        let entry = entry?;
        copy_entry(&entry, to, code).map_err(|error| {
            let message = format!("{}: {error}", entry.path().display());
            io::Error::new(error.kind(), message)
        })
    })
}

fn copy_entry(entry: &DirEntry, to: &Path, code: &str) -> io::Result<()> {
    let source = entry.path();
    let target = to.join(entry.file_name());
    let kind = entry.file_type()?;
    if kind.is_symlink() {
        return link(&fs::read_link(source)?, &target);
    }
    if kind.is_dir() {
        fs::create_dir(&target)?;
        return copy(&source, &target, code);
    }
    fs::write(target, renamed(&fs::read_to_string(source)?, code))
}

fn renamed(text: &str, code: &str) -> String {
    text.replace(TEMPLATE, &format!("edeng-{code}"))
        .replace("edeng_template", &format!("edeng_{code}"))
        .replace(PLACEHOLDER, code)
        .replace("publish = false\n", "")
}

#[cfg(unix)]
fn link(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

#[cfg(windows)]
fn link(original: &Path, link: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(original, link)
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use crate::temp_dir::TempDir;

    pub(crate) fn workspace(test: &str) -> Result<TempDir, Box<dyn Error>> {
        let root = TempDir::new(test)?;
        let template = root.path().join("crates").join(TEMPLATE);
        // A directory left by an earlier run with the same process id.
        let _ = fs::remove_dir_all(root.path().join("crates"));
        fs::create_dir_all(&template)?;
        duplicate(&schema::root().join("crates").join(TEMPLATE), &template)?;
        Ok(root)
    }

    fn duplicate(from: &Path, to: &Path) -> io::Result<()> {
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let target = to.join(entry.file_name());
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                link(&fs::read_link(entry.path())?, &target)?;
            } else if kind.is_dir() {
                fs::create_dir(&target)?;
                duplicate(&entry.path(), &target)?;
            } else {
                fs::copy(entry.path(), target)?;
            }
        }
        Ok(())
    }

    fn texts(dir: &Path, found: &mut Vec<String>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                texts(&path, found)?;
            } else {
                found.push(fs::read_to_string(path)?);
            }
        }
        Ok(())
    }

    #[test]
    fn the_new_pack_holds_every_template_file_renamed() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-pack-files")?;
        let pack = create(root.path(), "tur")?;
        assert_eq!(pack, root.path().join("crates/edeng-tur"));
        let manifest = fs::read_to_string(pack.join("Cargo.toml"))?;
        assert!(manifest.contains("name = \"edeng-tur\""), "{manifest}");
        assert!(!manifest.contains("publish"), "{manifest}");
        let tests = fs::read_to_string(pack.join("tests/pack.rs"))?;
        assert!(tests.contains("edeng_tur::pack()"), "{tests}");
        let data = fs::read_to_string(pack.join("pack/language.toml"))?;
        assert!(data.contains("language = \"tur\""), "{data}");
        let mut found = Vec::new();
        texts(&pack, &mut found)?;
        let mut template = Vec::new();
        texts(&root.path().join("crates").join(TEMPLATE), &mut template)?;
        assert_eq!(found.len(), template.len());
        let left = ["edeng-template", "edeng_template", "zxx"];
        assert!(!found.iter().any(|t| left.iter().any(|l| t.contains(l))));
        Ok(())
    }

    #[test]
    fn the_licence_stays_a_link_to_the_root_licence() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-pack-licence")?;
        let pack = create(root.path(), "tur")?;
        let link = fs::read_link(pack.join("LICENSE"))?;
        assert_eq!(link, Path::new("../../LICENSE"));
        Ok(())
    }

    #[test]
    fn a_code_that_is_not_three_small_letters_is_rejected() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-pack-code")?;
        for code in ["", "tu", "turk", "TUR", "tü", "../", "a-b", "zxx"] {
            let result = create(root.path(), code);
            assert!(matches!(result, Err(NewPackError::Code(_))), "{code}");
        }
        assert_eq!(fs::read_dir(root.path().join("crates"))?.count(), 1);
        Ok(())
    }

    #[test]
    fn an_existing_crate_is_left_unchanged() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-pack-exists")?;
        let existing = root.path().join("crates/edeng-kmr");
        fs::create_dir(&existing)?;
        let result = create(root.path(), "kmr");
        assert!(matches!(result, Err(NewPackError::Exists(_))));
        assert_eq!(fs::read_dir(existing)?.count(), 0);
        Ok(())
    }

    #[test]
    fn a_failed_copy_leaves_no_crate() -> Result<(), Box<dyn Error>> {
        let root = TempDir::new("new-pack-no-template")?;
        fs::create_dir(root.path().join("crates"))?;
        let result = create(root.path(), "tur");
        assert!(matches!(result, Err(NewPackError::Copy(_))));
        assert!(!root.path().join("crates/edeng-tur").exists());
        Ok(())
    }

    #[test]
    fn a_failed_lock_leaves_no_crate() -> Result<(), Box<dyn Error>> {
        let root = workspace("new-pack-lock")?;
        let result = add(root.path(), "tur", || Err("no lock".into()));
        assert!(result.is_err());
        assert!(!root.path().join("crates/edeng-tur").exists());
        Ok(())
    }

    #[test]
    fn a_crate_that_cannot_be_removed_is_named() -> Result<(), Box<dyn Error>> {
        let root = TempDir::new("new-pack-cleanup")?;
        let missing = root.path().join("crates/edeng-tur");
        let message = undone(&missing, "no lock".to_string());
        assert!(message.starts_with("no lock\n"), "{message}");
        assert!(
            message.contains(&missing.display().to_string()),
            "{message}"
        );
        Ok(())
    }

    #[test]
    fn the_command_takes_one_code() {
        let two = ["tur".to_string(), "fas".to_string()];
        assert!(run(&two).is_err());
        assert!(run(&[]).is_err());
    }
}
