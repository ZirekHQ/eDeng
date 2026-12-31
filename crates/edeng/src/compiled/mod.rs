//! A pack word list in its compiled form, searched where it lies.

mod check;
mod fingerprint;
mod read;
mod respelling;
mod write;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ops::Range;

use self::read::{Cursor, Stored};
use crate::fold::{fold, FoldTable};
use crate::lexicon::{spelling, Lexicon, Say, Sorted, WORD_LIST, WORD_LISTS};
use crate::load::format::Manifest;
use crate::load::{LoadError, Pack, Sounds};
use crate::when::{Around, Terms};
use crate::{LexiconError, Phonemizer};

/// File name of the compiled word list of a pack.
pub(crate) const COMPILED_LIST: &str = "words.bin";
const MAGIC: &[u8; 4] = b"eDWL";
const VERSION: u16 = 2;
/// Bits of the flag byte of a record, one for each condition it has.
const PREV: u8 = 1;
const NEXT: u8 = 2;
const KIND: u8 = 4;
/// Low bits of a phoneme code that hold the symbol index. The bits above hold
/// the stress.
const INDEX_BITS: u32 = 14;
const INDEX_MASK: u16 = (1 << INDEX_BITS) - 1;
const MAX_SYMBOLS: usize = 1 << INDEX_BITS;

/// The content of a compiled word list, each table in key order.
struct Image {
    fingerprint: u64,
    symbols: Vec<String>,
    exact: Sorted,
    folded: Sorted,
}

/// What an engine holds against the content of a compiled list.
pub(crate) struct Checks<'a> {
    sounds: Sounds<'a>,
    fold_table: &'a FoldTable,
    fingerprint: u64,
}

/// Why a compiled list is refused, and at which entry, counted from 1.
#[derive(Debug)]
pub(crate) struct Fault {
    entry: Option<usize>,
    message: String,
}

impl Fault {
    fn file(message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            entry: None,
            message,
        }
    }

    fn entry(entry: usize, message: impl Into<String>) -> Self {
        Self {
            entry: Some(entry),
            ..Self::file(message)
        }
    }

    fn into_load_error(self) -> LoadError {
        let message = match self.entry {
            Some(entry) => format!("entry {entry}: {}", self.message),
            None => self.message,
        };
        LoadError::new(COMPILED_LIST, 1, message)
    }
}

/// Where the record offsets of one table are.
#[derive(Debug, Clone, Copy)]
struct Table {
    start: usize,
    count: usize,
}

/// A checked compiled word list.
#[derive(Debug)]
pub(crate) struct Compiled {
    bytes: Vec<u8>,
    symbols: Vec<String>,
    exact: Table,
    folded: Table,
    fold_table: FoldTable,
}

impl Compiled {
    /// What [`Lexicon::lookup`] gives for the list this was compiled from.
    fn lookup(&self, written: &str, around: &Around<'_>) -> Option<Say> {
        let around = around.folded(&self.fold_table);
        let exact = spelling(written, &self.fold_table);
        let found = self.find(self.exact, exact.as_bytes(), &around.around());
        found.or_else(|| {
            let folded = fold(written, &self.fold_table);
            self.find(self.folded, folded.as_bytes(), &around.around())
        })
    }

    /// The first reading of `key` whose condition holds.
    fn find(&self, table: Table, key: &[u8], around: &Around<'_>) -> Option<Say> {
        let run = self.run(table, key)?;
        let held = around
            .conditions()
            .filter_map(|terms| self.seek(table, &run, terms));
        let first = held.min_by_key(|found| found.rank)?;
        first.stored.owned(&self.symbols)
    }

    /// The records of `key`, or `None` when the table has none.
    fn run(&self, table: Table, key: &[u8]) -> Option<Range<usize>> {
        let start = self.bound(table, 0..table.count, |probed| probed.key < key)?;
        let first = (start < table.count).then(|| self.probe(table, start));
        if first??.key != key {
            return None;
        }
        let end = self.bound(table, start..table.count, |probed| probed.key == key)?;
        Some(start..end)
    }

