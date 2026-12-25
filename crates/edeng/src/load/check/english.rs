//! Checks of `[numbers.english]`.

use toml::Spanned;

use super::super::format::{British, English, List, Numbers, Tokens, Words};
use super::Checker;
use crate::expand::expand;
use crate::token::{tokenize, TokenFormat, TokenKind};
use crate::LoadError;

impl Checker<'_, '_> {
    /// `[numbers.english]` reads in place of `[numbers.words]`, never beside it.
    pub(super) fn english(
        &self,
        numbers: &Numbers,
        tokens: Option<&Tokens>,
    ) -> Result<(), LoadError> {
        let Some(english) = &numbers.english else {
            return Ok(());
        };
        if let Some(table) = unread(numbers) {
            let message = format!("`[numbers.{table}]` cannot be used with `[numbers.english]`");
            return Err(self.source.reject(english, message));
        }
        let english = english.get_ref();
        self.english_lists(english)?;
        self.all_filled(&strings(english))?;
        if let Some(british) = &english.british {
            let format = TokenFormat::new(tokens, None).with_numbers(Some(numbers));
            self.british(british, &format)?;
        }
        english
            .plurals
            .iter()
            .try_for_each(|list| self.plurals(list))
    }

    /// `the` and `of` are not empty, and each `determiners` entry is read as
    /// one word, spoken as written.
    fn british(&self, british: &British, format: &TokenFormat) -> Result<(), LoadError> {
        self.all_filled(&[(&british.the, "the"), (&british.of, "of")])?;
        let words = british.determiners.iter().flat_map(|list| list.get_ref());
        let fault = words
            .into_iter()
            .find(|word| !is_one_word(word.get_ref(), format));
        fault.map_or(Ok(()), |word| {
            let message = "a `determiners` entry is one word, and not in `titles`".to_owned();
            Err(self.source.reject(word, message))
        })
    }

    /// Each `plurals` entry names one word and gives its plural as one word.
    fn plurals(&self, plurals: &Words) -> Result<(), LoadError> {
        self.words(plurals, "plurals")?;
        let spaced = |text: &str| text.contains(char::is_whitespace);
        let fault = plurals
            .iter()
            .find(|(name, word)| spaced(name) || spaced(word.get_ref()));
        fault.map_or(Ok(()), |(_, word)| {
            let message = "a `plurals` entry is one word and its plural".to_owned();
            Err(self.source.reject(word, message))
        })
    }

    fn english_lists(&self, english: &English) -> Result<(), LoadError> {
        self.all_exact(&[
            (&english.units, 20, "units"),
            (&english.tens, 8, "tens"),
            (&english.ordinal_units, 20, "ordinal_units"),
            (&english.ordinal_tens, 8, "ordinal_tens"),
            (&english.ordinal_scales, 4, "ordinal_scales"),
            (&english.ordinal_suffixes, 4, "ordinal_suffixes"),
            (&english.months, 12, "months"),
        ])?;
        self.suffix_letters(&english.ordinal_suffixes)
    }

    fn suffix_letters(&self, suffixes: &List) -> Result<(), LoadError> {
        let mut suffixes = suffixes.get_ref().iter();
        suffixes.try_for_each(|suffix| self.letters_only(suffix))
    }
}

/// Whether `text` is one word as the text shows it: letters and the marks that
/// join them, with nothing that is not spoken. A title such as `Mr`,
/// which the text reads as another word, is not one.
fn is_one_word(text: &str, format: &TokenFormat) -> bool {
    let tokens = expand(tokenize(text, format), &format.numbers);
    matches!(tokens.as_slice(), [token]
        if matches!(token.kind, TokenKind::Word(word) if format.spoken(word) == text))
}

/// The first table of `numbers` that the English reader never reads.
fn unread(numbers: &Numbers) -> Option<&'static str> {
    [
        ("words", numbers.words.is_some()),
        ("sounds", numbers.sounds.is_some()),
        ("calendar", numbers.calendar.is_some()),
        ("clock", numbers.clock.is_some()),
        ("ordinal", numbers.ordinal.is_some()),
    ]
    .into_iter()
    .find_map(|(table, present)| present.then_some(table))
}

fn strings(english: &English) -> [(&Spanned<String>, &'static str); 15] {
    [
        (&english.hundred, "hundred"),
        (&english.thousand, "thousand"),
        (&english.million, "million"),
        (&english.billion, "billion"),
        (&english.point, "point"),
        (&english.oh, "oh"),
        (&english.and, "and"),
        (&english.to, "to"),
        (&english.oclock, "oclock"),
        (&english.minus, "minus"),
        (&english.am, "am"),
        (&english.pm, "pm"),
        (&english.second, "second"),
        (&english.half, "half"),
        (&english.quarter, "quarter"),
    ]
}
