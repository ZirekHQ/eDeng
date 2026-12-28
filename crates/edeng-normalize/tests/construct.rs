//! Every `Value` variant, built through the public constructors.

use std::error::Error;

use edeng_normalize::{Agreement, Amount, Digits, Meridiem, Value};

type Outcome = Result<(), Box<dyn Error>>;

fn digits(text: &str) -> Result<Digits, Box<dyn Error>> {
    Digits::new(text).ok_or_else(|| format!("not digits: {text}").into())
}

fn amount(text: &str) -> Result<Amount, Box<dyn Error>> {
    Ok(Amount::new(false, digits(text)?, None))
}

#[test]
fn numbers_keep_their_parts() -> Outcome {
    let one = amount("1")?;
    let cardinal = Value::cardinal(one.clone(), Agreement::default());
    assert!(matches!(cardinal, Value::Cardinal { amount, .. } if amount == one));
    let ordinal = Value::ordinal(digits("2")?, "nd", Agreement::default());
    assert!(matches!(ordinal, Value::Ordinal { form, .. } if form == "nd"));
    let year = Value::year(digits("2000")?);
    assert!(matches!(year, Value::Year { digits: value, .. } if value.as_str() == "2000"));
    let phone = Value::telephone(digits("5550123")?);
    assert!(matches!(phone, Value::Telephone { digits: value, .. } if value.as_str() == "5550123"));
    let half = Value::fraction(digits("1")?, digits("2")?);
    assert!(matches!(half, Value::Fraction { denominator, .. } if denominator.as_str() == "2"));
    Ok(())
}

#[test]
fn dates_keep_their_parts() {
    let date = Value::date(3, 4, Some(2001));
    let parts = matches!(
        date,
        Value::Date {
            day: 3,
            month: 4,
            year: Some(2001),
            ..
        }
    );
    assert!(parts);
}

#[test]
fn times_keep_their_parts() {
    let clock = Value::clock(5, 6, None, Some(Meridiem::Pm));
    assert!(matches!(
        clock,
        Value::Clock {
            hour: 5,
            minute: 6,
            period: Some(Meridiem::Pm),
            ..
        }
    ));
}

#[test]
fn quantities_keep_their_parts() -> Outcome {
    let (one, two) = (amount("1")?, amount("2")?);
    let range = Value::range(one.clone(), two.clone());
    assert!(matches!(range, Value::Range { to, .. } if to == two));
    let money = Value::money(one.clone(), "EUR");
    assert!(matches!(money, Value::Money { currency, .. } if currency == "EUR"));
    let unit = Value::unit(one, "km");
    assert!(matches!(unit, Value::Unit { unit, .. } if unit == "km"));
    Ok(())
}

#[test]
fn written_tokens_keep_their_text() {
    let short = Value::abbreviation("ab");
    assert!(matches!(short, Value::Abbreviation { written: text, .. } if text == "ab"));
    let percent = Value::symbol('%');
    assert!(matches!(percent, Value::Symbol { symbol: '%', .. }));
}
