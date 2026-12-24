//! Spelled words and spelled prefixes, with a synthetic pack.

use std::error::Error;

use edeng::{Input, Pack, Phonemizer, Sentence};
use edeng_testkit::check_linear;

const HEAD: &str = r#"schema = 1
min_engine = "0.1.0-alpha.1"
language = "x"
inventory_version = 1
licence = "x"
source = "x"
[inventory]
vowels = ["a", "e", "o"]
consonants = ["b", "d", "k", "t"]
[classes]
V = ["a", "o"]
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
[boundary.stress]
suffixes = []
min_vowels = 0
repeat = false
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
[[pass]]
type = "stress"
strategy = "suffix-final"
boundary = "stress"
unstressed = ["o"]
[[pass.example]]
word = "a"
out = "ˈa"
rule = "default"
[[data]]
file = "words.tsv"
licence = "x"
source = "x"
"#;

const SPELLING: &str = r#"[spelling]
group = 2
max_unsplit = 3
names = { b = ["b", "e"], d = ["d", "a"], k = ["k"], t = ["t", "e"] }
vowel_names = { a = ["", "a"] }
"#;

const WORDS: &[u8] = b"written\tsay\tnote\ntk\t/bo/\t\n";

type Outcome = Result<(), Box<dyn Error>>;

fn load(spelling: &str) -> Result<Phonemizer, edeng::LoadError> {
    let manifest = format!("{HEAD}{spelling}");
    let files = [("language.toml", manifest.as_bytes()), ("words.tsv", WORDS)];
    Phonemizer::from_pack(&Pack::new(&files))
}

fn say(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    texts.join(" ")
}

fn check(cases: &[(&str, &str)]) -> Outcome {
    let engine = load(SPELLING)?;
    for (text, want) in cases {
        assert_eq!(say(&engine, text), *want, "{text}");
    }
    Ok(())
}

#[test]
fn a_word_of_named_letters_is_spelled_with_primary_on_its_last_vowel() -> Outcome {
    check(&[
        ("bd", "bˌedˈa."),
        ("B", "bˈe."),
        ("k", "k."),
        ("ba", "bˈa."),
    ])
}

#[test]
fn a_long_word_is_cut_into_groups_from_the_front() -> Outcome {
    check(&[
        ("bdt", "bˌedˌatˈe."),
        ("bdtb", "bˌedˈatˌebˈe."),
        ("bdtbd", "bˌedˈatˌebˌedˈa."),
    ])
}

#[test]
fn a_word_list_entry_wins_over_spelling() -> Outcome {
    check(&[("tk", "bo.")])
}

#[test]
fn a_prefix_before_an_apostrophe_is_spelled_and_the_rest_ignores_lists() -> Outcome {
    check(&[("bd'o", "bˌedˈaˈo."), ("b'o", "bˈo."), ("o", "o.")])
}

#[test]
fn a_pack_without_the_section_spells_nothing() -> Outcome {
    assert_eq!(say(&load("")?, "bd"), "b.");
    Ok(())
}

#[test]
fn a_caller_respelling_is_spelled() -> Outcome {
    let engine = load(SPELLING)?;
    let list = engine.parse_lexicon("written\tsay\tnote\nxx\tbd\t\n");
    let engine = engine.with_lexicon(list.map_err(|errors| format!("{errors:?}"))?)?;
    assert_eq!(say(&engine, "xx"), "bˌedˈa.");
    Ok(())
}

#[test]
fn a_named_combining_mark_is_spelled() -> Outcome {
    let plain = say(&load(SPELLING)?, "bk");
    for (key, mark) in [("\\u0345", '\u{345}'), ("\\u094D", '\u{94d}')] {
        let names = format!("k = [\"k\"], \"{key}\" = [\"k\"]");
        let engine = load(&SPELLING.replace("k = [\"k\"]", &names))?;
        assert_eq!(say(&engine, &format!("b{mark}")), plain, "{key}");
    }
    Ok(())
}

const FAULTS: [(&str, &str, &str); 10] = [
    ("group = 2", "group = 0", "`group` is 0"),
    ("max_unsplit = 3", "max_unsplit = 1", "less than `group`"),
    ("k = [\"k\"]", "k = [\"z\"]", "bad sounds"),
    ("k = [\"k\"]", "k = []", "one or two"),
    ("k = [\"k\"]", "k = [\"k\", \"a\", \"a\"]", "one or two"),
    ("k = [\"k\"]", "k = [\"\"]", "no sounds"),
    ("k = [\"k\"]", "K = [\"k\"]", "not a letter"),
    ("k = [\"k\"]", "kk = [\"k\"]", "not a letter"),
    ("k = [\"k\"]", "k = [\"kkkkkkkkk\"]", "more than 8 phonemes"),
    ("a = [\"\", \"a\"]", "a = [\"\", \"z\"]", "bad sounds"),
];

fn rejected(from: &str, to: &str, want: &str) -> Outcome {
    let spelling = SPELLING.replace(from, to);
    let got = load(&spelling).err().ok_or(want)?.to_string();
    let source = format!("{HEAD}{spelling}");
    let at = source.lines().position(|line| line.contains(to));
    let place = format!("language.toml:{}:", at.ok_or(to)? + 1);
    assert!(got.contains(want), "{got}");
    assert!(got.contains(&place), "{got}");
    Ok(())
}

#[test]
fn a_faulty_section_is_rejected_with_its_line() -> Outcome {
    for (from, to, want) in FAULTS {
        rejected(from, to, want)?;
    }
    Ok(())
}

#[test]
fn a_very_long_word_is_spelled_in_linear_time() -> Outcome {
    let engine = load(SPELLING)?;
    let read = |text: &String| assert!(!say(&engine, text).is_empty());
    check_linear(16_000, |size| "b".repeat(size) + "'a", read)?;
    check_linear(16_000, |size| "bd'".repeat(size), read)?;
    check_linear(16_000, |size| "b".repeat(size), read)?;
    Ok(())
}
