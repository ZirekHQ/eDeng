//! Checks of the mark sets and the number readings.

use std::collections::HashSet;

use toml::Spanned;
use unicode_normalization::char::is_combining_mark;

use super::super::format::{
    Calendar, Clock, List, Manifest, NumberFormat, NumberSounds, NumberWords, Numbers, Ordinal,
    Tokens, Words,
};
use super::Checker;
use crate::lexicon::MAX_SAY_CHARS;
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
        self.named(numbers)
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
            self.names(titles, "titles")?;
        }
        self.currencies(numbers)
    }

    /// Words, each under a name of letters only, so that it can be read.
    fn names(&self, list: &Words, key: &str) -> Result<(), LoadError> {
        self.words(list, key)?;
        list.values()
            .try_for_each(|word| self.unspaced(word, key))?;
        let letter = |c: char| c.is_alphabetic() || is_combining_mark(c);
        let bad = list.iter().find(|(name, _)| !name.chars().all(letter));
        bad.map_or(Ok(()), |(name, word)| {
            let message = format!("`{name}` in `{key}` is not a word");
            Err(self.source.reject(word, message))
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

    /// Signs have no letter or digit, and each belongs to one currency.
    fn currencies(&self, numbers: &Numbers) -> Result<(), LoadError> {
        let mut seen = HashSet::new();
        let mut currencies = numbers.currencies.iter().flatten();
        currencies.try_for_each(|(_, currency)| {
            self.spoken_text(&currency.sign, "sign")?;
            self.spoken_text(&currency.word, "word")?;
            self.unspaced(&currency.word, "word")?;
            let sign = currency.sign.get_ref();
            if sign.chars().any(char::is_alphanumeric) || !seen.insert(sign) {
                let message = format!("`{sign}` cannot be the sign of this currency");
                return Err(self.source.reject(&currency.sign, message));
            }
            Ok(())
        })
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
        self.mark(&format.group, "group")?;
        self.mark(&format.decimal, "decimal")?;
        if format.group.get_ref() == format.decimal.get_ref() {
            let message = "`decimal` is the same mark as `group`";
            return Err(self.source.reject(&format.decimal, message));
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
        self.all_exact(&[(&ordinal.plain, 2, "plain"), (&ordinal.formal, 2, "formal")])
    }

    fn all_filled(&self, values: &[(&Spanned<String>, &str)]) -> Result<(), LoadError> {
        values
            .iter()
            .try_for_each(|(value, key)| self.spoken_text(value, key))
    }

    fn all_exact(&self, lists: &[(&List, usize, &str)]) -> Result<(), LoadError> {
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
