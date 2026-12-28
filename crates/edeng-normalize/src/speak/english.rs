//! English readings, American or British: cardinals, ordinals, years, dates,
//! times, fractions, ranges, money and units.

use super::Piece;
use crate::{Amount, Digits, English, Meridiem, NumberData, Value};

/// The number of digits from which a number is read digit by digit.
const TOO_LONG: usize = 13;

/// The years that a bare four-digit number is read as.
const YEARS: std::ops::RangeInclusive<u64> = 1000..=2099;

pub(super) fn speak(value: &Value, english: &English, data: &NumberData) -> Vec<Piece> {
    let say = Say { english, data };
    match value {
        Value::Money { amount, currency } => say.money(amount, currency),
        Value::Unit { amount, unit } => say.unit(amount, unit),
        other => words(say.plain(other)),
    }
}

fn words(list: Vec<String>) -> Vec<Piece> {
    list.into_iter().map(Piece::Word).collect()
}

fn item(list: &[String], at: u64) -> String {
    let at = usize::try_from(at).ok();
    at.and_then(|at| list.get(at)).cloned().unwrap_or_default()
}

/// Whether `amount` is a whole number that is read as a year when it stands
/// alone.
pub(super) fn is_year(amount: &Amount) -> bool {
    let digits = amount.integer.as_str();
    let number = digits.parse().ok().filter(|_| digits.len() == 4);
    let plain = !amount.negative && amount.fraction.is_none();
    plain && number.is_some_and(|n| YEARS.contains(&n))
}

struct Say<'a> {
    english: &'a English,
    data: &'a NumberData,
}

