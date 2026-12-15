//! Loading language packs.

use std::time::{Duration, Instant};

use edeng::{LoadError, Pack, Phonemizer};

const MINIMAL: &str = r#"schema = 1
min_engine = "0.1.0"
language = "kmr"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"

[inventory]
vowels = ["a", "ɛ"]
consonants = ["p", "pʰ"]
"#;

fn rejected_line(toml: &str) -> Option<(String, usize)> {
    let error = Phonemizer::from_toml_named("t.toml", toml).err();
    error.map(|e| (e.file, e.line))
}

fn at(line: usize) -> Option<(String, usize)> {
    Some(("t.toml".to_string(), line))
}

#[test]
fn a_newer_pack_is_rejected_by_line() {
    let toml = MINIMAL.replace("min_engine = \"0.1.0\"", "min_engine = \"9.0.0\"");
    assert_eq!(rejected_line(&toml), at(2));
}

fn needing(version: &str) -> String {
    let wanted = format!("min_engine = \"{version}\"");
    MINIMAL.replace("min_engine = \"0.1.0\"", &wanted)
}

#[test]
fn a_malformed_version_suffix_is_rejected_by_line() {
    for version in ["0.0.0-", "0.0.0+", "0.0.0-a..b", "0.0.0-a b", "0.0.0+a+b"] {
        assert_eq!(rejected_line(&needing(version)), at(2), "{version}");
    }
    assert_eq!(rejected_line(&needing("0.0.0-rc.1+build-5")), None);
}

#[test]
fn a_newer_pack_with_unknown_sections_reports_the_engine_version() {
    let toml = MINIMAL.replace("0.1.0", "9.0.0") + "\n[later]\nkey = 1\n";
    assert_eq!(rejected_line(&toml), at(2));
}

#[test]
fn bad_manifest_values_are_rejected_by_line() {
    let cases = [
        ("schema = 1", "schema = 2", 1),
        ("\"0.1.0\"", "\"soon\"", 2),
        ("language = \"kmr\"", "language = \" \"", 3),
        ("licence =", "license =", 5),
        ("\"test\"", "\"\"", 6),
        ("\"ɛ\"]", "\"ˈ\"]", 9),
        ("\"pʰ\"]", "\"\"]", 10),
    ];
    for (from, to, line) in cases {
        assert_eq!(rejected_line(&MINIMAL.replace(from, to)), at(line), "{to}");
    }
}

#[test]
fn a_misspelled_version_key_is_reported_where_it_is() {
    let toml = MINIMAL.replace("min_engine", "min_engin");
    assert_eq!(rejected_line(&toml), at(2));
}

#[test]
fn a_newer_pack_with_a_changed_schema_type_reports_the_engine_version() {
    let toml = MINIMAL
        .replace("schema = 1", "schema = \"2.0\"")
        .replace("0.1.0", "9.0.0");
    assert_eq!(rejected_line(&toml), at(2));
}

#[test]
fn an_unsupported_schema_is_reported_before_unknown_keys() {
    let toml = MINIMAL.replace("schema = 1", "schema = 2") + "\n[later]\nkey = 1\n";
    assert_eq!(rejected_line(&toml), at(1));
}

#[test]
fn a_symbol_listed_twice_is_rejected_at_the_second_place() {
    let cases = [
        ("[\"a\", \"ɛ\"]", "[\"a\",\n\"a\"]", 10),
        ("[\"p\", \"pʰ\"]", "[\"p\",\n\"p\"]", 11),
        ("[\"p\", \"pʰ\"]", "[\"p\",\n\"a\"]", 11),
    ];
    for (from, to, line) in cases {
        assert_eq!(rejected_line(&MINIMAL.replace(from, to)), at(line), "{to}");
    }
}

#[test]
fn the_second_place_is_the_later_line_in_either_list_order() {
    let toml = MINIMAL.replace(
        "vowels = [\"a\", \"ɛ\"]\nconsonants = [\"p\", \"pʰ\"]",
        "consonants = [\"a\"]\nvowels = [\"a\"]",
    );
    assert_eq!(rejected_line(&toml), at(10));
}

#[test]
fn a_symbol_may_have_16_bytes_and_no_more() {
    let longest = MINIMAL.replace("\"pʰ\"", &format!("\"{}\"", "b".repeat(16)));
    assert_eq!(rejected_line(&longest), None);
    let longer = MINIMAL.replace("\"pʰ\"", &format!("\"{}\"", "b".repeat(17)));
    assert_eq!(rejected_line(&longer), at(10));
}

#[test]
fn a_large_inventory_loads_in_linear_time() -> Result<(), LoadError> {
    let symbols: Vec<String> = (0..40_000).map(|i| format!("\"s{i}\"")).collect();
    let toml = MINIMAL.replace("\"p\", \"pʰ\"", &symbols.join(", "));
    let start = Instant::now();
    let p = Phonemizer::from_toml_named("t.toml", &toml)?;
    assert_eq!(p.inventory().consonants.len(), 40_000);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
    Ok(())
}

