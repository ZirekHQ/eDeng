//! Reads and checks the compiled form of a word list.

use std::iter;

use super::{
    check, Checks, Compiled, Fault, Table, INDEX_BITS, INDEX_MASK, KIND, MAGIC, NEXT, PREV, VERSION,
};
use crate::lexicon::Say;
use crate::when::Terms;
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

    /// How many bytes of the list are behind the cursor.
    pub(super) fn at(&self) -> usize {
        self.at
    }

    /// The key of the record at the cursor.
    pub(super) fn key(&mut self) -> Option<&'a [u8]> {
        let length = self.short()?;
        self.take(length.into())
    }

    /// The condition of the record whose key was just taken. `None` when the
    /// bytes run out, the flag byte is not valid or a term is not UTF-8. A
    /// record with no condition has no terms.
    pub(super) fn terms(&mut self) -> Option<Terms<'a>> {
        let flags = self.byte()?;
        if flags > PREV | NEXT | KIND {
            return None;
        }
        let mut word = |flag| match flags & flag {
            0 => Some(None),
            _ => {
                let length = self.short()?;
                self.text(length.into()).map(Some)
            }
        };
        Some(Terms {
            prev: word(PREV)?,
            next: word(NEXT)?,
            kind: word(KIND)?,
        })
    }

    /// The place of the record among those of its key in the source, counted
    /// from 0. The record whose condition was just taken has it.
    pub(super) fn rank(&mut self) -> Option<usize> {
        self.long()
    }

    /// The reading of the record whose rank was just taken. It borrows from
    /// the list bytes.
    pub(super) fn stored(&mut self) -> Option<Stored<'a>> {
        match self.byte()? {
            0 => {
                let length = self.short()?;
                self.text(length.into()).map(Stored::Respelling)
            }
            1 => self.parts().map(Stored::Phonemes),
            _ => None,
        }
    }

    fn parts(&mut self) -> Option<Parts<'a>> {
        let count = self.byte()?;
        let start = self.at;
        for _ in 0..count {
            self.part()?;
        }
        let bytes = self.bytes.get(start..self.at)?;
        Some(Parts(bytes))
    }

    /// The encoded codes of one part: two bytes per phoneme, without the count.
    fn part(&mut self) -> Option<&'a [u8]> {
        let count = self.byte()?;
        self.take(2 * usize::from(count))
    }
}

/// A reading that still lies in the bytes of its list.
pub(super) enum Stored<'a> {
    Respelling(&'a str),
    Phonemes(Parts<'a>),
}

/// The parts of an IPA reading, each a count and that many codes.
#[derive(Clone, Copy)]
pub(super) struct Parts<'a>(&'a [u8]);

impl<'a> Parts<'a> {
    /// The phoneme codes of each part.
    pub(super) fn codes(self) -> impl Iterator<Item = impl Iterator<Item = u16> + 'a> {
        let mut cursor = Cursor {
            bytes: self.0,
            at: 0,
        };
        iter::from_fn(move || cursor.part()).map(|part| {
            let pairs = part.chunks_exact(2);
            pairs.filter_map(|pair| pair.try_into().ok().map(u16::from_le_bytes))
        })
    }

    fn owned(self, symbols: &[String]) -> Option<Vec<Part>> {
        let parts = self.codes().map(|codes| {
            let phonemes = codes.map(|code| {
                let (stress, index) = phoneme(code)?;
                let symbol = symbols.get(index)?.clone();
                Some(Phoneme { symbol, stress })
            });
            let phonemes = phonemes.collect::<Option<_>>()?;
            Some(Part { phonemes })
        });
        parts.collect()
    }
}

impl Stored<'_> {
    pub(super) fn owned(self, symbols: &[String]) -> Option<Say> {
        match self {
            Self::Respelling(text) => Some(Say::Respelling(text.to_string())),
            Self::Phonemes(parts) => parts.owned(symbols).map(Say::Phonemes),
        }
    }
}

/// The stress and symbol index of a phoneme code.
pub(super) fn phoneme(code: u16) -> Option<(Option<Stress>, usize)> {
    let stress = match code >> INDEX_BITS {
        0 => None,
        1 => Some(Stress::Primary),
        2 => Some(Stress::Secondary),
        _ => return None,
    };
    Some((stress, usize::from(code & INDEX_MASK)))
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
fn header<'a>(bytes: &'a [u8], checks: &Checks<'_>) -> Result<Cursor<'a>, Fault> {
    let mut cursor = Cursor { bytes, at: 0 };
    if cursor.take(MAGIC.len()) != Some(MAGIC) {
        return Err(Fault::file("not a compiled word list"));
    }
    let version = cursor.short().ok_or_else(early)?;
    if version != VERSION {
        let message = format!("format version {version} is not supported");
        return Err(Fault::file(message));
    }
    let fingerprint = cursor.array().map(u64::from_le_bytes);
    if fingerprint.ok_or_else(early)? != checks.fingerprint {
        let message = "compiled for another fold table or inventory; compile it again";
        return Err(Fault::file(message));
    }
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
    let symbols: Vec<String> = (0..count)
        .map(|_| symbol(cursor, checks))
        .collect::<Result<_, _>>()?;
    match symbols.windows(2).find_map(unordered) {
        Some(fault) => Err(fault),
        None => Ok(symbols),
    }
}

fn unordered(pair: &[String]) -> Option<Fault> {
    let [low, high] = pair else { return None };
    (low >= high).then(|| {
        Fault::file(format!(
            "symbol `{high}` does not follow `{low}` in rising order"
        ))
    })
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
    pub(super) fn load(bytes: &[u8], checks: &Checks<'_>) -> Result<Self, Fault> {
        let mut cursor = header(bytes, checks)?;
        let list = Self {
            symbols: symbols(&mut cursor, checks)?,
            exact: table(&mut cursor)?,
            folded: table(&mut cursor)?,
            bytes: bytes.to_vec(),
            fold_table: checks.fold_table.clone(),
        };
        check::records(&list, checks, cursor.at)?;
        Ok(list)
    }
}
