use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "language.toml";

const TEST_PACK: &str = "xtask/tests/pack";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Every `crates/*/pack` directory of the repository, and the test pack.
pub fn packs() -> io::Result<Vec<PathBuf>> {
    let mut packs = packs_in(&root())?;
    packs.push(root().join(TEST_PACK));
    Ok(packs)
}

fn packs_in(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut packs = Vec::new();
    for entry in fs::read_dir(root.join("crates"))? {
        let pack = entry?.path().join("pack");
        if pack.is_dir() {
            packs.push(pack);
        }
    }
    packs.sort();
    Ok(packs)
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
        let instance = serde_json::to_value(toml::from_str::<toml::Table>(text)?)?;
        let validator = jsonschema::validator_for(edeng::pack_schema().as_value())?;
        let errors = validator.iter_errors(&instance);
        Ok(errors
            .map(|e| format!("{}: {e}", e.instance_path()))
            .collect())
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
    fn a_pack_directory_without_a_manifest_is_not_skipped() -> io::Result<()> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bare");
        assert_eq!(packs_in(&root)?, [root.join("crates/edeng-kmr/pack")]);
        Ok(())
    }

    #[test]
    fn a_missing_crates_directory_is_an_error() {
        assert!(packs_in(&root().join("no-such-directory")).is_err());
    }

    #[test]
    fn the_schema_rejects_an_empty_alternatives_list() {
        let pack = root().join("xtask/tests/pack").join(MANIFEST);
        let text = fs::read_to_string(pack).unwrap_or_default();
        let empty = text.replace("[[\"a\", \"e\"], ", "[[], ");
        assert_ne!(empty, text);
        assert!(!violations(&empty).is_empty());
    }

    #[test]
    fn a_manifest_that_breaks_the_schema_is_reported() {
        assert!(!violations("schema = \"one\"\nextra = 1\n").is_empty());
    }
}
