//! Readings of written values.

use crate::{Amount, NumberData, NumberWords, Value};

mod calendar;
mod english;
mod sounds;
mod words;

pub use sounds::grouped_sounds;

#[cfg(test)]
mod tests;

/// A part of the reading of a value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Piece {
    /// A word of a number, which skips the caller list and the acronym count.
    Word(String),
    /// A word that behaves like a word in the text.
    Written(String),
    /// Phonemes of a number, which skip every pass but the sounds passes.
    Sounds(String),
    /// Phonemes of a fixed symbol, which skip every pass.
    Fixed(String),
}

impl Piece {
    fn text(&self) -> &str {
        match self {
            Self::Word(text) | Self::Written(text) | Self::Sounds(text) | Self::Fixed(text) => text,
        }
    }
}

/// The reading of `value`.
///
/// With [`NumberData::english`] set, every kind of value but an abbreviation
/// and a symbol is read in English words. Otherwise ordinals, dates, times, and halves and quarters are read in words. The
/// digits of any other number are read as [`grouped_sounds`] reads them, also
/// before the unit of a half or quarter. An unknown currency or unit gives no
/// word. A value out of range and every other kind of value give no pieces for
/// the part that cannot be read.
pub fn speak(value: &Value, data: &NumberData) -> Vec<Piece> {
    let mut pieces = match &data.english {
        Some(english) => english::speak(value, english, data),
        None => shared(value, data),
    };
    pieces.retain(|piece| !piece.text().is_empty());
    pieces
}

/// Whether `amount` is read as a year when it stands alone in English text.
pub fn is_year(amount: &Amount) -> bool {
    english::is_year(amount)
}

/// The reading that grouped sounds and linked word endings give.
fn shared(value: &Value, data: &NumberData) -> Vec<Piece> {
    match value {
        Value::Cardinal { amount, .. } => number(data, amount),
        Value::Money { amount, currency } => money(data, amount, currency),
        Value::Unit { amount, unit } => measure(data, amount, unit),
        other => spelled(&data.words, other)
            .into_iter()
            .map(Piece::Word)
            .collect(),
    }
}

/// The words of a value that has no amount.
fn spelled(words: &NumberWords, value: &Value) -> Vec<String> {
    match value {
        Value::Ordinal { value, form, .. } => calendar::ordinal(words, value, form),
        Value::Date { day, month, year } => calendar::date(words, *day, *month, *year),
        Value::Clock {
            hour,
            minute,
            second,
            ..
        } => calendar::clock(words, *hour, *minute, *second),
        _ => Vec::new(),
    }
}

fn minus(words: &NumberWords, amount: &Amount) -> Option<Piece> {
    let minus = || Piece::Word(words.minus.clone());
    amount.negative.then(minus)
}

/// The integer and the word of an amount that ends in a half or a quarter.
fn part<'a>(words: &'a NumberWords, amount: &Amount) -> Option<(usize, &'a str)> {
    let fraction = amount.fraction.as_ref()?.as_str();
    let word = match fraction.trim_end_matches('0') {
        "5" => &words.half,
        "25" => &words.quarter,
        _ => return None,
    };
    let integer = amount.integer.as_str();
    let plain = integer == "0" || !integer.starts_with('0');
    let readable = plain && !word.is_empty();
    let number = words::number(&amount.integer).filter(|_| readable)?;
    Some((number, word.as_str()))
}

fn number(data: &NumberData, amount: &Amount) -> Vec<Piece> {
    let words = &data.words;
    let mut out: Vec<Piece> = minus(words, amount).into_iter().collect();
    let Some((integer, part)) = part(words, amount) else {
        out.extend(grouped_sounds(&data.sounds, amount));
        return out;
    };
    if integer > 0 {
        let cardinal = words::cardinal(words, integer).into_iter();
        let joined = cardinal.chain([words.and.as_str()]);
        out.extend(joined.map(|word| Piece::Word(word.to_owned())));
    }
    out.push(Piece::Word(part.to_owned()));
    out
}

fn money(data: &NumberData, amount: &Amount, currency: &str) -> Vec<Piece> {
    let mut out = number(data, amount);
    let word = data.currencies.get(currency).cloned();
    out.extend(word.map(Piece::Written));
    out
}

fn measure(data: &NumberData, amount: &Amount, unit: &str) -> Vec<Piece> {
    let unit = data.units.get(unit).cloned().map(Piece::Written);
    let mut out: Vec<Piece> = minus(&data.words, amount).into_iter().collect();
    if let Some((integer, part)) = part(&data.words, amount) {
        out.extend(part_measure(data, amount, (integer, part), unit));
    } else {
        out.extend(grouped_sounds(&data.sounds, amount));
        out.extend(unit);
    }
    out
}

/// The reading of a measure that ends in a half or a quarter, without its sign.
fn part_measure(
    data: &NumberData,
    amount: &Amount,
    (integer, part): (usize, &str),
    unit: Option<Piece>,
) -> Vec<Piece> {
    if integer == 0 {
        return [Some(written(part)), unit].into_iter().flatten().collect();
    }
    let whole = Amount::new(false, amount.integer.clone(), None);
    let mut out = grouped_sounds(&data.sounds, &whole);
    out.extend(unit);
    out.extend([written(&data.words.and), written(part)]);
    out
}

fn written(word: &str) -> Piece {
    Piece::Written(word.to_owned())
}
