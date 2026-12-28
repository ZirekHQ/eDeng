//! What a pack with `[numbers.english]` adds to recognition: dates with a month
//! name, the half of the day after a time, fractions, ranges and years.

use std::collections::BTreeMap;

use edeng_normalize::{
    is_year, Agreement, Amount, British, Digits, English, Meridiem, NumberData, Value,
};

use crate::forms::{self, chains, digits_len, field, follows, goes_on, is_hyphen, is_range_mark};
use crate::load::format::{self, Words};
use crate::normalize::texts;
use crate::token::is_letter;
use crate::visible::{lower, visible_chars};

mod days;
mod endings;
mod phone;
mod revise;

pub(crate) use days::days;
pub(crate) use endings::{decade, endings, names_one, possessive, scales_number, split_endings};
pub(crate) use revise::revise;

/// The halves of the day, as written.
const PERIODS: [(&str, Meridiem); 8] = [
    ("am", Meridiem::Am),
    ("pm", Meridiem::Pm),
    ("AM", Meridiem::Am),
    ("PM", Meridiem::Pm),
    ("a.m", Meridiem::Am),
    ("p.m", Meridiem::Pm),
    ("A.M", Meridiem::Am),
    ("P.M", Meridiem::Pm),
];

/// Adds `[numbers.english]` to `data`.
pub(crate) fn add(data: &mut NumberData, english: &format::English) {
    data.words.minus.clone_from(english.minus.get_ref());
    let suffixes = english.ordinal_suffixes.get_ref().iter();
    let suffixes = suffixes.map(|suffix| suffix.get_ref().clone());
    data.ordinals.extend(suffixes);
    let words = words(english);
    data.fixed.extend(words.symbols.keys().cloned());
    data.english = Some(words);
}

fn words(pack: &format::English) -> English {
    let mut out = English::default();
    lists(&mut out, pack);
    scales(&mut out, pack);
    others(&mut out, pack);
    out.plurals = map(pack.plurals.as_ref());
    out.symbols = map(pack.symbols.as_ref());
    out.british = pack.british.as_ref().map(british);
    out
}

fn british(pack: &format::British) -> British {
    let mut out = British::default();
    out.the.clone_from(pack.the.get_ref());
    out.of.clone_from(pack.of.get_ref());
    out.determiners = pack.determiners.as_ref().map(texts).unwrap_or_default();
    out
}

fn lists(out: &mut English, pack: &format::English) {
    out.units = texts(&pack.units);
    out.tens = texts(&pack.tens);
    out.ordinal_units = texts(&pack.ordinal_units);
    out.ordinal_tens = texts(&pack.ordinal_tens);
    out.ordinal_scales = texts(&pack.ordinal_scales);
    out.months = texts(&pack.months);
}

fn scales(out: &mut English, pack: &format::English) {
    out.hundred.clone_from(pack.hundred.get_ref());
    out.thousand.clone_from(pack.thousand.get_ref());
    out.million.clone_from(pack.million.get_ref());
    out.billion.clone_from(pack.billion.get_ref());
    out.point.clone_from(pack.point.get_ref());
    out.oh.clone_from(pack.oh.get_ref());
    out.and.clone_from(pack.and.get_ref());
    out.to.clone_from(pack.to.get_ref());
}

fn others(out: &mut English, pack: &format::English) {
    out.oclock.clone_from(pack.oclock.get_ref());
    out.am.clone_from(pack.am.get_ref());
    out.pm.clone_from(pack.pm.get_ref());
    out.second.clone_from(pack.second.get_ref());
    out.half.clone_from(pack.half.get_ref());
    out.quarter.clone_from(pack.quarter.get_ref());
}

fn map(list: Option<&Words>) -> BTreeMap<String, String> {
    let entries = list.into_iter().flatten();
    let entries = entries.map(|(name, word)| (name.clone(), word.get_ref().clone()));
    entries.collect()
}

