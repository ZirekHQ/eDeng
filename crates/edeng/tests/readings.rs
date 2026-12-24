//! A word with several readings, each with a condition.

mod synthetic;

use std::error::Error;

use edeng::{Input, LexiconError, Model, Phonemizer, Sentence};
use synthetic::{compile, compiled, load, manifest, parsed};

const HEADER: &str = "written\tsay\tnote\twhen\n";

fn wide(rows: &str) -> String {
    format!("{HEADER}{rows}")
}

fn parsed_wide(rows: &str) -> Result<Phonemizer, Box<dyn Error>> {
    let words = wide(rows);
    Ok(load(&manifest(), &[("words.tsv", words.as_bytes())])?)
}

fn compiled_wide(rows: &str) -> Result<Phonemizer, Box<dyn Error>> {
    let bytes = compile(&wide(rows))?;
    Ok(load(&manifest(), &[("words.bin", &bytes)])?)
}

fn say(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

fn both(rows: &str) -> Result<[Phonemizer; 2], Box<dyn Error>> {
    Ok([parsed_wide(rows)?, compiled_wide(rows)?])
}

fn faults(rows: &str) -> Result<Vec<(usize, String)>, Box<dyn Error>> {
    let engine = parsed("")?;
    let error = engine.parse_lexicon(&wide(rows)).err();
    let all: Vec<LexiconError> = error.unwrap_or_default();
    Ok(all.into_iter().map(|e| (e.line, e.message)).collect())
}

const HOMOGRAPH: &str = "ta\t/te/\t\tprev=ka\nta\t/ke/\t\tnext=ka\nta\t/ae/\n";

#[test]
fn a_reading_whose_condition_holds_is_used() -> Result<(), Box<dyn Error>> {
    for engine in both(HOMOGRAPH)? {
        assert_eq!(say(&engine, "ka ta"), "ka te.");
    }
    Ok(())
}

#[test]
fn a_list_without_readings_reads_alike_in_both_forms() -> Result<(), Box<dyn Error>> {
    assert_eq!(say(&parsed("")?, "ka ta"), say(&compiled("")?, "ka ta"));
    Ok(())
}

#[test]
fn the_first_reading_that_holds_wins() -> Result<(), Box<dyn Error>> {
    for engine in both(HOMOGRAPH)? {
        assert_eq!(say(&engine, "ka ta ka"), "ka te ka.");
        assert_eq!(say(&engine, "ta ka"), "ke ka.");
    }
    Ok(())
}

#[test]
fn the_reading_without_a_condition_is_the_default() -> Result<(), Box<dyn Error>> {
    for engine in both(HOMOGRAPH)? {
        assert_eq!(say(&engine, "ta"), "ae.");
        assert_eq!(say(&engine, "ke ta"), "ke ae.");
    }
    Ok(())
}

#[test]
fn unread_input_between_two_words_separates_them() -> Result<(), Box<dyn Error>> {
    for engine in both(HOMOGRAPH)? {
        assert_eq!(say(&engine, "ka سلاو ta"), "ka ae.");
        assert_eq!(say(&engine, "ta سلاو ka"), "ae ka.");
        assert_eq!(say(&engine, "ka ta"), "ka te.");
    }
    Ok(())
}

#[test]
fn an_unread_digit_or_sign_between_two_words_separates_them() -> Result<(), Box<dyn Error>> {
    for engine in both(HOMOGRAPH)? {
        for unread in ["٣", "12", "%", "% 12"] {
            assert_eq!(say(&engine, &format!("ka {unread} ta")), "ka ae.");
            assert_eq!(say(&engine, &format!("ta {unread} ka")), "ae ka.");
        }
    }
    Ok(())
}

#[test]
fn an_unread_digit_or_sign_elsewhere_in_the_clause_separates_nothing() -> Result<(), Box<dyn Error>>
{
    for engine in both(HOMOGRAPH)? {
        assert_eq!(say(&engine, "% ka ta %"), "ka te.");
        assert_eq!(say(&engine, "ka % ka ta"), "ka ka te.");
        assert_eq!(say(&engine, "ka %, ka ta"), "ka,ka te.");
    }
    Ok(())
}

#[test]
fn a_hyphen_between_spaces_separates_two_words() -> Result<(), Box<dyn Error>> {
    for engine in both(HOMOGRAPH)? {
        assert_eq!(say(&engine, "ka - ta"), "ka ae.");
        assert_eq!(say(&engine, "ta - ka"), "ae ka.");
        assert_eq!(say(&engine, "- ka ta -"), "ka te.");
    }
    Ok(())
}

#[test]
fn a_neighbor_is_a_word_of_the_same_clause() -> Result<(), Box<dyn Error>> {
    for engine in both(HOMOGRAPH)? {
        assert_eq!(say(&engine, "ka, ta"), say(&engine, "ka, ae"));
    }
    Ok(())
}

#[test]
fn a_piece_of_a_hyphenated_token_does_not_see_the_piece_before_it() -> Result<(), Box<dyn Error>> {
    for engine in both("ta\t/te/\t\tprev=ka\nta\t/ae/\n")? {
        assert_eq!(say(&engine, "ka-ta"), say(&engine, "ka-ae"));
    }
    Ok(())
}

#[test]
fn a_neighbor_matches_by_folded_form() -> Result<(), Box<dyn Error>> {
    for engine in both("ta\t/te/\t\tprev=qa\nta\t/ae/\n")? {
        assert_eq!(say(&engine, "KA ta"), "ka te.");
    }
    Ok(())
}

const MAP: &str = "map = { q = \"k\" }";

fn with_map(map: &str, rows: &str) -> Result<[Phonemizer; 2], Box<dyn Error>> {
    let pack = manifest().replace(MAP, map);
    let words = wide(rows);
    let bytes = {
        let engine = Phonemizer::from_toml_named("language.toml", &pack)?;
        engine
            .compile_lexicon(&words)
            .map_err(|all| format!("{all:?}"))?
    };
    let parsed = load(&pack, &[("words.tsv", words.as_bytes())])?;
    let compiled = load(&pack, &[("words.bin", &bytes)])?;
    Ok([parsed, compiled])
}

#[test]
fn a_neighbor_folds_with_the_table_of_the_list() -> Result<(), Box<dyn Error>> {
    let list = parsed("")?.parse_lexicon(&wide("ta\t/te/\t\tprev=qa\nta\t/ae/\n"));
    let list = list.map_err(|all| format!("{all:?}"))?;
    let other = manifest().replace(MAP, "map = { q = \"t\" }");
    let engine = load(&other, &[("words.tsv", wide("").as_bytes())])?;
    let engine = engine.with_lexicon(list)?;
    assert!(say(&engine, "qa ta").contains("te"));
    Ok(())
}

#[test]
fn a_condition_word_is_folded_once_whatever_the_map() -> Result<(), Box<dyn Error>> {
    let map = "map = { q = \"k\", k = \"t\" }";
    for engine in with_map(map, "ta\t/te/\t\tprev=q\nta\t/ae/\n")? {
        assert!(say(&engine, "q ta").contains("te"));
        assert_eq!(say(&engine, "ka ta"), say(&engine, "ka ae"));
    }
    Ok(())
}

#[test]
fn every_term_of_a_condition_has_to_hold() -> Result<(), Box<dyn Error>> {
    for engine in both("ta\t/te/\t\tprev=ka,next=ke\nta\t/ae/\n")? {
        assert!(say(&engine, "ka ta ke").contains("te"));
        assert_eq!(say(&engine, "ka ta"), say(&engine, "ka ae"));
        assert_eq!(say(&engine, "ta ke"), say(&engine, "ae ke"));
    }
    Ok(())
}

#[test]
fn a_type_condition_never_holds_without_a_tagger() -> Result<(), Box<dyn Error>> {
    for engine in both("ta\t/te/\t\ttype=noun\nta\t/ae/\n")? {
        assert_eq!(say(&engine, "ta"), say(&engine, "ae"));
    }
    Ok(())
}

#[test]
fn a_word_with_no_reading_that_holds_is_read_by_rules() -> Result<(), Box<dyn Error>> {
    for engine in both("ta\t/ke/\t\tprev=ka\n")? {
        assert_eq!(say(&engine, "ta"), say(&parsed("")?, "ta"));
    }
    Ok(())
}

#[test]
fn a_capitalised_entry_falls_back_to_the_folded_one() -> Result<(), Box<dyn Error>> {
    for engine in both("Ta\t/te/\t\tprev=ka\nta\t/ae/\n")? {
        assert!(say(&engine, "ka Ta").contains("te"));
        assert_eq!(say(&engine, "Ta"), say(&engine, "ae"));
    }
    Ok(())
}

#[test]
fn a_respelling_uses_the_reading_without_a_condition() -> Result<(), Box<dyn Error>> {
    for engine in both("ta\t/te/\t\tprev=ke\nta\t/ae/\nka\tta\n")? {
        assert_eq!(say(&engine, "ke ka"), "ke ae.");
    }
    Ok(())
}

#[test]
fn a_caller_list_takes_conditions() -> Result<(), Box<dyn Error>> {
    let engine = parsed("")?;
    let list = engine.parse_lexicon(&wide(HOMOGRAPH));
    assert_eq!(say(&engine, "ka ta"), "ka ta.");
    let list = list.map_err(|all| format!("{all:?}"))?;
    let engine = engine.with_lexicon(list)?;
    assert!(say(&engine, "ka ta").contains("te"));
    Ok(())
}

#[test]
fn a_condition_has_a_column_only_under_a_header_that_names_it() -> Result<(), Box<dyn Error>> {
    let engine = parsed("")?;
    let rows = "written\tsay\tnote\nta\t/te/\t\tprev=ka\n";
    let error = engine.parse_lexicon(rows).err().unwrap_or_default();
    let line = error.first().map(|e| e.line);
    assert_eq!(line, Some(2));
    Ok(())
}

#[test]
fn a_faulty_condition_names_its_line() -> Result<(), Box<dyn Error>> {
    let cases = [
        ("ta\t/te/\t\tprev\n", "`prev` is not `name=value`"),
        (
            "ta\t/te/\t\tfar=ka\n",
            "`far` is not `prev`, `next` or `type`",
        ),
        ("ta\t/te/\t\tprev=ka,prev=ke\n", "`prev` is given twice"),
        (
            "ta\t/te/\t\tprev=\n",
            "a word of `when` is not one word of letters of the language",
        ),
        (
            "ta\t/te/\t\ttype=Noun\n",
            "`type` is 1 to 16 of a to z, 0 to 9 and `_`",
        ),
    ];
    for (rows, message) in cases {
        assert_eq!(faults(rows)?, vec![(2, message.to_string())], "{rows}");
    }
    Ok(())
}

#[test]
fn a_reading_after_one_that_always_holds_is_refused() -> Result<(), Box<dyn Error>> {
    let rows = "ta\t/ae/\nta\t/te/\t\tprev=ka\n";
    let message = "`ta` has a reading on line 2 that always holds, so this one is never used";
    assert_eq!(faults(rows)?, vec![(3, message.to_string())]);
    Ok(())
}

#[test]
fn a_condition_is_listed_once() -> Result<(), Box<dyn Error>> {
    let rows = "ta\t/te/\t\tprev=ka\nta\t/ae/\t\tprev=ka\n";
    let message = "`ta` is already on line 2 with the same condition";
    assert_eq!(faults(rows)?, vec![(3, message.to_string())]);
    let twice = "ta\t/te/\nta\t/ae/\n";
    assert_eq!(
        faults(twice)?,
        vec![(3, "`ta` is already on line 2".to_string())]
    );
    Ok(())
}

#[test]
fn a_condition_may_have_spaces_around_its_equals_sign() -> Result<(), Box<dyn Error>> {
    let spaced = "ta\t/te/\t\tprev = ka\nta\t/ae/\t\tprev=ka\n";
    let message = "`ta` is already on line 2 with the same condition";
    assert_eq!(faults(spaced)?, vec![(3, message.to_string())]);
    Ok(())
}

#[test]
fn a_condition_is_listed_once_even_when_others_come_between() -> Result<(), Box<dyn Error>> {
    let rows = "ta\t/te/\t\tprev=ka\nta\t/ae/\t\tprev=ke\nta\t/ee/\t\tprev=ka\n";
    let message = "`ta` is already on line 2 with the same condition";
    assert_eq!(faults(rows)?, vec![(4, message.to_string())]);
    Ok(())
}

#[test]
fn the_same_neighbor_in_another_spelling_is_one_condition() -> Result<(), Box<dyn Error>> {
    let rows = "ta\t/te/\t\tprev=ka\nta\t/ae/\t\tprev=KA\n";
    let message = "`ta` is already on line 2 with the same condition";
    assert_eq!(faults(rows)?, vec![(3, message.to_string())]);
    Ok(())
}

fn neighbor(index: usize) -> String {
    let digits = |n: usize| (0..9).filter_map(move |d| "ktae".chars().nth((n >> (2 * d)) & 3));
    digits(index).collect()
}

fn homograph(count: usize) -> String {
    let rows = (0..count).map(|i| format!("ta\t/te/\t\tprev={}\n", neighbor(i)));
    format!("{}ta\t/ae/\n", rows.collect::<String>())
}

fn lookup_steps(count: usize) -> Result<u64, Box<dyn Error>> {
    let engine = compiled_wide(&homograph(count))?;
    Ok(engine.step_count(&Input::text("ka ta")))
}

#[test]
fn the_readings_of_a_word_do_not_slow_its_lookup() -> Result<(), Box<dyn Error>> {
    let small = lookup_steps(10)?;
    let large = lookup_steps(100_000)?;
    assert!(large < small + 2_000, "{small} and {large}");
    Ok(())
}

#[test]
fn the_file_order_picks_between_conditions_that_both_hold() -> Result<(), Box<dyn Error>> {
    let prev_first = "ta\t/te/\t\tprev=ka\nta\t/ke/\t\tnext=ka\nta\t/ae/\n";
    let next_first = "ta\t/ke/\t\tnext=ka\nta\t/te/\t\tprev=ka\nta\t/ae/\n";
    for engine in both(prev_first)? {
        assert_eq!(say(&engine, "ka ta ka"), "ka te ka.");
    }
    for engine in both(next_first)? {
        assert_eq!(say(&engine, "ka ta ka"), "ka ke ka.");
    }
    Ok(())
}

#[test]
fn a_condition_with_both_neighbors_wins_when_it_comes_first() -> Result<(), Box<dyn Error>> {
    let rows = "ta\t/ke/\t\tprev=ka,next=ka\nta\t/te/\t\tprev=ka\nta\t/ae/\n";
    for engine in both(rows)? {
        assert_eq!(say(&engine, "ka ta ka"), "ka ke ka.");
        assert_eq!(say(&engine, "ka ta"), "ka te.");
    }
    Ok(())
}

const TYPED: &str = "ta\t/te/\t\ttype=noun\nta\t/ke/\t\tprev=ka\nta\t/ae/\n";

/// Calls `ta` a noun, but only in the clause it expects.
#[derive(Debug, Clone, Copy)]
struct Expects(&'static [&'static str]);

