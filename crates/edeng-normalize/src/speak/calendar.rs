//! Ordinals, dates and times in words.

use super::words::{cardinal, number};
use crate::{Digits, NumberWords};

fn owned(words: &NumberWords, number: usize) -> Vec<String> {
    let cardinal = cardinal(words, number).into_iter();
    cardinal.map(str::to_owned).collect()
}

/// Puts on the last word the ending that fits its last letter.
fn end(words: &NumberWords, list: &mut [String], consonant: &str, vowel: &str) {
    if let Some(last) = list.last_mut() {
        let letter = last.chars().next_back();
        let after_vowel = letter.is_some_and(|c| words.vowels.contains(c));
        last.push_str(if after_vowel { vowel } else { consonant });
    }
}

pub(super) fn ordinal(words: &NumberWords, value: &Digits, form: &str) -> Vec<String> {
    let Some(number) = number(value) else {
        return Vec::new();
    };
    let (consonant, vowel) = (&words.ordinal_consonant, &words.ordinal_vowel);
    let mut longs = [&consonant.long, &vowel.long].into_iter();
    let long = longs.any(|long| !long.is_empty() && form.ends_with(long.as_str()));
    let mut out = owned(words, number);
    if long {
        end(words, &mut out, &consonant.long, &vowel.long);
    } else {
        end(words, &mut out, &consonant.short, &vowel.short);
    }
    out
}

/// A day or a month with its ending.
fn linked(words: &NumberWords, mut list: Vec<String>) -> Vec<String> {
    end(words, &mut list, &words.date_consonant, &words.date_vowel);
    list
}

pub(super) fn date(words: &NumberWords, day: u8, month: u8, year: Option<u16>) -> Vec<String> {
    let at = usize::from(month).checked_sub(1);
    let name = at.and_then(|at| words.months.get(at));
    let Some(name) = name.filter(|_| month <= 12 && (1..=31).contains(&day)) else {
        return Vec::new();
    };
    let mut out = linked(words, owned(words, day.into()));
    out.extend(linked(words, vec![name.clone()]));
    out.extend(year.into_iter().flat_map(|y| owned(words, y.into())));
    out
}

fn twelve(hour: u8) -> usize {
    match hour % 12 {
        0 => 12,
        hour => hour.into(),
    }
}

/// The word for the hour and the number of the hour.
fn at_hour(words: &NumberWords, hour: u8) -> Vec<String> {
    let mut out = vec![words.hour.clone()];
    out.extend(owned(words, twelve(hour)));
    out
}

/// `and`, a number and the word for what it counts. Zero is not read.
fn counted(words: &NumberWords, number: u8, unit: &str) -> Vec<String> {
    if number == 0 {
        return Vec::new();
    }
    let mut out = vec![words.and.clone()];
    out.extend(owned(words, number.into()));
    out.push(unit.to_owned());
    out
}

pub(super) fn clock(words: &NumberWords, hour: u8, minute: u8, second: Option<u8>) -> Vec<String> {
    let second = second.unwrap_or(0);
    if hour > 23 || minute > 59 || second > 59 {
        return Vec::new();
    }
    if second == 0 {
        return short_time(words, hour, minute);
    }
    let mut out = at_hour(words, hour);
    out.extend(counted(words, minute, &words.minute));
    out.extend(counted(words, second, &words.second));
    out
}

/// A time without seconds.
fn short_time(words: &NumberWords, hour: u8, minute: u8) -> Vec<String> {
    let (hour, rest) = match minute {
        15 => (hour, vec![words.and.clone(), words.quarter.clone()]),
        30 => (hour, vec![words.and.clone(), words.half.clone()]),
        45 => (hour + 1, vec![words.to.clone(), words.quarter.clone()]),
        _ => (hour, counted(words, minute, &words.minute)),
    };
    let mut out = at_hour(words, hour);
    out.extend(rest);
    out
}
