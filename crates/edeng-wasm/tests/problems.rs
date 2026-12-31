//! `check` reports every problem at its own place.

use edeng::{LoadError, Pack, Phonemizer};
use edeng_template::MANIFEST;
use edeng_wasm::{check, check_json, Problem};

type Place<'a> = (Option<&'a str>, Option<&'a str>);

fn faulty_rule(pattern: &str) -> String {
    format!("\n[[pass.rule]]\nmatch = \"{pattern}\"\nsounds = \"x\"\nexamples = [[\"a\", \"a\"]]\n")
}

fn place(problem: &Problem) -> Place<'_> {
    (problem.rule.as_deref(), problem.sound.as_deref())
}

fn places(problems: &[Problem]) -> Vec<Place<'_>> {
    problems.iter().map(place).collect()
}

fn first_load_error(pack: &str) -> Option<LoadError> {
    let files = [("language.toml", pack.as_bytes())];
    Phonemizer::from_pack(&Pack::new(&files)).err()
}

#[test]
fn faults_in_three_rules_give_three_problems_in_file_order() {
    let rules: String = ["b", "c", "d"].map(faulty_rule).concat();
    let pack = format!("{MANIFEST}{rules}");
    let want = ["b", "c", "d"].map(|rule| (Some(rule), None));
    assert_eq!(places(&check(&pack)), want);
}