    /// The reading of `run` that has the condition `wanted`.
    fn seek(&self, table: Table, run: &Range<usize>, wanted: Terms<'_>) -> Option<Found<'_>> {
        let at = self.bound(table, run.clone(), |probed| probed.terms < wanted)?;
        let mut probed = (at < run.end).then(|| self.probe(table, at))??;
        if probed.terms != wanted {
            return None;
        }
        let from = probed.rest.at();
        let rank = probed.rest.rank()?;
        let stored = probed.rest.stored()?;
        crate::steps::add(probed.rest.at() - from);
        Some(Found { rank, stored })
    }

    /// The first record of `range` that `before` does not name, where `before`
    /// names a leading part of the range.
    fn bound(
        &self,
        table: Table,
        range: Range<usize>,
        before: impl Fn(&Probed<'_>) -> bool,
    ) -> Option<usize> {
        let Range { mut start, mut end } = range;
        while start < end {
            let middle = start + (end - start) / 2;
            if before(&self.probe(table, middle)?) {
                start = middle + 1;
            } else {
                end = middle;
            }
        }
        Some(start)
    }

    fn probe(&self, table: Table, index: usize) -> Option<Probed<'_>> {
        let mut rest = read::record(&self.bytes, table, index)?;
        let from = rest.at();
        let key = rest.key()?;
        let terms = rest.terms()?;
        crate::steps::add(rest.at() - from);
        Some(Probed { key, terms, rest })
    }
}

/// A record of a table, read up to its condition.
struct Probed<'a> {
    key: &'a [u8],
    terms: Terms<'a>,
    rest: Cursor<'a>,
}

/// A reading that a lookup found, and its place among those of its key.
struct Found<'a> {
    rank: usize,
    stored: Stored<'a>,
}

/// The word list of a pack, in the form the pack holds it.
#[derive(Debug)]
pub(crate) enum WordList {
    Parsed(Lexicon),
    Compiled(Compiled),
}

impl Default for WordList {
    fn default() -> Self {
        Self::Parsed(Lexicon::default())
    }
}

impl WordList {
    pub(crate) fn lookup(&self, written: &str, around: &Around<'_>) -> Option<Cow<'_, Say>> {
        match self {
            Self::Parsed(lexicon) => lexicon.lookup(written, around).map(Cow::Borrowed),
            Self::Compiled(compiled) => compiled.lookup(written, around).map(Cow::Owned),
        }
    }
}

fn needs_data_entry() -> String {
    let lists = WORD_LISTS.join(" or ");
    format!("{COMPILED_LIST} needs a [[data]] entry for {lists}")
}

/// The symbols that the entries use, sorted.
fn symbol_table<'a>(says: impl Iterator<Item = &'a Say>) -> Result<Vec<String>, LexiconError> {
    let used: BTreeSet<&str> = says.flat_map(Say::symbols).collect();
    if used.len() > MAX_SYMBOLS {
        let message = format!("the list uses more than {MAX_SYMBOLS} symbols");
        return Err(LexiconError::new(1, message));
    }
    Ok(used.into_iter().map(str::to_string).collect())
}

fn image(lexicon: Lexicon, fingerprint: u64) -> Result<Image, LexiconError> {
    let (exact, folded) = lexicon.into_sorted();
    let says = exact.iter().chain(&folded).map(|listed| &listed.say);
    Ok(Image {
        fingerprint,
        symbols: symbol_table(says)?,
        exact,
        folded,
    })
}

impl Phonemizer {
    /// Compiles a word list to the bytes of `words.bin`. The bytes hold this
    /// one source. [`Phonemizer::from_pack`] takes them in place of
    /// `words.tsv`. For a pack that also declares `volunteers.tsv`, make the
    /// bytes with [`Phonemizer::compile_pack`], which holds both lists. This
    /// function accepts and refuses the same sources as
    /// [`Phonemizer::parse_lexicon`], and also a list that uses more symbols
    /// than the format allows. Equal input gives equal bytes. The bytes load
    /// only in an engine with the fold table and inventory of this one.
    pub fn compile_lexicon(&self, source: &str) -> Result<Vec<u8>, Vec<LexiconError>> {
        let lexicon = self.parse_lexicon(source)?;
        self.encoded(lexicon).map_err(|error| vec![error])
    }