impl Say<'_> {
    /// The words of a value that names no currency or unit.
    fn plain(&self, value: &Value) -> Vec<String> {
        match value {
            Value::Cardinal { amount, .. } => self.amount(amount),
            Value::Ordinal { value, .. } => self.ordinal_of(value),
            Value::Year { digits } => self.year_of(digits),
            Value::Telephone { digits } => self.digits(digits),
            Value::Fraction {
                numerator,
                denominator,
            } => self.fraction(numerator, denominator),
            Value::Range { from, to, counted } if *counted => {
                self.joined(self.amount(from), self.amount(to))
            }
            Value::Range { from, to, .. } => self.range(from, to),
            other => self.calendar(other),
        }
    }

    fn calendar(&self, value: &Value) -> Vec<String> {
        match value {
            Value::Date { day, month, year } => self.date(*day, *month, *year),
            Value::Clock {
                hour,
                minute,
                second,
                period,
            } => self.clock((*hour, *minute, second.unwrap_or(0)), *period),
            _ => Vec::new(),
        }
    }

    fn amount(&self, amount: &Amount) -> Vec<String> {
        let minus = amount.negative.then(|| self.data.words.minus.clone());
        let mut out: Vec<String> = minus.into_iter().collect();
        out.extend(self.integer(&amount.integer));
        if let Some(fraction) = &amount.fraction {
            out.push(self.english.point.clone());
            out.extend(self.digits(fraction));
        }
        out
    }

    /// The cardinal, or each digit of a number with a leading zero or too long
    /// for one.
    fn integer(&self, digits: &Digits) -> Vec<String> {
        let text = digits.as_str();
        let led = text.len() > 1 && text.starts_with('0');
        match text.parse() {
            Ok(number) if !led => self.cardinal(number),
            _ => self.digits(digits),
        }
    }

    fn digits(&self, digits: &Digits) -> Vec<String> {
        let each = digits.as_str().bytes();
        let each = each.map(|digit| item(&self.english.units, u64::from(digit - b'0')));
        each.collect()
    }

    /// The words of `number`, or of each of its digits from [`TOO_LONG`]
    /// digits on.
    fn cardinal(&self, number: u64) -> Vec<String> {
        match Digits::new(&number.to_string()) {
            Some(long) if long.as_str().len() >= TOO_LONG => self.digits(&long),
            _ => self.grouped(number),
        }
    }

    fn grouped(&self, number: u64) -> Vec<String> {
        if number == 0 {
            return vec![item(&self.english.units, 0)];
        }
        let mut out = self.thousands(number);
        out.extend(self.british_and(number / 1000, number % 1000));
        out.extend(self.below_thousand(number % 1000));
        out
    }

    /// The groups of `number` from the thousands up.
    fn thousands(&self, number: u64) -> Vec<String> {
        let english = self.english;
        let scales = [
            (1_000_000_000, &english.billion),
            (1_000_000, &english.million),
            (1_000, &english.thousand),
        ];
        let groups = scales.into_iter();
        let groups = groups.flat_map(|(size, word)| self.scaled(number / size % 1000, word));
        groups.collect()
    }

    /// The "and" that British English says before `low`, when `low` is from 1
    /// to 99 and `high`, the count of hundreds or thousands above it, is not
    /// zero.
    fn british_and(&self, high: u64, low: u64) -> Option<String> {
        let joined = self.english.british.is_some() && high > 0 && (1..100).contains(&low);
        joined.then(|| self.english.and.clone())
    }

    fn scaled(&self, count: u64, scale: &str) -> Vec<String> {
        if count == 0 {
            return Vec::new();
        }
        let mut out = self.below_thousand(count);
        out.push(scale.to_owned());
        out
    }

    fn below_thousand(&self, number: u64) -> Vec<String> {
        let mut out = match number / 100 {
            0 => Vec::new(),
            count => vec![
                item(&self.english.units, count),
                self.english.hundred.clone(),
            ],
        };
        out.extend(self.british_and(number / 100, number % 100));
        out.extend(self.below_hundred(number % 100));
        out
    }

    fn below_hundred(&self, number: u64) -> Vec<String> {
        match number {
            0 => Vec::new(),
            1..=19 => vec![item(&self.english.units, number)],
            _ => {
                let mut out = vec![item(&self.english.tens, number / 10 - 2)];
                out.extend(self.below_hundred(number % 10));
                out
            }
        }
    }

    fn ordinal_of(&self, digits: &Digits) -> Vec<String> {
        let number = digits.as_str().parse().ok();
        let number = number.filter(|_| digits.as_str().len() < TOO_LONG);
        let said = number.map_or_else(|| self.digits(digits), |number| self.cardinal(number));
        self.last_as_ordinal(said)
    }

    /// The cardinal with its last word made an ordinal.
    fn ordinal(&self, number: u64) -> Vec<String> {
        self.last_as_ordinal(self.cardinal(number))
    }

    fn last_as_ordinal(&self, mut out: Vec<String>) -> Vec<String> {
        if let Some(last) = out.last_mut() {
            *last = self.ordinal_word(last);
        }
        out
    }

    fn ordinal_word(&self, word: &str) -> String {
        let english = self.english;
        let scales = [
            &english.hundred,
            &english.thousand,
            &english.million,
            &english.billion,
        ];
        let units = english.units.iter().zip(&english.ordinal_units);
        let tens = english.tens.iter().zip(&english.ordinal_tens);
        let scales = scales.into_iter().zip(&english.ordinal_scales);
        let mut all = units.chain(tens).chain(scales);
        let found = all.find(|(cardinal, _)| *cardinal == word);
        found.map_or_else(|| word.to_owned(), |(_, ordinal)| ordinal.clone())
    }

    fn year_of(&self, digits: &Digits) -> Vec<String> {
        let number = digits.as_str().parse().ok();
        number.map_or_else(|| self.digits(digits), |number| self.year(number))
    }

    /// Two pairs of digits, except in the first ten years of a thousand.
    fn year(&self, year: u64) -> Vec<String> {
        if !YEARS.contains(&year) || year % 1000 < 10 {
            return self.cardinal(year);
        }
        let mut out = self.below_hundred(year / 100);
        match year % 100 {
            0 => out.push(self.english.hundred.clone()),
            rest => out.extend(self.pair(rest)),
        }
        out
    }

    /// Two digits, the first of which may be zero.
    fn pair(&self, number: u64) -> Vec<String> {
        if number == 0 {
            return vec![self.english.oh.clone(); 2];
        }
        let oh = (number < 10).then(|| self.english.oh.clone());
        let mut out: Vec<String> = oh.into_iter().collect();
        out.extend(self.below_hundred(number));
        out
    }

    fn date(&self, day: u8, month: u8, year: Option<u16>) -> Vec<String> {
        let at = usize::from(month).checked_sub(1);
        let name = at.and_then(|at| self.english.months.get(at));
        let Some(name) = name.filter(|_| (1..=31).contains(&day)) else {
            return Vec::new();
        };
        let mut out = self.day_of(day, name);
        out.extend(year.into_iter().flat_map(|year| self.year(year.into())));
        out
    }

    /// The month and its day, or the British day of its month.
    fn day_of(&self, day: u8, month: &str) -> Vec<String> {
        let day = self.ordinal(day.into());
        let month = month.to_owned();
        match &self.english.british {
            Some(british) => {
                let the = [british.the.clone()].into_iter();
                the.chain(day).chain([british.of.clone(), month]).collect()
            }
            None => [month].into_iter().chain(day).collect(),
        }
    }

    /// The hour as written, then the minutes, the half of the day and the
    /// seconds.
    fn clock(&self, time: (u8, u8, u8), period: Option<Meridiem>) -> Vec<String> {
        let (hour, minute, second) = time;
        if hour > 23 || minute > 59 || second > 59 {
            return Vec::new();
        }
        let mut out = self.cardinal(hour.into());
        match minute {
            0 => out.extend(self.on_the_hour(hour, period)),
            minute => out.extend(self.pair(minute.into())),
        }
        out.extend(period.into_iter().flat_map(|period| self.period(period)));
        out.extend(self.seconds(second));
        out
    }

    fn on_the_hour(&self, hour: u8, period: Option<Meridiem>) -> Option<String> {
        let twelve = (1..=12).contains(&hour);
        let word = if twelve {
            &self.english.oclock
        } else {
            &self.english.hundred
        };
        period.is_none().then(|| word.clone())
    }

    fn period(&self, period: Meridiem) -> Vec<String> {
        let letters = self.english.period(period);
        letters.split_whitespace().map(str::to_owned).collect()
    }

    fn seconds(&self, second: u8) -> Vec<String> {
        if second == 0 {
            return Vec::new();
        }
        let mut out = vec![self.english.and.clone()];
        out.extend(self.cardinal(second.into()));
        out.push(self.counted(&self.english.second, second == 1));
        out
    }

    fn fraction(&self, numerator: &Digits, denominator: &Digits) -> Vec<String> {
        let parsed = |digits: &Digits| digits.as_str().parse::<u64>().ok();
        let (Some(count), Some(of)) = (parsed(numerator), parsed(denominator)) else {
            return Vec::new();
        };
        let mut part = match of {
            2 => vec![self.english.half.clone()],
            4 => vec![self.english.quarter.clone()],
            100 => vec![item(&self.english.ordinal_scales, 0)],
            of => self.ordinal(of),
        };
        if let Some(last) = part.last_mut() {
            *last = self.counted(last, count == 1);
        }
        let mut out = self.cardinal(count);
        out.extend(part);
        out
    }

    /// A range whose ends are read as years where they can be.
    fn range(&self, from: &Amount, to: &Amount) -> Vec<String> {
        let end = |amount: &Amount| match is_year(amount) {
            true => self.year_of(&amount.integer),
            false => self.amount(amount),
        };
        let pair = to.integer.as_str().len() == 2 && to.fraction.is_none() && !to.negative;
        let short = is_year(from) && pair;
        let last = match to.integer.as_str().parse() {
            Ok(number) if short => self.pair(number),
            _ => end(to),
        };
        self.joined(end(from), last)
    }

    fn joined(&self, mut from: Vec<String>, to: Vec<String>) -> Vec<String> {
        from.push(self.english.to.clone());
        from.extend(to);
        from
    }

    /// `word` for one, else its plural.
    fn counted(&self, word: &str, one: bool) -> String {
        if one {
            return word.to_owned();
        }
        self.english.plural(word)
    }

    /// The amount and the word that counts it.
    fn measured(&self, amount: &Amount, word: &str) -> Vec<Piece> {
        let mut out = words(self.amount(amount));
        out.push(Piece::Written(self.english.counted(amount, word)));
        out
    }

    fn unit(&self, amount: &Amount, unit: &str) -> Vec<Piece> {
        match self.data.units.get(unit) {
            Some(word) => self.measured(amount, word),
            None => words(self.amount(amount)),
        }
    }

    fn money(&self, amount: &Amount, currency: &str) -> Vec<Piece> {
        let Some(word) = self.data.currencies.get(currency) else {
            return words(self.amount(amount));
        };
        let minor = self.data.minor.get(currency);
        match (minor, hundredths(amount)) {
            (Some(minor), Some(cents)) => self.with_minor(amount, word, (cents, minor)),
            _ => self.measured(amount, word),
        }
    }

    /// The units and the hundredths of a sum. A part that is zero is not read
    /// unless both are, and then only the units are.
    fn with_minor(&self, amount: &Amount, word: &str, minor: (Digits, &String)) -> Vec<Piece> {
        let (cents, minor) = minor;
        let whole = Amount::new(amount.negative, amount.integer.clone(), None);
        let cents = Amount::new(false, cents, None);
        match (is_zero(&whole.integer), is_zero(&cents.integer)) {
            (_, true) => self.measured(&whole, word),
            (true, false) => {
                let signed = Amount::new(amount.negative, cents.integer, None);
                self.measured(&signed, minor)
            }
            (false, false) => {
                let mut out = self.measured(&whole, word);
                out.extend(self.after_units(&cents, minor));
                out
            }
        }
    }

    /// The hundredths of a sum after its units: "and" and the counted word, or
    /// in British English the bare number from ten on, as in "three pounds
    /// fifty".
    fn after_units(&self, cents: &Amount, minor: &str) -> Vec<Piece> {
        if self.english.british.is_some() && cents.integer.as_str().len() == 2 {
            return words(self.amount(cents));
        }
        let mut out = vec![Piece::Word(self.english.and.clone())];
        out.extend(self.measured(cents, minor));
        out
    }
}

fn is_zero(digits: &Digits) -> bool {
    digits.as_str().bytes().all(|digit| digit == b'0')
}

/// A decimal part of exactly two digits, without its leading zero.
fn hundredths(amount: &Amount) -> Option<Digits> {
    let digits = amount.fraction.as_ref()?.as_str();
    let two = Some(digits).filter(|digits| digits.len() == 2)?;
    Digits::new(two.strip_prefix('0').unwrap_or(two))
}
