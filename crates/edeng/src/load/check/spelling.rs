//! Checks of the letter names and of the acronym limits.

use toml::Spanned;
use unicode_normalization::char::is_combining_mark;

use super::super::format::{Acronym, LetterNames, List, Manifest, Spelling};
use super::Checker;
use crate::fold::{fold, FoldTable};
use crate::LoadError;

const NAME_PHONEMES: usize = 8;

impl Checker<'_, '_> {
    pub(super) fn spelling(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let Some(spelling) = &manifest.spelling else {
            return Ok(());
        };
        self.group_sizes(spelling)?;
        let table = FoldTable::new(manifest.fold.as_ref());
        self.letter_names(&spelling.names, &table)?;
        self.letter_names(&spelling.vowel_names, &table)
    }

    pub(super) fn acronym(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let Some(acronym) = &manifest.acronym else {
            return Ok(());
        };
        if manifest.spelling.is_none() {
            let message = "`[acronym]` needs `[spelling]`";
            return Err(self.source.reject(&acronym.min, message));
        }
        self.acronym_limits(acronym)
    }

    fn acronym_limits(&self, acronym: &Acronym) -> Result<(), LoadError> {
        let min = *acronym.min.get_ref();
        if min == 0 {
            return Err(self.source.reject(&acronym.min, "`min` is 0"));
        }
        if *acronym.max.get_ref() < min {
            let message = "`max` is less than `min`";
            return Err(self.source.reject(&acronym.max, message));
        }
        Ok(())
    }

    fn group_sizes(&self, spelling: &Spelling) -> Result<(), LoadError> {
        let group = *spelling.group.get_ref();
        if group == 0 {
            return Err(self.source.reject(&spelling.group, "`group` is 0"));
        }
        if *spelling.max_unsplit.get_ref() < group {
            let message = "`max_unsplit` is less than `group`";
            return Err(self.source.reject(&spelling.max_unsplit, message));
        }
        Ok(())
    }

    fn letter_names(&self, names: &LetterNames, table: &FoldTable) -> Result<(), LoadError> {
        names.iter().try_for_each(|(letter, name)| {
            self.letter(letter, name, table)?;
            self.letter_name(name)
        })
    }

    /// Words are spelled by their folded letters, so a key is one of them.
    fn letter(&self, letter: &str, name: &List, table: &FoldTable) -> Result<(), LoadError> {
        let kept = |c: char| c.is_alphabetic() || is_combining_mark(c);
        let one = letter.chars().count() == 1 && letter.chars().all(kept);
        if one && fold(letter, table) == letter {
            return Ok(());
        }
        let message = format!("`{letter}` is not a letter that folding keeps");
        Err(self.source.reject(name, message))
    }

    fn letter_name(&self, name: &List) -> Result<(), LoadError> {
        let parts = name.get_ref();
        if !matches!(parts.len(), 1 | 2) {
            let message = "a letter name is one or two items";
            return Err(self.source.reject(name, message));
        }
        let counts = parts.iter().map(|part| self.phonemes(part));
        let counts = counts.collect::<Result<Vec<_>, _>>()?;
        let count = counts.into_iter().sum::<Option<usize>>();
        count.map_or(Ok(()), |count| self.name_length(name, count))
    }

    fn name_length<T>(&self, name: &Spanned<T>, count: usize) -> Result<(), LoadError> {
        let fault = match count {
            0 => "a letter name has no sounds".to_string(),
            1..=NAME_PHONEMES => return Ok(()),
            _ => format!("more than {NAME_PHONEMES} phonemes in a letter name"),
        };
        Err(self.source.reject(name, fault))
    }
}
