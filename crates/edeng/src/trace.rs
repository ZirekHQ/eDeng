use unicode_normalization::char::is_combining_mark;

use crate::expand::listen;
use crate::fold::{fold, lower};
use crate::letters::Applied;
use crate::load::format::Manifest;
use crate::load::Lines;
use crate::part::parts;
use crate::spoken::texts;
use crate::visible::is_invisible;
use crate::Phonemizer;

const LETTERS: &str = "letters";

/// One pass rule or suffix that fired.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub struct TraceStep {
    /// Name of the pass, or `suffix`.
    pub pass: String,
    /// Pack file that holds the rule or suffix.
    pub file: String,
    /// Line of the rule or suffix, counted from 1.
    pub line: usize,
    /// Letters read, folded as the passes read them. A repaired stem shows
    /// its repaired letters.
    pub input: String,
    /// IPA the rule wrote, which is empty for a silent rule.
    pub output: String,
}

/// Where the pass rules of a pack stand.
#[derive(Debug)]
pub(crate) struct Origin {
    file: String,
    /// Line of each rule, in file order.
    lines: Vec<usize>,
}

impl Origin {
    pub(crate) fn new(file: &str, source: &str, manifest: &Manifest) -> Self {
        let lines = Lines::new(source);
        let rules = manifest.passes.first().map(|pass| pass.rules.iter());
        let rules = rules.into_iter().flatten();
        Self {
            file: file.to_string(),
            lines: rules.map(|rule| lines.of(rule.span().start)).collect(),
        }
    }

    fn step(&self, word: &str, applied: Applied) -> TraceStep {
        let sounds = applied.phonemes.into_iter();
        TraceStep {
            pass: LETTERS.to_string(),
            file: self.file.clone(),
            line: self.lines.get(applied.rule).copied().unwrap_or_default(),
            input: word.get(applied.at).unwrap_or_default().to_string(),
            output: sounds.map(|phoneme| phoneme.symbol).collect(),
        }
    }
}

impl Phonemizer {
    /// The letters pass rules that read the words of `text`, word by word, in
    /// the order they fire. Words are cut as [`Phonemizer::phonemize`] cuts
    /// them.
    ///
    /// It covers letters pass rules and suffixes only: word lists, spelling,
    /// acronyms, notes, stress and sounds passes are left out, so a word that
    /// one of them reads can sound different in [`Phonemizer::phonemize`].
    pub fn trace(&self, text: &str) -> Vec<TraceStep> {
        let format = self.format();
        let lines = text.split_inclusive('\n');
        let words = lines.flat_map(|line| texts(&listen(line, format), format));
        words.flat_map(|word| self.trace_word(&word)).collect()
    }

    /// A letter or combining mark of `text` that no letters pass rule or suffix
    /// reads, from the first word that has one. A silent rule reads what it
    /// matches. A character that folding drops comes back in lowercase and
    /// before the others of its piece, which come back folded. A piece is a
    /// word, or a part of one that a hyphen or a camel-case boundary cuts off.
    /// An accent that folding removes from a composed letter, a variation
    /// selector and a combining grapheme joiner are not reported.
    ///
    /// Like [`Phonemizer::trace`], it leaves out word lists, spelling and
    /// acronyms, so it can name a letter of a word that one of them reads.
    pub fn unread_letter(&self, text: &str) -> Option<char> {
        let format = self.format();
        let lines = text.split_inclusive('\n');
        let mut words = lines.flat_map(|line| texts(&listen(line, format), format));
        words.find_map(|word| {
            let spoken = format.spoken(&word);
            let pieces = parts(&spoken, format.camel_split).into_iter();
            pieces.flatten().find_map(|piece| self.unread_in(piece))
        })
    }

