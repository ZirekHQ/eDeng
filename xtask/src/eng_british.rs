//! `cargo xtask eng-gb-words` writes the British word list from the American
//! one.

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, Write};

use edeng::{LexiconError, Phonemizer};
use serde::Deserialize;
use toml::Spanned;

use crate::eng_align::{self, unstressed, Aligner, LISTS};
use crate::eng_words::{refusals, Current};
use crate::schema::root;

mod spelling;

use spelling::Spellings;

const RULES: &str = include_str!("eng_british/rules.toml");
const RULES_PATH: &str = "xtask/src/eng_british/rules.toml";
const MANIFEST: &str = "crates/edeng-eng-gb/pack/language.toml";
const LIST: &str = "crates/edeng-eng-gb/pack/words.tsv";
const HEADER: &str = "written\tsay\tnote\twhen";
const END: &str = "$";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    licence: Spanned<String>,
    source: Spanned<String>,
    /// Each `say` that takes no stress mark.
    reduced: Vec<String>,
    /// Sets of American sounds that a rule names as `@<class>`.
    classes: BTreeMap<String, Vec<String>>,
    rule: Vec<Spanned<Rule>>,
}

/// How one American sound converts. An empty condition holds everywhere.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    sound: Vec<String>,
    #[serde(default)]
    letters: Vec<String>,
    #[serde(default)]
    after_letters: Vec<String>,
    #[serde(default)]
    after: Vec<String>,
    #[serde(default)]
    before: Vec<Vec<String>>,
    #[serde(default)]
    stress: Vec<String>,
    #[serde(default)]
    begins: Vec<String>,
    #[serde(default)]
    rest: Vec<String>,
    #[serde(default)]
    stem: bool,
    #[serde(default)]
    onset: String,
    say: String,
    examples: Vec<[String; 2]>,
}

/// A sound of an American row.
struct Heard<'r> {
    mark: &'r str,
    sound: &'r str,
    /// The letters that wrote the sound, or "" when the row is not aligned.
    letters: &'r str,
    /// Where `letters` end in the word.
    end: Option<usize>,
}

/// A word and its sounds.
struct Word<'r> {
    written: &'r str,
    heard: Vec<Heard<'r>>,
}

/// The American `say` of each word, without its slashes.
type Listed<'l> = HashMap<&'l str, &'l str>;

struct Converter<'l> {
    aligner: Aligner,
    rules: Vec<Rule>,
    reduced: Vec<String>,
    listed: Listed<'l>,
}

type Rows = BTreeMap<Key, Row>;
/// The word of a row, whether it has no condition, and its condition, so that
/// the rows of a word with a condition come first.
type Key = (String, bool, String);

/// A row of the British list and the row of a committed list that it comes from.
#[derive(Clone)]
struct Row {
    text: String,
    place: Place,
}

impl Row {
    fn with_text(&self, text: String) -> Self {
        Self { text, ..*self }
    }
}

/// A line of a file, counted from 1.
#[derive(Clone, Copy)]
struct Place {
    path: &'static str,
    line: usize,
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.path, self.line)
    }
}

impl File {
    /// The rules with each `@<class>` replaced by its sounds, and the `reduced`
    /// list. An error names the line of the rule.
    fn read(text: &str) -> Result<(Vec<Rule>, Vec<String>), String> {
        let file: Self = toml::from_str(text).map_err(|e| format!("{RULES_PATH}: {e}"))?;
        credited(RULES_PATH, text, &file.licence, &file.source)?;
        let rules = file.rule.into_iter().map(|rule| {
            let line = line_of(text, &rule);
            let rule = rule.into_inner().expanded(&file.classes);
            rule.map_err(|e| format!("{RULES_PATH}:{line}: {e}"))
        });
        Ok((rules.collect::<Result<_, _>>()?, file.reduced))
    }
}

impl Rule {
    fn expanded(mut self, classes: &BTreeMap<String, Vec<String>>) -> Result<Self, String> {
        self.after = expand(&self.after, classes)?;
        let before = self.before.iter().map(|sounds| expand(sounds, classes));
        self.before = before.collect::<Result<_, _>>()?;
        if let Some(class) = self.sound.iter().find(|sound| sound.starts_with('@')) {
            return Err(format!("`sound` takes no class, but has `{class}`"));
        }
        if self.examples.is_empty() {
            return Err("the rule has no example".to_string());
        }
        Ok(self)
    }

