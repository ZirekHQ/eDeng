//! The `syllable-weight` stress strategy.

use std::error::Error;

use edeng::{Input, LoadError, Phonemizer};

const BASE: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
[inventory]
vowels = ["a", "aː"]
consonants = ["t"]
"#;

const LETTERS: &str = r#"[[pass]]
type = "letters"
[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
[[pass.rule]]
match = "o"
sounds = "aː"
examples = [["o", "aː"]]
[[pass.rule]]
match = "t"
sounds = "t"
examples = [["t", "t"]]
"#;

const STRESS: &str = r#"[[pass]]
type = "stress"
strategy = "syllable-weight"
long = ["aː"]
[[pass.example]]
word = "tatata"
out = "tˈatata"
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
fn a_final_superheavy_syllable_takes_the_stress() -> Result<(), LoadError> {
    assert_eq!(read("tatot")?, "tatˈaːt.");
    assert_eq!(read("tatatt")?, "tatˈatt.");
    assert_eq!(read("tatatot")?, "tatatˈaːt.");
    Ok(())
}

#[test]
fn a_word_of_two_light_or_heavy_syllables_stresses_the_first() -> Result<(), LoadError> {
    assert_eq!(read("tatat")?, "tˈatat.");
    assert_eq!(read("tato")?, "tˈataː.");
    assert_eq!(read("tata")?, "tˈata.");
    Ok(())
}

#[test]
fn a_heavy_penult_takes_the_stress() -> Result<(), LoadError> {
    assert_eq!(read("tatotat")?, "tatˈaːtat.");
    assert_eq!(read("tatatta")?, "tatˈatta.");
    assert_eq!(read("tatatotat")?, "tatatˈaːtat.");
    Ok(())
}

#[test]
fn a_light_penult_sends_the_stress_to_the_antepenult() -> Result<(), LoadError> {
    assert_eq!(read("tatata")?, "tˈatata.");
    assert_eq!(read("tatatata")?, "tatˈatata.");
    assert_eq!(read("totatat")?, "tˈaːtatat.");
    Ok(())
}

#[test]
fn a_word_of_one_syllable_or_none_is_marked_on_its_vowel_only() -> Result<(), LoadError> {
    assert_eq!(read("tot")?, "tˈaːt.");
    assert_eq!(read("a")?, "ˈa.");
    assert_eq!(read("t")?, "t.");
    Ok(())
}

#[test]
fn consonants_before_the_first_vowel_and_vowels_side_by_side_add_no_weight() -> Result<(), LoadError>
{
    assert_eq!(read("taat")?, "tˈaat.");
    assert_eq!(read("ttatat")?, "ttˈatat.");
    assert_eq!(read("atata")?, "ˈatata.");
    assert_eq!(read("atatta")?, "atˈatta.");
    assert_eq!(read("tatott")?, "tatˈaːtt.");
    Ok(())
}

#[test]
fn a_stress_mark_of_a_rule_gives_way_to_the_pass() -> Result<(), LoadError> {
    let marked = "[[pass.rule]]\nmatch = \"u\"\nsounds = \"ˈa\"\nexamples = [[\"u\", \"ˈa\"]]\n";
    let pack = format!("{BASE}{LETTERS}{marked}{STRESS}");
    let engine = Phonemizer::from_toml_named("x.toml", &pack)?;
    let out = engine.phonemize(&Input::text("tutatot"));
    let texts: Vec<String> = out.sentences.iter().map(|s| s.text()).collect();
    assert_eq!(texts, ["tatatˈaːt."]);
    Ok(())
}

fn replaced(from: &str, to: &str) -> String {
    STRESS.replace(from, to)
}

#[test]
fn a_faulty_syllable_weight_pass_is_rejected_with_its_line() -> Result<(), Box<dyn Error>> {
    let cases = [
        (replaced("long = [\"aː\"]\n", ""), "needs `long`"),
        (replaced("[\"aː\"]", "[]"), "`long` is empty"),
        (
            replaced("[\"aː\"]", "[\"t\"]"),
            "`t` in `long` is not a vowel",
        ),
        (
            replaced("long", "boundary = \"stress\"\nlong"),
            "`syllable-weight` takes no",
        ),
        (
            replaced("long", "unstressed = [\"ta\"]\nlong"),
            "`syllable-weight` takes no",
        ),
        (
            replaced("long", "reduced = [\"a\"]\nlong"),
            "`syllable-weight` takes no `reduced`",
        ),
        (
            replaced("syllable-weight", "first-full"),
            "`first-full` takes no `long`",
        ),
        (
            replaced("syllable-weight", "suffix-final"),
            "`suffix-final` takes no `long`",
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

#[test]
fn a_letters_pass_takes_no_long() {
    let letters = LETTERS.replace(
        "type = \"letters\"\n",
        "type = \"letters\"\nlong = [\"aː\"]\n",
    );
    let pack = format!("{BASE}{letters}");
    let got = Phonemizer::from_toml_named("x.toml", &pack).err();
    assert!(got.is_some_and(|e| e.to_string().contains("for a stress pass only")));
}
