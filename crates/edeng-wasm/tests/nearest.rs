//! A borrowed voice plays a sound that it lacks as its nearest sound.

use std::collections::BTreeSet;

use edeng_wasm::{map_to, map_to_json, nearest, nearest_json, Mapped, UnknownSound};
use unicode_normalization::UnicodeNormalization;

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
    let set = ["a", "k", "ɡ", "!"];
    assert_eq!(
        map_to(&["k", "a", "!", "ɡ"], &set),
        mapped(&["k", "a", "!", "ɡ"], &[])
    );
}

#[test]
fn composed_and_decomposed_spellings_are_one_sound() {
    for (asked, held) in [("a\u{303}", "\u{e3}"), ("\u{e3}", "a\u{303}")] {
        assert_eq!(
            nearest(asked, &["a", held], 1),
            Ok(owned(&[held])),
            "{asked}"
        );
        assert_eq!(map_to(&[asked], &["a", held]), mapped(&[held], &[]));
    }
}

#[test]
fn both_letters_g_are_one_sound() {
    for (asked, held) in [("g", "ɡ"), ("ɡ", "g"), ("gʷ", "ɡʷ"), ("d͡ʒ", "d͡ʒ")] {
        assert_eq!(map_to(&[asked], &["k", held]), mapped(&[held], &[]));
    }
    assert_eq!(nearest("g", &["ɡ", "gʷ"], 1), Ok(owned(&["ɡ"])));
    assert_eq!(nearest("ɡʷ", &["ɡ", "gʷ"], 1), Ok(owned(&["gʷ"])));
}

#[test]
fn two_spellings_in_the_set_count_once_in_the_lower_code_point() {
    for set in [["k", "g", "ɡ"], ["ɡ", "g", "k"]] {
        assert_eq!(nearest("ɡ", &set, 3), Ok(owned(&["g", "k"])));
    }
    let nasals = ["\u{e3}", "a\u{303}"];
    assert_eq!(nearest("a", &nasals, 3), Ok(owned(&["a\u{303}"])));
}

#[test]
fn tie_does_not_depend_on_the_spelling_of_a_sound() {
    assert_eq!(nearest("d", &["g", "t"], 1), Ok(owned(&["t"])));
    assert_eq!(nearest("d", &["ɡ", "t"], 1), Ok(owned(&["t"])));
    assert_eq!(nearest("d", &["g", "l"], 2), Ok(owned(&["l", "g"])));
    assert_eq!(nearest("d", &["ɡ", "l"], 2), Ok(owned(&["l", "ɡ"])));
}

#[test]
fn replaced_sound_is_listed_once_across_its_spellings() {
    assert_eq!(
        map_to(&["a\u{303}", "\u{e3}"], &["a"]),
        mapped(&["a", "a"], &[("a\u{303}", "a")])
    );
}

#[test]
fn sound_in_the_set_comes_first() {
    assert_eq!(nearest("ɡ", &["k", "ɡ"], 3), Ok(owned(&["ɡ", "k"])));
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
        let one_spelling = symbol.is_some_and(|s| s.nfc().eq(s.chars()) && !s.contains('g'));
        assert!(one_spelling, "not in NFC, or an ASCII g: {row:?}");
    }
    assert!(symbols.len() > 200, "{} rows", symbols.len());
}

fn has_row(symbol: &str) -> bool {
    nearest(symbol, &[], 1).is_ok()
}

fn rows() -> impl Iterator<Item = Vec<&'static str>> {
    let lines = TABLE.lines().filter(|line| !line.starts_with('#'));
    lines.map(|line| line.split('\t').collect())
}

/// `affricate` with a tie bar between its two letters.
fn tied(affricate: &str) -> String {
    let mut letters = affricate.chars();
    let first = letters.next().into_iter();
    first.chain(['\u{361}']).chain(letters).collect()
}

#[test]
fn every_affricate_has_a_row_with_and_without_the_tie_bar() {
    let affricates = rows().filter(|row| row.get(3).is_some_and(|m| m.ends_with("affricate")));
    let mut checked = 0;
    for symbol in affricates.filter_map(|row| row.first().copied()) {
        let untied = symbol.replace('\u{361}', "");
        assert!(has_row(&untied), "no row for `{untied}`");
        assert!(has_row(&tied(&untied)), "no tie bar row for `{untied}`");
        checked += 1;
    }
    assert!(checked > 50, "{checked} affricates");
}

