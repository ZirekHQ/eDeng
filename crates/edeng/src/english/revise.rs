//! Readings that depend on the tokens around a number: years, days after a
//! month, sums with a magnitude, mixed numbers and the half of the day after a
//! range.

use edeng_normalize::{is_year, Agreement, Digits, English, NumberData, Value};

use super::PERIODS;
use crate::token::{is_letter, Token, TokenKind};
use crate::visible::{shows, visible_chars};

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
/// that joins it to another number, and no unit, currency, `%`, magnitude word
/// or fraction after it. Invisible characters in the number do not count.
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
    let next = tokens.get(at + 1);
    let counted = next.is_some_and(|next| {
        let fraction = matches!(next.kind, TokenKind::Value(Value::Fraction { .. }));
        fraction || counts(next) || is_magnitude(next, english)
    });
    let alone = !signed && !counted && !joined(line, token);
    (plain && alone).then_some(&amount.integer)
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
    let month = before(tokens, at, 1)?;
    let TokenKind::Word(name) = month.kind else {
        return None;
    };
    let gap = line.get(month.span.end..tokens.get(at)?.span.start)?;
    let spaced = shows(gap, " ");
    let named = english.months.iter().any(|month| shows(name, month));
    let day = digits.as_str().parse::<u8>().ok()?;
    let said = || Value::ordinal(digits.clone(), "", Agreement::default());
    (spaced && named && (1..=31).contains(&day)).then(said)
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
    digits.filter(|_| !starts_compound(line, token))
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

/// Whether a hyphen joins the token to a word after it, as in `1st-class` and
/// `5-year`.
fn starts_compound(line: &str, token: &Token<'_>) -> bool {
    let after = line.get(token.span.end..).unwrap_or_default();
    let mut seen = visible_chars(after);
    seen.next() == Some('-') && seen.next().is_some_and(is_letter)
}

/// Whether the token names what the number before it counts.
fn counts(token: &Token<'_>) -> bool {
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
fn joins(mut chars: impl Iterator<Item = char>) -> bool {
    let mark = |c| matches!(c, '-' | '–' | '/' | ':' | '.');
    chars.next().is_some_and(mark) && chars.next().is_some_and(|c| c.is_ascii_digit())
}

/// Puts the currency of a sum after its magnitude, as in `$5 million`.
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
        let moves = currency && counted && is_magnitude(scale, english);
        if let Some(plural) = pluralized(&sign.kind, english).filter(|_| moves) {
            sign.kind = plural;
            std::mem::swap(sign, scale);
        }
    }
}

pub(crate) fn is_magnitude(token: &Token<'_>, english: &English) -> bool {
    let scales = [&english.thousand, &english.million, &english.billion];
    matches!(token.kind, TokenKind::Word(word) if scales.iter().any(|scale| shows(word, scale)))
}

/// The unit or currency after a fraction whose numerator is not 1, or after a
/// whole number and a fraction, in the plural, as in `3/4 km` and `2 1/2 km`.
fn plural_unit<'a>(tokens: &[Token<'a>], at: usize, english: &English) -> Option<TokenKind<'a>> {
    let TokenKind::Value(Value::Fraction { numerator, .. }) = &before(tokens, at, 1)?.kind else {
        return None;
    };
    let whole = before(tokens, at, 2).map(|token| &token.kind);
    let mixed = matches!(whole, Some(TokenKind::Value(Value::Cardinal { .. })));
    if !mixed && numerator.as_str().trim_start_matches('0') == "1" {
        return None;
    }
    pluralized(&tokens.get(at)?.kind, english)
}

fn pluralized<'a>(kind: &TokenKind<'a>, english: &English) -> Option<TokenKind<'a>> {
    match kind {
        TokenKind::Unit { written, word } => Some(TokenKind::Unit {
            written,
            word: english.plural(word),
        }),
        TokenKind::Currency { word, code, .. } => Some(TokenKind::Currency {
            word: english.plural(word),
            code: code.clone(),
            minor: None,
        }),
        _ => None,
    }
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
    let (_, period) = PERIODS.iter().find(|(name, _)| shows(written, name))?;
    let word = english.period(*period).to_owned();
    let stop = None;
    Some(TokenKind::Title {
        written,
        word,
        stop,
    })
}
