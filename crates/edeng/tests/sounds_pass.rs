//! A `sounds` pass rewrites the sounds of each reading by the sounds around them.

use std::error::Error;

use edeng::{Input, LoadError, Note, Pack, Phonemizer, Sentence, Span};

const HEAD: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"

[inventory]
vowels = ["a", "o"]
consonants = ["k", "r", "s", "t"]

[sound_classes]
C = ["k", "r", "s", "t"]

[[pass]]
type = "letters"
rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
  { match = "o", sounds = "o", examples = [["o", "o"]] },
  { match = "k", sounds = "k", examples = [["k", "k"]] },
  { match = "r", sounds = "r", examples = [["r", "r"]] },
  { match = "s", sounds = "s", examples = [["s", "s"]] },
  { match = "t", sounds = "t", examples = [["t", "t"]] },
]
"#;

const SOUNDS: &str = r#"
[[pass]]
type = "sounds"

[[pass.rule]]
match = "r"
right = [["@C", "$"]]
sounds = ""
examples = [["kart", "kat"], ["kar", "ka"]]

[[pass.rule]]
match = "ka"
left = ["^"]
right = ["s"]
sounds = "ko"
examples = [["kas", "kos"]]
"#;

const TAIL: &str = r#"
[[suffix]]
spelling = "s"
min_stem = 3
forms = [{ sounds = "s" }]
examples = [["taks", "tas"]]

[[suffix]]
spelling = "o"
min_stem = 3
forms = [{ sounds = "o" }]
examples = [["tako", "taro"]]

[[data]]
file = "words.tsv"
licence = "MIT"
source = "test"
"#;

const WORDS: &str = "written\tsay\tnote\nkok\t/kart/\t\ntak\t/tar/\t\n";

type Outcome = Result<(), Box<dyn Error>>;

fn manifest(sounds: &str) -> String {
    format!("{HEAD}{sounds}{TAIL}")
}

fn load(manifest: &str) -> Result<Phonemizer, LoadError> {
    load_with(manifest, WORDS)
}

fn load_with(manifest: &str, words: &str) -> Result<Phonemizer, LoadError> {
    let files = [
        ("language.toml", manifest.as_bytes()),
        ("words.tsv", words.as_bytes()),
    ];
    Phonemizer::from_pack(&Pack::new(&files))
}

fn engine() -> Result<Phonemizer, LoadError> {
    load(&manifest(SOUNDS))
}

fn say(engine: &Phonemizer, text: &str) -> String {
    let out = engine.phonemize(&Input::text(text));
    out.sentences.iter().map(Sentence::text).collect()
}

fn fault(sounds: &str) -> Option<(String, usize, String)> {
    let error = load(&manifest(sounds)).err()?;
    Some((error.file, error.line, error.message))
}

fn line_of(text: &str, needle: &str) -> usize {
    let before = text.find(needle).map_or(text, |at| &text[..at]);
    before.matches('\n').count() + 1
}

#[test]
fn the_pass_rewrites_a_reading_of_the_letter_rules() -> Outcome {
    assert_eq!(say(&engine()?, "kart kara"), "kat kara.");
    Ok(())
}

#[test]
fn a_context_that_names_the_word_end_holds_there() -> Outcome {
    assert_eq!(say(&engine()?, "kar kar-ta"), "ka ka ta.");
    Ok(())
}

#[test]
fn the_pass_rewrites_a_reading_of_the_word_list() -> Outcome {
    assert_eq!(say(&engine()?, "kok"), "kat.");
    Ok(())
}

#[test]
fn the_pass_reads_a_listed_stem_joined_to_its_suffix() -> Outcome {
    assert_eq!(say(&engine()?, "taks tako tak"), "tas taro ta.");
    Ok(())
}

#[test]
fn the_longest_match_wins_and_each_sound_is_read_once() -> Outcome {
    assert_eq!(say(&engine()?, "kas karr"), "kos ka.");
    Ok(())
}

