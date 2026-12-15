//! The respelling check of a large list, which looks at each letter once.
//!
//! A `say` with no `/` whose letters are all ASCII or all stable is read letter
//! by letter, without building the folded text. Any other `say` without a `/`
//! is lowercased into a buffer, and composed only when it is not composed
//! already.
//! A blank `say` and a `say` with a `/` go to the check of the word-list
//! parser.

use std::collections::HashMap;

use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::{is_nfc_quick, IsNormalized, UnicodeNormalization};

use crate::fold::{fold, FoldTable};
use crate::lexicon::respelling_fault;

/// What the check needs of one letter of a `say`.
#[derive(Clone, Copy)]
struct Letter {
    /// A letter or digit that folding drops.
    lost: bool,
    /// The table reads the letter as a letter. Meaningful only for a key that
    /// is lowercase and composed.
    word: bool,
    /// The one-letter lowercase of a letter with combining class 0 that is
    /// stable under composing.
    lower: Option<char>,
}

/// Code points below this one are looked up without hashing.
const LATIN: usize = 0x300;

type Seen = Option<Letter>;

pub(super) struct Respellings<'a> {
    table: &'a FoldTable,
    letters: Letters<'a>,
    lowered: String,
    composed: String,
}

impl<'a> Respellings<'a> {
    pub(super) fn new(table: &'a FoldTable) -> Self {
        Self {
            table,
            letters: Letters::new(table),
            lowered: String::new(),
            composed: String::new(),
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
        if say.contains('/') {
            return false;
        }
        if say.is_ascii() {
            return self.letters.is_sound_ascii(say);
        }
        match self.letters.is_sound_stable(say) {
            Some(sound) => sound,
            None => self.is_sound_composed(say),
        }
    }

    fn is_sound_composed(&mut self, say: &str) -> bool {
        let text = composed(say, &mut self.composed);
        if text.chars().any(|c| self.letters.get(c).lost) {
            return false;
        }
        self.lowered.clear();
        self.lowered
            .extend(say.chars().flat_map(char::to_lowercase));
        let text = composed(&self.lowered, &mut self.composed);
        text.chars().any(|c| self.letters.get(c).word)
    }
}

/// `text` in NFC. `buffer` holds it when `text` is not composed already.
fn composed<'a>(text: &'a str, buffer: &'a mut String) -> &'a str {
    crate::steps::add(text.len());
    if is_nfc_quick(text.chars()) == IsNormalized::Yes {
        return text;
    }
    buffer.clear();
    buffer.extend(text.nfc());
    buffer
}

struct Letters<'a> {
    table: &'a FoldTable,
    latin: Vec<Seen>,
    others: HashMap<char, Seen>,
}

impl<'a> Letters<'a> {
    fn new(table: &'a FoldTable) -> Self {
        Self {
            table,
            latin: vec![None; LATIN],
            others: HashMap::new(),
        }
    }

    fn is_sound_ascii(&mut self, say: &str) -> bool {
        let mut word = false;
        for c in say.chars() {
            if self.get(c).lost {
                return false;
            }
            word |= self.get(c.to_ascii_lowercase()).word;
        }
        word
    }

    /// The answer for a `say` of stable letters only, read without a buffer.
    /// `None` when a letter is unstable or lost, so the composed check decides.
    fn is_sound_stable(&mut self, say: &str) -> Option<bool> {
        let mut word = false;
        for c in say.chars() {
            let letter = self.get(c);
            if letter.lost {
                return None;
            }
            word |= self.get(letter.lower?).word;
        }
        Some(word)
    }

    fn get(&mut self, c: char) -> Letter {
        let table = self.table;
        let seen = match self.latin.get_mut(c as usize) {
            Some(seen) => seen,
            None => self.others.entry(c).or_default(),
        };
        *seen.get_or_insert_with(|| look(c, table))
    }
}

fn look(c: char, table: &FoldTable) -> Letter {
    Letter {
        lost: c.is_alphanumeric() && fold(c.encode_utf8(&mut [0; 4]), table).is_empty(),
        word: table.reads_letter(c),
        lower: stable_lowercase(c),
    }
}

/// The lowercase of `c` when it is one letter and neither it nor `c` combines
/// with a neighbour, so that lowercasing and composing a text agree letter by
/// letter.
fn stable_lowercase(c: char) -> Option<char> {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) if is_stable(c) && is_stable(l) => Some(l),
        _ => None,
    }
}

fn is_stable(c: char) -> bool {
    canonical_combining_class(c) == 0 && is_nfc_quick(std::iter::once(c)) == IsNormalized::Yes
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
    const LETTERS: &str = "[abzAeEêÊİẞΣσ /'.,1-βΩ\u{301}\u{302}\u{1100}\u{1161}\u{2126}]{0,12}";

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
    fn every_character_gets_the_answer_of_the_full_check() {
        let table = FoldTable::new(None);
        let mut respellings = Respellings::new(&table);
        for c in char::MIN..=char::MAX {
            for say in [
                format!("{c}"),
                format!("a{c}"),
                format!("{c}a"),
                format!("{c}{c}"),
            ] {
                assert_eq!(
                    respellings.fault(&say),
                    respelling_fault(&say, &table),
                    "{say:?}"
                );
            }
        }
    }

    #[test]
    fn a_plain_respelling_is_cleared_without_the_full_check() {
        let table = FoldTable::new(None);
        assert!(Respellings::new(&table).is_sound("baba êz"));
    }

    #[test]
    fn a_capitalised_respelling_is_cleared_by_the_quick_check() {
        let table = FoldTable::new(None);
        let mut respellings = Respellings::new(&table);
        assert!(respellings.is_sound("Baba"));
        assert!(respellings.is_sound("Êz E\u{301}"));
    }
}
