//! Word lists, and how a listed word is read.

use std::borrow::Cow;
use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use crate::draft::{self, Sound};
use crate::fold::{fold, FoldTable};
use crate::load::format::Manifest;
use crate::load::{LoadError, Pack, Sounds};
use crate::part::{self, is_single, Pieces};
use crate::token::{is_letter, TokenFormat};
use crate::when::{Around, When, MAX_WHEN_CHARS};
use crate::{Part, Phonemizer};

/// File name of the word list of a pack.
pub(crate) const WORD_LIST: &str = "words.tsv";
/// The word lists of a pack, in the order they are read.
pub(crate) const WORD_LISTS: [&str; 2] = [WORD_LIST, "volunteers.tsv"];
const HEADER: &str = "written\tsay\tnote";
const HEADER_WHEN: &str = "written\tsay\tnote\twhen";
const MAX_WRITTEN_CHARS: usize = 64;
pub(crate) const MAX_SAY_CHARS: usize = 128;

/// A parsed word list. [`Phonemizer::parse_lexicon`] makes one.
#[non_exhaustive]
#[derive(Debug, Clone, Default)]
pub struct Lexicon {
    exact: HashMap<String, Entry>,
    folded: HashMap<String, Entry>,
    table: FoldTable,
}

/// The readings of one written word, in the order they were read.
#[derive(Debug, Clone, Default)]
struct Entry {
    readings: Vec<Reading>,
    slots: HashMap<When, Slot>,
    always: Option<Place>,
}

/// A line of a word list.
#[derive(Debug, Clone, Copy)]
struct Place {
    list: &'static str,
    line: usize,
}

/// Where the reading of one condition is in its file and in its entry.
#[derive(Debug, Clone, Copy)]
struct Slot {
    place: Place,
    at: usize,
}

#[derive(Debug, Clone)]
struct Reading {
    place: Place,
    when: When,
    say: Say,
}

impl Entry {
    /// The first reading whose condition holds.
    fn pick(&self, around: Around<'_>) -> Option<&Say> {
        let held = around
            .conditions()
            .filter_map(|terms| self.slots.get(&terms.to_when()));
        let first = held.min_by_key(|slot| slot.at)?;
        self.readings.get(first.at).map(|reading| &reading.say)
    }

    fn add(&mut self, written: &str, reading: Reading) -> Result<(), String> {
        if let Some(first) = self.slots.get(&reading.when) {
            let always = reading.when.always();
            return Err(listed_twice(written, first.place, reading.place, always));
        }
        if let Some(first) = self.always {
            return Err(shadowed(written, first, reading.place));
        }
        self.always = reading.when.always().then_some(reading.place);
        let slot = Slot {
            place: reading.place,
            at: self.readings.len(),
        };
        self.slots.insert(reading.when.clone(), slot);
        self.readings.push(reading);
        Ok(())
    }
}

/// A line of a word list that does not parse.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexiconError {
    /// Line at fault, counted from 1.
    pub line: usize,
    /// What is wrong.
    pub message: String,
}

impl LexiconError {
    /// A fault on `line`, counted from 1.
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        let message = message.into();
        Self { line, message }
    }
}

impl fmt::Display for LexiconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl Error for LexiconError {}

/// A word list that uses a symbol or a letter the engine does not have.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignSymbol {
    /// The first missing IPA symbol in code point order. Without one, a letter
    /// or digit of a respelling that the engine cannot read.
    pub symbol: String,
}

impl fmt::Display for ForeignSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let symbol = &self.symbol;
        write!(f, "the word list uses `{symbol}`, which the engine lacks")
    }
}

impl Error for ForeignSymbol {}

#[derive(Debug, Clone)]
pub(crate) enum Say {
    Respelling(String),
    /// One part for each space-separated group of the IPA.
    Phonemes(Vec<Part>),
}

