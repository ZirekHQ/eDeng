//! Which two joined numbers are a local telephone number.

use edeng_normalize::{Amount, English, NumberData};
use unicode_normalization::char::is_combining_mark;

use super::revise::scales;
use crate::expand::key;
use crate::forms::is_hyphen;
use crate::token::is_letter;
use crate::visible::{is_invisible, shows_in_any_case};

/// Whether `low` and `high`, joined by a hyphen or a dash between `before` and
/// `rest`, are a local telephone number, as in `555-1234`. A sum is none, and
/// neither are numbers before a percent sign, a unit, a currency or a magnitude.
pub(super) fn is_phone(
    data: &NumberData,
    before: &str,
    [low, high]: [&Amount; 2],
    rest: &str,
) -> bool {
    let counts = || sign_leads(data, before) || sign_follows(data, rest);
    has_phone_digits(low, high) && !counts() && !name_follows(data, rest)
}

/// Whether `low` has three digits, the first neither 0 nor 1, and `high` has
/// four, with no decimal part in either.
fn has_phone_digits(low: &Amount, high: &Amount) -> bool {
    let whole = low.fraction.is_none() && high.fraction.is_none();
    let (low, high) = (low.integer.as_str(), high.integer.as_str());
    whole && low.len() == 3 && high.len() == 4 && !low.starts_with(['0', '1'])
}

/// Whether a currency sign at the end of `before`, perhaps before a gap, belongs
/// to the number after it, and not to one before it as in `5€ 555-1234`.
fn sign_leads(data: &NumberData, before: &str) -> bool {
    let text = before.trim_end_matches(is_gap);
    let apart = text.len() < before.len();
    let taken = |more: &str| apart && more.ends_with(|c: char| c.is_ascii_digit());
    let mut signs = data.signs.keys();
    signs.any(|sign| {
        text.strip_suffix(sign.as_str())
            .is_some_and(|more| !taken(more))
    })
}

/// Whether a percent sign at the start of `rest`, perhaps after a gap, or a
/// currency sign there that belongs to the number before it, and not to one after
/// it as in `555-1234 $5`.
fn sign_follows(data: &NumberData, rest: &str) -> bool {
    let after = rest.trim_start_matches(is_gap);
    let apart = after.len() < rest.len();
    let taken = |more: &str| {
        let more = if apart { more.trim_start() } else { more };
        starts_with_amount(data, more)
    };
    let mut signs = data.signs.keys();
    let priced = |sign: &String| {
        let more = after.strip_prefix(sign.as_str());
        more.is_some_and(|more| !taken(more))
    };
    after.starts_with('%') || signs.any(priced)
}

/// Whether `text` starts with a number, perhaps with a minus sign or without its
/// zero, as in `-5` and `.99`.
fn starts_with_amount(data: &NumberData, text: &str) -> bool {
    let text = text.strip_prefix(['-', '−']).unwrap_or(text);
    let text = text.strip_prefix(data.decimal.as_str()).unwrap_or(text);
    text.starts_with(|c: char| c.is_ascii_digit())
}

/// Whether the word at the start of `rest`, perhaps after a gap or a hyphen, names
/// a unit, a currency, a percentage or a magnitude.
fn name_follows(data: &NumberData, rest: &str) -> bool {
    let Some(english) = &data.english else {
        return false;
    };
    let after = rest.strip_prefix(is_hyphen).unwrap_or(rest);
    let after = after.trim_start_matches(is_gap);
    let in_word = |c| is_letter(c) || is_combining_mark(c) || is_invisible(c);
    let written = after.split(|c| !in_word(c)).next().unwrap_or_default();
    let named = |word: &String| {
        let shown = |word: &str| !word.is_empty() && shows_in_any_case(written, word);
        shown(word) || shown(&english.plural(word))
    };
    data.units.contains_key(&key(written)) || names(data, english).any(named)
}

/// The words for the units, the currencies and their hundredths, a percentage and
/// the magnitudes.
fn names<'a>(data: &'a NumberData, english: &'a English) -> impl Iterator<Item = &'a String> {
    let money = data.currencies.values().chain(data.minor.values());
    let listed = data.units.values().chain(money);
    listed
        .chain(english.symbols.get("%"))
        .chain(scales(english))
}

fn is_gap(c: char) -> bool {
    c.is_whitespace() || is_invisible(c)
}
