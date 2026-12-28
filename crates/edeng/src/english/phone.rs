//! Which numbers are a telephone number.

use edeng_normalize::{Amount, Digits, English, NumberData, Value};
use unicode_normalization::char::is_combining_mark;

use super::endings::is_round;
use super::revise::{joins_numbers, names_scale, scales};
use super::{end, ends_run, is_grouped, starts_run};
use crate::expand::key;
use crate::forms::{is_hyphen, is_range_mark};
use crate::token::is_letter;
use crate::visible::{is_invisible, shows_in_any_case, visible_chars};

/// The written eras that make the numbers before them years.
const ERAS: [&str; 4] = ["AD", "BC", "CE", "BCE"];

/// The telephone number with an area code at the start of `text`, and the text
/// after it, as in `212-555-1234`, or `212) 555-1234` when `before` ends with the
/// opening parenthesis. A `1-` may come before it. A currency sign, a percent sign
/// or a unit symbol that belongs to the numbers makes them none. With a space alone
/// and no `1-`, as in `212 555-1234`, so do the word for one of these, a magnitude,
/// and two numbers that both end in 0, unless the second starts with 0.
pub(super) fn with_area_code<'a>(
    data: &NumberData,
    before: &str,
    text: &'a str,
) -> Option<(Value, &'a str)> {
    let (area, rest) = text.split_at_checked(3).filter(|(area, _)| is_code(area))?;
    let local = after_mark(before, rest);
    let (low, high, rest) = local_number(
        data,
        local.or_else(|| rest.strip_prefix(char::is_whitespace))?,
    )?;
    let coded = follows_country_code(before);
    let marked = coded || local.is_some();
    let sure = marked || !(are_round(&low, &high) || name_follows(data, rest));
    let phone = sure && has_phone_digits(&low, &high) && !is_measured(data, before, rest);
    let alone = coded || starts_run(data, before);
    let found = alone && ends_run(data, rest) && phone;
    let value = telephone(&[area, low.integer.as_str(), high.integer.as_str()])?;
    found.then_some((value, rest))
}

/// The telephone number whose digits are those of `parts`.
pub(super) fn telephone(parts: &[&str]) -> Option<Value> {
    Digits::new(&parts.concat()).map(Value::telephone)
}

/// Whether `text` starts with the country code 1, a hyphen or a dash, and a
/// telephone number with an area code, as in `1-212 555-1234`.
pub(super) fn starts_with_country_code(data: &NumberData, text: &str) -> bool {
    let code = text.strip_prefix('1');
    let number = code.and_then(|rest| rest.strip_prefix(is_range_mark));
    number.is_some_and(|number| with_area_code(data, "1-", number).is_some())
}

/// The text after the mark that joins an area code to the number after it: a
/// hyphen, a dash, or a closing parenthesis when `before` ends with the opening
/// one. Spaces, a hyphen or a dash may follow the parenthesis.
fn after_mark<'a>(before: &str, rest: &'a str) -> Option<&'a str> {
    let closed = rest.strip_prefix(')').filter(|_| before.ends_with('('));
    let spaced = |rest: &'a str| rest.trim_start_matches(char::is_whitespace);
    let closed = closed.map(|rest| {
        rest.strip_prefix(is_range_mark)
            .unwrap_or_else(|| spaced(rest))
    });
    closed.or_else(|| rest.strip_prefix(is_range_mark))
}

/// The two numbers without a group mark that a hyphen or a dash joins at the start
/// of `text`, and the text after them.
fn local_number<'a>(data: &NumberData, text: &'a str) -> Option<(Amount, Amount, &'a str)> {
    let (_, low, rest) = end(data, text)?;
    let (_, high, rest) = end(data, rest.strip_prefix(is_range_mark)?)?;
    let grouped = is_grouped(data, text.strip_suffix(rest)?);
    (!grouped).then_some((low, high, rest))
}

