//! Every fixture row fits the types, and the plural rules follow CLDR.

mod support;

use std::error::Error;

use edeng_normalize::PluralCategory::{Few, Many, One, Other, Two, Zero};
use edeng_normalize::{Amount, Digits, PluralCategory, PluralRule};
use support::{count, rows, value_of, Row, READERS};

const ENG: &str = include_str!("fixtures/eng.tsv");
const SPA: &str = include_str!("fixtures/spa.tsv");
const ARA: &str = include_str!("fixtures/ara.tsv");

fn digits(text: &str) -> Result<Digits, Box<dyn Error>> {
    Digits::new(text).ok_or_else(|| format!("not digits: {text}").into())
}

fn categories<const N: usize>(
    rule: PluralRule,
    numbers: [&str; N],
) -> Result<Vec<PluralCategory>, Box<dyn Error>> {
    numbers
        .iter()
        .map(|text| {
            let mut parts = text.splitn(2, '.');
            let integer = digits(parts.next().unwrap_or_default())?;
            let fraction = parts.next().map(digits).transpose()?;
            Ok(rule.category(&Amount::new(false, integer, fraction)))
        })
        .collect()
}

const FILES: [(&str, &str); 3] = [("eng.tsv", ENG), ("spa.tsv", SPA), ("ara.tsv", ARA)];

#[test]
fn every_row_fits_one_value() -> Result<(), Box<dyn Error>> {
    for (name, file) in FILES {
        for row in rows(name, file)? {
            assert!(value_of(&row).is_some(), "{row:?}");
            assert!(!row.input.is_empty() && !row.spoken.is_empty(), "{row:?}");
        }
    }
    Ok(())
}

#[test]
fn a_fault_in_a_table_names_the_file_and_line() -> Result<(), Box<dyn Error>> {
    let header = "input\ttype\tfields\tspoken";
    let good = format!("{header}\na\tb\tc\td");
    let row = rows("x.tsv", &good)?.pop();
    assert_eq!(row.map(|row| (row.file, row.line)), Some(("x.tsv", 2)));
    for (table, place) in [("input", "x.tsv:1"), (&*format!("{header}\na"), "x.tsv:2")] {
        let fault = rows("x.tsv", table).err().map(|error| error.to_string());
        assert!(fault.is_some_and(|text| text.starts_with(place)), "{table}");
    }
    Ok(())
}

#[test]
fn each_file_has_three_rows_of_each_type() -> Result<(), Box<dyn Error>> {
    for (name, file) in FILES {
        let rows = rows(name, file)?;
        for (kind, _) in READERS {
            assert!(count(&rows, kind) >= 3, "{name}: {kind}");
        }
    }
    Ok(())
}

#[test]
fn arabic_plural_categories() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        categories(PluralRule::Arabic, ["0", "1", "2", "3", "11", "100"])?,
        [Zero, One, Two, Few, Many, Other]
    );
    Ok(())
}

#[test]
fn arabic_uses_the_last_two_digits_above_two() -> Result<(), Box<dyn Error>> {
    let numbers = ["10", "99", "101", "102", "103", "111", "200"];
    assert_eq!(
        categories(PluralRule::Arabic, numbers)?,
        [Few, Many, Other, Other, Few, Many, Other]
    );
    let long = ["100000000000000000000000000003", "007"];
    assert_eq!(categories(PluralRule::Arabic, long)?, [Few, Few]);
    Ok(())
}

#[test]
fn arabic_reads_a_fraction_by_its_value() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        categories(PluralRule::Arabic, ["0.0", "1.00", "1.5", "3.5"])?,
        [Zero, One, Other, Other]
    );
    Ok(())
}

#[test]
fn integer_one_is_one_only_for_a_bare_one() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        categories(PluralRule::IntegerOne, ["1", "01", "0", "2", "11", "1.0"])?,
        [One, One, Other, Other, Other, Other]
    );
    Ok(())
}

