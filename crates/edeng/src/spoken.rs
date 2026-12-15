//! The tokens that are read in words or fixed sounds in place of their text.

use edeng_normalize::{speak, NumberData, Piece, Value};

use crate::expand::key;
use crate::token::{Token, TokenFormat, TokenKind};

/// Whether the pack loads number words. Without them, money, units, titles and
/// fixed symbols are read as written.
pub(crate) fn speaks(data: &NumberData) -> bool {
    !data.words.units.is_empty()
}

/// For each token, what is said in place of its text. A token that is read as
/// written has nothing.
pub(crate) fn readings(tokens: &[Token<'_>], format: &TokenFormat) -> Vec<Vec<Piece>> {
    let each = tokens.iter().enumerate();
    let said = each.map(|(at, token)| {
        let last = at.checked_sub(1).and_then(|at| tokens.get(at));
        let mut said = reading(last, token, tokens.get(at + 1), format);
        said.retain(filled);
        said
    });
    said.collect()
}

/// The words of `tokens`, as they are read.
pub(crate) fn texts(tokens: &[Token<'_>], format: &TokenFormat) -> Vec<String> {
    let each = tokens.iter().zip(readings(tokens, format));
    each.flat_map(|(token, said)| {
        let written = token.word().filter(|_| said.is_empty());
        let written = written.map(|(word, _)| word.to_string());
        written.into_iter().chain(said.into_iter().filter_map(text))
    })
    .collect()
}

fn text(piece: Piece) -> Option<String> {
    match piece {
        Piece::Word(text) | Piece::Written(text) => Some(text),
        _ => None,
    }
}

fn filled(piece: &Piece) -> bool {
    match piece {
        Piece::Word(text) | Piece::Written(text) | Piece::Sounds(text) => !text.is_empty(),
        _ => false,
    }
}

fn reading(
    last: Option<&Token<'_>>,
    token: &Token<'_>,
    next: Option<&Token<'_>>,
    format: &TokenFormat,
) -> Vec<Piece> {
    let data = &format.numbers;
    match &token.kind {
        TokenKind::Value(value) => amount(value, next, data),
        TokenKind::Ordinal { value, .. } => speak(value, data),
        TokenKind::Minus => vec![Piece::Word(data.words.minus.clone())],
        _ if !speaks(data) => Vec::new(),
        kind => listed(last, kind, format),
    }
}

/// What is said for a token that a list of the pack names.
fn listed(last: Option<&Token<'_>>, kind: &TokenKind<'_>, format: &TokenFormat) -> Vec<Piece> {
    match kind {
        TokenKind::Unit { written, word } => unit(last, written, word, &format.numbers),
        TokenKind::Currency { word, .. } | TokenKind::Title { word, .. } => {
            vec![Piece::Written(word.clone())]
        }
        TokenKind::Fixed(symbol) => {
            let sounds = format.fixed.get(symbol).cloned();
            sounds.map(Piece::Sounds).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

/// The words of a number. Before a unit, only those said before the unit word.
fn amount(value: &Value, next: Option<&Token<'_>>, data: &NumberData) -> Vec<Piece> {
    let measured = match next.map(|next| &next.kind) {
        Some(TokenKind::Unit { written, .. }) => measure(value, written, data),
        _ => None,
    };
    measured.map_or_else(|| speak(value, data), |(before, _)| before)
}

fn unit(last: Option<&Token<'_>>, written: &str, word: &str, data: &NumberData) -> Vec<Piece> {
    let measured = match last.map(|last| &last.kind) {
        Some(TokenKind::Value(value)) => measure(value, written, data),
        _ => None,
    };
    let alone = || vec![Piece::Written(word.to_owned())];
    measured.map_or_else(alone, |(_, from)| from)
}

/// The words of a measured amount: those said at the number, and those said at
/// the unit. A half or quarter of one is said before the unit.
fn measure(value: &Value, written: &str, data: &NumberData) -> Option<(Vec<Piece>, Vec<Piece>)> {
    let Value::Cardinal { amount, .. } = value else {
        return None;
    };
    let (amount, unit) = (amount.clone(), key(written));
    let zero = amount.integer.as_str() == "0";
    let mut before = speak(&Value::unit(amount, unit), data);
    let from = before.split_off(unit_start(&before, zero));
    Some((before, from))
}

/// Where the pieces said at the unit start: at the last piece after zero, else
/// at the first written word.
fn unit_start(pieces: &[Piece], zero: bool) -> usize {
    if zero {
        return pieces.len().saturating_sub(1);
    }
    let written = |piece: &Piece| matches!(piece, Piece::Written(_));
    pieces.iter().position(written).unwrap_or(pieces.len())
}