#[test]
fn long_consonant_plays_as_its_short_one_and_is_approximate() {
    let replaced = mapped(&["t"], &[("tː", "t")]);
    assert_eq!(map_to(&["tː"], &["t", "k"]), replaced);
    for long in ["sː", "t͡sː", "kʷː", "tʰː", "gː"] {
        assert!(has_row(long), "no nearest sound for `{long}`");
    }
}

#[test]
fn long_consonant_in_the_set_comes_first_and_is_not_approximate() {
    assert_eq!(nearest("tː", &["t", "tː"], 2), Ok(owned(&["tː", "t"])));
    assert_eq!(map_to(&["tː"], &["t", "tː"]), mapped(&["tː"], &[]));
}

#[test]
fn long_consonant_of_the_set_is_a_candidate_for_the_short_one() {
    assert_eq!(nearest("t", &["k", "tː"], 2), Ok(owned(&["tː", "k"])));
}

#[test]
fn only_one_length_mark_of_a_consonant_with_a_row_is_dropped() {
    for symbol in ["tːː", "!ː", "ː"] {
        assert_eq!(nearest(symbol, &["t"], 1), Err(unknown(symbol)));
    }
}

#[test]
fn long_vowel_does_not_take_the_row_of_its_short_one() {
    assert!(has_row("aɪ") && !has_row("aɪː"));
    assert_eq!(nearest("aɪː", &["a"], 1), Err(unknown("aɪː")));
    assert_eq!(nearest("a", &["aɪː", "i"], 2), Ok(owned(&["i"])));
}

#[test]
fn consonant_prefers_its_other_length_among_equally_near_sounds() {
    for (asked, set, best) in [
        ("kʷː", ["k", "kʷ"], "kʷ"),
        ("kʷ", ["k", "kʷː"], "kʷː"),
        ("tʲː", ["t", "tʲ"], "tʲ"),
    ] {
        assert_eq!(nearest(asked, &set, 1), Ok(owned(&[best])), "{asked}");
    }
}

#[test]
fn vowel_has_no_preference_for_its_other_length() {
    assert_eq!(nearest("ɯ", &["ɯː", "u"], 2), Ok(owned(&["u", "ɯː"])));
    assert_eq!(nearest("ɯː", &["ɯ", "uː"], 2), Ok(owned(&["uː", "ɯ"])));
}

#[test]
fn tie_goes_to_the_closer_articulation() -> Result<(), edeng::LoadError> {
    let pack = edeng_eng::phonemizer()?;
    let english = pack.inventory().consonants;
    let set: Vec<&str> = english.iter().map(AsRef::as_ref).collect();
    for (asked, best) in [("r", "ɹ"), ("ħ", "h"), ("x", "h")] {
        assert_eq!(nearest(asked, &set, 1), Ok(owned(&[best])), "{asked}");
    }
    let plosives = ["p", "b", "t", "d", "k", "ɡ"];
    assert_eq!(nearest("q", &plosives, 1), Ok(owned(&["k"])));
    assert_eq!(nearest("ɢ", &plosives, 1), Ok(owned(&["ɡ"])));
    Ok(())
}

#[test]
fn articulation_gap_is_the_same_in_both_directions() {
    assert_eq!(nearest("q", &["p", "k"], 1), Ok(owned(&["k"])));
    assert_eq!(nearest("k", &["p", "q"], 1), Ok(owned(&["q"])));
}

#[test]
fn vowel_tie_goes_to_the_closer_height_and_backness() {
    assert_eq!(nearest("i", &["e", "ɨ"], 2), Ok(owned(&["ɨ", "e"])));
}

#[test]
fn fewer_differing_features_beat_closer_articulation() {
    assert_eq!(nearest("t", &["dʱ", "q"], 2), Ok(owned(&["q", "dʱ"])));
}

#[test]
fn every_table_row_is_loaded_with_a_position_for_its_values() {
    for symbol in rows().filter_map(|row| row.first().copied()) {
        assert!(has_row(symbol), "`{symbol}` has a value without a position");
    }
}

#[test]
fn every_nasal_vowel_has_a_long_row() {
    let nasal = |symbol: &&str| symbol.nfd().any(|c| c == '\u{303}');
    for symbol in rows().filter_map(|row| row.first().copied()).filter(nasal) {
        let long = format!("{}ː", symbol.trim_end_matches('ː'));
        assert!(has_row(&long), "no row for `{long}`");
    }
}