#[test]
fn contexts_read_the_pass_input_and_its_output_is_not_read_again() -> Outcome {
    let sounds = r#"
[[pass]]
type = "sounds"
rule = [
  { match = "r", right = ["@C"], sounds = "", examples = [["kars", "kas"]] },
  { match = "t", left = ["r"], sounds = "s", examples = [["kart", "kas"]] },
  { match = "ka", left = ["^"], right = ["s"], sounds = "ko", examples = [["kas", "kos"]] },
]
"#;
    assert_eq!(say(&load(&manifest(sounds))?, "kart"), "kas.");
    Ok(())
}

fn with_numbers() -> Result<Phonemizer, LoadError> {
    let units = r#"["a", "kart", "a", "a", "a", "a", "a", "a", "a", "a"]"#;
    let ten = ["\"a\""; 10].join(", ");
    let eight = ["\"a\""; 8].join(", ");
    let numbers = format!(
        "\n[numbers.sounds]\nunits = {units}\nteens = [{ten}]\ntens = [{eight}]\nand = \"a\"\n\
         hundred = \"a\"\nthousand = \"a\"\nmillion = \"a\"\ndecimal_word = \"a\"\n\
         [numbers.fixed]\n\"%\" = \"kart\"\n[numbers.words]\nunits = [{twenty}]\n\
         tens = [{eight}]\nhundred = \"a\"\nthousand = \"a\"\nmillion = \"a\"\nand = \"a\"\n\
         minus = \"a\"\nvowels = \"ao\"\ndate_linking = [\"a\", \"a\"]\n\
         [numbers.calendar]\nmonths = [{twelve}]\n[numbers.clock]\nhour = \"a\"\nquarter = \"a\"\n\
         half = \"a\"\nto = \"a\"\nminute = \"a\"\nsecond = \"a\"\n\
         [numbers.ordinal]\nplain = [\"a\", \"a\"]\nformal = [\"a\", \"a\"]\n",
        twenty = ["\"a\""; 20].join(", "),
        twelve = ["\"a\""; 12].join(", ")
    );
    load(&(manifest(SOUNDS) + &numbers))
}

#[test]
fn the_pass_rewrites_a_number_read_with_pack_sounds() -> Outcome {
    assert_eq!(say(&with_numbers()?, "1"), "kat.");
    Ok(())
}

#[test]
fn a_fixed_symbol_skips_the_pass() -> Outcome {
    assert_eq!(say(&with_numbers()?, "%"), "kart.");
    Ok(())
}

#[test]
fn a_pack_without_the_pass_reads_as_before() -> Outcome {
    let engine = load(&manifest(""))?;
    assert_eq!(say(&engine, "kart kok taks"), "kart kart tars.");
    Ok(())
}

#[test]
fn caller_phonemes_are_never_rewritten() -> Outcome {
    let engine = engine()?;
    let caller = engine.parse_lexicon("written\tsay\tnote\nkat\t/kar/\t\nkos\tkar\t\n");
    let engine = engine.with_lexicon(caller.map_err(|e| format!("{e:?}"))?)?;
    assert_eq!(say(&engine, "kat kos"), "kar ka.");
    Ok(())
}

#[test]
fn each_rule_example_runs_with_its_pass() -> Outcome {
    let manifest = manifest(SOUNDS);
    let files = [
        ("language.toml", manifest.as_bytes()),
        ("words.tsv", WORDS.as_bytes()),
    ];
    let (engine, examples) = Phonemizer::from_pack_with_examples(&Pack::new(&files))?;
    let ours = examples
        .iter()
        .filter(|e| e.rule.is_some_and(|(pass, _)| pass == 1));
    let ours: Vec<_> = ours.map(|e| (e.word.as_str(), e.rule)).collect();
    assert_eq!(
        ours,
        [
            ("kart", Some((1, 0))),
            ("kar", Some((1, 0))),
            ("kas", Some((1, 1)))
        ]
    );
    let run = engine.run_pass(1, "kok");
    assert_eq!((run.output.as_str(), run.fired), ("kat", vec![0]));
    let run = engine.run_pass(1, "kara");
    assert_eq!((run.output.as_str(), run.fired), ("kara", vec![]));
    Ok(())
}

