use std::error::Error;

use crate::{
    speak, Agreement, Amount, British, Digits, Endings, English, NumberData, NumberWords, Piece,
    Value,
};

type Outcome = Result<(), Box<dyn Error>>;

fn numbered(prefix: &str, range: std::ops::RangeInclusive<u8>) -> Vec<String> {
    range.map(|n| format!("{prefix}{n}")).collect()
}

fn endings(short: &str, long: &str) -> Endings {
    Endings {
        short: short.into(),
        long: long.into(),
    }
}

fn cardinals(words: &mut NumberWords) {
    words.units = numbered("u", 0..=19);
    if let Some(two) = words.units.get_mut(2) {
        *two = "ua".into();
    }
    words.tens = numbered("t", 2..=9);
    words.hundred = "H".into();
    words.thousand = "T".into();
    words.million = "M".into();
    words.and = "&".into();
}

fn grammar(words: &mut NumberWords) {
    words.minus = "neg".into();
    words.vowels = "a".into();
    words.ordinal_consonant = endings(".c", ".cL");
    words.ordinal_vowel = endings(".v", ".vcL");
    words.months = numbered("m", 1..=12);
    words.date_consonant = "+c".into();
    words.date_vowel = "+v".into();
}

fn clock_words(words: &mut NumberWords) {
    words.hour = "hr".into();
    words.minute = "min".into();
    words.second = "sec".into();
    words.to = "to".into();
    words.half = "half".into();
    words.quarter = "qtr".into();
}

fn data() -> NumberData {
    let mut data = NumberData::default();
    cardinals(&mut data.words);
    grammar(&mut data.words);
    clock_words(&mut data.words);
    data.currencies.insert("XTS".into(), "coin".into());
    data.units.insert("km".into(), "kilo".into());
    data
}

fn short(piece: &Piece) -> String {
    match piece {
        Piece::Word(word) => word.clone(),
        Piece::Written(word) => format!("[{word}]"),
        Piece::Sounds(sounds) => format!("/{sounds}/"),
        Piece::Fixed(sounds) => format!("={sounds}="),
    }
}

fn spoken(value: &Value) -> String {
    let pieces = speak(value, &data());
    pieces.iter().map(short).collect::<Vec<_>>().join(" ")
}

fn digits(text: &str) -> Result<Digits, Box<dyn Error>> {
    Digits::new(text).ok_or_else(|| format!("not digits: {text}").into())
}

/// `-12.5` as an amount.
fn amount(text: &str) -> Result<Amount, Box<dyn Error>> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (integer, fraction) = match unsigned.split_once('.') {
        Some((integer, fraction)) => (integer, Some(digits(fraction)?)),
        None => (unsigned, None),
    };
    let negative = unsigned.len() < text.len();
    Ok(Amount::new(negative, digits(integer)?, fraction))
}

fn cardinal(text: &str) -> Result<Value, Box<dyn Error>> {
    let agreement = Agreement::default();
    let amount = amount(text)?;
    Ok(Value::Cardinal { amount, agreement })
}

fn ordinal(value: &str, form: &str) -> Result<Value, Box<dyn Error>> {
    Ok(Value::Ordinal {
        value: digits(value)?,
        form: form.into(),
        agreement: Agreement::default(),
    })
}

fn money(text: &str, currency: &str) -> Result<Value, Box<dyn Error>> {
    Ok(Value::Money {
        amount: amount(text)?,
        currency: currency.into(),
    })
}

fn unit(text: &str, unit: &str) -> Result<Value, Box<dyn Error>> {
    Ok(Value::Unit {
        amount: amount(text)?,
        unit: unit.into(),
    })
}

fn clock(hour: u8, minute: u8, second: Option<u8>) -> Value {
    Value::Clock {
        hour,
        minute,
        second,
        period: None,
    }
}

fn date(day: u8, month: u8, year: Option<u16>) -> Value {
    Value::Date { day, month, year }
}

fn assert_spoken(rows: &[(Value, &str)]) {
    for (value, expected) in rows {
        assert_eq!(spoken(value), *expected, "{value:?}");
    }
}

