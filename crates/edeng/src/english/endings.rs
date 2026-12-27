//! The `'s` or `s` after a number or an amount, which ends its last word.

use std::mem;

use edeng_normalize::{is_year, Amount, English, NumberData, Piece, Value};

use super::revise::{counts, is_magnitude};
use crate::expand::{is_amount, key};
use crate::token::{Token, TokenKind};
use crate::visible::shows;
use crate::Span;

/// Splits the `'s` off each unit after an amount and each magnitude, as in
/// `5 km's` and `$5 million's`, so that both are recognized. [`endings`] joins the
/// parts. Changes nothing in a pack without English numbers.
pub(crate) fn split_endings<'a>(tokens: Vec<Token<'a>>, data: &NumberData) -> Vec<Token<'a>> {
    let Some(english) = &data.english else {
        return tokens;
    };
    let mut out: Vec<Token<'a>> = Vec::with_capacity(tokens.len());
    for token in tokens {
        let measures = |stem: &Token<'_>| is_amount(out.last()) && is_unit(stem, data);
        let parts = parts(&token);
        match parts.filter(|[stem, _]| is_magnitude(stem, english) || measures(stem)) {
            Some(parts) => out.extend(parts),
            None => out.push(token),
        }
    }
    out
}

fn is_unit(token: &Token<'_>, data: &NumberData) -> bool {
    matches!(token.kind, TokenKind::Word(word) if data.units.contains_key(&key(word)))
}

/// Whether the token is the word for a magnitude, with or without the `'s` that
/// [`endings`] leaves on it.
pub(crate) fn names_magnitude(token: &Token<'_>, english: &English) -> bool {
    let stem = parts(token).map(|[stem, _]| stem);
    is_magnitude(stem.as_ref().unwrap_or(token), english)
}

/// A word that ends in `'s`, as the word before the apostrophe and the `s`.
fn parts<'a>(token: &Token<'a>) -> Option<[Token<'a>; 2]> {
    let TokenKind::Word(written) = token.kind else {
        return None;
    };
    let (stem, ending) = written.rsplit_once(['\'', '’'])?;
    let Span { start, end } = token.span;
    let word = |written, start, end| Token {
        kind: TokenKind::Word(written),
        span: Span::new(start, end),
    };
    let stem = word(stem, start, start + stem.len());
    let ending = word(ending, end - ending.len(), end);
    is_s(&ending).then_some([stem, ending])
}

fn is_s(token: &Token<'_>) -> bool {
    matches!(token.kind, TokenKind::Word(word) if shows(word, "s") || shows(word, "S"))
}

/// Joins each number and each amount to the `'s` that touches it, as in `May 5's`
/// and `$5's`, and each decade to the `s` that touches it, as in `1990s` and
/// `1980-90s`. A magnitude without a currency is again the word as written. Changes
/// nothing in a pack without English numbers.
pub(crate) fn endings<'a>(
    tokens: Vec<Token<'a>>,
    line: &'a str,
    data: &NumberData,
) -> Vec<Token<'a>> {
    let Some(english) = &data.english else {
        return tokens;
    };
    let mut out: Vec<Token<'a>> = Vec::with_capacity(tokens.len());
    for token in tokens {
        match ending(&out, &token, line, english) {
            Some(ending) => join(&mut out, ending, token.span.end, line),
            None => out.push(token),
        }
    }
    out
}

/// What an `s` after a token makes of it.
#[derive(Clone, Copy)]
enum Ending {
    Possessive,
    Decade,
    /// The word as it is written, with its `'s`.
    Written,
}

/// Puts `ending` on the last of `tokens`. The token it touches then ends at `end`.
fn join<'a>(tokens: &mut [Token<'a>], ending: Ending, end: usize, line: &'a str) {
    if let Some(touched) = touched(tokens).and_then(|at| tokens.get_mut(at)) {
        touched.span.end = end;
    }
    let Some(Token { kind, span }) = tokens.last_mut() else {
        return;
    };
    let owner = Box::new(mem::replace(kind, TokenKind::Unread));
    *kind = match ending {
        Ending::Possessive => TokenKind::Possessive(owner),
        Ending::Decade => TokenKind::Decade(owner),
        Ending::Written => TokenKind::Word(line.get(span.start..span.end).unwrap_or_default()),
    };
}

