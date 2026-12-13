//! Reading takes work in proportion to the input.

use std::error::Error;
use std::time::{Duration, Instant};

use edeng::{Input, Note, NoteError, Phonemizer, ReadAs, Span};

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

const REPEATS: usize = 300_000;

const LIMIT: Duration = Duration::from_secs(60);

/// The limit for one call on one long input.
const CALL_LIMIT: Duration = Duration::from_secs(30);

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

#[test]
fn long_input_is_read_in_time() -> Outcome {
    let engine = listed()?;
    let started = Instant::now();
    let many = engine.phonemize(&Input::text("Ez dît. ".repeat(20_000)));
    assert_eq!(many.sentences.len(), 20_000);
    let long = engine.phonemize(&Input::text("a".repeat(300_000)));
    assert_eq!(long.sentences.len(), 1);
    let notes = engine.phonemize(&noted(20_000)?);
    assert!(!notes.ignored_notes.is_empty());
    let taken = started.elapsed();
    assert!(taken < LIMIT, "{taken:?}");
    Ok(())
}

fn assert_in_time<T>(name: &str, work: impl FnOnce() -> T) {
    let started = Instant::now();
    let done = work();
    let taken = started.elapsed();
    drop(done);
    assert!(taken < CALL_LIMIT, "{name:?}: {taken:?}");
}

fn assert_read_in_time(engine: &Phonemizer, name: &str, text: String) {
    let input = Input::text(text.clone());
    assert_in_time(name, || engine.phonemize(&input));
    assert_in_time(name, || engine.trace(&text));
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed in release builds only")]
fn every_shape_of_long_input_is_read_in_time() -> Outcome {
    let engine = listed()?;
    for unit in UNITS.iter().chain(&UNCOUNTED) {
        assert_read_in_time(&engine, unit, unit.repeat(REPEATS));
    }
    let split = "b".repeat(REPEATS) + &"a".repeat(REPEATS);
    assert_read_in_time(&engine, "b..a..", split);
    Ok(())
}
