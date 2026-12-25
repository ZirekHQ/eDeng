//! Recognition of times, dates and ordinals. Times and dates are read when the
//! pack says how numbers are written, ordinals when it lists their suffixes.

use std::ops::RangeInclusive;
use std::str::FromStr;

use edeng_normalize::{Agreement, Digits, NumberData, Value};
use unicode_normalization::UnicodeNormalization;

/// Most digits of an ordinal in a pack without English numbers.
const ORDINAL_DIGITS: usize = 9;

/// Most digits of an ordinal that the English reading says in words.
const ENGLISH_ORDINAL_DIGITS: usize = 12;

/// Whether `c` is a hyphen that may join a number to a word or to another number:
/// U+002D, U+2010 or U+2011.
pub(crate) fn is_hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}' | '\u{2011}')
}

/// Whether `c` may stand between the two numbers of a range: a hyphen or an en
/// dash.
pub(crate) fn is_range_mark(c: char) -> bool {
    is_hyphen(c) || c == '–'
}

/// Whether `c` is `separator`, or any hyphen when `separator` is `-`.
fn separates(c: char, separator: char) -> bool {
    c == separator || (separator == '-' && is_hyphen(c))
}

/// The time or date at `at`, and its bytes.
pub(crate) fn moment(data: &NumberData, line: &str, at: usize) -> Option<(Value, usize)> {
    if data.decimal.is_empty() {
        return None;
    }
    let (before, text) = (line.get(..at)?, line.get(at..)?);
    let english = data.english.as_ref();
    let month_first = english.is_some_and(|english| english.british.is_none());
    let (value, rest) = time(before, text).or_else(|| date(before, text, month_first))?;
    Some((value, text.len() - rest.len()))
}

/// The ordinal at the start of `text`: its value, the suffix as written and its
/// bytes. `word` measures the letters at the start of a text, which must be a
/// suffix of the pack.
pub(crate) fn ordinal<'a>(
    data: &NumberData,
    text: &'a str,
    word: impl Fn(&str) -> usize,
) -> Option<(Value, &'a str, usize)> {
    let (digits, rest) = text.split_at_checked(digits_len(text))?;
    let rest = rest.strip_prefix(is_hyphen).unwrap_or(rest);
    let written = rest.get(..word(rest))?;
    let mut suffixes = data.ordinals.iter();
    let suffix = suffixes.find(|suffix| suffix.nfc().eq(written.nfc()))?;
    let value = ordinal_value(digits, suffix, most_ordinal_digits(data))?;
    Some((value, written, text.len() - rest.len() + written.len()))
}

fn most_ordinal_digits(data: &NumberData) -> usize {
    let english = data.english.as_ref();
    english.map_or(ORDINAL_DIGITS, |_| ENGLISH_ORDINAL_DIGITS)
}

fn ordinal_value(digits: &str, suffix: &str, most: usize) -> Option<Value> {
    let short = digits.len() <= most && !suffix.is_empty();
    let value = Digits::new(digits).filter(|_| short)?;
    Some(Value::ordinal(value, suffix, Agreement::default()))
}

pub(crate) fn digits_len(text: &str) -> usize {
    let len = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    crate::steps::add(len);
    len
}

/// A number of `widths` digits in `range` at the start of `text`, and the text
/// after it.
pub(crate) fn field<T: FromStr + PartialOrd>(
    text: &str,
    widths: RangeInclusive<usize>,
    range: RangeInclusive<T>,
) -> Option<(T, &str)> {
    let (digits, rest) = text.split_at_checked(digits_len(text))?;
    let value = digits.parse().ok()?;
    (widths.contains(&digits.len()) && range.contains(&value)).then_some((value, rest))
}

/// Whether `text` starts with `separator` and a digit. `-` stands for any hyphen.
pub(crate) fn goes_on(text: &str, separator: char) -> bool {
    let rest = text.strip_prefix(|c| separates(c, separator));
    rest.is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether `before` ends with a digit and `separator`. `-` stands for any hyphen.
pub(crate) fn follows(before: &str, separator: char) -> bool {
    let rest = before.strip_suffix(|c| separates(c, separator));
    rest.is_some_and(|rest| rest.ends_with(|c: char| c.is_ascii_digit()))
}

/// Whether `chars` starts with a hyphen or an en dash, then a digit, as beside a
/// number in a chain such as `5-6-7`.
pub(crate) fn chains(mut chars: impl Iterator<Item = char>) -> bool {
    let mark = chars.next().is_some_and(is_range_mark);
    mark && chars.next().is_some_and(|c| c.is_ascii_digit())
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
/// same separator, and the text after it. `month_first` says which number a
/// slashed date starts with.
fn date<'a>(before: &str, text: &'a str, month_first: bool) -> Option<(Value, &'a str)> {
    let day = |separator| Some((day_first(text, separator)?, separator));
    let slashed = || match month_first {
        true => Some((month_then_day(text)?, '/')),
        false => day('/'),
    };
    let year = || Some((year_first(text)?, '-'));
    let ((value, rest), separator) = day('.').or_else(slashed).or_else(year)?;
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

fn month_then_day(text: &str) -> Option<(Value, &str)> {
    let (month, rest) = field(text, 1..=2, 1..=12)?;
    let (day, rest) = field(rest.strip_prefix('/')?, 1..=2, 1..=31)?;
    let (year, rest) = field(rest.strip_prefix('/')?, 4..=4, 0..=9999)?;
    let year = Some(year);
    Some((Value::date(day, month, year), rest))
}

fn year_first(text: &str) -> Option<(Value, &str)> {
    let (year, rest) = field(text, 4..=4, 0..=9999)?;
    let (month, rest) = field(rest.strip_prefix(is_hyphen)?, 2..=2, 1..=12)?;
    let (day, rest) = field(rest.strip_prefix(is_hyphen)?, 2..=2, 1..=31)?;
    let year = Some(year);
    Some((Value::date(day, month, year), rest))
}
