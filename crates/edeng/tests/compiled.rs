//! Compiled pack word lists, on a synthetic pack.

mod synthetic;

use std::error::Error;

use edeng::{Input, LoadError, Phonemization, Phonemizer};
use synthetic::{compile, compiled, load, manifest, parsed, source, MANIFEST};

const ROWS: &str = "AK\t/ak/\nta\t/tˈa te/\nke\tta ta\nk'a\t/ka/\n";

const TEXTS: [&str; 11] = [
    "AK", "ak", "Ak", "ta", "TA", "ke", "k'a", "k’a", "ta-ke", "keTa", "xx",
];

fn read(engine: &Phonemizer) -> Vec<Phonemization> {
    let texts = TEXTS.iter().map(|text| Input::text(*text));
    texts.map(|input| engine.phonemize(&input)).collect()
}

fn refusal(result: Result<Phonemizer, LoadError>) -> Option<(String, u64, String)> {
    let error = result.err()?;
    let line = u64::try_from(error.line).unwrap_or_default();
    Some((error.file, line, error.message))
}

#[test]
fn a_compiled_list_reads_like_its_source() -> Result<(), Box<dyn Error>> {
    assert_eq!(read(&compiled(ROWS)?), read(&parsed(ROWS)?));
    assert_ne!(read(&compiled(ROWS)?), read(&parsed("")?));
    Ok(())
}

#[test]
fn equal_input_gives_equal_bytes() -> Result<(), Box<dyn Error>> {
    assert_eq!(compile(&source(ROWS))?, compile(&source(ROWS))?);
    Ok(())
}

#[test]
fn a_bom_and_crlf_change_nothing() -> Result<(), Box<dyn Error>> {
    let windows = format!("\u{feff}{}", source(ROWS).replace('\n', "\r\n"));
    assert_eq!(compile(&windows)?, compile(&source(ROWS))?);
    Ok(())
}

#[test]
fn a_header_alone_compiles_to_an_empty_list() -> Result<(), Box<dyn Error>> {
    assert_eq!(read(&compiled("")?), read(&parsed("")?));
    Ok(())
}

#[test]
fn a_caller_list_wins_over_a_compiled_list() -> Result<(), Box<dyn Error>> {
    let engine = compiled(ROWS)?;
    let list = engine.parse_lexicon(&source("ta\t/ka/\n"));
    let list = list.map_err(|all| format!("{all:?}"))?;
    let engine = engine.with_lexicon(list)?;
    let out = engine.phonemize(&Input::text("ta"));
    let said: String = out.sentences.iter().map(edeng::Sentence::text).collect();
    assert_eq!(said, "ka.");
    Ok(())
}

#[test]
fn a_faulty_source_reports_every_line() -> Result<(), Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", &manifest())?;
    let faulty = source("ta\t/ψ/\nta\tta\nta\tta\n");
    let parsed = engine.parse_lexicon(&faulty).err();
    assert!(parsed.as_ref().is_some_and(|errors| errors.len() == 2));
    assert_eq!(engine.compile_lexicon(&faulty).err(), parsed);
    Ok(())
}

#[test]
fn a_pack_with_both_files_does_not_load() -> Result<(), Box<dyn Error>> {
    let bytes = compile(&source(ROWS))?;
    let text = source(ROWS);
    let files: [(&str, &[u8]); 2] = [("words.tsv", text.as_bytes()), ("words.bin", &bytes)];
    let message = "the pack holds both words.tsv and words.bin".to_string();
    let expected = Some(("words.bin".to_string(), 1, message));
    assert_eq!(refusal(load(&manifest(), &files)), expected);
    Ok(())
}

#[test]
fn a_new_inventory_symbol_refuses_an_old_file() -> Result<(), Box<dyn Error>> {
    let bytes = compile(&source(ROWS))?;
    let richer = manifest().replace(r#"["k", "t"]"#, r#"["k", "t", "tʰ"]"#);
    let message = "compiled for another fold table or inventory; compile it again";
    let expected = Some(("words.bin".to_string(), 1, message.to_string()));
    assert_eq!(refusal(load(&richer, &[("words.bin", &bytes)])), expected);
    Ok(())
}

/// Every truncation of `good`, and every change of one byte of it: all of its
/// bits, or its lowest.
fn damaged(good: &[u8]) -> impl Iterator<Item = Vec<u8>> + '_ {
    let cut = (0..good.len()).map(|end| good.iter().copied().take(end).collect());
    let turned = (0..good.len()).flat_map(|at| [0xff, 0x01].map(|mask| turn(good, at, mask)));
    cut.chain(turned)
}

fn turn(good: &[u8], at: usize, mask: u8) -> Vec<u8> {
    let bytes = good.iter().enumerate();
    bytes
        .map(|(i, &b)| if i == at { b ^ mask } else { b })
        .collect()
}

#[test]
fn no_damaged_file_panics() -> Result<(), Box<dyn Error>> {
    let manifest = manifest();
    let mut loaded = 0;
    for bytes in damaged(&compile(&source(ROWS))?) {
        if let Ok(engine) = load(&manifest, &[("words.bin", &bytes)]) {
            loaded += 1;
            read(&engine);
        }
    }
    assert!(loaded > 0);
    Ok(())
}

#[test]
fn a_key_that_folds_longer_than_written_loads() -> Result<(), Box<dyn Error>> {
    loads_with_q_folding_to("kakakakaka")
}

#[test]
fn a_key_that_composing_makes_longer_still_loads() -> Result<(), Box<dyn Error>> {
    loads_with_q_folding_to(&"\u{1D160}".repeat(16))
}

fn loads_with_q_folding_to(value: &str) -> Result<(), Box<dyn Error>> {
    let wide = manifest().replace(r#"q = "k""#, &format!(r#"q = "{value}""#));
    let engine = Phonemizer::from_toml_named("language.toml", &wide)?;
    let written = "q".repeat(64);
    let list = source(&format!("{written}\t/ta/\n"));
    let bytes = engine.compile_lexicon(&list);
    let bytes = bytes.map_err(|all| format!("{all:?}"))?;
    let loaded = load(&wide, &[("words.bin", &bytes)])?;
    let out = loaded.phonemize(&Input::text(written));
    let said: String = out.sentences.iter().map(edeng::Sentence::text).collect();
    assert_eq!(said, "ta.");
    Ok(())
}

#[test]
fn a_compiled_list_needs_a_data_entry() -> Result<(), Box<dyn Error>> {
    let bytes = compile(&source(ROWS))?;
    let message = "words.bin needs a [[data]] entry for words.tsv or volunteers.tsv".to_string();
    let expected = Some(("words.bin".to_string(), 1, message));
    assert_eq!(refusal(load(MANIFEST, &[("words.bin", &bytes)])), expected);
    Ok(())
}
