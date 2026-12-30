//! Finds a word list that the build script holds and the manifest does not
//! declare.

use edeng::{Pack, Phonemizer};

/// An error for the first of `lists` that `manifest` has no `[[data]]` entry
/// for. A manifest that does not load gives none, because compiling reports it.
pub(crate) fn undeclared(manifest: &[u8], lists: &[&str]) -> Option<String> {
    let declared = declared(manifest)?;
    lists
        .iter()
        .find(|list| !declared.iter().any(|name| name == *list))
        .map(|list| format!("list/{list}: needs a [[data]] entry in list/data.toml"))
}

/// The declared lists of `manifest`: compiling a pack without them names each
/// one as missing.
fn declared(manifest: &[u8]) -> Option<Vec<String>> {
    let files = [("language.toml", manifest)];
    let errors = Phonemizer::compile_pack(&Pack::new(&files))
        .err()
        .unwrap_or_default();
    let named: Vec<String> = errors.into_iter().map(|error| error.file).collect();
    (!named.iter().any(|file| file == "language.toml")).then_some(named)
}

#[cfg(test)]
mod tests {
    use super::undeclared;

    fn found(entries: &[&str]) -> Option<String> {
        let entry = |file: &&str| {
            format!("\n[[data]]\nfile = \"{file}\"\nlicence = \"MIT\"\nsource = \"test\"\n")
        };
        let data: String = entries.iter().map(entry).collect();
        let manifest = format!("{}{data}", edeng_eng::MANIFEST);
        undeclared(manifest.as_bytes(), &["words.tsv", "volunteers.tsv"])
    }

    #[test]
    fn declared_lists_pass() {
        assert_eq!(found(&["words.tsv", "volunteers.tsv"]), None);
    }

    #[test]
    fn a_volunteer_list_without_an_entry_is_named() {
        let want = "list/volunteers.tsv: needs a [[data]] entry in list/data.toml";
        assert_eq!(found(&["words.tsv"]).as_deref(), Some(want));
    }

    #[test]
    fn a_word_list_without_an_entry_is_named() {
        let want = "list/words.tsv: needs a [[data]] entry in list/data.toml";
        assert_eq!(found(&["volunteers.tsv"]).as_deref(), Some(want));
    }

    #[test]
    fn a_manifest_without_data_entries_declares_no_list() {
        let want = "list/words.tsv: needs a [[data]] entry in list/data.toml";
        assert_eq!(found(&[]).as_deref(), Some(want));
    }

    #[test]
    fn a_manifest_that_does_not_load_is_left_to_the_compiler() {
        assert_eq!(undeclared(b"[[data", &["words.tsv"]), None);
    }
}
