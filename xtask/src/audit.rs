use std::collections::BTreeSet;
use std::error::Error;
use std::fs::{self, DirEntry};
use std::io;
use std::path::Path;

use edeng::Phonemizer;

use crate::schema::{packs, MANIFEST};

/// Fails with one line for each finding in any pack.
pub fn audit_packs() -> Result<(), Box<dyn Error>> {
    let findings: Vec<String> = packs()?
        .iter()
        .flat_map(|pack| {
            let findings = audit(pack).into_iter();
            findings.map(move |finding| format!("{}: {finding}", pack.display()))
        })
        .collect();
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
    if !manifest.is_file() {
        return Ok(vec![format!("{MANIFEST}: missing from the pack")]);
    }
    let text = fs::read_to_string(manifest)?;
    Phonemizer::from_toml_named(MANIFEST, &text)?;
    let listed = listed(&text)?;
    let mut present = BTreeSet::new();
    add_files(pack, "", &mut present)?;
    present.remove(MANIFEST);
    Ok(differences(&listed, &present))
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

fn add_files(dir: &Path, prefix: &str, files: &mut BTreeSet<String>) -> io::Result<()> {
    fs::read_dir(dir)?.try_for_each(|entry| add_entry(&entry?, prefix, files))
}

fn add_entry(entry: &DirEntry, prefix: &str, files: &mut BTreeSet<String>) -> io::Result<()> {
    let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
    if entry.file_type()?.is_dir() {
        return add_files(&entry.path(), &format!("{name}/"), files);
    }
    files.insert(name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