    fn fits(&self, word: &Word<'_>, at: usize, listed: &Listed<'_>) -> bool {
        word.heard
            .get(at)
            .is_some_and(|heard| self.takes(heard) && self.follows(word, at))
            && self.precedes(word, at)
            && self.spells(word, at)
            && (!self.stem || word.has_stem(at, listed))
    }

    fn takes(&self, heard: &Heard<'_>) -> bool {
        holds(&self.sound, heard.sound)
            && allows(&self.letters, heard.letters)
            && allows(&self.stress, heard.mark)
    }

    fn follows(&self, word: &Word<'_>, at: usize) -> bool {
        let before = at.checked_sub(1).and_then(|at| word.heard.get(at));
        let (sound, letters) = before.map_or(("", ""), |heard| (heard.sound, heard.letters));
        allows(&self.after, sound) && allows(&self.after_letters, letters)
    }

    fn precedes(&self, word: &Word<'_>, at: usize) -> bool {
        let next = |ahead: usize| word.heard.get(at + ahead).map_or(END, |heard| heard.sound);
        let mut wanted = self.before.iter().zip(1..);
        wanted.all(|(sounds, ahead)| holds(sounds, next(ahead)))
    }

    fn spells(&self, word: &Word<'_>, at: usize) -> bool {
        let rest = word.rest(at).map(|rest| format!("{rest}{END}"));
        let goes_on = |text: &String| rest.as_ref().is_some_and(|rest| rest.starts_with(text));
        let whole = format!("{}{END}", word.written);
        let begins = |text: &String| whole.starts_with(text);
        (self.rest.is_empty() || self.rest.iter().any(goes_on))
            && (self.begins.is_empty() || self.begins.iter().any(begins))
    }

    /// The British sounds for a sound with the stress `mark`.
    fn said(&self, mark: &str, reduced: &[String]) -> String {
        let mark = if holds(reduced, &self.say) { "" } else { mark };
        format!("{}{mark}{}", self.onset, self.say)
    }
}

/// The line of `text` on which `value` starts, counted from 1.
fn line_of<T>(text: &str, value: &Spanned<T>) -> usize {
    let start = text.get(..value.span().start).unwrap_or_default();
    start.matches('\n').count() + 1
}

/// An error that names the line of a blank licence or source of a data file.
fn credited(
    path: &str,
    text: &str,
    licence: &Spanned<String>,
    source: &Spanned<String>,
) -> Result<(), String> {
    let mut keys = [("licence", licence), ("source", source)].into_iter();
    let blank = keys.find(|(_, value)| value.get_ref().trim().is_empty());
    blank.map_or(Ok(()), |(key, value)| {
        let line = line_of(text, value);
        Err(format!("{path}:{line}: `{key}` is empty"))
    })
}

fn expand(
    sounds: &[String],
    classes: &BTreeMap<String, Vec<String>>,
) -> Result<Vec<String>, String> {
    let members = |sound: &String| match sound.strip_prefix('@') {
        Some(class) => classes
            .get(class)
            .cloned()
            .ok_or_else(|| format!("no class `{class}`")),
        None => Ok(vec![sound.clone()]),
    };
    let sounds = sounds.iter().map(members).collect::<Result<Vec<_>, _>>()?;
    Ok(sounds.concat())
}

fn holds(list: &[String], text: &str) -> bool {
    list.iter().any(|item| item == text)
}

fn allows(list: &[String], text: &str) -> bool {
    list.is_empty() || holds(list, text)
}

impl<'r> Word<'r> {
    /// The sounds of a row with their letters, or without letters when the
    /// aligner cannot link them. `None` when `say` is not American phonemes.
    fn new(aligner: &Aligner, written: &'r str, say: &'r str) -> Option<Self> {
        let heard = match aligner.align(written, say) {
            Some(links) => {
                let mut end = 0;
                let linked = links.iter().flat_map(|link| {
                    end += link.letters.len();
                    let heard = move |sound: &&'r str| Heard::new(sound, link.letters, Some(end));
                    link.sounds.iter().map(heard).collect::<Vec<_>>()
                });
                linked.collect()
            }
            None => {
                let sounds = aligner.sounds(say)?.into_iter();
                sounds.map(|sound| Heard::new(sound, "", None)).collect()
            }
        };
        Some(Self { written, heard })
    }

