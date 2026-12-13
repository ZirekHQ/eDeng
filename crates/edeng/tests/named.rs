//! Signs, units and titles are read as their characters were before the pack
//! listed them, with a synthetic pack.

use std::error::Error;

use edeng::{Input, Note, Phonemizer, Span};

const PACK: &str = r#"schema = 1
min_engine = "0.1.0-alpha.1"
language = "x"
inventory_version = 1
licence = "x"
source = "x"
[inventory]
vowels = ["a", "o"]
consonants = ["b", "d"]
[tokens]
joiners = "-'"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = []
dashes = ""
brackets = ""
minus = ""
hyphen_minus = "-"
minus_after = ""
lowercase_continues = false
camel_split = true
[[pass]]
type = "letters"
[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
[[pass.rule]]
match = "b"
sounds = "b"
examples = [["b", "b"]]
"#;

const NUMBERS: &str = r#"[numbers.format]
group = "."
decimal = ","
[numbers.units]
ab = "ba"
[numbers.titles]
Ba = "ab"
[numbers.currencies]
EUR = { sign = "€", word = "a" }
[numbers.fixed]
"%" = "a"
"#;

#[test]
fn a_replaced_amount_adds_no_unit_word_without_number_words() -> Result<(), Box<dyn Error>> {
    let plain = Phonemizer::from_toml_named("language.toml", PACK)?;
    let listed = Phonemizer::from_toml_named("language.toml", &format!("{PACK}{NUMBERS}"))?;
    let note = Note::Respell("a".to_owned());
    let input = Input::text("5 ab").with_note(Span::new(0, 1), note)?;
    assert_eq!(listed.phonemize(&input), plain.phonemize(&input));
    Ok(())
}

#[test]
fn listed_names_and_signs_change_nothing_that_is_heard() -> Result<(), Box<dyn Error>> {
    let plain = Phonemizer::from_toml_named("language.toml", PACK)?;
    let listed = Phonemizer::from_toml_named("language.toml", &format!("{PACK}{NUMBERS}"))?;
    for text in ["5 ab", "Ba. Ba", "Ba.", "€5 a%", "5€ -€5 € b", "€%. Ab"] {
        let input = Input::text(text);
        assert_eq!(listed.phonemize(&input), plain.phonemize(&input), "{text}");
        assert_eq!(listed.trace(text), plain.trace(text), "{text}");
    }
    Ok(())
}
