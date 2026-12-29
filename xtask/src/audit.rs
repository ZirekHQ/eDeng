use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsStr;
use std::fs::{self, DirEntry};
use std::io;
use std::path::Path;

use edeng::{Pack, Phonemizer};

use crate::drafts::check_drafts;
use crate::new_pack::TEMPLATE;
use crate::provenance;
use crate::schema::{packs, root, MANIFEST};

const REPLACE: &str = "REPLACE:";

/// Fails with one line for each finding in any pack and for each draft that
/// does not pass.
pub fn audit_packs() -> Result<(), Box<dyn Error>> {
    let mut findings: Vec<String> = packs()?
        .iter()
        .flat_map(|pack| {
            let findings = audit(pack).into_iter();
            findings.map(move |finding| format!("{}: {finding}", pack.display()))
        })
        .collect();
    findings.extend(check_drafts(&root()));
    if findings.is_empty() {
        Ok(())
    } else {
        Err(findings.join("\n").into())
    }
}

/// Why the pack does not load, or which files and `[[data]]` entries do not
/// match.
pub fn audit(pack: impl AsRef<Path>) -> Vec<String> {
    findings(pack.as_ref()).unwrap_or_else(|error| vec![error.to_string()])
}

fn findings(pack: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let manifest = pack.join(MANIFEST);
    let exists = manifest.try_exists();
    if !exists.map_err(|error| format!("{MANIFEST}: {error}"))? {
        return Ok(vec![format!("{MANIFEST}: missing from the pack")]);
    }
    let text = fs::read_to_string(manifest)?;
    Phonemizer::from_toml_named(MANIFEST, &text)?;
    let listed = listed(&text)?;
    let mut present = BTreeSet::new();
    add_files(pack, "", Links::Refuse, &mut present)?;
    present.remove(MANIFEST);
    let mut findings = differences(&listed, &present);
    findings.extend(placeholders(pack)?);
    if findings.is_empty() {
        load(pack, &text, &present)?;
    }
    findings.extend(logged(pack)?);
    Ok(findings)
}

/// The faults of the provenance log of the crate that holds the pack, with
/// paths from the pack.
fn logged(pack: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let faults = pack.parent().map(provenance::audit).transpose();
    let faults = faults.map_err(|error| format!("../{error}"))?;
    let faults = faults.into_iter().flatten();
    Ok(faults.map(|fault| format!("../{fault}")).collect())
}

