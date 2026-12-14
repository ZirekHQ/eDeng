//! The respelling check of a large list, which looks at each letter once.
//!
//! A `say` with no `/`, no case change and no composing folds letter by
//! letter. Every other `say` goes to the check of the word-list parser.

use std::collections::HashMap;
use std::iter;

use unicode_normalization::{is_nfc_quick, IsNormalized};

use crate::fold::{fold, FoldTable};
use crate::lexicon::respelling_fault;

/// What the check needs of one letter of a `say`.
#[derive(Clone, Copy)]
struct Letter {
    /// A letter or digit that folding drops.
    lost: bool,
    /// Folding gives at least one letter.
    word: bool,
}

/// Code points below this one are looked up without hashing.
const LATIN: usize = 0x300;

/// Outer `None`: not looked up yet. Inner `None`: lowercasing changes the
/// letter.
type Seen = Option<Option<Letter>>;

pub(super) struct Respellings<'a> {
    table: &'a FoldTable,
    latin: Vec<Seen>,
    others: HashMap<char, Seen>,
}

impl<'a> Respellings<'a> {
    pub(super) fn new(table: &'a FoldTable) -> Self {
        Self {
            table,
            latin: vec![None; LATIN],
            others: HashMap::new(),
        }
    }

    /// The answer of [`respelling_fault`] for `say`.
    pub(super) fn fault(&mut self, say: &str) -> Option<String> {
        if self.is_sound(say) {
            None
        } else {
            respelling_fault(say, self.table)
        }
    }

    /// Whether `say` is without fault. `false` when only the full check can
    /// tell.
    fn is_sound(&mut self, say: &str) -> bool {
        if say.contains('/') || is_nfc_quick(say.chars()) != IsNormalized::Yes {
            return false;
        }
        let mut word = false;
        for c in say.chars() {
            match self.letter(c) {
                Some(letter) if !letter.lost => word |= letter.word,
                _ => return false,
            }
        }
        word
    }

    fn letter(&mut self, c: char) -> Option<Letter> {
        let table = self.table;
        let seen = match self.latin.get_mut(c as usize) {
            Some(seen) => seen,
            None => self.others.entry(c).or_default(),
        };
        *seen.get_or_insert_with(|| look(c, table))
    }
}

fn look(c: char, table: &FoldTable) -> Option<Letter> {
    let kept = c.to_lowercase().eq(iter::once(c));
    kept.then(|| {
        let read = fold(c.encode_utf8(&mut [0; 4]), table);
        Letter {
            lost: c.is_alphanumeric() && read.is_empty(),
            word: read.chars().any(char::is_alphabetic),
        }
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::load::format::Fold;

    fn table(toml: Option<&str>) -> Result<FoldTable, toml::de::Error> {
        let fold: Option<Fold> = toml.map(toml::from_str).transpose()?;
        Ok(FoldTable::new(fold.as_ref()))
    }

    /// Letters that each take a different path through both checks.
    const LETTERS: &str = "[abzAêÊİẞ /'.,1-βΩ\u{301}\u{302}\u{1100}\u{1161}\u{2126}]{0,12}";

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        #[test]
        fn the_quick_check_answers_like_the_full_one(say in LETTERS) {
            let narrow = r#"alphabet = "abê"
                map = { z = "ab", "β" = "", "1" = "a", "́" = "b", "'" = "a" }"#;
            for toml in [Some(narrow), None] {
                let table = table(toml).map_err(|e| TestCaseError::fail(e.to_string()))?;
                let mut respellings = Respellings::new(&table);
                for _ in 0..2 {
                    prop_assert_eq!(respellings.fault(&say), respelling_fault(&say, &table));
                }
            }
        }
    }

    #[test]
    fn a_plain_respelling_is_cleared_without_the_full_check() {
        let table = FoldTable::new(None);
        assert!(Respellings::new(&table).is_sound("baba êz"));
    }
}
