//! The interface to trained models.

use std::fmt::Debug;

/// A trained model that an engine asks about the words it reads. Each model is
/// its own package; [`Phonemizer::with_model`](crate::Phonemizer::with_model)
/// adds one.
pub trait Model: Debug + Send + Sync {
    /// The word type of each of `words`, for the `type=` condition of a word
    /// list.
    ///
    /// `words` are the written words of one stretch of the text, in order, as
    /// they are spoken. Numbers, symbols, replaced spans and unread input are
    /// left out, so two of the words may not be adjacent in the text. The
    /// engine matches the answers to `words` by position. A word with `None`,
    /// or past the end of the answer, has no type.
    fn word_types(&self, words: &[&str]) -> Vec<Option<String>>;
}
