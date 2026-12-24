//! Caller and pack word lists, on a synthetic pack.

use std::error::Error;

use edeng::{Input, LoadError, Pack, Phonemizer, Sentence};
use edeng_testkit::check_linear;

const PACK: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"
pass = [{ type = "letters", rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
  { match = "e", sounds = "e", examples = [["e", "e"]] },
  { match = "k", sounds = "k", examples = [["k", "k"]] },
  { match = "t", sounds = "t", examples = [["t", "t"]] },
] }]

[inventory]
vowels = ["a", "e"]
consonants = ["k", "t"]

[fold]
alphabet = "aektxz"
map = { q = "k" }

[tokens]
joiners = "-'"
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

[[data]]
file = "words.tsv"
licence = "MIT"
source = "test"
"#;

const PACK_WORDS: &str = "written\tsay\tnote\nz\t/ta kˈe/\n\nta\t/te/\tnote\n";

fn load(words: &[u8]) -> Result<Phonemizer, LoadError> {
    load_pack(PACK, words)
}

fn load_pack(pack: &str, words: &[u8]) -> Result<Phonemizer, LoadError> {
    let files: [(&str, &[u8]); 2] = [("language.toml", pack.as_bytes()), ("words.tsv", words)];
    Phonemizer::from_pack(&Pack::new(&files))
}

#[test]
fn a_declared_data_file_the_engine_does_not_read_is_refused() {
    let pack = PACK.replace("file = \"words.tsv\"", "file = \"word.tsv\"");
    let files: [(&str, &[u8]); 2] = [("language.toml", pack.as_bytes()), ("word.tsv", b"")];
    let error = Phonemizer::from_pack(&Pack::new(&files)).err();
    let error = error.map(|e| (e.file, e.line, e.message));
    let message = "`word.tsv` is not a data file the engine reads".to_string();
    assert_eq!(error, Some(("language.toml".to_string(), 39, message)));
}

/// The symbol for which `synthetic` refuses a list of an engine that also has
/// `p`.
fn refused(rows: &str) -> Result<Option<String>, Box<dyn Error>> {
    let pack = PACK.replace(r#"["k", "t"]"#, r#"["k", "p", "t"]"#);
    let richer = load_pack(&pack, PACK_WORDS.as_bytes())?;
    let list = richer.parse_lexicon(&source(rows));
    let list = list.map_err(|all| format!("{all:?}"))?;
    let error = synthetic()?.with_lexicon(list).err();
    Ok(error.map(|e| e.symbol))
}

#[test]
fn a_list_with_a_missing_symbol_is_refused() -> Result<(), Box<dyn Error>> {
    assert_eq!(refused("x\t/ta/\nxx\t/pa/\n")?, Some("p".into()));
    Ok(())
}

#[test]
fn a_list_of_another_engine_with_known_symbols_is_read() -> Result<(), Box<dyn Error>> {
    assert_eq!(refused("x\t/ta/\n")?, None);
    let list = synthetic()?.parse_lexicon(&source("x\t/ke/\n"));
    let list = list.map_err(|all| format!("{all:?}"))?;
    assert_eq!(say(&synthetic()?.with_lexicon(list)?, "x"), "ke.");
    Ok(())
}

#[test]
fn a_list_of_another_engine_with_a_lost_letter_is_refused() -> Result<(), Box<dyn Error>> {
    let richer = PACK.replace("q = \"k\"", "q = \"k\", \"ß\" = \"k\"");
    let richer = load_pack(&richer, PACK_WORDS.as_bytes())?;
    assert!(synthetic()?.parse_lexicon(&source("x\tßa\n")).is_err());
    let list = richer.parse_lexicon(&source("x\tßa\n"));
    let list = list.map_err(|all| format!("{all:?}"))?;
    let lost = synthetic()?.with_lexicon(list).err().map(|e| e.symbol);
    assert_eq!(lost, Some("ß".to_owned()));
    Ok(())
}

const UNLESS_FINAL: &str = r#"] }, { type = "stress", strategy = "suffix-final", boundary = "stress",
  unless_final = ["ta"], example = [{ word = "ka", out = "kˈa", rule = "default" }] }]

[classes]
V = ["a", "e"]

[boundary.stress]
suffixes = ["e"]
min_vowels = 2
repeat = false
"#;

