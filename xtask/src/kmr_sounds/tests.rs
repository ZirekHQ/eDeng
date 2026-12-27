use super::*;
use crate::temp_dir::TempDir;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn writing_the_lists_again_keeps_a_filled_row() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("kmr-sounds-keep")?;
    let lists = Lists::new("av av av\n");
    write_lists(dir.path(), &lists, COMMIT)?;
    let words = dir.path().join("words.tsv");
    let filled = "word\tsounds\treviewer\tdate\nav\tɑːv\tA. Speaker\t2026-12-27\n";
    fs::write(&words, filled)?;
    write_lists(dir.path(), &lists, COMMIT)?;
    assert_eq!(fs::read_to_string(&words)?, filled);
    Ok(())
}

#[test]
fn no_file_changes_when_a_filled_row_would_be_lost() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("kmr-sounds-lost")?;
    let words = dir.path().join("words.tsv");
    fs::write(&words, table("word", &["nan".to_owned()]))?;
    let filled = "sentence\tsounds\treviewer\tdate\nNan e.\tnɑːn ɛ\tA. Speaker\t2026-12-27\n";
    let sentences = dir.path().join("sentences.tsv");
    fs::write(&sentences, filled)?;
    let error = write_lists(dir.path(), &Lists::new("av av av\n"), COMMIT).err();
    let error = error.map(|e| e.to_string()).unwrap_or_default();
    assert!(error.contains("sentences.tsv: "), "{error}");
    assert!(error.contains("Nan e."), "{error}");
    assert_eq!(fs::read_to_string(&sentences)?, filled);
    assert_eq!(
        fs::read_to_string(&words)?,
        table("word", &["nan".to_owned()])
    );
    assert!(!dir.path().join("source.toml").exists());
    Ok(())
}

#[test]
fn no_file_changes_when_a_list_has_another_separator() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new("kmr-sounds-separator")?;
    let words = dir.path().join("words.tsv");
    let filled = "word,sounds,reviewer,date\nav,ɑːv,A. Speaker,2026-12-27\n";
    fs::write(&words, filled)?;
    let error = write_lists(dir.path(), &Lists::new("av av av\n"), COMMIT).err();
    let error = error.map(|e| e.to_string()).unwrap_or_default();
    assert!(error.contains("words.tsv: line 1: "), "{error}");
    assert_eq!(fs::read_to_string(&words)?, filled);
    assert!(!dir.path().join("sentences.tsv").exists());
    Ok(())
}

fn word(text: &str, rank: usize) -> Candidate {
    Candidate {
        text: text.to_owned(),
        rank,
        targets: word_targets(text),
    }
}

fn picked(candidates: &[Candidate], tiers: &[usize]) -> Vec<String> {
    cover(candidates, tiers)
        .into_iter()
        .map(|candidate| candidate.text.clone())
        .collect()
}

fn shown(targets: &BTreeSet<Target>) -> Vec<String> {
    targets.iter().map(ToString::to_string).collect()
}

#[test]
fn a_word_has_a_target_for_each_position_and_each_pair() {
    let expected = BTreeSet::from([
        Target::Start('b'),
        Target::Middle('a'),
        Target::End('b'),
        Target::Pair('b', 'a'),
        Target::Pair('a', 'b'),
    ]);
    assert_eq!(word_targets("bab"), expected);
}

#[test]
fn a_letter_that_is_a_whole_word_is_its_own_target() {
    assert_eq!(word_targets("û"), BTreeSet::from([Target::Alone('û')]));
}

#[test]
fn targets_are_written_with_hyphens_for_the_rest_of_the_word() {
    let targets = BTreeSet::from([
        Target::Alone('û'),
        Target::Start('b'),
        Target::Middle('a'),
        Target::End('ş'),
        Target::Pair('x', 'w'),
        Target::Across('n', 'e'),
    ]);
    assert_eq!(shown(&targets), ["û", "b-", "-a-", "-ş", "xw", "n e"]);
}

#[test]
fn frequencies_count_lower_case_words_without_their_punctuation() {
    let counts = frequencies("av, av! \"av\" Av nan");
    assert_eq!(counts.get("av"), Some(&3));
    assert_eq!(counts.get("nan"), Some(&1));
    assert_eq!(counts.len(), 2);
}

#[test]
fn frequencies_leave_out_tokens_with_other_characters() {
    let counts = frequencies("kâr web-site 3yan d'av àv av");
    assert_eq!(counts.keys().copied().collect::<Vec<_>>(), ["av"]);
}

#[test]
fn a_word_with_a_combining_mark_is_not_counted_without_the_mark() {
    assert!(frequencies("he\u{0302} \u{0327}ce").is_empty());
}

#[test]
fn cover_picks_the_word_with_the_most_new_targets_first() {
    let candidates = [word("ab", 9), word("abab", 1)];
    assert_eq!(picked(&candidates, &[1]), ["abab"]);
}

#[test]
fn cover_prefers_the_more_frequent_word_of_two_with_the_same_gain() {
    let candidates = [word("ab", 1), word("cd", 5)];
    assert_eq!(picked(&candidates, &[1]), ["cd", "ab"]);
}

#[test]
fn cover_prefers_the_first_word_in_the_alphabet_on_a_full_tie() {
    let forward = [word("ab", 1), word("cd", 1)];
    let backward = [word("cd", 1), word("ab", 1)];
    assert_eq!(picked(&forward, &[1]), ["ab", "cd"]);
    assert_eq!(picked(&backward, &[1]), ["ab", "cd"]);
}

