//! Suffix endings: the stem is repaired, then read, then the ending is added.

use std::error::Error;

use edeng::{Input, LoadError, Phonemizer};

const PACK: &str = r#"
schema = 1
min_engine = "0.1.0"
language = "toy"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"

[inventory]
vowels = ["a", "e", "i", "o"]
consonants = ["b", "d", "k", "p", "s", "t", "z", "j"]

[classes]
V = ["a", "i", "o", "y"]
C = ["b", "d", "k", "p", "s", "t"]

[[pass]]
type = "letters"

[[pass.rule]]
match = "a"
right = ["@C", "e", "$"]
sounds = "e"
examples = [["ake", "ek"]]

[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]

[[pass.rule]]
match = "e"
right = ["$"]
sounds = ""
examples = [["be", "b"]]

[[pass.rule]]
match = "e"
sounds = "e"
examples = [["eb", "eb"]]

[[pass.rule]]
match = "i"
sounds = "i"
examples = [["i", "i"]]

[[pass.rule]]
match = "y"
sounds = "j"
examples = [["y", "j"]]

[[pass.rule]]
match = "b"
sounds = "b"
examples = [["b", "b"]]

[[pass.rule]]
match = "d"
sounds = "d"
examples = [["d", "d"]]

[[pass.rule]]
match = "k"
sounds = "k"
examples = [["k", "k"]]

[[pass.rule]]
match = "p"
sounds = "p"
examples = [["p", "p"]]

[[pass.rule]]
match = "s"
sounds = "s"
examples = [["s", "s"]]

[[pass.rule]]
match = "t"
sounds = "t"
examples = [["t", "t"]]

[[repairs.vowel]]
ends = "pp"
becomes = "p"
examples = [["tappo", "tapo"]]

[[repairs.vowel]]
ends = "i"
becomes = "y"
left = ["@C"]
examples = [["tio", "tjo"]]

[[repairs.vowel]]
ends = ""
becomes = "e"
left = ["^", "@C", "a", "k"]
examples = [["bako", "beko"]]

[[suffix]]
spelling = "o"
min_stem = 2
stem_needs = "@V"
repair = "vowel"
forms = [{ sounds = "o" }]
examples = [["tappo", "tapo"]]

[[suffix]]
spelling = "s"
min_stem = 3
stem_needs = "@V"
left = [["b", "e", "k", "t"]]
forms = [{ after = ["p", "t", "k"], sounds = "s" }, { sounds = "z" }]
examples = [["tabs", "tabz"]]
"#;

fn read(engine: &Phonemizer, word: &str) -> String {
    let spoken = engine.phonemize(&Input::text(word));
    let texts: String = spoken.sentences.into_iter().map(|s| s.text()).collect();
    texts.trim_end_matches('.').to_string()
}

fn readings(words: &[&str]) -> Result<Vec<String>, LoadError> {
    let engine = Phonemizer::from_toml_named("toy.toml", PACK)?;
    Ok(words.iter().map(|word| read(&engine, word)).collect())
}

fn fault(from: &str, to: &str) -> String {
    let source = PACK.replacen(from, to, 1);
    let loaded = Phonemizer::from_toml_named("toy.toml", &source);
    loaded.err().map(|e| e.to_string()).unwrap_or_default()
}

#[test]
fn the_first_repair_that_holds_changes_the_stem() -> Result<(), LoadError> {
    let found = readings(&["tappo", "bako", "tio", "tabo"])?;
    assert_eq!(found, ["tapo", "beko", "tjo", "tabo"]);
    Ok(())
}

#[test]
fn an_ending_is_voiced_by_the_last_sound_of_the_stem() -> Result<(), LoadError> {
    assert_eq!(readings(&["takes", "tabs"])?, ["teks", "tabz"]);
    Ok(())
}

