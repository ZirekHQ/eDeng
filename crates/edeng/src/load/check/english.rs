//! Checks of `[numbers.english]`.

use toml::Spanned;

use super::super::format::{English, List, Numbers};
use super::Checker;
use crate::LoadError;

impl Checker<'_, '_> {
    /// `[numbers.english]` reads in place of `[numbers.words]`, never beside it.
    pub(super) fn english(&self, numbers: &Numbers) -> Result<(), LoadError> {
        let Some(english) = &numbers.english else {
            return Ok(());
        };
        if numbers.words.is_some() {
            let message = "`[numbers.english]` cannot be used with `[numbers.words]`";
            return Err(self.source.reject(english, message.to_owned()));
        }
        let english = english.get_ref();
        self.english_lists(english)?;
        self.all_filled(&strings(english))?;
        english
            .plurals
            .iter()
            .try_for_each(|list| self.words(list, "plurals"))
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