#[test]
fn cover_takes_what_the_words_of_a_higher_tier_cover_first() {
    let candidates = [word("abab", 1), word("ab", 9)];
    assert_eq!(picked(&candidates, &[5, 1]), ["ab", "abab"]);
}

#[test]
fn cover_leaves_no_target_of_a_candidate_out() {
    let candidates = [word("dar", 4), word("av", 9), word("rada", 2)];
    let covered: BTreeSet<Target> = cover(&candidates, &[5, 1])
        .into_iter()
        .flat_map(|candidate| candidate.targets.iter().copied())
        .collect();
    assert_eq!(covered, targets_of(&candidates));
}

#[test]
fn a_word_below_the_frequency_is_no_candidate_and_its_targets_are_lost() {
    let lists = Lists::new("av av av av av av\nqij\n");
    assert_eq!(lists.words.picked, ["av"]);
    assert!(lists.words.lost.contains(&Target::Start('q')));
    assert!(lists.words.lost.contains(&Target::Pair('i', 'j')));
    assert!(!lists.words.lost.contains(&Target::Start('a')));
}

#[test]
fn a_name_is_no_candidate() {
    let lists = Lists::new("ez Zozan im\n".repeat(5).as_str());
    assert!(!lists.words.picked.iter().any(|word| word == "zozan"));
    assert!(lists.sentences.picked.is_empty());
}

#[test]
fn words_meet_only_without_punctuation_between_them() {
    let expected = BTreeSet::from([Target::Across('n', 'a'), Target::Across('v', 'e')]);
    assert_eq!(across("Nan, av e. Nan av e"), expected);
}

#[test]
fn a_sentence_is_a_candidate_when_each_word_is_frequent() {
    let known = BTreeSet::from(["nan", "av", "e"]);
    let found = sentence("  Nan  av e. ", &known);
    assert_eq!(found.as_ref().map(|s| s.text.as_str()), Some("Nan av e."));
    assert_eq!(found.map(|s| s.rank), Some(MAX_WORDS - 3));
    assert!(sentence("Nan şîr e.", &known).is_none());
}

#[test]
fn a_sentence_of_one_word_or_of_too_many_is_no_candidate() {
    let known = BTreeSet::from(["av"]);
    assert!(sentence("Av.", &known).is_none());
    assert!(sentence(&"av ".repeat(MAX_WORDS), &known).is_some());
    assert!(sentence(&"av ".repeat(MAX_WORDS + 1), &known).is_none());
}

#[test]
fn the_shorter_sentence_is_picked_of_two_with_the_same_gain() {
    let corpus = "Av nan e, av nan e.\nAv nan e.\n".repeat(MIN_FREQUENCY);
    let lists = Lists::new(&corpus);
    assert_eq!(
        lists.sentences.picked.first().map(String::as_str),
        Some("Av nan e.")
    );
}

#[test]
fn a_table_has_the_header_and_three_empty_columns_in_each_row() {
    let rows = ["av".to_owned(), "nan".to_owned()];
    assert_eq!(
        table("word", &rows),
        "word\tsounds\treviewer\tdate\nav\t\t\t\nnan\t\t\t\n"
    );
}

#[test]
fn the_source_file_names_the_source_the_commit_and_the_licence() -> Result<(), Box<dyn Error>> {
    let written: toml::Table = toml::from_str(&source(COMMIT))?;
    assert_eq!(written.get("commit").and_then(|v| v.as_str()), Some(COMMIT));
    assert_eq!(
        written.get("licence").and_then(|v| v.as_str()),
        Some("CC0-1.0")
    );
    assert_eq!(written.get("source").and_then(|v| v.as_str()), Some(SOURCE));
    Ok(())
}

#[test]
fn a_commit_is_forty_lower_case_hex_digits() {
    assert_eq!(checked_commit(COMMIT).ok(), Some(COMMIT));
    assert!(checked_commit("main").is_err());
    assert!(checked_commit(&COMMIT.to_uppercase()).is_err());
    assert!(checked_commit(&format!("{COMMIT}0")).is_err());
}

#[test]
fn the_wrong_number_of_arguments_is_a_usage_error() {
    let error = run(&["corpus.txt".to_owned()]).err().map(|e| e.to_string());
    assert_eq!(error.as_deref(), Some(USAGE));
}

#[test]
fn a_missing_corpus_is_an_error_that_names_the_file() {
    let args = ["no-such-corpus.txt".to_owned(), COMMIT.to_owned()];
    let error = run(&args).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(error.starts_with("no-such-corpus.txt: "), "{error}");
}

#[test]
fn the_report_counts_each_kind_and_lists_what_is_lost() {
    let lists = Lists::new("av av av av av av\nqij\n");
    let report = lists.report();
    assert!(report.contains("words: 1 picked"), "{report}");
    assert!(report.contains("start: 1 of 2"), "{report}");
    assert!(report.contains("pair: 1 of 3"), "{report}");
    assert!(report.contains("q-"), "{report}");
}

#[test]
fn the_same_corpus_gives_the_same_lists() {
    let corpus = "Ez nan dixwim.\nTu av vedixwî.\nEw nan û av dixwaze.\n".repeat(MIN_FREQUENCY);
    let (first, second) = (Lists::new(&corpus), Lists::new(&corpus));
    assert_eq!(first.words.picked, second.words.picked);
    assert_eq!(first.sentences.picked, second.sentences.picked);
    assert!(!first.words.picked.is_empty());
}