#[test]
fn a_symbol_outside_the_inventory_names_the_file_and_line() {
    let cases = [
        ("sounds = \"\"", "sounds = \"x\""),
        ("match = \"r\"", "match = \"x\""),
        ("right = [[\"@C\", \"$\"]]", "right = [\"x\"]"),
    ];
    for (from, bad) in cases {
        let sounds = SOUNDS.replacen(from, bad, 1);
        let line = line_of(&manifest(&sounds), bad);
        let got = fault(&sounds).map(|(file, at, _)| (file, at));
        assert_eq!(got, Some(("language.toml".to_string(), line)), "{bad}");
    }
}

#[test]
fn a_sound_class_holds_inventory_symbols_only() {
    let text = manifest(SOUNDS).replace("C = [\"k\", \"r\", \"s\", \"t\"]", "C = [\"k\", \"x\"]");
    let got = Phonemizer::from_toml_named("language.toml", &text).err();
    let line = line_of(&text, "\"x\"]");
    assert_eq!(got.map(|e| e.line), Some(line));
}

#[test]
fn an_empty_sound_class_names_the_file_and_line() {
    let text = manifest(SOUNDS).replace("C = [\"k\", \"r\", \"s\", \"t\"]", "C = []");
    let got = load(&text).err().map(|e| (e.line, e.message));
    let message = "sound class `C` is empty".to_string();
    assert_eq!(got, Some((line_of(&text, "C = []"), message)));
}

#[test]
fn a_rule_example_output_holds_inventory_symbols_in_each_part() {
    for bad in ["kox", "ka kox"] {
        let sounds = SOUNDS.replacen("[\"kas\", \"kos\"]", &format!("[\"kas\", \"{bad}\"]"), 1);
        let text = manifest(&sounds);
        let got = load(&text).err().map(|e| (e.line, e.message));
        let line = line_of(&text, &format!("\"{bad}\""));
        let message = got.as_ref().map(|(_, m)| m.as_str()).unwrap_or_default();
        let want = format!("bad sounds `{bad}`");
        assert!(message.starts_with(&want), "{message}");
        assert_eq!(got.map(|(at, _)| at), Some(line), "{bad}");
    }
}

#[test]
fn the_loader_rejects_what_a_sounds_rule_cannot_hold() {
    let cases = [
        (
            "right = [[\"@C\", \"$\"]]",
            "right = [\"@D\"]",
            "unknown sound class `@D`",
        ),
        (
            "right = [[\"@C\", \"$\"]]",
            "right = [\"^\"]",
            "misplaced mark in context item `^`",
        ),
        (
            "sounds = \"\"",
            "sounds = \"ˈa\"",
            "a sounds rule writes no stress mark",
        ),
        ("match = \"r\"", "match = \"\"", "`match` is empty"),
        (
            "right = [[\"@C\", \"$\"]]",
            "right = [\"s\"]\nscope = \"context\"",
            "`scope` is for a letters rule only",
        ),
    ];
    for (from, to, message) in cases {
        let got = fault(&SOUNDS.replacen(from, to, 1)).map(|(_, _, m)| m);
        assert_eq!(got.as_deref(), Some(message), "{to}");
    }
}

#[test]
fn the_loader_rejects_bad_contexts_marks_and_missing_parts() {
    let cases = [
        (
            "left = [\"^\"]",
            "left = [\"$\"]",
            "misplaced mark in context item `$`",
        ),
        (
            "left = [\"^\"]",
            "left = [\"@D\"]",
            "unknown sound class `@D`",
        ),
        (
            "right = [[\"@C\", \"$\"]]",
            "right = [\"\"]",
            "empty context item",
        ),
        (
            "match = \"ka\"",
            "match = \"kˈa\"",
            "`kˈa` holds a stress mark",
        ),
        (
            "right = [\"s\"]",
            "right = [\"ˈa\"]",
            "`ˈa` holds a stress mark",
        ),
        (
            "examples = [[\"kas\", \"kos\"]]",
            "examples = []",
            "rule has no examples",
        ),
    ];
    for (from, to, message) in cases {
        let got = fault(&SOUNDS.replacen(from, to, 1)).map(|(_, _, m)| m);
        assert_eq!(got.as_deref(), Some(message), "{to}");
    }
    let empty = fault("\n[[pass]]\ntype = \"sounds\"\n").map(|(_, _, m)| m);
    assert_eq!(empty.as_deref(), Some("a sounds pass has no rules"));
}

