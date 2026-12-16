//! The `first-full` stress strategy.

use std::error::Error;

use edeng::{Input, LoadError, Phonemizer};

const BASE: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
[inventory]
vowels = ["a", "ə"]
consonants = ["t"]
"#;

const LETTERS: &str = r#"[[pass]]
type = "letters"
[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
[[pass.rule]]
match = "e"
sounds = "ə"
examples = [["e", "ə"]]
[[pass.rule]]
match = "t"
sounds = "t"
examples = [["t", "t"]]
"#;

const STRESS: &str = r#"[[pass]]
type = "stress"
strategy = "first-full"
reduced = ["ə"]
[[pass.example]]
word = "eta"
out = "ətˈa"
rule = "default"
"#;

fn load(stress: &str) -> Result<Phonemizer, LoadError> {
    Phonemizer::from_toml_named("x.toml", &format!("{BASE}{LETTERS}{stress}"))
}

fn read(word: &str) -> Result<String, LoadError> {
    let out = load(STRESS)?.phonemize(&Input::text(word));
    let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
    Ok(texts.join(" "))
}

#[test]
fn the_first_vowel_that_is_not_reduced_takes_the_stress() -> Result<(), LoadError> {
    assert_eq!(read("tata")?, "tˈata.");
    assert_eq!(read("eta")?, "ətˈa.");
    assert_eq!(read("tate")?, "tˈatə.");
    Ok(())
}

#[test]
fn a_word_of_reduced_vowels_stresses_the_first() -> Result<(), LoadError> {
    assert_eq!(read("tete")?, "tˈətə.");
    assert_eq!(read("t")?, "t.");
    Ok(())
}

#[test]
fn a_stress_mark_of_a_rule_gives_way_to_the_pass() -> Result<(), LoadError> {
    let marked = "[[pass.rule]]\nmatch = \"u\"\nsounds = \"ˈa\"\nexamples = [[\"u\", \"ˈa\"]]\n";
    let pack = format!("{BASE}{LETTERS}{marked}{STRESS}");
    let engine = Phonemizer::from_toml_named("x.toml", &pack)?;
    let out = engine.phonemize(&Input::text("tatu"));
    let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
    assert_eq!(texts, ["tˈata."]);
    Ok(())
}

fn replaced(from: &str, to: &str) -> String {
    STRESS.replace(from, to)
}

#[test]
fn a_faulty_first_full_pass_is_rejected_with_its_line() -> Result<(), Box<dyn Error>> {
    let cases = [
        (replaced("reduced = [\"ə\"]\n", ""), "needs `reduced`"),
        (replaced("[\"ə\"]", "[]"), "`reduced` is empty"),
        (replaced("[\"ə\"]", "[\"t\"]"), "is not a vowel"),
        (
            replaced("reduced", "boundary = \"stress\"\nreduced"),
            "`first-full` takes no",
        ),
        (
            replaced("reduced", "initial = [\"ta\"]\nreduced"),
            "`first-full` takes no",
        ),
        (
            replaced("first-full", "suffix-final"),
            "`suffix-final` takes no `reduced`",
        ),
    ];
    let above = format!("{BASE}{LETTERS}").lines().count();
    for (stress, want) in cases {
        let got = load(&stress).err().ok_or(want)?.to_string();
        let mut lines = above + 1..=above + stress.lines().count();
        let named = lines.any(|line| got.contains(&format!("x.toml:{line}:")));
        assert!(got.contains(want) && named, "{got}");
    }
    Ok(())
}
