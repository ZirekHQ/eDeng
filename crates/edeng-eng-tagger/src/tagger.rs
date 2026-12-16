use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use edeng::{is_word_type, Model};

use crate::features::features;

const MODEL: &str = include_str!("../model/model.tsv");

/// Why a model text does not load.
#[derive(Debug, PartialEq, Eq)]
pub struct ModelError {
    /// The faulty line, from 1.
    pub line: usize,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "model line {} is faulty", self.line)
    }
}

impl Error for ModelError {}

/// The classifier of one homograph.
#[derive(Debug)]
struct Classifier {
    /// The word types to choose from. The first scores zero.
    types: Vec<String>,
    /// The weight of each feature for each type after the first.
    weights: HashMap<String, Vec<i32>>,
}

/// The homograph tagger, a [`Model`].
#[derive(Debug)]
pub struct Tagger {
    words: HashMap<String, Classifier>,
}

/// The tagger with the model of this package.
pub fn tagger() -> Result<Tagger, ModelError> {
    Tagger::from_text(MODEL)
}

impl Tagger {
    /// Reads a model. A line `@word type type…` starts the classifier of a
    /// word, and each line `feature weight…` after it holds one weight for
    /// each type but the first. Cells are separated by a tab. A word is in
    /// lower case, and a type is one that a pack rule can name. No word, and no
    /// feature of a word, comes twice. Any other line is an error that names
    /// its line number.
    pub fn from_text(text: &str) -> Result<Self, ModelError> {
        let mut words = HashMap::new();
        let mut open = None;
        for (index, line) in text.lines().enumerate() {
            read(line, &mut words, &mut open).ok_or(ModelError { line: index + 1 })?;
        }
        words.extend(open);
        Ok(Self { words })
    }

    /// The type of the word at `index`, if the model knows the word.
    fn kind(&self, words: &[&str], index: usize) -> Option<String> {
        let word = words.get(index)?.to_lowercase();
        let classifier = self.words.get(&word)?;
        classifier.choose(&features(words, index))
    }
}

/// Adds a model line: a new classifier, or weights of the `open` one.
fn read(
    line: &str,
    words: &mut HashMap<String, Classifier>,
    open: &mut Option<(String, Classifier)>,
) -> Option<()> {
    let Some(head) = line.strip_prefix('@') else {
        return open.as_mut()?.1.add(line);
    };
    words.extend(open.take());
    let (word, classifier) = start(head)?;
    if words.contains_key(&word) {
        return None;
    }
    *open = Some((word, classifier));
    Some(())
}

/// The word and empty classifier of a head line, or none when the line is
/// malformed, the word is not lower case or a type is not a word type.
fn start(head: &str) -> Option<(String, Classifier)> {
    let mut cells = head.split('\t');
    let word = cells.next().filter(|word| !word.is_empty())?;
    let types: Vec<String> = cells.map(str::to_string).collect();
    let named = !types.is_empty() && types.iter().all(|kind| is_word_type(kind));
    let classifier = Classifier {
        types,
        weights: HashMap::new(),
    };
    (named && word == word.to_lowercase()).then(|| (word.to_string(), classifier))
}

impl Classifier {
    fn add(&mut self, line: &str) -> Option<()> {
        let (feature, weights) = line.split_once('\t')?;
        let weights = weights.split('\t').map(str::parse);
        let weights: Vec<i32> = weights.collect::<Result<_, _>>().ok()?;
        if weights.len() + 1 != self.types.len() {
            return None;
        }
        self.weights
            .insert(feature.to_string(), weights)
            .is_none()
            .then_some(())
    }

    /// The type with the highest score, the earliest of equals.
    fn choose(&self, features: &[String]) -> Option<String> {
        let mut scores = vec![0_i64; self.types.len()];
        for weights in features.iter().filter_map(|f| self.weights.get(f)) {
            for (score, weight) in scores.iter_mut().skip(1).zip(weights) {
                *score += i64::from(*weight);
            }
        }
        let best = scores
            .iter()
            .zip(&self.types)
            .rev()
            .max_by_key(|(s, _)| **s);
        best.map(|(_, kind)| kind.clone())
    }
}

impl Model for Tagger {
    fn word_types(&self, words: &[&str]) -> Vec<Option<String>> {
        (0..words.len()).map(|i| self.kind(words, i)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "@read\tpast\tpresent\nbias\t-1\nw-1=to\t5\n@dove\tbird\n";

    #[test]
    fn a_known_word_has_the_type_its_neighbours_weigh_for() -> Result<(), ModelError> {
        let tagger = Tagger::from_text(TEXT)?;
        let got = tagger.word_types(&["To", "Read", "it", "dove"]);
        let want = [None, Some("present"), None, Some("bird")];
        assert_eq!(got, want.map(|t| t.map(str::to_string)));
        let alone = tagger.word_types(&["I", "read"]);
        assert_eq!(alone, [None, Some("past".to_string())]);
        Ok(())
    }

    #[test]
    fn a_faulty_model_names_its_line() {
        let fault = |text| Tagger::from_text(text).err().map(|error| error.line);
        assert_eq!(fault("bias\t1"), Some(1));
        assert_eq!(fault("@read"), Some(1));
        assert_eq!(fault("@read\ta\tb\nbias\t1\t2"), Some(2));
        assert_eq!(fault("@read\ta\tb\nbias\tx"), Some(2));
    }

    #[test]
    fn a_model_that_names_a_thing_twice_or_wrongly_names_its_line() {
        let fault = |text| Tagger::from_text(text).err().map(|error| error.line);
        assert_eq!(fault("@read\ta\tb\n@read\tc\td"), Some(2));
        assert_eq!(fault("@read\ta\tb\nbias\t1\nbias\t2"), Some(3));
        assert_eq!(fault("@Read\ta\tb"), Some(1));
        assert_eq!(fault("@read\ta\tPast"), Some(1));
        assert_eq!(fault("@read\ta\t"), Some(1));
    }
}