#[test]
fn a_load_error_displays_file_line_and_message() {
    let toml = MINIMAL.replace("schema = 1", "schema = 2");
    let text = Phonemizer::from_toml_named("t.toml", &toml)
        .err()
        .map(|e| e.to_string());
    assert_eq!(text, Some("t.toml:1: unsupported schema 2".to_string()));
}

#[test]
fn inventory_reports_its_version() -> Result<(), LoadError> {
    let p = Phonemizer::from_toml_named("t.toml", MINIMAL)?;
    assert_eq!(p.inventory().version, 1);
    Ok(())
}

#[test]
fn a_pack_loads_its_manifest() -> Result<(), LoadError> {
    let files: &[(&str, &[u8])] = &[("language.toml", MINIMAL.as_bytes())];
    let p = Phonemizer::from_pack(&Pack::new(files))?;
    assert_eq!(p.inventory().vowels, ["a", "ɛ"]);
    assert_eq!(p.inventory().consonants, ["p", "pʰ"]);
    Ok(())
}

#[test]
fn a_missing_or_binary_file_names_the_file() {
    let bad: &[(&str, &[u8])] = &[("language.toml", &[0xff])];
    for files in [&[][..], bad] {
        let error = Phonemizer::from_pack(&Pack::new(files)).err();
        assert_eq!(error.map(|e| e.file), Some("language.toml".to_string()));
    }
}

#[test]
fn a_binary_file_names_the_bad_line() {
    let files: &[(&str, &[u8])] = &[("language.toml", b"schema = 1\n\xff")];
    let error = Phonemizer::from_pack(&Pack::new(files)).err();
    assert_eq!(error.map(|e| e.line), Some(2));
}

const RULES: &str = r#"
[classes]
V = ["a"]

[[pass]]
type = "letters"

[[pass.rule]]
match = "p"
right = ["@V"]
sounds = "pʰ"
examples = [["pa", "pʰa"]]
"#;

fn with_rules(from: &str, to: &str) -> String {
    MINIMAL.to_string() + &RULES.replace(from, to)
}

fn assert_lines(cases: &[(&str, &str, usize)]) {
    for (from, to, line) in cases {
        assert_eq!(rejected_line(&with_rules(from, to)), at(*line), "{to}");
    }
}

#[test]
fn a_rule_pack_loads() {
    assert_eq!(rejected_line(&with_rules("", "")), None);
    let silent = with_rules("sounds = \"pʰ\"", "sounds = \"\"");
    assert_eq!(rejected_line(&silent), None);
}

#[test]
fn an_unknown_key_in_a_rule_is_rejected_by_line() {
    assert_lines(&[("sounds = \"pʰ\"", "sounds = \"pʰ\"\ncolour = 1", 22)]);
}

#[test]
fn an_unknown_symbol_is_rejected_by_line() {
    assert_lines(&[
        ("sounds = \"pʰ\"", "sounds = \"ψ\"", 21),
        ("\"pʰa\"]", "\n\"ψ\"]", 23),
    ]);
}

#[test]
fn a_stress_mark_before_a_consonant_is_rejected_by_line() {
    assert_lines(&[
        ("sounds = \"pʰ\"", "sounds = \"ˈpʰ\"", 21),
        ("\"pʰa\"]", "\"ˈpʰa\"]", 22),
    ]);
}

#[test]
fn an_unknown_class_is_rejected_by_line() {
    assert_lines(&[
        ("[\"@V\"]", "[\"@W\"]", 20),
        ("[\"@V\"]", "[\"a\",\n\"!@W\"]", 21),
        ("[\"@V\"]", "[[\"a\",\n\"@W\"]]", 21),
        ("right = [\"@V\"]", "left = [\"@W\"]", 20),
    ]);
}

#[test]
fn an_empty_match_or_context_item_is_rejected_by_line() {
    assert_lines(&[
        ("match = \"p\"", "match = \"\"", 19),
        ("[\"@V\"]", "[\"\"]", 20),
        ("[\"@V\"]", "[[]]", 20),
    ]);
}

#[test]
fn a_rule_without_examples_is_rejected_by_line() {
    assert_lines(&[
        ("examples = [[\"pa\", \"pʰa\"]]", "examples = []", 18),
        ("examples = [[\"pa\", \"pʰa\"]]", "", 18),
    ]);
}

const BAD_SECTION_VALUES: &[(&str, usize)] = &[
    (
        "[boundary.stress]\nsuffixes = [\"a\",\n\"\"]\nmin_vowels = 1\nrepeat = true",
        13,
    ),
    (
        "[[data]]\nfile = \"w.tsv\"\nlicence = \" \"\nsource = \"test\"",
        13,
    ),
    ("[numbers.fixed]\n\"%\" = \"ψ\"", 12),
];

#[test]
fn bad_section_values_are_rejected_by_line() {
    for &(section, line) in BAD_SECTION_VALUES {
        let toml = format!("{MINIMAL}{section}\n");
        assert_eq!(rejected_line(&toml), at(line), "{section}");
    }
}