    fn unread_in(&self, piece: &str) -> Option<char> {
        let table = self.format().fold_table();
        let dropped = lower(piece)
            .chars()
            .find(|&c| needs_rule(c) && table.drops(c));
        dropped.or_else(|| {
            let reading = self.read_folded(fold(piece, table));
            // `applied` is in word order and its ranges do not overlap.
            let mut rules = reading.applied.iter().peekable();
            let mut letters = reading.word.char_indices();
            let unread = letters.find(|&(at, c)| {
                while rules.next_if(|one| one.at.end <= at).is_some() {}
                needs_rule(c) && !rules.peek().is_some_and(|one| one.at.contains(&at))
            });
            unread.map(|(_, c)| c)
        })
    }

    fn trace_word(&self, word: &str) -> Vec<TraceStep> {
        let spoken = self.format().spoken(word);
        let pieces = parts(&spoken, self.format().camel_split).into_iter();
        let pieces = pieces.flatten();
        pieces.flat_map(|piece| self.trace_piece(piece)).collect()
    }

    fn trace_piece(&self, piece: &str) -> Vec<TraceStep> {
        let word = fold(piece, self.format().fold_table());
        let mut reading = self.read_folded(word);
        let last = reading
            .suffix
            .and_then(|found| Some((found, reading.applied.pop()?)));
        let word = &reading.word;
        let letters = reading.applied.into_iter();
        let step = |one| Some(self.letters()?.origin.step(word, one));
        let mut steps: Vec<_> = letters.filter_map(step).collect();
        if let Some(((set, suffix), applied)) = last {
            steps.push(set.step(suffix, word, applied));
        }
        steps
    }
}

/// Whether `c` changes a reading: a letter, or a combining mark that is
/// neither invisible nor a variation selector.
fn needs_rule(c: char) -> bool {
    let selector = matches!(c, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}');
    c.is_alphabetic() || (is_combining_mark(c) && !is_invisible(c) && !selector)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use crate::Phonemizer;

    const PACK: &str = r#"
schema = 1
min_engine = "0.1.0"
language = "toy"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"

[inventory]
vowels = ["a"]
consonants = ["t"]

[[pass]]
type = "letters"

[[pass.rule]]
match = "t"
sounds = "t"
examples = [["t", "t"]]

[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]

[[pass.rule]]
match = "h"
sounds = ""
examples = [["ha", "a"]]
"#;

    fn header(rule: usize) -> Option<usize> {
        let lines = PACK.lines().zip(1..);
        let mut headers = lines.filter(|(line, _)| *line == "[[pass.rule]]");
        headers.nth(rule).map(|(_, number)| number)
    }

    const SUFFIX_ONLY: &str = r#"
schema = 1
min_engine = "0.1.0"
language = "toy"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"

[inventory]
vowels = ["a"]
consonants = ["t"]

[[suffix]]
spelling = "s"
min_stem = 1
forms = [{ sounds = "t" }]
examples = [["as", "t"]]
"#;

    #[test]
    fn a_pack_with_no_letters_pass_traces_its_suffix() -> Result<(), Box<dyn Error>> {
        let engine = Phonemizer::from_toml_named("toy.toml", SUFFIX_ONLY)?;
        let steps = engine.trace("as");
        let found = steps.iter().map(|s| (&*s.input, &*s.output));
        assert_eq!(found.collect::<Vec<_>>(), [("s", "t")]);
        Ok(())
    }

    #[test]
    fn each_step_names_its_rule_and_the_folded_text() -> Result<(), Box<dyn Error>> {
        let engine = Phonemizer::from_toml_named("toy.toml", PACK)?;
        let steps = engine.trace("Ta-x\u{ad}h");
        let found = steps.iter().map(|s| (s.line, &*s.input, &*s.output));
        let lines = [header(0), header(1), header(2)];
        let [t, a, h] = lines.map(Option::unwrap_or_default);
        let wanted = [(t, "t", "t"), (a, "a", "a"), (h, "h", "")];
        assert_eq!(found.collect::<Vec<_>>(), wanted);
        assert!(steps.iter().all(|s| s.file == "toy.toml"));
        Ok(())
    }
}