    /// Compiles `words.tsv` and `volunteers.tsv`, those of the two that the
    /// manifest of `pack` declares, in that order, to the bytes of one
    /// `words.bin`. Reads `language.toml` and those lists, and reports every
    /// faulty line of both with its file. It also refuses, against
    /// `words.bin`, a manifest that declares no list and lists with more
    /// symbols than the format allows. Equal input gives equal bytes. With
    /// `words.tsv` alone they are those of [`Phonemizer::compile_lexicon`] on
    /// an engine built from the same pack.
    pub fn compile_pack(pack: &Pack<'_>) -> Result<Vec<u8>, Vec<LoadError>> {
        let (engine, manifest) = Self::without_data(pack).map_err(|error| vec![error])?;
        if manifest.data.is_empty() {
            let refused = Fault::file(needs_data_entry()).into_load_error();
            return Err(vec![refused]);
        }
        let lexicon = engine.pack_lexicon(&manifest, pack)?;
        let named = |e: LexiconError| vec![LoadError::new(COMPILED_LIST, e.line, e.message)];
        engine.encoded(lexicon).map_err(named)
    }

    fn encoded(&self, lexicon: Lexicon) -> Result<Vec<u8>, LexiconError> {
        let image = image(lexicon, self.fingerprint())?;
        Ok(write::encode(&image))
    }

    /// The word list of `pack`: compiled, or parsed, or none.
    pub(crate) fn pack_words(
        &self,
        manifest: &Manifest,
        pack: &Pack<'_>,
    ) -> Result<WordList, LoadError> {
        let declared = !manifest.data.is_empty();
        match pack.bytes(COMPILED_LIST) {
            Some(bytes) => self.compiled_words(bytes, declared, pack),
            None if declared => self.parsed_words(manifest, pack),
            None => Ok(WordList::default()),
        }
    }

    fn parsed_words(&self, manifest: &Manifest, pack: &Pack<'_>) -> Result<WordList, LoadError> {
        let first = |errors: Vec<LoadError>| {
            let fault = errors.into_iter().next();
            fault.unwrap_or_else(|| LoadError::new(WORD_LIST, 1, String::new()))
        };
        let lexicon = self.pack_lexicon(manifest, pack);
        lexicon.map(WordList::Parsed).map_err(first)
    }

    fn compiled_words(
        &self,
        bytes: &[u8],
        declared: bool,
        pack: &Pack<'_>,
    ) -> Result<WordList, LoadError> {
        let refuse = |message: String| Err(Fault::file(message).into_load_error());
        let held = WORD_LISTS.iter().find(|list| pack.bytes(list).is_some());
        if let Some(list) = held {
            return refuse(format!("the pack holds both {list} and words.bin"));
        }
        if !declared {
            return refuse(needs_data_entry());
        }
        let compiled = Compiled::load(bytes, &self.checks());
        compiled
            .map(WordList::Compiled)
            .map_err(Fault::into_load_error)
    }

    fn checks(&self) -> Checks<'_> {
        let inventory = self.inventory();
        Checks {
            sounds: Sounds::new(&inventory),
            fold_table: self.format().fold_table(),
            fingerprint: self.fingerprint(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Part, Phoneme};

    fn says(count: usize) -> Say {
        let phonemes = (0..count).map(|i| Phoneme {
            symbol: i.to_string(),
            stress: None,
        });
        Say::Phonemes(vec![Part {
            phonemes: phonemes.collect(),
        }])
    }

    #[test]
    fn a_symbol_index_has_a_limit() {
        let full = says(MAX_SYMBOLS);
        let over = says(MAX_SYMBOLS + 1);
        assert_eq!(
            symbol_table([&full].into_iter()).map(|t| t.len()),
            Ok(16_384)
        );
        let message = "the list uses more than 16384 symbols";
        assert_eq!(
            symbol_table([&over].into_iter()),
            Err(LexiconError::new(1, message))
        );
    }
}
