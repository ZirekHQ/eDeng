//! Readings that depend on the tokens around a number: years, days after a
//! month, alone or as a range, sums with a magnitude, mixed numbers and the
//! half of the day after a range.

use edeng_normalize::{is_year, Agreement, Digits, English, Meridiem, NumberData, Value};

use super::days::range_days;
use super::endings::scales_number;
use super::PERIODS;
use crate::expand::key;
use crate::forms::{is_hyphen, is_range_mark};
use crate::token::{is_letter, Token, TokenKind};
use crate::visible::{shows, shows_in_any_case, visible_chars};

/// Rewrites the tokens whose reading depends on their neighbours.
pub(crate) fn revise(tokens: &mut [Token<'_>], line: &str, data: &NumberData) {
    let Some(english) = &data.english else {
        return;
    };
    magnitudes(tokens, english);
    for at in 0..tokens.len() {
        let found =
            year(tokens, at, line, english).or_else(|| month_day(tokens, at, line, english));
        let found = found.map(TokenKind::Value);
        let found = found.or_else(|| month_days(tokens, at, line, english));
        let found = found.or_else(|| plural_unit(tokens, at, english));
        let found = found.or_else(|| half_of_range(tokens, at, english));
        if let (Some(kind), Some(token)) = (found, tokens.get_mut(at)) {
            token.kind = kind;
        }
    }
}

/// The token `back` places before `at`.
fn before<'t, 'a>(tokens: &'t [Token<'a>], at: usize, back: usize) -> Option<&'t Token<'a>> {
    at.checked_sub(back).and_then(|at| tokens.get(at))
}

/// The digits of a number that is written as bare digits, with no sign, no mark
/// that joins it to another number, and nothing after it that [`makes_amount`]
/// accepts. Invisible characters in the number do not count.
fn bare<'t>(
    tokens: &'t [Token<'_>],
    at: usize,
    line: &str,
    english: &English,
) -> Option<&'t Digits> {
    let token = tokens.get(at)?;
    let TokenKind::Value(Value::Cardinal { amount, .. }) = &token.kind else {
        return None;
    };
    let written = line.get(token.span.start..token.span.end)?;
    let plain = shows(written, amount.integer.as_str()) && !amount.negative;
    let signed = before(tokens, at, 1).is_some_and(|last| last.kind == TokenKind::Minus);
    let after = tokens.get(at + 1..).unwrap_or_default();
    let alone = !signed && !makes_amount(after, english) && !joined(line, token);
    (plain && alone).then_some(&amount.integer)
}

/// Whether the tokens after a number make it an amount.
fn makes_amount(after: &[Token<'_>], english: &English) -> bool {
    let fraction = |next: &Token<'_>| matches!(next.kind, TokenKind::Value(Value::Fraction { .. }));
    let measured = after
        .first()
        .is_some_and(|next| fraction(next) || counts(next));
    measured || scales_number(after, english)
}

/// A bare four-digit number, read as a year.
fn year(tokens: &[Token<'_>], at: usize, line: &str, english: &English) -> Option<Value> {
    let digits = bare(tokens, at, line, english)?;
    let amount = match &tokens.get(at)?.kind {
        TokenKind::Value(Value::Cardinal { amount, .. }) => amount,
        _ => return None,
    };
    is_year(amount).then(|| Value::year(digits.clone()))
}

/// A day of 1 to 31 one space after the name of a month, as in `May 5`, or in
/// the British reading also `May 5th`.
fn month_day(tokens: &[Token<'_>], at: usize, line: &str, english: &English) -> Option<Value> {
    let digits = day(tokens, at, line, english)?;
    let start = tokens.get(at)?.span.start;
    let dated = follows_month(before(tokens, at, 1), line, start, english);
    let day = digits.as_str().parse::<u8>().ok()?;
    let said = || Value::ordinal(digits.clone(), "", Agreement::default());
    (dated && (1..=31).contains(&day)).then(said)
}

/// Whether `last` is the name of a month one space before `start`.
pub(super) fn follows_month(
    last: Option<&Token<'_>>,
    line: &str,
    start: usize,
    english: &English,
) -> bool {
    let Some((TokenKind::Word(name), end)) = last.map(|last| (&last.kind, last.span.end)) else {
        return false;
    };
    let spaced = line.get(end..start).is_some_and(|gap| shows(gap, " "));
    spaced && english.months.iter().any(|month| shows(name, month))
}

/// A range of days one space after the name of a month, as in `May 5-6`, in the
/// British reading. No amount, half of the day, compound or joined number may
/// follow the range.
fn month_days<'a>(
    tokens: &[Token<'a>],
    at: usize,
    line: &str,
    english: &English,
) -> Option<TokenKind<'a>> {
    let token = tokens.get(at)?;
    let TokenKind::Value(value) = &token.kind else {
        return None;
    };
    let days = range_days(value, english)?;
    let next = tokens.get(at + 1..).unwrap_or_default();
    let amount = makes_amount(next, english) || next.first().and_then(half).is_some();
    let after = line.get(token.span.end..)?;
    let alone = !amount && !joined(line, token) && !starts_compound(after);
    let dated = follows_month(before(tokens, at, 1), line, token.span.start, english);
    (alone && dated).then_some(days)
}

/// The digits of a bare number, or in the British reading of a bare or ordinal
/// number that starts no compound.
fn day<'t>(
    tokens: &'t [Token<'_>],
    at: usize,
    line: &str,
    english: &English,
) -> Option<&'t Digits> {
    let digits = bare(tokens, at, line, english);
    if english.british.is_none() {
        return digits;
    }
    let token = tokens.get(at)?;
    let digits = digits.or_else(|| ordinal(token));
    let after = line.get(token.span.end..)?;
    digits.filter(|_| !starts_compound(after))
}