/// Lists each file of a pack other than the template that still holds a
/// `REPLACE:` text of the template.
fn placeholders(pack: &Path) -> io::Result<Vec<String>> {
    let is_template = pack.parent().and_then(Path::file_name) == Some(OsStr::new(TEMPLATE));
    let mut found = Vec::new();
    for name in [MANIFEST, "../NOTICE"].iter().filter(|_| !is_template) {
        match fs::read_to_string(pack.join(name)) {
            Ok(text) if text.contains(REPLACE) => {
                found.push(format!("{name}: still holds `{REPLACE}`"));
            }
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(found)
}

/// Fails when the manifest and its data files do not load as one pack.
fn load(pack: &Path, manifest: &str, data: &BTreeSet<String>) -> Result<(), Box<dyn Error>> {
    let read = |name: &String| fs::read(pack.join(name));
    let contents = data.iter().map(read).collect::<io::Result<Vec<_>>>()?;
    let names = data.iter().map(String::as_str);
    let mut files: Vec<_> = names.zip(contents.iter().map(Vec::as_slice)).collect();
    files.push((MANIFEST, manifest.as_bytes()));
    Phonemizer::from_pack(&Pack::new(&files))?;
    Ok(())
}

fn differences(listed: &BTreeSet<String>, present: &BTreeSet<String>) -> Vec<String> {
    let unlisted = present.difference(listed);
    let unlisted = unlisted.map(|file| format!("{file}: not listed in [[data]]"));
    let missing = listed.difference(present);
    let missing = missing.map(|file| format!("{file}: listed in [[data]] but missing"));
    unlisted.chain(missing).collect()
}

fn listed(text: &str) -> Result<BTreeSet<String>, toml::de::Error> {
    let manifest: toml::Table = toml::from_str(text)?;
    let data = manifest.get("data").and_then(toml::Value::as_array);
    let files = data.into_iter().flatten();
    let names = files.filter_map(|entry| entry.get("file")?.as_str());
    Ok(names.map(str::to_string).collect())
}

/// What a walk does with a symbolic link.
#[derive(Clone, Copy)]
pub(crate) enum Links<'a> {
    /// Every link is an error.
    Refuse,
    /// A link to a file outside this canonical crate root is left out. A link
    /// into the crate, to a folder, or without a target is an error.
    OutOfCrate(&'a Path),
}

pub(crate) fn add_files(
    dir: &Path,
    prefix: &str,
    links: Links<'_>,
    files: &mut BTreeSet<String>,
) -> Result<(), Box<dyn Error>> {
    fs::read_dir(dir)?.try_for_each(|entry| add_entry(&entry?, prefix, links, files))
}

fn add_entry(
    entry: &DirEntry,
    prefix: &str,
    links: Links<'_>,
    files: &mut BTreeSet<String>,
) -> Result<(), Box<dyn Error>> {
    let name = entry_name(entry, prefix)?;
    let kind = entry.file_type()?;
    if kind.is_symlink() {
        return Ok(linked(&entry.path(), &name, links)?);
    }
    if kind.is_dir() {
        return add_files(&entry.path(), &format!("{name}/"), links, files);
    }
    files.insert(name);
    Ok(())
}

fn linked(path: &Path, name: &str, links: Links<'_>) -> Result<(), String> {
    let Links::OutOfCrate(krate) = links else {
        return Err(format!("{name}: a symbolic link"));
    };
    let target = fs::canonicalize(path).map_err(|error| format!("{name}: {error}"))?;
    if target.starts_with(krate) {
        return Err(format!("{name}: a symbolic link into the crate"));
    }
    let kind = fs::metadata(&target).map_err(|error| format!("{name}: {error}"))?;
    if !kind.is_file() {
        return Err(format!("{name}: a symbolic link to a folder"));
    }
    Ok(())
}

fn entry_name(entry: &DirEntry, prefix: &str) -> Result<String, String> {
    match entry.file_name().into_string() {
        Ok(name) => Ok(format!("{prefix}{name}")),
        Err(name) => {
            let name = name.to_string_lossy();
            Err(format!("{prefix}{name}: the file name is not UTF-8"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use crate::temp_dir::TempDir;

    const FIXTURE_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/audit");

    fn fixture(name: &str) -> Vec<String> {
        audit(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests")
                .join(name),
        )
    }

    #[test]
    fn audit_reports_a_listed_file_that_is_missing() {
        assert_eq!(
            fixture("missing"),
            ["absent.tsv: listed in [[data]] but missing"]
        );
    }

    #[test]
    fn audit_reaches_into_subdirectories() {
        assert_eq!(fixture("nested"), ["sub/extra.tsv: not listed in [[data]]"]);
    }

    #[test]
    fn audit_reports_a_replace_text_outside_the_template() {
        assert_eq!(
            fixture("placeholder/crates/edeng-xyz/pack"),
            [
                "language.toml: still holds `REPLACE:`",
                "../NOTICE: still holds `REPLACE:`"
            ]
        );
    }

    #[test]
    fn audit_accepts_a_replace_text_in_the_template() {
        let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/edeng-template/pack");
        assert_eq!(audit(template), Vec::<String>::new());
    }

    #[test]
    fn audit_reports_a_crate_file_missing_from_the_provenance_log() {
        assert_eq!(
            fixture("logged/pack"),
            ["../src/lib.rs: no entry in provenance.toml"]
        );
    }

    #[test]
    fn audit_reports_a_pack_that_does_not_load() {
        assert_eq!(
            fixture("unloadable"),
            ["language.toml:1: unsupported schema 2"]
        );
    }

    #[test]
    fn audit_names_a_missing_manifest() {
        assert_eq!(
            fixture("bare/crates/edeng-kmr/pack"),
            ["language.toml: missing from the pack"]
        );
    }

    #[test]
    fn audit_reports_a_data_file_without_licence_and_source() {
        assert_eq!(audit(FIXTURE_DIR), ["extra.tsv: not listed in [[data]]"]);
    }

    #[test]
    fn audit_reports_a_data_file_that_does_not_load() {
        assert_eq!(
            fixture("broken_data"),
            ["words.tsv:1: the first line must be `written`, `say`, `note`, separated by tabs"]
        );
    }

    #[cfg(unix)]
    fn pack_without_data(test: &str) -> io::Result<TempDir> {
        let pack = TempDir::new(test)?;
        let manifest = include_str!("../tests/nested/language.toml");
        fs::write(pack.path().join(MANIFEST), manifest)?;
        Ok(pack)
    }

    #[cfg(unix)]
    #[test]
    fn audit_rejects_a_symbolic_link() -> io::Result<()> {
        let pack = pack_without_data("audit-symlink")?;
        std::os::unix::fs::symlink("nowhere", pack.path().join("words.tsv"))?;
        assert_eq!(audit(pack.path()), ["words.tsv: a symbolic link"]);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn audit_names_a_dangling_log_link_from_the_pack() -> io::Result<()> {
        let krate = TempDir::new("audit-log-link")?;
        let pack = krate.path().join("pack");
        fs::create_dir(&pack)?;
        let manifest = include_str!("../tests/nested/language.toml");
        fs::write(pack.join(MANIFEST), manifest)?;
        std::os::unix::fs::symlink("nowhere", krate.path().join(provenance::LOG))?;
        assert_eq!(audit(&pack), ["../provenance.toml: a symbolic link"]);
        Ok(())
    }

    #[cfg(unix)]
    fn logged_crate(test: &str) -> io::Result<TempDir> {
        let krate = TempDir::new(test)?;
        fs::create_dir(krate.path().join("pack"))?;
        let manifest = include_str!("../tests/nested/language.toml");
        fs::write(krate.path().join("pack").join(MANIFEST), manifest)?;
        let log = "[[file]]\npath = \"pack/language.toml\"\nauthor = \"A test\"\nsaw = [\"docs/kurmanji.md\"]\ndate = \"2026-12-21\"\n";
        fs::write(krate.path().join(provenance::LOG), log)?;
        Ok(krate)
    }

    #[cfg(unix)]
    #[test]
    fn audit_skips_a_crate_link_to_a_file_outside_the_crate() -> io::Result<()> {
        let krate = logged_crate("audit-licence-link")?;
        let shared = TempDir::new("audit-licence-target")?;
        fs::write(shared.path().join("LICENSE"), "licence")?;
        let link = krate.path().join("LICENSE");
        std::os::unix::fs::symlink(shared.path().join("LICENSE"), link)?;
        assert_eq!(audit(krate.path().join("pack")), Vec::<String>::new());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn audit_rejects_a_crate_link_into_the_crate() -> io::Result<()> {
        let krate = logged_crate("audit-inner-link")?;
        std::os::unix::fs::symlink("pack/language.toml", krate.path().join("ALIAS"))?;
        let findings = audit(krate.path().join("pack"));
        assert_eq!(findings, ["../ALIAS: a symbolic link into the crate"]);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn audit_rejects_a_crate_link_to_a_folder_outside_the_crate() -> io::Result<()> {
        let krate = logged_crate("audit-folder-link")?;
        let shared = TempDir::new("audit-folder-target")?;
        std::os::unix::fs::symlink(shared.path(), krate.path().join("SHARED"))?;
        let findings = audit(krate.path().join("pack"));
        assert_eq!(findings, ["../SHARED: a symbolic link to a folder"]);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn audit_rejects_a_crate_link_to_nothing() -> io::Result<()> {
        let krate = logged_crate("audit-dangling-link")?;
        std::os::unix::fs::symlink("missing", krate.path().join("GONE"))?;
        let findings = audit(krate.path().join("pack"));
        assert!(matches!(findings.as_slice(), [only] if only.starts_with("../GONE: ")));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn audit_does_not_call_an_unreadable_manifest_missing() -> io::Result<()> {
        let pack = TempDir::new("audit-loop")?;
        std::os::unix::fs::symlink(MANIFEST, pack.path().join(MANIFEST))?;
        let findings = audit(pack.path()).join("\n");
        let expected = "language.toml: Too many levels of symbolic links";
        assert!(findings.starts_with(expected), "{findings}");
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn audit_reports_a_file_name_that_is_not_utf8() -> io::Result<()> {
        use std::os::unix::ffi::OsStringExt;

        let pack = pack_without_data("audit-name")?;
        let name = std::ffi::OsString::from_vec(vec![0xff]);
        fs::write(pack.path().join(name), "")?;
        assert_eq!(audit(pack.path()), ["\u{fffd}: the file name is not UTF-8"]);
        Ok(())
    }
}
