//! eDeng turns text into phonemes for speech engines.

mod acronym;
mod boundary;
mod clause;
mod compiled;
mod draft;
mod engine;
mod english;
mod examples;
mod expand;
mod fold;
#[cfg(feature = "pack-folder")]
mod folder;
mod forms;
mod input;
mod letters;
mod lexicon;
mod load;
mod model;
mod normalize;
mod notation;
mod note;
mod part;
mod sound_pass;
mod spelling;
mod spoken;
mod steps;
mod stress;
mod suffix;
mod token;
mod trace;
mod tree;
mod visible;
mod when;

pub use engine::{Inventory, Phonemizer};
#[doc(hidden)]
pub use examples::{Example, PassRun};
pub use input::Input;
pub use lexicon::{ForeignSymbol, Lexicon, LexiconError};
#[cfg(feature = "schema")]
pub use load::pack_schema;
pub use load::{LoadError, Pack};
pub use model::Model;
pub use notation::Notation;
pub use note::{Note, NoteError, ReadAs};
pub use trace::TraceStep;
pub use tree::{Break, Clause, Part, Phoneme, Phonemization, Sentence, Span, Stress, Word};
#[doc(hidden)]
pub use when::is_word_type;