/// The value at `at` that only English writes, and its bytes.
pub(crate) fn form(data: &NumberData, line: &str, at: usize) -> Option<(Value, usize)> {
    let english = data.english.as_ref()?;
    let (before, text) = (line.get(..at)?, line.get(at..)?);
    let found = named_date(data, english, text)
        .or_else(|| half_day(data, line, at))
        .or_else(|| fraction(data, before, text))
        .or_else(|| phone::with_area_code(data, before, text))
        .or_else(|| range(data, before, text));
    let (value, rest) = found?;
    Some((value, text.len() - rest.len()))
}

/// A day, the name of a month and perhaps a year, as in `9 May 2026` but not
/// `9 May's`. The British reading also takes a day with an ordinal suffix, as
/// in `9th May`.
fn named_date<'a>(data: &NumberData, english: &English, text: &'a str) -> Option<(Value, &'a str)> {
    let (day, rest) = field(text, 1..=2, 1..=31)?;
    let british = english.british.as_ref();
    let suffix = rest.strip_prefix(is_hyphen).unwrap_or(rest);
    let unsuffixed = british.and_then(|_| after_suffix(data, suffix));
    let rest = unsuffixed.unwrap_or(rest);
    let rest = rest.strip_prefix(' ')?;
    let mut months = (1u8..).zip(&english.months);
    let (month, rest) = months.find_map(|(month, name)| Some((month, word(rest, name)?)))?;
    if goes_on_after_apostrophe(rest) {
        return None;
    }
    let year = rest.strip_prefix(' ');
    let year = year.and_then(|rest| field(rest, 4..=4, 1000..=2999));
    let (year, rest) = year.map_or((None, rest), |(year, rest)| (Some(year), rest));
    Some((Value::date(day, month, year), rest))
}

/// The text after an ordinal suffix of the pack, if `text` starts with one.
fn after_suffix<'a>(data: &NumberData, text: &'a str) -> Option<&'a str> {
    let mut suffixes = data.ordinals.iter();
    suffixes.find_map(|suffix| word(text, suffix))
}

/// The text after `word`, if `text` starts with it and no letter follows.
fn word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(word).filter(|_| !word.is_empty())?;
    (!rest.starts_with(is_letter)).then_some(rest)
}

/// Whether `text` starts with an apostrophe and a letter, as after `May` in
/// `May's`.
fn goes_on_after_apostrophe(text: &str) -> bool {
    let rest = text.strip_prefix(['\'', '’']);
    rest.is_some_and(|rest| rest.starts_with(is_letter))
}

/// A time and the half of the day after it, as in `3:30 pm`.
fn half_day<'a>(data: &NumberData, line: &'a str, at: usize) -> Option<(Value, &'a str)> {
    let time = timed(data, line, at).or_else(|| bare_hour(line, at))?;
    let (hour, minute, second, rest) = time;
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let mut periods = PERIODS.iter();
    let (period, rest) = periods.find_map(|(name, period)| Some((*period, word(rest, name)?)))?;
    Some((Value::clock(hour, minute, second, Some(period)), rest))
}

/// An hour, its minutes, perhaps its seconds, and the text after them.
type Time<'a> = (u8, u8, Option<u8>, &'a str);

fn timed<'a>(data: &NumberData, line: &'a str, at: usize) -> Option<Time<'a>> {
    let (value, len) = forms::moment(data, line, at)?;
    let Value::Clock {
        hour,
        minute,
        second,
        ..
    } = value
    else {
        return None;
    };
    Some((hour, minute, second, line.get(at + len..)?))
}

/// An hour of 1 to 12 written without minutes, as in `3pm`.
fn bare_hour(line: &str, at: usize) -> Option<Time<'_>> {
    let (before, text) = (line.get(..at)?, line.get(at..)?);
    let (hour, rest) = field(text, 1..=2, 1..=12)?;
    (!follows(before, ':')).then_some((hour, 0, None, rest))
}