/// The digits of a number that is written with an ordinal suffix.
fn ordinal<'t>(token: &'t Token<'_>) -> Option<&'t Digits> {
    match &token.kind {
        TokenKind::Ordinal {
            value: Value::Ordinal { value, .. },
            ..
        } => Some(value),
        _ => None,
    }
}

/// Whether a hyphen joins the number before `after` to a word, as in
/// `1st-class` and `5-year`.
pub(super) fn starts_compound(after: &str) -> bool {
    let mut seen = visible_chars(after);
    seen.next().is_some_and(is_hyphen) && seen.next().is_some_and(is_letter)
}

/// Whether the token names what the number before it counts.
pub(super) fn counts(token: &Token<'_>) -> bool {
    match &token.kind {
        TokenKind::Unit { .. } | TokenKind::Currency { .. } => true,
        TokenKind::Fixed(symbol) => symbol == "%",
        _ => false,
    }
}

/// Whether a mark joins the token to another number. Invisible characters do
/// not count.
fn joined(line: &str, token: &Token<'_>) -> bool {
    let before = line.get(..token.span.start).unwrap_or_default();
    let after = line.get(token.span.end..).unwrap_or_default();
    joins(visible_chars(before).rev()) || joins(visible_chars(after))
}

/// Whether `chars` starts with a mark that joins numbers, then a digit.
pub(super) fn joins(mut chars: impl Iterator<Item = char>) -> bool {
    chars.next().is_some_and(joins_numbers) && chars.next().is_some_and(|c| c.is_ascii_digit())
}

pub(super) fn joins_numbers(c: char) -> bool {
    is_range_mark(c) || matches!(c, '/' | ':' | '.')
}

/// Puts the currency of a sum after its magnitude, as in `$5 million`. The plural
/// magnitude of a sum is read as the singular, so `$5 millions` reads the same.
fn magnitudes(tokens: &mut [Token<'_>], english: &English) {
    for at in 2..tokens.len() {
        let Some([amount, sign, scale]) = tokens.get_mut(at - 2..=at) else {
            continue;
        };
        let currency = matches!(sign.kind, TokenKind::Currency { .. });
        let counted = matches!(
            amount.kind,
            TokenKind::Value(Value::Cardinal { .. } | Value::Range { .. } | Value::Fraction { .. })
        );
        if currency && counted {
            move_currency(sign, scale, english);
        }
    }
}

/// Swaps the currency and the token after it, if that token is a magnitude.
fn move_currency<'a>(sign: &mut Token<'a>, scale: &mut Token<'a>, english: &English) {
    let single = singular_magnitude(scale, english);
    if single.is_none() && !is_magnitude(scale, english) {
        return;
    }
    let Some(plural) = pluralized(&sign.kind, english) else {
        return;
    };
    sign.kind = plural;
    if let Some(single) = single {
        scale.kind = single;
    }
    std::mem::swap(sign, scale);
}

/// Whether the token is read as the word for a magnitude in any letter case, as in
/// `million`, and as in `millions` after [`magnitudes`] made it singular.
pub(crate) fn is_magnitude(token: &Token<'_>, english: &English) -> bool {
    let scales = scales(english);
    let named = |word: &str| scales.iter().any(|scale| shows_in_any_case(word, scale));
    match &token.kind {
        TokenKind::Word(word) => named(word),
        TokenKind::Title { word, .. } => named(word),
        _ => false,
    }
}

