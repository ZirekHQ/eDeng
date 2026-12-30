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
fn with_letters(marks: &str, matches: &[&str]) -> String {
    let rule = |read: &&str| {
        format!("[[pass.rule]]\nmatch = \"{read}\"\nsounds = \"t\"\nexamples = [[\"{read}\", \"t\"]]\n\n")
    };
    let rules: String = matches.iter().map(rule).collect();
    PACK.replace("abht", &format!("abhtक{marks}"))
        .replace("[[suffix]]", &format!("{rules}[[suffix]]"))
}

#[test]
fn a_mark_that_no_rule_reads_is_reported() -> Result<(), LoadError> {
    let dropped = with_letters("", &["क"]);
    let kept = with_letters("\u{94d}", &["क"]);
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
    let read = with_letters("\u{94d}", &["क", "क\u{94d}"]);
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
fn the_dot_of_a_capital_dotted_i_is_read_with_its_i() -> Result<(), LoadError> {
    let folded = with_letters("i", &["i"]);
    let kept = with_letters("i\u{307}", &["i"]);
    let unfolded = folded.replace("[fold]\nalphabet = \"abhtकi\"\nmap = {}\n", "");
    assert_ne!(unfolded, folded);
    for pack in [&folded, &kept, &unfolded] {
        for text in ["\u{130}ta", "I\u{307}ta", "i\u{307}", "a\u{130}"] {
            assert_eq!(unread_with(pack, text)?, None, "{text:?}");
        }
    }
    for text in ["\u{130}", "I\u{307}"] {
        assert_eq!(unread(text)?, Some('i'), "{text:?}");
    }
    Ok(())
}

#[test]
fn a_dot_above_another_letter_is_reported() -> Result<(), LoadError> {
    for marks in ["q", "q\u{307}"] {
        let pack = with_letters(marks, &["q"]);
        assert_eq!(unread_with(&pack, "q\u{307}")?, Some('\u{307}'));
    }
    Ok(())
}

#[test]
fn the_dot_of_a_capital_dotted_i_is_exempt_when_i_is_mapped() -> Result<(), LoadError> {
    let pack = with_letters("\u{307}", &[]).replace("map = {}", "map = { i = \"a\" }");
    for text in ["\u{130}", "i\u{307}ta", "i"] {
        assert_eq!(unread_with(&pack, text)?, None, "{text:?}");
    }
    Ok(())
}

#[test]
fn a_dot_above_a_letter_that_folds_to_i_is_reported() -> Result<(), LoadError> {
    let pack = with_letters("i\u{307}", &["i"]).replace("map = {}", "map = { q = \"i\" }");
    assert_eq!(unread_with(&pack, "q\u{307}")?, Some('\u{307}'));
    assert_eq!(unread_with(&pack, "q\u{130}")?, None);
    Ok(())
}

#[test]
fn a_letter_that_the_dot_maps_to_is_reported() -> Result<(), LoadError> {
    for dot in ["b", "ab", "bq\u{307}"] {
        let map = format!("map = {{ i = \"a\", \"\u{307}\" = \"{dot}\" }}");
        let pack = with_letters("\u{307}", &[]).replace("map = {}", &map);
        assert_eq!(unread_with(&pack, "\u{130}")?, Some('b'), "{dot:?}");
    }
    Ok(())
}

/// The pack of [`with_letters`] with a suffix repair of `ends` to `becomes`.
fn with_repair(ends: &str, becomes: &str) -> String {
    let repair = format!(
        "[[repairs.cut]]\nends = \"{ends}\"\nbecomes = \"{becomes}\"\nexamples = [[\"a\", \"a\"]]\n\n[[suffix]]\nrepair = \"cut\""
    );
    with_letters("i\u{307}", &["i"]).replace("[[suffix]]", &repair)
}

#[test]
fn the_dot_stays_exempt_when_a_suffix_repair_moves_it() -> Result<(), LoadError> {
    for becomes in ["i\u{307}", "i\u{307}ta", "tatai\u{307}"] {
        let pack = with_repair("ti\u{307}", becomes);
        assert_eq!(unread_with(&pack, "at\u{130}s")?, None, "{becomes:?}");
    }
    Ok(())
}

#[test]
fn a_suffix_repair_exempts_no_other_letter() -> Result<(), LoadError> {
    let cases = [
        (
            "ti\u{307}",
            "i\u{307}ta",
            "a\u{301}\u{307}t\u{130}s",
            '\u{307}',
        ),
        ("ta", "i\u{307}ta", "atas", '\u{307}'),
        ("ti\u{307}", "i\u{307}i\u{307}", "at\u{130}s", '\u{307}'),
        ("ti\u{307}", "i\u{307}ba", "at\u{130}s", 'b'),
    ];
    for (ends, becomes, text, letter) in cases {
        let pack = with_repair(ends, becomes);
        assert_eq!(
            unread_with(&pack, text)?,
            Some(letter),
            "{becomes:?} {text:?}"
        );
    }
    Ok(())
}

#[test]
fn selectors_and_inherent_vowels_report_nothing() -> Result<(), LoadError> {
    let marks = [
        '\u{180b}', '\u{180c}', '\u{180d}', '\u{180f}', '\u{17b4}', '\u{17b5}',
    ];
    for mark in marks {
        assert_eq!(unread(&format!("a{mark}"))?, None, "{mark:?}");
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
