//! The nearest sound of a voice to a sound that the voice lacks.

use std::collections::{BTreeSet, HashMap};
use std::error::Error;
use std::fmt;
use std::sync::LazyLock;

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use wasm_bindgen::prelude::wasm_bindgen;

static ROWS: LazyLock<HashMap<&str, Row>> = LazyLock::new(|| {
    let table = include_str!("../data/sound-features.tsv");
    let lines = table.lines().filter(|line| !line.starts_with('#'));
    lines.filter_map(Row::parse).collect()
});

struct Row {
    class: &'static str,
    features: [&'static str; 4],
}

impl Row {
    fn parse(line: &'static str) -> Option<(&'static str, Self)> {
        let mut fields = line.split('\t');
        let (symbol, class) = (fields.next()?, fields.next()?);
        let mut feature = || fields.next();
        let features = [feature()?, feature()?, feature()?, feature()?];
        Some((symbol, Self { class, features }))
    }

    /// The number of features that differ, or `None` for another class.
    fn distance(&self, other: &Self) -> Option<usize> {
        let pairs = self.features.iter().zip(&other.features);
        let differing = pairs.filter(|(own, others)| own != others);
        (self.class == other.class).then(|| differing.count())
    }
}

/// The row of `symbol`, which may be composed or decomposed.
fn row(symbol: &str) -> Option<&'static Row> {
    let composed: String = symbol.nfc().collect();
    ROWS.get(composed.as_str())
}

/// A symbol that has no nearest sound:it has no row in the sound table, or the
/// sound set has no sound of its class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownSound(pub String);

impl fmt::Display for UnknownSound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no nearest sound for `{}`", self.0)
    }
}

impl Error for UnknownSound {}

/// The phonemes of a text in the sounds of a voice.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mapped {
    /// The phonemes, each in the sound set.
    pub phonemes: Vec<String>,
    /// Each replaced symbol with the sound that plays for it, once, in the
    /// order of first use.
    pub approximate: Vec<(String, String)>,
}

impl Mapped {
    fn add(&mut self, phoneme: &str, sound: String) {
        let listed = self.approximate.iter().any(|(from, _)| from == phoneme);
        if sound != phoneme && !listed {
            let pair = (phoneme.to_string(), sound.clone());
            self.approximate.push(pair);
        }
        self.phonemes.push(sound);
    }
}

/// Up to `count` sounds of `sound_set`, nearest to `symbol` first.
///
/// `symbol` comes first when the set holds it. Each other sound has a row in
/// the sound table and the class of `symbol`. They are ordered by the number of
/// features that differ, then by code points. The order of `sound_set` does not
/// matter. The result is empty when the set has no sound of that class.
///
/// Fails when `symbol` has no row and is not in the set.
pub fn nearest(
    symbol: &str,
    sound_set: &[&str],
    count: usize,
) -> Result<Vec<String>, UnknownSound> {
    let own = sound_set.contains(&symbol).then_some(symbol);
    let others = match row(symbol) {
        Some(row) => ranked(row, symbol, sound_set),
        None if own.is_some() => Vec::new(),
        None => return Err(UnknownSound(symbol.to_string())),
    };
    let sounds = own.into_iter().chain(others).take(count);
    Ok(sounds.map(str::to_string).collect())
}

/// The sounds of `sound_set` other than `symbol` in the class of `row`, nearest
/// first.
///
/// `own` is the row of `symbol`.
fn ranked<'a>(own: &Row, symbol: &str, sound_set: &[&'a str]) -> Vec<&'a str> {
    let others = sound_set.iter().filter(|other| **other != symbol);
    let scored = others.filter_map(|&other| Some((own.distance(row(other)?)?, other)));
    let ordered: BTreeSet<(usize, &str)> = scored.collect();
    ordered.into_iter().map(|(_, other)| other).collect()
}

/// `phonemes` with each sound that `sound_set` lacks replaced by its
/// [`nearest`] one.
///
/// Fails on the first phoneme that has no sound to play.
pub fn map_to(phonemes: &[&str], sound_set: &[&str]) -> Result<Mapped, UnknownSound> {
    let mut mapped = Mapped::default();
    for &phoneme in phonemes {
        let sound = nearest(phoneme, sound_set, 1)?.pop();
        let sound = sound.ok_or_else(|| UnknownSound(phoneme.to_string()))?;
        mapped.add(phoneme, sound);
    }
    Ok(mapped)
}

/// [`nearest`] for JavaScript: `sound_set` and the result are JSON arrays of
/// strings, and the error is thrown as a string.
#[wasm_bindgen(js_name = nearest)]
pub fn nearest_json(symbol: &str, sound_set: &str, count: usize) -> Result<String, String> {
    let set = strings(sound_set)?;
    let sounds = nearest(symbol, &borrowed(&set), count).map_err(|error| error.to_string())?;
    Ok(Value::from(sounds).to_string())
}

/// [`map_to`] for JavaScript: the arguments are JSON arrays of strings, and the
/// result is a JSON object with the keys `phonemes`, an array of strings, and
/// `approximate`, an array of `[symbol, sound]` pairs. The error is thrown as a
/// string.
#[wasm_bindgen(js_name = map_to)]
pub fn map_to_json(phonemes: &str, sound_set: &str) -> Result<String, String> {
    let (phonemes, set) = (strings(phonemes)?, strings(sound_set)?);
    let mapped = map_to(&borrowed(&phonemes), &borrowed(&set));
    Ok(object(mapped.map_err(|error| error.to_string())?))
}

fn object(mapped: Mapped) -> String {
    let pairs = mapped.approximate.into_iter();
    let pairs: Vec<_> = pairs.map(|(from, to)| vec![from, to]).collect();
    let phonemes = Value::from(mapped.phonemes);
    let approximate = Value::from(pairs);
    format!(r#"{{"phonemes":{phonemes},"approximate":{approximate}}}"#)
}

fn strings(json: &str) -> Result<Vec<String>, String> {
    let parsed = serde_json::from_str(json);
    parsed.map_err(|error| format!("not a JSON array of strings: {error}"))
}

fn borrowed(strings: &[String]) -> Vec<&str> {
    strings.iter().map(String::as_str).collect()
}
