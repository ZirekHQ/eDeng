//! Stress placement by the Kurmanji pack.

use std::collections::HashMap;
use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};
use edeng_testkit::check_linear;

const PARITY: &str = include_str!("parity_words.tsv");

/// Rows of `parity_words.tsv` skipped on purpose; `differences.md` explains them.
const SKIPPED: &[&str] = &["ba\u{ad}ran", "ba\u{200c}ran"];

type Outcome = Result<(), Box<dyn Error>>;

fn say(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

fn check(cases: &[(&str, &str)]) -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    for (text, want) in cases {
        assert_eq!(say(&engine, text), [*want], "{text}");
    }
    Ok(())
}

#[test]
fn each_stress_branch() -> Outcome {
    check(&[
        ("ziman", "zɪmˈan."),
        ("zimanan", "zˌɪmanˈan."),
        ("yê", "je."),
        ("nebû", "nˈɛbu."),
        ("Ez, bi nivîsa", "ˈɛz,bɪ nɪvˈisa."),
        ("Ez bi nivîsa", "ɛz bɪ nɪvˈisa."),
    ])
}

#[test]
fn consonant_words_are_spelled_by_letter_name() -> Outcome {
    check(&[("bsk", "bˌesˌekˈa."), ("p", "pʰ."), ("xyz", "xjz.")])
}

#[test]
fn long_letter_runs_are_spelled_in_groups_of_three() -> Outcome {
    check(&[
        ("bdtvw", "bˌedˌɛtˈɛvˌewˈe."),
        ("bdtvwz", "bˌedˌɛtˈɛvˌewˌezˈe."),
        ("bdtvwzx", "bˌedˌɛtˈɛvˌewˌezˌexˈe."),
    ])
}

#[test]
fn a_spelled_prefix_before_an_apostrophe_leaves_the_rest_to_the_rules() -> Outcome {
    check(&[("tv'ya", "tˌɛvˈejˈa."), ("Qur’anê", "qʊrˈane.")])
}

#[test]
fn unread_text_ends_a_clause_only_behind_a_break() -> Outcome {
    check(&[("ez سلاو", "ɛz."), ("ez, سلاو", "ˈɛz,")])
}

#[test]
fn a_hyphen_or_camel_word_is_never_clause_final() -> Outcome {
    check(&[("ez-ez", "ɛzɛz."), ("ezEz", "ɛz ɛz.")])
}

fn parity_rows() -> impl Iterator<Item = (&'static str, &'static str)> {
    PARITY.lines().skip(1).filter_map(|l| l.split_once('\t'))
}

#[test]
fn every_skipped_row_exists_and_still_differs() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let rows: HashMap<_, _> = parity_rows().collect();
    let stale = SKIPPED.iter().filter(|input| {
        let want = rows.get(*input);
        want.is_none_or(|want| say(&engine, input).join(" ") == *want)
    });
    assert_eq!(stale.collect::<Vec<_>>(), Vec::<&&str>::new());
    Ok(())
}

#[test]
fn parity_words_match() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    assert!(parity_rows().next().is_some());
    assert_eq!(parity_rows().count(), PARITY.lines().skip(1).count());
    let differs = parity_rows()
        .filter(|(input, _)| !SKIPPED.contains(input))
        .filter_map(|(input, want)| {
            let got = say(&engine, input).join(" ");
            (got != want).then(|| format!("{input}: got {got} want {want}"))
        });
    assert_eq!(differs.collect::<Vec<_>>(), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_very_long_word_is_stressed_in_linear_time() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    for unit in ["a", "nan"] {
        check_linear(
            16_000,
            |size| unit.repeat(size),
            |text| assert_eq!(say(&engine, text).len(), 1),
        )
        .map_err(|error| format!("{unit:?}: {error}"))?;
    }
    Ok(())
}
