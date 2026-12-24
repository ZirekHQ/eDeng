//! The words of a clause until the `sounds` passes over the clause have read
//! them.

use crate::sound_pass::{Heard, SoundPass};
use crate::{Part, Phoneme, Span, Word};

/// A phoneme, and whether a `sounds` rule may rewrite it.
#[derive(Debug, Clone)]
pub(crate) struct Sound {
    phoneme: Phoneme,
    fixed: bool,
}

/// A word whose sounds a clause pass can still rewrite.
#[derive(Debug)]
pub(crate) struct Draft {
    pub span: Span,
    pub parts: Vec<Vec<Sound>>,
    pub phrase_break: bool,
    pub emphasis: bool,
    /// Unread input or a lone joiner follows the word.
    pub gap_after: bool,
}

impl Draft {
    /// Whether contexts stop at the end of this word.
    fn ends_stretch(&self) -> bool {
        self.phrase_break || self.gap_after
    }

    pub(crate) fn is_silent(&self) -> bool {
        self.parts.iter().all(Vec::is_empty)
    }
}

impl From<Draft> for Word {
    fn from(draft: Draft) -> Self {
        let part = |sounds: Vec<Sound>| Part {
            phonemes: sounds.into_iter().map(|sound| sound.phoneme).collect(),
        };
        Self {
            span: draft.span,
            parts: draft.parts.into_iter().map(part).collect(),
            phrase_break: draft.phrase_break,
            emphasis: draft.emphasis,
        }
    }
}

/// A sound of a stretch of words, or `None` for a word boundary.
impl Heard for Option<Sound> {
    fn phoneme(&self) -> Option<&Phoneme> {
        self.as_ref().map(|sound| &sound.phoneme)
    }

    fn is_open(&self) -> bool {
        self.as_ref().is_some_and(|sound| !sound.fixed)
    }

    fn written(phoneme: Phoneme) -> Self {
        let fixed = false;
        Some(Sound { phoneme, fixed })
    }
}

/// `parts` as sounds that a clause pass may rewrite.
pub(crate) fn open(parts: Vec<Part>) -> Vec<Vec<Sound>> {
    sounds(parts, false)
}

/// `parts` as sounds that a clause pass reads but never rewrites.
pub(crate) fn fixed(parts: Vec<Part>) -> Vec<Vec<Sound>> {
    sounds(parts, true)
}

fn sounds(parts: Vec<Part>, fixed: bool) -> Vec<Vec<Sound>> {
    let sound = |phoneme| Sound { phoneme, fixed };
    let part = |part: Part| part.phonemes.into_iter().map(sound).collect();
    parts.into_iter().map(part).collect()
}

/// Rewrites `words`, the words of one clause, with each of `passes`. No context
/// sees past a phrase break, unread input or a lone joiner. Gives the rules that
/// fired in the last of `passes`, in order.
pub(crate) fn rewrite<'p>(
    words: &mut [Draft],
    passes: impl Iterator<Item = &'p SoundPass>,
) -> Vec<usize> {
    passes.fold(Vec::new(), |_, pass| {
        let stretches = words.chunk_by_mut(|word, _| !word.ends_stretch());
        stretches
            .flat_map(|stretch| rewrite_stretch(stretch, pass))
            .collect()
    })
}

/// Reads the parts that have sounds as one row, with a boundary between two of
/// them. A rule never matches a boundary, so each part gets its own back.
fn rewrite_stretch(words: &mut [Draft], pass: &SoundPass) -> Vec<usize> {
    let parts = words.iter_mut().flat_map(|word| &mut word.parts);
    let mut parts: Vec<&mut Vec<Sound>> = parts.filter(|part| !part.is_empty()).collect();
    let mut row = Vec::new();
    for part in &mut parts {
        if !row.is_empty() {
            row.push(None);
        }
        row.extend(part.drain(..).map(Some));
    }
    let (written, fired) = pass.run(&row);
    let mut written = written.into_iter();
    for part in parts {
        part.extend(written.by_ref().map_while(|sound| sound));
    }
    fired
}
