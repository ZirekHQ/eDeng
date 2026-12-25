//! Checks of the mark sets and the number readings.

use std::collections::HashSet;

use toml::Spanned;
use unicode_normalization::char::is_combining_mark;

use super::super::format::{
    Calendar, Clock, List, Manifest, NumberFormat, NumberSounds, NumberWords, Numbers, Ordinal,
    Tokens, Words,
};
use super::Checker;
use crate::expand::key;
use crate::lexicon::MAX_SAY_CHARS;
use crate::token::{is_letter, tokenize, TokenFormat};
use crate::visible::{is_invisible, Visible};
use crate::LoadError;

impl Checker<'_, '_> {
    /// A mark set may be empty, but a listed ellipsis mark may not.
    pub(super) fn tokens(&self, tokens: &Tokens) -> Result<(), LoadError> {
        let mut marks = tokens.ellipsis.get_ref().iter();
        marks.try_for_each(|mark| self.mark(mark, "ellipsis"))
    }

    /// A mark is not empty. It may be whitespace.
    fn mark(&self, value: &Spanned<String>, key: &str) -> Result<(), LoadError> {
        if value.get_ref().is_empty() {
            return Err(self.source.reject(value, format!("`{key}` is empty")));
        }
        Ok(())
    }

    /// A word or reading that is spoken is neither empty nor too long.
    pub(super) fn spoken_text(&self, value: &Spanned<String>, key: &str) -> Result<(), LoadError> {
        self.filled(value, key)?;
        if value.get_ref().chars().count() <= MAX_SAY_CHARS {
            return Ok(());
        }
        let message = format!("`{key}` is longer than {MAX_SAY_CHARS} characters");
        Err(self.source.reject(value, message))
    }

    pub(super) fn numbers(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let Some(numbers) = &manifest.numbers else {
            return Ok(());
        };
        self.spoken(numbers)?;
        self.written(numbers)?;
        self.named(numbers)?;
        let tokens = manifest.tokens.as_ref();
        self.english(numbers, tokens)?;
        self.signs(numbers, tokens)
    }

    fn spoken(&self, numbers: &Numbers) -> Result<(), LoadError> {
        if let Some(sounds) = &numbers.sounds {
            self.number_sounds(sounds)?;
        }
        let Some(fixed) = &numbers.fixed else {
            return Ok(());
        };
        self.words(fixed, "fixed")?;
        fixed.values().try_for_each(|reading| self.ipa(reading))
    }

    fn written(&self, numbers: &Numbers) -> Result<(), LoadError> {
        if let Some(format) = &numbers.format {
            self.number_format(format)?;
        }
        if let Some(words) = &numbers.words {
            self.number_words(words.get_ref())?;
        }
        self.dated(numbers)?;
        self.whole_words(numbers)
    }

    /// Without any of these, a number, date or time is spoken in part.
    fn whole_words(&self, numbers: &Numbers) -> Result<(), LoadError> {
        let words = numbers.words.as_ref();
        let Some(words) = words.filter(|words| words.get_ref().speaks()) else {
            return Ok(());
        };
        let missing = needed(numbers, words.get_ref()).into_iter();
        let mut missing = missing.filter_map(|(present, name)| (!present).then_some(name));
        missing.next().map_or(Ok(()), |name| {
            let message = format!("`[numbers.words]` needs `{name}`");
            Err(self.source.reject(words, message))
        })
    }

    fn dated(&self, numbers: &Numbers) -> Result<(), LoadError> {
        if let Some(calendar) = &numbers.calendar {
            self.calendar(calendar)?;
        }
        if let Some(clock) = &numbers.clock {
            self.clock(clock)?;
        }
        numbers
            .ordinal
            .as_ref()
            .map_or(Ok(()), |ordinal| self.ordinal(ordinal))
    }

    fn named(&self, numbers: &Numbers) -> Result<(), LoadError> {
        if let Some(units) = &numbers.units {
            self.names(units, "units")?;
        }
        if let Some(titles) = &numbers.titles {
            self.titles(titles, numbers.english.is_some())?;
        }
        Ok(())
    }

    /// An English title may stand for more than one word, as "etc" does.
    fn titles(&self, list: &Words, english: bool) -> Result<(), LoadError> {
        if !english {
            return self.names(list, "titles");
        }
        self.words(list, "titles")?;
        self.distinct_names(list, "titles")
    }

    /// Words, each under its own name, a word that can be met in the text.
    fn names(&self, list: &Words, key: &str) -> Result<(), LoadError> {
        self.words(list, key)?;
        list.values()
            .try_for_each(|word| self.unspaced(word, key))?;
        self.distinct_names(list, key)
    }

    /// Each name is a word, and no two share a `key` form.
    fn distinct_names(&self, list: &Words, key: &str) -> Result<(), LoadError> {
        let mut all: Vec<_> = list.iter().collect();
        all.sort_by_key(|(_, word)| word.span().start);
        let mut seen = HashSet::new();
        all.into_iter().try_for_each(|(name, word)| {
            name_fault(name, &mut seen).map_or(Ok(()), |fault| {
                let message = format!("`{name}` in `{key}` {fault}");
                Err(self.source.reject(word, message))
            })
        })
    }