impl Say {
    /// The symbols of an IPA entry.
    pub(crate) fn symbols(&self) -> impl Iterator<Item = &str> {
        let parts = match self {
            Self::Phonemes(parts) => parts.as_slice(),
            Self::Respelling(_) => &[],
        };
        let phonemes = parts.iter().flat_map(|part| &part.phonemes);
        phonemes.map(|phoneme| phoneme.symbol.as_str())
    }
}

/// One reading of a table of a compiled list.
#[derive(Debug, Clone)]
pub(crate) struct Listed {
    pub(crate) key: String,
    pub(crate) when: When,
    /// The place of the reading among those of its key in the lists.
    pub(crate) rank: usize,
    pub(crate) say: Say,
}

/// The readings of one table in the byte order of their keys, and those of a
/// key in the order of their conditions.
pub(crate) type Sorted = Vec<Listed>;

fn sorted(table: HashMap<String, Entry>) -> Sorted {
    let readings = table.into_iter().flat_map(|(key, entry)| {
        let ranked = entry.readings.into_iter().enumerate();
        ranked.map(move |(rank, r)| Listed {
            key: key.clone(),
            when: r.when,
            rank,
            say: r.say,
        })
    });
    let mut readings: Vec<_> = readings.collect();
    readings.sort_by(|a, b| a.key.cmp(&b.key).then_with(|| a.when.cmp(&b.when)));
    readings
}

impl Lexicon {
    /// A capitalized entry matches its spelling only, another by folded form.
    /// An entry none of whose readings holds is skipped, and the lookup falls
    /// back to the folded entry.
    pub(crate) fn lookup(&self, written: &str, around: &Around<'_>) -> Option<&Say> {
        let around = around.folded(&self.table);
        let exact = self.exact.get(&spelling(written, &self.table));
        let exact = exact.and_then(|entry| entry.pick(around.around()));
        exact.or_else(|| {
            let folded = self.folded.get(&fold(written, &self.table));
            folded.and_then(|entry| entry.pick(around.around()))
        })
    }

    fn says(&self) -> impl Iterator<Item = &Say> {
        let entries = self.exact.values().chain(self.folded.values());
        entries.flat_map(|entry| entry.readings.iter().map(|reading| &reading.say))
    }

    /// The texts of the respelling entries.
    fn respellings(&self) -> impl Iterator<Item = &str> {
        self.says().filter_map(|say| match say {
            Say::Respelling(text) => Some(text.as_str()),
            Say::Phonemes(_) => None,
        })
    }

    /// The symbols of the IPA entries.
    fn symbols(&self) -> impl Iterator<Item = &str> {
        self.says().flat_map(Say::symbols)
    }

    /// The exact and the folded entries, each in key order.
    pub(crate) fn into_sorted(self) -> (Sorted, Sorted) {
        (sorted(self.exact), sorted(self.folded))
    }

    fn add(&mut self, written: &str, reading: Reading) -> Result<(), String> {
        let (map, key) = if written.chars().any(char::is_uppercase) {
            (&mut self.exact, spelling(written, &self.table))
        } else {
            (&mut self.folded, fold(written, &self.table))
        };
        map.entry(key).or_default().add(written, reading)
    }
}

fn listed_twice(written: &str, first: Place, second: Place, always: bool) -> String {
    let same = if always {
        ""
    } else {
        " with the same condition"
    };
    let Place { list, line } = first;
    if list == second.list {
        return format!("`{written}` is already on line {line}{same}");
    }
    let (other, at) = (second.list, second.line);
    format!("`{written}` on line {at} of {other} is already on line {line} of {list}{same}")
}

fn shadowed(written: &str, first: Place, second: Place) -> String {
    let Place { list, line } = first;
    let holds = format!("`{written}` has a reading on line {line}");
    if list == second.list {
        return format!("{holds} that always holds, so this one is never used");
    }
    let (other, at) = (second.list, second.line);
    format!("{holds} of {list} that always holds, so the one on line {at} of {other} is never used")
}