#[test]
fn contexts_read_symbol_runs_item_lists_and_negated_classes() -> Outcome {
    let sounds = r#"
[[pass]]
type = "sounds"
rule = [
  { match = "k", right = ["ta"], sounds = "t", examples = [["kta", "tta"]] },
  { match = "s", left = ["@C"], right = ["o", "$"], sounds = "t", examples = [["kso", "kto"]] },
  { match = "o", left = ["!@C"], sounds = "a", examples = [["ao", "aa"]] },
]
"#;
    let engine = load(&manifest(sounds))?;
    assert_eq!(say(&engine, "kta kso ksoa ao o"), "tta kto ksoa aa o.");
    Ok(())
}

#[test]
fn a_rewritten_vowel_keeps_the_stress_of_the_stress_pass() -> Outcome {
    let stress = "\n[[pass]]\ntype = \"stress\"\nstrategy = \"first-full\"\nreduced = [\"o\"]\n\
                  [[pass.example]]\nword = \"kas\"\nout = \"kˈas\"\nrule = \"default\"\n";
    let engine = load(&format!("{HEAD}{stress}{SOUNDS}{TAIL}"))?;
    let plain = load(&format!("{HEAD}{stress}{TAIL}"))?;
    assert_eq!(say(&plain, "kas kart"), "kˈas kˈart.");
    assert_eq!(say(&engine, "kas kart"), "kˈos kˈat.");
    Ok(())
}

#[test]
fn a_caller_stem_with_a_pack_ending_is_rewritten() -> Outcome {
    let engine = engine()?;
    let caller = engine.parse_lexicon("written\tsay\tnote\ntok\t/tar/\t\n");
    let engine = engine.with_lexicon(caller.map_err(|e| format!("{e:?}"))?)?;
    assert_eq!(say(&engine, "tok toks"), "tar tas.");
    Ok(())
}

#[test]
fn a_phoneme_note_is_never_rewritten() -> Outcome {
    let note = Note::Phonemes("kart".to_owned());
    let input = Input::text("kat").with_note(Span::new(0, 3), note)?;
    let out = engine()?.phonemize(&input);
    let text: String = out.sentences.iter().map(Sentence::text).collect();
    assert_eq!(text, "kart.");
    Ok(())
}

#[test]
fn a_sounds_pass_follows_the_letters_pass_and_any_stress_pass() {
    let first = HEAD.replace("type = \"letters\"", "type = \"sounds\"");
    let got = load(&format!("{first}{TAIL}")).err().map(|e| e.message);
    assert_eq!(
        got.as_deref(),
        Some("a sounds pass follows the letters pass")
    );
    let stress = "\n[[pass]]\ntype = \"stress\"\nstrategy = \"first-full\"\nreduced = [\"o\"]\n";
    let late = format!("{HEAD}{SOUNDS}{stress}{TAIL}");
    let got = load(&late).err().map(|e| e.message);
    assert_eq!(
        got.as_deref(),
        Some("a stress pass comes before any sounds pass")
    );
}

#[test]
fn a_second_sounds_pass_reads_the_output_of_the_first() -> Outcome {
    let second = "\n[[pass]]\ntype = \"sounds\"\nrule = [{ match = \"ka\", right = [\"$\"], sounds = \"to\", examples = [[\"kar\", \"to\"]] }]\n";
    let engine = load(&format!("{HEAD}{SOUNDS}{second}{TAIL}"))?;
    assert_eq!(say(&engine, "kar kart"), "to kat.");
    Ok(())
}

