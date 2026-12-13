//! A suffix takes all of its vowels out of the stem.

use std::error::Error;

use edeng::{Input, Phonemizer, Sentence};

const PACK: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
[inventory]
vowels = ["a", "e"]
consonants = ["t"]
[classes]
V = ["a", "e"]
[boundary.stress]
suffixes = ["ee", "t"]
min_vowels = 2
repeat = false
[[pass]]
type = "letters"
[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
[[pass.rule]]
match = "e"
sounds = "e"
examples = [["e", "e"]]
[[pass.rule]]
match = "t"
sounds = "t"
examples = [["t", "t"]]
[[pass]]
type = "stress"
strategy = "suffix-final"
boundary = "stress"
[[pass.example]]
word = "a"
out = "ˈa"
rule = "default"
"#;

fn said(pack: &str, word: &str) -> Result<String, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("x.toml", pack)?;
    let out = engine.phonemize(&Input::text(word));
    Ok(out.sentences.iter().map(Sentence::text).collect())
}

/// [`PACK`] with one more letter rule.
fn with_rule(letters: &str, sounds: &str) -> String {
    let rule = format!(
        "[[pass.rule]]\nmatch = \"{letters}\"\nsounds = \"{sounds}\"\n\
         examples = [[\"{letters}\", \"{sounds}\"]]\n[[pass]]\ntype = \"stress\""
    );
    PACK.replace("[[pass]]\ntype = \"stress\"", &rule)
}

#[test]
fn the_stem_ends_before_the_vowels_of_the_suffix() -> Result<(), Box<dyn Error>> {
    for (word, expected) in [("aaee", "aˈaee."), ("aat", "aˈat.")] {
        assert_eq!(said(PACK, word)?, expected, "{word}");
    }
    Ok(())
}

#[test]
fn a_suffix_that_sounds_one_vowel_leaves_the_stem_its_own() -> Result<(), Box<dyn Error>> {
    assert_eq!(said(&with_rule("ee", "e"), "aaee")?, "aˈae.");
    Ok(())
}

#[test]
fn a_vowel_sound_of_a_consonant_suffix_is_not_in_the_stem() -> Result<(), Box<dyn Error>> {
    let pack = PACK.replace(
        "sounds = \"t\"\nexamples = [[\"t\", \"t\"]]",
        "sounds = \"e\"\nexamples = [[\"t\", \"e\"]]",
    );
    assert_eq!(said(&pack, "aat")?, "aˈae.");
    Ok(())
}

#[test]
fn a_stem_without_a_vowel_sound_stresses_the_first_vowel() -> Result<(), Box<dyn Error>> {
    let pack = with_rule("aa", "t");
    let initial = "boundary = \"stress\"\ninitial = [\"aa\"]\n";
    let listed = pack.replace("boundary = \"stress\"\n", initial);
    for pack in [pack, listed] {
        assert_eq!(said(&pack, "aaee")?, "tˈee.");
    }
    Ok(())
}

#[test]
fn a_sound_read_across_the_stem_end_belongs_to_the_stem() -> Result<(), Box<dyn Error>> {
    assert_eq!(said(&with_rule("at", "a"), "aat")?, "aˈa.");
    Ok(())
}