/// Whether `before` ends with the country code 1 and a hyphen or a dash, as in
/// `1-212-555-1234`. A digit or a mark that joins numbers before the 1 makes it no
/// country code, as in `21-212-555-1234`.
fn follows_country_code(before: &str) -> bool {
    let code = before.strip_suffix(is_range_mark);
    let more = code.and_then(|code| code.strip_suffix('1'));
    more.is_some_and(|more| !more.ends_with(|c: char| c.is_ascii_digit() || joins_numbers(c)))
}

/// Whether `digits` are three digits, the first neither 0 nor 1, as in an area code.
fn is_code(digits: &str) -> bool {
    let written = digits.bytes().all(|digit| digit.is_ascii_digit());
    written && digits.len() == 3 && !digits.starts_with(['0', '1'])
}

/// Whether `low` and `high`, joined by a hyphen or a dash between `before` and
/// `rest`, are a local telephone number, as in `555-1234`. A sum is none, and
/// neither are numbers before a percent sign, a unit, a currency or a magnitude,
/// years before an era, or two numbers that both end in 0, unless the second
/// starts with 0.
pub(super) fn is_phone(
    data: &NumberData,
    before: &str,
    [low, high]: [&Amount; 2],
    rest: &str,
) -> bool {
    let range = are_round(low, high) || era_follows(rest) || name_follows(data, rest);
    has_phone_digits(low, high) && !range && !is_measured(data, before, rest)
}

/// Whether both numbers end in 0 and the second does not start with 0.
fn are_round(low: &Amount, high: &Amount) -> bool {
    !high.integer.as_str().starts_with('0') && is_round(low) && is_round(high)
}

/// Whether a currency sign, a percent sign or a unit symbol belongs to the numbers
/// between `before` and `rest`.
fn is_measured(data: &NumberData, before: &str, rest: &str) -> bool {
    let unit = || data.units.contains_key(&key(word_after(rest)));
    sign_leads(data, before) || sign_follows(data, rest) || unit()
}

/// Whether one of [`ERAS`], perhaps with full stops as in `B.C.`, starts `rest`,
/// perhaps after a gap.
fn era_follows(rest: &str) -> bool {
    let after = rest.trim_start_matches(is_gap);
    let in_word = |c: &char| *c == '.' || is_letter(*c) || is_combining_mark(*c);
    let written = visible_chars(after).take_while(in_word);
    let written: String = written.filter(|c| *c != '.').collect();
    ERAS.contains(&written.as_str())
}

/// Whether `low` has three digits, the first neither 0 nor 1, and `high` has
/// four, with no decimal part in either.
fn has_phone_digits(low: &Amount, high: &Amount) -> bool {
    let whole = low.fraction.is_none() && high.fraction.is_none();
    whole && is_code(low.integer.as_str()) && high.integer.as_str().len() == 4
}

/// Whether a currency sign at the end of `before`, perhaps before a gap or a minus
/// sign, belongs to the number after it, and not to one before it as in
/// `5€ 555-1234`.
fn sign_leads(data: &NumberData, before: &str) -> bool {
    let text = before.trim_end_matches(is_gap);
    let text = text.strip_suffix(['-', '−']).unwrap_or(text);
    let text = text.trim_end_matches(is_gap);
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

/// The word at the start of `rest`, perhaps after a gap or a hyphen, or an empty
/// text.
fn word_after(rest: &str) -> &str {
    let after = rest.strip_prefix(is_hyphen).unwrap_or(rest);
    let after = after.trim_start_matches(is_gap);
    let in_word = |c| is_letter(c) || is_combining_mark(c) || is_invisible(c);
    after.split(|c| !in_word(c)).next().unwrap_or_default()
}

/// Whether the word at the start of `rest`, perhaps after a gap or a hyphen, is
/// the word for a unit, a currency or its hundredths, a percentage or a magnitude,
/// or a title that is read as a magnitude.
fn name_follows(data: &NumberData, rest: &str) -> bool {
    let Some(english) = &data.english else {
        return false;
    };
    let written = word_after(rest);
    let named = |word: &String| {
        let shown = |word: &str| !word.is_empty() && shows_in_any_case(written, word);
        shown(word) || shown(&english.plural(word))
    };
    let title = data.titles.get(&key(written));
    names(data, english).any(named) || title.is_some_and(|word| names_scale(word, english))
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
