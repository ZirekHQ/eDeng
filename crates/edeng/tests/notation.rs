//! A `[notation.<name>]` section shows the output in other symbols.

use std::error::Error;

use edeng::{Input, LoadError, Pack, Phonemizer};

const PACK: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"

[inventory]
vowels = ["a", "əʊ"]
consonants = ["k", "t"]

[tokens]
joiners = ""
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
rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
  { match = "o", sounds = "əʊ", examples = [["o", "əʊ"]] },
  { match = "k", sounds = "k", examples = [["k", "k"]] },
  { match = "t", sounds = "t", examples = [["t", "t"]] },
]

[[pass]]
type = "stress"
strategy = "first-full"
reduced = ["a"]

[[pass.example]]
word = "ko"
out = "kˈəʊ"
rule = "default"
"#;

const NEW: &str = r#"
[notation.new]
"a" = "ɑ"
"əʊ" = "əw"
"k" = "k"
"t" = "tʰ"
"#;

const NEW_LINE: usize = 47;

fn with(notation: &str) -> Result<Phonemizer, LoadError> {
    Phonemizer::from_toml_named("t.toml", &format!("{PACK}{notation}"))
}

fn plain(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(edeng::Sentence::text).collect()
}

fn shown(engine: &Phonemizer, name: &str, text: &str) -> Option<Vec<String>> {
    let notation = engine.notation(name)?;
    let out = engine.phonemize(&Input::text(text));
    Some(out.sentences.iter().map(|s| notation.text(s)).collect())
}

fn refused(from: &str, to: &str) -> Option<(String, usize, String)> {
    let error = with(&NEW.replacen(from, to, 1)).err()?;
    Some((error.file, error.line, error.message))
}

#[test]
fn a_named_notation_shows_its_symbols_and_keeps_stress_and_breaks() -> Result<(), LoadError> {
    let engine = with(NEW)?;
    let want = vec!["kˈəw tʰˈɑ,kˈɑtʰ tʰˈɑ?".to_string(), "tʰˈəw.".to_string()];
    assert_eq!(shown(&engine, "new", "ko ta, katTa? to."), Some(want));
    Ok(())
}

#[test]
fn the_phonemes_stay_in_the_inventory() -> Result<(), LoadError> {
    let engine = with(NEW)?;
    assert_eq!(plain(&engine, "ko ta."), ["kˈəʊ tˈa."]);
    let text = Input::text("ko, ta? kat.");
    assert_eq!(engine.phonemize(&text), with("")?.phonemize(&text));
    Ok(())
}

#[test]
fn a_name_the_pack_lacks_has_no_notation() -> Result<(), LoadError> {
    assert!(with(NEW)?.notation("old").is_none());
    assert!(with("")?.notation("new").is_none());
    Ok(())
}

#[test]
fn a_pack_can_have_several_notations() -> Result<(), LoadError> {
    let other = NEW.replace("new", "other").replace("əw", "o");
    let engine = with(&format!("{NEW}{other}"))?;
    assert_eq!(shown(&engine, "new", "ko."), Some(vec!["kˈəw.".into()]));
    assert_eq!(shown(&engine, "other", "ko."), Some(vec!["kˈo.".into()]));
    Ok(())
}

#[test]
fn two_symbols_may_share_one_written_form() -> Result<(), LoadError> {
    let engine = with(&NEW.replace("\"əw\"", "\"ɑ\""))?;
    assert_eq!(
        shown(&engine, "new", "ko ka."),
        Some(vec!["kˈɑ kˈɑ.".into()])
    );
    Ok(())
}

#[test]
fn an_empty_name_is_refused_by_line() {
    let message = "a notation has an empty name".to_string();
    for name in ["", " "] {
        let found = refused("notation.new", &format!("notation.\"{name}\""));
        assert_eq!(found, Some(("t.toml".into(), NEW_LINE, message.clone())));
    }
}

#[test]
fn a_missing_symbol_names_the_file_and_the_line_of_the_notation() {
    for (entry, symbol) in [("\"əʊ\" = \"əw\"\n", "əʊ"), ("\"t\" = \"tʰ\"\n", "t")] {
        let message = format!("notation `new` has no entry for the symbol `{symbol}`");
        assert_eq!(
            refused(entry, ""),
            Some(("t.toml".into(), NEW_LINE, message))
        );
    }
}

