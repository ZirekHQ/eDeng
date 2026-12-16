//! A mark of the fold table and inventory that a compiled list depends on.

use crate::Phonemizer;

/// Ends a text of a section; no UTF-8 text holds it.
const END_OF_TEXT: u8 = 0xff;
/// Ends a section; no UTF-8 text holds it.
const END_OF_SECTION: u8 = 0xfe;

/// 64-bit FNV-1a, so that the mark is the same in every build.
struct Fnv(u64);

impl Fnv {
    fn byte(&mut self, byte: u8) {
        self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }

    /// Adds `texts` in sorted order, as one section.
    fn section(&mut self, texts: impl Iterator<Item = String>) {
        let mut texts: Vec<String> = texts.collect();
        texts.sort_unstable();
        for text in texts {
            text.bytes().for_each(|byte| self.byte(byte));
            self.byte(END_OF_TEXT);
        }
        self.byte(END_OF_SECTION);
    }
}

impl Phonemizer {
    pub(super) fn fingerprint(&self) -> u64 {
        let table = self.format().fold_table();
        let inventory = self.inventory();
        let mut mark = Fnv(0xcbf2_9ce4_8422_2325);
        let alphabet = table.alphabet().into_iter().flatten();
        mark.byte(table.alphabet().map_or(0, |_| 1));
        mark.section(alphabet.map(char::to_string));
        mark.section(table.map().map(|(from, to)| format!("{from}{to}")));
        mark.section(inventory.vowels.iter().cloned());
        mark.section(inventory.consonants.iter().cloned());
        mark.section(self.format().glued_marks());
        mark.0
    }
}

#[cfg(test)]
mod tests {
    use crate::{LoadError, Phonemizer};

    const MANIFEST: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
pass = [{ type = "letters", rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
] }]

[inventory]
vowels = ["a", "e"]
consonants = ["k", "t"]

[fold]
alphabet = "aektxz"
map = { q = "k", x = "k" }
"#;

    fn mark(from: &str, to: &str) -> Result<u64, LoadError> {
        let manifest = MANIFEST.replace(from, to);
        let engine = Phonemizer::from_toml_named("language.toml", &manifest)?;
        Ok(engine.fingerprint())
    }

    #[test]
    fn order_in_the_pack_does_not_change_it() -> Result<(), LoadError> {
        let first = mark("", "")?;
        assert_eq!(mark(r#"["k", "t"]"#, r#"["t", "k"]"#)?, first);
        assert_eq!(mark(r#""aektxz""#, r#""zxtkea""#)?, first);
        Ok(())
    }

    const TOKENS: &str = r#"
[tokens]
joiners = "-'"
comma = ",;"
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = ["..."]
dashes = "–"
brackets = "()"
minus = "−"
hyphen_minus = "-"
minus_after = "("
lowercase_continues = true
camel_split = true
"#;

    fn marked(from: &str, to: &str) -> Result<u64, LoadError> {
        let manifest = format!("{MANIFEST}{}", TOKENS.replace(from, to));
        Ok(Phonemizer::from_toml_named("language.toml", &manifest)?.fingerprint())
    }

    #[test]
    fn a_change_of_a_mark_that_spoken_text_drops_changes_it() -> Result<(), LoadError> {
        let first = marked("", "")?;
        for (from, to) in [
            (r#"comma = ",;""#, r#"comma = ",""#),
            (r#"colon = ":""#, r#"colon = ":;""#),
            (r#"question = "?""#, r#"question = "?¿""#),
            (r#"exclamation = "!""#, r#"exclamation = "!¡""#),
            (r#"full_stop = ".""#, r#"full_stop = ".。""#),
        ] {
            assert_ne!(marked(from, to)?, first, "{to}");
        }
        assert_eq!(marked(r#"brackets = "()""#, r#"brackets = "[]""#)?, first);
        Ok(())
    }

    #[test]
    fn a_change_of_folding_or_inventory_changes_it() -> Result<(), LoadError> {
        let first = mark("", "")?;
        let changes = [
            (r#"q = "k""#, r#"q = "t""#),
            (r#""aektxz""#, r#""aektx""#),
            (
                r#"[fold]
alphabet = "aektxz"
map = { q = "k", x = "k" }
"#,
                "",
            ),
            (r#"["k", "t"]"#, r#"["k", "t", "p"]"#),
            (
                r#"["a", "e"]
consonants = ["k", "t"]"#,
                r#"["a"]
consonants = ["k", "t", "e"]"#,
            ),
        ];
        for (from, to) in changes {
            assert_ne!(mark(from, to)?, first, "{to}");
        }
        Ok(())
    }
}
