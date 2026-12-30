//! The nearest sound of a voice to a sound that the voice lacks.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::fmt;
use std::sync::LazyLock;

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use wasm_bindgen::prelude::wasm_bindgen;

static ROWS: LazyLock<HashMap<String, Row>> = LazyLock::new(|| {
    let table = include_str!("../data/sound-features.tsv");
    let lines = table.lines().filter(|line| !line.starts_with('#'));
    let rows = lines.filter_map(Row::parse);
    rows.map(|(symbol, row)| (key(symbol), row)).collect()
});

/// Places of articulation from the lips to the glottis. Names on one line share
/// a position.
const PLACES: &[&str] = &[
    "bilabial",
    "labiodental",
    "dental",
    "alveolar",
    "postalveolar",
    "retroflex",
    "alveolo-palatal",
    "palatal labial-palatal",
    "velar labial-velar postalveolar-velar",
    "uvular",
    "pharyngeal",
    "epiglottal",
    "glottal",
];

/// Manners of articulation, in the order in which the gap counts steps.
const MANNERS: &[&str] = &[
    "nasal",
    "click",
    "implosive",
    "plosive",
    "affricate",
    "lateral-affricate",
    "lateral-fricative",
    "fricative",
    "lateral-approximant",
    "approximant",
    "lateral-tap",
    "tap",
    "trill",
];

const HEIGHTS: &[&str] = &[
    "close",
    "near-close",
    "close-mid",
    "mid",
    "open-mid",
    "near-open",
    "open",
];

const BACKNESSES: &[&str] = &["front", "central", "back"];

struct Row {
    class: &'static str,
    features: [&'static str; 4],
    /// Where the first two features stand in the order of their names.
    position: [usize; 2],
}

impl Row {
    fn parse(line: &'static str) -> Option<(&'static str, Self)> {
        let mut fields = line.split('\t');
        let (symbol, class) = (fields.next()?, fields.next()?);
        let mut feature = || fields.next();
        let features = [feature()?, feature()?, feature()?, feature()?];
        let position = position(class, features)?;
        let row = Self {
            class,
            features,
            position,
        };
        Some((symbol, row))
    }

    /// The steps between the articulations of two sounds of one class.
    fn gap(&self, other: &Self) -> usize {
        let pairs = self.position.iter().zip(&other.position);
        pairs.map(|(own, others)| own.abs_diff(*others)).sum()
    }

    /// The number of features that differ, or `None` for another class.
    fn distance(&self, other: &Self) -> Option<usize> {
        let pairs = self.features.iter().zip(&other.features);
        let differing = pairs.filter(|(own, others)| own != others);
        (self.class == other.class).then(|| differing.count())
    }
}

fn position(class: &str, [first, second, ..]: [&str; 4]) -> Option<[usize; 2]> {
    let (firsts, seconds) = match class {
        "consonant" => (PLACES, MANNERS),
        "vowel" => (HEIGHTS, BACKNESSES),
        _ => return None,
    };
    let step = |order: &[&str], name| {
        let holds = |names: &&str| names.split(' ').any(|held| held == name);
        order.iter().position(holds)
    };
    Some([step(firsts, first)?, step(seconds, second)?])
}

/// What two spellings of one sound share: NFC, with the letter `g` read as `ɡ`.
fn key(symbol: &str) -> String {
    let letters = symbol.nfd().map(|c| if c == 'g' { 'ɡ' } else { c });
    letters.nfc().collect()
}

/// `key` without one final `ː`.
fn short(key: &str) -> &str {
    key.strip_suffix('ː').unwrap_or(key)
}

/// The row of `key`, or of the consonant that `key` lengthens by one `ː`.
fn row(key: &str) -> Option<&'static Row> {
    ROWS.get(key).or_else(|| {
        let short = ROWS.get(key.strip_suffix('ː')?)?;
        (short.class == "consonant").then_some(short)
    })
}

/// Each sound of `sound_set` by its [`key`], in its spelling with the lowest
/// code points.
fn spellings<'a>(sound_set: &[&'a str]) -> BTreeMap<String, &'a str> {
    let mut sounds = BTreeMap::new();
    for &sound in sound_set {
        let kept = sounds.entry(key(sound)).or_insert(sound);
        *kept = sound.min(*kept);
    }
    sounds
}

/// The spelling in `sounds` of `c`, or else of each character of its
/// decomposed form.
fn spelled<'a>(c: char, sounds: &BTreeMap<String, &'a str>) -> Option<Vec<&'a str>> {
    let held = |c: char| sounds.get(&key(&c.to_string())).copied();
    let whole = held(c).map(|sound| vec![sound]);
    whole.or_else(|| std::iter::once(c).nfd().map(held).collect())
}

/// Whether reading the joined `parts`, with the longest sound of `sound_set` at
/// each position, gives `parts` again.
fn reads_back(parts: &[&str], sound_set: &[&str]) -> bool {
    let text = parts.concat();
    let mut rest = text.as_str();
    parts.iter().all(|part| {
        let starting = sound_set.iter().filter(|sound| rest.starts_with(**sound));
        let longest = starting.max_by_key(|sound| sound.len());
        rest = &rest[part.len()..];
        longest == Some(part)
    })
}

