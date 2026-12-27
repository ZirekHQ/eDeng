//! `cargo xtask kmr-sounds <sentences.txt> <commit>` picks the Kurmanji words
//! and sentences that native speakers transcribe, so that each letter is heard
//! in each place of a word and next to each letter it meets.

mod keep;
mod rows;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::eng_words::Current;
use crate::schema::root;

pub use rows::audit;

const USAGE: &str = "usage: cargo xtask kmr-sounds <sentences.txt> <commit>";
const DIR: &str = "xtask/data/kmr-sounds";
const SOURCE: &str =
    "https://github.com/common-voice/common-voice, server/data/kmr/sentence-collector.txt";
const LICENCE: &str = "CC0-1.0";
/// The 31 letters of the Kurmanji Latin alphabet.
const ALPHABET: &str = "abcçdeêfghiîjklmnopqrsştuûvwxyz";
/// The fewest times the corpus must write a word in lower case for the word
/// to be a candidate.
const MIN_FREQUENCY: usize = 3;
/// The lowest word frequency of each pass that picks words, in order.
const TIERS: [usize; 3] = [50, 10, MIN_FREQUENCY];
/// The most words of a sentence that is a candidate.
const MAX_WORDS: usize = 8;

/// A place of a letter that the lists must show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    /// A letter that is a whole word.
    Alone(char),
    Start(char),
    Middle(char),
    End(char),
    /// Two letters side by side in a word.
    Pair(char, char),
    /// The last letter of a word and the first of the next, with no
    /// punctuation between them.
    Across(char, char),
}

impl Target {
    const fn kind(&self) -> &'static str {
        match self {
            Self::Alone(_) => "alone",
            Self::Start(_) => "start",
            Self::Middle(_) => "middle",
            Self::End(_) => "end",
            Self::Pair(..) => "pair",
            Self::Across(..) => "across words",
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Alone(letter) => write!(f, "{letter}"),
            Self::Start(letter) => write!(f, "{letter}-"),
            Self::Middle(letter) => write!(f, "-{letter}-"),
            Self::End(letter) => write!(f, "-{letter}"),
            Self::Pair(first, second) => write!(f, "{first}{second}"),
            Self::Across(end, start) => write!(f, "{end} {start}"),
        }
    }
}

/// A word or a sentence that can go into a list. Of two with the same number
/// of new targets, the one with the higher rank is picked.
struct Candidate {
    text: String,
    rank: usize,
    targets: BTreeSet<Target>,
}

/// The picked rows of one list, and what the corpus has that they lack.
struct Selection {
    picked: Vec<String>,
    candidates: usize,
    universe: BTreeSet<Target>,
    lost: BTreeSet<Target>,
}

/// The word list and the sentence list of a corpus.
struct Lists {
    words: Selection,
    sentences: Selection,
}

fn is_letter(letter: char) -> bool {
    ALPHABET.contains(letter)
}

fn is_word(word: &str) -> bool {
    !word.is_empty() && word.chars().all(is_letter)
}

fn is_combining_mark(c: char) -> bool {
    ('\u{0300}'..='\u{036F}').contains(&c)
}

/// A token without the punctuation around it. A combining mark stays, so that
/// the token is no word instead of another word.
fn core(token: &str) -> &str {
    token.trim_matches(|c: char| !c.is_alphanumeric() && !is_combining_mark(c))
}

/// How often the corpus writes each word in lower case with Kurmanji letters
/// only. A word with a capital, as in a name or at the start of a sentence, is
/// not counted.
fn frequencies(corpus: &str) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    let words = corpus.split_whitespace().map(core);
    for word in words.filter(|word| is_word(word)) {
        *counts.entry(word).or_insert(0) += 1;
    }
    counts
}

fn place(index: usize, last: usize, letter: char) -> Target {
    match (index == 0, index == last) {
        (true, true) => Target::Alone(letter),
        (true, false) => Target::Start(letter),
        (false, true) => Target::End(letter),
        (false, false) => Target::Middle(letter),
    }
}