    /// A space in the word would be lost and glue its parts together.
    fn unspaced(&self, word: &Spanned<String>, key: &str) -> Result<(), LoadError> {
        if word.get_ref().contains(char::is_whitespace) {
            let message = format!("`{key}` is more than one word");
            return Err(self.source.reject(word, message));
        }
        Ok(())
    }

    /// Every listed sign can be met in the text, and no two match once their
    /// invisible characters are removed.
    fn signs(&self, numbers: &Numbers, tokens: Option<&Tokens>) -> Result<(), LoadError> {
        let format = TokenFormat::new(tokens, None);
        let mut seen = HashSet::new();
        let mut fixed: Vec<_> = numbers.fixed.iter().flatten().collect();
        fixed.sort_by_key(|(_, reading)| reading.span().start);
        fixed.into_iter().try_for_each(|(sign, reading)| {
            if readable(sign, &format) && seen.insert(visible(sign)) {
                return Ok(());
            }
            let message = format!("`{sign}` cannot be a fixed symbol");
            Err(self.source.reject(reading, message))
        })?;
        self.symbols(numbers, &format, &mut seen)?;
        self.currencies(numbers, &format, seen)
    }

    /// An English symbol is met like a fixed one, and reads as one word.
    fn symbols(
        &self,
        numbers: &Numbers,
        format: &TokenFormat,
        seen: &mut HashSet<String>,
    ) -> Result<(), LoadError> {
        let english = numbers.english.iter();
        let mut symbols: Vec<_> = english
            .flat_map(|english| english.get_ref().symbols.iter().flatten())
            .collect();
        symbols.sort_by_key(|(_, word)| word.span().start);
        symbols.into_iter().try_for_each(|(sign, word)| {
            self.spoken_text(word, "symbols")?;
            self.unspaced(word, "symbols")?;
            if readable(sign, format) && seen.insert(visible(sign)) {
                return Ok(());
            }
            let message = format!("`{sign}` cannot be a symbol");
            Err(self.source.reject(word, message))
        })
    }

    /// A currency sign belongs to one currency and is no fixed symbol.
    fn currencies(
        &self,
        numbers: &Numbers,
        format: &TokenFormat,
        mut seen: HashSet<String>,
    ) -> Result<(), LoadError> {
        let mut currencies = numbers.currencies.iter().flatten();
        currencies.try_for_each(|(_, currency)| {
            self.spoken_text(&currency.sign, "sign")?;
            self.spoken_text(&currency.word, "word")?;
            self.unspaced(&currency.word, "word")?;
            currency.minor.iter().try_for_each(|minor| {
                self.spoken_text(minor, "minor")?;
                self.unspaced(minor, "minor")
            })?;
            self.own_sign(&currency.sign, format, &mut seen)
        })
    }

    /// The sign can be met and is not in `seen`, which then records it.
    fn own_sign(
        &self,
        sign: &Spanned<String>,
        format: &TokenFormat,
        seen: &mut HashSet<String>,
    ) -> Result<(), LoadError> {
        let text = sign.get_ref();
        if readable(text, format) && seen.insert(visible(text)) {
            return Ok(());
        }
        let message = format!("`{text}` cannot be the sign of this currency");
        Err(self.source.reject(sign, message))
    }

    fn number_sounds(&self, sounds: &NumberSounds) -> Result<(), LoadError> {
        let digits = [
            (&sounds.units, 10, "units"),
            (&sounds.teens, 10, "teens"),
            (&sounds.tens, 8, "tens"),
        ];
        self.all_exact(&digits)?;
        let lists = digits.iter().flat_map(|(list, ..)| list.get_ref());
        lists
            .chain(scales(sounds))
            .try_for_each(|value| self.reading(value))?;
        self.spoken_text(&sounds.decimal_word, "decimal_word")
    }

    fn reading(&self, value: &Spanned<String>) -> Result<(), LoadError> {
        self.spoken_text(value, "sounds")?;
        self.ipa(value)
    }

    fn number_format(&self, format: &NumberFormat) -> Result<(), LoadError> {
        self.separator(&format.group, "group")?;
        self.separator(&format.decimal, "decimal")?;
        if format.group.get_ref() == format.decimal.get_ref() {
            let message = "`decimal` is the same mark as `group`";
            return Err(self.source.reject(&format.decimal, message));
        }
        Ok(())
    }

    /// A mark inside a number has at most [`MAX_SAY_CHARS`] characters, none of
    /// them numeric or invisible.
    fn separator(&self, value: &Spanned<String>, key: &str) -> Result<(), LoadError> {
        self.mark(value, key)?;
        let mark = value.get_ref();
        let long = mark.chars().count() > MAX_SAY_CHARS;
        let unmet = |c: char| c.is_numeric() || is_invisible(c);
        if long || mark.chars().any(unmet) {
            let message = format!("`{key}` is too long or has a digit or an invisible character");
            return Err(self.source.reject(value, message));
        }
        Ok(())
    }

