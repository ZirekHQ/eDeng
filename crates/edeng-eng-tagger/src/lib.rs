//! The American English homograph tagger for eDeng.
//!
//! One small linear classifier for each homograph names the word type of the
//! reading, from the words around it. The engine's word list holds the sound
//! of each type. Add the tagger to an engine with
//! [`Phonemizer::with_model`](edeng::Phonemizer::with_model), as
//! `with_model(Box::new(tagger()?))`.

mod features;
mod tagger;

pub use features::features;
pub use tagger::{tagger, ModelError, Tagger};