#[test]
fn ordinals_spell_the_whole_cardinal() -> Outcome {
    assert_spoken(&[
        (ordinal("0", "x")?, "u0.c"),
        (ordinal("19", "x")?, "u19.c"),
        (ordinal("20", "x")?, "t2.c"),
        (ordinal("21", "x")?, "t2 & u1.c"),
        (ordinal("100", "x")?, "H.c"),
        (ordinal("201", "x")?, "ua H & u1.c"),
        (ordinal("1000", "x")?, "T.c"),
        (ordinal("1100", "x")?, "T & H.c"),
        (ordinal("21000", "x")?, "t2 & u1 T.c"),
        (ordinal("1000000", "x")?, "M.c"),
    ]);
    Ok(())
}

#[test]
fn the_ordinal_ending_follows_the_last_letter_and_the_form() -> Outcome {
    assert_spoken(&[
        (ordinal("2", "x")?, "ua.v"),
        (ordinal("3", "x.cL")?, "u3.cL"),
        (ordinal("2", "x.cL")?, "ua.vcL"),
        (
            ordinal("999999999", "x")?,
            "u9 H & t9 & u9 M & u9 H & t9 & u9 T & u9 H & t9 & u9.c",
        ),
        (ordinal("1000000000", "x")?, ""),
        (ordinal("99999999999999999999999", "x")?, ""),
    ]);
    Ok(())
}

#[test]
fn a_date_links_the_day_and_the_month() {
    assert_spoken(&[
        (date(3, 4, Some(2001)), "u3+c m4+c ua T & u1"),
        (date(2, 12, None), "ua+v m12+c"),
        (date(0, 1, None), ""),
        (date(32, 1, None), ""),
        (date(1, 0, None), ""),
        (date(1, 13, None), ""),
    ]);
}

#[test]
fn a_time_without_seconds_uses_the_twelve_hour_clock() {
    assert_spoken(&[
        (clock(0, 0, None), "hr u12"),
        (clock(13, 0, Some(0)), "hr u1"),
        (clock(3, 15, None), "hr u3 & qtr"),
        (clock(3, 30, Some(0)), "hr u3 & half"),
        (clock(3, 45, None), "hr u4 to qtr"),
        (clock(23, 45, None), "hr u12 to qtr"),
        (clock(3, 5, None), "hr u3 & u5 min"),
    ]);
}

#[test]
fn a_time_with_seconds_reads_minutes_and_seconds() {
    assert_spoken(&[
        (clock(12, 15, Some(30)), "hr u12 & u15 min & t3 sec"),
        (clock(12, 45, Some(30)), "hr u12 & t4 & u5 min & t3 sec"),
        (clock(12, 0, Some(1)), "hr u12 & u1 sec"),
        (clock(24, 0, None), ""),
        (clock(1, 60, None), ""),
        (clock(1, 1, Some(60)), ""),
    ]);
}

#[test]
fn a_half_or_a_quarter_is_read_in_words() -> Outcome {
    assert_spoken(&[
        (cardinal("3.5")?, "u3 & half"),
        (cardinal("3.250")?, "u3 & qtr"),
        (cardinal("0.5")?, "half"),
        (cardinal("-0.25")?, "neg qtr"),
        (cardinal("-3.50")?, "neg u3 & half"),
    ]);
    Ok(())
}

#[test]
fn other_cardinals_give_only_the_minus() -> Outcome {
    assert_spoken(&[
        (cardinal("5")?, ""),
        (cardinal("-5")?, "neg"),
        (cardinal("3.75")?, ""),
        (cardinal("3.0")?, ""),
        (cardinal("007.5")?, ""),
        (cardinal("1000000000.5")?, ""),
    ]);
    Ok(())
}

#[test]
fn money_names_the_currency_after_the_number() -> Outcome {
    assert_spoken(&[
        (money("5", "XTS")?, "[coin]"),
        (money("-5", "XTS")?, "neg [coin]"),
        (money("1.5", "XTS")?, "u1 & half [coin]"),
        (money("5", "ZZZ")?, ""),
    ]);
    Ok(())
}

