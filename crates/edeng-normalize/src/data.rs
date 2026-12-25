use std::collections::BTreeMap;

use crate::{Amount, Meridiem, PluralCategory, PluralRule};

/// What a language pack says about how numbers are written. An empty mark or
/// set matches nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct NumberData {
    /// Characters that are a minus sign in front of a number.
    pub minus: String,
    /// Characters that are a minus sign in front of a number only at the start,
    /// after whitespace, after a currency sign or after a `minus_after`
    /// character.
    pub hyphen_minus: String,
    /// Characters after which a `hyphen_minus` is a minus sign.
    pub minus_after: String,
    /// Mark between groups of three digits.
    pub group: String,
    /// Decimal mark. Times and dates are read only when it is set.
    pub decimal: String,
    /// Written ordinal suffixes, such as `st`.
    pub ordinals: Vec<String>,
    /// ISO 4217 currency code to the word for the currency.
    pub currencies: BTreeMap<String, String>,
    /// ISO 4217 currency code to the word for one hundredth of the currency. A
    /// currency without that word has no entry.
    pub minor: BTreeMap<String, String>,
    /// Written currency sign to its ISO 4217 code.
    pub signs: BTreeMap<String, String>,
    /// Written unit to its word.
    pub units: BTreeMap<String, String>,
    /// Written title, without a full stop, to its word.
    pub titles: BTreeMap<String, String>,
    /// Written symbols that have a fixed reading.
    pub fixed: Vec<String>,
    /// Words that numbers are read with.
    pub words: NumberWords,
    /// Sounds that the digits of numbers are read with.
    pub sounds: NumberSounds,
    /// Words of the English reading. When set, values are read by it, and
    /// `words` supplies only the minus word.
    pub english: Option<English>,
}

/// The words of the English reading of values.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct English {
    /// 0 to 19.
    pub units: Vec<String>,
    /// 20 to 90.
    pub tens: Vec<String>,
    /// The ordinals of 0 to 19.
    pub ordinal_units: Vec<String>,
    /// The ordinals of 20 to 90.
    pub ordinal_tens: Vec<String>,
    /// The ordinals of a hundred, a thousand, a million and a billion.
    pub ordinal_scales: Vec<String>,
    /// One hundred.
    pub hundred: String,
    /// One thousand.
    pub thousand: String,
    /// One million.
    pub million: String,
    /// One thousand million.
    pub billion: String,
    /// The word for the decimal mark.
    pub point: String,
    /// The word for a leading zero of a pair of digits.
    pub oh: String,
    /// The word before the hundredths of a sum and the seconds of a time.
    pub and: String,
    /// The word between the two ends of a range.
    pub to: String,
    /// The word after an hour with no minutes and no half of the day.
    pub oclock: String,
    /// The words before noon, separated by spaces.
    pub am: String,
    /// The words after noon, separated by spaces.
    pub pm: String,
    /// One second.
    pub second: String,
    /// One half.
    pub half: String,
    /// One quarter.
    pub quarter: String,
    /// January to December.
    pub months: Vec<String>,
    /// Singular word to its plural, for a plural that is not the word and `s`.
    pub plurals: BTreeMap<String, String>,
    /// Written symbol to its word.
    pub symbols: BTreeMap<String, String>,
    /// When set, values are read the British way, else the American way.
    pub british: Option<British>,
}

/// The words that only the British reading of values says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct British {
    /// The word before the day of a date.
    pub the: String,
    /// The word between the day and the month of a date.
    pub of: String,
    /// The other words that take the place of `the` before the day of a date,
    /// as in "every first of May".
    pub determiners: Vec<String>,
}

impl English {
    /// The plural of `word`.
    pub fn plural(&self, word: &str) -> String {
        let listed = self.plurals.get(word).cloned();
        listed.unwrap_or_else(|| format!("{word}s"))
    }

    /// The words of the half of the day, separated by spaces.
    pub fn period(&self, period: Meridiem) -> &str {
        match period {
            Meridiem::Am => &self.am,
            Meridiem::Pm => &self.pm,
        }
    }

    /// `word` as it counts `amount`: as written for one, else its plural.
    pub fn counted(&self, amount: &Amount, word: &str) -> String {
        match PluralRule::IntegerOne.category(amount) {
            PluralCategory::One => word.to_owned(),
            _ => self.plural(word),
        }
    }
}

/// The sounds, in IPA, that the digits of numbers are read with. An empty sound
/// is not read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct NumberSounds {
    /// 0 to 9.
    pub units: Vec<String>,
    /// 10 to 19.
    pub teens: Vec<String>,
    /// 20 to 90.
    pub tens: Vec<String>,
    /// The sound that joins the parts of a number.
    pub and: String,
    /// One hundred.
    pub hundred: String,
    /// One thousand.
    pub thousand: String,
    /// One million.
    pub million: String,
    /// The written word, not IPA, for the decimal mark.
    pub decimal_word: String,
    /// The vowel symbols of the sounds, which place the stress of a lone `and`.
    pub vowels: Vec<String>,
}

/// The words that numbers, dates and times are read with. An empty word is not
/// read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct NumberWords {
    /// 0 to 19.
    pub units: Vec<String>,
    /// 20 to 90.
    pub tens: Vec<String>,
    /// One hundred.
    pub hundred: String,
    /// One thousand.
    pub thousand: String,
    /// One million.
    pub million: String,
    /// The word that joins the parts of a number or of a time.
    pub and: String,
    /// The word for a minus sign.
    pub minus: String,
    /// Letters that are vowels at the end of a word.
    pub vowels: String,
    /// Ordinal endings after a consonant.
    pub ordinal_consonant: Endings,
    /// Ordinal endings after a vowel.
    pub ordinal_vowel: Endings,
    /// January to December.
    pub months: Vec<String>,
    /// Ending of a day or month of a date after a consonant.
    pub date_consonant: String,
    /// Ending of a day or month of a date after a vowel.
    pub date_vowel: String,
    /// The word before the hour of a time.
    pub hour: String,
    /// The word after the minutes of a time.
    pub minute: String,
    /// The word after the seconds of a time.
    pub second: String,
    /// The word between the next hour and the quarter before it.
    pub to: String,
    /// One half.
    pub half: String,
    /// One quarter.
    pub quarter: String,
}

/// The endings that make a number word an ordinal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Endings {
    /// The short ending.
    pub short: String,
    /// The long ending. An ordinal written with it is read with it.
    pub long: String,
}
