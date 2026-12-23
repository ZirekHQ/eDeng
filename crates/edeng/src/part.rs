use unicode_normalization::char::is_combining_mark;

use crate::draft::{Draft, Sound};
use crate::{Part, Phoneme, Span};

/// The hyphen pieces of one part of a reading, not yet joined.
pub(crate) type Pieces = Vec<Vec<Phoneme>>;

/// Each of `parts` as a single piece.
pub(crate) fn whole(parts: Vec<Part>) -> Vec<Pieces> {
    parts.into_iter().map(|part| vec![part.phonemes]).collect()
}

/// A word read by `sounds`, which reads each hyphen piece.
pub(crate) fn word(
    text: &str,
    span: Span,
    camel_split: bool,
    sounds: impl Fn(&str) -> Vec<Vec<Sound>>,
) -> Draft {
    of(span, read(text, camel_split, sounds))
}

pub(crate) fn of(span: Span, parts: Vec<Vec<Sound>>) -> Draft {
    Draft {
        span,
        parts,
        phrase_break: false,
        emphasis: false,
        gap_after: false,
    }
}

/// One part per camel part, and more where a piece reads as several parts.
pub(crate) fn read<S>(
    text: &str,
    camel_split: bool,
    sounds: impl Fn(&str) -> Vec<Vec<S>>,
) -> Vec<Vec<S>> {
    let parts = parts(text, camel_split).into_iter();
    let glue = |last: &mut Vec<S>, first: Vec<S>| last.extend(first);
    parts
        .flat_map(|pieces| join(Vec::new(), pieces.into_iter().map(&sounds), glue))
        .collect()
}

/// The parts of `text` as `sounds` reads each hyphen piece, whose camel case
/// is not split.
pub(crate) fn by_hyphen<S>(text: &str, sounds: impl Fn(&str) -> Vec<Vec<S>>) -> Vec<Vec<S>> {
    let pieces = hyphen_pieces(text).into_iter().map(sounds);
    join(Vec::new(), pieces, |last, first| last.extend(first))
}

/// Glues the first part of each piece to the last part before it, starting
/// from `start`.
pub(crate) fn join<T>(
    start: T,
    pieces: impl Iterator<Item = Vec<T>>,
    glue: impl Fn(&mut T, T),
) -> Vec<T> {
    let mut joined = vec![start];
    for piece in pieces {
        let mut piece = piece.into_iter();
        if let (Some(last), Some(first)) = (joined.last_mut(), piece.next()) {
            glue(last, first);
        }
        joined.extend(piece);
    }
    joined
}

/// Whether `text` has a single part and no hyphen.
pub(crate) fn is_single(text: &str, camel_split: bool) -> bool {
    !text.contains('-') && parts(text, camel_split).len() == 1
}

pub(crate) fn parts(text: &str, camel_split: bool) -> Vec<Vec<&str>> {
    if camel_split {
        split_parts(text)
    } else {
        vec![hyphen_pieces(text)]
    }
}

/// Camel parts, each with its hyphen pieces.
pub(crate) fn split_parts(word: &str) -> Vec<Vec<&str>> {
    let parts = camel(word).into_iter().map(hyphen_pieces);
    parts.filter(|pieces| !pieces.is_empty()).collect()
}

pub(crate) fn hyphen_pieces(part: &str) -> Vec<&str> {
    part.split('-').filter(|piece| !piece.is_empty()).collect()
}

/// Splits where a lowercase letter meets an uppercase one.
fn camel(word: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut lower) = (0, false);
    for (at, c) in word.char_indices() {
        if lower && c.is_uppercase() {
            parts.extend(word.get(start..at));
            start = at;
        }
        if !is_combining_mark(c) {
            lower = c.is_lowercase();
        }
    }
    parts.extend(word.get(start..));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case_splits_at_lower_to_upper_only() {
        assert_eq!(split_parts("iPhone"), [["i"], ["Phone"]]);
        assert_eq!(split_parts("FIFA"), [["FIFA"]]);
        assert_eq!(split_parts("Silav"), [["Silav"]]);
        assert_eq!(split_parts("e\u{301}A"), [["e\u{301}"], ["A"]]);
    }

    #[test]
    fn hyphen_pieces_stay_in_their_camel_part() {
        assert_eq!(split_parts("Hip-Hopê"), [["Hip", "Hopê"]]);
    }

    #[test]
    fn each_camel_part_becomes_a_part_only_when_camel_split_is_on() {
        let none = |_: &str| Vec::new();
        assert_eq!(word("iPhone-a", Span::new(0, 8), true, none).parts.len(), 2);
        assert_eq!(word("iPhone", Span::new(0, 6), false, none).parts.len(), 1);
    }
}