/// Whether the token is the plural of the word for a magnitude, as in `millions`.
pub(super) fn is_plural_magnitude(token: &Token<'_>, english: &English) -> bool {
    singular_magnitude(token, english).is_some()
}

/// Returns the singular for the plural of the word for a magnitude, and `None`
/// for any other token.
fn singular_magnitude<'a>(token: &Token<'a>, english: &English) -> Option<TokenKind<'a>> {
    let (written, spoken, stop) = match &token.kind {
        TokenKind::Word(written) => (*written, *written, None),
        TokenKind::Title {
            written,
            word,
            stop,
        } => (*written, word.as_str(), *stop),
        _ => return None,
    };
    let word = singular_scale(spoken, english)?.clone();
    Some(TokenKind::Title {
        written,
        word,
        stop,
    })
}

/// The word for a magnitude whose plural is `word` in any letter case.
fn singular_scale<'a>(word: &str, english: &'a English) -> Option<&'a String> {
    let mut scales = scales(english).into_iter();
    scales.find(|scale| shows_in_any_case(word, &english.plural(scale)))
}

/// Whether the pack lists `written` as a title that is read as a magnitude or its
/// plural.
pub(super) fn titles_scale(written: &str, data: &NumberData, english: &English) -> bool {
    let title = data.titles.get(&key(written));
    title.is_some_and(|word| names_scale(word, english))
}

/// Whether `word` is the word for a magnitude or its plural, in any letter case.
fn names_scale(word: &str, english: &English) -> bool {
    let mut scales = scales(english).into_iter();
    let single = scales.any(|scale| shows_in_any_case(word, scale));
    single || singular_scale(word, english).is_some()
}

pub(super) fn scales(english: &English) -> [&String; 3] {
    [&english.thousand, &english.million, &english.billion]
}

/// The unit or currency after a fraction whose numerator is not 1, or after a
/// whole number and a fraction, in the plural, as in `3/4 km` and `2 1/2 km`.
fn plural_unit<'a>(tokens: &[Token<'a>], at: usize, english: &English) -> Option<TokenKind<'a>> {
    let fraction = matches!(
        before(tokens, at, 1)?.kind,
        TokenKind::Value(Value::Fraction { .. })
    );
    if !fraction || ends_in_one_part(tokens.get(..at)?) {
        return None;
    }
    pluralized(&tokens.get(at)?.kind, english)
}

/// Whether `tokens` end in a fraction whose numerator is 1, with no whole number
/// before it, as in `1/2`.
pub(super) fn ends_in_one_part(tokens: &[Token<'_>]) -> bool {
    let mut last = tokens.iter().rev().map(|token| &token.kind);
    let Some(TokenKind::Value(Value::Fraction { numerator, .. })) = last.next() else {
        return false;
    };
    let mixed = matches!(last.next(), Some(TokenKind::Value(Value::Cardinal { .. })));
    !mixed && is_one(numerator)
}

pub(super) fn is_one(digits: &Digits) -> bool {
    digits.as_str().trim_start_matches('0') == "1"
}

fn pluralized<'a>(kind: &TokenKind<'a>, english: &English) -> Option<TokenKind<'a>> {
    match kind {
        TokenKind::Unit { written, word } => Some(TokenKind::Unit {
            written,
            word: english.plural(word),
        }),
        TokenKind::Currency {
            word,
            code,
            hundredth,
            ..
        } => Some(TokenKind::Currency {
            word: english.plural(word),
            code: code.clone(),
            minor: None,
            hundredth: *hundredth,
        }),
        _ => None,
    }
}

/// The `am` or `pm` after a range, as in `4-5pm`.
fn half_of_range<'a>(tokens: &[Token<'a>], at: usize, english: &English) -> Option<TokenKind<'a>> {
    let (written, period) = half(tokens.get(at)?)?;
    let last = &before(tokens, at, 1)?.kind;
    if !matches!(last, TokenKind::Value(Value::Range { .. })) {
        return None;
    }
    let word = english.period(period).to_owned();
    let stop = None;
    Some(TokenKind::Title {
        written,
        word,
        stop,
    })
}

/// The half of the day that the token writes.
fn half<'a>(token: &Token<'a>) -> Option<(&'a str, Meridiem)> {
    let TokenKind::Word(written) = token.kind else {
        return None;
    };
    let (_, period) = PERIODS.iter().find(|(name, _)| shows(written, name))?;
    Some((written, *period))
}