#[test]
fn common_symbols_have_a_row() {
    let symbols = "k͡p kp ɡ͡b ɡb ŋ͡m ŋm n\u{329} l\u{329} m\u{329} ɹ\u{329} ŋ\u{30d} r\u{329} \
        ɝː ɚː m\u{325} n\u{325} l\u{325} r\u{325} mʱ nʱ lʱ pfʰ p͡fʰ kxʰ k͡xʰ tɬʰ t͡ɬʰ \
        ʈ͡ʂʼ t͡ɕʼ k͡xʼ q͡χʼ ɛɪ ɛi ʌɪ ɒɪ œy ɔʊ æʊ";
    let missing: Vec<_> = symbols.split_whitespace().filter(|s| !has_row(s)).collect();
    assert_eq!(missing, [""; 0]);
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
fn a_sound_whose_characters_are_all_in_the_set_comes_first() {
    for (sound, set) in [("kʰ", ["k", "ʰ"]), ("aː", ["a", "ː"]), ("tʃ", ["t", "ʃ"])] {
        assert_eq!(nearest(sound, &set, 1), Ok(owned(&[sound])));
        assert_eq!(map_to(&[sound], &set), mapped(&[sound], &[]));
    }
}

#[test]
fn a_joined_sound_is_followed_by_the_other_sounds_of_its_class() {
    assert_eq!(
        nearest("kʰ", &["ʰ", "k", "t"], 9),
        Ok(owned(&["kʰ", "k", "t"]))
    );
}

#[test]
fn a_sound_with_one_missing_character_falls_back_to_the_nearest() {
    assert_eq!(map_to(&["kʰ"], &["k"]), mapped(&["k"], &[("kʰ", "k")]));
    assert_eq!(map_to(&["tʃ"], &["t"]), mapped(&["t"], &[("tʃ", "t")]));
    assert_eq!(nearest("", &["a"], 1), Err(unknown("")));
}

#[test]
fn a_whole_sound_of_the_set_wins_over_its_characters() {
    let set = ["gʰ", "ɡ", "ʰ"];
    assert_eq!(map_to(&["gʰ"], &set), mapped(&["gʰ"], &[]));
}

#[test]
fn a_character_that_the_set_lacks_is_read_decomposed() {
    let set = ["i", "\u{303}", "ç", "ː"];
    assert_eq!(map_to(&["ĩ"], &set), mapped(&["i\u{303}"], &[]));
    assert_eq!(map_to(&["ĩːç"], &set), mapped(&["i\u{303}ːç"], &[]));
}

#[test]
fn a_joined_sound_has_the_letter_g_of_the_set() {
    assert_eq!(map_to(&["gʰ"], &["ɡ", "ʰ"]), mapped(&["ɡʰ"], &[]));
    assert_eq!(map_to(&["ɡʰ"], &["g", "ʰ"]), mapped(&["gʰ"], &[]));
}

#[test]
fn a_g_with_a_mark_is_joined_from_its_characters() {
    for g in ["ĝ", "g\u{302}", "ɡ\u{302}", "ǵ", "ǧ", "ḡ", "ğ", "ġ"] {
        let (sound, letter) = (format!("{g}ʰ"), g.nfc().collect::<String>());
        let set = [letter.as_str(), "ʰ"];
        let joined = format!("{letter}ʰ");
        assert_eq!(map_to(&[&sound], &set), mapped(&[&joined], &[]), "{g}");
    }
    let parts = ["g", "\u{302}", "ʰ"];
    assert_eq!(map_to(&["ĝʰ"], &parts), mapped(&["g\u{302}ʰ"], &[]));
}

#[test]
fn a_join_that_longest_match_reads_differently_is_not_held() {
    let set = ["a", "i\u{303}", "ai"];
    assert_eq!(map_to(&["aĩ"], &set), Err(unknown("aĩ")));
    let without_ai = ["a", "i\u{303}"];
    assert_eq!(map_to(&["aĩ"], &without_ai), mapped(&["ai\u{303}"], &[]));
}

#[test]
fn map_to_keeps_joined_sounds_and_lists_only_replaced_ones() {
    let set = ["k", "ʰ", "a", "c"];
    let expected = mapped(&["kʰ", "a", "c"], &[("cʰː", "c")]);
    let phonemes = ["kʰ", "a", "cʰː"];
    assert_eq!(map_to(&phonemes, &set), expected);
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
}

#[test]
fn javascript_wrappers_name_the_argument_that_is_not_json() {
    let cases = [
        (nearest_json("a", "a", 1), "sound_set"),
        (map_to_json("a", "[]"), "phonemes"),
        (map_to_json("[]", "a"), "sound_set"),
    ];
    for (result, argument) in cases {
        let start = format!("`{argument}` is not a JSON array of strings: ");
        assert!(
            matches!(&result, Err(why) if why.starts_with(&start)),
            "{result:?}"
        );
    }
}