const CAMEL: &str = r#"
[tokens]
joiners = "-'"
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
"#;

fn more_words() -> String {
    format!("{WORDS}kotak\t/kar tar/\t\nkaTak\t/kar/\t\n")
}

#[test]
fn a_rule_example_keeps_the_parts_of_a_listed_reading() -> Outcome {
    let examples = "examples = [[\"kart\", \"kat\"], [\"kar\", \"ka\"]]";
    let more = "examples = [[\"kart\", \"kat\"], [\"kar\", \"ka\"], [\"kotak\", \"ka ta\"]]";
    let engine = load_with(
        &manifest(&SOUNDS.replacen(examples, more, 1)),
        &more_words(),
    )?;
    let run = engine.run_pass(1, "kotak");
    assert_eq!((run.output.as_str(), run.fired), ("ka ta", vec![0, 0]));
    assert_eq!(say(&engine, "kotak"), "ka ta.");
    Ok(())
}

#[test]
fn a_rule_example_reads_a_listed_camel_case_word_whole() -> Outcome {
    let engine = load_with(&format!("{}{CAMEL}", manifest(SOUNDS)), &more_words())?;
    let run = engine.run_pass(1, "kaTak");
    assert_eq!((run.output.as_str(), run.fired), ("ka", vec![0]));
    assert_eq!(say(&engine, "kaTak"), "ka.");
    Ok(())
}

#[test]
fn a_rule_example_reads_a_listed_camel_case_hyphen_piece_whole() -> Outcome {
    let words = format!("{WORDS}katak\t/karo/\t\n");
    let engine = load_with(&format!("{}{CAMEL}", manifest(SOUNDS)), &words)?;
    let output = engine.run_pass(1, "kaTak-a").output;
    assert_eq!(output, "karoa");
    assert_eq!(say(&engine, "kaTak-a"), format!("{output}."));
    Ok(())
}

#[test]
fn a_rule_example_rewrites_each_hyphen_piece_then_joins_them() -> Outcome {
    let engine = load_with(&format!("{}{CAMEL}", manifest(SOUNDS)), &more_words())?;
    assert_eq!(say(&engine, "kar-a"), "kaa.");
    assert_eq!(engine.run_pass(1, "kar-a").output, "kaa");
    Ok(())
}

const RESPELLED: &str = "kosa\tkar-a\t\nkotar\tkar-tak\t\nkosak\tkar-a tar-o\t\n";

fn respelling_pack() -> Result<Phonemizer, LoadError> {
    let words = format!("{WORDS}{RESPELLED}");
    load_with(&format!("{}{CAMEL}", manifest(SOUNDS)), &words)
}

#[test]
fn a_respelled_hyphenated_word_reads_as_in_ordinary_text() -> Outcome {
    let engine = respelling_pack()?;
    assert_eq!(say(&engine, "kar-a"), "kaa.");
    assert_eq!(say(&engine, "kosa"), "kaa.");
    assert_eq!(say(&engine, "kosak"), "kaa tao.");
    Ok(())
}

#[test]
fn a_suffix_joins_the_last_hyphen_piece_of_a_respelled_stem() -> Outcome {
    let engine = respelling_pack()?;
    assert_eq!(say(&engine, "kar-taks"), "katas.");
    assert_eq!(say(&engine, "kotars"), "katas.");
    Ok(())
}

#[test]
fn a_suffix_follows_a_respelled_stem_that_ends_in_a_lone_hyphen() -> Outcome {
    let words = format!("{WORDS}kosat\tkar -\t\n");
    let pack =
        format!("{}{CAMEL}", manifest(SOUNDS)).replace("camel_split = true", "camel_split = false");
    assert_eq!(say(&load_with(&pack, &words)?, "kosats"), "ka s.");
    Ok(())
}

#[test]
fn a_suffix_skips_a_lone_hyphen_of_a_respelled_stem_when_camel_case_splits() -> Outcome {
    let words = format!("{WORDS}kosat\tkar -\t\n");
    let engine = load_with(&format!("{}{CAMEL}", manifest(SOUNDS)), &words)?;
    assert_eq!(say(&engine, "kosats"), "kas.");
    Ok(())
}

