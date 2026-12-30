//! A load error names the rule at fault.

use edeng::{LoadError, Phonemizer};

const LETTERS: &str = r#"
schema = 1
min_engine = "0.2.0-alpha.1"
language = "zxx"
inventory_version = 1
licence = "MPL-2.0"
source = "test"

[inventory]
vowels = ["a"]
consonants = []

[fold]
alphabet = "a"
map = {}

[[pass]]
type = "letters"

[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
"#;

const SOUNDS: &str = r#"
[[pass]]
type = "sounds"

[[pass.rule]]
match = "a"
sounds = "b"
examples = [["a", "a"]]
"#;

fn rule_at_fault(source: &str) -> Option<Option<String>> {
    let loaded = Phonemizer::from_toml_named("language.toml", source);
    loaded.err().map(|error: LoadError| error.rule)
}

#[test]
fn a_bad_letters_rule_is_named() {
    let source = LETTERS.replace(r#"sounds = "a""#, r#"sounds = "b""#);
    assert_eq!(rule_at_fault(&source), Some(Some("a".to_string())));
}

#[test]
fn a_bad_sounds_rule_is_named() {
    let source = format!("{LETTERS}{SOUNDS}");
    assert_eq!(rule_at_fault(&source), Some(Some("a".to_string())));
}

fn fault(source: &str) -> Option<(Option<String>, String)> {
    let loaded = Phonemizer::from_toml_named("language.toml", source);
    loaded
        .err()
        .map(|e: LoadError| (e.rule.clone(), e.to_string()))
}

#[test]
fn a_sounds_rule_that_grows_a_reading_too_much_is_named() {
    let long = "a".repeat(16);
    let sounds = SOUNDS.replace(r#"sounds = "b""#, &format!(r#"sounds = "{long}""#));
    let source = format!("{LETTERS}{sounds}{sounds}");
    let found = fault(&source);
    assert!(
        matches!(&found, Some((Some(rule), why)) if rule == "a" && why.contains("times longer")),
        "{found:?}"
    );
}

#[test]
fn a_fault_outside_the_rules_names_none() {
    let source = LETTERS.replace(r#"vowels = ["a"]"#, r#"vowels = [""]"#);
    assert_eq!(rule_at_fault(&source), Some(None));
}
