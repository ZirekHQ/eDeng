//! A toy pack for stress pass tests: the vowel `a`, one more vowel and `t`.

use std::error::Error;

use edeng::{Input, LoadError, Phonemizer};

/// A letters rule that writes a stress mark, which the stress pass replaces.
pub const MARKED: &str =
    "[[pass.rule]]\nmatch = \"u\"\nsounds = \"ˈa\"\nexamples = [[\"u\", \"ˈa\"]]\n";

/// The head and letters pass of a toy pack, to which a test adds a stress pass.
pub struct Toy {
    pub base: String,
    pub letters: String,
}

impl Toy {
    /// A pack whose letter `letter` reads the vowel `vowel`.
    pub fn new(letter: &str, vowel: &str) -> Self {
        let base = format!(
            "schema = 1\nmin_engine = \"0.1.0\"\nlanguage = \"xx\"\ninventory_version = 1\n\
             licence = \"MIT\"\nsource = \"test\"\n[inventory]\n\
             vowels = [\"a\", \"{vowel}\"]\nconsonants = [\"t\"]\n"
        );
        let rule = |from: &str, to: &str| {
            format!("[[pass.rule]]\nmatch = \"{from}\"\nsounds = \"{to}\"\nexamples = [[\"{from}\", \"{to}\"]]\n")
        };
        let rules = [rule("a", "a"), rule(letter, vowel), rule("t", "t")].concat();
        let letters = format!("[[pass]]\ntype = \"letters\"\n{rules}");
        Self { base, letters }
    }

    /// The pack with `rest` after the letters pass, as `x.toml`.
    pub fn load(&self, rest: &str) -> Result<Phonemizer, LoadError> {
        let pack = format!("{}{}{rest}", self.base, self.letters);
        Phonemizer::from_toml_named("x.toml", &pack)
    }

    /// The IPA of `word` read by the pack with `rest` after the letters pass.
    pub fn read(&self, rest: &str, word: &str) -> Result<String, LoadError> {
        let out = self.load(rest)?.phonemize(&Input::text(word));
        let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
        Ok(texts.join(" "))
    }

    /// Checks that each stress pass fails to load with an error that holds
    /// its text and names a line of that pass.
    pub fn rejects(&self, cases: &[(String, &str)]) -> Result<(), Box<dyn Error>> {
        let above = format!("{}{}", self.base, self.letters).lines().count();
        for (stress, want) in cases {
            let got = self.load(stress).err().ok_or(*want)?.to_string();
            let mut lines = above + 1..=above + stress.lines().count();
            let named = lines.any(|line| got.contains(&format!("x.toml:{line}:")));
            assert!(got.contains(want) && named, "{got}");
        }
        Ok(())
    }
}
