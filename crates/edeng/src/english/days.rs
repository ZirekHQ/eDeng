//! Two days of a month that a hyphen or a dash joins, in the British reading.

use edeng_normalize::{Agreement, Amount, Digits, English, NumberData, Value};

use super::revise::{follows_month, joins, joins_numbers, starts_compound};
use super::{after_suffix, named_date, next_group, priced, word};
use crate::forms::{chains, digits_len, field, is_hyphen};
use crate::token::{is_letter, Token, TokenKind};
use crate::visible::visible_chars;

/// The range of days at `at` and its bytes. Before a month, as in
/// `5th-6th May`, it is only the first day. Before "of" and a month, as in
/// `5th-6th of May`, it is both days. After a month, as in `May 5th-6th`, it is
/// both days too, but `May 5th-6` is the same range of numbers as `May 5-6`. In
/// the last two, at least one day has an ordinal suffix. After a number and a
/// mark, as in `5th-6-7`, there is no range, and a first day without a suffix is
/// a number by itself. `last` is the token before `at`.
pub(crate) fn days<'a>(
    data: &NumberData,
    last: Option<&Token<'_>>,
    line: &str,
    at: usize,
) -> Option<(TokenKind<'a>, usize)> {
    let english = data.english.as_ref()?;
    english.british.as_ref()?;
    let (before, text) = (line.get(..at)?, line.get(at..)?);
    let pair = pair(data, text)?;
    if joins(visible_chars(before).rev()) || priced(data, before) {
        return None;
    }
    if follows_joined_number(last, before) {
        return first_alone(&pair);
    }
    before_month(data, english, &pair).or_else(|| {
        let dated = pair.suffixed && follows_month(last, line, at, english);
        let alone = dated && ends(data, pair.end);
        alone.then_some((after_month(&pair)?, pair.len))
    })
}

/// The days after a month. When the last day has no ordinal suffix, they are a
/// range of numbers, which may count what follows, as in `May 5th-6 km`.
fn after_month<'a>(pair: &Pair<'_>) -> Option<TokenKind<'a>> {
    if pair.second_suffixed {
        let (from, to) = (pair.from, Some(pair.to));
        return Some(TokenKind::Days { from, to });
    }
    let (from, to) = (written(pair.first)?, written(pair.second)?);
    Some(TokenKind::Value(Value::range(from, to)))
}

/// Whether `before` ends with a digit or the ordinal `last`, and then a hyphen or
/// another mark that joins numbers, as in `5-` and `5th-`.
fn follows_joined_number(last: Option<&Token<'_>>, before: &str) -> bool {
    let mark = |c| joins_numbers(c) || is_hyphen(c);
    let Some(number) = before.strip_suffix(mark) else {
        return false;
    };
    let ordinal = last.filter(|last| matches!(last.kind, TokenKind::Ordinal { .. }));
    let ends_ordinal = ordinal.is_some_and(|last| last.span.end == number.len());
    ends_ordinal || number.ends_with(|c: char| c.is_ascii_digit())
}

/// The first day as a number by itself and its bytes, if no day has an ordinal
/// suffix. A day with a suffix needs no token here: no range of numbers has one.
fn first_alone<'a>(pair: &Pair<'_>) -> Option<(TokenKind<'a>, usize)> {
    let day = Value::cardinal(written(pair.first)?, Agreement::default());
    (!pair.suffixed).then_some((TokenKind::Value(day), pair.first_len))
}

/// The days before a month and their bytes: the first day when the month is next
/// to the range, or both days when "of" stands between them.
fn before_month<'a>(
    data: &NumberData,
    english: &English,
    pair: &Pair<'_>,
) -> Option<(TokenKind<'a>, usize)> {
    let from = pair.from;
    if named_date(data, english, pair.second).is_some() {
        return Some((TokenKind::Days { from, to: None }, pair.first_len));
    }
    let of = &english.british.as_ref()?.of;
    let rest = spaced(pair.end, of).filter(|_| pair.suffixed)?;
    let mut months = english.months.iter();
    let dated = months.any(|month| spaced(rest, month).is_some());
    let to = Some(pair.to);
    dated.then_some((TokenKind::Days { from, to }, pair.len))
}

/// The text after a space and `name`, if `text` starts with them and no letter
/// follows.
fn spaced<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    word(text.strip_prefix(' ')?, name)
}

/// Two joined days, the second the later.
struct Pair<'a> {
    from: u8,
    to: u8,
    /// Whether at least one day has an ordinal suffix.
    suffixed: bool,
    /// Whether the second day has an ordinal suffix.
    second_suffixed: bool,
    /// The text from the first day on.
    first: &'a str,
    /// The bytes of the first day.
    first_len: usize,
    /// The bytes of both days.
    len: usize,
    /// The text from the second day on.
    second: &'a str,
    /// The text after the second day.
    end: &'a str,
}

fn pair<'a>(data: &NumberData, text: &'a str) -> Option<Pair<'a>> {
    let (from, first_suffixed, rest) = day(data, text)?;
    let second = rest.strip_prefix(['-', '–'])?;
    let (to, second_suffixed, end) = day(data, second)?;
    let pair = Pair {
        from,
        to,
        suffixed: first_suffixed || second_suffixed,
        second_suffixed,
        first: text,
        first_len: text.len() - rest.len(),
        len: text.len() - end.len(),
        second,
        end,
    };
    (from < to).then_some(pair)
}

/// The whole number at the start of `text`, with any leading zero.
fn written(text: &str) -> Option<Amount> {
    let digits = Digits::new(text.get(..digits_len(text))?)?;
    Some(Amount::new(false, digits, None))
}

/// The days of a range of numbers, as in `May 5-6`.
pub(super) fn range_days<'a>(value: &Value, english: &English) -> Option<TokenKind<'a>> {
    english.british.as_ref()?;
    let Value::Range { from, to, .. } = value else {
        return None;
    };
    let (from, to) = (whole_day(from)?, Some(whole_day(to)?));
    Some(TokenKind::Days { from, to })
}

fn whole_day(amount: &Amount) -> Option<u8> {
    let day = amount.integer.as_str().parse().ok()?;
    let whole = amount.fraction.is_none() && (1..=31).contains(&day);
    whole.then_some(day)
}

/// A day of 1 to 31, whether it has an ordinal suffix, and the text after it.
fn day<'a>(data: &NumberData, text: &'a str) -> Option<(u8, bool, &'a str)> {
    let (day, rest) = field(text, 1..=2, 1..=31)?;
    let suffix = rest.strip_prefix(is_hyphen).unwrap_or(rest);
    let unsuffixed = after_suffix(data, suffix);
    Some((day, unsuffixed.is_some(), unsuffixed.unwrap_or(rest)))
}

/// Whether no letter, compound, group of digits or joined number continues the
/// number before `rest`.
fn ends(data: &NumberData, rest: &str) -> bool {
    let grouped = next_group(data, rest).is_some();
    let joined = joins(visible_chars(rest)) || chains(visible_chars(rest));
    !grouped && !rest.starts_with(is_letter) && !starts_compound(rest) && !joined
}