#[test]
fn a_camel_case_word_in_a_respelling_takes_the_ending_of_its_listed_stem() -> Outcome {
    let words = format!("{WORDS}katak\t/karo/\t\nkosat\tkaTaks\t\n");
    let engine = load_with(&format!("{}{CAMEL}", manifest(SOUNDS)), &words)?;
    assert_eq!(say(&engine, "kaTaks"), "karos.");
    assert_eq!(say(&engine, "kosat"), "karos.");
    Ok(())
}

#[test]
fn a_camel_case_word_in_a_respelling_takes_its_listed_stem_over_its_own_respelling() -> Outcome {
    let words = format!("{WORDS}katak\t/karo/\t\nkaTaks\tkok\t\nkosat\tkaTaks\t\n");
    let engine = load_with(&format!("{}{CAMEL}", manifest(SOUNDS)), &words)?;
    assert_eq!(say(&engine, "kaTaks"), say(&engine, "kok"));
    assert_eq!(say(&engine, "kok"), "kat.");
    assert_eq!(say(&engine, "kosat"), "karos.");
    Ok(())
}

#[test]
fn a_suffix_form_follows_the_last_sound_before_a_silent_hyphen_piece() -> Outcome {
    let silent = "rule = [\n  { match = \"h\", sounds = \"\", examples = [[\"h\", \"\"]] },";
    let forms = "forms = [{ after = [\"k\", \"r\"], sounds = \"s\" }, { sounds = \"t\" }]";
    let pack = format!("{}{CAMEL}", manifest(SOUNDS));
    let pack = pack.replacen("rule = [", silent, 1);
    let pack = pack.replacen("forms = [{ sounds = \"s\" }]", forms, 1);
    let engine = load_with(&pack, &format!("{WORDS}kosat\tkak-h\t\n"))?;
    assert_eq!(say(&engine, "kosats"), "kaks.");
    Ok(())
}

#[test]
fn a_caller_respelling_rewrites_each_hyphen_piece() -> Outcome {
    let engine = respelling_pack()?;
    let note = Note::Respell("kar-a".to_string());
    let out = engine.phonemize(&Input::text("kat").with_note(Span::new(0, 3), note)?);
    let noted: String = out.sentences.iter().map(Sentence::text).collect();
    assert_eq!(noted, "kaa.");
    let caller = engine.parse_lexicon("written\tsay\tnote\nkat\tkar-a\t\n");
    let engine = engine.with_lexicon(caller.map_err(|e| format!("{e:?}"))?)?;
    assert_eq!(say(&engine, "kat"), "kaa.");
    Ok(())
}

#[test]
fn a_rule_example_rewrites_each_hyphen_piece_of_a_respelled_word() -> Outcome {
    let run = respelling_pack()?.run_pass(1, "kosa");
    assert_eq!((run.output.as_str(), run.fired), ("kaa", vec![0]));
    let run = respelling_pack()?.run_pass(1, "kosak");
    assert_eq!((run.output.as_str(), run.fired), ("kaa tao", vec![0, 0]));
    Ok(())
}

fn lengthening(sounds: &str) -> String {
    format!(
        "\n[[pass]]\ntype = \"sounds\"\nrule = [{{ match = \"a\", sounds = \"{sounds}\", examples = [[\"a\", \"{sounds}\"]] }}]\n"
    )
}

#[test]
fn the_sounds_passes_may_lengthen_a_reading_sixteen_times() -> Outcome {
    load(&format!("{HEAD}{}{TAIL}", lengthening(&"a".repeat(16))))?;
    let four = lengthening("aaaa");
    load(&format!("{HEAD}{four}{four}{TAIL}"))?;
    Ok(())
}

