//! What `edeng-testkit` needs to run the examples of a pack.

use toml::Spanned;

use crate::clause::run_passes;
use crate::load::format::{self, Manifest};
use crate::load::{self, Lines, LoadError, Pack};
use crate::part::{by_hyphen, hyphen_pieces, is_single, parts, read, Pieces};
use crate::sound_pass::SoundPass;
use crate::when::Around;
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
    /// The `match` value of the rule under test, if it has one.
    pub pattern: Option<String>,
    /// Line of the suffix or repair under test, which must read the word.
    pub section: Option<usize>,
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

    /// Reads `word` with the pass at index `pass`. A sounds pass reads the
    /// pack's reading of each piece after the sounds passes before it. A sounds
    /// pass over the clause reads `word` as a text, each line on its own,
    /// and its output has no punctuation. An unknown pass writes nothing.
    #[doc(hidden)]
    pub fn run_pass(&self, pass: usize, word: &str) -> PassRun {
        match self.sound_pass(pass) {
            Some((order, sounds)) if sounds.reads_clause() => self.clause_run(word, order),
            sounds => self.word_run(pass, word, sounds),
        }
    }

    /// `text` as the whole chain reads it, up to and including the
    /// sounds pass at `order`.
    fn clause_run(&self, text: &str, order: usize) -> PassRun {
        let lines = text.split_inclusive('\n');
        let runs: Vec<_> = lines
            .map(|line| run_passes(line, self, order + 1))
            .collect();
        PassRun {
            output: Part::joined(runs.iter().flat_map(|(parts, _)| parts)),
            fired: runs.iter().flat_map(|(_, fired)| fired).copied().collect(),
        }
    }

    fn word_run(&self, pass: usize, word: &str, sounds: Option<(usize, &SoundPass)>) -> PassRun {
        let spoken = self.format().spoken(word);
        let clause_final = is_single(&spoken, self.format().camel_split);
        let parts = match (pass, sounds) {
            (_, Some((order, sounds))) => self.sounds_parts(&spoken, clause_final, order, sounds),
            (0, None) => self.by_part(&spoken, |piece| self.letters_run(piece)),
            (1, None) => self.by_part(&spoken, |piece| self.stress_run(piece, clause_final)),
            (_, None) => Vec::new(),
        };
        pass_run(parts)
    }

    /// Lines of the suffixes and repairs that read `word`, each hyphen piece
    /// whole from the entry of its stem, or else by its camel parts.
    #[doc(hidden)]
    pub fn sections(&self, word: &str) -> Vec<usize> {
        let spoken = self.format().spoken(word);
        let pieces = hyphen_pieces(&spoken).into_iter();
        pieces
            .flat_map(|piece| self.hyphen_piece_sections(piece))
            .collect()
    }

    fn hyphen_piece_sections(&self, piece: &str) -> Vec<usize> {
        let around = Around::default();
        if self.listed_whole(piece, &around) {
            return Vec::new();
        }
        if self.pack_listed(piece, false, &around).is_some() {
            return self.piece_sections(piece);
        }
        let parts = parts(piece, self.format().camel_split).into_iter();
        let parts = parts.flatten().filter(|part| !self.is_listed(part));
        parts.flat_map(|part| self.piece_sections(part)).collect()
    }

    /// Whether a word list has an entry for `word`, read with no clause or
    /// neighbor context.
    fn is_listed(&self, word: &str) -> bool {
        self.entry(word, false, &Around::default()).is_some()
    }

    /// What `read` makes of each hyphen piece, one list for each camel part.
    fn by_part(&self, spoken: &str, read: impl Fn(&str) -> Runs) -> Vec<Runs> {
        let parts = parts(spoken, self.format().camel_split).into_iter();
        let read = |pieces: Vec<&str>| pieces.into_iter().flat_map(&read).collect();
        parts.map(read).collect()
    }

    /// The reading of `spoken` after the sounds passes before position
    /// `order`, then rewritten by `sounds`, as the whole chain reads it: each
    /// hyphen piece whole if the pack lists it, else its camel parts. Each
    /// hyphen piece, also of a respelling, is rewritten on its own and glued to
    /// the piece before it. Each part of the reading stays apart.
    fn sounds_parts(
        &self,
        spoken: &str,
        clause_final: bool,
        order: usize,
        sounds: &SoundPass,
    ) -> Vec<Runs> {
        let around = Around::default();
        let run = |piece| sounds.run(&self.sounds_run(piece, order));
        let part = |pieces: Pieces| -> Runs { pieces.into_iter().map(run).collect() };
        let rewrite = |read: Vec<Pieces>| -> Vec<Runs> { read.into_iter().map(part).collect() };
        let camel = |part: &str| rewrite(self.pack_read(part, clause_final, &around));
        by_hyphen(spoken, |piece| {
            let listed = self.pack_listed_read(piece, clause_final, &around);
            let by_camel = || read(piece, self.format().camel_split, camel);
            listed.map_or_else(by_camel, rewrite)
        })
    }

    fn letters_run(&self, piece: &str) -> Runs {
        let applied = self.applied(piece).into_iter();
        applied.map(|one| (one.phonemes, vec![one.rule])).collect()
    }

    /// A word is read alone, so `clause_final` holds if the word is single.
    fn stress_run(&self, piece: &str, clause_final: bool) -> Runs {
        let (phonemes, rule) = self.stressed(piece, clause_final);
        rule.map(|rule| (phonemes, vec![rule as usize]))
            .into_iter()
            .collect()
    }
}

/// Sounds, each with the indexes of the rules or the branch that wrote them.
type Runs = Vec<(Vec<Phoneme>, Vec<usize>)>;

fn pass_run(parts: Vec<Runs>) -> PassRun {
    let fired = parts
        .iter()
        .flatten()
        .flat_map(|(_, rules)| rules.iter().copied());
    let fired = fired.collect();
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
    let endings = ending_examples(file, manifest, lines);
    rules.chain(branches).chain(endings).chain(chain).collect()
}

/// The examples of the suffixes, then of the repairs. Both run the whole chain.
fn ending_examples<'a>(
    file: &'a str,
    manifest: &'a Manifest,
    lines: &'a Lines,
) -> impl Iterator<Item = Example> + 'a {
    let suffixes = manifest.suffixes.iter();
    let suffixes = suffixes.flat_map(move |suffix| {
        let section = lines.of(suffix.span().start);
        let pairs = suffix.get_ref().examples.iter();
        pairs.map(move |pair| (section, pair))
    });
    let repairs = manifest.repairs.values().flatten();
    let repairs = repairs.flat_map(move |repair| {
        let section = lines.of(repair.span().start);
        let pairs = repair.get_ref().examples.iter();
        pairs.map(move |pair| (section, pair))
    });
    let all = suffixes.chain(repairs);
    all.filter_map(move |(section, pair)| {
        let mut example = rule_example(file, pair, None, lines)?;
        example.section = Some(section);
        Some(example)
    })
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
        let pattern = rule.get_ref().pattern.get_ref();
        let examples = rule.get_ref().examples.iter();
        let listed = examples.filter_map(move |pair| rule_example(file, pair, under_test, lines));
        listed.map(move |example| Example {
            pattern: Some(pattern.clone()),
            ..example
        })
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
        pattern: None,
        section: None,
    }
}
