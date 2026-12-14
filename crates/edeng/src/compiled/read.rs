//! Reads and checks the compiled form of a word list.

use super::{Checks, Compiled, Fault, Table, INDEX_BITS, INDEX_MASK, MAGIC, VERSION};
use crate::fold::FoldTable;
use crate::lexicon::Say;
use crate::{Part, Phoneme, Stress};

/// Reads forward through the bytes of a list.
pub(super) struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn byte(&mut self) -> Option<u8> {
        self.array::<1>().map(u8::from_le_bytes)
    }

    fn short(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn long(&mut self) -> Option<usize> {
        usize::try_from(u32::from_le_bytes(self.array()?)).ok()
    }

    fn text(&mut self, length: usize) -> Option<&'a str> {
        std::str::from_utf8(self.take(length)?).ok()
    }

    /// The key of the record at the cursor.
    pub(super) fn key(&mut self) -> Option<&'a [u8]> {
        let length = self.short()?;
        self.take(length.into())
    }

    /// The reading of the record whose key was just taken.
    pub(super) fn say(&mut self, symbols: &[String]) -> Option<Say> {
        match self.byte()? {
            0 => {
                let length = self.short()?;
                let text = self.text(length.into())?;
                Some(Say::Respelling(text.to_string()))
            }
            1 => self.parts(symbols).map(Say::Phonemes),
            _ => None,
        }
    }

    fn parts(&mut self, symbols: &[String]) -> Option<Vec<Part>> {
        let count = self.byte()?;
        (0..count).map(|_| self.part(symbols)).collect()
    }

    fn part(&mut self, symbols: &[String]) -> Option<Part> {
        let count = self.byte()?;
        let phonemes = (0..count).map(|_| phoneme(self.short()?, symbols));
        let phonemes = phonemes.collect::<Option<_>>()?;
        Some(Part { phonemes })
    }
}

fn phoneme(code: u16, symbols: &[String]) -> Option<Phoneme> {
    let stress = match code >> INDEX_BITS {
        0 => None,
        1 => Some(Stress::Primary),
        2 => Some(Stress::Secondary),
        _ => return None,
    };
    let symbol = symbols.get(usize::from(code & INDEX_MASK))?.clone();
    Some(Phoneme { symbol, stress })
}

/// A cursor on record `index` of `table`.
pub(super) fn record(bytes: &[u8], table: Table, index: usize) -> Option<Cursor<'_>> {
    let at = table.start + 4 * index;
    let at = Cursor { bytes, at }.long()?;
    Some(Cursor { bytes, at })
}

fn early() -> Fault {
    Fault::file("the file ends early")
}

/// The cursor after the magic, version and fingerprint.
fn header(bytes: &[u8]) -> Result<Cursor<'_>, Fault> {
    let mut cursor = Cursor { bytes, at: 0 };
    if cursor.take(MAGIC.len()) != Some(MAGIC) {
        return Err(Fault::file("not a compiled word list"));
    }
    let version = cursor.short().ok_or_else(early)?;
    if version != VERSION {
        let message = format!("format version {version} is not supported");
        return Err(Fault::file(message));
    }
    cursor.array::<8>().ok_or_else(early)?;
    Ok(cursor)
}

fn symbol(cursor: &mut Cursor<'_>, checks: &Checks<'_>) -> Result<String, Fault> {
    let length = cursor.byte().ok_or_else(early)?;
    let symbol = cursor.text(length.into()).ok_or_else(early)?;
    if !checks.sounds.has(symbol) {
        let message = format!("symbol `{symbol}` is not in the inventory");
        return Err(Fault::file(message));
    }
    Ok(symbol.to_string())
}

fn symbols(cursor: &mut Cursor<'_>, checks: &Checks<'_>) -> Result<Vec<String>, Fault> {
    let count = cursor.short().ok_or_else(early)?;
    (0..count).map(|_| symbol(cursor, checks)).collect()
}

fn table(cursor: &mut Cursor<'_>) -> Result<Table, Fault> {
    let count = cursor.long().ok_or_else(early)?;
    let start = cursor.at;
    let length = count.checked_mul(4).ok_or_else(early)?;
    cursor.take(length).ok_or_else(early)?;
    Ok(Table { start, count })
}

impl Compiled {
    /// Checks the whole of `bytes` and keeps a copy of them.
    pub(super) fn load(
        bytes: &[u8],
        checks: &Checks<'_>,
        fold_table: &FoldTable,
    ) -> Result<Self, Fault> {
        let mut cursor = header(bytes)?;
        let list = Self {
            symbols: symbols(&mut cursor, checks)?,
            exact: table(&mut cursor)?,
            folded: table(&mut cursor)?,
            bytes: bytes.to_vec(),
            fold_table: fold_table.clone(),
        };
        list.check_records()?;
        Ok(list)
    }

    fn check_records(&self) -> Result<(), Fault> {
        let tables = [self.exact, self.folded];
        let places = tables
            .into_iter()
            .flat_map(|table| (0..table.count).map(move |index| (table, index)));
        for (entry, (table, index)) in (1..).zip(places) {
            self.check_record(table, index).ok_or_else(|| Fault {
                entry: Some(entry),
                message: "the record is damaged".into(),
            })?;
        }
        Ok(())
    }

    fn check_record(&self, table: Table, index: usize) -> Option<()> {
        let mut record = record(&self.bytes, table, index)?;
        std::str::from_utf8(record.key()?).ok()?;
        record.say(&self.symbols)?;
        Some(())
    }
}