    fn number_words(&self, words: &NumberWords) -> Result<(), LoadError> {
        self.all_exact(&[(&words.units, 20, "units"), (&words.tens, 8, "tens")])?;
        self.all_filled(&[
            (&words.hundred, "hundred"),
            (&words.thousand, "thousand"),
            (&words.million, "million"),
            (&words.and, "and"),
        ])?;
        self.ending_words(words)
    }

    fn ending_words(&self, words: &NumberWords) -> Result<(), LoadError> {
        let mut single = [(&words.minus, "minus"), (&words.vowels, "vowels")].into_iter();
        single.try_for_each(|(value, key)| {
            let mut value = value.iter();
            value.try_for_each(|value| self.spoken_text(value, key))
        })?;
        let mut linking = words.date_linking.iter();
        linking.try_for_each(|list| self.exact(list, 2, "date_linking"))
    }

    fn calendar(&self, calendar: &Calendar) -> Result<(), LoadError> {
        self.all_exact(&[(&calendar.months, 12, "months")])
    }

    fn clock(&self, clock: &Clock) -> Result<(), LoadError> {
        self.all_filled(&[
            (&clock.hour, "hour"),
            (&clock.quarter, "quarter"),
            (&clock.half, "half"),
            (&clock.to, "to"),
            (&clock.minute, "minute"),
            (&clock.second, "second"),
        ])
    }

    fn ordinal(&self, ordinal: &Ordinal) -> Result<(), LoadError> {
        self.all_exact(&[(&ordinal.plain, 2, "plain"), (&ordinal.formal, 2, "formal")])?;
        let mut suffixes = ordinal.plain.get_ref().iter();
        suffixes
            .by_ref()
            .chain(ordinal.formal.get_ref())
            .try_for_each(|suffix| self.letters_only(suffix))
    }

    /// The reader ends an ordinal suffix at the first mark.
    pub(super) fn letters_only(&self, suffix: &Spanned<String>) -> Result<(), LoadError> {
        let letter = |c| is_letter(c) || is_combining_mark(c);
        let text = suffix.get_ref();
        if text.chars().all(letter) {
            return Ok(());
        }
        let message = format!("the ordinal suffix `{text}` needs letters only");
        Err(self.source.reject(suffix, message))
    }

    pub(super) fn all_filled(&self, values: &[(&Spanned<String>, &str)]) -> Result<(), LoadError> {
        values
            .iter()
            .try_for_each(|(value, key)| self.spoken_text(value, key))
    }

    pub(super) fn all_exact(&self, lists: &[(&List, usize, &str)]) -> Result<(), LoadError> {
        lists
            .iter()
            .try_for_each(|(list, length, key)| self.exact(list, *length, key))
    }

    /// A list of exactly `length` words, none empty.
    fn exact(&self, list: &List, length: usize, key: &str) -> Result<(), LoadError> {
        let found = list.get_ref().len();
        if found != length {
            let message = format!("`{key}` needs {length} items, found {found}");
            return Err(self.source.reject(list, message));
        }
        let mut items = list.get_ref().iter();
        items.try_for_each(|item| self.spoken_text(item, key))
    }
}

/// Why `name` cannot be listed. `seen` holds the `key` form of each name so far.
fn name_fault(name: &str, seen: &mut HashSet<String>) -> Option<&'static str> {
    let letter = |c: char| c.is_alphabetic() || is_combining_mark(c);
    if !name.starts_with(is_letter) || !name.chars().all(letter) {
        Some("is not a word")
    } else if !seen.insert(key(name)) {
        Some("is listed twice")
    } else {
        None
    }
}

/// `sign` as it is looked for in the text.
fn visible(sign: &str) -> String {
    Visible::new(sign).text.into_owned()
}

/// Whether `sign` can be met: it has at most [`MAX_SAY_CHARS`] characters, and
/// its visible form is not empty, has no whitespace or ASCII digit, and yields
/// no token.
fn readable(sign: &str, format: &TokenFormat) -> bool {
    if sign.chars().count() > MAX_SAY_CHARS {
        return false;
    }
    let sign = visible(sign);
    let taken = |c: char| c.is_ascii_digit() || c.is_whitespace();
    !sign.is_empty() && !sign.chars().any(taken) && tokenize(&sign, format).is_empty()
}

/// What `[numbers.words]` cannot do without, and whether the pack has it.
fn needed(numbers: &Numbers, words: &NumberWords) -> [(bool, &'static str); 6] {
    [
        (words.minus.is_some(), "minus"),
        (words.vowels.is_some(), "vowels"),
        (words.date_linking.is_some(), "date_linking"),
        (numbers.calendar.is_some(), "[numbers.calendar]"),
        (numbers.clock.is_some(), "[numbers.clock]"),
        (numbers.ordinal.is_some(), "[numbers.ordinal]"),
    ]
}

fn scales(sounds: &NumberSounds) -> [&Spanned<String>; 4] {
    [
        &sounds.and,
        &sounds.hundred,
        &sounds.thousand,
        &sounds.million,
    ]
}
