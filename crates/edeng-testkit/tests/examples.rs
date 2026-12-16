//! Which examples of a pack pass, and how a failing one is reported.

use std::error::Error;

use edeng::{Input, LoadError, Pack, Phonemizer, Sentence};
use edeng_testkit::{run_examples, Report};

const HEAD: &str = r#"schema = 1
min_engine = "0.1.0"
language = "toy"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"

[inventory]
vowels = ["a", "o"]
consonants = ["k", "s", "t"]

[classes]
V = ["a", "o"]

[boundary.context]
suffixes = ["o"]
min_vowels = 1
repeat = false

[tokens]
joiners = "-"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = ["..."]
dashes = "–"
brackets = "()"
minus = "−"
hyphen_minus = "-"
minus_after = "("
lowercase_continues = true
camel_split = true

[[pass]]
type = "letters"
"#;

fn rule(pattern: &str, sounds: &str, word: &str, out: &str) -> String {
    format!("[[pass.rule]]\nmatch = \"{pattern}\"\nsounds = \"{sounds}\"\nexamples = [[\"{word}\", \"{out}\"]]\n")
}

fn chain(text: &str, out: &str) -> String {
    format!("[[example]]\ntext = \"{text}\"\nout = \"{out}\"\n")
}

fn run(body: &str) -> Result<Report, LoadError> {
    let source = format!("{HEAD}{body}");
    let files = [("language.toml", source.as_bytes())];
    run_examples(&Pack::new(&files))
}

fn line_of(body: &str, needle: &str) -> usize {
    let source = format!("{HEAD}{body}");
    let found = source.lines().position(|line| line.contains(needle));
    found.map_or(0, |index| index + 1)
}

fn found(report: &Report) -> Vec<(usize, &str, &str, &str, bool)> {
    let failures = report.failures.iter();
    failures
        .map(|f| (f.line, &*f.word, &*f.expected, &*f.got, f.fired))
        .collect()
}

#[test]
fn an_example_fails_when_its_rule_does_not_fire() -> Result<(), Box<dyn Error>> {
    let body = rule("a", "a", "aa", "o") + &rule("aa", "o", "aa", "o");
    let report = run(&body)?;
    let line = line_of(&body, "examples");
    assert_eq!(report.checked, 2);
    assert_eq!(found(&report), [(line, "aa", "o", "o", false)]);
    Ok(())
}

#[test]
fn a_suffix_or_repair_example_fails_when_its_section_is_not_used() -> Result<(), Box<dyn Error>> {
    let suffix = "[[suffix]]\nspelling = \"s\"\nmin_stem = 1\nrepair = \"r\"\n\
                  forms = [{ sounds = \"s\" }]\nexamples = [[\"a\", \"a.\"]]\n";
    let repair = "[[repairs.r]]\nends = \"k\"\nbecomes = \"t\"\nexamples = [[\"as\", \"as.\"]]\n";
    let body = rule("a", "a", "a", "a") + &rule("s", "s", "s", "s") + suffix + repair;
    let report = run(&body)?;
    let lines = [
        line_of(&body, "[[\"a\", \"a.\"]]"),
        line_of(&body, "[[\"as\", \"as.\"]]"),
    ];
    let wanted = [
        (lines[0], "a", "a.", "a.", false),
        (lines[1], "as", "as.", "as.", false),
    ];
    assert_eq!(found(&report), wanted);
    Ok(())
}

#[test]
fn a_wrong_output_fails_although_the_rule_fired() -> Result<(), Box<dyn Error>> {
    let body = rule("a", "a", "a", "o");
    let report = run(&body)?;
    let line = line_of(&body, "examples");
    assert_eq!(found(&report), [(line, "a", "o", "a", true)]);
    let file = report.failures.first().map(|f| f.file.as_str());
    assert_eq!(file, Some("language.toml"));
    Ok(())
}

#[test]
fn a_rule_that_repeats_an_earlier_condition_never_fires() -> Result<(), Box<dyn Error>> {
    let body = rule("a", "a", "a", "a") + &rule("a", "a", "a", "a");
    let report = run(&body)?;
    let fired: Vec<bool> = report.failures.iter().map(|f| f.fired).collect();
    assert_eq!(fired, [false]);
    Ok(())
}

#[test]
fn a_rule_is_not_mistaken_for_its_neighbour_on_the_same_line() -> Result<(), Box<dyn Error>> {
    let body = "rule = [{ match = \"a\", sounds = \"o\", examples = [[\"aa\", \"o\"]] }, { match = \"aa\", sounds = \"o\", examples = [[\"aa\", \"o\"]] }]\n";
    let report = run(body)?;
    let line = line_of(body, "rule = [");
    assert_eq!(report.checked, 2);
    assert_eq!(found(&report), [(line, "aa", "o", "o", false)]);
    Ok(())
}

fn toy(body: &str) -> Result<Phonemizer, LoadError> {
    Phonemizer::from_toml_named("language.toml", &format!("{HEAD}{body}"))
}

#[test]
fn a_pass_reads_camel_parts_as_phonemize_does() -> Result<(), Box<dyn Error>> {
    let engine = toy(&rule("a", "a", "a", "a"))?;
    let out = engine.phonemize(&Input::text("aA-a"));
    let written: String = out.sentences.iter().map(Sentence::text).collect();
    let run = engine.run_pass(0, "aA-a");
    assert_eq!(run.output, "a aa");
    assert_eq!(written, format!("{}.", run.output));
    Ok(())
}

#[test]
fn an_unknown_pass_writes_nothing() -> Result<(), Box<dyn Error>> {
    let engine = toy(&rule("a", "a", "a", "a"))?;
    let run = engine.run_pass(1, "a");
    assert_eq!((run.output.as_str(), run.fired.len()), ("", 0));
    Ok(())
}

#[test]
fn a_scoped_rule_sees_the_context_boundary_of_the_engine() -> Result<(), Box<dyn Error>> {
    let scoped = "[[pass.rule]]\nmatch = \"k\"\nright = [\"o\"]\nscope = \"context\"\nsounds = \"s\"\nexamples = [[\"koo\", \"soo\"], [\"ko-a\", \"ka\"]]\n";
    let body = scoped.to_string()
        + &rule("k", "k", "ko", "ko")
        + &rule("o", "o", "o", "o")
        + &rule("a", "a", "a", "a");
    let report = run(&body)?;
    let got: Vec<&str> = report.failures.iter().map(|f| f.got.as_str()).collect();
    assert_eq!((report.checked, got), (5, vec!["koa"]));
    Ok(())
}

#[test]
fn a_chain_example_reads_the_whole_text() -> Result<(), Box<dyn Error>> {
    let body = rule("a", "ˈa", "A", "ˈa") + &chain("a, a. A", "ˈa,ˈa. ˈa.");
    let report = run(&body)?;
    assert_eq!((report.checked, found(&report)), (2, Vec::new()));
    Ok(())
}

#[test]
fn a_wrong_chain_example_is_reported_by_line() -> Result<(), Box<dyn Error>> {
    let body = rule("a", "a", "a", "a") + &chain("a a", "aa.");
    let report = run(&body)?;
    let line = line_of(&body, "[[example]]");
    assert_eq!(found(&report), [(line, "a a", "aa.", "a a.", true)]);
    Ok(())
}

#[test]
fn an_empty_chain_example_is_rejected_by_line() {
    for (text, out, needle) in [(" ", "a.", "text = "), ("a", "", "out = ")] {
        let body = rule("a", "a", "a", "a") + &chain(text, out);
        let line = run(&body).err().map(|error| error.line);
        assert_eq!(line, Some(line_of(&body, needle)));
    }
}