    /// The letters after those of the sound at `at`.
    fn rest(&self, at: usize) -> Option<&'r str> {
        self.written.get(self.heard.get(at)?.end?..)
    }

    /// Whether the word up to the letters of the sound at `at` is a listed word
    /// that ends in the sound, also when its last letter is doubled here.
    fn has_stem(&self, at: usize, listed: &Listed<'_>) -> bool {
        let Some(heard) = self.heard.get(at) else {
            return false;
        };
        let stem = heard.end.and_then(|end| self.written.get(..end));
        let single = stem.and_then(undoubled);
        let ends = |stem: &str| listed.get(stem).is_some_and(|s| s.ends_with(heard.sound));
        [stem, single].into_iter().flatten().any(ends)
    }
}

/// `word` without its last letter, if the letter before it is the same.
fn undoubled(word: &str) -> Option<&str> {
    let mut letters = word.char_indices().rev();
    let ((at, last), (_, before)) = (letters.next()?, letters.next()?);
    (last == before).then(|| word.get(..at)).flatten()
}

impl<'r> Heard<'r> {
    fn new(marked: &'r str, letters: &'r str, end: Option<usize>) -> Self {
        let sound = unstressed(marked);
        Self {
            mark: marked.strip_suffix(sound).unwrap_or_default(),
            sound,
            letters,
            end,
        }
    }
}

impl<'l> Converter<'l> {
    fn new(rules: &str, lists: &'l [String]) -> Result<Self, String> {
        let (rules, reduced) = File::read(rules)?;
        let listed = eng_align::rows(lists).map(|(word, say)| (word, say.trim_matches('/')));
        Ok(Self {
            aligner: Aligner::american()?,
            rules,
            reduced,
            listed: listed.collect(),
        })
    }

    /// The British sounds of an American row, or `None` when `say` is not
    /// American phonemes between slashes.
    fn convert(&self, written: &str, say: &str) -> Option<String> {
        let word = Word::new(&self.aligner, written, say)?;
        let sound = |(at, heard): (usize, &Heard<'_>)| match self.rule(&word, at) {
            Some(rule) => rule.said(heard.mark, &self.reduced),
            None => format!("{}{}", heard.mark, heard.sound),
        };
        Some(word.heard.iter().enumerate().map(sound).collect())
    }

    fn rule(&self, word: &Word<'_>, at: usize) -> Option<&Rule> {
        let mut rules = self.rules.iter();
        rules.find(|rule| rule.fits(word, at, &self.listed))
    }

    /// The British row of each American one. `lists` holds the text of each of
    /// `LISTS`, in that order.
    fn rows(&self, lists: &[String]) -> Result<Rows, String> {
        let lists = LISTS.into_iter().zip(lists);
        let lines = lists.flat_map(|(path, list)| placed(path, list));
        lines.map(|(place, line)| self.row(place, line)).collect()
    }

    fn row(&self, place: Place, line: &str) -> Result<(Key, Row), String> {
        let (word, say, _, when) = cells(line);
        let said = self.convert(word, say);
        let fault = || format!("{place}: `{word}`: {say} is not American phonemes");
        let text = self::line(word, &format!("/{}/", said.ok_or_else(fault)?), when);
        Ok((key(word, when), Row { text, place }))
    }
}

/// The lines of `list` after its header, with their places in the file at `path`.
fn placed<'l>(path: &'static str, list: &'l str) -> impl Iterator<Item = (Place, &'l str)> {
    let lines = (1..).zip(list.lines()).skip(1);
    lines.map(move |(line, text)| (Place { path, line }, text))
}

fn cells(line: &str) -> (&str, &str, &str, &str) {
    let mut cells = line.split('\t');
    let mut next = || cells.next().unwrap_or_default();
    (next(), next(), next(), next())
}

