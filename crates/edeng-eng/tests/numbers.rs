//! Numbers, dates and units are read as the words of the English fixtures.

use std::error::Error;

use edeng::{Input, Note, Phonemizer, Sentence, Span};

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
fn a_sum_of_a_mixed_number_names_its_currency_last() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("$1 1/2", "one and one half dollars"),
        ("$1 1/2 million", "one and one half million dollars"),
        (
            "It is $2 3/4 now",
            "It is two and three quarters dollars now",
        ),
        ("1 1/2 km", "one and one half kilometers"),
        ("$-1 1/2", "minus one and one half dollars"),
        (
            "$1999 1/2",
            "one thousand nine hundred ninety nine and one half dollars",
        ),
        (
            "1999 1/2 km",
            "one thousand nine hundred ninety nine and one half kilometers",
        ),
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
        ("on May 21st", "on May twenty first"),
        ("the May 5 election", "the May fifth election"),
        ("5th May 2025", "fifth May twenty twenty five"),
        ("the 5th of May 2025", "the fifth of May twenty twenty five"),
        ("I may 5 times", "I may five times"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_invisible_character_does_not_hide_a_date_or_a_year() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("Ma\u{ad}y 5", "May fifth"),
        ("May \u{ad}5", "May fifth"),
        ("May 5\u{ad}, 2026", "May fifth, twenty twenty six"),
        ("in 19\u{ad}66", "in nineteen sixty six"),
        ("in 1966\u{200b}", "in nineteen sixty six"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_invisible_character_does_not_hide_a_mark_between_numbers() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1966:1", "one thousand nine hundred sixty six one"),
        (
            "19\u{ad}66:\u{ad}1",
            "one thousand nine hundred sixty six one",
        ),
        ("1:\u{ad}1966", "one one thousand nine hundred sixty six"),
        ("1\u{ad}:1966", "one one thousand nine hundred sixty six"),
        (
            "1966-\u{ad}1-1",
            "one thousand nine hundred sixty six one one",
        ),
        ("19\u{ad}66:\u{ad}", "nineteen sixty six"),
        ("1966:\u{ad} 1", "nineteen sixty six: one"),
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
fn an_invisible_character_does_not_hide_a_magnitude_or_a_half_of_the_day(
) -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("$5 mil\u{ad}lion", "five million dollars"),
        ("$5 million\u{200b}", "five million dollars"),
        (
            "1200-1500 mil\u{ad}lion",
            "one thousand two hundred to one thousand five hundred million",
        ),
        ("4-5p\u{ad}m", "four to five p m"),
        ("4-5 pm\u{200b}", "four to five p m"),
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
fn a_chain_with_two_kinds_of_marks_has_no_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5-6\u{2011}7 km", "five six seven kilometers"),
        ("5\u{2010}6-7 km", "five six seven kilometers"),
        ("5-6\u{2013}7 km", "five six seven kilometers"),
        ("5\u{2013}6-7 km", "five six seven kilometers"),
        ("5-6.5 km", "five to six point five kilometers"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_chain_that_starts_with_an_ordinal_has_no_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5th-6-7", "fifth six seven"),
        ("5th\u{2011}6-7 km", "fifth six seven kilometers"),
        ("5\u{2011}th-6-7 km", "fifth six seven kilometers"),
        ("May 5th-6\u{2013}7", "May fifth six seven"),
        ("5th 6-7 km", "fifth six to seven kilometers"),
        ("5th - 6-7 km", "fifth six to seven kilometers"),
        ("month-6-7 km", "month six to seven kilometers"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_short_year_can_be_in_the_next_century() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1999-00", "nineteen ninety nine to oh oh"),
        ("1899–00", "eighteen ninety nine to oh oh"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_leading_zero_does_not_make_a_fraction_plural() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let unit = |text| say(&engine, text).pop();
    assert_eq!(unit("01/2 km"), unit("1/2 km"));
    assert_eq!(unit("2 01/2 km"), unit("2 1/2 km"));
    Ok(())
}

#[test]
fn a_fraction_of_a_magnitude_of_money_is_read() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("$1/2 million", "one half million dollars"),
        ("$3/4 million", "three quarters million dollars"),
        ("$2 1/2 million", "two and one half million dollars"),
        ("$1/2million", "one half million dollars"),
        ("$1/2-million", "one half million dollars"),
        ("$1/2  million", "one half million dollars"),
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

fn refusal(pack: &str) -> String {
    let loaded = Phonemizer::from_toml_named("eng.toml", pack);
    loaded.err().map(|e| e.to_string()).unwrap_or_default()
}

#[test]
fn a_number_table_that_english_does_not_read_is_refused() {
    let months = ["\"a\""; 12].join(", ");
    let ten = ["\"ə\""; 10].join(", ");
    let eight = ["\"ə\""; 8].join(", ");
    let tables = [
        format!("calendar]\nmonths = [{months}]"),
        "clock]\nhour = \"a\"\nquarter = \"a\"\nhalf = \"a\"\nto = \"a\"\nminute = \"a\"\n\
         second = \"a\""
            .to_string(),
        "ordinal]\nplain = [\"a\", \"b\"]\nformal = [\"a\", \"b\"]".to_string(),
        format!(
            "sounds]\nunits = [{ten}]\nteens = [{ten}]\ntens = [{eight}]\nand = \"ə\"\n\
             hundred = \"ə\"\nthousand = \"ə\"\nmillion = \"ə\"\ndecimal_word = \"a\""
        ),
    ];
    for table in tables {
        let found = refusal(&format!("{}\n[numbers.{table}\n", edeng_eng::MANIFEST));
        assert!(found.contains("eng.toml:"), "{table}: {found}");
        assert!(
            found.contains("cannot be used with `[numbers.english]`"),
            "{table}: {found}"
        );
    }
}

#[test]
fn currencies_that_share_a_word_keep_their_own_hundredth() -> Result<(), Box<dyn Error>> {
    let pound = "word = \"pound\", minor = \"penny\"";
    let shared = "word = \"dollar\", minor = \"penny\"";
    let manifest = edeng_eng::MANIFEST.replacen(pound, shared, 1);
    let engine = Phonemizer::from_toml_named("eng.toml", &manifest)?;
    for (input, spoken) in [
        ("$1.01", "one dollar and one cent"),
        ("£1.01", "one dollar and one penny"),
    ] {
        assert_eq!(say(&engine, input), say(&engine, spoken), "{input}");
    }
    Ok(())
}

#[test]
fn a_plural_of_more_than_one_word_is_refused() {
    for (from, to) in [
        ("penny = \"pence\"", "penny = \"pen ce\""),
        ("penny = \"pence\"", "\"a penny\" = \"pence\""),
    ] {
        let found = refusal(&edeng_eng::MANIFEST.replacen(from, to, 1));
        assert!(
            found.contains("eng.toml:") && found.contains("one word"),
            "{found}"
        );
    }
}

#[test]
fn a_fraction_of_a_hundred_is_read_in_hundredths() -> Result<(), Box<dyn Error>> {
    let pairs = [("1/100", "one hundredth"), ("3/100", "three hundredths")];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn counted_range_ends_are_no_years() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "$1999-2500",
            "one thousand nine hundred ninety nine to two thousand five hundred dollars",
        ),
        (
            "1200-1500 km",
            "one thousand two hundred to one thousand five hundred kilometers",
        ),
        (
            "1200-1500 million",
            "one thousand two hundred to one thousand five hundred million",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_end_with_a_group_mark_is_no_year() -> Result<(), Box<dyn Error>> {
    let counts = "one thousand two hundred to one thousand five hundred";
    let people = format!("{counts} people");
    let pairs = [
        ("1,200-1,500 people", people.as_str()),
        ("1,200–1,500 people", people.as_str()),
        ("1,200-1500 people", people.as_str()),
        ("1200-1,500 people", people.as_str()),
        ("1,200-1,500", counts),
        (
            "1,200.5-1,500",
            "one thousand two hundred point five to one thousand five hundred",
        ),
        (
            "1200-1500 people",
            "twelve hundred to fifteen hundred people",
        ),
        (
            "1914-1918, he said",
            "nineteen fourteen to nineteen eighteen he said",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn three_and_four_digits_with_a_group_mark_are_a_range() -> Result<(), Box<dyn Error>> {
    let counts = "five hundred to one thousand five hundred";
    let people = format!("{counts} people");
    let pairs = [
        ("500-1,500 people", people.as_str()),
        ("500–1,500 people", people.as_str()),
        ("500-1,500", counts),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn three_and_four_digits_before_what_they_count_are_a_range() -> Result<(), Box<dyn Error>> {
    let said = |end: &str| format!("five hundred to one thousand five hundred {end}");
    let rows = [
        ("500-1500 km", said("kilometers")),
        ("500-1500km", said("kilometers")),
        ("500\u{2011}1500 k\u{ad}m", said("kilometers")),
        (
            "500-1500%",
            "five hundred to fifteen hundred percent".into(),
        ),
        ("500-1500 million", said("million")),
        ("500-1500 Mil\u{ad}lion", said("million")),
        ("500-1500 millions.", said("millions")),
        ("$500-1500", said("dollars")),
        ("€ 500-1500", said("euros")),
        ("500-1500€", said("euros")),
        ("500-1500 €", said("euros")),
        ("$500-1500 million", said("million dollars")),
        (
            "500-1500 dollars",
            "five hundred to fifteen hundred dollars".into(),
        ),
        (
            "500-1500 Kilometers",
            "five hundred to fifteen hundred kilometers".into(),
        ),
        (
            "500-1500 percent",
            "five hundred to fifteen hundred percent".into(),
        ),
        (
            "500-1500 % 10 years ago",
            "five hundred to fifteen hundred percent ten years ago".into(),
        ),
        (
            "500-1500 cents",
            "five hundred to fifteen hundred cents".into(),
        ),
    ];
    let pairs = rows.each_ref().map(|(text, said)| (*text, said.as_str()));
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn three_and_four_digits_that_start_with_0_or_1_are_a_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("100-1000 people", "one hundred to one thousand people"),
        (
            "150-1200 people",
            "one hundred fifty to twelve hundred people",
        ),
        ("099-1200", "zero nine nine to twelve hundred"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_telephone_number_is_read_digit_by_digit() -> Result<(), Box<dyn Error>> {
    let number = "five five five one two three four";
    let said = |before: &str, after: &str| format!("{before}{number}{after}");
    let rows = [
        ("Call 555-1234 now.", said("call ", " now")),
        ("Call 555-1234, 5% off.", said("call ", " five percent off")),
        ("Call 555-1234 $5 fee", said("call ", " five dollars fee")),
        (
            "Call 555-1234 $.99 fee",
            said("call ", " ninety nine cents fee"),
        ),
        ("Call 555-1234 $-5", said("call ", " minus five dollars")),
        ("It costs 5€ 555-1234", said("it costs five euros ", "")),
        ("555-1234 & more", said("", " and more")),
        ("555-1234 kmart", said("", " kmart")),
        ("555–1234's end", said("", "'s end")),
        ("867-5300", "eight six seven five three zero zero".into()),
        ("555-0123", "five five five zero one two three".into()),
        ("800-0100", "eight zero zero zero one zero zero".into()),
    ];
    let pairs = rows.each_ref().map(|(text, said)| (*text, said.as_str()));
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_telephone_number_with_its_area_code_is_read_digit_by_digit() -> Result<(), Box<dyn Error>> {
    let number = "two one two five five five one two three four";
    let said = |before: &str, after: &str| format!("{before}{number}{after}");
    let rows = [
        ("212-555-1234", said("", "")),
        ("212\u{ad}\u{2011}\u{ad}555\u{2010}1234", said("", "")),
        ("(212) 555-1234", said("", "")),
        ("(212)555-1234", said("", "")),
        ("(212)-555-1234", said("", "")),
        ("(212)  555-1234", said("", "")),
        ("(212)\u{2009}555-1234", said("", "")),
        ("1-212 555-1234", said("one ", "")),
        (
            "1-212 555-1234 Thousand Oaks",
            said("one ", " thousand oaks"),
        ),
        (
            "1-800 500-1000",
            "one eight zero zero five zero zero one zero zero zero".into(),
        ),
        ("(212)\u{a0}555-1234", said("", "")),
        ("212 555-1234", said("", "")),
        ("Call (212) 555-1234, now.", said("call ", " now")),
        (
            "Call 212-555-1234 Thousand Oaks",
            said("call ", " thousand oaks"),
        ),
        ("1-212-555-1234", said("one ", "")),
        ("1 (212) 555-1234", said("one ", "")),
        ("(1-212-555-1234)", said("one ", "")),
        (
            "212-550-1230",
            "two one two five five zero one two three zero".into(),
        ),
    ];
    let pairs = rows.each_ref().map(|(text, said)| (*text, said.as_str()));
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn numbers_that_only_look_like_an_area_code_are_not_joined() -> Result<(), Box<dyn Error>> {
    let local = "five five five one two three four";
    let chain = "five hundred fifty five one thousand two hundred thirty four";
    let rows = [
        ("112 555-1234", format!("one hundred twelve {local}")),
        ("5€ 555-1234", format!("five euros {local}")),
        (
            "$212 555-1234",
            format!("two hundred twelve dollars {local}"),
        ),
        ("212) 555-1234", format!("two hundred twelve {local}")),
        (
            "300 500-1500 km",
            "three hundred five hundred to one thousand five hundred kilometers".into(),
        ),
        ("2-212-555-1234", format!("two two hundred twelve {chain}")),
        ("212-555-1234-5", format!("two hundred twelve {chain} five")),
        ("212-555-1,234", format!("two hundred twelve {chain}")),
        ("112-555-1234", format!("one hundred twelve {chain}")),
    ];
    let pairs = rows.each_ref().map(|(text, said)| (*text, said.as_str()));
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn round_numbers_of_three_and_four_digits_are_a_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("500-1500 people", "five hundred to fifteen hundred people"),
        ("250–1250", "two hundred fifty to twelve fifty"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn three_and_four_digits_before_an_era_are_years() -> Result<(), Box<dyn Error>> {
    let years = "four hundred seventy six to fourteen fifty three";
    let rows = [
        ("476-1453 AD", format!("{years} AD")),
        ("476–1453 CE", format!("{years} CE")),
        ("476-1453AD", format!("{years} AD")),
        ("476-1453 A.D.", format!("{years} A D")),
        ("476-1453 BC, then", format!("{years} BC then")),
        ("476-1453 B\u{ad}CE.", format!("{years} BCE")),
        ("476-1453 B.C.E. end", format!("{years} B C E end")),
        ("555-1234 ad", "five five five one two three four ad".into()),
        (
            "555-1234 ADs",
            "five five five one two three four ADs".into(),
        ),
    ];
    let pairs = rows.each_ref().map(|(text, said)| (*text, said.as_str()));
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn three_numbers_with_a_currency_or_a_unit_are_no_telephone_number() -> Result<(), Box<dyn Error>> {
    let chain = "five hundred fifty five one thousand two hundred thirty four";
    let count = format!("two hundred twelve {chain}");
    let rows = [
        ("212-555-1234 km", format!("{count} kilometers")),
        ("212-555-1234km", format!("{count} kilometers")),
        ("212-555-1234%", format!("{count} percent")),
        ("212-555-1234 €", format!("{count} euros")),
        (
            "$212-555-1234",
            format!("two hundred twelve dollars {chain}"),
        ),
        (
            "212-555-1234 $5",
            "two one two five five five one two three four five dollars".into(),
        ),
    ];
    let pairs = rows.each_ref().map(|(text, said)| (*text, said.as_str()));
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn known_limits_of_three_and_four_digits_before_a_noun() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("476-1453", "four seven six one four five three"),
        ("255-1024 people", "two five five one zero two four people"),
        (
            "Call 555-1234 Thousand Oaks",
            "call five hundred fifty five to one thousand two hundred thirty four thousand oaks",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_number_with_a_group_mark_starts_no_short_year_or_decade() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1,980-90", "one thousand nine hundred eighty ninety"),
        (
            "1,980-1,990s",
            "one thousand nine hundred eighty to one thousand nine hundred ninety s",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_possessive_magnitude_leaves_range_ends_as_counts() -> Result<(), Box<dyn Error>> {
    let counts = "one thousand two hundred to one thousand five hundred";
    let said = |end: &str| format!("{counts} {end}");
    let rows = [
        ("1200-1500 million's end", said("million's end")),
        ("1200-1500 million’s end", said("million's end")),
        ("1200-1500 million'S end", said("million'S end")),
        ("1200-1500 thousand's end", said("thousand's end")),
        ("1200-1500 billion's end", said("billion's end")),
        ("1200-1500 mil\u{ad}lion's end", said("million's end")),
    ];
    let pairs: Vec<_> = rows
        .iter()
        .map(|(text, say)| (*text, say.as_str()))
        .collect();
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_plural_magnitude_that_ends_the_sentence_leaves_range_ends_as_counts(
) -> Result<(), Box<dyn Error>> {
    let counts = "one thousand two hundred to one thousand five hundred";
    let said = |end: &str| format!("{counts} {end}");
    let rows = [
        ("1200-1500 millions", said("millions")),
        ("1200-1500 thousands", said("thousands")),
        ("1200-1500 billions", said("billions")),
        ("1200-1500 mil\u{ad}lions", said("millions")),
        ("1200-1500 millions.", said("millions")),
        ("1200-1500 millions?", said("millions")),
        ("1200-1500 millions! They left.", said("millions they left")),
        ("(1200-1500 millions).", said("millions")),
        ("“1200-1500 millions.”", said("millions")),
    ];
    let pairs: Vec<_> = rows
        .iter()
        .map(|(text, say)| (*text, say.as_str()))
        .collect();
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_plural_magnitude_that_ends_the_line_leaves_range_ends_as_counts() -> Result<(), Box<dyn Error>>
{
    let counts = "one thousand two hundred to one thousand five hundred millions";
    let texts = [
        "1200-1500 millions,",
        "1200-1500 millions;",
        "1200-1500 millions:",
        "1200-1500 millions...",
        "1200-1500 millions…",
        "(1200-1500 millions):",
        "1200-1500 millions\r\n",
    ];
    assert_eq!(differences(&texts.map(|text| (text, counts)))?, "");
    Ok(())
}

#[test]
fn a_range_with_a_short_year_stays_years_before_a_magnitude() -> Result<(), Box<dyn Error>> {
    let years = "nineteen eighty to ninety";
    let said = |end: &str| format!("{years} {end}");
    let rows = [
        ("1980-90 million.", said("million")),
        ("1980-90 millions.", said("millions")),
        ("1980–90 Million", said("million")),
        ("1980-90 million's end", said("million's end")),
        (
            "1999-00 millions.",
            "nineteen ninety nine to oh oh millions".to_owned(),
        ),
    ];
    let pairs: Vec<_> = rows
        .iter()
        .map(|(text, say)| (*text, say.as_str()))
        .collect();
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_with_a_short_year_stays_years_before_a_unit() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1980-90 km", "nineteen eighty to ninety kilometers"),
        ("1980–90km", "nineteen eighty to ninety kilometers"),
        (
            "1980-90 km's end",
            "nineteen eighty to ninety kilometers end",
        ),
        ("1999-00 km", "nineteen ninety nine to oh oh kilometers"),
        ("1980-90%", "nineteen eighty to ninety percent"),
        (
            "1200-1500 km",
            "one thousand two hundred to one thousand five hundred kilometers",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_sum_with_a_short_end_stays_a_count_without_a_magnitude() -> Result<(), Box<dyn Error>> {
    let counts = "one thousand nine hundred eighty to ninety dollars";
    let pairs = [("$1980-90", counts), ("1980-90 $", counts)];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_sum_that_looks_like_a_short_year_stays_a_count() -> Result<(), Box<dyn Error>> {
    let counts = "one thousand nine hundred eighty to ninety million";
    let said = |end: &str| format!("{counts} {end}");
    let rows = [
        ("$1980-90 million", said("dollars")),
        ("$1980-90 millions.", said("dollars")),
        ("$1980-90 million's end", said("dollars end")),
    ];
    let pairs: Vec<_> = rows
        .iter()
        .map(|(text, say)| (*text, say.as_str()))
        .collect();
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn known_limits_of_a_range_before_a_plural_magnitude() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "It cost 1200-1500 millions of dollars.",
            "it cost twelve hundred to fifteen hundred millions of dollars",
        ),
        (
            "Deaths in 1939-1945 millions.",
            "deaths in one thousand nine hundred thirty nine to one thousand nine hundred forty five millions",
        ),
        (
            "From 1939-1945 millions\ndied.",
            "from one thousand nine hundred thirty nine to one thousand nine hundred forty five millions died",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn years_before_a_plural_magnitude_inside_a_sentence_stay_years() -> Result<(), Box<dyn Error>> {
    let years = "nineteen thirty nine to nineteen forty five";
    let said = |end: &str| format!("from {years} {end}");
    let rows = [
        (
            "In 1945 millions were displaced.",
            "in nineteen forty five millions were displaced".to_owned(),
        ),
        ("From 1939-1945 millions died.", said("millions died")),
        (
            "From 1939-1945 millions, perhaps more, died.",
            said("millions perhaps more died"),
        ),
        (
            "From 1939-1945 millions (mostly civilians) died.",
            said("millions mostly civilians died"),
        ),
        (
            "From 1939-1945 millions of people died.",
            said("millions of people died"),
        ),
    ];
    let pairs: Vec<_> = rows
        .iter()
        .map(|(text, say)| (*text, say.as_str()))
        .collect();
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_number_before_a_magnitude_is_no_year() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "1999 million",
            "one thousand nine hundred ninety nine million",
        ),
        (
            "$1999 million",
            "one thousand nine hundred ninety nine million dollars",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_number_before_a_plural_magnitude_that_ends_the_sentence_or_line_is_no_year(
) -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1200 millions", "one thousand two hundred millions"),
        ("1200 thousands.", "one thousand two hundred thousands"),
        ("1200 BILLIONS?", "one thousand two hundred billions"),
        ("1200 mil\u{ad}lions.", "one thousand two hundred millions"),
        (
            "It cost 1200 millions! They left.",
            "it cost one thousand two hundred millions they left",
        ),
        ("(1200 millions).", "one thousand two hundred millions"),
        ("1200 millions,", "one thousand two hundred millions"),
        ("1200 millions...", "one thousand two hundred millions"),
        ("1200 millions\r\n", "one thousand two hundred millions"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_year_before_a_plural_magnitude_inside_a_sentence_stays_a_year() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "In 1945 millions of people died.",
            "in nineteen forty five millions of people died",
        ),
        (
            "In 1945 millions, perhaps more, died.",
            "in nineteen forty five millions perhaps more died",
        ),
        (
            "It ended in 1945. Millions.",
            "it ended in nineteen forty five millions",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn known_limits_of_a_number_before_a_plural_magnitude() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "It cost 1200 millions of dollars.",
            "it cost twelve hundred millions of dollars",
        ),
        (
            "In 1945 millions\ndied.",
            "in one thousand nine hundred forty five millions died",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_number_between_a_month_and_a_final_plural_magnitude_is_no_day() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("In May 5 millions.", "in May five millions"),
        ("In May 5 millions left.", "in May fifth millions left"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_ordinal_of_a_billion_or_more_is_read_as_one() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1000000000th", "one billionth"),
        ("2000000001st", "two billion first"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_of_a_sum_keeps_its_magnitude() -> Result<(), Box<dyn Error>> {
    let pairs = [("$5-10 million", "five to ten million dollars")];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_sum_before_a_plural_magnitude_reads_as_before_the_singular() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("$5 millions", "five million dollars"),
        ("$5 mil\u{ad}lions", "five million dollars"),
        ("5€ billions", "five billion euros"),
        ("-$5 thousands", "minus five thousand dollars"),
        ("$2.5 billions", "two point five billion dollars"),
        ("$2 1/2 millions", "two and one half million dollars"),
        ("$1/2 millions", "one half million dollars"),
        (
            "$1999 millions",
            "one thousand nine hundred ninety nine million dollars",
        ),
        (
            "$1200-1500 millions",
            "one thousand two hundred to one thousand five hundred million dollars",
        ),
        (
            "They lost $1200-1500 millions in May.",
            "They lost one thousand two hundred to one thousand five hundred million dollars in May",
        ),
        (
            "It cost $5 millions. They left.",
            "It cost five million dollars They left",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_plural_magnitude_without_a_sum_stays_plural() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5 millions", "five millions"),
        ("$5, millions", "five dollars millions"),
        ("millions $5", "millions five dollars"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_note_on_a_plural_magnitude_of_a_sum_replaces_it() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let note = Note::Respell("seven".to_owned());
    let input = Input::text("$5 millions").with_note(Span::new(3, 11), note)?;
    let read = |input: &Input| {
        let said = engine.phonemize(input).sentences;
        said.iter().map(Sentence::text).collect::<Vec<_>>()
    };
    assert_eq!(read(&input), read(&Input::text("five seven dollars")));
    Ok(())
}

#[test]
fn a_range_does_not_run_into_a_time_or_an_ordinal() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let to = say(&engine, "to");
    for text in ["3-4:30pm", "5-10th"] {
        let said = say(&engine, text);
        assert!(!to.iter().any(|to| said.contains(to)), "{text}: {said:?}");
    }
    Ok(())
}

#[test]
fn a_telephone_number_with_a_decimal_end_is_a_range() -> Result<(), Box<dyn Error>> {
    let pairs = [(
        "123.5-1234.5 km",
        "one hundred twenty three point five to one thousand two hundred thirty four point five kilometers",
    )];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_unit_after_a_fraction_above_one_is_plural() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("3/4 km", "three quarters kilometers"),
        ("1/2 km", "one half kilometer"),
        ("2 1/2 km", "two and one half kilometers"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_of_days_stays_as_written() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the 5th-6th May", "the fifth sixth May"),
        ("the 5th-6th of May", "the fifth sixth of May"),
        ("the 5th-6th-7th May", "the fifth sixth seventh May"),
        ("the 5th-6th-7th of May", "the fifth sixth seventh of May"),
        ("5-6 May", "five to six May"),
        ("May 5-6", "May five to six"),
        ("May 5th-6th", "May fifth sixth"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_date_after_a_determiner_stays_as_written() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("a 5th May celebration", "a fifth May celebration"),
        ("a 5 May celebration", "a May fifth celebration"),
        ("every 1st May", "every first May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_month_with_a_possessive_s_is_no_part_of_a_date() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5 May's vote", "five May's vote"),
        ("5 May’s vote", "five May’s vote"),
        ("'5 May' vote", "May fifth vote"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_possessive_s_after_a_number_ends_its_last_word() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5 May 2026's vote", "May fifth twenty twenty six's vote"),
        ("5/5/2026's vote", "May fifth twenty twenty six's vote"),
        ("May 5's vote", "May fifth's vote"),
        ("May 5’s vote", "May fifth's vote"),
        ("May 5'S vote", "May fifth's vote"),
        ("May 5th's vote", "May fifth's vote"),
        ("1990's music", "nineteen ninety's music"),
        ("-5's sign", "minus five's sign"),
        ("5.5's end", "five point five's end"),
        ("5-6's end", "five to six's end"),
        ("3:30's train", "three thirty's train"),
        ("3pm's train", "three p m's train"),
        ("May 5's-eye", "May fifth's-eye"),
        ("5's $6", "five's six dollars"),
        ("5's $", "five's dollar"),
        ("1/3's end", "one third's end"),
        ("2/3's end", "two thirds end"),
        ("3/4's end", "three quarters end"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_s_that_does_not_end_a_number_stays_a_letter() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("May 5 's vote", "May fifth s vote"),
        ("May 5''s vote", "May fifth s vote"),
        ("$5 's vote", "five dollars s vote"),
        ("5% 's vote", "five percent s vote"),
        ("$5''s vote", "five dollars s vote"),
        ("May 5'solo", "May fifth solo"),
        ("1 km'solo", "one km'solo"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_unicode_hyphen_joins_a_number_to_a_word_as_a_hyphen_does() -> Result<(), Box<dyn Error>> {
    let texts = [
        "May 5-year plan",
        "the 5-th man",
        "a 1st-class seat",
        "a 5-km run",
        "$1/2-million",
        "$5-million",
    ];
    let written = texts.map(|text| {
        let hyphens = ["\u{2010}", "\u{2011}"];
        hyphens.map(|hyphen| (text.replace('-', hyphen), text))
    });
    let pairs = written.iter().flatten();
    let pairs: Vec<_> = pairs.map(|(a, b)| (a.as_str(), *b)).collect();
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_unicode_hyphen_joins_two_numbers_as_a_hyphen_does() -> Result<(), Box<dyn Error>> {
    let texts = [
        "5-6 May",
        "May 5-6",
        "5-10 km",
        "$5-10",
        "4-5pm",
        "10,000-20,000",
        "1990-95",
        "1990-1980",
        "555-1234",
        "5-6-7 km",
        "5th-6-7 km",
        "2026-05-04",
        "1-2026-05-04",
        "2026-05-04-1",
    ];
    let written = texts.map(|text| {
        let hyphens = ["\u{2010}", "\u{2011}", "\u{ad}\u{2011}\u{ad}"];
        hyphens.map(|hyphen| (text.replace('-', hyphen), text))
    });
    let pairs = written.iter().flatten();
    let pairs: Vec<_> = pairs.map(|(a, b)| (a.as_str(), *b)).collect();
    assert_eq!(differences(&pairs)?, "");
    let ranges = [
        ("5\u{2011}6 May", "five to six May"),
        ("5\u{2010}10 km", "five to ten kilometers"),
    ];
    assert_eq!(differences(&ranges)?, "");
    Ok(())
}

#[test]
fn an_s_after_a_year_that_ends_in_0_is_a_decade() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the 1990s end", "the nineteen nineties end"),
        ("THE 1990S END", "THE nineteen nineties END"),
        ("the 1920s", "the nineteen twenties"),
        ("the 1930s", "the nineteen thirties"),
        ("the 1940s", "the nineteen forties"),
        ("the 1950s", "the nineteen fifties"),
        ("the 1960s", "the nineteen sixties"),
        ("the 1970s", "the nineteen seventies"),
        ("the 1980s", "the nineteen eighties"),
        ("the 1900s", "the nineteen hundreds"),
        ("the 2000s", "the two thousands"),
        ("the 2010s", "the twenty tens"),
        ("the 1990\u{ad}s end", "the nineteen nineties end"),
        ("the mid-1990s", "the mid nineteen nineties"),
        ("1990s-style music", "nineteen nineties style music"),
        ("the 1990s' end", "the nineteen nineties end"),
        ("1980s/1990s", "nineteen eighties nineteen nineties"),
        (
            "the 1990-2000s end",
            "the nineteen ninety to two thousands end",
        ),
        ("the 1980–90s end", "the nineteen eighty to nineties end"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_s_that_makes_no_decade_stays_a_letter() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the 1995s end", "the nineteen ninety five s end"),
        ("the 1990 s end", "the nineteen ninety s end"),
        ("5-10s", "five to ten s"),
        ("1990-95s", "nineteen ninety to ninety five s"),
        ("1990so", "nineteen ninety so"),
        ("$1990s", "one thousand nine hundred ninety dollars s"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_note_replaces_a_decade_only_with_its_s() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let read = |end| {
        let note = Note::Respell("sixties".to_owned());
        let input = Input::text("the 1990s end").with_note(Span::new(4, end), note)?;
        Ok::<_, Box<dyn Error>>(engine.phonemize(&input).sentences)
    };
    let (whole, part) = (read(9)?, read(8)?);
    let texts = |said: &[Sentence]| said.iter().map(Sentence::text).collect::<Vec<_>>();
    let plain = |text: &str| texts(&engine.phonemize(&Input::text(text)).sentences);
    assert_eq!(texts(&whole), plain("the sixties end"));
    assert_eq!(texts(&part), plain("the 1990s end"));
    let ignored: Vec<_> = part.iter().flat_map(|said| &said.ignored_notes).collect();
    assert_eq!(ignored, [&Span::new(4, 8)]);
    Ok(())
}

#[test]
fn a_possessive_s_after_an_amount_ends_its_last_word() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("$5's vote", "five dollars vote"),
        ("$1's vote", "one dollar's vote"),
        ("$1’s vote", "one dollar's vote"),
        ("$1\u{ad}'\u{ad}S vote", "one dollar's vote"),
        ("1$'s vote", "one dollar's vote"),
        ("-$1's vote", "minus one dollar's vote"),
        ("$1.01's vote", "one dollar and one cent's vote"),
        ("$5-10's vote", "five to ten dollars vote"),
        ("$1 1/2's vote", "one and one half dollars vote"),
        ("$1's $6", "one dollar's six dollars"),
        ("5%'s vote", "five percent's vote"),
        ("5-10%'s vote", "five to ten percent's vote"),
        ("$5 million's end", "five million dollars end"),
        ("$5 million’s end", "five million dollars end"),
        ("$1 million's end", "one million dollars end"),
        ("$1/2 million's end", "one half million dollars end"),
        ("$5-10 million's end", "five to ten million dollars end"),
        ("5 km's end", "five kilometers end"),
        ("1 km's end", "one kilometer's end"),
        ("1 km’s end", "one kilometer's end"),
        ("1 km\u{ad}'\u{ad}s end", "one kilometer's end"),
        ("1km's end", "one kilometer's end"),
        ("5-10 km's end", "five to ten kilometers end"),
        ("3/4 km's end", "three quarters kilometers end"),
        ("the €'s fall", "the euro's fall"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

/// The pack with a unit and a currency whose words end in `s`, and with the rows
/// `plurals` added to its table of plurals.
fn with_words_in_s(plurals: &str) -> Result<Phonemizer, Box<dyn Error>> {
    let manifest = edeng_eng::MANIFEST
        .replace("plurals = { ", &format!("plurals = {{ {plurals}"))
        .replace("[numbers.units]", "[numbers.units]\nS = \"siemens\"")
        .replace(
            "[numbers.currencies]",
            "[numbers.currencies]\nGRD = { sign = \"₯\", word = \"talaris\", minor = \"leptas\" }",
        );
    Ok(Phonemizer::from_toml_named("language.toml", &manifest)?)
}

#[test]
fn a_singular_word_that_ends_in_s_keeps_its_possessive_s() -> Result<(), Box<dyn Error>> {
    let engine = with_words_in_s("")?;
    let pairs = [
        ("1 S's end", "one siemens's end"),
        ("1 S’s end", "one siemens's end"),
        ("-1 S's end", "minus one siemens's end"),
        ("₯1's end", "one talaris's end"),
        ("1₯'s end", "one talaris's end"),
        ("₯0.01's end", "one leptas's end"),
        ("₯1.01's end", "one talaris and one leptas's end"),
        ("5 S's end", "five siemenss end"),
        ("2/3's end", "two thirds end"),
        ("5₯01's end", "five talaris one leptas's end"),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    let notes = [
        ("1 S's end", (0, 1), "seven siemens's end"),
        ("3/4 S's end", (0, 3), "seven siemenss end"),
        ("3/4 km's end", (0, 3), "seven kilometers end"),
    ];
    let texts = |said: &[Sentence]| said.iter().map(Sentence::text).collect::<Vec<_>>();
    for (text, (start, end), spoken) in notes {
        let note = Note::Respell("seven".to_owned());
        let input = Input::text(text).with_note(Span::new(start, end), note)?;
        let said = engine.phonemize(&input).sentences;
        let plain = engine.phonemize(&Input::text(spoken)).sentences;
        assert_eq!(texts(&said), texts(&plain), "{text}");
    }
    Ok(())
}

#[test]
fn an_unchanged_plural_that_ends_in_s_gets_no_second_possessive_s() -> Result<(), Box<dyn Error>> {
    let plurals = "siemens = \"siemens\", talaris = \"talaris\", leptas = \"leptas\", ";
    let engine = with_words_in_s(plurals)?;
    let pairs = [
        ("1 S's end", "one siemens's end"),
        ("5 S's end", "five siemens end"),
        ("5-10 S's end", "five to ten siemens end"),
        ("1.00 S's end", "one point zero zero siemens end"),
        ("₯1's end", "one talaris's end"),
        ("₯1.00's end", "one talaris's end"),
        ("₯0.01's end", "one leptas's end"),
        ("₯1.01's end", "one talaris and one leptas's end"),
        ("₯2.01's end", "two talaris and one leptas's end"),
        ("₯1.02's end", "one talaris and two leptas end"),
        ("₯2.00's end", "two talaris end"),
        ("5₯01's end", "five talaris one leptas's end"),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_fraction_of_one_counts_an_unchanged_plural_as_singular() -> Result<(), Box<dyn Error>> {
    let changed = with_words_in_s("")?;
    let unchanged = with_words_in_s("siemens = \"siemens\", talaris = \"talaris\", ")?;
    for engine in [&changed, &unchanged] {
        let said = say(engine, "1/2 S's end");
        assert_eq!(said, say(engine, "one half siemens's end"));
        let said = say(engine, "1/2₯'s end");
        assert_eq!(said, say(engine, "one half talaris's end"));
    }
    let pairs = [
        ("3/4 S's end", "three quarters siemens end"),
        ("2 1/2 S's end", "two and one half siemens end"),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&unchanged, text), say(&unchanged, spoken), "{text}");
    }
    let texts = |said: &[Sentence]| said.iter().map(Sentence::text).collect::<Vec<_>>();
    let notes = [
        ("1/2 S's end", (0, 3), "seven siemens's end"),
        ("3/4 S's end", (0, 3), "seven siemens end"),
        ("1₯'s end", (0, 1), "seven talaris's end"),
        ("1.00₯'s end", (0, 4), "seven talaris end"),
    ];
    for (text, (start, end), spoken) in notes {
        let note = Note::Respell("seven".to_owned());
        let input = Input::text(text).with_note(Span::new(start, end), note)?;
        let said = unchanged.phonemize(&input).sentences;
        let plain = unchanged.phonemize(&Input::text(spoken)).sentences;
        assert_eq!(texts(&said), texts(&plain), "{text}");
    }
    Ok(())
}

#[test]
fn a_plural_that_is_also_the_word_for_a_hundredth_stays_a_plural() -> Result<(), Box<dyn Error>> {
    let manifest = edeng_eng::MANIFEST.replace(
        "[numbers.currencies]",
        "[numbers.currencies]\nGRD = { sign = \"₯\", word = \"talaris\", minor = \"talariss\" }",
    );
    let engine = Phonemizer::from_toml_named("language.toml", &manifest)?;
    let pairs = [
        ("₯1's end", "one talaris's end"),
        ("₯2's end", "two talariss end"),
        ("₯2.00's end", "two talariss end"),
        (
            "₯5.01 million's end",
            "five point zero one million talariss end",
        ),
        ("₯0.01's end", "one talariss's end"),
        ("₯2.01's end", "two talariss and one talariss's end"),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    let note = Note::Respell("seven".to_owned());
    let input = Input::text("2.01₯'s end").with_note(Span::new(0, 4), note)?;
    let texts = |said: &[Sentence]| said.iter().map(Sentence::text).collect::<Vec<_>>();
    let said = engine.phonemize(&input).sentences;
    let plain = engine.phonemize(&Input::text("seven talaris's end"));
    assert_eq!(texts(&said), texts(&plain.sentences));
    Ok(())
}

#[test]
fn a_split_sum_ignores_the_hundredth_word_of_another_currency() -> Result<(), Box<dyn Error>> {
    let manifest = edeng_eng::MANIFEST.replace(
        "[numbers.currencies]",
        "[numbers.currencies]\nGRD = { sign = \"₯\", word = \"drachma\", minor = \"talaris\" }\nXTS = { sign = \"₰\", word = \"florin\", minor = \"talariss\" }",
    );
    let engine = Phonemizer::from_toml_named("language.toml", &manifest)?;
    let pairs = [
        ("5₯02's end", "five drachmas two talariss end"),
        ("5₯01's end", "five drachmas one talaris's end"),
        ("5₰01's end", "five florins one talariss's end"),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_magnitude_without_a_currency_keeps_its_possessive_s() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5 million's end", "five million's end"),
        ("a million’s end", "a million's end"),
        ("the km's end", "the kmz end"),
    ];
    assert_eq!(differences(&pairs)?, "");
    let engine = edeng_eng::phonemizer()?;
    let sentences = engine.phonemize(&Input::text("5 million's end")).sentences;
    let clauses = sentences.iter().flat_map(|said| &said.clauses);
    let spans: Vec<_> = clauses.flat_map(|c| &c.words).map(|w| w.span).collect();
    assert_eq!(
        spans,
        [Span::new(0, 1), Span::new(2, 11), Span::new(12, 15)]
    );
    Ok(())
}

#[test]
fn a_possessive_s_after_a_plural_magnitude_of_a_sum_ends_the_currency() -> Result<(), Box<dyn Error>>
{
    let pairs = [
        ("$5 millions's end", "five million dollars end"),
        ("$5 millions’s end", "five million dollars end"),
        ("$5 mil\u{ad}lions's end", "five million dollars end"),
        ("5€ billions's end", "five billion euros end"),
        ("$1/2 millions's end", "one half million dollars end"),
        ("$5-10 millions's end", "five to ten million dollars end"),
        ("$5 millions' end", "five million dollars end"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_plural_magnitude_without_a_sum_keeps_its_possessive_s() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let alone = say(&engine, "millions's");
    let [five, end] = ["five", "end"].map(|word| say(&engine, word));
    assert_ne!(alone, say(&engine, "millions"));
    assert_eq!(
        say(&engine, "5 millions's end"),
        [five, alone, end].concat()
    );
    let sentences = engine.phonemize(&Input::text("5 millions's end")).sentences;
    let clauses = sentences.iter().flat_map(|said| &said.clauses);
    let spans: Vec<_> = clauses.flat_map(|c| &c.words).map(|w| w.span).collect();
    assert_eq!(
        spans,
        [Span::new(0, 1), Span::new(2, 12), Span::new(13, 16)]
    );
    Ok(())
}

#[test]
fn a_magnitude_counts_as_one_in_any_letter_case() -> Result<(), Box<dyn Error>> {
    let range = "one thousand two hundred to one thousand five hundred";
    let said = |end: &str| format!("{range} {end}");
    let pairs = [
        (
            "1200 Million",
            "one thousand two hundred million".to_owned(),
        ),
        (
            "1200 mILLION",
            "one thousand two hundred mILLION".to_owned(),
        ),
        ("1200-1500 Million", said("million")),
        ("1200-1500 MILLION", said("million")),
        ("1200-1500 Mil\u{ad}lion", said("million")),
        ("1200-1500 Million's end", said("million's end")),
        ("1200-1500 Thousands.", said("thousands")),
        ("1200-1500 BILLIONS", said("billions")),
        ("$5 Million", "five million dollars".to_owned()),
        ("$5 MILLION", "five million dollars".to_owned()),
        ("$5 Millions", "five million dollars".to_owned()),
        ("$5 Million's end", "five million dollars end".to_owned()),
        ("$5 BILLIONS'S end", "five billion dollars end".to_owned()),
        ("$1/2 Million", "one half million dollars".to_owned()),
        ("$1/2-MILLIONS", "one half million dollars".to_owned()),
    ];
    let pairs = pairs.each_ref().map(|(text, said)| (*text, said.as_str()));
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_word_that_starts_with_a_magnitude_in_capitals_is_none() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1200 Millionaires", "twelve hundred millionaires"),
        ("$5 Millionaires", "five dollars millionaires"),
        ("$1/2 Millionaires", "one dollar two millionaires"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_year_before_a_plural_magnitude_in_capitals_stays_a_year() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "In 1945 Millions died.",
            "in nineteen forty five millions died",
        ),
        (
            "From 1939-1945 Millions died.",
            "from nineteen thirty nine to nineteen forty five millions died",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn known_limit_of_a_year_before_a_name_that_starts_with_a_magnitude() -> Result<(), Box<dyn Error>>
{
    let pairs = [(
        "In 2010 Thousand Oaks grew.",
        "in two thousand ten thousand oaks grew",
    )];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_title_that_is_read_as_a_magnitude_counts_as_one() -> Result<(), Box<dyn Error>> {
    let manifest =
        edeng_eng::MANIFEST.replace("[numbers.titles]", "[numbers.titles]\nmn = \"million\"");
    let engine = Phonemizer::from_toml_named("language.toml", &manifest)?;
    let pairs = [
        ("$5 mn", "five million dollars"),
        ("$5-10 mn", "five to ten million dollars"),
        ("1999 mn", "one thousand nine hundred ninety nine million"),
        (
            "1200-1500 mn",
            "one thousand two hundred to one thousand five hundred million",
        ),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_title_that_is_read_as_a_magnitude_makes_three_digits_and_four_a_range(
) -> Result<(), Box<dyn Error>> {
    let titles = "[numbers.titles]\nmn = \"million\"\nmns = \"millions\"";
    let manifest = edeng_eng::MANIFEST.replace("[numbers.titles]", titles);
    let engine = Phonemizer::from_toml_named("language.toml", &manifest)?;
    let pairs = [
        ("555-1234 mn", "555-1234 million"),
        ("212 555-1234 mn", "212 555-1234 million"),
        ("555-1234 mns.", "555-1234 millions."),
        ("555-1234 Dr", "555-1234 doctor"),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_title_that_is_read_as_a_plural_magnitude_counts_as_one() -> Result<(), Box<dyn Error>> {
    let titles = "[numbers.titles]\nmn = \"million\"\nmns = \"millions\"";
    let manifest = edeng_eng::MANIFEST.replace("[numbers.titles]", titles);
    let engine = Phonemizer::from_toml_named("language.toml", &manifest)?;
    let pairs = [
        ("$5 mn's end", "$5 million's end"),
        ("$5 mns's end", "$5 millions's end"),
        ("$1/2 mn", "one half million dollars"),
        ("$1/2 mns", "one half million dollars"),
        ("$1/2 mns's end", "$1/2 millions's end"),
        ("$1/2 Dr", "$1/2 doctor"),
        ("$5 mns", "five million dollars"),
        ("$5 mns. of debt", "five million dollars of debt"),
        ("$5-10 mns", "five to ten million dollars"),
        ("1200 mns.", "one thousand two hundred millions."),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_minus_sign_after_a_currency_sign_keeps_the_amount() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let range = "minus five hundred fifty five to one thousand two hundred thirty four dollars";
    let coded = "minus two hundred twelve dollars five hundred fifty five \
                 one thousand two hundred thirty four";
    let pairs = [
        ("$-555-1234", range),
        ("$−555-1234", range),
        ("$ -555-1234", range),
        ("$-212-555-1234", coded),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_spaced_hyphen_after_a_currency_sign_starts_a_telephone_number() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let local = "five five five one two three four";
    let pairs = [
        ("5 € - 555-1234", format!("five euros {local}")),
        ("5€ - 555-1234", format!("five euros {local}")),
        ("Fee 20 $ - 555-1234", format!("fee twenty dollars {local}")),
        (
            "Fee 20 $ - 212-555-1234",
            format!("fee twenty dollars two one two {local}"),
        ),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, &spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_note_on_an_amount_covers_the_possessive_s_that_touches_it() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng::phonemizer()?;
    let texts = |said: &[Sentence]| said.iter().map(Sentence::text).collect::<Vec<_>>();
    let plain = |text: &str| texts(&engine.phonemize(&Input::text(text)).sentences);
    let rows = [
        ("$5's vote", (1, 4), "seven dollar vote", 0),
        ("$5's vote", (0, 4), "seven vote", 0),
        ("$5's vote", (1, 2), "$5's vote", 1),
        ("5$'s vote", (0, 1), "seven dollar's vote", 0),
        ("5 km's vote", (0, 1), "seven kilometer's vote", 0),
        ("5 km's vote", (2, 4), "5 km's vote", 1),
    ];
    for (text, (start, end), spoken, ignored) in rows {
        let note = Note::Respell("seven".to_owned());
        let input = Input::text(text).with_note(Span::new(start, end), note)?;
        let said = engine.phonemize(&input).sentences;
        assert_eq!(texts(&said), plain(spoken), "{text} {start}..{end}");
        let count: usize = said.iter().map(|said| said.ignored_notes.len()).sum();
        assert_eq!(count, ignored, "{text} {start}..{end}");
    }
    Ok(())
}
