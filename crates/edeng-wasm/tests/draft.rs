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

#[test]
fn text_outside_the_alphabet_is_an_error_not_a_panic() {
    for text in ["z", "a z a", "😀"] {
        let read = phonemize(MANIFEST, text);
        assert!(read.is_err(), "{text:?} gave {read:?}");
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
