//! The tokens that are read in words or fixed sounds in place of their text.

use edeng_normalize::{
    speak, Agreement, Amount, British, Digits, English, NumberData, Piece, Value,
};

use crate::english::{decade, is_year_range, names_one, possessive, scales_number};
use crate::expand::key;
use crate::token::{Token, TokenFormat, TokenKind};

/// Whether the pack loads number words. Without them, money, units, titles and
/// fixed symbols are read as written.
pub(crate) fn speaks(data: &NumberData) -> bool {
    !data.words.units.is_empty() || data.english.is_some()
}

/// For each token, what is said in place of its text. A token that is read as
/// written has nothing.
pub(crate) fn readings(tokens: &[Token<'_>], format: &TokenFormat) -> Vec<Vec<Piece>> {
    let each = tokens.iter().enumerate();
    let said = each.map(|(at, token)| {
        let before = tokens.get(..at).unwrap_or_default();
        let after = tokens.get(at + 1..).unwrap_or_default();
        let mut said = reading(before, token, after, format);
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
        Piece::Word(text) | Piece::Written(text) | Piece::Sounds(text) | Piece::Fixed(text) => {
            !text.is_empty()
        }
        _ => false,
    }
}

fn reading(
    before: &[Token<'_>],
    token: &Token<'_>,
    after: &[Token<'_>],
    format: &TokenFormat,
) -> Vec<Piece> {
    match &token.kind {
        TokenKind::Possessive(owner) => {
            let said = said(before, owner, &[], format);
            let singular = names_one(&said, before, owner, &format.numbers);
            possessive(said, singular)
        }
        TokenKind::Decade(years) => decade(said(before, years, &[], format), &format.numbers),
        kind => said(before, kind, after, format),
    }
}

/// What is said for a token of `kind`, without the ending of a possessive or a
/// decade.
fn said(
    before: &[Token<'_>],
    kind: &TokenKind<'_>,
    after: &[Token<'_>],
    format: &TokenFormat,
) -> Vec<Piece> {
    let data = &format.numbers;
    match kind {
        TokenKind::Value(value) => number(before, value, after, format),
        TokenKind::Ordinal { value, .. } => speak(value, data),
        TokenKind::Days { from, to } => days(before, *from, *to, format),
        TokenKind::Minus => vec![Piece::Word(data.words.minus.clone())],
        _ if !speaks(data) => Vec::new(),
        kind => listed(before.last(), kind, format),
    }
}

/// What is said for a token that a list of the pack names.
fn listed(last: Option<&Token<'_>>, kind: &TokenKind<'_>, format: &TokenFormat) -> Vec<Piece> {
    let data = &format.numbers;
    match kind {
        TokenKind::Unit { word, .. } => counted(last, kind, word, data),
        TokenKind::Currency { word, .. } if data.english.is_some() => {
            counted(last, kind, word, data)
        }
        TokenKind::Currency { word, .. } => vec![Piece::Written(word.clone())],
        TokenKind::Title { word, .. } => {
            let words = word.split_whitespace().map(str::to_owned);
            words.map(Piece::Written).collect()
        }
        TokenKind::Fixed(symbol) => fixed(symbol, format),
        _ => Vec::new(),
    }
}

/// The word of a symbol of `[numbers.english]`, else its fixed sounds.
fn fixed(symbol: &str, format: &TokenFormat) -> Vec<Piece> {
    let english = format.numbers.english.as_ref();
    let word = english.and_then(|english| english.symbols.get(symbol));
    let word = word.cloned().map(Piece::Word);
    let sounds = || format.fixed.get(symbol).cloned().map(Piece::Fixed);
    word.or_else(sounds).into_iter().collect()
}

/// The words of a number. Before a unit or an English currency, only those said
/// before its word.
fn amount(value: &Value, after: &[Token<'_>], data: &NumberData) -> Vec<Piece> {
    let next = after.first();
    let measured = next.and_then(|next| measure(value, next.kind.owner(), data));
    let counted = measured.map(|(before, _)| before);
    let counted = counted.or_else(|| scaled(value, after, data));
    counted.unwrap_or_else(|| speak(value, data))
}

/// The ends of a range before a magnitude, as in `1200-1500 million`. None for a
/// range that can only be years, as in `1980-90 million`, unless it is a sum.
fn scaled(value: &Value, after: &[Token<'_>], data: &NumberData) -> Option<Vec<Piece>> {
    let english = data.english.as_ref()?;
    let counted = !is_year_range(value) || is_sum(after);
    (counted && scales_number(after, english)).then(|| ends(value, data))?
}

/// Whether the second of the tokens after a number is a currency, which follows the
/// magnitude of a sum such as `$5 million`.
fn is_sum(after: &[Token<'_>]) -> bool {
    let currency = |token: &Token<'_>| matches!(token.kind.owner(), TokenKind::Currency { .. });
    after.get(1).is_some_and(currency)
}

/// The two ends of a range as counts, which are never read as years, or none
/// when `value` is no range.
fn ends(value: &Value, data: &NumberData) -> Option<Vec<Piece>> {
    let Value::Range { from, to, .. } = value else {
        return None;
    };
    Some(speak(&Value::count_range(from.clone(), to.clone()), data))
}

/// What is said for a number, after "and" if it is the fraction of a mixed
/// number, or after "the" if it is a British day after its month.
fn number(
    before: &[Token<'_>],
    value: &Value,
    after: &[Token<'_>],
    format: &TokenFormat,
) -> Vec<Piece> {
    let data = &format.numbers;
    let last = before.last();
    let joint = mixed_and(last, value, data).or_else(|| month_the(before, value, format));
    let said = amount(value, after, data).into_iter();
    let written = usize::from(the_is_replaced(before, value, format));
    joint.into_iter().chain(said.skip(written)).collect()
}

/// The "the" between a month and its day in the British reading, as in `May 5`,
/// unless a "the" is directly before the month, as in `the May 5 election`.
/// [`revise`](crate::english::revise) makes an ordinal value only for such a
/// day: other ordinals are [`TokenKind::Ordinal`].
fn month_the(before: &[Token<'_>], value: &Value, format: &TokenFormat) -> Option<Piece> {
    let british = format.numbers.english.as_ref()?.british.as_ref()?;
    let day = matches!(value, Value::Ordinal { .. });
    let written = is_the(before.iter().nth_back(1), british, format);
    (day && !written).then(|| Piece::Word(british.the.clone()))
}

/// The words of a range of British days: "the fifth to" before the date that has
/// the last day, or "the fifth to the sixth" after a month or before "of".
fn days(before: &[Token<'_>], from: u8, to: Option<u8>, format: &TokenFormat) -> Vec<Piece> {
    let data = &format.numbers;
    let Some(english) = &data.english else {
        return Vec::new();
    };
    let Some(british) = &english.british else {
        return Vec::new();
    };
    let (first, last) = days_the(before, to, english, british, format);
    let said = |the: bool, day: u8| {
        let the = the.then(|| Piece::Word(british.the.clone()));
        the.into_iter().chain(ordinal(day, data))
    };
    let mut out: Vec<Piece> = said(first, from).collect();
    out.push(Piece::Word(english.to.clone()));
    out.extend(to.into_iter().flat_map(|day| said(last, day)));
    out
}

/// Whether "the" is said before the first and before the last day of a range.
/// After a month, a "the" directly before the month replaces both. Otherwise, a
/// "the" directly before the range replaces the first, and another determiner
/// replaces both.
fn days_the(
    before: &[Token<'_>],
    to: Option<u8>,
    english: &English,
    british: &British,
    format: &TokenFormat,
) -> (bool, bool) {
    let last = before.last();
    if to.is_some() && is_one_of(last, &english.months, format) {
        let the = !is_the(before.iter().nth_back(1), british, format);
        return (the, the);
    }
    let other = is_other_determiner(last, british, format);
    (!other && !is_the(last, british, format), !other)
}

fn ordinal(day: u8, data: &NumberData) -> Vec<Piece> {
    let digits = Digits::new(&day.to_string());
    let value = digits.map(|digits| Value::ordinal(digits, "", Agreement::default()));
    value.map_or_else(Vec::new, |value| speak(&value, data))
}

/// Whether the text already has a determiner in the place of the "the" that a
/// British date starts with, as in `the 5 May` and `every 5 May`. In a range,
/// `a 5-6 May` replaces it for the last day too, but `the 5-6 May` does not.
fn the_is_replaced(before: &[Token<'_>], value: &Value, format: &TokenFormat) -> bool {
    let english = format.numbers.english.as_ref();
    let Some(british) = english.and_then(|english| english.british.as_ref()) else {
        return false;
    };
    let replaced = match before {
        [.., first, last] if matches!(last.kind, TokenKind::Days { .. }) => {
            is_other_determiner(Some(first), british, format)
        }
        _ => determines(before.last(), british, format),
    };
    matches!(value, Value::Date { .. }) && replaced
}

/// Whether the token is "the" or another determiner of the pack.
fn determines(token: Option<&Token<'_>>, british: &British, format: &TokenFormat) -> bool {
    is_the(token, british, format) || is_other_determiner(token, british, format)
}

/// Whether the token is the word "the" of the pack, in any case.
fn is_the(token: Option<&Token<'_>>, british: &British, format: &TokenFormat) -> bool {
    is_one_of(token, std::slice::from_ref(&british.the), format)
}

fn is_other_determiner(token: Option<&Token<'_>>, british: &British, format: &TokenFormat) -> bool {
    is_one_of(token, &british.determiners, format)
}

/// Whether the token is one of `words`, in any case.
fn is_one_of(token: Option<&Token<'_>>, words: &[String], format: &TokenFormat) -> bool {
    let Some(TokenKind::Word(written)) = token.map(|token| &token.kind) else {
        return false;
    };
    let written = format.spoken(written).to_lowercase();
    words.iter().any(|word| word.to_lowercase() == written)
}

/// The "and" between a whole number and its fraction, as in `1 1/2`.
fn mixed_and(last: Option<&Token<'_>>, value: &Value, data: &NumberData) -> Option<Piece> {
    let english = data.english.as_ref()?;
    let Value::Fraction { .. } = value else {
        return None;
    };
    let last = &last?.kind;
    let whole = matches!(last, TokenKind::Value(Value::Cardinal { .. }));
    whole.then(|| Piece::Word(english.and.clone()))
}

/// What is said at a unit or currency word.
fn counted(
    last: Option<&Token<'_>>,
    kind: &TokenKind<'_>,
    word: &str,
    data: &NumberData,
) -> Vec<Piece> {
    let measured = match last.map(|last| &last.kind) {
        Some(TokenKind::Value(value)) => measure(value, kind, data),
        _ => None,
    };
    let alone = || vec![Piece::Written(word.to_owned())];
    measured.map_or_else(alone, |(_, from)| from)
}

/// The words of a counted amount: those said at the number, and those said at
/// the unit or currency. A half or quarter of one is said before the unit.
fn measure(
    value: &Value,
    next: &TokenKind<'_>,
    data: &NumberData,
) -> Option<(Vec<Piece>, Vec<Piece>)> {
    if let Value::Range { .. } = value {
        return several(value, next, data);
    }
    let Value::Cardinal { amount, .. } = value else {
        return None;
    };
    let amount = amount.clone();
    match next {
        TokenKind::Unit { written, .. } => Some(unit(amount, key(written), data)),
        TokenKind::Currency {
            word,
            hundredth: true,
            ..
        } => hundredths(value, &amount, word, data),
        TokenKind::Currency { code, .. } => money(amount, code, data),
        _ => None,
    }
}

/// `measure` for a unit.
fn unit(amount: Amount, unit: String, data: &NumberData) -> (Vec<Piece>, Vec<Piece>) {
    let zero = amount.integer.as_str() == "0";
    split(&Value::unit(amount, unit), zero, data)
}

/// The words of `named`, split where its unit or currency starts.
fn split(named: &Value, zero: bool, data: &NumberData) -> (Vec<Piece>, Vec<Piece>) {
    let mut before = speak(named, data);
    let from = before.split_off(unit_start(&before, zero));
    (before, from)
}

/// `measure` for a range, whose unit or currency is plural. The ends are counts,
/// but a range that can only be years keeps them before a unit.
fn several(
    value: &Value,
    next: &TokenKind<'_>,
    data: &NumberData,
) -> Option<(Vec<Piece>, Vec<Piece>)> {
    let english = data.english.as_ref()?;
    let (TokenKind::Unit { word, .. } | TokenKind::Currency { word, .. }) = next else {
        return None;
    };
    let word = Piece::Written(english.plural(word));
    let years = matches!(next, TokenKind::Unit { .. }) && is_year_range(value);
    let said = if years {
        speak(value, data)
    } else {
        ends(value, data)?
    };
    Some((said, vec![word]))
}

/// `measure` for the hundredths of an English sum, whose `word` is counted by
/// itself.
fn hundredths(
    value: &Value,
    amount: &Amount,
    word: &str,
    data: &NumberData,
) -> Option<(Vec<Piece>, Vec<Piece>)> {
    let word = data.english.as_ref()?.counted(amount, word);
    Some((speak(value, data), vec![Piece::Written(word)]))
}

/// `measure` for an English sum.
fn money(amount: Amount, code: &str, data: &NumberData) -> Option<(Vec<Piece>, Vec<Piece>)> {
    data.english.as_ref()?;
    let zero = amount.integer.as_str() == "0";
    Some(split(&Value::money(amount, code.to_string()), zero, data))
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
