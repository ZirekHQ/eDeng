//! `cargo xtask eng-align [word...]` links the sounds of the American word
//! list to the letters that wrote them.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, Write};

use serde::Deserialize;
use toml::Spanned;

use crate::schema::root;

const SYMBOLS: &str = include_str!("../../crates/edeng-eng/arpabet.tsv");
const SYMBOLS_PATH: &str = "crates/edeng-eng/arpabet.tsv";
const SPELLINGS: &str = include_str!("eng_align/spellings.toml");
const SPELLINGS_PATH: &str = "xtask/src/eng_align/spellings.toml";
pub(crate) const LISTS: [&str; 2] = [
    "crates/edeng-eng-words/list/homographs.tsv",
    "crates/edeng-eng-words/list/words.tsv",
];
const STRESS: [char; 2] = ['ˈ', 'ˌ'];
/// The most rows that the report shows as not aligned.
const EXAMPLES: usize = 20;
/// The costs of a link. Silent letters cost more, so that letters which can
/// write a sound together are one link.
const SOUNDED: usize = 2;
const SILENT: usize = 3;
/// The added cost of a reading from the table of rare ones.
const RARE: usize = 3;

/// The file of spellings. Each spelling has its readings, and each reading an
/// example word.
#[derive(Deserialize)]
struct File {
    spellings: Readings,
    /// Readings that cost `RARE` more than those of `spellings`.
    rare: Readings,
}

type Readings = BTreeMap<String, BTreeMap<Spanned<String>, String>>;

/// Letters that can write a run of sounds, or none when they are silent.
struct Spelling {
    letters: String,
    sounds: Vec<String>,
    cost: usize,
}

/// Letters of a word and the sounds they wrote, with their stress marks.
pub(crate) struct Link<'r> {
    pub(crate) letters: &'r str,
    pub(crate) sounds: Vec<&'r str>,
}

/// The first link of the cheapest alignment of the rest of a row.
#[derive(Clone, Copy)]
struct Step {
    cost: usize,
    letters: usize,
    sounds: usize,
}

/// The step from each place of a row, counted in bytes and in sounds.
type Steps = HashMap<(usize, usize), Step>;

pub(crate) struct Aligner {
    spellings: HashMap<char, Vec<Spelling>>,
    /// Longest first.
    symbols: Vec<&'static str>,
}

impl Aligner {
    /// The aligner of the American word list.
    pub(crate) fn american() -> Result<Self, String> {
        Self::new(SPELLINGS, SYMBOLS)
    }

    fn new(table: &str, symbols: &'static str) -> Result<Self, String> {
        let file: File = toml::from_str(table).map_err(|e| format!("{SPELLINGS_PATH}: {e}"))?;
        let symbols = symbols.lines().enumerate().map(ipa);
        let mut symbols = symbols.collect::<Result<Vec<_>, _>>()?;
        symbols.sort_by_key(|symbol| Reverse(symbol.len()));
        let mut spellings: HashMap<char, Vec<Spelling>> = HashMap::new();
        for (letters, sounds, extra) in read(&file.spellings, 0).chain(read(&file.rare, RARE)) {
            let first = first_letter(letters, sounds.get_ref(), &symbols)
                .map_err(|e| format!("{SPELLINGS_PATH}:{}: {e}", line_of(table, sounds)))?;
            let spelling = Spelling::new(letters, sounds.get_ref(), extra);
            spellings.entry(first).or_default().push(spelling);
        }
        Ok(Self { spellings, symbols })
    }

    /// The links of the cheapest alignment of `word` with the phonemes of
    /// `say`, or `None` when the spellings cannot write them or `say` is not
    /// phonemes between slashes. Of two that cost the same, the one whose first
    /// differing link has more letters wins.
    pub(crate) fn align<'r>(&self, word: &'r str, say: &'r str) -> Option<Vec<Link<'r>>> {
        let sounds = self.sounds(say)?;
        let steps = self.steps(word, &sounds);
        let (mut at, mut links) = ((0, 0), Vec::new());
        while at != (word.len(), sounds.len()) {
            let step = steps.get(&at)?;
            let next = (at.0 + step.letters, at.1 + step.sounds);
            links.push(Link {
                letters: word.get(at.0..next.0)?,
                sounds: sounds.get(at.1..next.1)?.to_vec(),
            });
            at = next;
        }
        Some(links)
    }