/// Composed, with each character that is no letter or combining mark as
/// folding writes it, so that both apostrophes of
/// a pack are one.
pub(crate) fn spelling(written: &str, table: &FoldTable) -> String {
    written.nfc().map(|c| unified(c, table)).collect()
}

fn unified(c: char, table: &FoldTable) -> String {
    let own = c.to_string();
    let folded = fold(&own, table);
    if c.is_alphabetic() || is_combining_mark(c) || folded.is_empty() {
        own
    } else {
        folded
    }
}

/// Adds the rows of `source`, the text of `list`, to `lexicon` and returns
/// every faulty line.
fn read_into(
    lexicon: &mut Lexicon,
    (list, source): (&'static str, &str),
    sounds: &Sounds<'_>,
    format: &TokenFormat,
) -> Vec<LexiconError> {
    let mut lines = (1..).zip(source.lines());
    let header = header(lines.next());
    let mut errors: Vec<_> = header.as_ref().err().cloned().into_iter().collect();
    let reader = Reader {
        list,
        sounds,
        format,
        conditions: header.ok(),
    };
    let rows = lines.filter(|(_, row)| !row.trim().is_empty());
    errors.extend(rows.filter_map(|row| row_fault(row, &reader, lexicon)));
    errors
}

/// What a row is read against.
struct Reader<'a> {
    list: &'static str,
    sounds: &'a Sounds<'a>,
    format: &'a TokenFormat,
    /// Whether the header has a `when` column, and none for a faulty header.
    conditions: Option<bool>,
}

/// Adds the row to `lexicon`, or says why it cannot. Under a faulty header the
/// row is checked without its condition and not added.
fn row_fault(
    (line, row): (usize, &str),
    reader: &Reader<'_>,
    lexicon: &mut Lexicon,
) -> Option<LexiconError> {
    let read = columns(row, reader);
    let place = Place {
        list: reader.list,
        line,
    };
    let added = read.and_then(|(written, when, say)| match reader.conditions {
        Some(_) => lexicon.add(written, Reading { place, when, say }),
        None => Ok(()),
    });
    added.err().map(|message| LexiconError { line, message })
}

/// Whether the header has a `when` column, or why it is not a header.
fn header(first: Option<(usize, &str)>) -> Result<bool, LexiconError> {
    let header = first.map(|(_, line)| line.trim_start_matches('\u{feff}'));
    match header {
        Some(HEADER) => Ok(false),
        Some(HEADER_WHEN) => Ok(true),
        _ => Err(LexiconError {
            line: 1,
            message: "the first line must be `written`, `say`, `note`, separated by tabs".into(),
        }),
    }
}

fn columns<'r>(row: &'r str, reader: &Reader<'_>) -> Result<(&'r str, When, Say), String> {
    let width = if reader.conditions == Some(false) {
        3
    } else {
        4
    };
    let cells: Vec<&str> = row.split('\t').take(width + 1).collect();
    let (Some(&written), Some(&say), true) = (cells.first(), cells.get(1), cells.len() <= width)
    else {
        return Err("expected `written`, `say` and an optional note, separated by tabs".into());
    };
    check_written(written, reader.format)?;
    let when = reader.conditions.and(cells.get(3).copied());
    let when = condition(when.unwrap_or_default(), reader)?;
    let say = read_say(say, reader.sounds, reader.format.fold_table())?;
    Ok((written, when, say))
}

fn condition(column: &str, reader: &Reader<'_>) -> Result<When, String> {
    check_length("when", column, MAX_WHEN_CHARS)?;
    let table = reader.format.fold_table();
    let word = |text: &str| {
        let checked = check_written(text, reader.format);
        checked.map_err(|why| why.replace("`written`", "a word of `when`"))?;
        Ok(fold(&reader.format.spoken(text), table))
    };
    let when = When::parse(column, word)?;
    when.fault().map_or(Ok(when), Err)
}

