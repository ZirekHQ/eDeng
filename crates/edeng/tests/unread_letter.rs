//! The engine reports a letter that no letters rule reads.

use std::error::Error;

use edeng::{LoadError, Phonemizer};
use edeng_testkit::check_linear;

const PACK: &str = r#"
schema = 1
min_engine = "0.2.0-alpha.1"
language = "zxx"
inventory_version = 1
licence = "MPL-2.0"
source = "test"

[inventory]
vowels = ["a"]
consonants = ["t"]

[fold]
alphabet = "abht"
map = {}

[[pass]]
type = "letters"

[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]

[[pass.rule]]
match = "t"
right = ["a"]
sounds = "t"
examples = [["ta", "ta"]]

[[pass.rule]]
match = "h"
sounds = ""
examples = [["ha", "a"]]

[[suffix]]
spelling = "s"
min_stem = 1
forms = [{ sounds = "t" }]
examples = [["as", "at"]]
"#;

fn unread(text: &str) -> Result<Option<char>, LoadError> {
    let engine = Phonemizer::from_toml_named("language.toml", PACK)?;
    Ok(engine.unread_letter(text))
}

#[test]
fn a_long_word_is_checked_in_linear_time() -> Result<(), Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", PACK)?;
    for unit in ["a", "ta", "h", "a ", "a-"] {
        check_linear(
            16_000,
            |size| unit.repeat(size),
            |text| engine.unread_letter(text),
        )
        .map_err(|error| format!("{unit:?}: {error}"))?;
    }
    Ok(())
}

#[test]
fn words_that_rules_read_whole_report_nothing() -> Result<(), LoadError> {
    for text in ["", "a ta", "ha, á!", "ta-ha", "as", "1 😀"] {
        assert_eq!(unread(text)?, None, "{text:?}");
    }
    Ok(())
}

#[test]
fn the_first_unread_letter_is_reported_as_folding_leaves_it() -> Result<(), LoadError> {
    let cases = [
        ("aba", 'b'),
        ("a B", 'b'),
        ("a t a", 't'),
        ("zb", 'z'),
        ("bs", 'b'),
        ("aб", 'б'),
    ];
    for (text, letter) in cases {
        assert_eq!(unread(text)?, Some(letter), "{text:?}");
    }
    Ok(())
}