/// The place of the token that is written last: the last one, or the one before a
/// currency sign that is read after its amount.
fn touched(tokens: &[Token<'_>]) -> Option<usize> {
    let last = tokens.len().checked_sub(1)?;
    let start = |at: usize| tokens.get(at).map(|token| token.span.start);
    let moved = last.checked_sub(1).filter(|at| start(*at) > start(last));
    Some(moved.unwrap_or(last))
}

/// The ending that `next` is for the last of `tokens`: an `s` after one
/// apostrophe, or an `s` that touches a decade.
fn ending(tokens: &[Token<'_>], next: &Token<'_>, line: &str, english: &English) -> Option<Ending> {
    let last = tokens.last().filter(|_| is_s(next))?;
    let end = tokens.get(touched(tokens)?)?.span.end;
    let gap = line.get(end..next.span.start)?;
    if shows(gap, "") {
        return ends_in_decade(&last.kind).then_some(Ending::Decade);
    }
    let owned = shows(gap, "'") || shows(gap, "’");
    let possessive = is_number(&last.kind) || is_counted(last, english);
    let written = || is_magnitude(last, english).then_some(Ending::Written);
    let found = possessive.then_some(Ending::Possessive).or_else(written);
    found.filter(|_| owned)
}

fn is_number(kind: &TokenKind<'_>) -> bool {
    matches!(
        kind,
        TokenKind::Value(_) | TokenKind::Ordinal { .. } | TokenKind::Days { .. }
    )
}

/// Whether the token names what a number counts and is read as a word. A `%` that
/// the pack gives only sounds has no word to end.
fn is_counted(token: &Token<'_>, english: &English) -> bool {
    let spoken = match &token.kind {
        TokenKind::Fixed(symbol) => english.symbols.contains_key(symbol),
        _ => true,
    };
    spoken && counts(token)
}

/// Whether the number is a year that ends in 0, or a range from a year to a whole
/// number that ends in 0, as in `1990-2000` and `1980-90`.
fn ends_in_decade(kind: &TokenKind<'_>) -> bool {
    match kind {
        TokenKind::Value(Value::Year { digits, .. }) => digits.as_str().ends_with('0'),
        TokenKind::Value(Value::Range { from, to, .. }) => is_year(from) && is_round(to),
        _ => false,
    }
}

/// Whether `amount` is a whole number that ends in 0.
fn is_round(amount: &Amount) -> bool {
    amount.fraction.is_none() && amount.integer.as_str().ends_with('0')
}

/// `said` with `'s` at the end of its last word. A plural that ends in `s`, as in
/// `two thirds`, sounds the same with the ending and stays as it is. `singular`
/// says that the last word is no plural.
pub(crate) fn possessive(mut said: Vec<Piece>, singular: bool) -> Vec<Piece> {
    let takes = |word: &&mut String| singular || !word.ends_with('s');
    if let Some(word) = last_word(&mut said).filter(takes) {
        word.push_str("'s");
    }
    said
}

/// Whether `said` ends in the singular word of the unit or currency `owner`,
/// which counts the amount `before`. A word whose plural is the word itself is
/// singular only for an amount of one.
pub(crate) fn names_one(
    said: &[Piece],
    before: Option<&Token<'_>>,
    owner: &TokenKind<'_>,
    data: &NumberData,
) -> bool {
    let Some((Piece::Word(last) | Piece::Written(last), english)) =
        said.last().zip(data.english.as_ref())
    else {
        return false;
    };
    let (named, has_hundredth) = singular_word(last, owner, data);
    named && (english.plural(last) != *last || is_one(before, has_hundredth))
}

/// Whether `last` is the singular word of `owner` as the pack lists it, and
/// whether `owner` is a currency with a word for its hundredth. The token's own
/// word can already be a plural. The hundredth sign of a split sum has no code.
fn singular_word(last: &String, owner: &TokenKind<'_>, data: &NumberData) -> (bool, bool) {
    match owner {
        TokenKind::Unit { written, .. } => (data.units.get(&key(written)) == Some(last), false),
        TokenKind::Currency {
            code: Some(code), ..
        } => {
            let minor = data.minor.get(code);
            let named = data.currencies.get(code) == Some(last) || minor == Some(last);
            (named, minor.is_some())
        }
        TokenKind::Currency { code: None, .. } => {
            (data.minor.values().any(|minor| minor == last), false)
        }
        _ => (false, false),
    }
}

/// Whether the number that the last word counts is one: the hundredths of a sum
/// that has some, else the whole part. Any other amount with a fraction, as in
/// `1.0`, is not one.
fn is_one(before: Option<&Token<'_>>, has_hundredth: bool) -> bool {
    let Some(TokenKind::Value(Value::Cardinal { amount, .. })) = before.map(|token| &token.kind)
    else {
        return false;
    };
    let digits = match &amount.fraction {
        None => &amount.integer,
        Some(part) if has_hundredth && part.as_str().len() == 2 => match part.as_str() {
            "00" => &amount.integer,
            _ => part,
        },
        Some(_) => return false,
    };
    digits.as_str().trim_start_matches('0') == "1"
}

/// `said` with its last word in the plural.
pub(crate) fn decade(mut said: Vec<Piece>, data: &NumberData) -> Vec<Piece> {
    if let Some((word, english)) = last_word(&mut said).zip(data.english.as_ref()) {
        *word = english.plural(word);
    }
    said
}

fn last_word(said: &mut [Piece]) -> Option<&mut String> {
    match said.last_mut() {
        Some(Piece::Word(word) | Piece::Written(word)) => Some(word),
        _ => None,
    }
}
