//! A pack word list in its compiled form, searched where it lies.

mod check;
mod fingerprint;
mod read;
mod respelling;
mod write;

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::fold::{fold, FoldTable};
use crate::lexicon::{pack_fault, spelling, Lexicon, Say, Sorted, WORD_LIST};
use crate::load::format::Manifest;
use crate::load::{LoadError, Pack, Sounds};
use crate::when::Around;
use crate::{LexiconError, Phonemizer};

/// File name of the compiled word list of a pack.
const COMPILED_LIST: &str = "words.bin";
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
        let exact = spelling(written, &self.fold_table);
        let found = self.find(self.exact, exact.as_bytes(), around);
        found.or_else(|| {
            let folded = fold(written, &self.fold_table);
            self.find(self.folded, folded.as_bytes(), around)
        })
    }

    fn find(&self, table: Table, key: &[u8], around: &Around<'_>) -> Option<Say> {
        let (mut low, mut high) = (0, table.count);
        while low < high {
            let middle = low + (high - low) / 2;
            let probed = read::record(&self.bytes, table, middle)?.key()?;
            crate::steps::add(probed.len());
            match probed.cmp(key) {
                Ordering::Less => low = middle + 1,
                Ordering::Greater => high = middle,
                Ordering::Equal => return self.pick(table, middle, key, around),
            }
        }
        None
    }

    /// The first reading of the run of `key` whose condition holds. `index` is
    /// any record of the run.
    fn pick(&self, table: Table, index: usize, key: &[u8], around: &Around<'_>) -> Option<Say> {
        let first = (0..index)
            .rev()
            .take_while(|&before| self.has_key(table, before, key));
        let start = first.last().unwrap_or(index);
        for at in start..table.count {
            let mut record = read::record(&self.bytes, table, at)?;
            if record.key()? != key {
                return None;
            }
            let from = record.at();
            let when = record.when()?;
            let say = record.stored()?;
            crate::steps::add(record.at() - from);
            if when.is_none_or(|when| when.holds(around)) {
                return say.owned(&self.symbols);
            }
        }
        None
    }

    fn has_key(&self, table: Table, index: usize, key: &[u8]) -> bool {
        let probed = read::record(&self.bytes, table, index).and_then(|mut r| r.key());
        crate::steps::add(key.len());
        probed == Some(key)
    }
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
    let says = exact.iter().chain(&folded).map(|(.., say)| say);
    Ok(Image {
        fingerprint,
        symbols: symbol_table(says)?,
        exact,
        folded,
    })
}

impl Phonemizer {
    /// Compiles a word list to the bytes of `words.bin`, which
    /// [`Phonemizer::from_pack`] takes in place of `words.tsv`. It accepts and
    /// refuses the same sources as [`Phonemizer::parse_lexicon`], and also a
    /// list that uses more symbols than the format allows. Equal input gives
    /// equal bytes. The bytes load only in an engine with the fold
    /// table and inventory of this one.
    pub fn compile_lexicon(&self, source: &str) -> Result<Vec<u8>, Vec<LexiconError>> {
        let lexicon = self.parse_lexicon(source)?;
        let image = image(lexicon, self.fingerprint()).map_err(|error| vec![error])?;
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
            None if declared => self.parsed_words(pack),
            None => Ok(WordList::default()),
        }
    }

    fn parsed_words(&self, pack: &Pack<'_>) -> Result<WordList, LoadError> {
        let lexicon = self.parse_lexicon(pack.text(WORD_LIST)?);
        lexicon.map(WordList::Parsed).map_err(pack_fault)
    }

    fn compiled_words(
        &self,
        bytes: &[u8],
        declared: bool,
        pack: &Pack<'_>,
    ) -> Result<WordList, LoadError> {
        let refuse = |message| Err(Fault::file(message).into_load_error());
        if pack.bytes(WORD_LIST).is_some() {
            return refuse("the pack holds both words.tsv and words.bin");
        }
        if !declared {
            return refuse("words.bin needs a [[data]] entry for words.tsv");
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
