//! Readings that depend on the tokens around a number: years, days after a
//! month, sums with a magnitude, mixed numbers and the half of the day after a
//! range.

use edeng_normalize::{is_year, Agreement, Digits, English, NumberData, Value};

use super::PERIODS;
use crate::forms::{follows, goes_on};
use crate::token::{Token, TokenKind};

/// Rewrites the tokens whose reading depends on their neighbours.
pub(crate) fn revise(tokens: &mut [Token<'_>], line: &str, data: &NumberData) {
    let Some(english) = &data.english else {
        return;
    };
    magnitudes(tokens, english);
    for at in 0..tokens.len() {
        let found = year(tokens, at, line).or_else(|| month_day(tokens, at, line, english));
        let found = found.map(TokenKind::Value);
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

/// The digits of a number that is written as bare digits, with no sign and no
/// mark that joins it to another number.
fn bare<'t>(tokens: &'t [Token<'_>], at: usize, line: &str) -> Option<&'t Digits> {
    let token = tokens.get(at)?;
    let TokenKind::Value(Value::Cardinal { amount, .. }) = &token.kind else {
        return None;
    };
    let written = line.get(token.span.start..token.span.end)?;
    let plain = written == amount.integer.as_str() && !amount.negative;
    let signed = before(tokens, at, 1).is_some_and(|last| last.kind == TokenKind::Minus);
    let counted = tokens.get(at + 1).is_some_and(counts);
    let alone = !signed && !counted && !joined(line, token);
    (plain && alone).then_some(&amount.integer)
}

/// A bare four-digit number, read as a year.
fn year(tokens: &[Token<'_>], at: usize, line: &str) -> Option<Value> {
    let digits = bare(tokens, at, line)?;
    let amount = match &tokens.get(at)?.kind {
        TokenKind::Value(Value::Cardinal { amount, .. }) => amount,
        _ => return None,
    };
    is_year(amount).then(|| Value::year(digits.clone()))
}

/// A day of 1 to 31 one space after the name of a month, as in `May 5`.
fn month_day(tokens: &[Token<'_>], at: usize, line: &str, english: &English) -> Option<Value> {
    let digits = bare(tokens, at, line)?;
    let month = before(tokens, at, 1)?;
    let TokenKind::Word(name) = month.kind else {
        return None;
    };
    let spaced = line.get(month.span.end..tokens.get(at)?.span.start) == Some(" ");
    let named = english.months.iter().any(|month| month == name);
    let day = digits.as_str().parse::<u8>().ok()?;
    let ordinal = || Value::ordinal(digits.clone(), "", Agreement::default());
    (spaced && named && (1..=31).contains(&day)).then(ordinal)
}

/// Whether the token names what the number before it counts.
fn counts(token: &Token<'_>) -> bool {
    match &token.kind {
        TokenKind::Unit { .. } | TokenKind::Currency { .. } => true,
        TokenKind::Fixed(symbol) => symbol == "%",
        _ => false,
    }
}

/// Whether a mark joins the token to another number.
fn joined(line: &str, token: &Token<'_>) -> bool {
    let before = line.get(..token.span.start).unwrap_or_default();
    let after = line.get(token.span.end..).unwrap_or_default();
    let mut marks = ['-', '–', '/', ':', '.'].into_iter();
    marks.any(|mark| follows(before, mark) || goes_on(after, mark))
}

/// Puts the currency of a sum after its magnitude, as in `$5 million`.
fn magnitudes(tokens: &mut [Token<'_>], english: &English) {
    for at in 2..tokens.len() {
        let Some([amount, sign, scale]) = tokens.get_mut(at - 2..=at) else {
            continue;
        };
        let TokenKind::Currency { word, .. } = &sign.kind else {
            continue;
        };
        let counted = matches!(amount.kind, TokenKind::Value(Value::Cardinal { .. }));
        if counted && is_magnitude(scale, english) {
            let word = english.plural(word);
            sign.kind = TokenKind::Currency { word, minor: None };
            std::mem::swap(sign, scale);
        }
    }
}

fn is_magnitude(token: &Token<'_>, english: &English) -> bool {
    let scales = [&english.thousand, &english.million, &english.billion];
    matches!(token.kind, TokenKind::Word(word) if scales.iter().any(|scale| *scale == word))
}

/// The unit of a whole number and a fraction, in the plural, as in `2 1/2 km`.
fn plural_unit<'a>(tokens: &[Token<'a>], at: usize, english: &English) -> Option<TokenKind<'a>> {
    let TokenKind::Unit { written, word } = &tokens.get(at)?.kind else {
        return None;
    };
    let fraction = &before(tokens, at, 1)?.kind;
    let whole = &before(tokens, at, 2)?.kind;
    let fraction = matches!(fraction, TokenKind::Value(Value::Fraction { .. }));
    let mixed = fraction && matches!(whole, TokenKind::Value(Value::Cardinal { .. }));
    let word = english.plural(word);
    mixed.then_some(TokenKind::Unit { written, word })
}

/// The `am` or `pm` after a range, as in `4-5pm`.
fn half_of_range<'a>(tokens: &[Token<'a>], at: usize, english: &English) -> Option<TokenKind<'a>> {
    let TokenKind::Word(written) = tokens.get(at)?.kind else {
        return None;
    };
    let last = &before(tokens, at, 1)?.kind;
    if !matches!(last, TokenKind::Value(Value::Range { .. })) {
        return None;
    }
    let (_, period) = PERIODS.iter().find(|(name, _)| *name == written)?;
    let word = english.period(*period).to_owned();
    let stop = None;
    Some(TokenKind::Title {
        written,
        word,
        stop,
    })
}
