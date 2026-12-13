use std::collections::HashSet;

use crate::fold::{lower, Classes};
use crate::load::format;

/// The class whose members count as vowels.
pub(crate) const VOWEL_CLASS: &str = "V";

/// A suffix set, compiled.
#[derive(Debug)]
pub(crate) struct Boundary {
    suffixes: Vec<String>,
    vowels: HashSet<char>,
    min_vowels: usize,
    repeat: bool,
}

/// A word without its suffixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cut {
    /// Byte where the stem ends.
    pub end: usize,
    /// Number of suffixes removed.
    pub removed: usize,
}

impl Boundary {
    pub(crate) fn new(spec: &format::Boundary, classes: &Classes) -> Self {
        let mut suffixes: Vec<String> = spec.suffixes.iter().map(|s| lower(s.get_ref())).collect();
        suffixes.sort_by_key(|suffix| std::cmp::Reverse(suffix.len()));
        Self {
            suffixes,
            vowels: classes.members(VOWEL_CLASS).as_ref().clone(),
            min_vowels: spec.min_vowels as usize,
            repeat: spec.repeat,
        }
    }

    /// Bytes of the longest suffix that ends `word`.
    fn ending(&self, word: &str) -> Option<usize> {
        let mut suffixes = self.suffixes.iter();
        let found = suffixes.find(|suffix| {
            crate::steps::add(1);
            word.ends_with(suffix.as_str())
        });
        found.map(String::len).filter(|len| *len > 0)
    }

    /// Bytes up to and including the first vowel of `word`, or 0 without one.
    fn first_vowel_end(&self, word: &str) -> usize {
        let found = word.char_indices().find(|(_, c)| self.vowels.contains(c));
        found.map_or(0, |(at, c)| at + c.len_utf8())
    }

    /// The number of vowels of `word` from byte `start` on.
    pub(crate) fn vowels_from(&self, word: &str, start: usize) -> usize {
        let tail = word.get(start..).unwrap_or_default().chars();
        tail.filter(|c| self.vowels.contains(c)).count()
    }

    fn has_enough_vowels(&self, word: &str) -> bool {
        let vowels = word.chars().filter(|c| self.vowels.contains(c));
        vowels.take(self.min_vowels).count() == self.min_vowels
    }

    /// How many suffixes `word` may lose.
    fn limit(&self, word: &str) -> usize {
        match (self.has_enough_vowels(word), self.repeat) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => usize::MAX,
        }
    }
}

/// Removes suffixes from the end of `word`, longest first. The vowels are
/// counted once, in the whole word.
pub(crate) fn cut(word: &str, boundary: &Boundary) -> Cut {
    peel(word, boundary, 0)
}

/// Like [`cut`], but never leaves a stem without a vowel.
pub(crate) fn cut_keeping_vowel(word: &str, boundary: &Boundary) -> Cut {
    peel(word, boundary, boundary.first_vowel_end(word))
}

/// Removes suffixes while the stem keeps at least `floor` bytes.
fn peel(word: &str, boundary: &Boundary, floor: usize) -> Cut {
    let limit = boundary.limit(word);
    let (mut end, mut removed) = (word.len(), 0);
    while removed < limit {
        let Some(len) = word.get(..end).and_then(|stem| boundary.ending(stem)) else {
            break;
        };
        if end - len < floor {
            break;
        }
        end -= len;
        removed += 1;
    }
    Cut { end, removed }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn boundary(repeat: bool) -> Boundary {
        Boundary {
            suffixes: vec!["on".to_string(), "a".to_string()],
            vowels: HashSet::from(['a', 'o']),
            min_vowels: 2,
            repeat,
        }
    }

    fn found(word: &str, repeat: bool) -> (usize, usize) {
        let cut = cut(word, &boundary(repeat));
        (cut.end, cut.removed)
    }

    #[test]
    fn suffixes_are_removed_once_or_repeatedly() {
        assert_eq!(found("totona", false), (5, 1));
        assert_eq!(found("totona", true), (3, 2));
        assert_eq!(found("tot", true), (3, 0));
    }

    #[test]
    fn the_whole_word_needs_the_vowels() {
        assert_eq!(found("ton", true), (3, 0));
        assert_eq!(found("aa", true), (0, 2));
    }

    #[test]
    fn a_stem_can_be_made_to_keep_a_vowel() {
        let found = |word| cut_keeping_vowel(word, &boundary(true));
        assert_eq!(found("aa"), Cut { end: 1, removed: 1 });
        assert_eq!(found("toaon"), Cut { end: 2, removed: 2 });
    }

    #[test]
    fn a_long_run_of_suffixes_is_cut_in_linear_time() {
        let word = "a".repeat(1_000_000);
        let start = Instant::now();
        assert_eq!(found(&word, true), (0, 1_000_000));
        assert!(start.elapsed() < Duration::from_secs(10));
    }
}