#[test]
fn one_other_is_one_only_for_the_value_one() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        categories(PluralRule::OneOther, ["1", "01", "0", "2", "11", "1000000"])?,
        [One, One, Other, Other, Other, Other]
    );
    Ok(())
}

#[test]
fn one_many_other_has_many_for_whole_millions() -> Result<(), Box<dyn Error>> {
    let numbers = ["1", "1.0", "1000000", "2000000", "0", "1000000.0"];
    assert_eq!(
        categories(PluralRule::OneManyOther, numbers)?,
        [One, One, Many, Many, Other, Other]
    );
    let edges = ["100000", "1000001", "01000000", "0000000", "1.5"];
    assert_eq!(
        categories(PluralRule::OneManyOther, edges)?,
        [Other, Other, Many, Other, Other]
    );
    let long = ["123456789012345678901234000000"];
    assert_eq!(categories(PluralRule::OneManyOther, long)?, [Many]);
    Ok(())
}

#[test]
fn one_other_judges_the_value_of_one() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        categories(PluralRule::OneOther, ["1.0", "01.00", "1.5", "0.1"])?,
        [One, One, Other, Other]
    );
    Ok(())
}

fn row<'a>(kind: &'a str, fields: &'a str) -> Row<'a> {
    Row {
        file: "x.tsv",
        line: 2,
        input: "x",
        kind,
        fields,
        spoken: "x",
    }
}

#[test]
fn value_of_rejects_a_date_out_of_range() {
    assert!(value_of(&row("date", "day=31 month=12")).is_some());
    for fields in [
        "day=0 month=1",
        "day=32 month=1",
        "day=1 month=0",
        "day=1 month=13",
    ] {
        assert_eq!(value_of(&row("date", fields)), None, "{fields}");
    }
}

#[test]
fn value_of_rejects_a_time_out_of_range() {
    assert!(value_of(&row("clock", "hour=23 minute=59 second=59")).is_some());
    for fields in [
        "hour=24 minute=0",
        "hour=0 minute=60",
        "hour=0 minute=0 second=60",
    ] {
        assert_eq!(value_of(&row("clock", fields)), None, "{fields}");
    }
}

#[test]
fn value_of_rejects_an_unknown_type() {
    assert_eq!(value_of(&row("roman", "value=4")), None);
}

#[test]
fn value_of_rejects_a_key_left_over() {
    assert!(value_of(&row("year", "value=1999")).is_some());
    assert_eq!(value_of(&row("year", "value=1999 extra=1")), None);
}

#[test]
fn value_of_rejects_a_duplicate_key() {
    assert_eq!(value_of(&row("year", "value=1999 value=1999")), None);
}

#[test]
fn value_of_rejects_a_bad_gender() {
    assert_eq!(
        value_of(&row("ordinal", "value=1 form=st gender=neuter")),
        None
    );
}

#[test]
fn value_of_rejects_a_gender_on_a_unit() {
    assert!(value_of(&row("unit", "integer=1 unit=lb")).is_some());
    assert_eq!(
        value_of(&row("unit", "integer=1 unit=lb gender=feminine")),
        None
    );
}

#[test]
fn invariant_is_always_other() -> Result<(), Box<dyn Error>> {
    assert_eq!(
        categories(PluralRule::Invariant, ["0", "1", "2"])?,
        [Other, Other, Other]
    );
    Ok(())
}

#[test]
fn the_sign_does_not_change_the_category() -> Result<(), Box<dyn Error>> {
    let minus_one = Amount::new(true, digits("1")?, None);
    for rule in [
        PluralRule::OneOther,
        PluralRule::IntegerOne,
        PluralRule::OneManyOther,
        PluralRule::Arabic,
    ] {
        assert_eq!(rule.category(&minus_one), One, "{rule:?}");
    }
    Ok(())
}

#[test]
fn digits_reject_anything_but_ascii() {
    assert!(Digits::new("007").is_some_and(|digits| digits.as_str() == "007"));
    assert!(Digits::new("٣").is_none() && Digits::new("").is_none());
    assert!(Digits::new("-1").is_none() && Digits::new("1.5").is_none());
}
