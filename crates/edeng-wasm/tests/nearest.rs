//! A borrowed voice plays a sound that it lacks as its nearest sound.

use std::collections::BTreeSet;

use edeng_wasm::{map_to, map_to_json, nearest, nearest_json, Mapped, UnknownSound};

const TABLE: &str = include_str!("../data/sound-features.tsv");

const CONSONANT: [&[&str]; 4] = [
    &[
        "bilabial",
        "labiodental",
        "dental",
        "alveolar",
        "postalveolar",
        "retroflex",
        "alveolo-palatal",
        "palatal",
        "postalveolar-velar",
        "velar",
        "uvular",
        "pharyngeal",
        "epiglottal",
        "glottal",
        "labial-velar",
        "labial-palatal",
    ],
    &[
        "plosive",
        "implosive",
        "click",
        "nasal",
        "trill",
        "tap",
        "lateral-tap",
        "fricative",
        "lateral-fricative",
        "affricate",
        "lateral-affricate",
        "approximant",
        "lateral-approximant",
    ],
    &["voiceless", "voiced"],
    &["unaspirated", "aspirated", "breathy", "ejective"],
];

const VOWEL: [&[&str]; 4] = [
    &[
        "close",
        "near-close",
        "close-mid",
        "mid",
        "open-mid",
        "near-open",
        "open",
    ],
    &["front", "central", "back"],
    &["unrounded", "rounded"],
    &["short", "long", "diphthong"],
];

fn owned(sounds: &[&str]) -> Vec<String> {
    sounds.iter().map(|sound| (*sound).to_string()).collect()
}

fn pairs(replaced: &[(&str, &str)]) -> Vec<(String, String)> {
    let pair = |(from, to): &(&str, &str)| ((*from).to_string(), (*to).to_string());
    replaced.iter().map(pair).collect()
}

fn mapped(phonemes: &[&str], approximate: &[(&str, &str)]) -> Result<Mapped, UnknownSound> {
    Ok(Mapped {
        phonemes: owned(phonemes),
        approximate: pairs(approximate),
    })
}

fn unknown(symbol: &str) -> UnknownSound {
    UnknownSound(symbol.to_string())
}

#[test]
fn sound_in_the_set_maps_to_itself_and_is_not_approximate() {
    let set = ["a", "k", "g", "ɡ", "!"];
    assert_eq!(
        map_to(&["k", "a", "!", "g", "ɡ"], &set),
        mapped(&["k", "a", "!", "g", "ɡ"], &[])
    );
}

#[test]
fn sound_in_the_set_comes_first() {
    assert_eq!(
        nearest("ɡ", &["k", "g", "ɡ"], 3),
        Ok(owned(&["ɡ", "g", "k"]))
    );
    assert_eq!(nearest("!", &["a", "!"], 3), Ok(owned(&["!"])));
    assert_eq!(nearest("k", &["k"], 0), Ok(Vec::new()));
}

#[test]
fn missing_sound_maps_to_the_nearest_of_the_same_class() {
    assert_eq!(
        map_to(&["cʰ", "a"], &["c", "k", "a"]),
        mapped(&["c", "a"], &[("cʰ", "c")])
    );
    assert_eq!(nearest("cʰ", &["c", "k", "a"], 3), Ok(owned(&["c", "k"])));
}

#[test]
fn vowel_never_maps_to_a_consonant() {
    assert_eq!(nearest("u", &["w", "b", "a"], 3), Ok(owned(&["a"])));
    assert_eq!(nearest("w", &["u", "a", "k"], 3), Ok(owned(&["k"])));
}

#[test]
fn class_without_a_candidate_is_empty_for_nearest_and_an_error_for_map_to() {
    assert_eq!(nearest("u", &["k"], 3), Ok(Vec::new()));
    assert_eq!(map_to(&["k", "u"], &["k"]), Err(unknown("u")));
}

#[test]
fn tie_goes_to_the_lower_code_point() {
    assert_eq!(nearest("θ", &["s", "f"], 2), Ok(owned(&["f", "s"])));
    assert_eq!(nearest("θ", &["f", "s"], 2), Ok(owned(&["f", "s"])));
    assert_eq!(nearest("s", &["sʷ", "sˤ", "sʲ"], 1), Ok(owned(&["sʲ"])));
}