#[test]
fn a_word_is_read_whole_when_no_ending_holds() -> Result<(), LoadError> {
    let found = readings(&["bs", "tas", "tais", "bbbo", "o"])?;
    assert_eq!(found, ["bs", "tas", "tais", "bbb", ""]);
    Ok(())
}

#[test]
fn a_trace_names_the_line_of_the_ending() -> Result<(), Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("toy.toml", PACK)?;
    let steps = engine.trace("tabs");
    let last = steps.last().ok_or("no step")?;
    let mut lines = PACK.lines().zip(1..).filter(|(l, _)| *l == "[[suffix]]");
    let line = lines.nth(1).map(|(_, number)| number);
    assert_eq!((&*last.pass, Some(last.line)), ("suffix", line));
    assert_eq!((&*last.input, &*last.output), ("s", "z"));
    Ok(())
}

#[test]
fn a_trace_keeps_every_letter_of_a_word_without_an_ending() -> Result<(), LoadError> {
    let engine = Phonemizer::from_toml_named("toy.toml", PACK)?;
    let steps = engine.trace("tab");
    let inputs: Vec<_> = steps.iter().map(|step| step.input.as_str()).collect();
    assert_eq!(inputs, ["t", "a", "b"]);
    Ok(())
}

#[test]
fn a_bad_ending_names_the_file_and_the_line() {
    let cases = [
        ("spelling = \"o\"", "spelling = \"\"", "`spelling` is empty"),
        (
            "stem_needs = \"@V\"",
            "stem_needs = \"@Q\"",
            "unknown class",
        ),
        ("repair = \"vowel\"", "repair = \"none\"", "unknown repair"),
        (
            "{ sounds = \"z\" }",
            "{ after = [\"b\"], sounds = \"z\" }",
            "`after`",
        ),
        ("after = [\"p\",", "after = [\"q\",", "unknown symbol"),
        ("after = [\"p\",", "after = [\"ˈa\",", "stress mark"),
        ("min_stem = 2", "min_stem = 0", "`min_stem` is 0"),
        (
            "forms = [{ sounds = \"o\" }]",
            "forms = [{ sounds = \"o\" }, { sounds = \"z\" }]",
            "only the last",
        ),
        ("forms = [{ sounds = \"o\" }]", "forms = []", "no form"),
        (
            "examples = [[\"tabs\", \"tabz\"]]",
            "examples = []",
            "no examples",
        ),
        (
            "ends = \"pp\"\nbecomes = \"p\"",
            "ends = \"\"\nbecomes = \"\"",
            "changes nothing",
        ),
    ];
    for (from, to, wanted) in cases {
        let found = fault(from, to);
        assert!(found.contains("toy.toml:"), "{found}");
        assert!(found.contains(wanted), "{wanted}: {found}");
    }
}

#[test]
fn a_bad_ending_is_reported_on_the_line_of_the_fault() {
    let cases = [
        ("spelling = \"o\"", "spelling = \"\""),
        ("min_stem = 2", "min_stem = 0"),
        ("repair = \"vowel\"", "repair = \"none\""),
    ];
    for (from, to) in cases {
        let before = PACK.split(from).next().unwrap_or_default();
        let line = before.matches('\n').count() + 1;
        let found = fault(from, to);
        assert!(found.contains(&format!("toy.toml:{line}:")), "{found}");
    }
}

#[test]
fn a_pack_with_too_many_endings_or_repairs_is_refused() {
    let repair = "[[repairs.vowel]]\nends = \"t\"\nbecomes = \"d\"\nexamples = [[\"a\", \"a\"]]\n";
    let suffix = "[[suffix]]\nspelling = \"a\"\nmin_stem = 1\nforms = [{ sounds = \"a\" }]\nexamples = [[\"a\", \"a\"]]\n";
    for (section, wanted) in [(repair, "repairs"), (suffix, "suffixes")] {
        let source = format!("{PACK}\n{}", section.repeat(64));
        let loaded = Phonemizer::from_toml_named("toy.toml", &source);
        let found = loaded.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(found.contains(&format!("more than 64 {wanted}")), "{found}");
    }
}

