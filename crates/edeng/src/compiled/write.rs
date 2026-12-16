//! Writes the compiled form of a word list.

use std::collections::HashMap;

use super::{Image, INDEX_BITS, INDEX_MASK, KIND, MAGIC, NEXT, PREV, VERSION};
use crate::lexicon::{Listed, Say};
use crate::when::When;
use crate::{Phoneme, Stress};

/// The index of each symbol of the symbol table.
type Indexes<'a> = HashMap<&'a str, u16>;

fn short(length: usize) -> [u8; 2] {
    u16::try_from(length).unwrap_or(u16::MAX).to_le_bytes()
}

fn long(length: usize) -> [u8; 4] {
    u32::try_from(length).unwrap_or(u32::MAX).to_le_bytes()
}

fn byte(length: usize) -> u8 {
    u8::try_from(length).unwrap_or(u8::MAX)
}

/// Writes `image` as it is, without checking it.
pub(super) fn encode(image: &Image) -> Vec<u8> {
    let mut head = header(image);
    let indexes: Indexes<'_> = image.symbols.iter().map(String::as_str).zip(0..).collect();
    let tables = 4 * (2 + image.exact.len() + image.folded.len());
    let start = head.len() + tables;
    let mut records = Vec::new();
    for table in [&image.exact, &image.folded] {
        head.extend(long(table.len()));
        for listed in table {
            head.extend(long(start + records.len()));
            record(&mut records, listed, &indexes);
        }
    }
    head.extend(records);
    head
}

/// All that comes before the two tables.
fn header(image: &Image) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(image.fingerprint.to_le_bytes());
    out.extend(short(image.symbols.len()));
    for symbol in &image.symbols {
        out.push(byte(symbol.len()));
        out.extend(symbol.as_bytes());
    }
    out
}

fn record(out: &mut Vec<u8>, listed: &Listed, indexes: &Indexes<'_>) {
    text(out, &listed.key);
    condition(out, &listed.when);
    out.extend(long(listed.rank));
    match &listed.say {
        Say::Respelling(respelling) => {
            out.push(0);
            text(out, respelling);
        }
        Say::Phonemes(parts) => {
            out.push(1);
            out.push(byte(parts.len()));
            for part in parts {
                out.push(byte(part.phonemes.len()));
                let codes = part.phonemes.iter().map(|p| code(p, indexes));
                out.extend(codes.flat_map(u16::to_le_bytes));
            }
        }
    }
}

/// A flag byte, then the text of each condition that the flags name.
fn condition(out: &mut Vec<u8>, when: &When) {
    let words = [(PREV, &when.prev), (NEXT, &when.next), (KIND, &when.kind)];
    out.push(
        words
            .iter()
            .filter(|(_, word)| word.is_some())
            .map(|(flag, _)| flag)
            .sum(),
    );
    for word in words.iter().filter_map(|(_, word)| word.as_deref()) {
        text(out, word);
    }
}

fn text(out: &mut Vec<u8>, text: &str) {
    out.extend(short(text.len()));
    out.extend(text.as_bytes());
}

fn code(phoneme: &Phoneme, indexes: &Indexes<'_>) -> u16 {
    let stress: u16 = match phoneme.stress {
        None => 0,
        Some(Stress::Primary) => 1,
        Some(Stress::Secondary) => 2,
    };
    let index = indexes.get(phoneme.symbol.as_str());
    stress << INDEX_BITS | index.copied().unwrap_or(INDEX_MASK)
}
