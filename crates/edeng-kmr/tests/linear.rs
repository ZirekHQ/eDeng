//! Reading takes work in proportion to the input.

use std::error::Error;

use edeng::{Input, Note, NoteError, Phonemizer, ReadAs, Span};
use edeng_testkit::check_linear;

type Outcome = Result<(), Box<dyn Error>>;

const UNITS: [&str; 33] = [
    "1:",
    "1:1:1:",
    "12:30:",
    "1.1.",
    "1.1.1.",
    "11.11.1111.",
    "1-1-1-",
    "1/1/1/",
    "1111111111",
    "1em ",
    "1?a",
    "-",
    "1.000.000",
    "100.",
    "-1,5 ",
    "−",
    "?",
    "a",
    "a-",
    "aB",
    "bdt",
    "a?",
    "1",
    "1.000",
    ".",
    "'",
    "Ez dît. ",
    "BDT'a ",
    "a?.",
    ". \n",
    "a\u{200b}",
    "AB ",
    "… ",
];

/// Timed only: not every one of these reaches a counted step.
const UNCOUNTED: [&str; 4] = ["a, ", "٣ ", "( ", "a\u{200b} "];

/// How often the largest timed input repeats its unit.
const SIZE: usize = 16_000;

/// The Kurmanji engine with a caller word list.
fn listed() -> Result<Phonemizer, Box<dyn Error>> {
    let engine = edeng_kmr::phonemizer()?;
    let rows = "written\tsay\tnote\nAB\tYekîtiya Ewropayê\nez\t/ɛz/\n";
    let lexicon = engine.parse_lexicon(rows);
    let lexicon = lexicon.map_err(|errors| format!("{errors:?}"))?;
    Ok(engine.with_lexicon(lexicon)?)
}

fn note(at: usize) -> Note {
    match at % 6 {
        0 => Note::Emphasis,
        1 => Note::PhraseBreak,
        2 => Note::ReadAs(ReadAs::Letters),
        3 => Note::Respell("ez".into()),
        4 => Note::Phonemes("ɛz".into()),
        _ => Note::Phonemes("?".into()),
    }
}

/// One long line with a note on each of its `count` words.
fn noted(count: usize) -> Result<Input, NoteError> {
    let (word, unit) = ("dît", "dît ٣, ");
    let input = Input::text(unit.repeat(count));
    (0..count).try_fold(input, |input, at| {
        let start = at * unit.len();
        input.with_note(Span::new(start, start + word.len()), note(at))
    })
}

fn assert_linear(
    engine: &Phonemizer,
    name: &str,
    input: impl Fn(usize) -> Result<Input, NoteError>,
) -> Outcome {
    let small = engine.step_count(&input(10_000)?);
    let large = engine.step_count(&input(20_000)?);
    assert!(small >= 10_000, "{name}: {small}");
    assert!(large <= small * 2 + 64, "{name}: {small} {large}");
    Ok(())
}

#[test]
fn steps_grow_linearly() -> Outcome {
    let engines = [edeng_kmr::phonemizer()?, listed()?];
    for engine in &engines {
        for unit in UNITS {
            assert_linear(engine, unit, |n| Ok(Input::text(unit.repeat(n))))?;
        }
    }
    Ok(())
}

/// Groups of digits that turn out not to be grouped, seen only at the end.
#[test]
fn steps_grow_linearly_on_a_broken_grouped_number() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let broken = |n| Ok(Input::text("100.".repeat(n) + "5"));
    assert_linear(&engine, "100...5", broken)
}

#[test]
fn steps_grow_linearly_with_many_notes() -> Outcome {
    assert_linear(&listed()?, "notes", noted)
}

#[test]
fn a_step_count_repeats() -> Outcome {
    let engine = listed()?;
    let input = noted(100)?;
    assert_eq!(engine.step_count(&input), engine.step_count(&input));
    Ok(())
}

/// Times reading and tracing. `text` repeats its unit `size` times.
fn assert_linear_time(
    engine: &Phonemizer,
    name: &str,
    size: usize,
    text: impl Fn(usize) -> String,
) -> Outcome {
    let named = |error| format!("{name:?}: {error}");
    let input = |size| Input::text(text(size));
    check_linear(size, input, |input| engine.phonemize(input)).map_err(named)?;
    check_linear(size, &text, |text| engine.trace(text)).map_err(named)?;
    Ok(())
}

#[test]
fn long_input_is_read_in_linear_time() -> Outcome {
    let engine = listed()?;
    for (unit, size, sentences) in [("Ez dît. ", 8_000, 8_000), ("a", 16_000, 1)] {
        let out = engine.phonemize(&Input::text(unit.repeat(size)));
        assert_eq!(out.sentences.len(), sentences, "{unit:?}");
        assert_linear_time(&engine, unit, size, |size| unit.repeat(size))?;
    }
    let read = |input: &Result<Input, NoteError>| {
        let out = input.as_ref().map(|input| engine.phonemize(input));
        assert!(out.is_ok_and(|out| !out.ignored_notes.is_empty()));
    };
    check_linear(8_000, noted, read)?;
    Ok(())
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed in release builds only")]
fn every_shape_of_long_input_is_read_in_linear_time() -> Outcome {
    let engine = listed()?;
    for unit in UNITS.iter().chain(&UNCOUNTED) {
        assert_linear_time(&engine, unit, SIZE, |size| unit.repeat(size))?;
    }
    let split = |size| "b".repeat(size) + &"a".repeat(size);
    assert_linear_time(&engine, "b..a..", SIZE, split)
}
