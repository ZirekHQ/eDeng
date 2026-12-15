use std::collections::BTreeMap;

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