    /// The sounds of a `say` between slashes, each with its stress mark.
    pub(crate) fn sounds<'r>(&self, say: &'r str) -> Option<Vec<&'r str>> {
        let mut rest = say.strip_prefix('/')?.strip_suffix('/')?;
        let mut sounds = Vec::new();
        while !rest.is_empty() {
            let bare = unstressed(rest);
            let symbol = self.symbols.iter().find(|s| bare.starts_with(**s))?;
            let (sound, after) = rest.split_at_checked(rest.len() - bare.len() + symbol.len())?;
            sounds.push(sound);
            rest = after;
        }
        Some(sounds)
    }

    fn steps(&self, word: &str, sounds: &[&str]) -> Steps {
        let end = (word.len(), sounds.len());
        let mut steps = Steps::new();
        for (at, letter) in word.char_indices().rev() {
            let fits = self.fits(letter, word.get(at..).unwrap_or_default());
            for from in 0..=sounds.len() {
                let rest = sounds.get(from..).unwrap_or_default();
                let written = fits.iter().filter(|spelling| spelling.writes(rest));
                let step = cheapest(written.filter_map(|s| s.step((at, from), end, &steps)));
                steps.extend(step.map(|step| ((at, from), step)));
            }
        }
        steps
    }

    /// The spellings whose letters start `rest`, which starts with `letter`.
    fn fits(&self, letter: char, rest: &str) -> Vec<&Spelling> {
        let spellings = self.spellings.get(&letter).into_iter().flatten();
        spellings
            .filter(|spelling| rest.starts_with(&spelling.letters))
            .collect()
    }
}

fn cheapest(steps: impl Iterator<Item = Step>) -> Option<Step> {
    steps.min_by_key(|step| (step.cost, Reverse(step.letters)))
}

/// The letters and sounds of each reading of a table, with `extra`.
fn read(
    table: &Readings,
    extra: usize,
) -> impl Iterator<Item = (&String, &Spanned<String>, usize)> {
    table.iter().flat_map(move |(letters, readings)| {
        let sounds = readings.keys();
        sounds.map(move |sounds| (letters, sounds, extra))
    })
}

/// The first of `letters`, or what is wrong with the reading.
fn first_letter(letters: &str, sounds: &str, symbols: &[&str]) -> Result<char, String> {
    let unknown = sounds
        .split_whitespace()
        .find(|sound| !symbols.contains(sound));
    if let Some(sound) = unknown {
        return Err(format!("`{letters}`: `{sound}` is not a sound"));
    }
    let first = letters.chars().next();
    first.ok_or_else(|| "a spelling needs letters".to_string())
}

fn line_of(text: &str, key: &Spanned<String>) -> usize {
    let before = text.get(..key.span().start).unwrap_or_default();
    before.matches('\n').count() + 1
}

impl Spelling {
    fn new(letters: &str, sounds: &str, extra: usize) -> Self {
        let sounds: Vec<_> = sounds.split_whitespace().map(str::to_string).collect();
        Self {
            letters: letters.to_string(),
            cost: extra + if sounds.is_empty() { SILENT } else { SOUNDED },
            sounds,
        }
    }

    /// Whether the sounds of the spelling start `sounds`.
    fn writes(&self, sounds: &[&str]) -> bool {
        let heard = sounds.iter().map(|sound| unstressed(sound));
        self.sounds.len() <= sounds.len() && self.sounds.iter().zip(heard).all(|(a, b)| a == b)
    }

    /// The step that takes this spelling at `at`, if the rest reaches `end`.
    fn step(&self, at: (usize, usize), end: (usize, usize), steps: &Steps) -> Option<Step> {
        let (letters, sounds) = (self.letters.len(), self.sounds.len());
        let next = (at.0 + letters, at.1 + sounds);
        let rest = match steps.get(&next) {
            Some(step) => step.cost,
            None if next == end => 0,
            None => return None,
        };
        Some(Step {
            cost: rest + self.cost,
            letters,
            sounds,
        })
    }
}

