//! Two days of a month that a hyphen or a dash joins, in the British reading.

use edeng_normalize::{Amount, Digits, English, NumberData, Value};

use super::revise::{follows_month, joins, starts_compound};
use super::{after_suffix, named_date, next_group, priced};
use crate::forms::{field, is_hyphen};
use crate::token::{is_letter, Token, TokenKind};
use crate::visible::visible_chars;

/// The range of days at `at` and its bytes. Before a month, as in
/// `5th-6th May`, it is only the first day. After a month, as in
/// `May 5th-6th`, it is the same range of numbers as `5-6`, and at least one
/// day has an ordinal suffix. `last` is the token before `at`.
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
    if named_date(data, english, pair.second).is_some() {
        let first = TokenKind::Days {
            from: pair.from,
            to: None,
        };
        return Some((first, pair.first_len));
    }
    let both = pair.suffixed && ends(data, pair.end) && follows_month(last, line, at, english);
    let range = Value::range(whole(pair.from)?, whole(pair.to)?);
    both.then(|| (TokenKind::Value(range), text.len() - pair.end.len()))
}

/// Two joined days, the second the later.
struct Pair<'a> {
    from: u8,
    to: u8,
    /// Whether at least one day has an ordinal suffix.
    suffixed: bool,
    /// The bytes of the first day.
    first_len: usize,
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
        first_len: text.len() - rest.len(),
        second,
        end,
    };
    (from < to).then_some(pair)
}

fn whole(day: u8) -> Option<Amount> {
    Some(Amount::new(false, Digits::new(&day.to_string())?, None))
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
    !grouped && !rest.starts_with(is_letter) && !starts_compound(rest) && !joins(rest.chars())
}