#[test]
fn a_respelling_of_several_words_is_not_clause_final() -> Result<(), Box<dyn Error>> {
    let pack = PACK.replace("] }]\n", UNLESS_FINAL);
    let engine = load_pack(&pack, b"written\tsay\tnote\n")?;
    assert_eq!(say(&engine, "ta"), "tˈa.");
    let list = engine.parse_lexicon(&source("x\tka ta\n"));
    let list = list.map_err(|all| format!("{all:?}"))?;
    assert_eq!(say(&engine.with_lexicon(list)?, "x"), "kˈa ta.");
    Ok(())
}

#[test]
fn a_respelling_of_one_word_and_a_mark_stays_clause_final() -> Result<(), Box<dyn Error>> {
    let pack = PACK.replace("] }]\n", UNLESS_FINAL);
    let engine = load_pack(&pack, b"written\tsay\tnote\n")?;
    let list = engine.parse_lexicon(&source("x\t! ta\n"));
    let list = list.map_err(|all| format!("{all:?}"))?;
    assert_eq!(say(&engine.with_lexicon(list)?, "x"), "tˈa.");
    Ok(())
}

fn synthetic() -> Result<Phonemizer, LoadError> {
    load(PACK_WORDS.as_bytes())
}

fn say(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

fn source(rows: &str) -> String {
    format!("written\tsay\tnote\n{rows}")
}

fn with(rows: &str, text: &str) -> Result<String, Box<dyn Error>> {
    let engine = synthetic()?;
    let lexicon = engine.parse_lexicon(&source(rows));
    let lexicon = lexicon.map_err(|all| format!("{all:?}"))?;
    Ok(say(&engine.with_lexicon(lexicon)?, text))
}

fn bad_lines(rows: &str) -> Result<Vec<usize>, LoadError> {
    let errors = synthetic()?.parse_lexicon(&source(rows)).err();
    Ok(errors.into_iter().flatten().map(|e| e.line).collect())
}

#[test]
fn every_bad_ipa_line_is_reported() -> Result<(), LoadError> {
    let errors = synthetic()?
        .parse_lexicon("written\tsay\tnote\nx\t/ψ/\ny\t/ˈt/\n")
        .err();
    let lines = errors.map(|all| all.iter().map(|e| e.line).collect::<Vec<_>>());
    assert_eq!(lines, Some(vec![2, 3]));
    Ok(())
}

#[test]
fn a_capital_matches_that_spelling_only() -> Result<(), Box<dyn Error>> {
    assert_eq!(with("Ka\tee\n", "Ka ka KA")?, "ee ka ka.");
    Ok(())
}

#[test]
fn a_lowercase_entry_matches_any_case_by_folded_form() -> Result<(), Box<dyn Error>> {
    assert_eq!(with("ka\tee\n", "ka KA qa kak")?, "ee ee ee kak.");
    Ok(())
}

#[test]
fn the_caller_list_wins_over_the_pack_list() -> Result<(), Box<dyn Error>> {
    assert_eq!(say(&synthetic()?, "ta"), "te.");
    assert_eq!(with("ta\tee\n", "ta")?, "ee.");
    Ok(())
}

#[test]
fn hyphen_and_camel_parts_use_both_lists() -> Result<(), Box<dyn Error>> {
    assert_eq!(with("ka\tee\n", "ak-ka-ta")?, "akeete.");
    assert_eq!(with("ka\tee\n", "akKa")?, "ak ee.");
    Ok(())
}

#[test]
fn the_whole_token_is_looked_up_before_its_parts() -> Result<(), Box<dyn Error>> {
    assert_eq!(with("akKa\tt\nka\tee\n", "akKa")?, "t.");
    Ok(())
}

#[test]
fn a_pack_entry_for_the_whole_token_wins_over_its_camel_parts() -> Result<(), Box<dyn Error>> {
    let engine = load(source("akka\t/t/\n").as_bytes())?;
    assert_eq!(say(&engine, "akKa AkKa akka"), "t t t.");
    assert_eq!(say(&engine, "ak-ka"), "akka.");
    Ok(())
}

#[test]
fn a_caller_entry_for_a_part_wins_over_a_pack_entry_for_the_token() -> Result<(), Box<dyn Error>> {
    let engine = load(source("akka\t/t/\n").as_bytes())?;
    let lexicon = engine.parse_lexicon(&source("ka\tee\n"));
    let lexicon = lexicon.map_err(|all| format!("{all:?}"))?;
    assert_eq!(say(&engine.with_lexicon(lexicon)?, "akKa"), "ak ee.");
    Ok(())
}

/// `text` read with `akka` in the pack list and `caller` as the caller list.
fn beside_akka(caller: &str, text: &str) -> Result<String, Box<dyn Error>> {
    let engine = load(source("akka\t/t/\n").as_bytes())?;
    let lexicon = engine.parse_lexicon(&source(caller));
    let lexicon = lexicon.map_err(|all| format!("{all:?}"))?;
    Ok(say(&engine.with_lexicon(lexicon)?, text))
}

#[test]
fn a_pack_entry_for_a_hyphen_piece_wins_over_its_camel_parts() -> Result<(), Box<dyn Error>> {
    assert_eq!(beside_akka("", "akKa-e e-akKa")?, "te et.");
    assert_eq!(beside_akka("", "akKa-eK")?, "te k.");
    Ok(())
}

#[test]
fn a_camel_case_hyphen_piece_keeps_the_parts_of_its_entry() -> Result<(), Box<dyn Error>> {
    let engine = load(source("akka\t/ta kˈe/\n").as_bytes())?;
    assert_eq!(say(&engine, "a-akKa-a"), "ata kˈea.");
    Ok(())
}

#[test]
fn a_caller_entry_for_a_hyphen_piece_wins_over_its_camel_parts() -> Result<(), Box<dyn Error>> {
    assert_eq!(with("akKa\tt\nka\tee\n", "akKa-e")?, "te.");
    Ok(())
}

#[test]
fn a_caller_entry_for_a_camel_part_counts_in_its_hyphen_piece_only() -> Result<(), Box<dyn Error>> {
    assert_eq!(beside_akka("ka\tee\n", "akKa-e")?, "ak eee.");
    assert_eq!(beside_akka("ta\tee\n", "akKa-ta")?, "tee.");
    Ok(())
}

#[test]
fn ipa_with_spaces_is_one_part_per_group() -> Result<(), LoadError> {
    let engine = synthetic()?;
    let out = engine.phonemize(&Input::text("a-z-a"));
    let words = out.sentences.iter().flat_map(|s| &s.clauses);
    let parts: Vec<usize> = words
        .flat_map(|c| &c.words)
        .map(|w| w.parts.len())
        .collect();
    assert_eq!(parts, [2]);
    assert_eq!(say(&engine, "a-z-a"), "ata kˈea.");
    Ok(())
}

#[test]
fn a_respelling_uses_pack_phonemes_and_no_other_entry() -> Result<(), Box<dyn Error>> {
    assert_eq!(with("x\tz\n", "x")?, "ta kˈe.");
    assert_eq!(with("x\tka\nka\tee\n", "x")?, "ka.");
    let words = "written\tsay\tnote\nz\tee\nx\tz\n";
    assert_eq!(say(&load(words.as_bytes())?, "x"), ".");
    Ok(())
}

#[test]
fn a_listed_camel_case_word_in_a_respelling_says_its_entry() -> Result<(), Box<dyn Error>> {
    assert_eq!(beside_akka("x\takKa\n", "x")?, "t.");
    assert_eq!(beside_akka("x\takKa-e e-akKa\n", "x")?, "te et.");
    Ok(())
}

#[test]
fn an_unlisted_camel_case_word_in_a_respelling_reads_part_by_part() -> Result<(), Box<dyn Error>> {
    assert_eq!(beside_akka("x\takTa\n", "x")?, "ak ta.");
    assert_eq!(beside_akka("x\takTa-akKa\n", "x")?, "ak tat.");
    Ok(())
}

#[test]
fn a_camel_case_word_in_a_respelling_follows_no_second_respelling() -> Result<(), Box<dyn Error>> {
    let engine = load(source("akka\tee\nx\takKa\n").as_bytes())?;
    assert_eq!(say(&engine, "akKa"), "ee.");
    assert_eq!(say(&engine, "x"), "ak ka.");
    Ok(())
}

#[test]
fn every_faulty_line_is_reported() -> Result<(), LoadError> {
    let rows = "a k\ta\nk1\ta\nk\n\nt\t \ne\ta\tn\tmore\nka\ta\nka\te\nß\ta\nta\t//\n";
    assert_eq!(bad_lines(rows)?, [2, 3, 4, 6, 7, 9, 10, 11]);
    Ok(())
}

#[test]
fn fields_have_a_length_limit() -> Result<(), LoadError> {
    let (written, say) = ("a".repeat(64), "a".repeat(128));
    assert_eq!(bad_lines(&format!("{written}\t{say}\n"))?, [0; 0]);
    assert_eq!(bad_lines(&format!("{written}a\ta\n"))?, [2]);
    assert_eq!(bad_lines(&format!("a\t{say}a\n"))?, [2]);
    Ok(())
}

#[test]
fn the_header_is_required() -> Result<(), LoadError> {
    let errors = synthetic()?.parse_lexicon("ka\tee\n").err();
    let lines = errors.map(|all| all.iter().map(|e| e.line).collect::<Vec<_>>());
    assert_eq!(lines, Some(vec![1]));
    Ok(())
}

#[test]
fn an_unterminated_or_silent_say_is_rejected() -> Result<(), LoadError> {
    let rows = "a\t/a\nk\t/\nt\t3\ne\t' -\nka\t/a/ \n";
    assert_eq!(bad_lines(rows)?, [2, 3, 4, 5, 6]);
    Ok(())
}

#[test]
fn a_letter_the_pack_drops_is_rejected() -> Result<(), LoadError> {
    assert_eq!(bad_lines("kaß\ta\nkKß\ta\nk\u{301}ß\ta\n")?, [2, 3, 4]);
    Ok(())
}

#[test]
fn a_mark_cannot_start_a_word_or_a_joined_part() -> Result<(), LoadError> {
    let pack = PACK.replace("[fold]\nalphabet = \"aektxz\"\nmap = { q = \"k\" }\n", "");
    let engine = load_pack(&pack, b"written\tsay\tnote\n")?;
    let bad = |rows: &str| {
        let errors = engine.parse_lexicon(&source(rows)).err();
        let lines = errors.into_iter().flatten().map(|e| e.line);
        lines.collect::<Vec<_>>()
    };
    assert_eq!(bad("\u{345}a\tt\nk'\u{345}a\tt\n"), [2, 3]);
    assert_eq!(bad("a\u{345}\tt\n"), [0; 0]);
    Ok(())
}

#[test]
fn a_respelling_that_loses_content_is_rejected() -> Result<(), LoadError> {
    let rows = "a\t /sɪl/\ne\tka 3\nk\tkaß\nt\ta/e\n";
    assert_eq!(bad_lines(rows)?, [2, 3, 4, 5]);
    Ok(())
}

#[test]
fn a_respelling_keeps_punctuation_and_folded_characters() -> Result<(), LoadError> {
    assert_eq!(bad_lines("a\tka, 'qe'-ta!\n")?, [0; 0]);
    Ok(())
}

#[test]
fn a_faulty_pack_list_names_its_file_and_line() {
    let faults: [&[u8]; 2] = [
        b"written\tsay\tnote\nk\t/x/\n",
        b"written\tsay\tnote\n\xff\n",
    ];
    for words in faults {
        let error = load(words).err().map(|e| (e.file, e.line));
        assert_eq!(error, Some(("words.tsv".to_string(), 2)));
    }
}

#[test]
fn a_declared_word_list_must_be_in_the_pack() {
    let files: [(&str, &[u8]); 1] = [("language.toml", PACK.as_bytes())];
    let error = Phonemizer::from_pack(&Pack::new(&files)).err();
    assert_eq!(error.map(|e| e.file), Some("words.tsv".to_string()));
}

#[test]
fn a_faulty_list_fails_the_helper() {
    assert!(with("x\t\n", "x").is_err());
}

#[test]
fn many_listed_words_are_read_in_linear_time() -> Result<(), Box<dyn Error>> {
    let rows = format!("a\t{}\n", "ka ".repeat(42));
    let read = |text: &String| assert!(with(&rows, text).is_ok());
    for unit in ["a ", "a-", "aA"] {
        check_linear(4_800, |size| unit.repeat(size), read)
            .map_err(|error| format!("{unit:?}: {error}"))?;
    }
    Ok(())
}
