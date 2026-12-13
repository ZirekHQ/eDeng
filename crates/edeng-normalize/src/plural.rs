use crate::{Amount, Digits};

/// Which CLDR cardinal plural rule a language follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PluralRule {
    /// Every number is [`PluralCategory::Other`].
    Invariant,
    /// The Kurmanji rule: the value one, such as `1` or `1.0`, is
    /// [`PluralCategory::One`].
    OneOther,
    /// The English rule: `1` written without a fraction is
    /// [`PluralCategory::One`].
    IntegerOne,
    /// The Spanish rule: the value one is [`PluralCategory::One`]. A non-zero
    /// multiple of a million written without a fraction is
    /// [`PluralCategory::Many`].
    OneManyOther,
    /// The Arabic rule.
    Arabic,
}

/// A CLDR plural category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PluralCategory {
    /// CLDR `zero`.
    Zero,
    /// CLDR `one`.
    One,
    /// CLDR `two`.
    Two,
    /// CLDR `few`.
    Few,
    /// CLDR `many`.
    Many,
    /// CLDR `other`.
    Other,
}

impl PluralRule {
    /// The category of `amount`. The sign does not change it.
    pub fn category(self, amount: &Amount) -> PluralCategory {
        match self {
            Self::Invariant => PluralCategory::Other,
            Self::OneOther => one_other(amount),
            Self::IntegerOne => integer_one(amount),
            Self::OneManyOther => one_many_other(amount),
            Self::Arabic => arabic(amount),
        }
    }
}

fn one_other(amount: &Amount) -> PluralCategory {
    if is_whole(amount) && significant(&amount.integer) == "1" {
        PluralCategory::One
    } else {
        PluralCategory::Other
    }
}

fn integer_one(amount: &Amount) -> PluralCategory {
    if amount.fraction.is_none() {
        one_other(amount)
    } else {
        PluralCategory::Other
    }
}

fn one_many_other(amount: &Amount) -> PluralCategory {
    let integer = significant(&amount.integer);
    if amount.fraction.is_none() && integer.ends_with("000000") {
        PluralCategory::Many
    } else {
        one_other(amount)
    }
}

fn is_whole(amount: &Amount) -> bool {
    let mut fraction = amount.fraction.iter();
    fraction.all(|digits| significant(digits).is_empty())
}

fn arabic(amount: &Amount) -> PluralCategory {
    if !is_whole(amount) {
        return PluralCategory::Other;
    }
    match significant(&amount.integer) {
        "" => PluralCategory::Zero,
        "1" => PluralCategory::One,
        "2" => PluralCategory::Two,
        digits => by_last_two(digits),
    }
}

fn by_last_two(digits: &str) -> PluralCategory {
    let tail = digits.bytes().rev().take(2).zip([1, 10]);
    let last_two: u8 = tail.map(|(digit, place)| (digit - b'0') * place).sum();
    match last_two {
        3..=10 => PluralCategory::Few,
        11..=99 => PluralCategory::Many,
        _ => PluralCategory::Other,
    }
}

fn significant(digits: &Digits) -> &str {
    digits.as_str().trim_start_matches('0')
}