/// The part of a sum below one that is written without its zero, as in `$.99`.
pub(crate) fn cents(data: &NumberData, line: &str, at: usize) -> Option<(Value, usize)> {
    data.english.as_ref()?;
    let (before, text) = (line.get(..at)?, line.get(at..)?);
    let rest = text.strip_prefix(data.decimal.as_str())?;
    let digits = rest.get(..digits_len(rest))?;
    let amount = Amount::new(false, Digits::new("0")?, Some(Digits::new(digits)?));
    let value = Value::cardinal(amount, Agreement::default());
    priced(data, before).then(|| (value, data.decimal.len() + digits.len()))
}

/// Whether a currency sign ends `before`.
fn priced(data: &NumberData, before: &str) -> bool {
    data.signs
        .keys()
        .any(|sign| before.ends_with(sign.as_str()))
}

/// Whether `text` starts with `word` in any letter case and no letter follows.
fn starts_with_word(text: &str, word: &str) -> bool {
    let mut text = lower(text.chars());
    let starts = lower(word.chars()).all(|c| text.next() == Some(c));
    starts && !text.next().is_some_and(is_letter)
}

/// Whether the word for a magnitude or its plural, or a title that is read as one,
/// starts `rest`, perhaps after spaces or a hyphen.
fn magnitude_follows(data: &NumberData, rest: &str) -> bool {
    let Some(english) = data.english.as_ref() else {
        return false;
    };
    let after = rest
        .strip_prefix(is_hyphen)
        .unwrap_or_else(|| rest.trim_start());
    let starts = |scale: &str| !scale.is_empty() && starts_with_word(after, scale);
    let named = |scale: &&String| starts(scale) || starts(&english.plural(scale));
    let titled = || revise::titles_scale(phone::word_after(rest), data, english);
    revise::scales(english).iter().any(named) || titled()
}

/// A proper fraction with a denominator of 2 to 10, 16, 32 or 100 that is no
/// part of a longer run, as in `3/4`. After a currency sign it is one only
/// before a magnitude, as in `$1/2 million`.
fn fraction<'a>(data: &NumberData, before: &str, text: &'a str) -> Option<(Value, &'a str)> {
    let (top, rest) = text.split_at_checked(digits_len(text))?;
    let rest = rest.strip_prefix('/')?;
    let (bottom, rest) = rest.split_at_checked(digits_len(rest))?;
    let parsed = |digits: &str| digits.parse::<u32>().ok();
    let (count, of) = (parsed(top)?, parsed(bottom)?);
    let usual = matches!(of, 2..=10 | 16 | 32 | 100);
    let proper = usual && count > 0 && count < of;
    let unpriced = !priced(data, before) || magnitude_follows(data, rest);
    let alone = !follows(before, '/') && !goes_on(rest, '/') && unpriced;
    let value = Value::fraction(Digits::new(top)?, Digits::new(bottom)?);
    (proper && alone).then_some((value, rest))
}

/// Two numbers joined by a hyphen or a dash, the second the higher or the last
/// two digits of a later year, as in `5-10` and `2024-25`. No hyphen or dash
/// joins a third number to them. A group mark in either end makes both counts,
/// as in `1,200-1,500`. Two numbers that are a local telephone number are returned
/// as one, and a country code before an area code starts no range.
fn range<'a>(data: &NumberData, before: &str, text: &'a str) -> Option<(Value, &'a str)> {
    let (from, low, rest) = end(data, text)?;
    let (to, high, rest) = end(data, rest.strip_prefix(is_range_mark)?)?;
    let alone = starts_run(data, before) && ends_run(data, rest);
    let grouped = is_grouped(data, text.strip_suffix(rest)?);
    if alone && !grouped && phone::is_phone(data, before, [&low, &high], rest) {
        let value = phone::telephone(&[low.integer.as_str(), high.integer.as_str()])?;
        return Some((value, rest));
    }
    let rising = from < to || (!grouped && is_short_year(&low, &high));
    let found = alone && rising && !phone::starts_with_country_code(data, text);
    found.then(|| (span(grouped, low, high), rest))
}

