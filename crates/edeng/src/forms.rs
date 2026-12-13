//! Recognition of times, dates and ordinals. Times and dates are read when the
//! pack says how numbers are written, ordinals when it lists their suffixes.

use std::ops::RangeInclusive;
use std::str::FromStr;

use edeng_normalize::{Agreement, Digits, NumberData, Value};
use unicode_normalization::UnicodeNormalization;

/// Most digits of an ordinal.
const ORDINAL_DIGITS: usize = 9;

/// The time or date at `at`, and its bytes.
pub(crate) fn moment(data: &NumberData, line: &str, at: usize) -> Option<(Value, usize)> {
    if data.decimal.is_empty() {
        return None;
    }
    let (before, text) = (line.get(..at)?, line.get(at..)?);
    let (value, rest) = time(before, text).or_else(|| date(before, text))?;
    Some((value, text.len() - rest.len()))
}

/// The ordinal at the start of `text`: its value, the suffix as written and its
/// bytes. `word` measures the word at the start of a text. Its part before the
/// first hyphen must be a suffix of the pack.
pub(crate) fn ordinal<'a>(
    data: &NumberData,
    text: &'a str,
    word: impl Fn(&str) -> usize,
) -> Option<(Value, &'a str, usize)> {
    let (digits, rest) = text.split_at_checked(digits_len(text))?;
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let written = rest.get(..word(rest))?.split('-').next()?;
    let mut suffixes = data.ordinals.iter();
    let suffix = suffixes.find(|suffix| suffix.nfc().eq(written.nfc()))?;
    let value = ordinal_value(digits, suffix)?;
    Some((value, written, text.len() - rest.len() + written.len()))
}

fn ordinal_value(digits: &str, suffix: &str) -> Option<Value> {
    let short = digits.len() <= ORDINAL_DIGITS && !suffix.is_empty();
    let value = Digits::new(digits).filter(|_| short)?;
    Some(Value::ordinal(value, suffix, Agreement::default()))
}

fn digits_len(text: &str) -> usize {
    let len = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    crate::steps::add(len);
    len
}

/// A number of `widths` digits in `range` at the start of `text`, and the text
/// after it.
fn field<T: FromStr + PartialOrd>(
    text: &str,
    widths: RangeInclusive<usize>,
    range: RangeInclusive<T>,
) -> Option<(T, &str)> {
    let (digits, rest) = text.split_at_checked(digits_len(text))?;
    let value = digits.parse().ok()?;
    (widths.contains(&digits.len()) && range.contains(&value)).then_some((value, rest))
}

/// Whether `text` starts with `separator` and a digit.
fn goes_on(text: &str, separator: char) -> bool {
    let rest = text.strip_prefix(separator);
    rest.is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether `before` ends with a digit and `separator`.
fn follows(before: &str, separator: char) -> bool {
    let rest = before.strip_suffix(separator);
    rest.is_some_and(|rest| rest.ends_with(|c: char| c.is_ascii_digit()))
}

/// The time at the start of `text` that is no part of a longer colon run, and
/// the text after it.
fn time<'a>(before: &str, text: &'a str) -> Option<(Value, &'a str)> {
    let (hour, rest) = field(text, 1..=2, 0..=23)?;
    let (minute, rest) = field(rest.strip_prefix(':')?, 2..=2, 0..=59)?;
    let (second, rest) = seconds(rest)?;
    let value = Value::clock(hour, minute, second, None);
    let alone = !follows(before, ':') && !goes_on(rest, ':');
    alone.then_some((value, rest))
}

/// The seconds at the start of `text`, if a colon and a digit are there.
fn seconds(text: &str) -> Option<(Option<u8>, &str)> {
    if !goes_on(text, ':') {
        return Some((None, text));
    }
    let (second, rest) = field(text.strip_prefix(':')?, 2..=2, 0..=59)?;
    Some((Some(second), rest))
}

/// The date at the start of `text` that is no part of a longer run with the
/// same separator, and the text after it.
fn date<'a>(before: &str, text: &'a str) -> Option<(Value, &'a str)> {
    let day = |separator| Some((day_first(text, separator)?, separator));
    let year = || Some((year_first(text)?, '-'));
    let ((value, rest), separator) = day('.').or_else(|| day('/')).or_else(year)?;
    let alone = !follows(before, separator) && !goes_on(rest, separator);
    alone.then_some((value, rest))
}

fn day_first(text: &str, separator: char) -> Option<(Value, &str)> {
    let (day, rest) = field(text, 1..=2, 1..=31)?;
    let (month, rest) = field(rest.strip_prefix(separator)?, 1..=2, 1..=12)?;
    let (year, rest) = field(rest.strip_prefix(separator)?, 4..=4, 0..=9999)?;
    let year = Some(year);
    Some((Value::date(day, month, year), rest))
}

fn year_first(text: &str) -> Option<(Value, &str)> {
    let (year, rest) = field(text, 4..=4, 0..=9999)?;
    let (month, rest) = field(rest.strip_prefix('-')?, 2..=2, 1..=12)?;
    let (day, rest) = field(rest.strip_prefix('-')?, 2..=2, 1..=31)?;
    let year = Some(year);
    Some((Value::date(day, month, year), rest))
}