/// The symbol of `key` written with the sounds of `sounds`, one for each
/// character of its NFC form, if [`reads_back`] holds for them.
fn joined(key: &str, sounds: &BTreeMap<String, &str>, sound_set: &[&str]) -> Option<String> {
    // `key` holds `ɡ`, which does not compose with a mark as `g` does.
    let composed = key.nfd().map(|c| if c == 'ɡ' { 'g' } else { c }).nfc();
    let parts: Option<Vec<_>> = composed.map(|c| spelled(c, sounds)).collect();
    let parts = parts?.concat();
    let readable = !parts.is_empty() && reads_back(&parts, sound_set);
    readable.then(|| parts.concat())
}

/// A symbol that has no sound to play. [`nearest`] fails for a symbol that has
/// no row in the sound table and that the set does not hold. A consonant that
/// ends in one `ː` has the row of its short form. [`map_to`] also fails for a
/// symbol whose class the set lacks, unless the set holds the symbol. The
/// symbol is as the caller wrote it.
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
    /// The phonemes, each held by the sound set.
    pub phonemes: Vec<String>,
    /// Each replaced symbol with the sound that plays for it, once, in the
    /// order of first use. Two spellings of one sound are one entry, with the
    /// spelling of its first use.
    pub approximate: Vec<(String, String)>,
}

impl Mapped {
    fn add(&mut self, phoneme: &str, sound: String) {
        let wanted = key(phoneme);
        let listed = self.approximate.iter().any(|(from, _)| key(from) == wanted);
        if key(&sound) != wanted && !listed {
            let pair = (phoneme.to_string(), sound.clone());
            self.approximate.push(pair);
        }
        self.phonemes.push(sound);
    }
}

/// Up to `count` sounds of `sound_set`, nearest to `symbol` first.
///
/// Two symbols are one sound when they are equal in NFC with the letter `g`
/// read as `ɡ`. The result has the spellings of the set. Of two spellings of
/// one sound in the set, it has the one with the lower code points.
///
/// The set holds a symbol when it has the symbol itself, or else each character
/// of its NFC form. A character that the set lacks counts when the set has each
/// character of its decomposed form. A symbol that the set holds comes first.
/// When it is held by its characters, the result joins their spellings in the
/// set. The set holds it that way only if reading the result, with the longest
/// sound of the set at each position, gives those spellings again, so a voice
/// reads it as it stands.
///
/// Each other sound of the result is one sound of the set. It has a row in the
/// sound table and the class of `symbol`. A consonant that ends in one `ː` has
/// the row of its short form.
///
/// Those other sounds are ordered by the number of features that differ. At
/// the same number, the closer articulation comes first: the fewest steps of
/// place and manner for a consonant, of height and backness for a vowel. Then
/// a consonant puts first the sound that differs from it only by one final
/// `ː`. Code points of the symbols in NFC with `ɡ` order the rest. The order of
/// `sound_set` does not matter. The result is empty when the set has no sound
/// of that class.
///
/// Fails when `symbol` has no row and the set does not hold it.
pub fn nearest(
    symbol: &str,
    sound_set: &[&str],
    count: usize,
) -> Result<Vec<String>, UnknownSound> {
    let mut sounds = spellings(sound_set);
    let wanted = key(symbol);
    let own = sounds.remove(&wanted).map(str::to_string);
    let own = own.or_else(|| joined(&wanted, &sounds, sound_set));
    let others = match row(&wanted) {
        Some(row) => ranked(row, &wanted, &sounds),
        None if own.is_some() => Vec::new(),
        None => return Err(UnknownSound(symbol.to_string())),
    };
    let others = others.into_iter().map(str::to_string);
    Ok(own.into_iter().chain(others).take(count).collect())
}

/// The spellings of `sounds` in the class of `own`, in the order that
/// [`nearest`] states. `asked` is the key of the sound of `own`.
fn ranked<'a>(own: &Row, asked: &str, sounds: &BTreeMap<String, &'a str>) -> Vec<&'a str> {
    let unrelated = |key: &str| own.class != "consonant" || short(key) != short(asked);
    let scored = sounds.iter().filter_map(|(key, &sound)| {
        let other = row(key)?;
        let distance = own.distance(other)?;
        Some((distance, own.gap(other), unrelated(key), key, sound))
    });
    let ordered: BTreeSet<_> = scored.collect();
    ordered.into_iter().map(|(.., sound)| sound).collect()
}

/// `phonemes` with each sound that `sound_set` does not hold replaced by its
/// [`nearest`] one. A sound that the set holds, whole or by its characters as
/// [`nearest`] states, stays in the spelling of the set and is not
/// approximate.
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
    let set = strings("sound_set", sound_set)?;
    let sounds = nearest(symbol, &borrowed(&set), count).map_err(|error| error.to_string())?;
    Ok(Value::from(sounds).to_string())
}

/// [`map_to`] for JavaScript: the arguments are JSON arrays of strings, and the
/// result is a JSON object with the keys `phonemes`, an array of strings, and
/// `approximate`, an array of `[symbol, sound]` pairs. The error is thrown as a
/// string.
#[wasm_bindgen(js_name = map_to)]
pub fn map_to_json(phonemes: &str, sound_set: &str) -> Result<String, String> {
    let phonemes = strings("phonemes", phonemes)?;
    let set = strings("sound_set", sound_set)?;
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

fn strings(argument: &str, json: &str) -> Result<Vec<String>, String> {
    let parsed = serde_json::from_str(json);
    parsed.map_err(|error| format!("`{argument}` is not a JSON array of strings: {error}"))
}

fn borrowed(strings: &[String]) -> Vec<&str> {
    strings.iter().map(String::as_str).collect()
}
