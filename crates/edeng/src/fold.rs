use std::collections::{BTreeMap, HashMap, HashSet};
use std::iter;
use std::sync::Arc;

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use crate::load::format::{Fold, List};

/// The `[fold]` section. Without one, every letter is kept.
#[derive(Debug, Clone, Default)]
pub(crate) struct FoldTable {
    alphabet: Option<HashSet<char>>,
    map: HashMap<char, String>,
}

impl FoldTable {
    pub(crate) fn new(fold: Option<&Fold>) -> Self {
        let alphabet = fold.map(|fold| lower(fold.alphabet.get_ref()).chars().collect());
        let entries = fold.into_iter().flat_map(|fold| &fold.map);
        let map = entries.filter_map(|(key, value)| {
            let key = lower(key).chars().next()?;
            Some((key, lower(value.get_ref())))
        });
        Self {
            alphabet,
            map: map.collect(),
        }
    }

    /// The letters kept as written, in no order. `None` keeps every letter.
    pub(crate) fn alphabet(&self) -> Option<impl Iterator<Item = &char>> {
        self.alphabet.as_ref().map(HashSet::iter)
    }

    /// Each mapped letter and what it is read as, in no order.
    pub(crate) fn map(&self) -> impl Iterator<Item = (char, &str)> {
        self.map.iter().map(|(&from, to)| (from, to.as_str()))
    }

    /// Whether the table reads `c` as a letter. `c` must already be lowercase
    /// and composed, as the steps of [`fold`] leave it.
    pub(crate) fn reads_letter(&self, c: char) -> bool {
        let mut read = String::new();
        self.push(c, &mut read);
        read.chars().any(char::is_alphabetic)
    }

    /// Whether folding loses `c` although `map` does not name it. `c` must
    /// already be lowercase and composed.
    pub(crate) fn drops(&self, c: char) -> bool {
        let mut read = String::new();
        self.push(c, &mut read);
        read.is_empty() && !self.map.contains_key(&c)
    }

    fn push(&self, c: char, out: &mut String) {
        if let Some(read) = self.map.get(&c) {
            out.push_str(read);
        } else if self.keeps(c) {
            out.push(c);
        } else {
            out.extend(iter::once(c).nfd().next().filter(char::is_ascii_lowercase));
        }
    }

    fn keeps(&self, c: char) -> bool {
        let letter = || c.is_alphabetic() || is_combining_mark(c);
        c == '\''
            || self
                .alphabet
                .as_ref()
                .map_or_else(letter, |a| a.contains(&c))
    }
}

/// Lowercase and composed.
pub(crate) fn lower(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).nfc().collect()
}

/// The letters of `part` as the passes read them.
pub(crate) fn fold(part: &str, table: &FoldTable) -> String {
    crate::steps::add(part.len());
    let mut out = String::with_capacity(part.len());
    for c in part.chars().flat_map(char::to_lowercase).nfc() {
        table.push(c, &mut out);
    }
    out
}

/// The letter sets of the `[classes]` section, built once and shared.
#[derive(Debug, Default)]
pub(crate) struct Classes(HashMap<String, Arc<HashSet<char>>>);

impl Classes {
    pub(crate) fn new(classes: Option<&BTreeMap<String, List>>) -> Self {
        let sets = classes.into_iter().flatten();
        Self(
            sets.map(|(name, list)| (name.clone(), letters(list)))
                .collect(),
        )
    }

    /// The letters of the class `name`. An unknown class has none.
    pub(crate) fn members(&self, name: &str) -> Arc<HashSet<char>> {
        self.0.get(name).cloned().unwrap_or_default()
    }
}

fn letters(list: &List) -> Arc<HashSet<char>> {
    let members = list.get_ref().iter();
    let letters = members.flat_map(|m| lower(m.get_ref()).chars().next());
    Arc::new(letters.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Result<FoldTable, toml::de::Error> {
        let fold: Fold = toml::from_str("alphabet = \"abé\"\nmap = { x = \"a\", \"’\" = \"'\" }")?;
        Ok(FoldTable::new(Some(&fold)))
    }

    #[test]
    fn letters_are_lowercased_composed_and_mapped() -> Result<(), toml::de::Error> {
        assert_eq!(fold("ABXe\u{301}’'", &table()?), "abaé''");
        Ok(())
    }

    #[test]
    fn another_letter_keeps_only_a_plain_base() -> Result<(), toml::de::Error> {
        assert_eq!(fold("qàçßæλ1-?", &table()?), "qac");
        Ok(())
    }

    #[test]
    fn without_a_fold_section_every_letter_is_kept() {
        assert_eq!(fold("Λß1", &FoldTable::default()), "λß");
    }
}
