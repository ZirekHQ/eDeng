//! What the loader rejects in a stress pass.

use std::error::Error;

use edeng::Phonemizer;

const BASE: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
[inventory]
vowels = ["a"]
consonants = ["t"]
[classes]
V = ["a"]
[boundary.stress]
suffixes = ["a"]
min_vowels = 2
repeat = true
"#;

const LETTERS: &str = r#"[[pass]]
type = "letters"
[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
"#;

const STRESS: &str = r#"[[pass]]
type = "stress"
strategy = "suffix-final"
boundary = "stress"
[[pass.example]]
word = "a"
out = "ˈa"
rule = "default"
"#;

fn fault(passes: &[&str]) -> Option<String> {
    let source = format!("{BASE}{}", passes.concat());
    let loaded = Phonemizer::from_toml_named("x.toml", &source);
    loaded.err().map(|error| error.to_string())
}

#[test]
fn the_boundary_of_a_stress_pass_needs_the_vowel_class() -> Result<(), Box<dyn Error>> {
    let base = BASE.replace("V = [\"a\"]\n", "");
    let base = base.replace("min_vowels = 2", "min_vowels = 0");
    let source = format!("{base}{LETTERS}{STRESS}");
    let named = |line| line == "boundary = \"stress\"";
    let line = source.lines().position(named).ok_or("no boundary")? + 1;
    let loaded = Phonemizer::from_toml_named("x.toml", &source);
    let got = loaded.err().ok_or("loaded")?.to_string();
    assert!(got.contains(&format!("x.toml:{line}:")), "{got}");
    assert!(got.contains("needs the class `V`"), "{got}");
    Ok(())
}

#[test]
fn a_stress_pass_after_a_letters_pass_loads() {
    assert_eq!(fault(&[LETTERS, STRESS]), None);
}

#[test]
fn a_faulty_stress_pass_is_rejected_with_its_line() -> Result<(), Box<dyn Error>> {
    for (passes, want) in faulty_passes() {
        let passes: Vec<&str> = passes.iter().map(String::as_str).collect();
        let got = fault(&passes).ok_or(want)?;
        assert!(got.contains(want) && got.contains("x.toml:"), "{got}");
    }
    Ok(())
}

type Case = (Vec<String>, &'static str);

fn faulty_passes() -> Vec<Case> {
    [missing_keys(), bad_values(), misplaced_passes()].concat()
}

fn missing_keys() -> Vec<Case> {
    let strategy = with("strategy = \"suffix-final\"\n", "");
    let boundary = with("boundary = \"stress\"\n", "");
    let section = with("\"stress\"\n[[", "\"context\"\n[[");
    vec![
        (strategy, "needs `strategy`"),
        (boundary, "needs `boundary`"),
        (section, "[boundary.context]"),
    ]
}

fn bad_values() -> Vec<Case> {
    let sounds = with("out = \"ˈa\"", "out = \"q\"");
    let plural = with("[[pass.example]]", "plural = \"\"\n[[pass.example]]");
    let initial = with("[[pass.example]]", "initial = [\" \"]\n[[pass.example]]");
    vec![
        (sounds, "bad sounds"),
        (plural, "`plural` is empty"),
        (initial, "`initial` is empty"),
    ]
}

fn misplaced_passes() -> Vec<Case> {
    let alone = vec![STRESS.to_string()];
    let twice = [LETTERS, STRESS, STRESS].map(str::to_string).to_vec();
    let letters_twice = [LETTERS, LETTERS, STRESS].map(str::to_string).to_vec();
    let keyed = LETTERS.replace("[[pass.rule]]", "plural = \"a\"\n[[pass.rule]]");
    vec![
        (alone, "follows the letters pass"),
        (twice, "one stress pass"),
        (letters_twice, "one letters pass"),
        (vec![keyed], "stress pass only"),
    ]
}

fn with(from: &str, to: &str) -> Vec<String> {
    vec![LETTERS.to_string(), STRESS.replace(from, to)]
}
