//! The suffix of an ordinal is read as the word it is, with a synthetic pack.

use std::error::Error;

use edeng::{Input, Note, Phonemization, Phonemizer, Span};

const PACK: &str = r#"schema = 1
min_engine = "0.1.0-alpha.1"
language = "x"
inventory_version = 1
licence = "x"
source = "x"
[inventory]
vowels = ["a", "e", "o"]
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
[numbers.format]
group = "."
decimal = ","
[numbers.ordinal]
plain = ["bo", "ob"]
formal = ["ba", "ab"]
[[pass]]
type = "letters"
[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
[[pass.rule]]
match = "o"
sounds = "o"
examples = [["o", "o"]]
[[pass.rule]]
match = "b"
sounds = "b"
examples = [["b", "b"]]
"#;

type Outcome = Result<(), Box<dyn Error>>;

#[test]
fn a_suffix_that_holds_a_mark_is_refused() {
    let pack = PACK.replace(r#""ba", "ab""#, r#""ba", "a'b""#);
    let error = Phonemizer::from_toml_named("language.toml", &pack)
        .err()
        .map(|error| error.to_string());
    assert_eq!(
        error.as_deref(),
        Some("language.toml:30: the ordinal suffix `a'b` needs letters only")
    );
}

fn read(text: &str, note: Option<(usize, usize)>) -> Result<Phonemization, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", PACK)?;
    let mut input = Input::text(text);
    if let Some((start, end)) = note {
        input = input.with_note(Span::new(start, end), Note::Phonemes("a".into()))?;
    }
    Ok(engine.phonemize(&input))
}

#[test]
fn an_ordinal_sounds_like_its_suffix_alone() -> Outcome {
    for (ordinal, suffix) in [("3bo", "#bo"), ("3-ob", "#-ob"), ("12ba.", "##ba.")] {
        assert_eq!(read(ordinal, None)?, read(suffix, None)?, "{ordinal}");
    }
    Ok(())
}

#[test]
fn a_note_on_or_inside_the_suffix_applies_as_on_a_word() -> Outcome {
    for note in [(1, 3), (0, 3), (2, 3), (0, 2), (0, 1)] {
        let ordinal = read("3bo", Some(note))?;
        assert_eq!(ordinal, read("#bo", Some(note))?, "{note:?}");
    }
    Ok(())
}
