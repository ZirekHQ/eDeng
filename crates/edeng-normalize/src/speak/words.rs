//! Cardinal numbers in words.

use crate::{Digits, NumberWords};

/// The largest number that is read in words.
const LARGEST: usize = 999_999_999;

pub(super) fn number(digits: &Digits) -> Option<usize> {
    let number = digits.as_str().parse().ok();
    number.filter(|number| *number <= LARGEST)
}

fn word(list: &[String], at: usize) -> &str {
    list.get(at).map_or("", String::as_str)
}

/// The words of `number`, which is at most [`LARGEST`].
pub(super) fn cardinal(words: &NumberWords, number: usize) -> Vec<&str> {
    if number == 0 {
        return vec![word(&words.units, 0)];
    }
    let groups = [
        scaled(words, number / 1_000_000, &words.million),
        scaled(words, number / 1000 % 1000, &words.thousand),
        below_thousand(words, number % 1000),
    ];
    join(words, groups)
}

fn join<'a, const N: usize>(words: &'a NumberWords, groups: [Vec<&'a str>; N]) -> Vec<&'a str> {
    let filled: Vec<_> = groups.into_iter().filter(|g| !g.is_empty()).collect();
    filled.join(&words.and.as_str())
}

/// `count` of `scale`. One of a scale is the scale alone.
fn scaled<'a>(words: &'a NumberWords, count: usize, scale: &'a str) -> Vec<&'a str> {
    let mut out = match count {
        0 => return Vec::new(),
        1 => Vec::new(),
        _ => below_thousand(words, count),
    };
    out.push(scale);
    out
}

fn below_thousand(words: &NumberWords, number: usize) -> Vec<&str> {
    let rest = number % 100;
    let (tens, unit) = if rest < 20 {
        (None, rest)
    } else {
        (Some(word(&words.tens, rest / 10 - 2)), rest % 10)
    };
    let unit = (unit > 0).then(|| word(&words.units, unit));
    let groups = [
        scaled(words, number / 100, &words.hundred),
        tens.into_iter().collect(),
        unit.into_iter().collect(),
    ];
    join(words, groups)
}