#[test]
fn a_number_mark_is_short_and_has_no_digit() {
    let long = "x".repeat(129);
    for group in ["9", " 1", &long] {
        let section = format!("[numbers.format]\ngroup = \"{group}\"\ndecimal = \",\"\n");
        let toml = format!("{MINIMAL}{section}");
        assert_eq!(rejected_line(&toml), at(12), "{group}");
    }
    let section = "[numbers.format]\ngroup = \".\"\ndecimal = \"0\"\n";
    assert_eq!(rejected_line(&format!("{MINIMAL}{section}")), at(13));
}

/// Values that could never be read, or would hide one another.
const UNREADABLE: &[(&str, usize)] = &[
    ("[numbers.fixed]\n\"ab\" = \"a\"", 12),
    ("[numbers.fixed]\n\"1\" = \"a\"", 12),
    ("[numbers.fixed]\n\"% %\" = \"a\"", 12),
    ("[numbers.currencies]\nEUR = { sign = \"e u\", word = \"a\" }", 12),
    (
        "[numbers.currencies]\nEUR = { sign = \"€\", word = \"a\" }\n[numbers.fixed]\n\"€\" = \"a\"",
        12,
    ),
    ("[classes]\nV = [\"İ\"]", 12),
    ("[numbers.units]\n\"e\u{301}\" = \"a\"\n\"é\" = \"a\"", 13),
    ("[numbers.titles]\n\"é\" = \"a\"\n\"e\u{301}\" = \"a\"", 13),
    ("[numbers.units]\n\"\u{301}\" = \"a\"", 12),
    ("[numbers.units]\n\"\u{345}a\" = \"a\"", 12),
];

#[test]
fn unreadable_values_are_rejected_by_line() {
    for &(section, line) in UNREADABLE {
        let toml = format!("{MINIMAL}{section}\n");
        assert_eq!(rejected_line(&toml), at(line), "{section}");
    }
}

#[test]
fn a_fixed_symbol_has_a_length_limit() {
    let fixed = |length: usize| {
        let sign = "‰".repeat(length);
        format!("{MINIMAL}[numbers.fixed]\n\"{sign}\" = \"a\"\n")
    };
    assert_eq!(rejected_line(&fixed(128)), None);
    assert_eq!(rejected_line(&fixed(129)), at(12));
}

#[test]
fn a_sign_is_not_a_clause_mark() {
    let tokens = "[tokens]\njoiners = \"-'\"\ncomma = \",\"\ncolon = \":\"\nquestion = \"?\"\n\
                  exclamation = \"!\"\nfull_stop = \".\"\nellipsis = []\ndashes = \"–\"\n\
                  brackets = \"()\"\nminus = \"−\"\nhyphen_minus = \"-\"\nminus_after = \"(\"\n\
                  lowercase_continues = true\ncamel_split = true\n";
    let fixed = |sign: &str| format!("{MINIMAL}{tokens}[numbers.fixed]\n\"{sign}\" = \"a\"\n");
    for sign in [",", ":", "?", "!", ".", "–", "°.", "a!", "5", "\\u200B"] {
        assert_eq!(rejected_line(&fixed(sign)), at(27), "{sign}");
    }
    for sign in ["%", "(", "−", "½", "²", "!=", "?%"] {
        assert_eq!(rejected_line(&fixed(sign)), None, "{sign}");
    }
    let twice = format!("{}\"%\\u200B\" = \"a\"\n", fixed("%"));
    assert_eq!(rejected_line(&twice), at(28));
}

#[test]
fn a_symbol_holds_no_stress_mark() {
    for symbol in ["pˈ", "pˌ"] {
        let toml = MINIMAL.replace("\"pʰ\"", &format!("\"{symbol}\""));
        assert_eq!(rejected_line(&toml), at(10), "{symbol}");
    }
}

#[test]
fn number_sounds_are_checked_against_the_inventory() {
    let ten = ["\"a\""; 10].join(", ");
    let eight = ["\"a\""; 8].join(", ");
    let section = format!(
        "[numbers.sounds]\nunits = [{ten}]\nteens = [{ten}]\ntens = [{eight}]\n\
         and = \"a\"\nhundred = \"a\"\nthousand = \"a\"\nmillion = \"ψ\"\ndecimal_word = \"ψ\"\n"
    );
    assert_eq!(rejected_line(&format!("{MINIMAL}{section}")), at(18));
    let good = section.replace("million = \"ψ\"", "million = \"a\"");
    assert_eq!(rejected_line(&format!("{MINIMAL}{good}")), None);
}

