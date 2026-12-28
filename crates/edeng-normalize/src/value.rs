use crate::Digits;

/// A written number with its sign and decimal part.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Amount {
    /// Whether the number carries a minus sign.
    pub negative: bool,
    /// The digits before the decimal separator.
    pub integer: Digits,
    /// The digits after the decimal separator, if it was written.
    pub fraction: Option<Digits>,
}

impl Amount {
    /// Builds an amount from its parts.
    pub fn new(negative: bool, integer: Digits, fraction: Option<Digits>) -> Self {
        Self {
            negative,
            integer,
            fraction,
        }
    }
}

/// Grammatical gender.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Gender {
    /// Masculine.
    Masculine,
    /// Feminine.
    Feminine,
}

/// Grammatical case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Case {
    /// Nominative.
    Nominative,
    /// Accusative.
    Accusative,
    /// Genitive.
    Genitive,
}

/// The grammar a number takes from the words around it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Agreement {
    /// The gender to agree with, if known.
    pub gender: Option<Gender>,
    /// The case to take, if known.
    pub case: Option<Case>,
}

impl Agreement {
    /// Builds an agreement from its parts.
    pub fn new(gender: Option<Gender>, case: Option<Case>) -> Self {
        Self { gender, case }
    }
}

/// The half of the day on a twelve-hour clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Meridiem {
    /// Before noon.
    Am,
    /// After noon.
    Pm,
}

/// A written token that needs words. The field ranges are not checked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Value {
    /// A counting number.
    #[non_exhaustive]
    Cardinal {
        /// The number.
        amount: Amount,
        /// Its grammar.
        agreement: Agreement,
    },
    /// A position in an order.
    #[non_exhaustive]
    Ordinal {
        /// The number.
        value: Digits,
        /// The written ordinal marker, such as `st` or `º`.
        form: String,
        /// Its grammar.
        agreement: Agreement,
    },
    /// A calendar date.
    #[non_exhaustive]
    Date {
        /// Day of the month.
        day: u8,
        /// Month number, from 1.
        month: u8,
        /// Year, if written.
        year: Option<u16>,
    },
    /// A time of day.
    #[non_exhaustive]
    Clock {
        /// Hour as written.
        hour: u8,
        /// Minute.
        minute: u8,
        /// Second, if written.
        second: Option<u8>,
        /// Half of the day, if written.
        period: Option<Meridiem>,
    },
    /// A number read as a year.
    #[non_exhaustive]
    Year {
        /// The digits as written.
        digits: Digits,
    },
    /// A telephone number, read digit by digit.
    #[non_exhaustive]
    Telephone {
        /// All its digits, without the marks between them.
        digits: Digits,
    },
    /// A vulgar fraction.
    #[non_exhaustive]
    Fraction {
        /// The number above the line.
        numerator: Digits,
        /// The number below the line.
        denominator: Digits,
    },
    /// A span between two numbers.
    #[non_exhaustive]
    Range {
        /// Where the span starts.
        from: Amount,
        /// Where the span ends.
        to: Amount,
        /// Whether both ends are counts, which are never read as years.
        counted: bool,
    },
    /// An abbreviation as written.
    #[non_exhaustive]
    Abbreviation {
        /// The text as written.
        written: String,
    },
    /// A sum of money.
    #[non_exhaustive]
    Money {
        /// The sum.
        amount: Amount,
        /// ISO 4217 currency code.
        currency: String,
    },
    /// A measured quantity.
    #[non_exhaustive]
    Unit {
        /// The quantity.
        amount: Amount,
        /// SI or written unit symbol.
        unit: String,
    },
    /// A symbol read by name.
    #[non_exhaustive]
    Symbol {
        /// The symbol.
        symbol: char,
    },
}

impl Value {
    /// Builds a [`Value::Cardinal`].
    pub fn cardinal(amount: Amount, agreement: Agreement) -> Self {
        Self::Cardinal { amount, agreement }
    }

    /// Builds a [`Value::Ordinal`].
    pub fn ordinal(value: Digits, form: impl Into<String>, agreement: Agreement) -> Self {
        let form = form.into();
        Self::Ordinal {
            value,
            form,
            agreement,
        }
    }

    /// Builds a [`Value::Date`].
    pub fn date(day: u8, month: u8, year: Option<u16>) -> Self {
        Self::Date { day, month, year }
    }

    /// Builds a [`Value::Clock`].
    pub fn clock(hour: u8, minute: u8, second: Option<u8>, period: Option<Meridiem>) -> Self {
        Self::Clock {
            hour,
            minute,
            second,
            period,
        }
    }

    /// Builds a [`Value::Year`].
    pub fn year(digits: Digits) -> Self {
        Self::Year { digits }
    }

    /// Builds a [`Value::Telephone`].
    pub fn telephone(digits: Digits) -> Self {
        Self::Telephone { digits }
    }

    /// Builds a [`Value::Fraction`].
    pub fn fraction(numerator: Digits, denominator: Digits) -> Self {
        Self::Fraction {
            numerator,
            denominator,
        }
    }

    /// Builds a [`Value::Range`] whose ends may be years.
    pub fn range(from: Amount, to: Amount) -> Self {
        let counted = false;
        Self::Range { from, to, counted }
    }

    /// Builds a [`Value::Range`] whose ends are counts.
    pub fn count_range(from: Amount, to: Amount) -> Self {
        let counted = true;
        Self::Range { from, to, counted }
    }

    /// Builds a [`Value::Abbreviation`].
    pub fn abbreviation(written: impl Into<String>) -> Self {
        let written = written.into();
        Self::Abbreviation { written }
    }

    /// Builds a [`Value::Money`].
    pub fn money(amount: Amount, currency: impl Into<String>) -> Self {
        let currency = currency.into();
        Self::Money { amount, currency }
    }

    /// Builds a [`Value::Unit`].
    pub fn unit(amount: Amount, unit: impl Into<String>) -> Self {
        let unit = unit.into();
        Self::Unit { amount, unit }
    }

    /// Builds a [`Value::Symbol`].
    pub fn symbol(symbol: char) -> Self {
        Self::Symbol { symbol }
    }
}
