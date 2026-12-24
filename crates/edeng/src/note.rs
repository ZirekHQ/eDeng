//! Notes that a caller puts on spans of the text.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use crate::Span;

/// How to read the text of a span. A note covers every word wholly inside its
/// span, and no part of a word that the span cuts through. A word ends at its
/// last visible character.
///
/// [`Note::Phonemes`] and [`Note::Respell`] replace their text. Such a note
/// drops the punctuation and sentence breaks inside its span. The engine cannot
/// apply it if it cuts a word, its content reads as no sound, or its phonemes do
/// not split into inventory symbols. It then ignores the note, reads the text as
/// if it had none, and lists the span in `ignored_notes`.
///
/// A `sounds` pass over the clause can also leave a [`Note::Respell`] without a
/// sound. The engine ignores such a note too, and every other note that has no
/// sound at the same time. The text of an ignored note can change the sounds
/// beside it, so that another [`Note::Respell`] reads as no sound. If this goes on
/// for long in one line, the engine ignores every [`Note::Respell`] of that line
/// that a rule can rewrite.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// IPA that replaces the covered text with one word. Each space starts a new
    /// part.
    Phonemes(String),
    /// Replaces the covered text with one word, read like the `say` column of a
    /// word list.
    Respell(String),
    /// Reads each covered word as the given kind.
    ReadAs(ReadAs),
    /// Emphasizes each covered word.
    Emphasis,
    /// Puts a phrase break on each covered word.
    PhraseBreak,
}

/// A kind of text.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadAs {
    /// Spelled letter by letter, if the language names every letter.
    Letters,
    /// A number. It has no effect yet.
    Number,
    /// A date. It has no effect yet.
    Date,
}

/// A note that the input cannot take.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteError {
    /// Span of the rejected note.
    pub span: Span,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for NoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Span { start, end } = self.span;
        write!(f, "bytes {start}..{end}: {}", self.message)
    }
}

impl Error for NoteError {}

impl Note {
    /// Whether the note replaces its text.
    fn replaces(&self) -> bool {
        matches!(self, Self::Phonemes(_) | Self::Respell(_))
    }
}

/// Notes by their first byte, with the byte after the last one. None overlaps
/// another.
#[derive(Debug, Clone, Default)]
pub(crate) struct Notes(BTreeMap<usize, (usize, Note)>);

impl Notes {
    pub(crate) fn add(&mut self, text: &str, span: Span, note: Note) -> Result<(), NoteError> {
        if let Some(fault) = self.fault(text, span, &note) {
            let message = fault.to_string();
            return Err(NoteError { span, message });
        }
        self.0.insert(span.start, (span.end, note));
        Ok(())
    }

    fn fault(&self, text: &str, span: Span, note: &Note) -> Option<&'static str> {
        if span.start >= span.end {
            return Some("the span is empty");
        }
        let Some(covered) = text.get(span.start..span.end) else {
            return Some("the span is outside the text or splits a character");
        };
        if self.overlaps(span) {
            return Some("the span overlaps another note");
        }
        let lines = note.replaces() && covered.contains('\n');
        lines.then_some("a note that replaces text cannot span lines")
    }

    fn overlaps(&self, span: Span) -> bool {
        let before = self.0.range(..span.end).next_back();
        before.is_some_and(|(_, (end, _))| *end > span.start)
    }

    /// The note that covers all of `span`.
    pub(crate) fn covering(&self, span: Span) -> Option<&Note> {
        let (_, (end, note)) = self.0.range(..=span.start).next_back()?;
        (span.end <= *end).then_some(note)
    }

    /// The notes that replace text and start inside `span`, in order.
    pub(crate) fn replacing(&self, span: Span) -> impl Iterator<Item = (Span, &Note)> {
        let within = self.0.range(span.start..span.end);
        let spanned = within.map(|(start, (end, note))| (Span::new(*start, *end), note));
        spanned.filter(|(_, note)| note.replaces())
    }
}