#[test]
fn symbol_without_a_row_is_an_error_that_names_it() {
    assert_eq!(nearest("?", &["a"], 1), Err(unknown("?")));
    assert_eq!(map_to(&["a", "?"], &["a"]), Err(unknown("?")));
}

#[test]
fn candidates_without_a_row_are_skipped_and_duplicates_appear_once() {
    assert_eq!(
        nearest("t", &["d", ".", "ˈ", "d", "k"], 5),
        Ok(owned(&["d", "k"]))
    );
}

#[test]
fn replaced_pair_is_listed_once_in_order_of_first_use() {
    assert_eq!(
        map_to(&["z", "i", "p", "z"], &["s", "a", "b"]),
        mapped(&["s", "a", "b", "s"], &[("z", "s"), ("i", "a"), ("p", "b")])
    );
}

#[test]
fn breathy_stop_maps_to_its_voiced_stop() {
    assert_eq!(nearest("bʱ", &["p", "pʰ", "b"], 1), Ok(owned(&["b"])));
    assert_eq!(nearest("ɡʱ", &["k", "kʰ", "ɡ"], 1), Ok(owned(&["ɡ"])));
}

#[test]
fn composed_and_decomposed_nasal_vowels_both_have_a_row() {
    for nasal in ["\u{e3}", "a\u{303}"] {
        assert_eq!(nearest(nasal, &["i", "a"], 1), Ok(owned(&["a"])), "{nasal}");
    }
}

fn columns(line: &str) -> Option<&str> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [symbol, class, features @ ..] = fields.as_slice() else {
        return None;
    };
    let allowed = match *class {
        "consonant" => CONSONANT,
        "vowel" => VOWEL,
        _ => return None,
    };
    let known =
        features.len() == allowed.len() && features.iter().zip(allowed).all(|(f, a)| a.contains(f));
    (known && !symbol.is_empty()).then_some(*symbol)
}

#[test]
fn every_row_has_all_columns() {
    let rows = TABLE.lines().filter(|line| !line.starts_with('#'));
    let mut symbols = BTreeSet::new();
    for row in rows {
        let symbol = columns(row);
        assert!(symbol.is_some(), "bad row: {row:?}");
        assert!(symbols.insert(symbol), "second row: {row:?}");
        let found = symbol.is_some_and(|symbol| nearest(symbol, &[], 1).is_ok());
        assert!(found, "a symbol that is not in NFC: {row:?}");
    }
    assert!(symbols.len() > 200, "{} rows", symbols.len());
}

#[test]
fn every_sound_of_the_shipped_inventories_has_a_row() -> Result<(), edeng::LoadError> {
    let packs = [
        edeng_eng::phonemizer()?,
        edeng_eng_gb::phonemizer()?,
        edeng_arb::phonemizer()?,
    ];
    for pack in &packs {
        let inventory = pack.inventory();
        for sound in inventory.vowels.iter().chain(inventory.consonants) {
            assert!(nearest(sound, &[], 1).is_ok(), "no row for `{sound}`");
        }
    }
    Ok(())
}

#[test]
fn javascript_wrappers_take_and_return_json() {
    assert_eq!(
        nearest_json("cʰ", r#"["k","c","a"]"#, 2),
        Ok(r#"["c","k"]"#.to_string())
    );
    assert_eq!(
        map_to_json(r#"["cʰ","a"]"#, r#"["c","a"]"#),
        Ok(r#"{"phonemes":["c","a"],"approximate":[["cʰ","c"]]}"#.to_string())
    );
}

#[test]
fn javascript_wrappers_throw_a_string_that_says_why() {
    let unknown = Err("no nearest sound for `?`".to_string());
    assert_eq!(nearest_json("?", "[]", 1), unknown);
    assert_eq!(map_to_json(r#"["?"]"#, "[]"), unknown);
    let bad = nearest_json("a", "a", 1);
    assert!(
        matches!(&bad, Err(why) if why.starts_with("not a JSON array of strings: ")),
        "{bad:?}"
    );
}