#[test]
fn the_loader_rejects_sounds_passes_that_lengthen_a_reading_more() {
    let text = format!(
        "{HEAD}{}{}{TAIL}",
        lengthening("aaaa"),
        lengthening("aaaaa")
    );
    let got = load(&text).err().map(|e| (e.line, e.message));
    let message = "the sounds passes can make a reading more than 16 times longer";
    assert_eq!(got, Some((line_of(&text, "aaaaa"), message.to_string())));
}

/// A run of 7 sounds, `k` or `t` by the bits of `n`.
fn run_of_seven(n: u32) -> String {
    (0..7)
        .map(|bit| if n >> bit & 1 == 1 { 't' } else { 'k' })
        .collect()
}

fn sound_rule(sound: &str, context: &str) -> String {
    format!("  {{ match = \"{sound}\", {context}, sounds = \"{sound}\", examples = [[\"{sound}\", \"{sound}\"]] }},\n")
}

/// 128 distinct rules for `a` of cost 32. The left side is read from its last
/// item, so the 16 lengths are paid for once and the run 16 times.
fn sound_rules_at_the_budget() -> Vec<String> {
    let lengths: Vec<String> = (1..=16).map(|n| format!("\"{}\"", "a".repeat(n))).collect();
    let many = lengths.join(", ");
    let rule = |n| sound_rule("a", &format!("left = [\"{}\", [{many}]]", run_of_seven(n)));
    (0..128).map(rule).collect()
}

fn sounds_pack(rules: &[String]) -> String {
    let rules = rules.concat();
    format!("{HEAD}\n[[pass]]\ntype = \"sounds\"\nrule = [\n{rules}]\n{TAIL}")
}

#[test]
fn a_first_character_has_a_context_cost_of_at_most_4096() -> Outcome {
    let mut rules = sound_rules_at_the_budget();
    rules.push(sound_rule("o", "right = [\"k\"]"));
    load(&sounds_pack(&rules))?;
    rules.push(sound_rule("a", "right = [\"t\"]"));
    let text = sounds_pack(&rules);
    let got = load(&text).err().map(|e| (e.line, e.message));
    let message = "context cost of one first character is over 4096";
    let line = line_of(&text, "right = [\"t\"]");
    assert_eq!(got, Some((line, message.to_string())));
    Ok(())
}

#[test]
fn the_rule_that_exceeds_the_context_budget_is_named() {
    let mut rules = sound_rules_at_the_budget();
    rules.push(sound_rule("a", "right = [\"t\"]"));
    let got = load(&sounds_pack(&rules)).err().and_then(|e| e.rule);
    assert_eq!(got.as_deref(), Some("a"));
}

fn problems(manifest: &str) -> Vec<String> {
    let files = [("language.toml", manifest.as_bytes())];
    let found = Phonemizer::check_pack(&Pack::new(&files));
    found.into_iter().map(|e| e.message).collect()
}

#[test]
fn the_budget_of_rules_with_a_fault_is_not_a_second_problem() {
    let mut rules = sound_rules_at_the_budget();
    rules.push(sound_rule("a", "right = [\"t\"]"));
    rules.push(sound_rule("o", "right = [\"@Nope\"]"));
    assert_eq!(
        problems(&sounds_pack(&rules)),
        ["unknown sound class `@Nope`"]
    );
}

#[test]
fn the_growth_of_faulty_passes_is_not_a_second_problem() {
    let empty = "\n[[pass]]\ntype = \"sounds\"\n";
    let long = [lengthening("aaaa"), lengthening("aaaaa")].concat();
    let got = problems(&format!("{HEAD}{long}{empty}{TAIL}"));
    assert_eq!(got, ["a sounds pass has no rules"]);
}

#[test]
fn a_deleting_sounds_pass_does_not_lift_the_length_limit() {
    let text = format!(
        "{HEAD}{}{}{}{TAIL}",
        lengthening(""),
        lengthening("aaaa"),
        lengthening("aaaaa")
    );
    let got = load(&text).err().map(|e| (e.line, e.message));
    let message = "the sounds passes can make a reading more than 16 times longer";
    assert_eq!(got, Some((line_of(&text, "aaaaa"), message.to_string())));
}
