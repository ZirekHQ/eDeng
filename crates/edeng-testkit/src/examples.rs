use edeng::{Example, Input, LoadError, Pack, Phonemizer, Sentence};

/// The outcome of running the examples of a pack.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// How many examples ran.
    pub checked: usize,
    /// The examples that did not pass.
    pub failures: Vec<Failure>,
}

/// One example that did not pass.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    /// File that holds the example.
    pub file: String,
    /// Line of the example, counted from 1.
    pub line: usize,
    /// Text the example reads.
    pub word: String,
    /// Output the pack promises.
    pub expected: String,
    /// Output the engine wrote.
    pub got: String,
    /// Whether the rule under test fired. It is `true` for an example of the
    /// whole chain, which tests no single rule.
    pub fired: bool,
}

/// Runs the examples of each rule in its pass, and the `[[example]]` entries
/// through the whole chain. A rule example passes only if its rule fired.
pub fn run_examples(pack: &Pack<'_>) -> Result<Report, LoadError> {
    let (engine, examples) = Phonemizer::from_pack_with_examples(pack)?;
    let checked = examples.len();
    let failures = examples.into_iter();
    let failures = failures.filter_map(|example| check(&engine, example));
    Ok(Report {
        checked,
        failures: failures.collect(),
    })
}

/// The output for `example`, and whether its rule fired.
fn outcome(engine: &Phonemizer, example: &Example) -> (String, bool) {
    match example.rule {
        Some((pass, rule)) => {
            let run = engine.run_pass(pass, &example.word);
            (run.output, run.fired.contains(&rule))
        }
        None => (chain(engine, &example.word), true),
    }
}

fn check(engine: &Phonemizer, example: Example) -> Option<Failure> {
    let (got, fired) = outcome(engine, &example);
    let failed = got != example.expected || !fired;
    failed.then_some(Failure {
        file: example.file,
        line: example.line,
        word: example.word,
        expected: example.expected,
        got,
        fired,
    })
}

fn chain(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    texts.join(" ")
}
