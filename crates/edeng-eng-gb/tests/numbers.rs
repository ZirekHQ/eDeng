//! Numbers, dates and money are read as British words.

use std::error::Error;

use edeng::{Input, Note, Phonemizer, Sentence, Span};

/// The sounds of each word, without the punctuation between them.
fn say(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    let texts = out.sentences.iter().map(Sentence::text);
    let joined = texts.collect::<Vec<_>>().join(" ");
    let words = joined.split(|c: char| c.is_whitespace() || ".,;:!?".contains(c));
    words.filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

fn differences(pairs: &[(&str, &str)]) -> Result<String, Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let differs = pairs.iter().filter_map(|(input, spoken)| {
        let (got, want) = (say(&engine, input), say(&engine, spoken));
        (got != want).then(|| format!("{input}: got {got:?} want {want:?}"))
    });
    Ok(differs.collect::<Vec<_>>().join("\n"))
}

#[test]
fn a_date_is_the_day_of_its_month() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("3/4/2025", "the third of April twenty twenty five"),
        (
            "25/12/2025",
            "the twenty fifth of December twenty twenty five",
        ),
        ("3.4.2025", "the third of April twenty twenty five"),
        ("2025-04-03", "the third of April twenty twenty five"),
        ("on 9 May 2026", "on the ninth of May twenty twenty six"),
        ("5 May", "the fifth of May"),
        ("1/1/2005", "the first of January two thousand and five"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_date_after_the_adds_no_second_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "the 3/4/2025 meeting",
            "the third of April twenty twenty five meeting",
        ),
        ("The 5 May meeting", "The fifth of May meeting"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_date_with_an_ordinal_day_is_the_day_of_its_month() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5th May 2025", "the fifth of May twenty twenty five"),
        ("on 21st June", "on the twenty first of June"),
        ("2nd May", "the second of May"),
        ("3rd April", "the third of April"),
        ("31st May", "the thirty first of May"),
        ("5-th May", "the fifth of May"),
        ("the 5th May 2025", "the fifth of May twenty twenty five"),
        ("the 5th of May 2025", "the fifth of May twenty twenty five"),
        ("4th and 5th May", "fourth and the fifth of May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_ordinal_that_is_no_day_of_a_month_stays_an_ordinal() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("32nd May", "thirty second May"),
        ("the 5th Mayor", "the fifth Mayor"),
        ("the 5th, May", "the fifth, May"),
        ("the 5th man", "the fifth man"),
        ("the 5th May's vote", "the fifth May's vote"),
        ("the 5th May’s vote", "the fifth May’s vote"),
        ("the 5th May\u{ad}'\u{ad}s vote", "the fifth May's vote"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_month_before_its_day_has_the_between_them() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("May 5", "May the fifth"),
        ("May 5, 2025", "May the fifth, twenty twenty five"),
        ("on May 21st", "on May the twenty first"),
        ("May 5th, 2025", "May the fifth, twenty twenty five"),
        ("May 31", "May the thirty first"),
        ("May the 5th", "May the fifth"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_month_after_the_has_no_second_the_before_its_day() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the May 5 election", "the May fifth election"),
        ("The May 5 election", "The May fifth election"),
        ("the May 5th election", "the May fifth election"),
        (
            "the May 5, 2025 election",
            "the May fifth, twenty twenty five election",
        ),
        ("t\u{ad}he May 5 election", "the May fifth election"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_the_farther_before_the_month_leaves_the_day_its_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the, May 5", "the, May the fifth"),
        ("the\nMay 5", "the\nMay the fifth"),
        ("the vote on May 5", "the vote on May the fifth"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_number_that_is_no_day_after_a_month_has_no_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("May 40", "May forty"),
        ("May 40th", "May fortieth"),
        ("May, 5th", "May, fifth"),
        ("May 1st-class", "May first class"),
        ("May 1st-\u{200b}class", "May first class"),
        ("May 5-year plan", "May five year plan"),
        ("the May 5-year plan", "the May five year plan"),
        ("I may 5 times", "I may five times"),
        ("man 5th", "man fifth"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_invisible_character_in_the_adds_no_second_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("t\u{200b}he 5 May", "the fifth of May"),
        ("\u{feff}The 5 May", "The fifth of May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_invisible_character_does_not_hide_a_date_or_a_year() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("Ma\u{ad}y 5th", "May the fifth"),
        ("May \u{ad}5th", "May the fifth"),
        ("May\u{200b} 5th", "May the fifth"),
        ("May 5\u{ad}th", "May the fifth"),
        ("Ma\u{ad}y 5", "May the fifth"),
        ("May \u{ad}5", "May the fifth"),
        ("May 5\u{ad}", "May the fifth"),
        ("May 2\u{ad}1", "May the twenty first"),
        ("the Ma\u{ad}y 5th election", "the May fifth election"),
        ("Ma\u{ad}y, 5th", "May, fifth"),
        ("May\u{ad}5", "May five"),
        ("in 19\u{ad}66", "in nineteen sixty six"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn an_invisible_character_does_not_hide_a_mark_between_numbers() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1966:1", "one thousand nine hundred and sixty six one"),
        (
            "19\u{ad}66:\u{ad}1",
            "one thousand nine hundred and sixty six one",
        ),
        (
            "1:\u{ad}1966",
            "one one thousand nine hundred and sixty six",
        ),
        (
            "1\u{ad}:1966",
            "one one thousand nine hundred and sixty six",
        ),
        (
            "1966-\u{ad}1-1",
            "one thousand nine hundred and sixty six one one",
        ),
        ("19\u{ad}66:\u{ad}", "nineteen sixty six"),
        ("1966:\u{ad} 1", "nineteen sixty six: one"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_date_after_the_adds_no_second_the_when_the_data_capitalises_it() -> Result<(), Box<dyn Error>>
{
    let pack = include_str!("../pack/language.toml");
    let capitalised = pack.replace("british = { the = \"the\"", "british = { the = \"The\"");
    assert_ne!(capitalised, pack);
    let engine = Phonemizer::from_toml_named("language.toml", &capitalised)?;
    for text in ["the 5 May", "The 5 May"] {
        assert_eq!(
            say(&engine, text),
            say(&engine, "the fifth of May"),
            "{text}"
        );
    }
    Ok(())
}

#[test]
fn a_date_after_the_and_a_break_keeps_its_own_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "the, 3/4/2025",
            "the, the third of April twenty twenty five",
        ),
        ("The\n5 May", "The\nthe fifth of May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_number_has_and_before_its_tens_and_units() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1,250", "one thousand two hundred and fifty"),
        ("1,005", "one thousand and five"),
        ("1,200", "one thousand two hundred"),
        ("100", "one hundred"),
        ("42", "forty two"),
        ("-150", "minus one hundred and fifty"),
        ("101st", "one hundred and first"),
        ("101.5", "one hundred and one point five"),
        ("in 2005", "in two thousand and five"),
        ("in 1966", "in nineteen sixty six"),
        ("150-250", "one hundred and fifty to two hundred and fifty"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_sum_ends_in_its_bare_pence() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("£3.50", "three pounds fifty"),
        ("£1.99", "one pound ninety nine"),
        ("£3.05", "three pounds and five pence"),
        ("£1.01", "one pound and one penny"),
        ("£0.50", "fifty pence"),
        ("£.99", "ninety nine pence"),
        ("£3.00", "three pounds"),
        (
            "£1,250.50",
            "one thousand two hundred and fifty pounds fifty",
        ),
        ("£2.5 million", "two point five million pounds"),
        ("£2.5 mil\u{ad}lion", "two point five million pounds"),
        ("$3.50", "three dollars fifty"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn other_values_are_read() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5 km", "five kilometres"),
        ("1 cm", "one centimetre"),
        ("50%", "fifty percent"),
        ("3/4", "three quarters"),
        ("3:00", "three o'clock"),
        ("09:05", "nine oh five"),
        ("Dr Smith", "doctor Smith"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn the_half_of_the_day_is_said_as_letters() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let end = |text| say(&engine, text).split_off(1);
    assert_eq!(end("3 am"), ["ˈeɪ", "ˈɛm"]);
    assert_eq!(end("3 pm"), ["pˈiː", "ˈɛm"]);
    Ok(())
}

#[test]
fn a_british_date_has_british_sounds() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let said = say(&engine, "3/4/2025").join(" ");
    assert_eq!(said, "ðə θˈɜːd ˈɒv ˈeɪpɹəl twˈɛnti twˈɛnti fˈaɪv");
    Ok(())
}

#[test]
fn thirty_has_a_t_and_a_plural_unit_keeps_its_vowels() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    assert_eq!(say(&engine, "30 km"), ["θˈɜːti", "kəlˈɒmətəz"]);
    assert_eq!(say(&engine, "1 km"), ["wˈʌn", "kəlˈɒmətə"]);
    Ok(())
}

#[test]
fn an_empty_british_word_is_refused() {
    for word in ["the", "of"] {
        let (entry, empty) = (format!("{word} = \"{word}\""), format!("{word} = \"\""));
        let manifest = edeng_eng_gb::MANIFEST.replacen(&entry, &empty, 1);
        let loaded = Phonemizer::from_toml_named("gb.toml", &manifest);
        let found = loaded.err().map(|e| e.to_string()).unwrap_or_default();
        let named = found.contains("gb.toml:") && found.contains(&format!("`{word}`"));
        assert!(named, "{word}: {found}");
    }
}

#[test]
fn two_joined_days_before_a_month_are_a_range_of_days() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5th-6th May", "the fifth to the sixth of May"),
        ("5th–6th May", "the fifth to the sixth of May"),
        ("5-6 May", "the fifth to the sixth of May"),
        ("5-6th May", "the fifth to the sixth of May"),
        ("5th-6 May", "the fifth to the sixth of May"),
        ("5-th-6-th May", "the fifth to the sixth of May"),
        (
            "on 5–6 May 2025",
            "on the fifth to the sixth of May twenty twenty five",
        ),
        ("30-31 May", "the thirtieth to the thirty first of May"),
        (
            "5\u{ad}th\u{ad}-\u{ad}6th May",
            "the fifth to the sixth of May",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_of_days_after_the_adds_no_second_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the 5th-6th May", "the fifth to the sixth of May"),
        ("The 5th–6th May", "The fifth to the sixth of May"),
        (
            "the 5-6 May meeting",
            "the fifth to the sixth of May meeting",
        ),
        ("the, 5-6 May", "the, the fifth to the sixth of May"),
        ("the May 5-6 election", "the May fifth to sixth election"),
        (
            "the May 5th-6th election",
            "the May fifth to sixth election",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn two_joined_days_before_of_and_a_month_are_a_range_of_days() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the 5th-6th of May", "the fifth to the sixth of May"),
        ("The 5th–6th of May", "The fifth to the sixth of May"),
        ("5th-6th of May", "the fifth to the sixth of May"),
        (
            "the 5th-6th of May 2026",
            "the fifth to the sixth of May twenty twenty six",
        ),
        ("the 5-6th of May", "the fifth to the sixth of May"),
        ("the 5th-6 of May", "the fifth to the sixth of May"),
        ("on 5th-6th of May", "on the fifth to the sixth of May"),
        ("the, 5th-6th of May", "the, the fifth to the sixth of May"),
        (
            "the 5\u{ad}th\u{ad}-6th\u{ad} o\u{ad}f M\u{ad}ay",
            "the fifth to the sixth of May",
        ),
        (
            "the 5th-6th of May's events",
            "the fifth to the sixth of May's events",
        ),
        (
            "the meeting 5th-6th of May",
            "the meeting the fifth to the sixth of May",
        ),
        ("a 5th-6th of May event", "a fifth to sixth of May event"),
        ("every 5th-6th of May", "every fifth to sixth of May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn two_joined_numbers_before_of_that_are_no_days_stay_as_they_are() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5-6 of May", "five to six of May"),
        ("the 5th-6th of men", "the fifth sixth of men"),
        ("the 5th-6th of Mayor", "the fifth sixth of Mayor"),
        ("the 5th-6th off May", "the fifth sixth off May"),
        ("the 6th-5th of May", "the sixth fifth of May"),
        ("the 5th-5th of May", "the fifth fifth of May"),
        ("the 5th-32nd of May", "the fifth thirty second of May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_chain_of_three_days_is_no_range_of_days() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the 5th-6th-7th May", "the fifth sixth the seventh of May"),
        ("the 5th-6th-7th of May", "the fifth sixth seventh of May"),
        ("the 5th–6th–7th of May", "the fifth sixth seventh of May"),
        (
            "the 5-th-6-th-7-th of May",
            "the fifth sixth seventh of May",
        ),
        (
            "the 5th\u{ad}-\u{ad}6th-7th of May",
            "the fifth sixth seventh of May",
        ),
        ("the 5th/6th-7th of May", "the fifth sixth seventh of May"),
        ("the 5th-6-7th of May", "the fifth six seventh of May"),
        ("May 5th-6th-7th", "May the fifth sixth seventh"),
        ("5th-6-7 May", "fifth six the seventh of May"),
        ("5th-6-7 of May", "fifth six seven of May"),
        ("5th-6th-7 May", "fifth sixth the seventh of May"),
        ("May 5th-6-7", "May the fifth six seven"),
        (
            "5th-6th-7th-8th May",
            "fifth sixth seventh the eighth of May",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_unicode_hyphen_in_a_chain_of_three_days_leaves_no_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "the 5th\u{2011}6th-7th May",
            "the fifth sixth the seventh of May",
        ),
        (
            "the 5th\u{2010}6th-7th of May",
            "the fifth sixth seventh of May",
        ),
        ("5th\u{2011}6-7 May", "fifth six the seventh of May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_unicode_hyphen_after_a_day_without_a_suffix_leaves_no_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5\u{2011}6th-7th May", "five sixth the seventh of May"),
        ("5\u{2010}6th-7th of May", "five sixth seventh of May"),
        ("5\u{2011}6-7 May", "five six the seventh of May"),
        (
            "5\u{ad}\u{2010}\u{ad}6-7 May",
            "five six the seventh of May",
        ),
        ("May 5\u{2011}6-7", "May five six seven"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_chain_with_two_kinds_of_marks_has_no_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5-6\u{2011}7 May", "five six the seventh of May"),
        ("5-6\u{2010}7 May", "five six the seventh of May"),
        (
            "5-6\u{ad}\u{2011}\u{ad}7 May",
            "five six the seventh of May",
        ),
        ("5-6\u{2013}7 May", "five six the seventh of May"),
        ("5\u{2013}6-7 km", "five six seven kilometres"),
        ("May 5-6\u{2011}7", "May five six seven"),
        ("May 5-6\u{2013}7", "May five six seven"),
        ("May 5th-6\u{2011}7", "May the fifth six seven"),
        ("May 5th-6th-7", "May the fifth sixth seven"),
        ("5-6.5 km", "five to six point five kilometres"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn the_first_number_of_a_chain_keeps_its_leading_zero() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5\u{2011}06-07 km", "five zero six zero seven kilometres"),
        ("5\u{2010}06-07 km", "five zero six zero seven kilometres"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_of_numbers_after_a_month_keeps_its_leading_zeros() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    for (suffixed, plain) in [
        ("May 5th-06 km", "May 5-06 km"),
        ("May 05th-6 km", "May 05-6 km"),
        ("May 05th-06", "May 05-06"),
        ("May 5th-6 km", "May 5-6 km"),
    ] {
        assert_eq!(say(&engine, suffixed), say(&engine, plain), "{suffixed}");
    }
    Ok(())
}

#[test]
fn a_minus_before_a_date_is_read_before_one_day_and_a_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("-5 May", "minus the fifth of May"),
        ("-5-6 May", "minus the fifth to the sixth of May"),
        ("-5-6 of May", "minus five to six of May"),
        ("May -5-6", "May minus five to six"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_day_that_no_mark_joins_to_a_range_leaves_the_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "the 4th, 5th-6th of May",
            "the fourth, the fifth to the sixth of May",
        ),
        (
            "the 4th - 5th-6th of May",
            "the fourth - the fifth to the sixth of May",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_of_days_after_a_month_has_the_before_each_day() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("May 5-6", "May the fifth to the sixth"),
        ("May 5–6", "May the fifth to the sixth"),
        ("May 5th-6th", "May the fifth to the sixth"),
        ("May 5-6th", "May the fifth to the sixth"),
        ("May 5th-6", "May the fifth to the sixth"),
        (
            "on May 5-6, 2025",
            "on May the fifth to the sixth, twenty twenty five",
        ),
        ("Ma\u{ad}y 5\u{ad}-6", "May the fifth to the sixth"),
        ("Ma\u{ad}y 5th\u{ad}-6th", "May the fifth to the sixth"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_that_is_no_range_of_days_stays_as_it_is() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5-6 men", "five to six men"),
        ("the 5th-6th man", "the fifth sixth man"),
        ("40-50 May", "forty to fifty May"),
        ("2.5-6 May", "two point five to six May"),
        ("10:5-6 May", "ten five to six May"),
        ("£5-6 May", "five to six pounds May"),
        ("6-5 May", "six the fifth of May"),
        ("5-6 Mayor", "five to six Mayor"),
        ("man 5-6", "man five to six"),
        ("May, 5-6", "May, five to six"),
        ("May 30-40", "May thirty to forty"),
        ("May 5-6.5", "May five to six point five"),
        ("May 5-6 km", "May five to six kilometres"),
        ("May 5-6%", "May five to six percent"),
        ("May 5-6 million", "May five to six million"),
        ("May 5-6pm", "May five to six p m"),
        ("May 5-6 pm", "May five to six p m"),
        ("May 5-6-year plan", "May five to six year plan"),
        ("May 5th-6th-class", "May the fifth sixth class"),
        ("5th-5th May", "fifth the fifth of May"),
        ("6th-5th May", "sixth the fifth of May"),
        ("5-32 May", "five to thirty two May"),
        ("0-6 May", "zero to six May"),
        ("May 0-6", "May zero to six"),
        ("May 5.5-6", "May five point five to six"),
        ("May 5-6/7", "May five to six seven"),
        ("Mayor 5-6", "Mayor five to six"),
        ("Mayor 5th-6th", "Mayor fifth sixth"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_with_a_suffix_that_counts_something_is_no_range_of_days() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("May 5th-6 km", "May five to six kilometres"),
        ("May 5th-6%", "May five to six percent"),
        ("May 5th-6 million", "May five to six million"),
        ("May 5th-6 pm", "May five to six p m"),
        ("May 5th-6,000", "May the fifth six thousand"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_after_a_month_that_ends_with_a_suffix_counts_nothing() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("May 5th-6th pm", "May the fifth to the sixth pm"),
        ("May 5-6th pm", "May the fifth to the sixth pm"),
        ("May 5th-6th%", "May the fifth to the sixth percent"),
        ("May 5th-6th million", "May the fifth to the sixth million"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_date_after_another_determiner_has_no_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("a 5th May celebration", "a fifth of May celebration"),
        ("a 5 May celebration", "a fifth of May celebration"),
        ("A 5 May celebration", "A fifth of May celebration"),
        ("an 8 May parade", "an eighth of May parade"),
        ("every 1st May", "every first of May"),
        ("ev\u{ad}ery 1st May", "every first of May"),
        ("my 5 May speech", "my fifth of May speech"),
        (
            "a 3/4/2025 meeting",
            "a third of April twenty twenty five meeting",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn each_determiner_of_the_pack_replaces_the() -> Result<(), Box<dyn Error>> {
    let determiners = [
        "a", "an", "another", "any", "each", "every", "his", "its", "my", "our", "their", "your",
    ];
    let pairs = determiners.map(|word| {
        let written = format!("{word} 5th May party");
        (written, format!("{word} fifth of May party"))
    });
    let pairs: Vec<_> = pairs
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_of_days_after_another_determiner_has_no_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("a 5-6 May event", "a fifth to sixth of May event"),
        ("a 5th–6th May event", "a fifth to sixth of May event"),
        ("every 5-6 May", "every fifth to sixth of May"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_date_that_no_determiner_is_directly_before_keeps_its_the() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("every, 1 May", "every, the first of May"),
        ("a\n5 May", "a\nthe fifth of May"),
        ("every year 1 May", "every year the first of May"),
        ("is this 5 May?", "is this the fifth of May?"),
        ("I told her 5 May", "I told her the fifth of May"),
        ("a man, 5-6 May", "a man, the fifth to the sixth of May"),
        ("every May 5", "every May the fifth"),
        ("every May 5-6", "every May the fifth to the sixth"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_determiner_that_is_not_one_word_is_refused() {
    let unmet = ["123", ",", "every,", "-every", "ev\u{ad}ery"];
    for word in ["", " ", "each and"].into_iter().chain(unmet) {
        let entry = format!("determiners = [\"{word}\", ");
        let manifest = edeng_eng_gb::MANIFEST.replacen("determiners = [", &entry, 1);
        let loaded = Phonemizer::from_toml_named("gb.toml", &manifest);
        let found = loaded.err().map(|e| e.to_string()).unwrap_or_default();
        let named = found.contains("gb.toml:") && found.contains("`determiners`");
        assert!(named, "{word:?}: {found}");
    }
}

#[test]
fn a_determiner_that_is_a_title_is_refused() {
    for word in ["Mr", "Mrs", "Prof"] {
        let entry = format!("determiners = [\"{word}\", ");
        let manifest = edeng_eng_gb::MANIFEST.replacen("determiners = [", &entry, 1);
        let loaded = Phonemizer::from_toml_named("gb.toml", &manifest);
        let found = loaded.err().map(|e| e.to_string()).unwrap_or_default();
        let named = found.contains("gb.toml:") && found.contains("`determiners`");
        assert!(named, "{word:?}: {found}");
    }
}

#[test]
fn a_determiner_in_another_case_than_a_title_is_a_word() -> Result<(), Box<dyn Error>> {
    let entry = "determiners = [\"prof\", ";
    let manifest = edeng_eng_gb::MANIFEST.replacen("determiners = [", entry, 1);
    let engine = Phonemizer::from_toml_named("gb.toml", &manifest)?;
    assert_eq!(
        say(&engine, "prof 5 May"),
        say(&engine, "prof fifth of May")
    );
    Ok(())
}

#[test]
fn a_determiner_may_have_a_mark_that_joins_its_letters() -> Result<(), Box<dyn Error>> {
    let entry = "determiners = [\"today's\", ";
    let manifest = edeng_eng_gb::MANIFEST.replacen("determiners = [", entry, 1);
    let engine = Phonemizer::from_toml_named("gb.toml", &manifest)?;
    assert_eq!(
        say(&engine, "today's 5 May"),
        say(&engine, "today's fifth of May")
    );
    Ok(())
}

#[test]
fn a_pack_without_determiners_leaves_out_the_only_after_the() -> Result<(), Box<dyn Error>> {
    let pack = edeng_eng_gb::MANIFEST;
    let start = pack.find(", determiners = [").ok_or("no determiners")?;
    let end = start + pack[start..].find(']').ok_or("no end")? + 1;
    let engine = Phonemizer::from_toml_named("gb.toml", &[&pack[..start], &pack[end..]].concat())?;
    assert_eq!(say(&engine, "the 5 May"), say(&engine, "the fifth of May"));
    assert_eq!(
        say(&engine, "every 5 May"),
        say(&engine, "every the fifth of May")
    );
    Ok(())
}

#[test]
fn a_month_with_a_possessive_s_is_no_part_of_a_date() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("5 May's vote", "five May's vote"),
        ("5 May’s vote", "five May’s vote"),
        ("5 May\u{ad}'\u{ad}s vote", "five May's vote"),
        ("5-6 May's vote", "five to six May's vote"),
        ("'5 May' vote", "the fifth of May vote"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_possessive_s_after_a_date_ends_its_last_word() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "5 May 2026's vote",
            "the fifth of May twenty twenty six's vote",
        ),
        (
            "the 5 May 2026's vote",
            "the fifth of May twenty twenty six's vote",
        ),
        (
            "5/5/2026's vote",
            "the fifth of May twenty twenty six's vote",
        ),
        ("May 5's vote", "May the fifth's vote"),
        ("the May 5's vote", "the May fifth's vote"),
        ("May 5\u{ad}’\u{ad}s vote", "May the fifth's vote"),
        ("May 5th's vote", "May the fifth's vote"),
        ("May 5-6's vote", "May the fifth to the sixth's vote"),
        ("May 5th-6th's vote", "May the fifth to the sixth's vote"),
        (
            "5th-6th May 2026's vote",
            "the fifth to the sixth of May twenty twenty six's vote",
        ),
        ("2026's vote", "twenty twenty six's vote"),
        ("the 5th's vote", "the fifth's vote"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_note_replaces_a_number_only_with_its_possessive_s() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let read = |end| {
        let note = Note::Respell("sixth".to_owned());
        let input = Input::text("May 5's vote").with_note(Span::new(4, end), note)?;
        Ok::<_, Box<dyn Error>>(engine.phonemize(&input).sentences)
    };
    let (whole, part) = (read(7)?, read(5)?);
    let texts = |said: &[Sentence]| said.iter().map(Sentence::text).collect::<Vec<_>>();
    let plain = |text: &str| texts(&engine.phonemize(&Input::text(text)).sentences);
    assert_eq!(texts(&whole), plain("May sixth vote"));
    assert_eq!(texts(&part), plain("May 5's vote"));
    let ignored: Vec<_> = part.iter().flat_map(|said| &said.ignored_notes).collect();
    assert_eq!(ignored, [&Span::new(4, 5)]);
    Ok(())
}

#[test]
fn a_unicode_hyphen_joins_a_number_to_a_word_as_a_hyphen_does() -> Result<(), Box<dyn Error>> {
    let texts = [
        "May 5-year plan",
        "the May 5-year plan",
        "May 1st-class",
        "a 5-year plan",
        "5-th May",
        "the 5-th man",
        "5-th to 6-th May",
        "a 5-km run",
        "$1/2-million",
        "$5-million",
    ];
    assert_eq!(hyphen_differences(&texts)?, "");
    let ranges = [
        ("5\u{2011}th-6\u{2011}th May", "5-th-6-th May"),
        ("May 5-6\u{2011}year plan", "May five to six year plan"),
        ("May 5th-6th\u{2011}class", "May the fifth sixth class"),
    ];
    assert_eq!(differences(&ranges)?, "");
    Ok(())
}

#[test]
fn a_unicode_hyphen_joins_two_numbers_as_a_hyphen_does() -> Result<(), Box<dyn Error>> {
    let texts = [
        "May 5-6",
        "5-6 May",
        "5th-6th May",
        "the 5th-6th of May",
        "May 5th-6th",
        "May 5th-6 km",
        "May 5-6-7",
        "May 5-4",
        "5-6-7 May",
        "5-06-07 km",
        "5-10 km",
        "2024-25",
        "2026-05-04",
    ];
    assert_eq!(hyphen_differences(&texts)?, "");
    let ranges = [
        ("May 5\u{2011}6", "May the fifth to the sixth"),
        ("5\u{2011}6 May", "the fifth to the sixth of May"),
        ("5\u{2010}10 km", "five to ten kilometres"),
    ];
    assert_eq!(differences(&ranges)?, "");
    Ok(())
}

#[test]
fn a_unicode_hyphen_beside_a_number_links_and_is_not_skipped() -> Result<(), Box<dyn Error>> {
    let engine = edeng_eng_gb::phonemizer()?;
    let said = |text: &str| {
        let sentences = engine.phonemize(&Input::text(text)).sentences;
        let skipped = sentences
            .iter()
            .map(|said| said.skipped.len())
            .sum::<usize>();
        let texts: Vec<_> = sentences.iter().map(Sentence::text).collect();
        (texts, skipped)
    };
    for text in [
        "4-1/2 km",
        "5-6 May",
        "5th-6th May",
        "May 5-6-7",
        "10-5",
        "555-1234",
        "a 4-ounce cup",
        "far\u{301}-8",
    ] {
        for hyphen in ["\u{2010}", "\u{2011}", "\u{ad}\u{2011}\u{ad}"] {
            assert_eq!(said(&text.replace('-', hyphen)), said(text), "{text}");
        }
        assert_eq!(said(text).1, 0, "{text}");
    }
    assert_eq!(said("5 \u{2011} 6").1, 1);
    Ok(())
}

/// The differences between each text and the same text with its hyphens written
/// as U+2010, as U+2011 or as U+2011 between soft hyphens.
fn hyphen_differences(texts: &[&str]) -> Result<String, Box<dyn Error>> {
    let hyphens = ["\u{2010}", "\u{2011}", "\u{ad}\u{2011}\u{ad}"];
    let pairs = texts.iter().flat_map(|text| {
        let written = hyphens.map(|hyphen| text.replace('-', hyphen));
        written.map(|written| (written, *text))
    });
    let pairs: Vec<_> = pairs.collect();
    let pairs: Vec<_> = pairs.iter().map(|(a, b)| (a.as_str(), *b)).collect();
    differences(&pairs)
}

#[test]
fn an_s_after_a_year_that_ends_in_0_is_a_decade() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("the 1920s end", "the nineteen twenties end"),
        ("the 1930s end", "the nineteen thirties end"),
        ("the 1940s end", "the nineteen forties end"),
        ("the 1950s end", "the nineteen fifties end"),
        ("the 1960s end", "the nineteen sixties end"),
        ("the 1970s end", "the nineteen seventies end"),
        ("the 1980s end", "the nineteen eighties end"),
        ("the 1990s end", "the nineteen nineties end"),
        ("the 2000s end", "the two thousands end"),
        (
            "the 1990–2000s end",
            "the nineteen ninety to two thousands end",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_possessive_s_after_an_amount_ends_its_last_word() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("£5's vote", "five pounds vote"),
        ("£1's vote", "one pound's vote"),
        ("£3.50's vote", "three pounds fifty's vote"),
        ("£3.05's vote", "three pounds and five pence's vote"),
        ("£5 million's end", "five million pounds end"),
        ("5%'s vote", "five percent's vote"),
        ("1 km's end", "one kilometre's end"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_possessive_magnitude_leaves_range_ends_as_counts() -> Result<(), Box<dyn Error>> {
    let pairs = [(
        "1200-1500 million's end",
        "one thousand two hundred to one thousand five hundred million's end",
    )];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_with_a_short_year_stays_years_before_a_magnitude() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1980-90 million.", "nineteen eighty to ninety million"),
        ("1980-90 km", "nineteen eighty to ninety kilometres"),
        (
            "1999-00 millions.",
            "nineteen ninety nine to oh oh millions",
        ),
        (
            "£1980-90 million",
            "one thousand nine hundred and eighty to ninety million pounds",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_range_end_with_a_group_mark_is_no_year() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "1,200-1,550 people",
            "one thousand two hundred to one thousand five hundred and fifty people",
        ),
        ("1200-1550 people", "twelve hundred to fifteen fifty people"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn three_and_four_digits_that_count_are_a_range() -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "500-1,500 people",
            "five hundred to one thousand five hundred people",
        ),
        (
            "500-1500 km",
            "five hundred to one thousand five hundred kilometres",
        ),
        (
            "£500-1500",
            "five hundred to one thousand five hundred pounds",
        ),
        ("500-1500 pence", "five hundred to fifteen hundred pence"),
        ("100-1000 people", "one hundred to one thousand people"),
        (
            "Call 555-1234 now.",
            "call five five five one two three four now",
        ),
        (
            "(212) 555-1234",
            "two one two five five five one two three four",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_sum_before_a_plural_magnitude_reads_as_before_the_singular() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("£5 millions", "five million pounds"),
        (
            "$1200-1500 millions",
            "one thousand two hundred to one thousand five hundred million dollars",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_magnitude_counts_as_one_in_any_letter_case() -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1200 Million", "one thousand two hundred million"),
        (
            "1200-1500 MILLION",
            "one thousand two hundred to one thousand five hundred million",
        ),
        ("£5 Million", "five million pounds"),
        ("£1/2 Millions", "one half million pounds"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_number_before_a_plural_magnitude_that_ends_the_sentence_or_line_is_a_count(
) -> Result<(), Box<dyn Error>> {
    let pairs = [
        ("1200 millions.", "one thousand two hundred millions"),
        ("1200 thousands:", "one thousand two hundred thousands"),
        ("In May 5 millions.", "in May five millions"),
        ("In May 5-6 millions.", "in May five to six millions"),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}

#[test]
fn a_title_that_is_read_as_a_magnitude_counts_as_one() -> Result<(), Box<dyn Error>> {
    let titles = "[numbers.titles]\nmns = \"millions\"";
    let manifest = edeng_eng_gb::MANIFEST.replace("[numbers.titles]", titles);
    let engine = Phonemizer::from_toml_named("language.toml", &manifest)?;
    let pairs = [
        ("£5 mns", "five million pounds"),
        ("£5 mns's end", "£5 millions's end"),
        ("£1/2 mns", "one half million pounds"),
        ("555-1234 mns", "555-1234 millions"),
    ];
    for (text, spoken) in pairs {
        assert_eq!(say(&engine, text), say(&engine, spoken), "{text}");
    }
    Ok(())
}

#[test]
fn a_range_before_a_plural_magnitude_is_a_count_only_at_the_end_of_a_sentence_or_line(
) -> Result<(), Box<dyn Error>> {
    let pairs = [
        (
            "1200-1500 thousands",
            "one thousand two hundred to one thousand five hundred thousands",
        ),
        (
            "1200-1500 billions:",
            "one thousand two hundred to one thousand five hundred billions",
        ),
        (
            "1200-1500 millions.",
            "one thousand two hundred to one thousand five hundred millions",
        ),
        (
            "From 1939-1945 millions died.",
            "from nineteen thirty nine to nineteen forty five millions died",
        ),
        (
            "In 1945 millions were displaced.",
            "in nineteen forty five millions were displaced",
        ),
    ];
    assert_eq!(differences(&pairs)?, "");
    Ok(())
}
