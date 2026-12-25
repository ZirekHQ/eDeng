//! Number words of the Kurmanji pack, ported from the old crate.

use std::error::Error;

use edeng::{Input, LoadError, Phonemizer, Sentence};

type Outcome = Result<(), Box<dyn Error>>;

const NUMBERS: &str = include_str!("golden_numbers.tsv");
const PARITY_NUMBERS: &str = include_str!("parity_numbers.tsv");

/// The golden rows are recorded without the full stop that ends a sentence.
fn bare(said: &str) -> &str {
    said.strip_suffix('.').unwrap_or(said)
}

fn mismatches(rows: &str, end: fn(&str) -> &str) -> Result<Vec<String>, LoadError> {
    let engine = edeng_kmr::phonemizer()?;
    let rows = rows.lines().filter_map(|line| line.split_once('\t'));
    let differs = rows.filter_map(|(text, want)| {
        let got = say(&engine, text).join("|");
        (text != "input" && end(&got) != want).then(|| format!("{text}: got {got} want {want}"))
    });
    Ok(differs.collect())
}

fn assert_every_line_is_a_row(table: &str) {
    let rows = table.lines().filter_map(|line| line.split_once('\t'));
    let parsed = rows.filter(|(text, _)| *text != "input").count();
    let data = table.lines().filter(|line| !line.starts_with("input\t"));
    assert!(parsed > 0);
    assert_eq!(parsed, data.count());
}

#[test]
fn numbers_match_exactly() -> Outcome {
    for table in [NUMBERS, PARITY_NUMBERS] {
        assert_every_line_is_a_row(table);
    }
    assert_eq!(mismatches(NUMBERS, bare)?, Vec::<String>::new());
    assert_eq!(
        mismatches(PARITY_NUMBERS, |said| said)?,
        Vec::<String>::new()
    );
    Ok(())
}

#[test]
fn foreign_digits_and_huge_runs_are_safe() -> Result<(), LoadError> {
    let engine = edeng_kmr::phonemizer()?;
    let out = engine.phonemize(&Input::text("٣ ²"));
    assert_eq!(out.skipped.len(), 2);
    assert!(!say(&engine, &"7".repeat(100_000)).is_empty());
    Ok(())
}

fn reads(rows: &[(&str, &str)]) -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    for (text, want) in rows {
        assert_eq!(bare(&say(&engine, text).join("|")), *want, "{text}");
    }
    Ok(())
}

#[test]
fn small_numbers_use_the_unit_and_teen_words() -> Outcome {
    reads(&[("0", "sˈɪfr"), ("19", "nozdˈɛh")])
}

#[test]
fn tens_and_units_fuse_with_and() -> Outcome {
    reads(&[("21", "bˈɪstujˈɛk"), ("99", "nˈodunˈɛh")])
}

#[test]
fn hundreds_follow_the_oracle() -> Outcome {
    reads(&[
        ("100", "sˈɛd"),
        ("101", "sˈɛdu jˈɛk"),
        ("200", "dˈʊsˈɛd"),
        ("123", "sˈɛdu bˈɪstusˈe"),
    ])
}

#[test]
fn thousands_and_millions_follow_the_oracle() -> Outcome {
    reads(&[
        ("1000", "hɛzˈar"),
        ("2024", "dˈʊ hɛzˈar u bˈɪstudʒˈar"),
        ("12345", "danzdˈɛ hɛzˈar usˈesˈɛdu tʃˈɪlupˈendʒ"),
        ("2500000", "dˈʊ mɪljˈon upˈendʒsˈɛd hɛzˈar"),
        ("1000001", "mɪljˈon u jˈɛk"),
    ])
}

#[test]
fn leading_zeros_are_spoken() -> Outcome {
    reads(&[
        ("00", "sˈɪfr sˈɪfr"),
        ("007", "sˈɪfrsˈɪfr hˈɛft"),
        ("0007", "sˈɪfrsˈɪfrsˈɪfrhˈɛft"),
    ])
}

#[test]
fn decimals_speak_fraction_digits_one_by_one() -> Outcome {
    reads(&[("3,14", "sˈe behnˈok jˈɛk dʒˈar")])
}

fn say(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

fn same(pairs: &[(&str, &str)]) -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    for (text, like) in pairs {
        assert_eq!(say(&engine, text), say(&engine, like), "{text}");
    }
    Ok(())
}

fn lacks(texts: &[&str], sound: &str) -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    for text in texts {
        let said = say(&engine, text).join(" ");
        assert!(!said.contains(sound), "{text}: {said}");
    }
    Ok(())
}

#[test]
fn an_s_after_a_number_and_an_apostrophe_is_a_letter() -> Outcome {
    same(&[("5's", "5 s"), ("5’s", "5 s")])
}

#[test]
fn a_unicode_hyphen_joins_a_date_as_a_hyphen_does() -> Outcome {
    same(&[
        ("2026\u{2010}10\u{2010}28", "2026-10-28"),
        ("2026\u{2011}10\u{2011}28", "2026-10-28"),
    ])
}

#[test]
fn spells_small_numbers() -> Outcome {
    same(&[
        ("0em", "sifirem"),
        ("4,5", "çar û nîv"),
        ("19,5", "nozdeh û nîv"),
        ("28,5", "bîst û heşt û nîv"),
        ("80,5", "heştê û nîv"),
    ])
}