#[test]
fn a_fault_in_the_list_of_sounds_names_the_sound() {
    let pack = MANIFEST.replace(r#"vowels = ["a"]"#, r#"vowels = ["a", "a"]"#);
    let problems = check(&pack);
    assert_eq!(places(&problems), [(None, Some("a"))]);
    let json = check_json(&pack);
    let start = r#"[{"rule":null,"sound":"a","message":""#;
    assert!(json.starts_with(start), "{json}");
}

#[test]
fn a_rule_that_uses_an_unreadable_sound_is_not_a_second_problem() {
    let pack = MANIFEST.replace(r#"vowels = ["a"]"#, r#"vowels = ["ˈa"]"#);
    assert_eq!(places(&check(&pack)), [(None, Some("ˈa"))]);
}

#[test]
fn a_rule_that_uses_a_sound_over_the_limit_is_not_a_second_problem() {
    let long = "z".repeat(17);
    let pack = MANIFEST.replace(r#"["a"]"#, &format!(r#"["a", "{long}"]"#));
    let rule = faulty_rule("b").replace(r#""x""#, &format!(r#""{long}""#));
    let problems = check(&format!("{pack}{rule}"));
    assert_eq!(places(&problems), [(None, Some(long.as_str()))]);
}

fn with_sounds(vowels: &str, consonants: &str) -> String {
    MANIFEST
        .replace(r#"vowels = ["a"]"#, &format!("vowels = {vowels}"))
        .replace("consonants = []", &format!("consonants = {consonants}"))
}

/// The pack with these sounds has one problem, at `sound`, whatever `rest`
/// says about that sound.
fn assert_only_the_sound(sound: &str, inventory: &str, rest: &str) {
    let problems = check(&format!("{inventory}\n{rest}"));
    assert_eq!(places(&problems), [(None, Some(sound))], "{problems:?}");
}

fn sounds_pass(pattern: &str, sounds: &str) -> String {
    format!(
        "[[pass]]\ntype = \"sounds\"\n[[pass.rule]]\nmatch = \"{pattern}\"\n\
         sounds = \"{sounds}\"\nexamples = [[\"a\", \"a\"]]\n"
    )
}

fn stress_pass(strategy: &str, list: &str) -> String {
    format!(
        "[[pass]]\ntype = \"stress\"\nstrategy = \"{strategy}\"\n{list}\n\
         example = [{{ word = \"a\", out = \"ˈa\", rule = \"default\" }}]\n"
    )
}

#[test]
fn a_sound_class_with_a_faulty_sound_is_not_a_second_problem() {
    let long = "z".repeat(17);
    for sound in ["ˈe", "a#", "", long.as_str()] {
        let pack = with_sounds(&format!(r#"["a", "{sound}"]"#), "[]");
        let class = format!("[sound_classes]\nV = [\"{sound}\"]\n");
        assert_only_the_sound(sound, &pack, &class);
    }
}

#[test]
fn a_sounds_rule_with_a_faulty_sound_is_not_a_second_problem() {
    let long = "z".repeat(17);
    for sound in ["ˈe", "a#", long.as_str()] {
        let pack = with_sounds(&format!(r#"["a", "{sound}"]"#), "[]");
        assert_only_the_sound(sound, &pack, &sounds_pass(sound, "a"));
        assert_only_the_sound(sound, &pack, &sounds_pass("a", sound));
        let context = format!("{}left = [\"{sound}\"]\n", sounds_pass("a", "a"));
        assert_only_the_sound(sound, &pack, &context);
        let grown = sounds_pass(sound, &"a".repeat(16)) + &sounds_pass("a", "aa");
        assert_only_the_sound(sound, &pack, &grown);
    }
}

#[test]
fn a_stress_list_with_a_faulty_sound_is_not_a_second_problem() {
    let pack = with_sounds(r#"["a", "ˈe"]"#, "[]");
    for sound in ["e", "ˈe"] {
        let long = stress_pass("syllable-weight", &format!("long = [\"{sound}\"]"));
        assert_only_the_sound("ˈe", &pack, &long);
        let reduced = stress_pass("first-full", &format!("reduced = [\"{sound}\"]"));
        assert_only_the_sound("ˈe", &pack, &reduced);
    }
}

#[test]
fn a_letters_rule_with_a_faulty_consonant_is_not_a_second_problem() {
    let pack = with_sounds(r#"["a"]"#, r#"["ˈt"]"#);
    let rule = faulty_rule("b").replace(r#""x""#, r#""ˈt""#);
    assert_only_the_sound("ˈt", &pack, &rule);
    let example = faulty_rule("b").replace(r#""x""#, r#""a""#);
    let example = example.replace(r#"["a", "a"]"#, r#"["a", "a ˈt"]"#);
    assert_only_the_sound("ˈt", &pack, &example);
}

#[test]
fn a_suffix_and_a_letter_name_with_a_faulty_sound_are_not_a_second_problem() {
    let pack = with_sounds(r#"["a"]"#, r#"["ˈt"]"#);
    let suffix = "[[suffix]]\nspelling = \"a\"\nmin_stem = 1\nforms = [{ sounds = \"a\", after = [\"ˈt\"] }, { sounds = \"a\" }]\nexamples = [[\"aa\", \"aa\"]]\n";
    assert_only_the_sound("ˈt", &pack, suffix);
    let spelling =
        "[spelling]\ngroup = 1\nmax_unsplit = 4\nnames = { a = [\"ˈt\"] }\nvowel_names = {}\n";
    assert_only_the_sound("ˈt", &pack, spelling);
}

#[test]
fn a_sound_listed_as_a_vowel_and_a_consonant_is_one_problem() {
    let pack = with_sounds(r#"["a"]"#, r#"["a"]"#);
    let rule = faulty_rule("b").replace(r#""x""#, r#""ˈa""#);
    assert_only_the_sound("a", &pack, &rule);
}

#[test]
fn a_rule_without_a_faulty_sound_is_still_checked() {
    let pack = with_sounds(r#"["a", "ˈe"]"#, "[]");
    let want = [(None, Some("ˈe")), (Some("b"), None)];
    let problems = check(&format!("{pack}{}", faulty_rule("b")));
    assert_eq!(places(&problems), want);
}

#[test]
fn a_sound_that_is_only_a_mark_hides_no_other_fault() {
    for mark in ["ˈ", "ˌ", "#"] {
        let pack = with_sounds(&format!(r#"["a", "{mark}"]"#), "[]");
        let rule = |sounds: &str| faulty_rule("b").replace(r#""x""#, &format!(r#""{sounds}""#));
        assert_only_the_sound(mark, &pack, &rule(mark));
        let problems = check(&format!("{pack}{}", rule(&format!("{mark}qq"))));
        assert_eq!(places(&problems), [(None, Some(mark)), (Some("b"), None)]);
    }
}

const MARKS: [&str; 5] = ["ˈ", "ˌ", "#", "ˈˌ", "ˈ#"];

fn with_example_output(out: &str) -> String {
    let rule = faulty_rule("b").replace(r#""x""#, r#""a""#);
    rule.replace(r#"["a", "a"]"#, &format!(r#"["a", "{out}"]"#))
}

#[test]
fn an_example_output_with_a_mark_as_one_part_is_not_a_second_problem() {
    for mark in MARKS {
        let pack = with_sounds(&format!(r#"["a", "{mark}"]"#), "[]");
        for out in [format!("a {mark}"), format!("{mark} a")] {
            assert_only_the_sound(mark, &pack, &with_example_output(&out));
        }
        let problems = check(&format!(
            "{pack}{}",
            with_example_output(&format!("{mark} qq"))
        ));
        assert_eq!(places(&problems), [(None, Some(mark)), (Some("b"), None)]);
    }
}

#[test]
fn each_part_of_an_example_output_is_checked_beside_a_faulty_sound() {
    let pack = with_sounds(r#"["a", "ˈt"]"#, "[]");
    assert_only_the_sound("ˈt", &pack, &with_example_output("ˈt a"));
    let problems = check(&format!("{pack}{}", with_example_output("ˈt qq")));
    assert_eq!(places(&problems), [(None, Some("ˈt")), (Some("b"), None)]);
}

#[test]
fn an_example_output_with_a_faulty_sound_that_has_a_space_is_not_a_second_problem() {
    let pack = with_sounds(r#"["a", "ˈq q"]"#, "[]");
    assert_only_the_sound("ˈq q", &pack, &with_example_output("a ˈq q"));
}

#[test]
fn every_data_entry_that_the_engine_does_not_read_is_a_problem() {
    let entry = |file: &str| {
        format!("\n[[data]]\nfile = \"{file}\"\nlicence = \"MIT\"\nsource = \"test\"\n")
    };
    let got = messages(&format!("{MANIFEST}{}{}", entry("x.tsv"), entry("y.tsv")));
    let want = |file: &str| format!("`{file}` is not a data file the engine reads");
    assert_eq!(got, [want("x.tsv"), want("y.tsv")]);
}

#[test]
fn a_sounds_rule_with_a_sound_that_is_only_a_mark_is_not_a_second_problem() {
    for mark in MARKS {
        let pack = with_sounds(&format!(r#"["a", "{mark}"]"#), "[]");
        assert_only_the_sound(mark, &pack, &sounds_pass(mark, "a"));
        assert_only_the_sound(mark, &pack, &sounds_pass("a", mark));
        let context = format!("{}left = [\"{mark}\"]\n", sounds_pass("a", "a"));
        assert_only_the_sound(mark, &pack, &context);
    }
}

#[test]
fn problems_of_different_sections_come_in_file_order() {
    let pack = MANIFEST
        .replace(r#"licence = "MPL-2.0""#, r#"licence = """#)
        .replace(r#"consonants = []"#, r#"consonants = ["a"]"#);
    let pack = format!("{pack}{}", faulty_rule("b"));
    let want = [(None, None), (None, Some("a")), (Some("b"), None)];
    assert_eq!(places(&check(&pack)), want);
}

#[test]
fn loading_reports_the_first_of_the_problems() {
    let pack = format!("{MANIFEST}{}{}", faulty_rule("b"), faulty_rule("c"));
    let first = check(&pack).into_iter().next().map(|p| p.message);
    assert_eq!(first_load_error(&pack).map(|e| e.to_string()), first);
}

fn messages(pack: &str) -> Vec<String> {
    let problems = check(pack).into_iter();
    problems
        .filter_map(|p| Some(p.message.split_once(": ")?.1.to_string()))
        .collect()
}

#[test]
fn a_notation_is_not_checked_against_an_unreadable_sound() {
    let long = "z".repeat(17);
    let pack = MANIFEST.replace(r#"["a"]"#, &format!(r#"["a", "{long}"]"#));
    let pack = format!("{pack}\n[notation.x]\n");
    assert_eq!(places(&check(&pack)), [(None, Some(long.as_str()))]);
}

#[test]
fn spelling_is_not_checked_after_a_fold_fault() {
    let pack = MANIFEST.replace(r#"alphabet = "a""#, r#"alphabet = """#);
    let spelling = "[spelling]\ngroup = 0\nmax_unsplit = 4\nnames = {}\nvowel_names = {}\n";
    let got = messages(&format!("{pack}\n{spelling}"));
    assert_eq!(got, ["`alphabet` is empty"]);
}

#[test]
fn numbers_are_not_checked_after_a_tokens_fault() {
    let tokens = "[tokens]\njoiners = \"-\"\ncomma = \",\"\ncolon = \":\"\nquestion = \"?\"\nexclamation = \"!\"\nfull_stop = \".\"\nellipsis = [\"\"]\ndashes = \"\"\nbrackets = \"\"\nminus = \"\"\nhyphen_minus = \"-\"\nminus_after = \"\"\nlowercase_continues = true\ncamel_split = true\n";
    let numbers = "[numbers]\nfixed = { \"1\" = \"zz\" }\n";
    let got = messages(&format!("{MANIFEST}\n{tokens}\n{numbers}"));
    assert_eq!(got, ["`ellipsis` is empty"]);
}

#[test]
fn a_list_over_its_limit_is_not_read_further() {
    let suffix = "\n[[suffix]]\nspelling = \"a\"\nmin_stem = 0\nforms = [{ sounds = \"a\" }]\nexamples = [[\"aa\", \"aa\"]]\n";
    let got = messages(&format!("{MANIFEST}{}", suffix.repeat(65)));
    assert_eq!(got, ["more than 64 suffixes"]);
}

#[test]
fn a_pack_has_at_most_100_problems() {
    let data = "\n[[data]]\nfile = \"words.tsv\"\nlicence = \"\"\nsource = \"test\"\n";
    let pack = format!(
        "{MANIFEST}{}{}",
        faulty_rule("b").repeat(60),
        data.repeat(60)
    );
    assert_eq!(check(&pack).len(), 100);
}

#[test]
fn the_load_error_stays_first_when_it_is_not_the_earliest_line() {
    let data = "\n[[data]]\nfile = \"words.tsv\"\nlicence = \"\"\nsource = \"test\"\n";
    let pack = format!("{MANIFEST}{data}{}{}", faulty_rule("b"), faulty_rule("c"));
    let problems = check(&pack);
    let want = [(Some("b"), None), (None, None), (Some("c"), None)];
    assert_eq!(places(&problems), want);
    let first = first_load_error(&pack).map(|e| e.to_string());
    assert_eq!(problems.first().map(|p| p.message.clone()), first);
}

#[test]
fn text_that_is_not_toml_gives_one_problem() {
    assert_eq!(check("[[pass").len(), 1);
}

#[test]
fn a_fault_that_only_loading_finds_is_still_reported() {
    let data = "\n[[data]]\nfile = \"words.tsv\"\nlicence = \"MIT\"\nsource = \"test\"\n";
    let pack = format!("{MANIFEST}{data}");
    assert_eq!(check(&pack).len(), 1);
}