/// Whether no hyphen or dash joins a number or an ordinal at the end of `before`
/// to the number after it.
fn starts_run(data: &NumberData, before: &str) -> bool {
    !chains(visible_chars(before).rev()) && !follows_ordinal(data, before)
}

/// Whether nothing at the start of `rest` carries on the number before it: no
/// further number, time or ordinal suffix.
fn ends_run(data: &NumberData, rest: &str) -> bool {
    !chains(visible_chars(rest)) && !continues(data, rest)
}

fn span(counted: bool, low: Amount, high: Amount) -> Value {
    if counted {
        return Value::count_range(low, high);
    }
    Value::range(low, high)
}

fn is_grouped(data: &NumberData, written: &str) -> bool {
    !data.group.is_empty() && written.contains(data.group.as_str())
}

/// Whether `before` ends with an ordinal in digits and a hyphen or an en dash,
/// as in `5th-`.
fn follows_ordinal(data: &NumberData, before: &str) -> bool {
    let Some(ordinal) = before.strip_suffix(is_range_mark) else {
        return false;
    };
    let mut numbers = data.ordinals.iter().filter_map(|suffix| {
        let number = ordinal.strip_suffix(suffix.as_str())?;
        Some(number.strip_suffix(is_hyphen).unwrap_or(number))
    });
    numbers.any(|number| number.ends_with(|c: char| c.is_ascii_digit()))
}

/// Whether `rest` makes the number before it a time or an ordinal.
fn continues(data: &NumberData, rest: &str) -> bool {
    goes_on(rest, ':') || after_suffix(data, rest).is_some()
}

/// One end of a range: its size, its amount and the text after it.
fn end<'a>(data: &NumberData, text: &'a str) -> Option<(f64, Amount, &'a str)> {
    let (integer, rest) = whole(data, text)?;
    let decimals = rest.strip_prefix(data.decimal.as_str());
    let decimals = decimals.and_then(|rest| rest.split_at_checked(digits_len(rest)));
    let decimals = decimals.filter(|(digits, _)| !digits.is_empty());
    let (fraction, rest) = decimals.unwrap_or(("", rest));
    let size = format!("{integer}.{fraction}").parse().ok()?;
    let amount = Amount::new(false, Digits::new(&integer)?, Digits::new(fraction));
    Some((size, amount, rest))
}

/// The digits of a whole number without its group marks, and the text after
/// them. Groups are read only after at most three digits, and at most four, so a
/// long run is not scanned again from each of its groups.
fn whole<'a>(data: &NumberData, text: &'a str) -> Option<(String, &'a str)> {
    let (head, mut rest) = text.split_at_checked(digits_len(text))?;
    let mut digits = head.to_owned();
    let groups = if head.len() <= 3 { 4 } else { 0 };
    for _ in 0..groups {
        let Some((group, more)) = next_group(data, rest) else {
            break;
        };
        digits.push_str(group);
        rest = more;
    }
    Some((digits, rest))
}

/// A group mark and three digits at the start of `text`.
fn next_group<'a>(data: &NumberData, text: &'a str) -> Option<(&'a str, &'a str)> {
    let mark = Some(data.group.as_str()).filter(|mark| !mark.is_empty())?;
    let rest = text.strip_prefix(mark)?;
    let (digits, rest) = rest.split_at_checked(digits_len(rest))?;
    (digits.len() == 3).then_some((digits, rest))
}

/// Whether `value` is a range that can only be years, as in `1980-90` and `1999-00`.
pub(crate) fn is_year_range(value: &Value) -> bool {
    matches!(value, Value::Range { from, to, .. } if is_short_year(from, to))
}

/// A year and the last two digits of a later one in its century, or `00` of the
/// next century.
fn is_short_year(low: &Amount, high: &Amount) -> bool {
    let number = |amount: &Amount| amount.integer.as_str().parse::<u32>().ok();
    let short = high.integer.as_str().len() == 2 && high.fraction.is_none();
    let (from, to) = (number(low).map(|low| low % 100), number(high));
    let later = from < to || (to == Some(0) && from > to);
    is_year(low) && short && later
}
