use std::error::Error;

use crate::{grouped_sounds, Amount, Digits, NumberSounds, Piece};

type Outcome = Result<(), Box<dyn Error>>;

fn named(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|at| format!("{prefix}{at}")).collect()
}

fn synthetic() -> NumberSounds {
    NumberSounds {
        units: named("n", 10),
        teens: named("t", 10),
        tens: named("d", 8),
        and: "+".to_owned(),
        hundred: "H".to_owned(),
        thousand: "K".to_owned(),
        million: "M".to_owned(),
        decimal_word: "dot".to_owned(),
        ..NumberSounds::default()
    }
}

fn amount(integer: &str, fraction: Option<&str>) -> Result<Amount, Box<dyn Error>> {
    let fraction = fraction.map(|digits| Digits::new(digits).ok_or("not digits"));
    Ok(Amount {
        negative: false,
        integer: Digits::new(integer).ok_or("not digits")?,
        fraction: fraction.transpose()?,
    })
}

fn shown(piece: Piece) -> String {
    match piece {
        Piece::Sounds(text) => text,
        Piece::Word(text) => format!("<{text}>"),
        Piece::Written(text) => format!("?{text}"),
        Piece::Fixed(text) => format!("={text}"),
    }
}

fn read(sounds: &NumberSounds, integer: &str) -> Result<String, Box<dyn Error>> {
    let pieces = grouped_sounds(sounds, &amount(integer, None)?);
    let texts: Vec<_> = pieces.into_iter().map(shown).collect();
    Ok(texts.join(" "))
}

fn assert_read(rows: &[(&str, &str)]) -> Outcome {
    let sounds = synthetic();
    for (integer, expected) in rows {
        assert_eq!(read(&sounds, integer)?, *expected, "{integer}");
    }
    Ok(())
}

#[test]
fn small_numbers_fuse_tens_units_and_multipliers() -> Outcome {
    assert_read(&[
        ("0", "n0"),
        ("15", "t5"),
        ("20", "d0"),
        ("99", "d7+n9"),
        ("100", "H"),
        ("200", "n2H"),
        ("123", "H+ d0+n3"),
    ])
}

#[test]
fn a_following_part_takes_and() -> Outcome {
    assert_read(&[
        ("1001", "K + n1"),
        ("1111", "K +H+ t1"),
        ("1200", "K +n2H"),
        ("2020000", "n2 M d0 K"),
        ("2000021", "n2 M + d0+n1"),
        ("101000", "H+ n1 K"),
    ])
}

#[test]
fn groups_take_their_magnitude_words() -> Outcome {
    assert_read(&[
        ("1000", "K"),
        ("1000000", "M"),
        ("1000000000", "K M"),
        ("1000000000000", "n1 M M"),
        ("20000000000", "d0 K M"),
        ("2000000000000", "n2 M M"),
    ])
}

#[test]
fn one_is_said_for_a_million_group_after_a_higher_group() -> Outcome {
    assert_read(&[("1001000000", "K n1 M"), ("1000001000000", "n1 M n1 M")])
}

#[test]
fn leading_zeros_are_read() -> Outcome {
    assert_read(&[
        ("00", "n0 n0"),
        ("007", "n0n0 n7"),
        ("050", "n0 d3"),
        ("000", "n0n0 n0"),
        ("0007", "n0n0n0n7"),
        ("0120", "n0n1n2n0"),
    ])
}

#[test]
fn over_fourteen_digits_are_read_in_groups_of_digits() -> Outcome {
    assert_read(&[
        ("10000000000000", "t0 M M"),
        ("100000000000000", "n1n0n0 n0n0n0 n0n0n0 n0n0n0 n0n0n0"),
        ("123456789012345", "n1n2n3 n4n5n6 n7n8n9 n0n1n2 n3n4n5"),
        ("1234567890123456", "n1 n2n3n4 n5n6n7 n8n9n0 n1n2n3 n4n5n6"),
    ])
}

#[test]
fn a_hundred_thousand_digits_are_read() -> Outcome {
    let sounds = synthetic();
    for digit in ["7", "0"] {
        let said = read(&sounds, &digit.repeat(100_000))?;
        assert_eq!(said.matches('n').count(), 100_000);
    }
    Ok(())
}

#[test]
fn the_decimal_word_is_a_word_and_digits_follow() -> Outcome {
    let pieces = grouped_sounds(&synthetic(), &amount("3", Some("104"))?);
    let texts: Vec<_> = pieces.into_iter().map(shown).collect();
    assert_eq!(texts, ["n3", "<dot>", "n1", "n0", "n4"]);
    Ok(())
}

fn stressed() -> NumberSounds {
    NumberSounds {
        and: "ja".to_owned(),
        teens: vec!["bˈa".to_owned(), "baˈta".to_owned()],
        vowels: vec!["a".to_owned()],
        ..synthetic()
    }
}

#[test]
fn a_lone_and_is_stressed_before_late_stress_above_four_digits() -> Outcome {
    let sounds = stressed();
    assert_eq!(read(&sounds, "10011")?, "bˈa K jˌa baˈta");
    assert_eq!(read(&sounds, "10010")?, "bˈa K ja bˈa");
    assert_eq!(read(&sounds, "1011")?, "K ja baˈta");
    Ok(())
}

#[test]
fn absent_sounds_give_no_pieces() -> Outcome {
    let sounds = NumberSounds::default();
    for integer in ["0", "007", "1234567", "1234567890123456"] {
        assert_eq!(read(&sounds, integer)?, "");
    }
    Ok(())
}
