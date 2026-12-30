//! Checks a draft eDeng language pack and reads text in a browser, and finds
//! the [`nearest`](nearest()) sound of a voice to a sound that the voice lacks.
//!
//! The pack is the text of its `language.toml`. A pack that declares data files
//! does not load.

#![forbid(unsafe_code)]

mod nearest;

use std::fmt::Write;

use edeng::{Input, LoadError, Pack, Phoneme, Phonemizer, Stress, Word};
use wasm_bindgen::prelude::wasm_bindgen;

pub use nearest::{map_to, map_to_json, nearest, nearest_json, Mapped, UnknownSound};

/// Why a draft pack does not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The `match` value of the rule at fault, if one rule is at fault.
    pub rule: Option<String>,
    /// The whole `file:line: message` text of the fault.
    pub message: String,
}

impl From<LoadError> for Problem {
    fn from(error: LoadError) -> Self {
        Self {
            message: error.to_string(),
            rule: error.rule,
        }
    }
}

/// The problems of a draft pack. Loading stops at the first one, so there is at
/// most one.
///
/// It does not run the examples of the pack, so an empty result does not mean
/// that the examples are right.
pub fn check(pack_toml: &str) -> Vec<Problem> {
    load(pack_toml)
        .err()
        .map(Problem::from)
        .into_iter()
        .collect()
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

/// [`check`] for JavaScript: a JSON array of objects with the keys `rule`,
/// a string or `null`, and `message`.
#[wasm_bindgen(js_name = check)]
pub fn check_json(pack_toml: &str) -> String {
    let problems: Vec<String> = check(pack_toml).iter().map(object).collect();
    format!("[{}]", problems.join(","))
}

/// [`phonemize`] for JavaScript, which gets the error as an exception.
#[wasm_bindgen(js_name = phonemize)]
pub fn phonemize_js(pack_toml: &str, text: &str) -> Result<String, String> {
    phonemize(pack_toml, text)
}

fn load(pack_toml: &str) -> Result<Phonemizer, LoadError> {
    let files = [("language.toml", pack_toml.as_bytes())];
    Phonemizer::from_pack(&Pack::new(&files))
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
    let rule = problem.rule.as_deref().map(string);
    let rule = rule.unwrap_or_else(|| "null".to_string());
    let message = string(&problem.message);
    format!(r#"{{"rule":{rule},"message":{message}}}"#)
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
