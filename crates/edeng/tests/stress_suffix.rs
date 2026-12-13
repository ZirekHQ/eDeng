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

#[test]
fn the_stem_ends_before_the_vowels_of_the_suffix() -> Result<(), Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("x.toml", PACK)?;
    for (word, said) in [("aaee", "aˈaee."), ("aat", "aˈat.")] {
        let out = engine.phonemize(&Input::text(word));
        let got: String = out.sentences.iter().map(Sentence::text).collect();
        assert_eq!(got, said, "{word}");
    }
    Ok(())
}
