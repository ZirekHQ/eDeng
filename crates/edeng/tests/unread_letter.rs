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
    unread_with(PACK, text)
}

fn unread_with(pack: &str, text: &str) -> Result<Option<char>, LoadError> {
    let engine = Phonemizer::from_toml_named("language.toml", pack)?;
    Ok(engine.unread_letter(text))
}

/// `PACK` with `marks` added to the alphabet and a rule for each of `matches`.
fn devanagari(marks: &str, matches: &[&str]) -> String {
    let rule = |read: &&str| {
        format!("[[pass.rule]]\nmatch = \"{read}\"\nsounds = \"t\"\nexamples = [[\"{read}\", \"t\"]]\n\n")
    };
    let rules: String = matches.iter().map(rule).collect();
    PACK.replace("abht", &format!("abhtक{marks}"))
        .replace("[[suffix]]", &format!("{rules}[[suffix]]"))
}

#[test]
fn a_mark_that_no_rule_reads_is_reported() -> Result<(), LoadError> {
    let dropped = devanagari("", &["क"]);
    let kept = devanagari("\u{94d}", &["क"]);
    let cases = [
        (PACK, "a\u{94d}", '\u{94d}'),
        (PACK, "a\u{93c}", '\u{93c}'),
        (&dropped, "क\u{94d}", '\u{94d}'),
        (&dropped, "क\u{93c}", '\u{93c}'),
        (&dropped, "\u{958}", '\u{93c}'),
        (&kept, "क\u{94d}क", '\u{94d}'),
    ];
    for (pack, text, mark) in cases {
        assert_eq!(unread_with(pack, text)?, Some(mark), "{text:?}");
    }
    Ok(())
}

#[test]
fn marks_that_are_read_or_folded_report_nothing() -> Result<(), LoadError> {
    let read = devanagari("\u{94d}", &["क", "क\u{94d}"]);
    let cases = [
        (&*read, "क\u{94d} क"),
        (PACK, "\u{e1}"),
        (PACK, "a\u{301}"),
        (PACK, "a\u{fe0f}"),
        (PACK, "a\u{34f}"),
    ];
    for (pack, text) in cases {
        assert_eq!(unread_with(pack, text)?, None, "{text:?}");
    }
    Ok(())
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
