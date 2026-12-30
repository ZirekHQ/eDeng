use std::collections::HashSet;

use unicode_normalization::char::is_combining_mark;

use crate::expand::listen;
use crate::fold::{fold, lower, FoldTable};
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
    /// Not reported: an accent that folding removes from a composed letter, a
    /// variation selector, the combining grapheme joiner, the Khmer inherent
    /// vowels U+17B4 and U+17B5, and a dot above (U+0307) right after `i`,
    /// which lowercasing `İ` makes.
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
        let lowered = lower(piece);
        let mut letters = marked(&lowered);
        let dropped = letters.find(|&(c, exempt)| !exempt && needs_rule(c) && table.drops(c));
        let dropped = dropped.map(|(c, _)| c);
        dropped.or_else(|| self.unmatched(&fold(piece, table), &dots_of_i(&lowered, table)))
    }

    /// The first letter of the reading of `folded` that needs a rule and has
    /// none, leaving out the `exempt` offsets of `folded`.
    fn unmatched(&self, folded: &str, exempt: &HashSet<usize>) -> Option<char> {
        let reading = self.read_folded(folded.to_string());
        let exempt = kept_offsets(folded, &reading.word, exempt);
        // `applied` is in word order and its ranges do not overlap.
        let mut rules = reading.applied.iter().peekable();
        let mut letters = reading.word.char_indices();
        let unread = letters.find(|&(at, c)| {
            while rules.next_if(|one| one.at.end <= at).is_some() {}
            let read = rules.peek().is_some_and(|one| one.at.contains(&at));
            !read && needs_rule(c) && !exempt(at)
        });
        unread.map(|(_, c)| c)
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

/// Whether `c`, which follows `before`, changes a reading: a letter, or a
/// combining mark that shows.
/// Each character of the lowercase `text`, and whether it is the dot that
/// lowercasing `İ` makes.
fn marked(text: &str) -> impl Iterator<Item = (char, bool)> + '_ {
    let mut before = None;
    text.chars()
        .map(move |c| (c, before.replace(c) == Some('i') && c == '\u{307}'))
}

/// Where `fold` puts the dots of the `İ`s of the lowercase `text`.
fn dots_of_i(text: &str, table: &FoldTable) -> HashSet<usize> {
    let mut end = 0;
    let dots = marked(text).filter_map(|(c, dot)| {
        let start = end;
        end += fold(c.encode_utf8(&mut [0; 4]), table).len();
        (dot && end > start).then_some(start)
    });
    dots.collect()
}

/// Whether an offset of `word` holds one of the `offsets` of `folded`. A suffix
/// repair changes the middle of a word, so both ends are matched.
fn kept_offsets<'a>(
    folded: &str,
    word: &str,
    offsets: &'a HashSet<usize>,
) -> impl Fn(usize) -> bool + 'a {
    let start = same_length(folded.chars(), word.chars());
    let end = same_length(folded.chars().rev(), word.chars().rev());
    let (old, new) = (folded.len(), word.len());
    move |at| {
        at < start && offsets.contains(&at)
            || at + end >= new && offsets.contains(&(at + old - new))
    }
}

/// The length in bytes of what `left` and `right` share before they differ.
fn same_length(left: impl Iterator<Item = char>, right: impl Iterator<Item = char>) -> usize {
    let same = left.zip(right).take_while(|(left, right)| left == right);
    same.map(|(c, _)| c.len_utf8()).sum()
}

fn needs_rule(c: char) -> bool {
    // Variation selectors and the Khmer inherent vowels.
    let unseen = matches!(
        c,
        '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180d}'
            | '\u{180f}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{e0100}'..='\u{e01ef}'
    );
    let mark = || is_combining_mark(c) && !is_invisible(c) && !unseen;
    c.is_alphabetic() || mark()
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
