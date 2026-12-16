//! Multinomial logistic regression by full-batch gradient descent. It takes no random
//! step, so the same examples give the same weights.

use std::collections::{BTreeMap, BTreeSet};

const STEPS: u32 = 500;
const RATE: f64 = 0.25;
/// The pull of each weight but the bias to zero, shared among the examples.
const DECAY: f64 = 1.0;
/// A feature of fewer examples has no weight.
const FEWEST: usize = 2;
/// The weights of a model are in hundredths.
const SCALE: f64 = 100.0;
const BIAS: &str = "bias";

/// What is known of one marked word, and its word type.
#[derive(Debug)]
pub struct Example {
    pub features: Vec<String>,
    pub kind: String,
}

/// An example by the numbers of its features and class.
struct Case {
    active: Vec<usize>,
    class: usize,
}

/// One row of weights for each feature, one weight for each class.
type Weights = Vec<Vec<f64>>;

struct Problem<'e> {
    features: Vec<&'e str>,
    kinds: Vec<&'e str>,
    cases: Vec<Case>,
}

/// The lines of a model for the classifier of `word`, in the form that
/// `edeng_eng_tagger::Tagger::from_text` reads.
pub fn classifier(word: &str, examples: &[Example]) -> String {
    let problem = Problem::new(examples);
    let head = std::iter::once(format!("@{word}"));
    let head = head.chain(problem.kinds.iter().map(|kind| kind.to_string()));
    let mut lines = vec![head.collect::<Vec<_>>().join("\t")];
    if problem.kinds.len() > 1 {
        let weights = problem.solve();
        lines.extend(problem.features.iter().zip(&weights).filter_map(row));
    }
    lines
        .iter()
        .flat_map(|line| [line.as_str(), "\n"])
        .collect()
}

/// The line of a feature: each weight less that of the first class. A feature
/// that moves no score has none.
fn row((feature, weights): (&&str, &Vec<f64>)) -> Option<String> {
    let (first, others) = weights.split_first()?;
    let scaled: Vec<i64> = others
        .iter()
        .map(|w| ((w - first) * SCALE).round() as i64)
        .collect();
    let cells = scaled.iter().map(|weight| format!("\t{weight}"));
    let moves = scaled.iter().any(|&weight| weight != 0);
    moves.then(|| format!("{feature}{}", cells.collect::<String>()))
}

/// The features of at least [`FEWEST`] examples, and the bias.
fn common(examples: &[Example]) -> Vec<&str> {
    let mut counts = BTreeMap::new();
    for feature in examples.iter().flat_map(|e| &e.features) {
        *counts.entry(feature.as_str()).or_insert(0_usize) += 1;
    }
    let kept = counts
        .into_iter()
        .filter(|&(f, n)| n >= FEWEST || f == BIAS);
    kept.map(|(feature, _)| feature).collect()
}

impl<'e> Problem<'e> {
    fn new(examples: &'e [Example]) -> Self {
        let features = common(examples);
        let kinds: BTreeSet<&str> = examples.iter().map(|e| e.kind.as_str()).collect();
        let kinds: Vec<_> = kinds.into_iter().collect();
        let case = |example: &Example| Case {
            active: active(&features, &example.features),
            class: kinds.binary_search(&example.kind.as_str()).unwrap_or(0),
        };
        let cases = examples.iter().map(case).collect();
        Self {
            features,
            kinds,
            cases,
        }
    }

    fn solve(&self) -> Weights {
        let mut weights = vec![vec![0.0; self.kinds.len()]; self.features.len()];
        for _ in 0..STEPS {
            let gradient = self.gradient(&weights);
            self.descend(&mut weights, &gradient);
        }
        weights
    }

    /// The mean gradient of the loss over the examples.
    fn gradient(&self, weights: &Weights) -> Weights {
        let mut gradient = vec![vec![0.0; self.kinds.len()]; self.features.len()];
        let share = 1.0 / self.cases.len() as f64;
        for case in &self.cases {
            let mut error = probabilities(weights, &case.active, self.kinds.len());
            if let Some(chance) = error.get_mut(case.class) {
                *chance -= 1.0;
            }
            add(&mut gradient, &case.active, &error, share);
        }
        gradient
    }

    fn descend(&self, weights: &mut Weights, gradient: &Weights) {
        let decay = DECAY / self.cases.len() as f64;
        let rows = weights.iter_mut().zip(gradient).zip(&self.features);
        for ((row, slopes), &feature) in rows {
            let pull = if feature == BIAS { 0.0 } else { decay };
            for (weight, slope) in row.iter_mut().zip(slopes) {
                *weight -= RATE * (slope + pull * *weight);
            }
        }
    }
}

fn active(known: &[&str], features: &[String]) -> Vec<usize> {
    let number = |f: &String| known.binary_search(&f.as_str()).ok();
    features.iter().filter_map(number).collect()
}

fn add(gradient: &mut Weights, active: &[usize], error: &[f64], share: f64) {
    for &feature in active {
        let row = gradient.get_mut(feature).into_iter().flatten();
        for (slope, miss) in row.zip(error) {
            *slope += share * miss;
        }
    }
}

/// The softmax of the scores of the classes.
fn probabilities(weights: &Weights, active: &[usize], classes: usize) -> Vec<f64> {
    let mut scores = vec![0.0; classes];
    for row in active.iter().filter_map(|&feature| weights.get(feature)) {
        for (score, weight) in scores.iter_mut().zip(row) {
            *score += weight;
        }
    }
    let top = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let odds: Vec<f64> = scores.iter().map(|score| (score - top).exp()).collect();
    let total: f64 = odds.iter().sum();
    odds.iter().map(|odd| odd / total).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(before: &str, kind: &str) -> Example {
        Example {
            features: vec![BIAS.to_string(), format!("w-1={before}")],
            kind: kind.to_string(),
        }
    }

    #[test]
    fn a_classifier_weighs_what_tells_the_types_apart() {
        let examples = [
            example("to", "present"),
            example("to", "present"),
            example("had", "past"),
            example("had", "past"),
            example("once", "past"),
        ];
        let model = classifier("read", &examples);
        let lines: Vec<_> = model.lines().collect();
        assert_eq!(lines.first(), Some(&"@read\tpast\tpresent"));
        let weight = |name: &str| {
            let line = lines
                .iter()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix('\t'));
            line.and_then(|w| w.parse::<i64>().ok())
        };
        assert!(weight("w-1=to") > Some(0), "{model}");
        assert!(weight("w-1=had") < Some(0), "{model}");
        assert_eq!(weight("w-1=once"), None);
        assert_eq!(model, classifier("read", &examples));
    }

    #[test]
    fn a_word_of_one_type_has_no_weights() {
        let examples = [example("a", "bird"), example("a", "bird")];
        assert_eq!(classifier("dove", &examples), "@dove\tbird\n");
    }
}
