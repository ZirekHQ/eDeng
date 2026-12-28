use std::borrow::Cow;

use crate::Span;

/// A line without its invisible characters, so that no break decision sees
/// them.
pub(crate) struct Visible<'a> {
    pub text: Cow<'a, str>,
    /// Each place in `text` where characters are missing, with the bytes
    /// missing up to there.
    gaps: Vec<(usize, usize)>,
}

impl<'a> Visible<'a> {
    pub(crate) fn new(line: &'a str) -> Self {
        if !line.contains(is_invisible) {
            let text = Cow::Borrowed(line);
            return Self {
                text,
                gaps: Vec::new(),
            };
        }
        let text = visible_chars(line).collect();
        Self {
            text: Cow::Owned(text),
            gaps: gaps(line),
        }
    }

    /// The bytes of the line behind `span` of `text`, with the invisible
    /// characters that follow it.
    pub(crate) fn original(&self, span: Span) -> Span {
        Span::new(self.byte(span.start), self.byte(span.end))
    }

    fn byte(&self, at: usize) -> usize {
        let before = self.gaps.partition_point(|(gap, _)| *gap <= at);
        let gap = before.checked_sub(1).and_then(|last| self.gaps.get(last));
        at + gap.map_or(0, |(_, missing)| *missing)
    }
}

fn gaps(line: &str) -> Vec<(usize, usize)> {
    let mut missing = 0;
    let invisible = line.char_indices().filter(|(_, c)| is_invisible(*c));
    invisible
        .map(|(at, c)| {
            let gap = at - missing;
            missing += c.len_utf8();
            (gap, missing)
        })
        .collect()
}

/// Whether `written` is `text` once its invisible characters are removed.
pub(crate) fn shows(written: &str, text: &str) -> bool {
    visible_chars(written).eq(text.chars())
}

/// Whether `written` is `text` in any letter case once its invisible characters
/// are removed.
pub(crate) fn shows_in_any_case(written: &str, text: &str) -> bool {
    lower(visible_chars(written)).eq(lower(text.chars()))
}

/// The lowercase of each of `chars`.
pub(crate) fn lower(chars: impl Iterator<Item = char>) -> impl Iterator<Item = char> {
    chars.flat_map(char::to_lowercase)
}

/// The characters of `text` without its invisible ones.
pub(crate) fn visible_chars(text: &str) -> impl DoubleEndedIterator<Item = char> + '_ {
    text.chars().filter(|c| !is_invisible(*c))
}

/// Whether `c` is one of U+00AD, U+034F, U+061C, U+180E, U+200B to U+200F,
/// U+202A to U+202E, U+2060 to U+2064, U+2066 to U+206F and U+FEFF.
pub(crate) fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206f}'
            | '\u{feff}'
    )
}