#[test]
fn suffixes_are_refused_with_suffix_final_stress() {
    let stress =
        "[[pass]]\ntype = \"stress\"\nstrategy = \"suffix-final\"\nboundary = \"stress\"\n\
                  [[pass.example]]\nword = \"a\"\nout = \"a\"\nrule = \"default\"\n\
                  [boundary.stress]\nsuffixes = [\"a\"]\nmin_vowels = 1\nrepeat = false\n";
    let source = format!("{PACK}\n{stress}");
    let loaded = Phonemizer::from_toml_named("toy.toml", &source);
    let found = loaded.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(found.contains("suffix-final"), "{found}");
}

#[test]
fn the_examples_of_endings_and_repairs_run_the_whole_chain() -> Result<(), LoadError> {
    let files = [("language.toml", PACK.as_bytes())];
    let (_, examples) = Phonemizer::from_pack_with_examples(&edeng::Pack::new(&files))?;
    let chain = examples.iter().filter(|e| e.rule.is_none());
    let words: Vec<_> = chain.map(|e| e.word.as_str()).collect();
    assert_eq!(words, ["tappo", "tabs", "tappo", "tio", "bako"]);
    Ok(())
}

#[test]
fn a_listed_word_does_not_count_as_read_by_a_suffix() -> Result<(), Box<dyn Error>> {
    let engine = with_lists("tabs\t/bat/\n", "takes\t/bat/\n")?;
    let found: Vec<_> = ["tabs", "takes"].map(|word| engine.sections(word)).into();
    assert_eq!(found, [Vec::<usize>::new(), Vec::new()]);
    assert!(!with_lists("tab\t/tib/\n", "")?.sections("tabs").is_empty());
    Ok(())
}

const CAMEL: &str = r#"[tokens]
joiners = "'"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = []
dashes = "-"
brackets = "()"
minus = ""
hyphen_minus = ""
minus_after = ""
lowercase_continues = true
camel_split = true
"#;

#[test]
fn a_whole_entry_that_a_caller_piece_vetoes_does_not_hide_a_suffix() -> Result<(), Box<dyn Error>> {
    let engine = with_sections(CAMEL, "tabtabs\t/bat/\n", "tab\t/tib/\n")?;
    assert!(!engine.sections("tabTabs").is_empty());
    let listed = with_sections(CAMEL, "tabtabs\t/bat/\n", "")?;
    assert_eq!(listed.sections("tabTabs"), Vec::<usize>::new());
    assert_eq!(listed.sections("tabTabs-a"), Vec::<usize>::new());
    let stemmed = with_sections(CAMEL, "tabit\t/bat/\n", "")?;
    assert!(!stemmed.sections("tabiTs").is_empty());
    Ok(())
}

#[test]
fn a_camel_case_hyphen_piece_takes_the_ending_of_its_listed_stem() -> Result<(), Box<dyn Error>> {
    let hyphens = CAMEL.replace("joiners = \"'\"", "joiners = \"-'\"");
    let hyphens = hyphens.replace("dashes = \"-\"", "dashes = \"\"");
    let engine = with_sections(&hyphens, "tabit\t/bat/\n", "")?;
    assert_eq!(read(&engine, "tabIts"), "bats");
    assert_eq!(read(&engine, "tabIts-a"), "batsa");
    Ok(())
}

/// The readings of `words` with `pack` as the word list of the pack and
/// `caller` as the caller list.
fn listed(pack: &str, caller: &str, words: &[&str]) -> Result<Vec<String>, Box<dyn Error>> {
    let engine = with_lists(pack, caller)?;
    Ok(words.iter().map(|word| read(&engine, word)).collect())
}

fn with_lists(pack: &str, caller: &str) -> Result<Phonemizer, Box<dyn Error>> {
    with_sections("", pack, caller)
}