#[test]
fn an_entry_outside_the_inventory_is_refused_by_line() {
    let message = "notation `new` has an entry for `ψ`, which is not in the inventory";
    let found = refused("\"t\" =", "\"ψ\" = \"s\"\n\"t\" =");
    assert_eq!(found, Some(("t.toml".into(), NEW_LINE + 4, message.into())));
}

#[test]
fn a_written_form_that_would_change_the_text_around_it_is_refused_by_line() {
    let (long, wide) = ("a".repeat(17), "ɑ".repeat(9));
    for form in [
        "", " ", "ə w", "ˈə", "əˌ", "ə,", "ə.", "?", "!", &long, &wide,
    ] {
        let found = refused("\"əw\"", &format!("\"{form}\""));
        let place = found.map(|(file, line, _)| (file, line));
        assert_eq!(place, Some(("t.toml".into(), NEW_LINE + 2)), "{form:?}");
    }
}

#[test]
fn a_written_form_can_have_16_bytes() -> Result<(), LoadError> {
    let form = "ɑ".repeat(8);
    let engine = with(&NEW.replace("əw", &form))?;
    assert_eq!(
        shown(&engine, "new", "ko."),
        Some(vec![format!("kˈ{form}.")])
    );
    Ok(())
}

#[test]
fn the_first_fault_in_the_file_is_reported() {
    let forms = NEW.replace("\"ɑ\"", "\"\"").replace("\"əw\"", "\"\"");
    let entries = forms.replacen("\"a\" = \"\"\n", "", 1) + "\"a\" = \"\"\n";
    let sections = forms.replace("new", "z") + &forms.replace("new", "b");
    let line = |source: &str| with(source).err().map(|error| error.line);
    assert_eq!(line(&entries), Some(NEW_LINE + 1));
    assert_eq!(line(&sections), Some(NEW_LINE + 1));
}

#[test]
fn a_symbol_of_another_pack_is_written_unchanged() -> Result<(), LoadError> {
    let other = PACK.replace("[\"k\", \"t\"]", "[\"k\", \"s\"]").replace(
        "sounds = \"t\", examples = [[\"t\", \"t\"]]",
        "sounds = \"s\", examples = [[\"t\", \"s\"]]",
    );
    let other = Phonemizer::from_toml_named("other.toml", &other)?;
    let out = other.phonemize(&Input::text("to."));
    let engine = with(NEW)?;
    let notation = engine.notation("new");
    let shown = notation.map(|n| out.sentences.iter().map(|s| n.text(s)).collect::<Vec<_>>());
    assert_eq!(shown, Some(vec!["sˈəw.".into()]));
    Ok(())
}

#[test]
fn a_change_to_a_notation_keeps_the_inventory() -> Result<(), LoadError> {
    let (old, new) = (with(NEW)?, with(&NEW.replace("əw", "ou"))?);
    assert_eq!(old.inventory(), new.inventory());
    assert_eq!(old.inventory(), with("")?.inventory());
    Ok(())
}

#[test]
fn a_compiled_list_outlives_a_change_to_a_notation() -> Result<(), Box<dyn Error>> {
    let data = "\n[[data]]\nfile = \"words.tsv\"\nlicence = \"MIT\"\nsource = \"test\"\n";
    let list = "written\tsay\tnote\nkat\t/tˈəʊ/\t\n";
    let compiled = with(NEW)?
        .compile_lexicon(list)
        .map_err(|e| format!("{e:?}"))?;
    let manifest = format!("{PACK}{}{data}", NEW.replace("əw", "ou"));
    let files = [
        ("language.toml", manifest.as_bytes()),
        ("words.bin", compiled.as_slice()),
    ];
    let engine = Phonemizer::from_pack(&Pack::new(&files))?;
    assert_eq!(plain(&engine, "kat."), ["tˈəʊ."]);
    assert_eq!(shown(&engine, "new", "kat."), Some(vec!["tʰˈou.".into()]));
    Ok(())
}

#[test]
fn a_caller_list_is_written_in_inventory_symbols() -> Result<(), Box<dyn Error>> {
    let engine = with(NEW)?;
    assert!(engine
        .parse_lexicon("written\tsay\tnote\nkat\t/tˈəw/\t\n")
        .is_err());
    let list = engine.parse_lexicon("written\tsay\tnote\nkat\t/tˈəʊ/\t\n");
    let engine = engine.with_lexicon(list.map_err(|e| format!("{e:?}"))?)?;
    assert_eq!(shown(&engine, "new", "kat."), Some(vec!["tʰˈəw.".into()]));
    Ok(())
}
