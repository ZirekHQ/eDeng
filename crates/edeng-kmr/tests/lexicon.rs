//! The word list of the Kurmanji pack, and caller lists on top of it.

use std::error::Error;

use edeng::{Input, Pack, Phonemizer, Sentence};
use edeng_testkit::{conditional, optional_list, rows};

const WORDS: &str = include_str!("../pack/words.tsv");
const VOLUNTEERS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/pack/volunteers.tsv");
const MANIFEST: &[u8] = include_bytes!("../pack/language.toml");
const HEADER: &str = "written\tsay\tnote\n";

type Outcome = Result<(), Box<dyn Error>>;

fn read(engine: &Phonemizer, text: &str) -> Vec<String> {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

fn say(text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    Ok(read(&edeng_kmr::phonemizer()?, text))
}

fn with(rows: &str, text: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let engine = edeng_kmr::phonemizer()?;
    let lexicon = engine.parse_lexicon(&format!("{HEADER}{rows}"));
    let lexicon = lexicon.map_err(|errors| format!("{errors:?}"))?;
    Ok(read(&engine.with_lexicon(lexicon)?, text))
}

#[test]
fn a_part_of_a_compound_uses_the_list() -> Outcome {
    assert_eq!(say("silav-anji")?, ["sɪlˈavanʒˌɪ."]);
    Ok(())
}

#[test]
fn a_respelling_is_read_with_the_usual_rules_and_stress() -> Outcome {
    let rows = "AB\tYekîtiya Ewropayê";
    assert_eq!(with(rows, "AB hat")?, say("Yekîtiya Ewropayê hat")?);
    assert_eq!(with(rows, "ab hat")?, say("ab hat")?);
    Ok(())
}

#[test]
fn phonemes_are_used_as_written() -> Outcome {
    let got = with("silav\t/sɪlˈaw/", "Silav, heval")?;
    assert_eq!(got, ["sɪlˈaw,hɛvˈal."]);
    Ok(())
}

#[test]
fn a_lexicon_entry_wins_over_acronym_spelling() -> Outcome {
    let got = with("ISO\tîso", "ISO sed kes hatin")?;
    assert_eq!(got, say("îso sed kes hatin")?);
    Ok(())
}

#[test]
fn the_lexicon_matches_whole_words_only() -> Outcome {
    assert_eq!(with("silav\t/sɪlˈaw/", "silavên")?, say("silavên")?);
    Ok(())
}

#[test]
fn a_respelled_word_uses_the_pack_phonemes() -> Outcome {
    assert_eq!(with("x\thwd", "x")?, ["hˌɛr wɛki dˈɪn."]);
    Ok(())
}

#[test]
fn the_pack_list_has_no_errors() -> Outcome {
    let errors = edeng_kmr::phonemizer()?.parse_lexicon(WORDS).err();
    assert_eq!(errors, None);
    Ok(())
}

#[test]
fn every_entry_changes_how_its_word_is_said() -> Outcome {
    let manifest = std::str::from_utf8(MANIFEST)?;
    let rules_only = Phonemizer::from_toml_named("language.toml", manifest)?;
    let engine = edeng_kmr::phonemizer()?;
    let volunteered = optional_list(VOLUNTEERS)?.unwrap_or_default();
    let listed = rows("words.tsv", WORDS).chain(rows("volunteers.tsv", &volunteered));
    let unchanged: Vec<_> = listed
        .filter(|(_, row)| !conditional(row))
        .filter_map(|(place, row)| Some((place, row.split_once('\t')?.0)))
        .filter(|(_, written)| read(&engine, written) == read(&rules_only, written))
        .collect();
    assert_eq!(unchanged, []);
    assert!(WORDS.lines().count() > 1);
    Ok(())
}

#[test]
fn the_pack_holds_a_compiled_list() -> Outcome {
    let engine = edeng_kmr::phonemizer()?;
    let volunteers = optional_list(VOLUNTEERS)?;
    let volunteers = volunteers.as_deref().map(str::as_bytes);
    let mut files = vec![("language.toml", MANIFEST), ("words.tsv", WORDS.as_bytes())];
    files.extend(volunteers.map(|rows| ("volunteers.tsv", rows)));
    let parsed = Phonemizer::from_pack(&Pack::new(&files))?;
    let rows = WORDS.lines().skip(1).filter_map(|row| row.split_once('\t'));
    for (written, _) in rows {
        assert_eq!(read(&engine, written), read(&parsed, written), "{written}");
    }
    Ok(())
}

fn errors(source: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let errors = edeng_kmr::phonemizer()?.parse_lexicon(source).err();
    Ok(errors
        .into_iter()
        .flatten()
        .map(|e| e.to_string())
        .collect())
}

fn row_errors(rows: &str) -> Result<Vec<String>, Box<dyn Error>> {
    errors(&format!("{HEADER}{rows}"))
}

#[test]
fn a_header_alone_is_an_empty_lexicon() -> Outcome {
    assert_eq!(with("", "AB silav")?, say("AB silav")?);
    Ok(())
}

#[test]
fn respellings_phonemes_and_notes_parse() -> Outcome {
    let rows = "AB\tYekîtiya Ewropayê\tthe EU\n\nsilav\t/sɪlˈav/\n";
    let got = with(rows, "AB silav")?;
    assert_eq!(got, say("Yekîtiya Ewropayê silav")?);
    Ok(())
}

#[test]
fn capitalised_entries_match_exactly_and_lowercase_ones_in_any_case() -> Outcome {
    let rows = "AB\tYekîtiya Ewropayê\nkurmancî\t/kʊrmandʒˈi/";
    assert_eq!(with(rows, "AB")?, say("Yekîtiya Ewropayê")?);
    assert_eq!(with(rows, "ab")?, say("ab")?);
    assert_eq!(with(rows, "Ab")?, say("Ab")?);
    assert_eq!(with(rows, "Kurmancî")?, ["kʊrmandʒˈi."]);
    assert_eq!(with(rows, "KURMANCÎ")?, ["kʊrmandʒˈi."]);
    Ok(())
}

#[test]
fn a_missing_header_is_reported() -> Outcome {
    let found = errors("silav\tsilav\n")?;
    assert_eq!(found.len(), 1);
    assert!(found.iter().all(|e| e.starts_with("line 1: ")));
    Ok(())
}

#[test]
fn duplicates_are_reported_with_the_first_line() -> Outcome {
    let found = row_errors("silav\tsilaw\nSilav\t/sɪlˈaw/\nsilav\tselav")?;
    assert_eq!(found, ["line 4: `silav` is already on line 2"]);
    Ok(())
}

#[test]
fn unknown_phonemes_are_reported() -> Outcome {
    let found = row_errors("silav\t/sɪlˈaθ/")?;
    let expected = "line 2: bad IPA `/sɪlˈaθ/`: unknown symbol at byte 7";
    assert_eq!(found, [expected]);
    Ok(())
}

#[test]
fn malformed_rows_are_all_reported() -> Outcome {
    let rows = "\tsilav\ntwo words\tx\nsilav\t\nsilav\t/sɪl\nab\t3\nab\tav\tnote\textra";
    let found = row_errors(rows)?;
    assert_eq!(found.len(), 6, "{found:#?}");
    Ok(())
}

#[test]
fn both_apostrophes_are_one_letter_joint() -> Outcome {
    for (written, text) in [("Qur'an", "Qur’an"), ("Qur’an", "Qur'an")] {
        let rows = format!("{written}\tsilav");
        assert_eq!(with(&rows, text)?, say("silav")?);
    }
    assert_eq!(with("qur’an\tsilav", "QUR'AN")?, say("silav")?);
    let found = row_errors("Qur'an\ta\nQur’an\te")?;
    assert_eq!(found, ["line 3: `Qur’an` is already on line 2"]);
    Ok(())
}

#[test]
fn a_joiner_stands_between_two_letters_only() -> Outcome {
    let found = row_errors("'a\ta\na'\ta\na''a\ta\na-a\ta\na'3\ta\na’\ta")?;
    assert_eq!(found.len(), 6, "{found:#?}");
    Ok(())
}
