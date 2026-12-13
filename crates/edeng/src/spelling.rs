//! Words that are read by the names of their letters.

use std::collections::{HashMap, HashSet};

use toml::Spanned;

use crate::load::format;
use crate::load::Sounds;
use crate::{Phoneme, Stress};

type Names = HashMap<char, Vec<Phoneme>>;

/// The `[spelling]` section, compiled.
#[derive(Debug)]
pub(crate) struct Spelling {
    group: usize,
    max_unsplit: usize,
    names: Names,
    vowel_names: Names,
    vowels: HashSet<String>,
}

impl Spelling {
    pub(crate) fn new(spec: &format::Spelling, sounds: &Sounds<'_>, vowels: &[String]) -> Self {
        let size = |value: &Spanned<u32>| usize::try_from(*value.get_ref()).unwrap_or(usize::MAX);
        Self {
            group: size(&spec.group).max(1),
            max_unsplit: size(&spec.max_unsplit),
            names: names(&spec.names, sounds),
            vowel_names: names(&spec.vowel_names, sounds),
            vowels: vowels.iter().cloned().collect(),
        }
    }

    fn name(&self, letter: char, vowel_names: bool) -> Option<&[Phoneme]> {
        let vowel = || self.vowel_names.get(&letter).filter(|_| vowel_names);
        self.names.get(&letter).or_else(vowel).map(Vec::as_slice)
    }

    /// Cuts groups from the front until the rest is short enough.
    fn grouped(&self, mut names: &[&[Phoneme]]) -> Vec<Phoneme> {
        let mut phonemes = Vec::new();
        while names.len() > self.max_unsplit {
            let Some((group, rest)) = names.split_at_checked(self.group) else {
                break;
            };
            phonemes.extend(self.stressed(group));
            names = rest;
        }
        phonemes.extend(self.stressed(names));
        phonemes
    }

    /// Primary on the last vowel of a group, secondary on those before.
    fn stressed(&self, group: &[&[Phoneme]]) -> Vec<Phoneme> {
        let mut phonemes = group.concat();
        let vowels = phonemes
            .iter_mut()
            .filter(|p| self.vowels.contains(&p.symbol));
        let mut mark = Stress::Primary;
        for vowel in vowels.rev() {
            vowel.stress = Some(mark);
            mark = Stress::Secondary;
        }
        phonemes
    }
}

fn names(listed: &format::LetterNames, sounds: &Sounds<'_>) -> Names {
    let compiled = listed.iter().filter_map(|(letter, name)| {
        let parts = name.get_ref().iter();
        let phonemes = parts.flat_map(|part| sounds.segment(part.get_ref()).unwrap_or_default());
        Some((letter.chars().next()?, phonemes.collect()))
    });
    compiled.collect()
}

/// The sounds of a folded word whose every letter has a name. `vowel_names`
/// also allows the names of the vowel letters.
pub(crate) fn spell(word: &str, table: &Spelling, vowel_names: bool) -> Option<Vec<Phoneme>> {
    let names = word.chars().map(|c| table.name(c, vowel_names));
    let names: Vec<_> = names.collect::<Option<_>>()?;
    (!names.is_empty()).then(|| table.grouped(&names))
}

/// The spelled part before the first apostrophe of a folded word, if it has two
/// letters or more, and the text after the apostrophe.
pub(crate) fn spelled_prefix<'w>(
    word: &'w str,
    table: &Spelling,
) -> Option<(Vec<Phoneme>, &'w str)> {
    let (prefix, rest) = word.split_once('\'')?;
    prefix.chars().nth(1)?;
    Some((spell(prefix, table, false)?, rest))
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;
    use crate::Inventory;

    fn table() -> Result<Spelling, Box<dyn Error>> {
        let spec: format::Spelling = toml::from_str(
            "group = 3\nmax_unsplit = 4\nnames = { b = [\"b\", \"e\"] }\nvowel_names = { a = [\"\", \"a\"] }",
        )?;
        let (vowels, consonants) = (vec!["a".to_string(), "e".into()], vec!["b".to_string()]);
        let sounds = Sounds::new(&Inventory {
            version: 1,
            vowels: &vowels,
            consonants: &consonants,
        });
        Ok(Spelling::new(&spec, &sounds, &vowels))
    }

    #[test]
    fn vowel_letters_have_names_only_when_asked() -> Result<(), Box<dyn Error>> {
        let table = table()?;
        let symbols = |read: Vec<Phoneme>| read.into_iter().map(|p| p.symbol).collect::<String>();
        assert_eq!(spell("ab", &table, false), None);
        assert_eq!(spell("ab", &table, true).map(symbols), Some("abe".into()));
        assert_eq!(spell("", &table, true), None);
        Ok(())
    }
}
