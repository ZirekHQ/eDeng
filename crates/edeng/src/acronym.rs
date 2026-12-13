//! Words of capitals that are spelled inside lowercase text.

use unicode_normalization::char::is_combining_mark;

use crate::load::format;

/// The `[acronym]` section, compiled.
#[derive(Debug)]
pub(crate) struct Acronym {
    min: usize,
    max: usize,
    lowercase_over: usize,
}

impl Acronym {
    pub(crate) fn new(spec: &format::Acronym) -> Self {
        let size = |value: u32| usize::try_from(value).unwrap_or(usize::MAX);
        Self {
            min: size(*spec.min.get_ref()),
            max: size(*spec.max.get_ref()),
            lowercase_over: size(spec.lowercase_over),
        }
    }

    /// Whether `word` is all capitals and has `min` to `max` of them.
    pub(crate) fn matches(&self, word: &str) -> bool {
        let mut letters = word.chars().filter(|c| !is_combining_mark(*c));
        let count = letters.try_fold(0, |count, c| c.is_uppercase().then_some(count + 1));
        count.is_some_and(|count| (self.min..=self.max).contains(&count))
    }
}

/// Whether the written words of a clause are lowercase text, so that its short
/// capital words are acronyms. Uncased letters do not count.
pub(crate) fn clause_allows_acronyms(words: &[&str], limits: &Acronym) -> bool {
    let letters = || words.iter().flat_map(|word| word.chars());
    let lowercase = letters().filter(|c| c.is_lowercase()).count();
    let capitals = letters().filter(|c| c.is_uppercase()).count();
    lowercase > limits.lowercase_over && capitals <= lowercase
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Acronym = Acronym {
        min: 2,
        max: 3,
        lowercase_over: 3,
    };

    #[test]
    fn an_acronym_is_all_capitals_within_the_limits() {
        for word in ["AB", "ABC", "S\u{327}Z"] {
            assert!(LIMITS.matches(word), "{word}");
        }
        for word in ["", "A", "ABCD", "Ab", "AB'C", "A1", "سلاو"] {
            assert!(!LIMITS.matches(word), "{word}");
        }
    }

    #[test]
    fn a_clause_needs_enough_lowercase_and_no_more_capitals() {
        let allows = |words: &[&str]| clause_allows_acronyms(words, &LIMITS);
        assert!(allows(&["abcd"]));
        assert!(allows(&["ABCD", "abcd"]));
        assert!(!allows(&["ABCDE", "abcd"]));
        assert!(!allows(&["AB", "abc"]));
        assert!(!allows(&["AB", "abc", "سلاو"]));
    }
}