#[test]
fn spells_hundreds_thousands_and_millions() -> Outcome {
    same(&[
        ("100,5", "sed û nîv"),
        ("101,5", "sed û yek û nîv"),
        ("200,5", "du sed û nîv"),
        ("1000,5", "hezar û nîv"),
        ("2026,5", "du hezar û bîst û şeş û nîv"),
        ("1000001,5", "milyon û yek û nîv"),
        ("2500000,5", "du milyon û pênc sed hezar û nîv"),
    ])
}

#[test]
fn refuses_numbers_beyond_the_spelled_range() -> Outcome {
    lacks(&["1000000000,5"], "nˈiv")
}

#[test]
fn ordinals_add_em_or_yem_to_the_last_word() -> Outcome {
    same(&[
        ("1em", "yekem"),
        ("2em", "duyem"),
        ("3em", "sêyem"),
        ("4em", "çarem"),
        ("12em", "diwanzdeyem"),
        ("20em", "bîstem"),
        ("21em", "bîst û yekem"),
        ("100em", "sedem"),
        ("3emîn", "sêyemîn"),
        ("3em-baz", "sêyem baz"),
        ("3em'baz", "sêyem baz"),
        ("3em’baz", "sêyem baz"),
        ("3em?baz", "sêyem baz"),
    ])
}

#[test]
fn whole_hours_use_the_twelve_hour_clock() -> Outcome {
    same(&[
        ("1:00", "saet yek"),
        ("13:00", "saet yek"),
        ("0:00", "saet diwanzde"),
    ])
}

#[test]
fn quarters_and_halves_use_their_words() -> Outcome {
    same(&[
        ("3:15", "saet sê û çaryek"),
        ("9:30", "saet neh û nîv"),
        ("12:45", "saet yek kêm çaryek"),
        ("23:45", "saet diwanzde kêm çaryek"),
    ])
}

#[test]
fn other_minutes_are_added_to_the_hour() -> Outcome {
    same(&[
        ("10:10", "saet deh û deh deqîqe"),
        ("4:40", "saet çar û çil deqîqe"),
        ("8:41", "saet heşt û çil û yek deqîqe"),
    ])
}

#[test]
fn seconds_follow_the_hour_and_minutes() -> Outcome {
    same(&[
        ("12:10:15", "saet diwanzde û deh deqîqe û panzde saniye"),
        ("9:00:05", "saet neh û pênc saniye"),
        ("9:30:00", "saet neh û nîv"),
        ("12:15:30", "saet diwanzde û panzde deqîqe û sî saniye"),
        ("12:45:30", "saet diwanzde û çil û pênc deqîqe û sî saniye"),
    ])
}

#[test]
fn dates_put_ezafe_on_the_day_and_the_month() -> Outcome {
    same(&[
        ("28.10.2026", "bîst û heştê Çirîyê du hezar û bîst û şeş"),
        ("2.3.2026", "duyê Adarê du hezar û bîst û şeş"),
    ])
}

#[test]
fn halves_and_quarters_read_as_u_niv_and_u_caryek() -> Outcome {
    same(&[
        ("3,5", "sê û nîv"),
        ("21,50", "bîst û yek û nîv"),
        ("0,5", "nîv"),
        ("2,25", "du û çaryek"),
        ("0,25", "çaryek"),
    ])
}

#[test]
fn other_fractions_are_not_halves_or_quarters() -> Outcome {
    lacks(&["3,55", "3,05", "007,5"], "nˈiv")?;
    lacks(&["3,55", "3,05"], "tʃarjˈɛk")
}

#[test]
fn invalid_months_have_no_date_words() -> Outcome {
    same(&[("1.13.2026", "1,13 2026"), ("1.0.2026", "1,0 2026")])
}

#[test]
fn money_and_units_read_the_number_as_sounds() -> Outcome {
    reads(&[
        ("€5", "pˈendʒ ˌɛʊɾˈo"),
        ("5 €", "pˈendʒ ˌɛʊɾˈo"),
        ("5 km", "pˈendʒ cˌilomɛtrˈɛ"),
        ("1,5 km", "jˈɛk cˌilomɛtrˈɛ u nˈiv"),
        ("€1000000000,5", "hɛzˈar mɪljˈon behnˈok pˈendʒ ˌɛʊɾˈo"),
    ])
}

#[test]
fn one_is_said_for_a_million_group_after_a_higher_group() -> Outcome {
    reads(&[("1001000000", "hɛzˈar jˈɛk mɪljˈon")])
}

#[test]
fn fractions_that_are_not_read_in_words_are_read_digit_by_digit() -> Outcome {
    reads(&[
        ("1000000000,5", "hɛzˈar mɪljˈon behnˈok pˈendʒ"),
        ("007,5", "sˈɪfrsˈɪfr hˈɛft behnˈok pˈendʒ"),
        ("3,55", "sˈe behnˈok pˈendʒ pˈendʒ"),
    ])
}

#[test]
fn over_fourteen_digits_are_read_in_groups_of_three() -> Outcome {
    reads(&[
        (
            "1234567890123456",
            "jˈɛk dˈʊsˈedʒˈar pˈendʒʃˈɛʃhˈɛft hˈɛjʃtnˈɛhsˈɪfr jˈɛkdˈʊsˈe dʒˈarpˈendʒʃˈɛʃ",
        ),
        (
            "0123456789012345",
            "sˈɪfr jˈɛkdˈʊsˈe dʒˈarpˈendʒʃˈɛʃ hˈɛfthˈɛjʃtnˈɛh sˈɪfrjˈɛkdˈʊ sˈedʒˈarpˈendʒ",
        ),
    ])
}