#[test]
fn a_half_without_its_word_is_read_as_digits() -> Outcome {
    let mut data = NumberData::default();
    data.sounds.units = numbered("s", 0..=9);
    for text in ["0.5", "0.50", "3.25"] {
        assert_ne!(speak(&cardinal(text)?, &data), [], "{text}");
    }
    Ok(())
}

#[test]
fn a_stressed_and_gets_no_second_stress_mark() -> Outcome {
    let mut data = NumberData::default();
    data.sounds.units = numbered("u", 0..=9);
    data.sounds.tens = numbered("t", 2..=9);
    data.sounds.thousand = "T".into();
    data.sounds.and = "ˈe".into();
    data.sounds.vowels = vec!["e".into()];
    let pieces = speak(&cardinal("20002")?, &data);
    assert!(pieces.iter().any(|p| short(p) == "/ˈe/"), "{pieces:?}");
    Ok(())
}

#[test]
fn a_unit_stands_between_the_number_and_its_fraction() -> Outcome {
    assert_spoken(&[
        (unit("5", "km")?, "[kilo]"),
        (unit("-5", "km")?, "neg [kilo]"),
        (unit("3.5", "km")?, "[kilo] [&] [half]"),
        (unit("0.25", "km")?, "[qtr] [kilo]"),
        (unit("007.5", "km")?, "[kilo]"),
        (unit("5", "zz")?, ""),
    ]);
    Ok(())
}

#[test]
fn empty_data_gives_no_pieces() -> Outcome {
    let values = [
        cardinal("-3.5")?,
        ordinal("21", "x")?,
        date(1, 1, Some(2000)),
        clock(1, 45, None),
        clock(1, 1, Some(1)),
        money("1", "XTS")?,
        unit("0.5", "km")?,
    ];
    for value in values {
        assert_eq!(speak(&value, &NumberData::default()), [], "{value:?}");
    }
    Ok(())
}

#[test]
fn other_values_give_no_pieces() -> Outcome {
    assert_spoken(&[
        (Value::year(digits("2000")?), ""),
        (Value::Symbol { symbol: '%' }, ""),
        (Value::abbreviation("ab"), ""),
    ]);
    Ok(())
}

fn english() -> NumberData {
    let english = English {
        units: numbered("u", 0..=19),
        tens: numbered("t", 2..=9),
        hundred: "H".into(),
        thousand: "Th".into(),
        million: "M".into(),
        billion: "B".into(),
        to: "to".into(),
        point: "point".into(),
        half: "half".into(),
        ..English::default()
    };
    let mut data = NumberData::default();
    data.words.minus = "neg".into();
    data.currencies.insert("XTS".into(), "coin".into());
    data.minor.insert("XTS".into(), "bit".into());
    data.english = Some(english);
    data
}