/// A row without a note.
fn line(word: &str, say: &str, when: &str) -> String {
    let text = format!("{word}\t{say}\t\t{when}");
    text.trim_end_matches('\t').to_string()
}

fn key(word: &str, when: &str) -> Key {
    let when = condition(when);
    (word.to_string(), when.is_empty(), when)
}

/// The normal form of `when`: the same text for any order, case and spacing of
/// its terms.
fn condition(when: &str) -> String {
    let when = when.to_lowercase();
    let term = |term: &str| term.split('=').map(str::trim).collect::<Vec<_>>().join("=");
    let mut terms: Vec<_> = when.split(',').map(term).collect();
    terms.sort();
    terms.join(",")
}

/// The rows of the British list that have a note, also those of words that the
/// American lists lack. Two such rows of one word with the same condition are an
/// error.
fn noted(current: &str) -> Result<Rows, String> {
    if current.lines().next().is_some_and(|first| first != HEADER) {
        return Err(format!("{LIST}:1: the header is not `{HEADER}`"));
    }
    let mut noted = Rows::new();
    let rows = placed(LIST, current).map(|(place, text)| (place, text, cells(text)));
    for (place, text, (word, _, _, when)) in rows.filter(|(.., cells)| !cells.2.is_empty()) {
        let text = text.to_string();
        if let Some(first) = noted.insert(key(word, when), Row { text, place }) {
            return Err(repeated(word, place, first.place));
        }
    }
    Ok(noted)
}

fn repeated(word: &str, place: Place, first: Place) -> String {
    let line = first.line;
    format!("{place}: `{word}` has a noted row with the same condition on line {line}")
}

/// The British list of the American `lists`, with British spellings and with the
/// noted rows of `current` in place of theirs. A row that `engine` refuses is an
/// error, which names the committed row that it comes from.
fn converted(engine: &Phonemizer, lists: &[String], current: &str) -> Result<String, String> {
    let mut rows = Converter::new(RULES, lists)?.rows(lists)?;
    let noted = noted(current)?;
    rows.extend(noted.clone());
    let mut rows = Spellings::new()?.add(rows)?;
    rows.extend(noted);
    let rows = ordered(&rows);
    let lines = std::iter::once(HEADER).chain(rows.iter().map(|row| row.text.as_str()));
    let list: String = lines.flat_map(|line| [line, "\n"]).collect();
    match refusals(engine, &list).first() {
        Some((word, why)) => Err(refused(&rows, word, why)),
        None => Ok(list),
    }
}

/// The rows in the order of the list. Of the rows of a word with a condition, the
/// noted ones come first, then those made from noted rows, both in the order of
/// the committed list. The others follow in the order of their conditions, and the
/// row without a condition comes last.
fn ordered(rows: &Rows) -> Vec<&Row> {
    let mut ordered: Vec<_> = rows.iter().collect();
    ordered.sort_by_key(|((word, last, _), Row { text, place })| {
        let (_, _, note, _) = cells(text);
        let line = if place.path == LIST {
            place.line
        } else {
            usize::MAX
        };
        (word, *last, note.is_empty(), line)
    });
    ordered.into_iter().map(|(_, row)| row).collect()
}

/// The error for the `word` that the engine refuses on a line of the list that
/// `rows` make.
fn refused(rows: &[&Row], word: &str, why: &LexiconError) -> String {
    let row = why.line.checked_sub(2).and_then(|at| rows.get(at));
    let place = row.map_or_else(|| LIST.to_string(), |row| row.place.to_string());
    format!("{place}: `{word}`: {}", why.message)
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(root().join(path)).map_err(|e| format!("{path}: {e}"))
}

/// The British list as the American lists and the noted rows of `current` make
/// it.
fn remade(current: &str) -> Result<String, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named(MANIFEST, &read(MANIFEST)?)?;
    Ok(converted(&engine, &eng_align::lists()?, current)?)
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    if !args.is_empty() {
        return Err("usage: cargo xtask eng-gb-words".into());
    }
    let current = Current::read(root().join(LIST))?;
    let list = remade(&current.text)?;
    current.replace(&list)?;
    writeln!(io::stdout(), "{} rows", list.lines().count() - 1)?;
    Ok(())
}

#[cfg(test)]
mod tests;