pub(crate) fn check_length(column: &str, text: &str, max: usize) -> Result<(), String> {
    match text.chars().nth(max) {
        Some(_) => Err(format!("`{column}` is longer than {max} characters")),
        None => Ok(()),
    }
}

fn check_written(written: &str, format: &TokenFormat) -> Result<(), String> {
    check_length("written", written, MAX_WRITTEN_CHARS)?;
    if is_word(written, format) {
        Ok(())
    } else {
        Err("`written` is not one word of letters of the language".into())
    }
}

/// Letters that folding keeps, with a joiner it keeps between two of them.
fn is_word(written: &str, format: &TokenFormat) -> bool {
    let mut chars = written.nfc().peekable();
    let mut after_letter = false;
    while let Some(c) = chars.next() {
        let letter = is_letter(c) || (after_letter && is_combining_mark(c));
        let next = chars.peek();
        let joint = after_letter && format.joins(c) && next.is_some_and(|&n| is_letter(n));
        if !(letter || joint) || fold(&c.to_string(), format.fold_table()).is_empty() {
            return false;
        }
        after_letter = letter;
    }
    !written.is_empty()
}

pub(crate) fn read_say(say: &str, sounds: &Sounds<'_>, table: &FoldTable) -> Result<Say, String> {
    check_length("say", say, MAX_SAY_CHARS)?;
    if let Some(rest) = say.strip_prefix('/') {
        let ipa = rest.strip_suffix('/');
        let ipa = ipa.ok_or("`say` starts with `/` but does not end with one")?;
        phonemes(ipa, sounds)
    } else {
        respelling(say, table)
    }
}

fn respelling(say: &str, table: &FoldTable) -> Result<Say, String> {
    match respelling_fault(say, table) {
        Some(fault) => Err(fault),
        None => Ok(Say::Respelling(say.to_string())),
    }
}

pub(crate) fn respelling_fault(say: &str, table: &FoldTable) -> Option<String> {
    if say.trim().is_empty() {
        Some("`say` is empty".into())
    } else if say.contains('/') {
        Some("`say` has a `/` but is not IPA, which starts and ends with one".into())
    } else if let Some(lost) = lost_character(say, table) {
        Some(format!("`say` has `{lost}`, which the pack cannot read"))
    } else {
        let silent = !fold(say, table).chars().any(char::is_alphabetic);
        silent.then(|| "`say` has no letters of the language".into())
    }
}

/// The first letter or digit that folding drops.
fn lost_character(say: &str, table: &FoldTable) -> Option<char> {
    say.nfc()
        .find(|c| c.is_alphanumeric() && fold(&c.to_string(), table).is_empty())
}

fn phonemes(ipa: &str, sounds: &Sounds<'_>) -> Result<Say, String> {
    let groups = ipa.split_whitespace().map(|group| sounds.segment(group));
    let parts = groups.map(|read| read.map(|phonemes| Part { phonemes }));
    let parts: Result<Vec<Part>, _> = parts.collect();
    let parts = parts.map_err(|fault| format!("bad IPA `/{ipa}/`: {fault}"))?;
    if parts.is_empty() {
        return Err("`say` has no phonemes".into());
    }
    Ok(Say::Phonemes(parts))
}

/// `stem` with the letters of `written` for as long as the two fold alike, so
/// that a capitalized entry still matches it. `written` is compared in NFC form,
/// and one of its letters may fold to several letters of `stem`.
fn cased(written: &str, stem: &str, table: &FoldTable) -> String {
    let (mut cased, mut rest) = (String::new(), stem);
    for letter in written.nfc() {
        let folded = fold(letter.encode_utf8(&mut [0; 4]), table);
        let after = rest.strip_prefix(&folded).filter(|_| !folded.is_empty());
        let Some(after) = after else { break };
        cased.push(letter);
        rest = after;
    }
    cased + rest
}

