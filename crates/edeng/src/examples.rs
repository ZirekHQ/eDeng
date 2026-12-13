//! What `edeng-testkit` needs to run the examples of a pack.

use toml::Spanned;

use crate::load::format::{self, Manifest};
use crate::load::{self, Lines, LoadError, Pack};
use crate::part::{is_single, parts};
use crate::{Part, Phoneme, Phonemizer};

/// One example of a pack.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct Example {
    /// File that holds the example.
    pub file: String,
    /// Line of the example, counted from 1.
    pub line: usize,
    /// Text to read.
    pub word: String,
    /// Output the pack promises.
    pub expected: String,
    /// The pass and the index of the rule under test, both in file order.
    /// `None` for an example of the whole chain.
    pub rule: Option<(usize, usize)>,
}

/// What one pass did with a word.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct PassRun {
    /// IPA the pass wrote.
    pub output: String,
    /// Indexes of the rules that fired, in the order they fired.
    pub fired: Vec<usize>,
}

impl Phonemizer {
    /// Loads a pack and lists its examples: those of the rules in pass order,
    /// then those of the whole chain.
    #[doc(hidden)]
    pub fn from_pack_with_examples(pack: &Pack<'_>) -> Result<(Self, Vec<Example>), LoadError> {
        let (name, source) = pack.manifest_text()?;
        let manifest = load::manifest(name, source)?;
        let examples = list(name, &manifest, &Lines::new(source));
        Ok((Self::with_data(&manifest, (name, source), pack)?, examples))
    }

    /// Reads `word` with the pass at index `pass` only. An unknown pass writes
    /// nothing.
    #[doc(hidden)]
    pub fn run_pass(&self, pass: usize, word: &str) -> PassRun {
        let spoken = self.format().spoken(word);
        let clause_final = is_single(&spoken, self.format().camel_split);
        let parts = match pass {
            0 => self.by_part(&spoken, |piece| self.letters_run(piece)),
            1 => self.by_part(&spoken, |piece| self.stress_run(piece, clause_final)),
            _ => Vec::new(),
        };
        pass_run(parts)
    }

    /// What `read` makes of each hyphen piece, one list for each camel part.
    fn by_part(&self, spoken: &str, read: impl Fn(&str) -> Runs) -> Vec<Runs> {
        let parts = parts(spoken, self.format().camel_split).into_iter();
        let read = |pieces: Vec<&str>| pieces.into_iter().flat_map(&read).collect();
        parts.map(read).collect()
    }

    fn letters_run(&self, piece: &str) -> Runs {
        let applied = self.applied(piece).into_iter();
        applied.map(|one| (one.phonemes, one.rule)).collect()
    }

    /// A word is read alone, so `clause_final` holds if the word is single.
    fn stress_run(&self, piece: &str, clause_final: bool) -> Runs {
        let (phonemes, rule) = self.stressed(piece, clause_final);
        rule.map(|rule| (phonemes, rule as usize))
            .into_iter()
            .collect()
    }
}

/// Sounds, each with the index of the rule or branch that wrote them.
type Runs = Vec<(Vec<Phoneme>, usize)>;

fn pass_run(parts: Vec<Runs>) -> PassRun {
    let fired = parts.iter().flatten().map(|(_, rule)| *rule).collect();
    let parts = parts.into_iter().map(|runs| Part {
        phonemes: runs
            .into_iter()
            .flat_map(|(phonemes, _)| phonemes)
            .collect(),
    });
    let parts: Vec<Part> = parts.collect();
    let output = Part::joined(parts.iter());
    PassRun { output, fired }
}

fn list(file: &str, manifest: &Manifest, lines: &Lines) -> Vec<Example> {
    let passes = manifest.passes.iter().enumerate();
    let rules = passes.flat_map(|(pass, spec)| rule_examples(file, pass, spec, lines));
    let passes = manifest.passes.iter().enumerate();
    let branches = passes.flat_map(|(pass, spec)| {
        let examples = spec.examples.iter();
        examples.map(move |example| stress_example(file, pass, example, lines))
    });
    let chain = manifest.examples.iter();
    let chain = chain.map(|spec| chain_example(file, spec, lines));
    rules.chain(branches).chain(chain).collect()
}

fn stress_example(
    file: &str,
    pass: usize,
    spec: &Spanned<format::StressExample>,
    lines: &Lines,
) -> Example {
    let entry = spec.get_ref();
    let line = lines.of(spec.span().start);
    let rule = Some((pass, entry.rule as usize));
    example(file, line, [&entry.word, &entry.out], rule)
}

fn rule_examples<'a>(
    file: &'a str,
    pass: usize,
    spec: &'a format::Pass,
    lines: &'a Lines,
) -> impl Iterator<Item = Example> + 'a {
    let rules = spec.rules.iter().enumerate();
    rules.flat_map(move |(index, rule)| {
        let under_test = Some((pass, index));
        let examples = rule.get_ref().examples.iter();
        examples.filter_map(move |pair| rule_example(file, pair, under_test, lines))
    })
}

fn rule_example(
    file: &str,
    pair: &format::List,
    rule: Option<(usize, usize)>,
    lines: &Lines,
) -> Option<Example> {
    let [word, out] = pair.get_ref().as_slice() else {
        return None;
    };
    let line = lines.of(pair.span().start);
    Some(example(file, line, [word, out], rule))
}

fn chain_example(file: &str, spec: &Spanned<format::Example>, lines: &Lines) -> Example {
    let entry = spec.get_ref();
    let line = lines.of(spec.span().start);
    example(file, line, [&entry.text, &entry.out], None)
}

fn example(
    file: &str,
    line: usize,
    [word, out]: [&Spanned<String>; 2],
    rule: Option<(usize, usize)>,
) -> Example {
    Example {
        file: file.to_string(),
        line,
        word: word.get_ref().clone(),
        expected: out.get_ref().clone(),
        rule,
    }
}
