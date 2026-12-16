//! Numbers, dates and units are read as the words of the English fixtures.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};

const ENG: &str = include_str!("../../edeng-normalize/tests/fixtures/eng.tsv");

/// The `input` and `spoken` columns of each row, after the header.
fn rows() -> Vec<(&'static str, &'static str)> {
    let lines = ENG.lines().filter(|line| !line.starts_with('#')).skip(1);
    let columns = lines.map(|line| line.split('\t'));
    columns
        .filter_map(|mut row| Some((row.next()?, row.nth(2)?)))
        .collect()
}

/// The sounds of each word, without the punctuation between them.
fn say(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    let texts = out.sentences.iter().map(Sentence::text);
    let joined = texts.collect::<Vec<_>>().join(" ");
    let words = joined.split(|c: char| c.is_whitespace() || ".,;:!?".contains(c));
    words.filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

fn differences(pairs: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let differs = pairs.iter().filter_map(|(input, spoken)| {
        let (got, want) = (say(&engine, input), say(&engine, spoken));
        (got != want).then(|| format!("{input}: got {got:?} want {want:?}"))
    });
    Ok(differs.collect::<Vec<_>>().join("\n"))
}

#[test]
fn every_fixture_row_is_read_as_its_spoken_words() -> Result<(), Box<dyn Error>> {
    let pairs = rows();
    assert_eq!(pairs.len(), 33);
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn numbers_in_a_sentence_are_read() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("I owe $1.01.", "I owe one dollar and one cent"),
        ("$5.00", "five dollars"),
        ("$5.5", "five point five dollars"),
        ("$1999", "one thousand nine hundred ninety nine dollars"),
        (
            "1999 km",
            "one thousand nine hundred ninety nine kilometers",
        ),
        ("in 1900", "in nineteen hundred"),
        ("in 2010", "in twenty ten"),
        (
            "1,999 people",
            "one thousand nine hundred ninety nine people",
        ),
        ("100", "one hundred"),
        ("2000000000", "two billion"),
        ("007", "zero zero seven"),
        ("21st", "twenty first"),
        ("40th", "fortieth"),
        ("100th", "one hundredth"),
        ("3:00 pm", "three p m"),
        ("3:00", "three o'clock"),
        ("9 May 2026", "May ninth twenty twenty six"),
        ("1/4", "one quarter"),
        ("50%", "fifty percent"),
        ("cats, dogs, etc.", "cats dogs et cetera"),
        ("Dr Smith", "doctor Smith"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn look_alikes_are_left_as_plain_numbers() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("24/7", "twenty four seven"),
        ("10-5", "ten five"),
        (
            "555-1234",
            "five hundred fifty five one thousand two hundred thirty four",
        ),
        ("5 may go", "five may go"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_percentage_is_no_year() -> Result<(), Box<dyn Error>> {
    let pairs = [("1999%", "one thousand nine hundred ninety nine percent")];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_sum_keeps_its_magnitude_and_its_cents() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("$5 million", "five million dollars"),
        ("$2.5 billion", "two point five billion dollars"),
        ("$1.50 million", "one point five zero million dollars"),
        ("$1 thousand", "one thousand dollars"),
        ("$.99", "ninety nine cents"),
        ("It is $.99.", "It is ninety nine cents"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_month_before_its_day_is_a_date() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("May 5, 2026", "May fifth, twenty twenty six"),
        ("on May 21", "on May twenty first"),
        ("May 40", "May forty"),
        ("I may 5 times", "I may five times"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_list_of_numbers_is_no_decimal() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1,2,3", "one, two, three"),
        ("rooms 1,2", "rooms one, two"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_bare_hour_takes_its_half_of_the_day() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5 am", "five a m"),
        ("3 pm", "three p m"),
        ("3pm", "three p m"),
        ("4-5pm", "four to five p m"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn ranges_are_read_with_to() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1914–1918", "nineteen fourteen to nineteen eighteen"),
        ("1990-95", "nineteen ninety to ninety five"),
        ("2024-25", "twenty twenty four to twenty five"),
        ("1905-07", "nineteen oh five to oh seven"),
        ("10,000-20,000", "ten thousand to twenty thousand"),
        ("$5-10", "five to ten dollars"),
        ("5-10 km", "five to ten kilometers"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_slash_is_a_fraction_only_over_a_usual_denominator() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("9/11", "nine eleven"),
        ("3/21", "three twenty one"),
        ("3/16", "three sixteenths"),
        ("1 1/2", "one and one half"),
        ("2 3/4 km", "two and three quarters kilometers"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn courtesy_titles_are_read() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("Mr. Smith", "mister Smith"),
        ("Mrs Smith", "missus Smith"),
        ("Ms. Smith", "miz Smith"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_abbreviation_of_several_words_needs_its_full_stop() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    assert_ne!(say(&engine, "etc"), say(&engine, "et cetera"));
    Ok(())
}