#[test]
fn many_rules_load_in_linear_time() {
    let rule = "[[pass.rule]]\nmatch = \"p\"\nright = [\"@V\"]\nsounds = \"p\"\nexamples = [[\"p\", \"p\"]]\n";
    let toml = with_rules("", "") + &rule.repeat(20_000);
    let start = Instant::now();
    assert_eq!(rejected_line(&toml), None);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

/// A class of `size` letters and one rule per letter that reads the class.
fn large_class_pack(size: usize) -> String {
    let letters: Vec<char> = ('\u{4e00}'..).take(size).collect();
    let members: Vec<String> = letters.iter().map(|c| format!("\"{c}\"")).collect();
    let rule = |c: &char| {
        format!("[[pass.rule]]\nmatch = \"{c}\"\nright = [\"@C\"]\nsounds = \"p\"\nexamples = [[\"{c}\", \"p\"]]\n")
    };
    let rules: String = letters.iter().map(rule).collect();
    format!(
        "{MINIMAL}[classes]\nC = [{}]\n[[pass]]\ntype = \"letters\"\n{rules}",
        members.join(", ")
    )
}

#[test]
fn a_large_class_used_by_many_rules_loads_in_linear_time() {
    let toml = large_class_pack(8000);
    let start = Instant::now();
    assert_eq!(rejected_line(&toml), None);
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

/// The first line of `rule` is line 14.
fn one_rule(rule: &str) -> String {
    format!("{MINIMAL}[[pass]]\ntype = \"letters\"\n[[pass.rule]]\n{rule}\nsounds = \"p\"\nexamples = [[\"p\", \"p\"]]\n")
}

fn lines_of(item: &str, count: usize) -> String {
    format!("\"{item}\",\n").repeat(count)
}

/// Loads `rule(limit)` and rejects `rule(limit + 1)` at `line`.
fn assert_limit(limit: usize, line: usize, rule: impl Fn(usize) -> String) {
    assert_eq!(rejected_line(&one_rule(&rule(limit))), None);
    assert_eq!(rejected_line(&one_rule(&rule(limit + 1))), at(line));
}

#[test]
fn a_context_side_has_at_most_8_items() {
    for side in ["left", "right"] {
        assert_limit(8, 24, |n| {
            format!("match = \"p\"\n{side} = [\n{}]", lines_of("a", n))
        });
    }
}

#[test]
fn a_context_item_has_at_most_32_alternatives() {
    for side in ["left", "right"] {
        assert_limit(32, 48, |n| {
            format!("match = \"p\"\n{side} = [[\n{}]]", lines_of("a", n))
        });
    }
}

#[test]
fn a_match_and_a_literal_have_at_most_16_characters() {
    assert_limit(16, 14, |n| format!("match = \"{}\"", "ê".repeat(n)));
    assert_limit(16, 16, |n| {
        format!("match = \"p\"\nright = [\n\"{}\"]", "ê".repeat(n))
    });
    assert_limit(16, 17, |n| {
        format!("match = \"p\"\nleft = [[\n\"a\",\n\"{}\"]]", "ê".repeat(n))
    });
}

#[test]
fn a_rule_writes_at_most_16_phonemes() {
    let rule = |n| {
        let sounds = format!("sounds = \"{}\"", "pʰ".repeat(n));
        one_rule("match = \"p\"").replace("sounds = \"p\"", &sounds)
    };
    assert_eq!(rejected_line(&rule(16)), None);
    assert_eq!(rejected_line(&rule(17)), at(15));
}

#[test]
fn a_map_value_has_at_most_16_characters() {
    let fold = |n| {
        let value = "ê".repeat(n);
        format!("{MINIMAL}[fold]\nalphabet = \"a\"\nmap = {{ x = \"{value}\" }}\n")
    };
    assert_eq!(rejected_line(&fold(16)), None);
    assert_eq!(rejected_line(&fold(17)), at(13));
}

#[test]
fn a_class_name_is_not_a_literal() {
    let name = "N".repeat(40);
    let rule = format!("match = \"p\"\nright = [\"!@{name}\"]");
    let toml = one_rule(&rule) + &format!("[classes]\n{name} = [\"a\"]\n");
    assert_eq!(rejected_line(&toml), None);
}

fn assert_section_lines(cases: &[(String, usize)]) {
    for (section, line) in cases {
        let toml = format!("{MINIMAL}{section}\n");
        assert_eq!(rejected_line(&toml), at(*line), "{section}");
    }
}

fn list(item: &str, count: usize) -> String {
    format!("[{}]", vec![format!("\"{item}\""); count].join(", "))
}

fn number_words(units: usize, tens: usize) -> String {
    format!(
        "[numbers.words]\nunits = {}\ntens = {}\nhundred = \"a\"\nthousand = \"a\"\n\
         million = \"a\"\nand = \"a\"",
        list("a", units),
        list("a", tens)
    )
}

const CLOCK: &str = "[numbers.clock]\nhour = \"a\"\nquarter = \"a\"\nhalf = \"a\"\n\
                     to = \"a\"\nminute = \"a\"\nsecond = \"a\"\n";

fn spoken_words() -> String {
    let (two, months) = (list("a", 2), list("a", 12));
    format!(
        "{}\nminus = \"a\"\nvowels = \"a\"\ndate_linking = {two}\n\
         [numbers.calendar]\nmonths = {months}\n{CLOCK}\
         [numbers.ordinal]\nplain = {two}\nformal = {two}",
        number_words(20, 8)
    )
}

fn changed_words(from: &str, to: &str) -> String {
    spoken_words().replacen(from, to, 1)
}

#[test]
fn a_pack_with_every_number_word_loads() {
    let toml = format!("{MINIMAL}{}\n", spoken_words());
    assert_eq!(rejected_line(&toml), None);
}

#[test]
fn a_number_words_section_with_cardinals_alone_still_loads() {
    let toml = format!("{MINIMAL}{}\n", number_words(20, 8));
    assert_eq!(rejected_line(&toml), None);
}

fn assert_needed(parts: &[String]) {
    for part in parts {
        assert_section_lines(&[(changed_words(part, ""), 11)]);
    }
}

#[test]
fn number_words_without_one_of_their_keys_are_rejected() {
    let linking = format!("date_linking = {}\n", list("a", 2));
    let keys = ["minus = \"a\"\n", "vowels = \"a\"\n"].map(String::from);
    assert_needed(&keys);
    assert_needed(&[linking]);
}

#[test]
fn number_words_without_a_section_they_need_are_rejected() {
    let (two, months) = (list("a", 2), list("a", 12));
    let calendar = format!("[numbers.calendar]\nmonths = {months}\n");
    let ordinal = format!("\n[numbers.ordinal]\nplain = {two}\nformal = {two}");
    assert_needed(&[calendar, CLOCK.to_string(), ordinal]);
}

#[test]
fn bad_number_words_are_rejected_by_line() {
    assert_section_lines(&[
        (changed_words("vowels =", "vowel ="), 19),
        (changed_words("minus = \"a\"", "minus = \"\""), 18),
        (changed_words("vowels = \"a\"", "vowels = \" \""), 19),
    ]);
}

#[test]
fn bad_date_endings_and_months_are_rejected_by_line() {
    let (two, three) = (list("a", 2), list("a", 3));
    let months = format!("months = {}", list("a", 12));
    let short = format!("months = {}", list("a", 11));
    let empty = months.replacen("\"a\"", "\"\"", 1);
    assert_section_lines(&[
        (changed_words(&two, &three), 20),
        (changed_words(&two, "[\"a\", \"\"]"), 20),
        (changed_words(&months, &short), 22),
        (changed_words(&months, &empty), 22),
    ]);
}

fn sound_lists(units: &str, teens: &str, tens: &str) -> String {
    format!(
        "[numbers.sounds]\nunits = {units}\nteens = {teens}\ntens = {tens}\nand = \"a\"\n\
         hundred = \"a\"\nthousand = \"a\"\nmillion = \"a\"\ndecimal_word = \"a\""
    )
}

#[test]
fn an_example_that_is_not_a_pair_is_rejected_by_line() {
    assert_lines(&[
        ("[\"pa\", \"pʰa\"]", "\n[\"pa\", \"pʰa\", \"ψ\"]", 23),
        ("[\"pa\", \"pʰa\"]", "\n[\"pa\"]", 23),
    ]);
}

#[test]
fn over_long_number_sounds_are_rejected_by_line() {
    let (ten, eight) = (list("a", 10), list("a", 8));
    let (eleven, nine) = (list("a", 11), list("a", 9));
    assert_section_lines(&[
        (sound_lists(&eleven, &ten, &eight), 12),
        (sound_lists(&ten, &eleven, &eight), 13),
        (sound_lists(&ten, &ten, &nine), 14),
    ]);
}

#[test]
fn over_long_number_words_are_rejected_by_line() {
    assert_section_lines(&[(number_words(21, 8), 12), (number_words(20, 9), 13)]);
}

#[test]
fn an_over_long_calendar_or_ordinal_is_rejected_by_line() {
    let months = list("a", 13);
    let (two, three) = (list("a", 2), list("a", 3));
    assert_section_lines(&[
        (format!("[numbers.calendar]\nmonths = {months}"), 12),
        (
            format!("[numbers.ordinal]\nplain = {three}\nformal = {two}"),
            12,
        ),
        (
            format!("[numbers.ordinal]\nplain = {two}\nformal = {three}"),
            13,
        ),
    ]);
}

#[test]
fn a_bad_class_is_rejected_by_line() {
    assert_lines(&[
        ("V = [\"a\"]", "V = []", 13),
        ("V = [\"a\"]", "V = [\"a\",\n\"\"]", 14),
        ("V = [\"a\"]", "V = [\"a\",\n\"ab\"]", 14),
    ]);
}

#[test]
fn a_bad_context_literal_is_rejected_by_line() {
    assert_lines(&[
        ("[\"@V\"]", "[\"!a\"]", 20),
        ("[\"@V\"]", "[\"a@V\"]", 20),
        ("[\"@V\"]", "[\"a$\"]", 20),
        ("[\"@V\"]", "[\"^\"]", 20),
        ("[\"@V\"]", "[[\"a\",\n\"^a\"]]", 21),
        ("right = [\"@V\"]", "left = [\"$\"]", 20),
    ]);
}

#[test]
fn anchors_on_their_own_side_load() {
    let both = "left = [\"^\"]\nright = [\"$\"]";
    let toml = with_rules("right = [\"@V\"]", both);
    assert_eq!(rejected_line(&toml), None);
}

#[test]
fn a_scope_needs_a_right_context_and_a_context_boundary() {
    let scoped = "right = [\"@V\"]\nscope = \"context\"";
    let boundary = "\n[boundary.context]\nsuffixes = [\"a\"]\nmin_vowels = 1\nrepeat = false\n";
    assert_lines(&[("right = [\"@V\"]", scoped, 21)]);
    assert_lines(&[("right = [\"@V\"]", "scope = \"context\"", 20)]);
    let toml = with_rules("right = [\"@V\"]", scoped) + boundary;
    assert_eq!(rejected_line(&toml), None);
}

#[test]
fn a_letters_pass_without_rules_is_rejected_by_line() {
    assert_section_lines(&[("[[pass]]\ntype = \"letters\"".to_string(), 12)]);
}

#[test]
fn an_empty_example_is_rejected_unless_the_rule_is_silent() {
    assert_lines(&[
        ("[\"pa\", \"pʰa\"]", "\n[\"\", \"pʰa\"]", 23),
        ("[\"pa\", \"pʰa\"]", "\n[\"pa\", \"\"]", 23),
    ]);
    let silent = with_rules(
        "sounds = \"pʰ\"\nexamples = [[\"pa\", \"pʰa\"]]",
        "sounds = \"\"\nexamples = [[\"p\", \"\"]]",
    );
    assert_eq!(rejected_line(&silent), None);
}

fn assert_fixed_section_lines(cases: &[(&str, usize)]) {
    for (section, line) in cases {
        assert_section_lines(&[(section.to_string(), *line)]);
    }
}

/// Sections with `{}` in one spoken string each, and the line of that string.
const LONG_STRINGS: [(&str, usize); 8] = [
    (
        "[numbers.sounds]\n\
         units = [\"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\"]\n\
         teens = [\"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\"]\n\
         tens = [\"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\"]\n\
         and = \"{}\"\nhundred = \"a\"\nthousand = \"a\"\nmillion = \"a\"\n\
         decimal_word = \"a\"",
        15,
    ),
    ("[numbers.units]\nkm = \"{}\"", 12),
    ("[numbers.titles]\nDr = \"{}\"", 12),
    (
        "[numbers.currencies]\nEUR = { sign = \"€\", word = \"{}\" }",
        12,
    ),
    (
        "[numbers.currencies]\nEUR = { sign = \"€\", word = \"a\", minor = \"{}\" }",
        12,
    ),
    ("[numbers.fixed]\n\"%\" = \"{}\"", 12),
    (
        "[numbers.clock]\nhour = \"a\"\nquarter = \"a\"\nhalf = \"a\"\nto = \"a\"\n\
         minute = \"a\"\nsecond = \"{}\"",
        17,
    ),
    ("[numbers.calendar]\nmonths = [\"{}\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\", \"a\"]", 12),
];

fn assert_long_strings(length: usize, rejected: bool) {
    for (section, line) in LONG_STRINGS {
        let section = section.replace("{}", &"ɛ".repeat(length));
        let expected = at(line).filter(|_| rejected);
        let toml = format!("{MINIMAL}{section}\n");
        assert_eq!(rejected_line(&toml), expected, "{section}");
    }
}

#[test]
fn a_spoken_pack_string_may_have_128_characters_and_no_more() {
    assert_long_strings(128, false);
    assert_long_strings(129, true);
}

#[test]
fn empty_fold_values_are_rejected_by_line() {
    assert_fixed_section_lines(&[
        ("[fold]\nalphabet = \"\"\nmap = {}", 12),
        ("[fold]\nalphabet = \"a\"\nmap = { \"b\" = \"\" }", 13),
        ("[fold]\nalphabet = \"a\"\nmap = { \"\" = \"a\" }", 13),
    ]);
}

#[test]
fn a_map_key_of_two_letters_is_rejected_by_line() {
    assert_fixed_section_lines(&[("[fold]\nalphabet = \"a\"\nmap = { \"bc\" = \"a\" }", 13)]);
}

#[test]
fn a_map_key_that_lowercases_to_two_letters_is_rejected_by_line() {
    assert_fixed_section_lines(&[("[fold]\nalphabet = \"a\"\nmap = { \"İ\" = \"a\" }", 13)]);
}

#[test]
fn map_keys_that_read_the_same_letter_are_rejected_by_line() {
    let keys = "[fold]\nalphabet = \"a\"\n[fold.map]\n\"É\" = \"e\"\n\"é\" = \"o\"";
    assert_fixed_section_lines(&[(keys, 15)]);
    let single = "[fold]\nalphabet = \"a\"\nmap = { \"É\" = \"a\" }";
    assert_eq!(rejected_line(&format!("{MINIMAL}{single}\n")), None);
}

#[test]
fn a_second_letters_pass_is_rejected_by_line() {
    let second = "\n[[pass]]\ntype = \"letters\"\n";
    let toml = with_rules("", "") + second.trim_start();
    assert_eq!(rejected_line(&toml), at(24));
}

#[test]
fn counting_vowels_needs_the_vowel_class() {
    let boundary = "[boundary.context]\nsuffixes = [\"a\"]\nmin_vowels = 1\nrepeat = true";
    assert_fixed_section_lines(&[(boundary, 12)]);
    let unused = boundary.replace("min_vowels = 1", "min_vowels = 0");
    assert_eq!(rejected_line(&format!("{MINIMAL}{unused}\n")), None);
}

#[test]
fn empty_or_equal_number_marks_are_rejected_by_line() {
    assert_fixed_section_lines(&[
        ("[numbers.format]\ngroup = \"\"\ndecimal = \",\"", 12),
        ("[numbers.format]\ngroup = \".\"\ndecimal = \"\"", 13),
        ("[numbers.format]\ngroup = \".\"\ndecimal = \".\"", 13),
    ]);
}

#[test]
fn empty_names_and_readings_are_rejected_by_line() {
    assert_fixed_section_lines(&[
        ("[numbers.units]\nkm = \"\"", 12),
        ("[numbers.titles]\nDr = \" \"", 12),
        (
            "[numbers.currencies]\nEUR = { sign = \"\", word = \"a\" }",
            12,
        ),
        (
            "[numbers.currencies]\nEUR = { sign = \"a\", word = \"\" }",
            12,
        ),
        (
            "[numbers.currencies]\nEUR = { sign = \"a\", word = \"a\", minor = \"\" }",
            12,
        ),
        ("[numbers.fixed]\n\"%\" = \"\"", 12),
    ]);
}

#[test]
fn a_list_entry_that_can_never_be_read_is_rejected_by_line() {
    assert_fixed_section_lines(&[
        ("[numbers.units]\n\"k2\" = \"a\"", 12),
        ("[numbers.titles]\n\"a.\" = \"a\"", 12),
        (
            "[numbers.ordinal]\nplain = [\"a\"]\nformal = [\"a\", \"b\"]",
            12,
        ),
    ]);
}

#[test]
fn a_unit_title_or_currency_word_with_a_space_is_rejected_by_line() {
    assert_fixed_section_lines(&[
        ("[numbers.units]\nkm = \"a b\"", 12),
        ("[numbers.titles]\nDr = \"a\\tb\"", 12),
        (
            "[numbers.currencies]\nEUR = { sign = \"€\", word = \"a b\" }",
            12,
        ),
        (
            "[numbers.currencies]\nEUR = { sign = \"€\", word = \"a\", minor = \"a b\" }",
            12,
        ),
    ]);
}

const SIGNS_THAT_CANNOT_BE_TOLD_APART: &[(&str, usize)] = &[
    (
        "[numbers.currencies]\nEUR = { sign = \"a\", word = \"a\" }",
        12,
    ),
    (
        "[numbers.currencies]\nEUR = { sign = \"€1\", word = \"a\" }",
        12,
    ),
    (
        "[numbers.currencies]\nAAA = { sign = \"€\", word = \"a\" }\n\
         BBB = { sign = \"€\", word = \"a\" }",
        13,
    ),
];

#[test]
fn a_currency_sign_that_cannot_be_told_apart_is_rejected_by_line() {
    assert_fixed_section_lines(SIGNS_THAT_CANNOT_BE_TOLD_APART);
}

#[test]
fn an_empty_clock_word_is_rejected_by_line() {
    let clock = "[numbers.clock]\nhour = \"a\"\nquarter = \"a\"\nhalf = \"a\"\nto = \"a\"\n\
                 minute = \"a\"\nsecond = \"\"";
    assert_fixed_section_lines(&[(clock, 17)]);
}

#[test]
fn empty_number_readings_are_rejected_by_line() {
    let (ten, eight) = (list("a", 10), list("a", 8));
    let sounds = sound_lists(&ten, &ten, &eight);
    let words = number_words(20, 8);
    assert_section_lines(&[
        (sounds.replacen("\"a\"", "\"\"", 1), 12),
        (sounds.replace("and = \"a\"", "and = \"\""), 15),
        (
            sounds.replace("decimal_word = \"a\"", "decimal_word = \"\""),
            19,
        ),
        (words.replacen("\"a\"", "\"\"", 1), 12),
        (words.replace("hundred = \"a\"", "hundred = \"\""), 14),
    ]);
}

const TOKENS: &str = r#"[tokens]
joiners = "-"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = ["…"]
dashes = "–"
brackets = "()"
minus = "−"
hyphen_minus = "-"
minus_after = "("
lowercase_continues = true
camel_split = true"#;

fn without_marks(line: &str) -> String {
    match line.split_once(" = ") {
        Some(("ellipsis", _)) => "ellipsis = []".to_string(),
        Some((key, value)) if value.starts_with('"') => format!("{key} = \"\""),
        _ => line.to_string(),
    }
}

#[test]
fn empty_mark_sets_load() {
    let empty: Vec<String> = TOKENS.lines().map(without_marks).collect();
    let toml = format!("{MINIMAL}{}\n", empty.join("\n"));
    assert_eq!(rejected_line(&toml), None);
}

#[test]
fn an_empty_ellipsis_mark_is_rejected_by_line() {
    let good = format!("{MINIMAL}{TOKENS}\n");
    assert_eq!(rejected_line(&good), None);
    assert_section_lines(&[(TOKENS.replace("[\"…\"]", "[\"…\",\n\"\"]"), 19)]);
}

#[test]
fn a_space_is_a_number_group_mark() {
    for mark in [" ", "\u{a0}", "\u{202f}"] {
        let section = format!("[numbers.format]\ngroup = \"{mark}\"\ndecimal = \",\"");
        let toml = format!("{MINIMAL}{section}\n");
        assert_eq!(rejected_line(&toml), None, "{mark:?}");
    }
}

#[test]
fn a_bad_data_path_is_rejected_by_line() {
    let entry =
        |file: &str| format!("[[data]]\nfile = \"{file}\"\nlicence = \"test\"\nsource = \"test\"");
    let bad = [
        "language.toml",
        "../w.tsv",
        "a/../w.tsv",
        "/w.tsv",
        "./language.toml",
        "C:w.tsv",
        "C:../w.tsv",
    ];
    assert_section_lines(&bad.map(|file| (entry(file), 12)));
    let twice = format!("{}\n{}", entry("w.tsv"), entry("w.tsv"));
    assert_section_lines(&[(twice, 16)]);
}

#[test]
fn phonemizer_is_send_and_sync() {
    fn check<T: Send + Sync>() {}
    check::<Phonemizer>();
}

/// The line of the first rule of `context_pack`. Each rule takes 5 lines.
const FIRST_RULE: usize = 13;

fn context_rule(letter: &str, side: &str, items: &str) -> String {
    format!("[[pass.rule]]\nmatch = \"{letter}\"\n{side} = [{items}]\nsounds = \"p\"\nexamples = [[\"p\", \"p\"]]\n")
}

fn context_pack(rules: &[String]) -> String {
    format!("{MINIMAL}[[pass]]\ntype = \"letters\"\n{}", rules.concat())
}

/// The literals `a` to 16 times `a`, as one item of 16 lengths.
fn sixteen_lengths() -> String {
    let literals: Vec<String> = (1..=16).map(|n| format!("\"{}\"", "a".repeat(n))).collect();
    format!("[{}]", literals.join(", "))
}

/// 128 distinct rules of cost 32. The left side is read from its last item,
/// so the 16 lengths are paid for once and the literal 16 times.
fn rules_at_the_budget() -> Vec<String> {
    let many = sixteen_lengths();
    let rule = |n| context_rule("p", "left", &format!("\"x{n}\", {many}"));
    (0..128).map(rule).collect()
}

#[test]
fn a_first_letter_has_a_context_cost_of_at_most_4096() {
    let mut rules = rules_at_the_budget();
    rules.push(context_rule("a", "right", "\"p\""));
    assert_eq!(rejected_line(&context_pack(&rules)), None);
    rules.push(context_rule("p", "right", "\"p\""));
    let line = FIRST_RULE + 5 * 129;
    assert_eq!(rejected_line(&context_pack(&rules)), at(line));
}

#[test]
fn a_rule_without_context_costs_one() {
    let rule = |n| {
        format!("[[pass.rule]]\nmatch = \"p{n}\"\nsounds = \"p\"\nexamples = [[\"p\", \"p\"]]\n")
    };
    let mut rules: Vec<String> = (0..4096).map(rule).collect();
    assert_eq!(rejected_line(&context_pack(&rules)), None);
    rules.push(rule(4096));
    let line = FIRST_RULE + 4 * 4096;
    assert_eq!(rejected_line(&context_pack(&rules)), at(line));
}

/// 63 distinct rules of cost 65: the last item can start at 31 places.
fn rules_that_spread_wide() -> Vec<String> {
    let ends = format!("[\"a\", \"{}\"]", "a".repeat(16));
    let many = sixteen_lengths();
    let rule = |n| context_rule("p", "right", &format!("{ends}, {many}, \"x{n}\""));
    (0..63).map(rule).collect()
}

#[test]
fn every_place_an_item_can_start_at_is_counted() {
    let mut rules = rules_that_spread_wide();
    rules.push(context_rule("p", "right", "\"p\""));
    assert_eq!(rejected_line(&context_pack(&rules)), None);
    rules.push(context_rule("p", "right", "\"a\""));
    let line = FIRST_RULE + 5 * 64;
    assert_eq!(rejected_line(&context_pack(&rules)), at(line));
}

#[test]
fn many_ways_to_split_a_context_are_rejected() {
    let items = format!("\"p\"{}", format!(", {}", sixteen_lengths()).repeat(7));
    let rules = vec![context_rule("a", "left", &items); 70];
    let toml = context_pack(&rules);
    assert!(toml.len() > 90_000);
    assert_eq!(rejected_line(&toml), at(FIRST_RULE));
}

#[test]
fn a_repeated_context_costs_once() {
    let rule = context_rule("p", "right", &sixteen_lengths());
    let toml = context_pack(&vec![rule; 1000]);
    assert_eq!(rejected_line(&toml), None);
}
