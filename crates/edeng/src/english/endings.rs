//! The `'s` or `s` after a number, which ends the last word of the number.

use std::mem;

use edeng_normalize::{is_year, Amount, NumberData, Piece, Value};

use crate::token::{Token, TokenKind};
use crate::visible::shows;

/// Joins each number to the `'s` that touches it, as in `May 5's`, and each decade
/// to the `s` that touches it, as in `1990s` and `1980-90s`. Changes nothing in a
/// pack without English numbers.
pub(crate) fn endings<'a>(tokens: Vec<Token<'a>>, line: &str, data: &NumberData) -> Vec<Token<'a>> {
    if data.english.is_none() {
        return tokens;
    }
    let mut out: Vec<Token<'a>> = Vec::with_capacity(tokens.len());
    for token in tokens {
        let ending = out.last().and_then(|last| ending(last, &token, line));
        match out.last_mut().zip(ending) {
            Some((last, ending)) => join(last, ending, token.span.end),
            None => out.push(token),
        }
    }
    out
}

/// Makes a token of a number and the ending after it.
type Ending<'a> = fn(Box<TokenKind<'a>>) -> TokenKind<'a>;

/// Puts `ending` on `number`, which then ends at `end`.
fn join<'a>(number: &mut Token<'a>, ending: Ending<'a>, end: usize) {
    let kind = mem::replace(&mut number.kind, TokenKind::Unread);
    number.kind = ending(Box::new(kind));
    number.span.end = end;
}

/// The ending that `next` is for `number`: an `s` after one apostrophe, or an `s`
/// that touches a decade.
fn ending<'a>(number: &Token<'a>, next: &Token<'a>, line: &str) -> Option<Ending<'a>> {
    let is_s = matches!(next.kind, TokenKind::Word(word) if shows(word, "s") || shows(word, "S"));
    let gap = line.get(number.span.end..next.span.start)?;
    let owned = shows(gap, "'") || shows(gap, "’");
    if is_s && owned && is_number(&number.kind) {
        return Some(TokenKind::Possessive);
    }
    (is_s && shows(gap, "") && ends_in_decade(&number.kind)).then_some(TokenKind::Decade)
}

fn is_number(kind: &TokenKind<'_>) -> bool {
    matches!(
        kind,
        TokenKind::Value(_) | TokenKind::Ordinal { .. } | TokenKind::Days { .. }
    )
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

/// `said` with `'s` at the end of its last word. A plural, as in `two thirds`,
/// sounds the same with the ending and stays as it is.
pub(crate) fn possessive(mut said: Vec<Piece>) -> Vec<Piece> {
    if let Some(word) = last_word(&mut said).filter(|word| !word.ends_with('s')) {
        word.push_str("'s");
    }
    said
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