/// The word lists that `manifest` declares, in the order they are read.
pub(crate) fn declared_lists(manifest: &Manifest) -> impl Iterator<Item = &'static str> + '_ {
    let declares = |list: &&str| manifest.data.iter().any(|e| e.file.get_ref() == list);
    WORD_LISTS.into_iter().filter(declares)
}

impl Phonemizer {
    /// Parses a word list: the header `written`, `say`, `note` and optionally
    /// `when`, then one reading per line, separated by tabs. A `say` between
    /// slashes is IPA. Any other `say` is a respelling and holds no slash. A
    /// word may have several readings, each with its own `when`. Every faulty
    /// line is reported. Under a faulty header the conditions and the repeated
    /// words are not checked.
    pub fn parse_lexicon(&self, source: &str) -> Result<Lexicon, Vec<LexiconError>> {
        let mut lexicon = self.empty_lexicon();
        let errors = self.read_list(&mut lexicon, (WORD_LIST, source));
        errors.is_empty().then_some(lexicon).ok_or(errors)
    }

    /// The lists that `manifest` declares, read as one, with every fault of
    /// each.
    pub(crate) fn pack_lexicon(
        &self,
        manifest: &Manifest,
        pack: &Pack<'_>,
    ) -> Result<Lexicon, Vec<LoadError>> {
        let mut lexicon = self.empty_lexicon();
        let lists = declared_lists(manifest);
        let errors = lists.flat_map(|list| self.pack_list(&mut lexicon, list, pack));
        let errors: Vec<_> = errors.collect();
        errors.is_empty().then_some(lexicon).ok_or(errors)
    }

    fn pack_list(
        &self,
        lexicon: &mut Lexicon,
        list: &'static str,
        pack: &Pack<'_>,
    ) -> Vec<LoadError> {
        let source = match pack.text(list) {
            Ok(source) => source,
            Err(error) => return vec![error],
        };
        let faults = self.read_list(lexicon, (list, source)).into_iter();
        let named = faults.map(|fault| LoadError::new(list, fault.line, fault.message));
        named.collect()
    }

    fn empty_lexicon(&self) -> Lexicon {
        Lexicon {
            table: self.format().fold_table().clone(),
            ..Lexicon::default()
        }
    }