impl Model for Expects {
    fn word_types(&self, words: &[&str]) -> Vec<Option<String>> {
        let known = words == self.0;
        let typed = |word: &&str| (known && *word == "ta").then(|| "noun".to_string());
        words.iter().map(typed).collect()
    }
}

/// Types the first word only.
#[derive(Debug, Clone, Copy)]
struct Short;

impl Model for Short {
    fn word_types(&self, _: &[&str]) -> Vec<Option<String>> {
        vec![Some("noun".to_string())]
    }
}

fn typed(model: impl Model + Copy + 'static) -> Result<[Phonemizer; 2], Box<dyn Error>> {
    Ok(both(TYPED)?.map(|engine| engine.with_model(Box::new(model))))
}

#[test]
fn without_a_model_the_rule_default_applies_to_a_typed_word() -> Result<(), Box<dyn Error>> {
    for engine in both(TYPED)? {
        assert_eq!(say(&engine, "ta"), "ae.");
    }
    Ok(())
}

#[test]
fn a_type_from_the_model_picks_the_reading() -> Result<(), Box<dyn Error>> {
    for engine in typed(Expects(&["ta"]))? {
        assert_eq!(say(&engine, "ta"), "te.");
    }
    Ok(())
}

#[test]
fn a_typed_reading_wins_over_a_later_neighbor_reading() -> Result<(), Box<dyn Error>> {
    for engine in typed(Expects(&["ka", "ta"]))? {
        assert_eq!(say(&engine, "ka ta"), "ka te.");
    }
    Ok(())
}

#[test]
fn the_model_gets_the_words_of_one_clause() -> Result<(), Box<dyn Error>> {
    for engine in typed(Expects(&["ta", "ka"]))? {
        assert_eq!(say(&engine, "ka, ta ka"), "ka,te ka.");
    }
    Ok(())
}

#[test]
fn a_word_the_model_leaves_out_has_no_type() -> Result<(), Box<dyn Error>> {
    for engine in typed(Short)? {
        assert_eq!(say(&engine, "ta ta"), "te ae.");
    }
    Ok(())
}