/// How many rows of the lists there are, and those that are not aligned.
struct Report {
    rows: usize,
    unaligned: Vec<String>,
}

impl Report {
    fn new(aligner: &Aligner, lists: &[String]) -> Self {
        let unaligned = rows(lists).filter(|(word, say)| aligner.align(word, say).is_none());
        Self {
            rows: rows(lists).count(),
            unaligned: unaligned
                .map(|(word, say)| format!("{word} {say}"))
                .collect(),
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (rows, unaligned) = (self.rows, self.unaligned.len());
        let share = 100.0 * unaligned as f64 / rows.max(1) as f64;
        writeln!(f, "{rows} rows, {unaligned} not aligned ({share:.2}%)")?;
        let apart = unaligned.div_ceil(EXAMPLES).max(1);
        let mut shown = self.unaligned.iter().step_by(apart);
        shown.try_for_each(|row| writeln!(f, "  {row}"))
    }
}

/// The IPA of line `at`, counted from 0, of the symbol table, or an error
/// naming the file and the line when the line has no tab.
fn ipa((at, line): (usize, &str)) -> Result<&str, String> {
    let fault = || format!("{SYMBOLS_PATH}:{}: no tab before the IPA", at + 1);
    line.split_once('\t').map(|(_, ipa)| ipa).ok_or_else(fault)
}

pub(crate) fn unstressed(sound: &str) -> &str {
    sound.trim_start_matches(STRESS)
}

/// The links as `letters=sounds`, with `∅` for the sounds of silent letters.
fn written(links: &[Link<'_>]) -> String {
    let link = |link: &Link<'_>| match link.sounds.concat() {
        sounds if sounds.is_empty() => format!("{}=∅", link.letters),
        sounds => format!("{}={sounds}", link.letters),
    };
    links.iter().map(link).collect::<Vec<_>>().join(" ")
}

/// The `written` and `say` of each row of the lists.
pub(crate) fn rows(lists: &[String]) -> impl Iterator<Item = (&str, &str)> {
    let lines = lists.iter().flat_map(|list| list.lines().skip(1));
    lines.filter_map(|line| {
        let mut cells = line.split('\t');
        cells.next().zip(cells.next())
    })
}

pub(crate) fn lists() -> Result<Vec<String>, Box<dyn Error>> {
    let text = |path| fs::read_to_string(root().join(path)).map_err(|e| format!("{path}: {e}"));
    let read = |path| Ok(checked(path, text(path)?)?);
    LISTS.into_iter().map(read).collect()
}

/// The `list` read from `path`, or an error naming the first row after the
/// header that has no tab between the word and its sounds.
fn checked(path: &str, list: String) -> Result<String, String> {
    let mut rows = list.lines().enumerate().skip(1);
    let fault = |(at, _)| format!("{path}:{}: a row needs a word and its sounds", at + 1);
    match rows.find(|(_, row)| !row.contains('\t')) {
        Some(row) => Err(fault(row)),
        None => Ok(list),
    }
}

/// One line for each row of `word`, with its links.
fn word_report(aligner: &Aligner, lists: &[String], word: &str) -> Result<String, String> {
    let row = |(word, say)| {
        let links = aligner.align(word, say).map(|links| written(&links));
        let links = links.unwrap_or_else(|| "not aligned".to_string());
        format!("{word} {say} {links}\n")
    };
    let report: String = rows(lists).filter(|row| row.0 == word).map(row).collect();
    if report.is_empty() {
        return Err(format!("`{word}`: not in the word list"));
    }
    Ok(report)
}

pub fn run(words: &[String]) -> Result<(), Box<dyn Error>> {
    let (aligner, lists) = (Aligner::american()?, lists()?);
    let report = if words.is_empty() {
        Report::new(&aligner, &lists).to_string()
    } else {
        let reports = words.iter().map(|word| word_report(&aligner, &lists, word));
        reports.collect::<Result<String, _>>()?
    };
    write!(io::stdout(), "{report}")?;
    Ok(())
}

#[cfg(test)]
mod tests;