    fn read_list(&self, lexicon: &mut Lexicon, list: (&'static str, &str)) -> Vec<LexiconError> {
        let inventory = self.inventory();
        read_into(lexicon, list, &Sounds::new(&inventory), self.format())
    }

    /// Reads words as `lexicon` lists them, before the word list of the pack.
    /// It replaces an earlier caller list. A suffixed word that neither list has
    /// says the entry of its stem and the ending.
    ///
    /// Another engine may have parsed `lexicon`. It is refused when an IPA
    /// entry uses a symbol that this engine's inventory lacks, or a respelling
    /// has a letter or digit that this engine cannot read. The list keeps
    /// matching written words by the letter folding of the engine that parsed
    /// it.
    pub fn with_lexicon(mut self, lexicon: Lexicon) -> Result<Self, ForeignSymbol> {
        match self.foreign_symbol(&lexicon) {
            Some(symbol) => Err(ForeignSymbol { symbol }),
            None => {
                self.caller = lexicon;
                Ok(self)
            }
        }
    }

    fn foreign_symbol(&self, lexicon: &Lexicon) -> Option<String> {
        let inventory = self.inventory();
        let sounds = Sounds::new(&inventory);
        let foreign = lexicon.symbols().filter(|symbol| !sounds.has(symbol));
        let table = self.format().fold_table();
        let respellings = lexicon.respellings();
        let lost = respellings.filter_map(|say| lost_character(say, table));
        let symbol = foreign.min().map(str::to_string);
        symbol.or_else(|| lost.min().map(String::from))
    }

    /// The parts of a whole token that the caller lists.
    pub(crate) fn listed(
        &self,
        token: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Option<Vec<Vec<Sound>>> {
        let say = self.caller.lookup(token, around)?;
        Some(self.say(say, clause_final))
    }

    /// The parts of one hyphen piece of a word: those of its entry, else those
    /// of its stem's entry with the ending, else those of each camel part.
    pub(crate) fn hyphen_piece(
        &self,
        piece: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Vec<Vec<Sound>> {
        let listed = self.listed(piece, clause_final, around);
        let listed = listed.or_else(|| self.pack_listed(piece, clause_final, around));
        let sounds = |part: &str| self.sounds(part, clause_final, around);
        listed.unwrap_or_else(|| part::read(piece, self.format().camel_split, sounds))
    }

    /// The parts of a whole hyphen piece that the pack lists, or whose stem a
    /// list has. None for one with a camel part that the caller lists.
    pub(crate) fn pack_listed(
        &self,
        piece: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Option<Vec<Vec<Sound>>> {
        let word = self.pack_listed_read(piece, clause_final, around);
        word.map(|parts| self.rewritten(parts))
    }

    /// The pack's listed reading of `piece`, as [`Self::pack_listed`] gives it
    /// but before the `sounds` passes rewrite it.
    pub(crate) fn pack_listed_read(
        &self,
        piece: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Option<Vec<Pieces>> {
        if self.caller_lists_part(piece, around) {
            return None;
        }
        let word = self.pack_entry(piece, clause_final, around);
        word.or_else(|| self.by_stem(piece, |stem| self.entry(stem, clause_final, around)))
    }

    fn caller_lists_part(&self, piece: &str, around: &Around<'_>) -> bool {
        let parts = part::parts(piece, self.format().camel_split);
        let mut parts = parts.into_iter().flatten();
        parts.any(|part| self.caller.lookup(part, around).is_some())
    }

    /// Whether one entry, not that of a stem, reads all of a hyphen piece: a
    /// caller entry, or a pack entry that no caller-listed camel part sets
    /// aside.
    pub(crate) fn listed_whole(&self, piece: &str, around: &Around<'_>) -> bool {
        let pack = || {
            !self.caller_lists_part(piece, around)
                && self.pack_entry(piece, false, around).is_some()
        };
        self.listed(piece, false, around).is_some() || pack()
    }

    /// The parts of one camel part of a hyphen piece: its entry, else the entry
    /// of its stem with the ending, else those of the rules. Phonemes that the
    /// caller wrote for the whole camel part are never rewritten. A caller
    /// respelling, or a caller stem with an ending, is.
    pub(crate) fn sounds(
        &self,
        part: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Vec<Vec<Sound>> {
        if let Some(parts) = self.listed(part, clause_final, around) {
            return parts;
        }
        let stem = |stem: &str| self.entry(stem, clause_final, around);
        let word = self.pack_entry(part, clause_final, around);
        let word = word.or_else(|| self.by_stem(part, stem));
        self.rewritten(word.unwrap_or_else(|| self.by_rules(part, clause_final)))
    }

    /// [`Self::sounds`] without the caller list.
    pub(crate) fn pack_sounds(
        &self,
        piece: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Vec<Vec<Sound>> {
        self.rewritten(self.pack_read(piece, clause_final, around))
    }

    /// [`Self::pack_sounds`] before the sounds passes.
    pub(crate) fn pack_read(
        &self,
        piece: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Vec<Pieces> {
        let stem = |stem: &str| self.pack_entry(stem, clause_final, around);
        let word = self.pack_entry(piece, clause_final, around);
        let word = word.or_else(|| self.by_stem(piece, stem));
        word.unwrap_or_else(|| self.by_rules(piece, clause_final))
    }

    /// The entry of the caller list, else that of the pack list, before the
    /// sounds passes.
    pub(crate) fn entry(
        &self,
        word: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Option<Vec<Pieces>> {
        let caller = self.caller.lookup(word, around);
        let caller = caller.map(|say| self.read_say(say, clause_final));
        caller.or_else(|| self.pack_entry(word, clause_final, around))
    }

    fn pack_entry(
        &self,
        word: &str,
        clause_final: bool,
        around: &Around<'_>,
    ) -> Option<Vec<Pieces>> {
        let say = self.words.lookup(word, around)?;
        Some(self.read_say(&say, clause_final))
    }

    /// `word` as `find` reads its stem, with the ending of its suffix.
    fn by_stem(
        &self,
        word: &str,
        find: impl Fn(&str) -> Option<Vec<Pieces>>,
    ) -> Option<Vec<Pieces>> {
        let (suffix, stem) = self.suffix_split(word)?;
        let mut parts = find(&cased(word, &stem, self.format().fold_table()))?;
        let last = parts.last_mut()?;
        let ending = suffix.ending(last.iter().flatten().last());
        let mut piece = last.pop().unwrap_or_default();
        piece.extend(ending);
        last.push(piece);
        Some(parts)
    }

    /// What the caller wrote: phonemes that stay as they are, a respelling
    /// after the sounds passes that read single words.
    pub(crate) fn say(&self, say: &Say, clause_final: bool) -> Vec<Vec<Sound>> {
        match say {
            Say::Phonemes(parts) => draft::fixed(parts.clone()),
            Say::Respelling(text) => self.rewritten(self.respelled(text, clause_final)),
        }
    }

    fn read_say(&self, say: &Say, clause_final: bool) -> Vec<Pieces> {
        match say {
            Say::Phonemes(parts) => part::whole(parts.clone()),
            Say::Respelling(text) => self.respelled(text, clause_final),
        }
    }

    fn respelled(&self, text: &str, clause_final: bool) -> Vec<Pieces> {
        let camel_split = self.format().camel_split;
        let words = text.split_whitespace().map(|w| self.format().spoken(w));
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        let lone = words.len() == 1;
        let has_parts = |word: &&String| !part::parts(word, camel_split).is_empty();
        let read = |spoken: &String| {
            let last = lone && is_single(spoken, camel_split);
            let sounds = |piece: &str| self.respelled_piece(piece, clause_final && last);
            part::by_hyphen(spoken, sounds)
        };
        words.iter().filter(has_parts).flat_map(read).collect()
    }

    /// The parts of one hyphen piece of a respelling: its fixed phonemes, else
    /// for each camel part its fixed phonemes or those of the rules.
    fn respelled_piece(&self, piece: &str, clause_final: bool) -> Vec<Pieces> {
        let by_rules = |part: &str| self.by_rules(part, clause_final);
        let sounds = |part: &str| self.fixed(part).unwrap_or_else(|| by_rules(part));
        let by_camel = || part::read(piece, self.format().camel_split, sounds);
        self.fixed(piece).unwrap_or_else(by_camel)
    }

    /// The pack phonemes of `word`, or of its stem with the ending. An entry
    /// that is a respelling does not count, so none leads to another.
    fn fixed(&self, word: &str) -> Option<Vec<Pieces>> {
        let whole = self.pack_phonemes(word);
        whole.or_else(|| self.by_stem(word, |stem| self.pack_phonemes(stem)))
    }

    fn pack_phonemes(&self, word: &str) -> Option<Vec<Pieces>> {
        match self
            .words
            .lookup(word, &Around::default())
            .map(Cow::into_owned)
        {
            Some(Say::Phonemes(parts)) => Some(part::whole(parts)),
            _ => None,
        }
    }

    fn by_rules(&self, piece: &str, clause_final: bool) -> Vec<Pieces> {
        let spelled = self.spelled(piece);
        let phonemes = spelled.unwrap_or_else(|| self.stressed(piece, clause_final).0);
        vec![vec![phonemes]]
    }
}
