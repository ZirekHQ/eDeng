//! Acronyms, with a synthetic pack.

use std::error::Error;
use std::time::{Duration, Instant};

use edeng::{Input, LoadError, Pack, Phonemizer, Sentence};

const HEAD: &str = r#"schema = 1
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
[[data]]
file = "words.tsv"
licence = "x"
source = "x"
[spelling]
group = 3
max_unsplit = 4
names = { b = ["b", "e"], d = ["d", "a"] }
vowel_names = { a = ["", "a"] }
"#;

const ACRONYM: &str = r#"[acronym]
min = 2
max = 3
lowercase_over = 1
"#;

const WORDS: &[u8] = b"written\tsay\tnote\nda\t/bo/\t\n";

type Outcome = Result<(), Box<dyn Error>>;

fn load(acronym: &str) -> Result<Phonemizer, LoadError> {
    from_manifest(&format!("{HEAD}{acronym}"))
}

fn from_manifest(manifest: &str) -> Result<Phonemizer, LoadError> {
    let files = [("language.toml", manifest.as_bytes()), ("words.tsv", WORDS)];
    Phonemizer::from_pack(&Pack::new(&files))
}

fn say(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    texts.join(" ")
}

fn check(engine: &Phonemizer, cases: &[(&str, &str)]) {
    for (text, want) in cases {
        assert_eq!(say(engine, text), *want, "{text}");
    }
}

#[test]
fn capitals_in_lowercase_text_are_spelled_with_vowel_names() -> Outcome {
    let cases = [
        ("BA o o", "bˌeˈa o o."),
        ("BA o", "ba o."),
        ("Ba o o", "ba o o."),
        ("BA BA o o", "ba ba o o."),
    ];
    check(&load(ACRONYM)?, &cases);
    Ok(())
}

#[test]
fn each_clause_is_judged_by_its_own_words() -> Outcome {
    let cases = [("BA, o o", "ba,o o."), ("o o, BA o o", "o o,bˌeˈa o o.")];
    check(&load(ACRONYM)?, &cases);
    Ok(())
}

#[test]
fn an_acronym_wins_over_the_pack_word_list() -> Outcome {
    let cases = [("da", "bo."), ("DA o o", "dˌaˈa o o.")];
    check(&load(ACRONYM)?, &cases);
    Ok(())
}

#[test]
fn a_caller_entry_wins_over_an_acronym() -> Outcome {
    let engine = load(ACRONYM)?;
    let list = engine.parse_lexicon("written\tsay\tnote\nBA\t/bo/\t\n");
    let list = list.map_err(|errors| format!("{errors:?}"))?;
    check(&engine.with_lexicon(list)?, &[("BA o o", "bo o o.")]);
    Ok(())
}

#[test]
fn a_pack_without_the_section_reads_no_acronyms() -> Outcome {
    check(&load("")?, &[("BA o o", "ba o o.")]);
    Ok(())
}

fn rejected(manifest: &str, faulty: &str, want: &str) -> Outcome {
    let got = from_manifest(manifest).err().ok_or(want)?.to_string();
    let at = manifest.lines().position(|line| line == faulty);
    let place = format!("language.toml:{}:", at.ok_or(faulty)? + 1);
    assert!(got.contains(want), "{got}");
    assert!(got.contains(&place), "{got}");
    Ok(())
}

#[test]
fn a_faulty_section_is_rejected_with_its_line() -> Outcome {
    let cases = [
        ("min = 2", "min = 0", "`min` is 0"),
        ("max = 3", "max = 1", "`max` is less than `min`"),
    ];
    for (from, to, want) in cases {
        let section = ACRONYM.replace(from, to);
        rejected(&format!("{HEAD}{section}"), to, want)?;
    }
    Ok(())
}

#[test]
fn a_section_without_spelling_is_rejected_with_its_line() -> Outcome {
    let (head, _) = HEAD.split_once("[spelling]").ok_or("no spelling")?;
    let manifest = format!("{head}{ACRONYM}");
    rejected(&manifest, "min = 2", "`[acronym]` needs `[spelling]`")
}

#[test]
fn a_very_long_clause_is_judged_in_linear_time() -> Outcome {
    let engine = load(ACRONYM)?;
    let start = Instant::now();
    let text = "BA o o ".repeat(50_000);
    assert!(say(&engine, &text).starts_with("bˌeˈa o o "));
    assert!(start.elapsed() < Duration::from_secs(10));
    Ok(())
}
