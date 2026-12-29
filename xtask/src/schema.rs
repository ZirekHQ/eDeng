use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "language.toml";

const TEST_PACK: &str = "xtask/tests/pack";

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// [`packs_of`] this repository.
#[cfg(test)]
pub fn packs() -> io::Result<Vec<PathBuf>> {
    packs_of(&root())
}

/// Every `crates/*/pack` directory of the repository at `root`, and the test
/// pack.
pub fn packs_of(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut packs = packs_in(root)?;
    packs.push(root.join(TEST_PACK));
    Ok(packs)
}

fn packs_in(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut packs = Vec::new();
    for entry in fs::read_dir(root.join("crates"))? {
        let pack = entry?.path().join("pack");
        if is_directory(&pack)? {
            packs.push(pack);
        }
    }
    packs.sort();
    Ok(packs)
}

/// Whether `path` is a directory. A missing path, or one below a file, is not.
fn is_directory(path: &Path) -> io::Result<bool> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(false),
        Err(e) => Err(io::Error::new(e.kind(), format!("{}: {e}", path.display()))),
    }
}

pub fn generate_schema() -> String {
    format!("{:#}\n", edeng::pack_schema().as_value())
}

pub fn write_schema() -> io::Result<()> {
    fs::write(
        root().join("schema/language.schema.json"),
        generate_schema(),
    )
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;
    #[cfg(unix)]
    use crate::temp_dir::TempDir;

    fn validate(pack: &Path) -> Vec<String> {
        match fs::read_to_string(pack.join(MANIFEST)) {
            Ok(text) => violations(&text),
            Err(error) => vec![error.to_string()],
        }
    }

    fn violations(text: &str) -> Vec<String> {
        schema_errors(text).unwrap_or_else(|error| vec![error.to_string()])
    }

    fn schema_errors(text: &str) -> Result<Vec<String>, Box<dyn Error>> {
        errors_against(edeng::pack_schema().as_value(), text)
    }

    fn errors_against(
        schema: &serde_json::Value,
        text: &str,
    ) -> Result<Vec<String>, Box<dyn Error>> {
        let instance = serde_json::to_value(toml::from_str::<toml::Table>(text)?)?;
        let validator = jsonschema::validator_for(schema)?;
        let errors = validator.iter_errors(&instance);
        Ok(errors
            .map(|e| format!("{}: {e}", e.instance_path()))
            .collect())
    }

    fn release_numbers(version: &str) -> &str {
        version.split(['-', '+']).next().unwrap_or(version)
    }

    /// The pack format of engine `wanted`: its released format, or the live one
    /// when `wanted` is `current` and has no release yet.
    fn schema_of(wanted: &str, current: &str) -> Result<serde_json::Value, Box<dyn Error>> {
        let name = format!("schema/released/{wanted}.schema.json");
        match fs::read_to_string(root().join(&name)) {
            Ok(schema) => Ok(serde_json::from_str(&schema)?),
            Err(e) if e.kind() == ErrorKind::NotFound && wanted == current => {
                Ok(edeng::pack_schema().as_value().clone())
            }
            Err(e) => Err(format!("{name}: {e}").into()),
        }
    }

    fn oldest_schema(text: &str) -> Result<serde_json::Value, Box<dyn Error>> {
        let manifest: toml::Table = toml::from_str(text)?;
        let wanted = manifest.get("min_engine").and_then(toml::Value::as_str);
        let wanted = release_numbers(wanted.ok_or("no `min_engine`")?);
        schema_of(wanted, release_numbers(env!("CARGO_PKG_VERSION")))
    }

    fn errors_in_oldest_engine(text: &str) -> Result<Vec<String>, Box<dyn Error>> {
        errors_against(&oldest_schema(text)?, text)
    }

    #[test]
    fn committed_schema_matches_the_loader_types() {
        assert_eq!(
            generate_schema(),
            include_str!("../../schema/language.schema.json")
        );
    }

    #[test]
    fn every_pack_validates_against_the_schema() -> io::Result<()> {
        let packs = packs()?;
        assert!(!packs.is_empty());
        assert!(packs.contains(&root().join("crates/edeng-kmr/pack")));
        for pack in packs {
            assert_eq!(validate(&pack), Vec::<String>::new());
        }
        Ok(())
    }

    #[test]
    fn every_pack_needs_an_engine_that_knows_its_keys() -> Result<(), Box<dyn Error>> {
        for pack in packs()? {
            let text = fs::read_to_string(pack.join(MANIFEST))?;
            let errors = errors_in_oldest_engine(&text)?;
            assert_eq!(errors, Vec::<String>::new(), "{}", pack.display());
        }
        Ok(())
    }

    #[test]
    fn a_key_newer_than_the_min_engine_is_found() -> Result<(), Box<dyn Error>> {
        let text = fs::read_to_string(root().join(TEST_PACK).join(MANIFEST))?;
        let newer = format!("{text}\n[notation.other]\n");
        assert_eq!(errors_in_oldest_engine(&text)?, Vec::<String>::new());
        let errors = errors_in_oldest_engine(&newer)?;
        assert_eq!(errors.len(), 1);
        assert!(
            errors.iter().all(|e| e.contains("'notation'")),
            "{errors:?}"
        );
        Ok(())
    }

    #[test]
    fn a_released_format_wins_over_the_live_one() -> Result<(), Box<dyn Error>> {
        let live = edeng::pack_schema();
        assert_ne!(schema_of("0.1.0", "0.1.0")?, *live.as_value());
        assert_eq!(schema_of("0.0.9", "0.0.9")?, *live.as_value());
        assert!(schema_of("0.0.9", "0.1.0").is_err());
        Ok(())
    }

    #[test]
    fn a_pack_directory_without_a_manifest_is_not_skipped() -> io::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bare");
        assert_eq!(packs_in(&root)?, [root.join("crates/edeng-kmr/pack")]);
        Ok(())
    }

    #[test]
    fn a_missing_crates_directory_is_an_error() {
        assert!(packs_in(&root().join("no-such-directory")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_pack_directory_that_cannot_be_read_is_an_error() -> io::Result<()> {
        let root = TempDir::new("pack-loop")?;
        let member = root.path().join("crates/looped");
        fs::create_dir_all(&member)?;
        std::os::unix::fs::symlink("pack", member.join("pack"))?;
        assert!(packs_in(root.path()).is_err());
        Ok(())
    }

    /// The paths of the schema errors once the first `from` in the test pack is
    /// `to`.
    fn error_paths(from: &str, to: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let pack = root().join(TEST_PACK).join(MANIFEST);
        let text = fs::read_to_string(pack)?;
        assert!(text.contains(from), "the test pack lacks `{from}`");
        let errors = schema_errors(&text.replacen(from, to, 1))?;
        let paths = errors.iter().filter_map(|e| e.split_once(": "));
        Ok(paths.map(|(path, _)| path.to_string()).collect())
    }

    #[test]
    fn the_schema_rejects_an_empty_alternatives_list() -> Result<(), Box<dyn Error>> {
        let paths = error_paths("[[\"a\", \"e\"], ", "[[], ")?;
        assert_eq!(paths, ["/pass/0/rule/0/right/0"]);
        Ok(())
    }

    #[test]
    fn the_schema_rejects_a_field_of_the_wrong_type() -> Result<(), Box<dyn Error>> {
        let paths = error_paths("schema = 1\n", "schema = \"one\"\n")?;
        assert_eq!(paths, ["/schema"]);
        Ok(())
    }

    #[test]
    fn the_schema_rejects_an_unknown_field() -> Result<(), Box<dyn Error>> {
        let paths = error_paths("schema = 1\n", "schema = 1\nextra = 1\n")?;
        assert_eq!(paths, [""]);
        Ok(())
    }

    #[test]
    fn the_schema_rejects_a_number_over_u32() -> Result<(), Box<dyn Error>> {
        let paths = error_paths(
            "inventory_version = 1\n",
            "inventory_version = 4294967296\n",
        )?;
        assert_eq!(paths, ["/inventory_version"]);
        Ok(())
    }
}