fn word_targets(word: &str) -> BTreeSet<Target> {
    let letters: Vec<char> = word.chars().collect();
    let last = letters.len().saturating_sub(1);
    let places = letters.iter().enumerate();
    let pairs = letters.iter().zip(letters.iter().skip(1));
    places
        .map(|(index, &letter)| place(index, last, letter))
        .chain(pairs.map(|(&first, &second)| Target::Pair(first, second)))
        .collect()
}

fn meeting(before: &str, after: &str) -> Option<Target> {
    let (end, start) = (before.chars().next_back()?, after.chars().next()?);
    (is_letter(end) && is_letter(start)).then_some(Target::Across(end, start))
}

/// The letters that meet between the words of a line.
fn across(line: &str) -> BTreeSet<Target> {
    let lower = line.to_lowercase();
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    let pairs = tokens.iter().zip(tokens.iter().skip(1));
    pairs
        .filter_map(|(before, after)| meeting(before, after))
        .collect()
}

/// The line as a candidate, when it has 2 to `MAX_WORDS` words and each is in
/// `known`.
fn sentence(line: &str, known: &BTreeSet<&str>) -> Option<Candidate> {
    let lower = line.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().map(core).collect();
    let fits = (2..=MAX_WORDS).contains(&words.len());
    (fits && words.iter().all(|word| known.contains(word))).then(|| Candidate {
        text: line.split_whitespace().collect::<Vec<_>>().join(" "),
        rank: MAX_WORDS.saturating_sub(words.len()),
        targets: across(line),
    })
}

fn targets_of(candidates: &[Candidate]) -> BTreeSet<Target> {
    let targets = candidates.iter().flat_map(|c| c.targets.iter());
    targets.copied().collect()
}

fn gain(candidate: &Candidate, missing: &BTreeSet<Target>) -> usize {
    candidate.targets.intersection(missing).count()
}

/// The candidate of at least rank `tier` with the most missing targets, then
/// the highest rank, then the first text in code point order.
fn best<'c>(
    candidates: &'c [Candidate],
    missing: &BTreeSet<Target>,
    tier: usize,
) -> Option<&'c Candidate> {
    candidates
        .iter()
        .filter(|candidate| candidate.rank >= tier)
        .map(|candidate| (gain(candidate, missing), candidate))
        .filter(|(gain, _)| *gain > 0)
        .max_by(|(a, x), (b, y)| a.cmp(b).then(x.rank.cmp(&y.rank)).then(y.text.cmp(&x.text)))
        .map(|(_, candidate)| candidate)
}

/// Candidates that together have every target of the candidates of at least
/// the last tier, picked one at a time, tier by tier.
fn cover<'c>(candidates: &'c [Candidate], tiers: &[usize]) -> Vec<&'c Candidate> {
    let mut missing = targets_of(candidates);
    let mut picked = Vec::new();
    for &tier in tiers {
        while let Some(next) = best(candidates, &missing, tier) {
            missing.retain(|target| !next.targets.contains(target));
            picked.push(next);
        }
    }
    picked
}

impl Selection {
    fn new(universe: BTreeSet<Target>, candidates: &[Candidate], tiers: &[usize]) -> Self {
        let picked = cover(candidates, tiers);
        let covered: BTreeSet<Target> = picked.iter().flat_map(|c| &c.targets).copied().collect();
        Self {
            picked: picked.iter().map(|c| c.text.clone()).collect(),
            candidates: candidates.len(),
            lost: universe.difference(&covered).copied().collect(),
            universe,
        }
    }

    fn kind_line(&self, kind: &str) -> String {
        let of_kind =
            |targets: &BTreeSet<Target>| targets.iter().filter(|t| t.kind() == kind).count();
        let (all, lost) = (of_kind(&self.universe), of_kind(&self.lost));
        format!("  {kind}: {} of {all}\n", all.saturating_sub(lost))
    }

    fn report(&self, name: &str) -> String {
        let (picked, candidates) = (self.picked.len(), self.candidates);
        let kinds: BTreeSet<&str> = self.universe.iter().map(Target::kind).collect();
        let lines: String = kinds.iter().map(|kind| self.kind_line(kind)).collect();
        let lost: Vec<String> = self.lost.iter().map(ToString::to_string).collect();
        format!(
            "{name}: {picked} picked from {candidates} candidates\n{lines}  not covered: {}\n",
            lost.join(", ")
        )
    }
}

