//! Checks a draft eDeng language pack and reads text in a browser, and finds
//! the [`nearest`](nearest()) sound of a voice to a sound that the voice lacks.
//!
//! The pack is the text of its `language.toml`. A pack that declares data files
//! does not load.

#![forbid(unsafe_code)]

mod nearest;

use std::fmt::Write;

use edeng::{Input, LoadError, Pack, Phoneme, Phonemizer, Stress, Word};
use edeng_testkit::{run_examples, Failure};
use wasm_bindgen::prelude::wasm_bindgen;

pub use nearest::{map_to, map_to_json, nearest, nearest_json, Mapped, UnknownSound};

/// Why a draft pack does not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The `match` value of the rule at fault, if one rule is at fault.
    pub rule: Option<String>,
    /// The symbol of the inventory at fault, if one symbol is at fault.
    pub sound: Option<String>,
    /// The whole `file:line: message` text of the fault.
    pub message: String,
}

impl From<LoadError> for Problem {
    fn from(error: LoadError) -> Self {
        Self {
            message: error.to_string(),
            rule: error.rule,
            sound: error.sound,
        }
    }
}

/// One example of a draft pack that does not pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleFailure {
    /// The `match` value of the rule under test, if it has one.
    pub rule: Option<String>,
    /// The written example.
    pub word: String,
    /// The sounds that the example promises.
    pub expected: String,
    /// The sounds that the pack gave.
    pub got: String,
    /// Whether the rule, suffix or repair under test fired. It is `true` for
    /// an `[[example]]`, which tests none.
    pub fired: bool,
}

impl From<Failure> for ExampleFailure {
    fn from(failure: Failure) -> Self {
        Self {
            rule: failure.rule,
            word: failure.word,
            expected: failure.expected,
            got: failure.got,
            fired: failure.fired,
        }
    }
}

/// The examples of a draft pack that do not pass, as `cargo xtask check` runs
/// them.
///
/// Fails when the pack does not load.
pub fn check_examples(pack_toml: &str) -> Result<Vec<ExampleFailure>, String> {
    let files = files(pack_toml);
    let report = run_examples(&Pack::new(&files)).map_err(|error| error.to_string())?;
    let failures = report.failures.into_iter();
    Ok(failures.map(ExampleFailure::from).collect())
}

/// The problems of a draft pack, as [`Phonemizer::check_pack`] finds them: at
/// most 100, first the one that stops loading and the rest by line.
///
/// It does not run the examples of the pack, so an empty result does not mean
/// that the examples are right. [`check_examples`] runs them.
pub fn check(pack_toml: &str) -> Vec<Problem> {
    let files = files(pack_toml);
    let faults = Phonemizer::check_pack(&Pack::new(&files));
    faults.into_iter().map(Problem::from).collect()
}

/// Reads `text` with a draft pack. One space separates the sounds of a word,
/// and ` | ` separates the words. A word without sounds is left out.
///
/// Fails when the pack does not load or cannot read a part of `text`.
pub fn phonemize(pack_toml: &str, text: &str) -> Result<String, String> {
    let engine = load(pack_toml).map_err(|error| error.to_string())?;
    if let Some(letter) = engine.unread_letter(text) {
        return Err(format!("the pack has no rule that reads `{letter}`"));
    }
    let read = engine.phonemize(&Input::text(text));
    if let Some(span) = read.skipped.first() {
        let unread = text.get(span.start..span.end).unwrap_or(text);
        return Err(format!("the pack cannot read `{unread}`"));
    }
    let clauses = read.sentences.iter().flat_map(|sentence| &sentence.clauses);
    let words = clauses.flat_map(|clause| &clause.words).map(sounds);
    let words = words.filter(|word| !word.is_empty());
    Ok(words.collect::<Vec<_>>().join(" | "))
}

/// [`check`] for JavaScript: a JSON array of objects with the keys `rule`, a
/// string or `null`, and `message`, and the key `sound`, a string, when one
/// sound is at fault.
#[wasm_bindgen(js_name = check)]
pub fn check_json(pack_toml: &str) -> String {
    let problems: Vec<String> = check(pack_toml).iter().map(object).collect();
    format!("[{}]", problems.join(","))
}

/// [`check_examples`] for JavaScript: a JSON array of objects with the keys
/// `rule`, a string or `null`, `word`, `expected`, `got`, strings, and `fired`,
/// a boolean. The error is thrown as a string.
#[wasm_bindgen(js_name = check_examples)]
pub fn check_examples_js(pack_toml: &str) -> Result<String, String> {
    let failures = check_examples(pack_toml)?;
    let failures: Vec<String> = failures.iter().map(failure_object).collect();
    Ok(format!("[{}]", failures.join(",")))
}

/// [`phonemize`] for JavaScript, which gets the error as an exception.
#[wasm_bindgen(js_name = phonemize)]
pub fn phonemize_js(pack_toml: &str, text: &str) -> Result<String, String> {
    phonemize(pack_toml, text)
}

fn load(pack_toml: &str) -> Result<Phonemizer, LoadError> {
    Phonemizer::from_pack(&Pack::new(&files(pack_toml)))
}

fn files(pack_toml: &str) -> [(&str, &[u8]); 1] {
    [("language.toml", pack_toml.as_bytes())]
}

fn sounds(word: &Word) -> String {
    let phonemes = word.parts.iter().flat_map(|part| &part.phonemes);
    phonemes.map(sound).collect::<Vec<_>>().join(" ")
}

fn sound(phoneme: &Phoneme) -> String {
    let mark = phoneme.stress.map(Stress::mark).into_iter();
    mark.chain(phoneme.symbol.chars()).collect()
}

fn object(problem: &Problem) -> String {
    let rule = nullable(problem.rule.as_deref());
    let sound = problem.sound.as_deref();
    let sound = sound.map(|symbol| format!(r#""sound":{},"#, string(symbol)));
    let sound = sound.unwrap_or_default();
    let message = string(&problem.message);
    format!(r#"{{"rule":{rule},{sound}"message":{message}}}"#)
}

fn failure_object(failure: &ExampleFailure) -> String {
    let rule = nullable(failure.rule.as_deref());
    let [word, expected, got] = [&failure.word, &failure.expected, &failure.got].map(|s| string(s));
    let fired = failure.fired;
    format!(r#"{{"rule":{rule},"word":{word},"expected":{expected},"got":{got},"fired":{fired}}}"#)
}

/// `text` as a JSON string, or `null`.
fn nullable(text: Option<&str>) -> String {
    text.map_or_else(|| "null".to_string(), string)
}

/// `text` as a JSON string.
fn string(text: &str) -> String {
    let mut json = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => json.extend(['\\', c]),
            // Writing to a `String` cannot fail.
            '\0'..='\u{1f}' => drop(write!(json, "\\u{:04x}", u32::from(c))),
            _ => json.push(c),
        }
    }
    json.push('"');
    json
}
