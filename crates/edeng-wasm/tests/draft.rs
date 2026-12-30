//! A draft pack is checked and reads text.

use edeng_template::MANIFEST;
use edeng_wasm::{check, check_json, phonemize};

const MISSING_SOUND_RULE: &str = r#"
[[pass.rule]]
match = "b"
sounds = "b"
examples = [["b", "b"]]
"#;

#[test]
fn template_pack_has_no_problems() {
    assert_eq!(check(MANIFEST), []);
    assert_eq!(check_json(MANIFEST), "[]");
}

#[test]
fn spelling_that_uses_a_missing_sound_names_the_rule() {
    let pack = format!("{MANIFEST}{MISSING_SOUND_RULE}");
    let problems = check(&pack);
    let rules: Vec<_> = problems.iter().map(|p| p.rule.as_deref()).collect();
    assert_eq!(rules, [Some("b")]);
}

#[test]
fn phonemize_reads_the_pack() {
    assert_eq!(phonemize(MANIFEST, "a a"), Ok("a | a".to_string()));
}

#[test]
fn sounds_of_a_word_are_separated_by_spaces() {
    assert_eq!(phonemize(MANIFEST, "aa a"), Ok("a a | a".to_string()));
}

#[test]
fn capitals_and_mapped_letters_are_in_the_alphabet() {
    let pack = MANIFEST.replace("map = {}", r#"map = { e = "a" }"#);
    assert_eq!(phonemize(&pack, "A e"), Ok("a | a".to_string()));
}

fn unread(letter: char) -> Result<String, String> {
    Err(format!("the pack has no rule that reads `{letter}`"))
}

#[test]
fn a_letter_of_the_alphabet_without_a_rule_is_an_error() {
    let pack = MANIFEST.replace(r#"alphabet = "a""#, r#"alphabet = "ab""#);
    for text in ["ab", "b", "a ba"] {
        assert_eq!(phonemize(&pack, text), unread('b'), "{text:?}");
    }
}

#[test]
fn a_pack_without_fold_reports_a_letter_without_a_rule() {
    let pack = MANIFEST.replace("[fold]\nalphabet = \"a\"\nmap = {}\n", "");
    assert_eq!(phonemize(&pack, "ab"), unread('b'));
}

#[test]
fn a_letter_that_folding_drops_is_an_error() {
    assert_eq!(phonemize(MANIFEST, "aб"), unread('б'));
}

#[test]
fn an_accented_letter_is_read_as_the_engine_folds_it() {
    assert_eq!(phonemize(MANIFEST, "á Á"), Ok("a | a".to_string()));
}

#[test]
fn a_mark_that_no_rule_reads_is_an_error() {
    for mark in ['\u{94d}', '\u{93c}'] {
        assert_eq!(phonemize(MANIFEST, &format!("a{mark}")), unread(mark));
    }
}

#[test]
fn stress_marks_come_before_their_sound() {
    for mark in ['ˈ', 'ˌ'] {
        let pack = MANIFEST.replace(r#"sounds = "a""#, &format!(r#"sounds = "{mark}a""#));
        assert_eq!(phonemize(&pack, "a"), Ok(format!("{mark}a")));
    }
}

#[test]
fn text_outside_the_alphabet_is_an_error_not_a_panic() {
    for text in ["z", "a z a"] {
        assert_eq!(phonemize(MANIFEST, text), unread('z'), "{text:?}");
    }
    let symbol = Err("the pack cannot read `😀`".to_string());
    assert_eq!(phonemize(MANIFEST, "😀"), symbol);
}

#[test]
fn a_word_without_sounds_leaves_no_empty_slot() {
    let silent = "[[pass.rule]]\nmatch = \"h\"\nsounds = \"\"\nexamples = [[\"ha\", \"a\"]]\n";
    let pack = MANIFEST.replace(r#"alphabet = "a""#, r#"alphabet = "ah""#);
    let pack = format!("{pack}\n{silent}");
    for (text, want) in [("h", ""), ("a h a", "a | a"), ("h a h", "a")] {
        assert_eq!(phonemize(&pack, text), Ok(want.to_string()), "{text:?}");
    }
}

#[test]
fn a_broken_pack_cannot_read_text() {
    let read = phonemize("schema = ", "a");
    assert!(
        matches!(&read, Err(why) if why.starts_with("language.toml:1:")),
        "{read:?}"
    );
}

#[test]
fn broken_toml_is_one_problem_without_rule() {
    let problems = check("schema = ");
    let rules: Vec<_> = problems.iter().map(|p| p.rule.as_deref()).collect();
    assert_eq!(rules, [None]);
}

#[test]
fn problems_are_json_with_escaped_text() {
    let pack = MANIFEST
        .replace(r#"match = "a""#, r#"match = "\"\\\u0001""#)
        .replace(r#"sounds = "a""#, r#"sounds = "b""#);
    let json = check_json(&pack);
    assert!(
        json.starts_with(r#"[{"rule":"\"\\\u0001","message":"language.toml:"#),
        "{json}"
    );
    assert!(json.ends_with(r#""}]"#), "{json}");
}

#[test]
fn a_problem_without_rule_has_a_null_rule_in_json() {
    let json = check_json("schema = ");
    assert!(json.starts_with(r#"[{"rule":null,"message":""#), "{json}");
}
