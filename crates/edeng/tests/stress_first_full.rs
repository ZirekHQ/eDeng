//! The `first-full` stress strategy.

mod stress_kit;

use std::error::Error;

use edeng::LoadError;
use stress_kit::{Toy, MARKED};

const STRESS: &str = r#"[[pass]]
type = "stress"
strategy = "first-full"
reduced = ["ə"]
[[pass.example]]
word = "eta"
out = "ətˈa"
rule = "default"
"#;

fn toy() -> Toy {
    Toy::new("e", "ə")
}

fn read(word: &str) -> Result<String, LoadError> {
    toy().read(STRESS, word)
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
    assert_eq!(toy().read(&format!("{MARKED}{STRESS}"), "tatu")?, "tˈata.");
    Ok(())
}

fn replaced(from: &str, to: &str) -> String {
    STRESS.replace(from, to)
}

#[test]
fn a_faulty_first_full_pass_is_rejected_with_its_line() -> Result<(), Box<dyn Error>> {
    toy().rejects(&[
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
    ])
}
