//! Written forms that the Kurmanji pack reads as words.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};

type Outcome = Result<(), Box<dyn Error>>;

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

#[test]
fn times_dates_and_ordinals_are_spelled_as_words() -> Outcome {
    same(&[
        ("10:30", "saet deh û nîv"),
        ("28.10.2026", "bîst û heştê Çirîyê du hezar û bîst û şeş"),
        ("27/10/2026", "27.10.2026"),
        ("3em", "sêyem"),
        ("3-emîn", "sêyemîn"),
    ])
}

#[test]
fn currency_units_and_titles_are_spelled_as_words() -> Outcome {
    same(&[
        ("€1,5", "yek û nîv euro"),
        ("1,5 €", "yek û nîv euro"),
        ("0,5 km", "nîv kîlometre"),
        ("Dr. Ali", "doktor Ali"),
    ])
}

#[test]
fn a_title_does_not_end_the_sentence() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    assert_eq!(say(&engine, "Dr. Ali hat").len(), 1);
    Ok(())
}

#[test]
fn capitals_before_a_unit_are_spelled() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let said = say(&engine, "AB 5 km").join(" ");
    assert_eq!(said.split_whitespace().next(), Some("ˌabˈe"), "{said}");
    Ok(())
}
