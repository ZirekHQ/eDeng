//! The `'s` after a number, which ends the last word of the number.

use std::mem;

use edeng_normalize::{NumberData, Piece};

use crate::token::{Token, TokenKind};
use crate::visible::shows;

/// Joins each number to the `'s` that touches it, as in `May 5's`. Changes
/// nothing in a pack without English numbers.
pub(crate) fn possessives<'a>(
    tokens: Vec<Token<'a>>,
    line: &str,
    data: &NumberData,
) -> Vec<Token<'a>> {
    if data.english.is_none() {
        return tokens;
    }
    let mut out: Vec<Token<'a>> = Vec::with_capacity(tokens.len());
    for token in tokens {
        match out.last_mut().filter(|last| owns(last, &token, line)) {
            Some(last) => join(last, token.span.end),
            None => out.push(token),
        }
    }
    out
}

/// Makes `number` a possessive that ends at `end`.
fn join(number: &mut Token<'_>, end: usize) {
    let kind = mem::replace(&mut number.kind, TokenKind::Unread);
    number.kind = TokenKind::Possessive(Box::new(kind));
    number.span.end = end;
}

/// Whether `number` is a number, and `next` an `s` after one apostrophe.
fn owns(number: &Token<'_>, next: &Token<'_>, line: &str) -> bool {
    let counted = matches!(
        number.kind,
        TokenKind::Value(_) | TokenKind::Ordinal { .. } | TokenKind::Days { .. }
    );
    let ending = matches!(next.kind, TokenKind::Word(word) if shows(word, "s") || shows(word, "S"));
    let gap = line.get(number.span.end..next.span.start);
    counted && ending && gap.is_some_and(|gap| shows(gap, "'") || shows(gap, "’"))
}

/// `said` with `'s` at the end of its last word. A plural, as in `two thirds`,
/// sounds the same with the ending and stays as it is.
pub(crate) fn possessive(mut said: Vec<Piece>) -> Vec<Piece> {
    if let Some(Piece::Word(word) | Piece::Written(word)) = said.last_mut() {
        if !word.ends_with('s') {
            word.push_str("'s");
        }
    }
    said
}
