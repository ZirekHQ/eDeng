//! The rule trace of the Kurmanji pack.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence, TraceStep};
use edeng_kmr::phonemizer as kmr;

const PACK: &str = include_str!("../pack/language.toml");
const WORDS: [&str; 10] = [
    "gîha",
    "Kurdistanê",
    "pirr",
    "xweş",
    "ser-rast",
    "xew\u{ad}a",
    "'digê'",
    "pakê'",
    "ser rast",
    "ser.rast",
];

#[test]
fn a_capital_dotted_i_is_not_an_unread_mark() -> Result<(), Box<dyn Error>> {
    let engine = kmr()?;
    for text in ["\u{130}ro", "I\u{307}ro"] {
        assert_eq!(engine.unread_letter(text), None, "{text:?}");
    }
    Ok(())
}

#[test]
fn trace_names_the_rule_that_fired() -> Result<(), Box<dyn Error>> {
    let steps = kmr()?.trace("gîha");
    let first = steps.first().ok_or("no step")?;
    assert_eq!(
        (&*first.pass, &*first.input, &*first.output),
        ("letters", "g", "ɟ")
    );
    assert_eq!(first.file, "language.toml");
    let line = PACK.lines().nth(first.line - 1);
    assert!(line.is_some_and(|l| l.starts_with("[[pass.rule]]")));
    Ok(())
}

#[test]
fn no_rule_reads_across_two_words() -> Result<(), Box<dyn Error>> {
    let engine = kmr()?;
    for text in ["ser rast", "ser.rast"] {
        let steps = engine.trace(text);
        assert!(!steps.is_empty(), "{text}");
        assert!(steps.iter().all(|step| step.input != "rr"), "{text}");
    }
    Ok(())
}

fn replayed(engine: &Phonemizer, word: &str) -> String {
    let steps = engine.trace(word).into_iter();
    steps.map(|step: TraceStep| step.output).collect()
}

fn spoken(engine: &Phonemizer, word: &str) -> String {
    let out = engine.phonemize(&Input::text(word));
    let text: String = out.sentences.iter().map(Sentence::text).collect();
    text.chars().filter(|c| !"ˈˌ. ".contains(*c)).collect()
}

#[test]
fn replaying_a_trace_agrees_with_phonemize() -> Result<(), Box<dyn Error>> {
    let engine = kmr()?;
    for word in WORDS {
        let replay = replayed(&engine, word);
        assert!(!replay.is_empty(), "{word}");
        assert_eq!(replay, spoken(&engine, word), "{word}");
    }
    Ok(())
}