fn in_english(value: &Value) -> String {
    let pieces = speak(value, &english());
    pieces.iter().map(short).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_negative_range_end_is_no_year() -> Outcome {
    let value = Value::range(amount("-1900")?, amount("-1800")?);
    assert_eq!(in_english(&value), "neg u1 Th u9 H to neg u1 Th u8 H");
    Ok(())
}

#[test]
fn a_range_of_counts_has_no_years() -> Outcome {
    let value = Value::count_range(amount("1200")?, amount("1500")?);
    assert_eq!(in_english(&value), "u1 Th u2 H to u1 Th u5 H");
    let value = Value::count_range(amount("2024")?, amount("25")?);
    assert_eq!(in_english(&value), "u2 Th t2 u4 to t2 u5");
    Ok(())
}

#[test]
fn a_range_end_with_a_fraction_or_a_sign_is_no_short_year() -> Outcome {
    let value = Value::range(amount("2024")?, amount("25.5")?);
    assert_eq!(in_english(&value), "t2 t2 u4 to t2 u5 point u5");
    let value = Value::range(amount("2024")?, amount("-25")?);
    assert_eq!(in_english(&value), "t2 t2 u4 to neg t2 u5");
    Ok(())
}

#[test]
fn a_short_year_of_two_zeros_is_two_ohs() -> Outcome {
    let mut data = english();
    if let Some(words) = data.english.as_mut() {
        words.oh = "O".into();
    }
    let value = Value::range(amount("1999")?, amount("00")?);
    let pieces = speak(&value, &data);
    let said = pieces.iter().map(short).collect::<Vec<_>>().join(" ");
    assert_eq!(said, "u19 t9 u9 to O O");
    Ok(())
}

#[test]
fn a_negative_sum_of_cents_keeps_its_sign() -> Outcome {
    assert_eq!(in_english(&money("-0.50", "XTS")?), "neg t5 [bits]");
    Ok(())
}

#[test]
fn an_ordinal_too_long_for_words_ends_in_an_ordinal() -> Outcome {
    let mut data = english();
    if let Some(words) = data.english.as_mut() {
        words.ordinal_units = numbered("o", 0..=19);
    }
    let value = Value::ordinal(digits("1000000000000")?, "th", Agreement::default());
    let pieces = speak(&value, &data);
    let said = pieces.iter().map(short).collect::<Vec<_>>().join(" ");
    assert_eq!(said, "u1 u0 u0 u0 u0 u0 u0 u0 u0 u0 u0 u0 o0");
    Ok(())
}

#[test]
fn a_year_or_fraction_too_long_for_words_is_read_as_digits() -> Outcome {
    let long = "1000000000000";
    let spelled = "u1 u0 u0 u0 u0 u0 u0 u0 u0 u0 u0 u0 u0";
    assert_eq!(in_english(&Value::year(digits(long)?)), spelled);
    let value = Value::fraction(digits(long)?, digits("2")?);
    assert_eq!(in_english(&value), format!("{spelled} halfs"));
    Ok(())
}

fn with_british(british: Option<British>) -> NumberData {
    let mut data = english();
    if let Some(words) = data.english.as_mut() {
        words.and = "&".into();
        words.ordinal_units = numbered("o", 0..=19);
        words.months = numbered("m", 1..=12);
        words.british = british;
    }
    data
}

fn assert_both(cases: &[(Value, &str, &str)]) {
    let the_of = British {
        the: "the".into(),
        of: "of".into(),
        ..British::default()
    };
    let (american, british) = (with_british(None), with_british(Some(the_of)));
    let say = |value: &Value, data: &NumberData| {
        let pieces = speak(value, data);
        pieces.iter().map(short).collect::<Vec<_>>().join(" ")
    };
    for (value, us, gb) in cases {
        assert_eq!(say(value, &american), *us, "American {value:?}");
        assert_eq!(say(value, &british), *gb, "British {value:?}");
    }
}

#[test]
fn a_british_number_has_and_before_its_last_two_digits() -> Outcome {
    let cardinal = |text| amount(text).map(|n| Value::cardinal(n, Agreement::default()));
    assert_both(&[
        (cardinal("107")?, "u1 H u7", "u1 H & u7"),
        (cardinal("1007")?, "u1 Th u7", "u1 Th & u7"),
        (cardinal("1300")?, "u1 Th u3 H", "u1 Th u3 H"),
        (cardinal("107000")?, "u1 H u7 Th", "u1 H & u7 Th"),
        (cardinal("2000011")?, "u2 M u11", "u2 M & u11"),
    ]);
    Ok(())
}

#[test]
fn a_british_date_is_the_day_of_its_month() {
    let value = Value::date(7, 9, None);
    assert_both(&[(value, "m9 o7", "the o7 of m9")]);
}

#[test]
fn british_hundredths_from_ten_on_have_no_word() -> Outcome {
    assert_both(&[
        (
            money("4.10", "XTS")?,
            "u4 [coins] & u10 [bits]",
            "u4 [coins] u10",
        ),
        (
            money("4.09", "XTS")?,
            "u4 [coins] & u9 [bits]",
            "u4 [coins] & u9 [bits]",
        ),
    ]);
    Ok(())
}