/// [`with_lists`] with `sections` added to the pack.
fn with_sections(sections: &str, pack: &str, caller: &str) -> Result<Phonemizer, Box<dyn Error>> {
    let source = format!(
        "{PACK}{sections}\n[[data]]\nfile = \"words.tsv\"\nlicence = \"MIT\"\nsource = \"test\"\n"
    );
    let header = "written\tsay\tnote\n";
    let pack = format!("{header}{pack}");
    let files = [
        ("language.toml", source.as_bytes()),
        ("words.tsv", pack.as_bytes()),
    ];
    let engine = Phonemizer::from_pack(&edeng::Pack::new(&files))?;
    let caller = engine.parse_lexicon(&format!("{header}{caller}"));
    let caller = caller.map_err(|errors| format!("{errors:?}"))?;
    Ok(engine.with_lexicon(caller)?)
}

#[test]
fn a_listed_stem_takes_the_ending() -> Result<(), Box<dyn Error>> {
    let found = listed("tab\t/tib/\n", "", &["tabs", "Tabs", "TABS"])?;
    assert_eq!(found, ["tibz", "tibz", "tibz"]);
    Ok(())
}

#[test]
fn a_decomposed_stem_takes_the_ending_like_a_composed_one() -> Result<(), Box<dyn Error>> {
    let caller = "Béat\t/tib/\nÉbat\t/bit/\n";
    let composed = listed("", caller, &["Béats", "BÉATS", "Ébats"])?;
    let decomposed = listed(
        "",
        caller,
        &["Be\u{301}ats", "BE\u{301}ATS", "E\u{301}bats"],
    )?;
    assert_eq!(decomposed, composed);
    let ends: Vec<_> = composed.iter().step_by(2).collect();
    assert_eq!(ends, ["tibz", "bits"]);
    Ok(())
}

#[test]
fn a_stem_with_an_expanding_fold_keeps_its_capital() -> Result<(), Box<dyn Error>> {
    let fold = "\n[fold]\nalphabet = \"abdeikopstzj\"\nmap = { q = \"ta\" }\n";
    let engine = with_sections(fold, "", "Qat\t/tib/\n")?;
    assert_eq!(read(&engine, "Qats"), "tibz");
    Ok(())
}

#[test]
fn the_repaired_stem_is_the_one_looked_up() -> Result<(), Box<dyn Error>> {
    assert_eq!(listed("tap\t/tip/\n", "", &["tappo"])?, ["tipo"]);
    Ok(())
}

#[test]
fn the_ending_follows_the_last_sound_of_a_listed_stem() -> Result<(), Box<dyn Error>> {
    assert_eq!(listed("tab\t/tik/\n", "", &["tabs"])?, ["tiks"]);
    Ok(())
}

#[test]
fn a_listed_word_wins_over_a_listed_stem() -> Result<(), Box<dyn Error>> {
    let found = listed("tabs\t/bat/\n", "tab\t/tib/\n", &["tabs"])?;
    assert_eq!(found, ["bat"]);
    Ok(())
}

#[test]
fn a_caller_stem_wins_over_a_pack_stem() -> Result<(), Box<dyn Error>> {
    let found = listed("tab\t/bat/\n", "tab\t/tib/\n", &["tabs"])?;
    assert_eq!(found, ["tibz"]);
    Ok(())
}

#[test]
fn a_capital_stem_entry_takes_the_ending() -> Result<(), Box<dyn Error>> {
    let found = listed("Tab\t/tib/\n", "", &["Tabs", "tabs"])?;
    assert_eq!(found, ["tibz", "tabz"]);
    Ok(())
}

#[test]
fn a_stem_of_respelled_text_is_looked_up_in_the_pack() -> Result<(), Box<dyn Error>> {
    let found = listed("tab\t/tib/\n", "kab\ttabs\n", &["kab"])?;
    assert_eq!(found, ["tibz"]);
    Ok(())
}