fn frequent<'c>(
    counts: &'c BTreeMap<&'c str, usize>,
) -> impl Iterator<Item = (&'c str, usize)> + 'c {
    let pairs = counts.iter().map(|(&word, &count)| (word, count));
    pairs.filter(|&(_, count)| count >= MIN_FREQUENCY)
}

fn words(counts: &BTreeMap<&str, usize>) -> Selection {
    let universe = counts.keys().flat_map(|word| word_targets(word)).collect();
    let candidates: Vec<Candidate> = frequent(counts)
        .map(|(word, rank)| Candidate {
            text: word.to_owned(),
            rank,
            targets: word_targets(word),
        })
        .collect();
    Selection::new(universe, &candidates, &TIERS)
}

fn sentences(corpus: &str, counts: &BTreeMap<&str, usize>) -> Selection {
    let known: BTreeSet<&str> = frequent(counts).map(|(word, _)| word).collect();
    let lines: BTreeSet<&str> = corpus.lines().collect();
    let universe = lines.iter().flat_map(|line| across(line)).collect();
    let candidates: Vec<Candidate> = lines
        .iter()
        .filter_map(|line| sentence(line, &known))
        .collect();
    Selection::new(universe, &candidates, &[0])
}

impl Lists {
    fn new(corpus: &str) -> Self {
        let counts = frequencies(corpus);
        Self {
            words: words(&counts),
            sentences: sentences(corpus, &counts),
        }
    }

    fn report(&self) -> String {
        let words = self.words.report("words");
        words + &self.sentences.report("sentences")
    }
}

/// A list with one row for each text and the columns that the reviewer fills.
fn table(first: &str, rows: &[String]) -> String {
    let rows: String = rows.iter().map(|row| format!("{row}\t\t\t\n")).collect();
    format!("{first}\tsounds\treviewer\tdate\n{rows}")
}

fn source(commit: &str) -> String {
    format!("source = \"{SOURCE}\"\ncommit = \"{commit}\"\nlicence = \"{LICENCE}\"\n")
}

fn checked_commit(commit: &str) -> Result<&str, String> {
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    if commit.len() == 40 && commit.chars().all(hex) {
        Ok(commit)
    } else {
        Err(format!("`{commit}` is not a full commit id\n{USAGE}"))
    }
}

/// The new text of the list `old`, with the rows that are filled in it now.
fn list(old: &Current, file: &Path, first: &str, picked: &[String]) -> Result<String, String> {
    keep::refilled(&old.text, first, picked).map_err(|error| format!("{}: {error}", file.display()))
}

/// Writes the lists and their source file to `dir`, or nothing when a filled
/// row would be lost or a list there can not be read. Writes the two lists,
/// then `source.toml`, so an error while writing can leave some of them old.
/// The next run that succeeds writes all three.
fn write_lists(dir: &Path, lists: &Lists, commit: &str) -> Result<(), Box<dyn Error>> {
    let (words, sentences) = (dir.join("words.tsv"), dir.join("sentences.tsv"));
    let old_words = Current::read(words.clone())?;
    let old_sentences = Current::read(sentences.clone())?;
    let new_words = list(&old_words, &words, "word", &lists.words.picked)?;
    let picked = &lists.sentences.picked;
    let new_sentences = list(&old_sentences, &sentences, "sentence", picked)?;
    fs::create_dir_all(dir)?;
    old_words.replace(&new_words)?;
    old_sentences.replace(&new_sentences)?;
    fs::write(dir.join("source.toml"), source(commit))?;
    Ok(())
}

/// Writes the lists of the corpus file `args[0]`, taken at the full commit id
/// `args[1]`, and their source file, and prints what they cover. Keeps each
/// filled row. Fails and writes nothing when a new list lacks the text of one,
/// or an old list has a header or a row that it can not read.
pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [corpus, commit] = args else {
        return Err(USAGE.into());
    };
    let commit = checked_commit(commit)?;
    let text = fs::read_to_string(corpus).map_err(|error| format!("{corpus}: {error}"))?;
    let lists = Lists::new(&text);
    write_lists(&root().join(DIR), &lists, commit)?;
    write!(io::stdout(), "{}", lists.report())?;
    Ok(())
}

#[cfg(test)]
mod tests;
