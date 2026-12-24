//! A `sounds` pass with `scope = "clause"` reads the words of a clause together.

use std::error::Error;

use edeng::{Input, LoadError, Note, NoteError, Pack, Phonemizer, Sentence, Span};
use edeng_testkit::check_linear;

const HEAD: &str = r#"schema = 1
min_engine = "0.1.0"
language = "xx"
inventory_version = 1
licence = "MIT"
source = "test"

[inventory]
vowels = ["a", "o"]
consonants = ["k", "r", "s", "t"]

[tokens]
joiners = "-"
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

[sound_classes]
C = ["k", "r", "s", "t"]
V = ["a", "o"]

[[pass]]
type = "letters"
rule = [
  { match = "a", sounds = "a", examples = [["a", "a"]] },
  { match = "o", sounds = "o", examples = [["o", "o"]] },
  { match = "k", sounds = "k", examples = [["k", "k"]] },
  { match = "r", sounds = "r", examples = [["r", "r"]] },
  { match = "s", sounds = "s", examples = [["s", "s"]] },
  { match = "t", sounds = "t", examples = [["t", "t"]] },
  { match = "h", sounds = "", examples = [["h", ""]] },
]
"#;

const LINKING: &str = r##"
[[pass]]
type = "sounds"
scope = "clause"

[[pass.rule]]
match = "r"
right = [["@C", "$"]]
sounds = ""
examples = [["kart", "kat"], ["kar", "ka"], ["kar, a", "ka a"]]

[[pass.rule]]
match = "r"
right = ["#", "@C"]
sounds = ""
examples = [["kar ta", "ka ta"]]
"##;

type Outcome = Result<(), Box<dyn Error>>;

fn load(sounds: &str) -> Result<Phonemizer, LoadError> {
    Phonemizer::from_toml_named("language.toml", &format!("{HEAD}{sounds}"))
}

fn rules(rules: &str) -> String {
    format!("\n[[pass]]\ntype = \"sounds\"\nscope = \"clause\"\nrule = [\n{rules}\n]\n")
}

fn read(engine: &Phonemizer, input: &Input) -> String {
    let out = engine.phonemize(input);
    let said: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    said.join(" ")
}

fn say(engine: &Phonemizer, text: &str) -> String {
    read(engine, &Input::text(text))
}

fn fault(sounds: &str, needle: &str) -> Option<(usize, String, usize)> {
    let error = load(sounds).err()?;
    let text = format!("{HEAD}{sounds}");
    let before = text.find(needle).map_or("", |at| &text[..at]);
    Some((error.line, error.message, before.matches('\n').count() + 1))
}

#[test]
fn a_context_sees_the_sounds_of_the_next_word() -> Outcome {
    let engine = load(LINKING)?;
    assert_eq!(say(&engine, "kar a"), "kar a.");
    assert_eq!(say(&engine, "kar ta"), "ka ta.");
    Ok(())
}

#[test]
fn a_left_context_sees_the_word_before() -> Outcome {
    let engine = load(&rules(
        r##"{ match = "k", left = ["s", "#"], sounds = "t", examples = [["as ka", "as ta"]] },"##,
    ))?;
    assert_eq!(say(&engine, "as ka ka aska a, ka"), "as ta ka aska a,ka.");
    Ok(())
}

#[test]
fn a_context_reads_past_the_boundary_and_a_whole_word() -> Outcome {
    let engine = load(&rules(
        r##"{ match = "k", right = ["#", "a", "#", "o", "$"], sounds = "t", examples = [["k a o", "t a o"]] },"##,
    ))?;
    assert_eq!(say(&engine, "k a o"), "t a o.");
    assert_eq!(say(&engine, "k a oo"), "k a oo.");
    Ok(())
}

#[test]
fn the_last_word_of_a_clause_has_no_next_word() -> Outcome {
    let engine = load(LINKING)?;
    assert_eq!(say(&engine, "kar, a kar? a kar"), "ka,a ka? a ka.");
    assert_eq!(say(&engine, "kar\na"), "ka. a.");
    Ok(())
}

#[test]
fn the_edges_hold_at_the_ends_of_the_clause_only() -> Outcome {
    let engine = load(&rules(
        r#"{ match = "a", left = ["^"], sounds = "o", examples = [["a a", "o a"]] },
           { match = "a", right = ["$"], sounds = "k", examples = [["ta a", "ta k"]] },"#,
    ))?;
    assert_eq!(say(&engine, "a a a, ta ta"), "o a k,ta tk.");
    Ok(())
}

#[test]
fn a_class_and_a_negated_class_do_not_match_a_boundary() -> Outcome {
    let engine = load(&rules(
        r#"{ match = "r", right = ["!@V"], sounds = "s", examples = [["rt", "st"]] },
           { match = "k", right = ["@C"], sounds = "s", examples = [["kt", "st"]] },"#,
    ))?;
    assert_eq!(say(&engine, "ar ta ak ta arta"), "ar ta ak ta asta.");
    Ok(())
}

#[test]
fn unread_input_between_two_words_ends_what_a_context_sees() -> Outcome {
    let engine = load(LINKING)?;
    assert_eq!(say(&engine, "kar ٣ a"), "ka a.");
    Ok(())
}

#[test]
fn an_unread_symbol_between_two_words_ends_what_a_context_sees() -> Outcome {
    let engine = load(LINKING)?;
    assert_eq!(say(&engine, "kar % a"), "ka a.");
    Ok(())
}

#[test]
fn a_phrase_break_ends_what_a_context_sees() -> Outcome {
    let input = Input::text("kar a").with_note(Span::new(0, 3), Note::PhraseBreak)?;
    assert_eq!(read(&load(LINKING)?, &input), "ka a.");
    Ok(())
}

#[test]
fn caller_phonemes_are_context_but_are_never_rewritten() -> Outcome {
    let engine = load(LINKING)?;
    let caller = engine.parse_lexicon("written\tsay\tnote\nkok\t/kar/\t\nsos\t/a/\t\n");
    let engine = engine.with_lexicon(caller.map_err(|e| format!("{e:?}"))?)?;
    assert_eq!(say(&engine, "kok ta"), "kar ta.");
    assert_eq!(say(&engine, "kar kok"), "ka kar.");
    assert_eq!(say(&engine, "kar sos"), "kar a.");
    assert_eq!(say(&engine, "kok-kar-ta"), "karkata.");
    Ok(())
}

fn with_fixed(symbol: &str) -> Result<Phonemizer, LoadError> {
    let a = |count| vec!["\"a\""; count].join(", ");
    load(&format!(
        "{LINKING}\n[numbers.fixed]\n{symbol}\n[numbers.words]\nunits = [{twenty}]\n\
         tens = [{eight}]\nhundred = \"a\"\nthousand = \"a\"\nmillion = \"a\"\nand = \"a\"\n\
         minus = \"a\"\nvowels = \"ao\"\ndate_linking = [\"a\", \"a\"]\n\
         [numbers.calendar]\nmonths = [{twelve}]\n[numbers.clock]\nhour = \"a\"\nquarter = \"a\"\n\
         half = \"a\"\nto = \"a\"\nminute = \"a\"\nsecond = \"a\"\n\
         [numbers.ordinal]\nplain = [\"a\", \"a\"]\nformal = [\"a\", \"a\"]\n",
        twenty = a(20),
        eight = a(8),
        twelve = a(12)
    ))
}

#[test]
fn a_fixed_symbol_is_context_but_is_never_rewritten() -> Outcome {
    let engine = with_fixed("\"%\" = \"kar\"")?;
    assert_eq!(say(&engine, "% ta"), "kar ta.");
    assert_eq!(say(&engine, "kar %"), "ka kar.");
    let engine = with_fixed("\"%\" = \"a\"")?;
    assert_eq!(say(&engine, "kar %"), "kar a.");
    Ok(())
}

#[test]
fn a_match_does_not_reach_into_caller_phonemes() -> Outcome {
    let engine = load(&rules(
        r#"{ match = "ka", sounds = "to", examples = [["ka", "to"]] },"#,
    ))?;
    let caller = engine.parse_lexicon("written\tsay\tnote\nos\t/a/\t\n");
    let engine = engine.with_lexicon(caller.map_err(|e| format!("{e:?}"))?)?;
    assert_eq!(say(&engine, "k-os ka"), "ka to.");
    Ok(())
}

#[test]
fn a_phoneme_note_is_context_but_is_never_rewritten() -> Outcome {
    let note = Note::Phonemes("or".to_owned());
    let input = Input::text("kar kat ta").with_note(Span::new(4, 7), note)?;
    assert_eq!(read(&load(LINKING)?, &input), "kar or ta.");
    Ok(())
}

#[test]
fn a_respelling_note_is_rewritten() -> Outcome {
    let note = Note::Respell("kar".to_owned());
    let input = Input::text("kat ta").with_note(Span::new(0, 3), note)?;
    assert_eq!(read(&load(LINKING)?, &input), "ka ta.");
    Ok(())
}

/// Drops every `k`, and an `s` at the end of a word before a `t`.
const EMPTYING: &str = r##"
{ match = "k", sounds = "", examples = [["kar", "ar"]] },
{ match = "s", right = ["#", "t"], sounds = "", examples = [["as ta", "a ta"]] },
"##;

fn respelled(text: &str, notes: &[(usize, usize, &str)]) -> Result<Input, NoteError> {
    let input = Input::text(text);
    notes.iter().try_fold(input, |input, (start, end, say)| {
        input.with_note(Span::new(*start, *end), Note::Respell((*say).into()))
    })
}

#[test]
fn a_respelling_that_a_clause_pass_empties_is_ignored() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let input = respelled("kat ta", &[(0, 3, "k")])?;
    assert_eq!(read(&engine, &input), "at ta.");
    assert_eq!(engine.phonemize(&input).ignored_notes, [Span::new(0, 3)]);
    Ok(())
}

#[test]
fn the_other_notes_of_the_clause_still_apply() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let input = respelled("tat kat sat", &[(0, 3, "so"), (4, 7, "k"), (8, 11, "to")])?;
    assert_eq!(read(&engine, &input), "so at to.");
    assert_eq!(engine.phonemize(&input).ignored_notes, [Span::new(4, 7)]);
    Ok(())
}

#[test]
fn a_restored_text_can_empty_the_note_beside_it() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let input = respelled("ra ta", &[(0, 2, "s"), (3, 5, "k")])?;
    assert_eq!(read(&engine, &input), "ra ta.");
    let ignored = [Span::new(0, 2), Span::new(3, 5)];
    assert_eq!(engine.phonemize(&input).ignored_notes, ignored);
    Ok(())
}

#[test]
fn an_emptied_note_gives_back_the_punctuation_it_covers() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let input = respelled("ra. ta, o", &[(0, 6, "k")])?;
    assert_eq!(read(&engine, &input), "ra. ta,o.");
    let sentences = engine.phonemize(&input).sentences;
    let listed: Vec<_> = sentences.iter().map(|s| s.ignored_notes.len()).collect();
    assert_eq!(listed, [1, 0]);
    Ok(())
}

/// A phoneme note, then notes that each empty once the text of the next is back.
fn chained(words: usize) -> Result<Input, NoteError> {
    let input = Input::text("ta ".repeat(words));
    let input = input.with_note(Span::new(0, 2), Note::Phonemes("o".into()))?;
    (1..words).try_fold(input, |input, at| {
        let say = if at + 1 == words { "k" } else { "s" };
        input.with_note(Span::new(at * 3, at * 3 + 2), Note::Respell(say.into()))
    })
}

#[test]
fn notes_that_empty_one_after_another_are_all_ignored() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let input = chained(40)?;
    assert_eq!(read(&engine, &input), format!("o{}.", " ta".repeat(39)));
    assert_eq!(engine.phonemize(&input).ignored_notes.len(), 39);
    Ok(())
}

/// A respelling that keeps its sound, then `emptied` notes as in [`chained`].
fn kept_before_chain(emptied: usize) -> Result<Input, NoteError> {
    let says = |at| match at {
        0 => "o",
        _ if at == emptied => "k",
        _ => "s",
    };
    let notes: Vec<_> = (0..=emptied)
        .map(|at| (at * 3, at * 3 + 2, says(at)))
        .collect();
    respelled(&"ta ".repeat(emptied + 1), &notes)
}

#[test]
fn a_long_chain_of_emptied_notes_drops_the_other_respellings_too() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let short = kept_before_chain(7)?;
    assert_eq!(read(&engine, &short), format!("o{}.", " ta".repeat(7)));
    assert_eq!(engine.phonemize(&short).ignored_notes.len(), 7);
    let long = kept_before_chain(8)?;
    assert_eq!(read(&engine, &long), format!("ta{}.", " ta".repeat(8)));
    assert_eq!(engine.phonemize(&long).ignored_notes.len(), 9);
    Ok(())
}

#[test]
fn notes_that_are_empty_at_the_same_time_are_all_ignored() -> Outcome {
    let engine = load(&rules(
        r##"
{ match = "k", sounds = "", examples = [["kar", "ar"]] },
{ match = "s", right = ["#", "k"], sounds = "", examples = [["as ka", "a a"]] },
"##,
    ))?;
    let alone = respelled("ra ta", &[(0, 2, "s")])?;
    assert_eq!(read(&engine, &alone), "s ta.");
    let both = respelled("ra ta", &[(0, 2, "s"), (3, 5, "k")])?;
    assert_eq!(read(&engine, &both), "ra ta.");
    assert_eq!(engine.phonemize(&both).ignored_notes.len(), 2);
    Ok(())
}

#[test]
fn an_emptied_respelling_of_hyphen_pieces_is_ignored() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let input = respelled("ra-ra ta", &[(0, 5, "k-k")])?;
    assert_eq!(engine.phonemize(&input).ignored_notes, [Span::new(0, 5)]);
    Ok(())
}

#[test]
fn notes_that_empty_one_after_another_take_linear_time() -> Outcome {
    let engine = load(&rules(EMPTYING))?;
    let work = |input: &Result<Input, NoteError>| {
        let out = input.as_ref().map(|input| engine.phonemize(input));
        assert!(out.is_ok_and(|out| !out.ignored_notes.is_empty()));
    };
    check_linear(8_000, chained, work)?;
    Ok(())
}

#[test]
fn a_hyphen_joins_and_a_camel_part_has_a_boundary() -> Outcome {
    let engine = load(&rules(
        r##"{ match = "r", right = ["#", "a"], sounds = "s", examples = [["kar a", "kas a"]] },
            { match = "r", right = ["a"], sounds = "t", examples = [["ra", "ta"]] },"##,
    ))?;
    assert_eq!(say(&engine, "karA kar-a"), "kas a kata.");
    Ok(())
}

#[test]
fn a_hyphen_between_spaces_ends_a_context() -> Outcome {
    let engine = load(LINKING)?;
    for dash in ["-", "--", "- -", "\u{ad}-", "-\u{200b}"] {
        assert_eq!(say(&engine, &format!("kar {dash} a")), "ka a.", "{dash:?}");
        assert_eq!(engine.phonemize(&Input::text(dash)).skipped, []);
    }
    assert_eq!(say(&engine, "kar\nkar - a"), "ka. ka a.");
    Ok(())
}

#[test]
fn a_hyphen_that_touches_a_word_ends_no_context() -> Outcome {
    let engine = load(LINKING)?;
    for text in ["kar- a", "kar -a", "- kar a", "kar a -"] {
        assert_eq!(say(&engine, text), "kar a.", "{text}");
    }
    Ok(())
}

#[test]
fn a_joiner_that_is_also_a_bracket_ends_no_context() -> Outcome {
    let quotes = HEAD
        .replace("joiners = \"-\"", "joiners = \"-'\"")
        .replace("brackets = \"\"", "brackets = \"'\"");
    let engine = Phonemizer::from_toml_named("language.toml", &format!("{quotes}{LINKING}"))?;
    assert_eq!(say(&engine, "kar ' a '"), "kar a.");
    assert_eq!(say(&engine, "kar - a"), "ka a.");
    Ok(())
}

#[test]
fn a_word_without_sounds_is_not_seen() -> Outcome {
    let engine = load(LINKING)?;
    assert_eq!(say(&engine, "kar h a"), "kar a.");
    assert_eq!(say(&engine, "kar h ta"), "ka ta.");
    assert_eq!(say(&engine, "kar h"), "ka.");
    Ok(())
}

#[test]
fn each_word_keeps_its_own_sounds_and_span() -> Outcome {
    let out = load(LINKING)?.phonemize(&Input::text("kar h r ta"));
    let words = out.sentences.iter().flat_map(|s| &s.clauses);
    let words = words.flat_map(|c| &c.words);
    let counts = words.map(|w| (w.span, w.parts.iter().map(|p| p.phonemes.len()).sum()));
    let counts: Vec<(Span, usize)> = counts.collect();
    let want = [
        (Span::new(0, 3), 2),
        (Span::new(4, 5), 0),
        (Span::new(6, 7), 0),
        (Span::new(8, 10), 2),
    ];
    assert_eq!(counts, want);
    Ok(())
}

#[test]
fn a_later_clause_pass_reads_what_the_earlier_one_wrote() -> Outcome {
    let second = rules(
        r##"{ match = "a", right = ["#", "t"], sounds = "o", examples = [["kar ta", "ko ta"]] },"##,
    );
    let engine = load(&format!("{LINKING}{second}"))?;
    assert_eq!(say(&engine, "kar ta"), "ko ta.");
    assert_eq!(say(&engine, "ka r ta"), "ko ta.");
    Ok(())
}

#[test]
fn a_word_pass_runs_before_a_clause_pass() -> Outcome {
    let word = "\n[[pass]]\ntype = \"sounds\"\nrule = [\n  { match = \"s\", right = [\"$\"], \
                sounds = \"r\", examples = [[\"kas\", \"kar\"]] },\n]\n";
    let engine = load(&format!("{word}{LINKING}"))?;
    assert_eq!(say(&engine, "kas a kas ta"), "kar a ka ta.");
    Ok(())
}

#[test]
fn a_rewritten_vowel_keeps_its_stress() -> Outcome {
    let stress = "\n[[pass]]\ntype = \"stress\"\nstrategy = \"first-full\"\nreduced = [\"o\"]\n\
                  [[pass.example]]\nword = \"kas\"\nout = \"kˈas\"\nrule = \"default\"\n";
    let sounds = rules(
        r##"{ match = "a", right = ["#", "t"], sounds = "o", examples = [["ka ta", "kˈo tˈa"]] },"##,
    );
    let engine = load(&format!("{stress}{sounds}"))?;
    assert_eq!(say(&engine, "ka ta"), "kˈo tˈa.");
    Ok(())
}

#[test]
fn a_rule_example_is_a_text_and_its_pass_reads_it_whole() -> Outcome {
    let manifest = format!("{HEAD}{LINKING}");
    let files = [("language.toml", manifest.as_bytes())];
    let (engine, examples) = Phonemizer::from_pack_with_examples(&Pack::new(&files))?;
    let ours = examples.iter().filter_map(|e| Some((e, e.rule?)));
    let ours: Vec<_> = ours.filter(|(_, (pass, _))| *pass == 1).collect();
    assert_eq!(ours.len(), 4);
    for (example, (pass, rule)) in ours {
        let run = engine.run_pass(pass, &example.word);
        assert_eq!(run.output, example.expected);
        assert_eq!(run.fired, [rule], "{}", example.word);
    }
    Ok(())
}

#[test]
fn an_example_run_stops_at_its_own_pass() -> Outcome {
    let second = rules(r#"{ match = "a", sounds = "o", examples = [["kar ta", "ko to"]] },"#);
    let engine = load(&format!("{LINKING}{second}"))?;
    let first = engine.run_pass(1, "kar ta");
    assert_eq!((first.output.as_str(), first.fired), ("ka ta", vec![1]));
    let second = engine.run_pass(2, "kar ta");
    assert_eq!(
        (second.output.as_str(), second.fired),
        ("ko to", vec![0, 0])
    );
    Ok(())
}

#[test]
fn only_a_sounds_pass_takes_the_clause_scope() {
    let letters = HEAD.replace(
        "type = \"letters\"",
        "type = \"letters\"\nscope = \"clause\"",
    );
    let error = Phonemizer::from_toml_named("language.toml", &letters).err();
    let message = "`scope` is for a sounds pass only";
    let want = letters
        .find("scope = ")
        .map(|at| letters[..at].matches('\n').count() + 1);
    assert_eq!(error.as_ref().map(|e| e.message.as_str()), Some(message));
    assert_eq!(error.map(|e| e.line), want);
    let stress = "\n[[pass]]\ntype = \"stress\"\nscope = \"clause\"\nstrategy = \"first-full\"\n\
                  reduced = [\"o\"]\n[[pass.example]]\nword = \"kas\"\nout = \"kˈas\"\nrule = \"default\"\n";
    let got = fault(stress, "scope = ");
    assert_eq!(
        got.map(|(at, m, want)| (at == want, m)),
        Some((true, message.into()))
    );
}

#[test]
fn a_misplaced_scope_is_the_error_when_a_word_pass_follows() {
    let letters = HEAD.replace(
        "type = \"letters\"",
        "type = \"letters\"\nscope = \"clause\"",
    );
    let sounds = LINKING.replace("scope = \"clause\"\n", "");
    let source = format!("{letters}{sounds}");
    let error = Phonemizer::from_toml_named("language.toml", &source).err();
    let message = "`scope` is for a sounds pass only";
    assert_eq!(error.map(|e| e.message), Some(message.into()));
}

#[test]
fn a_word_pass_after_a_clause_pass_is_an_error() {
    let word =
        "\n[[pass]]\ntype = \"sounds\" # late\nrule = [\n  { match = \"s\", sounds = \"t\", \
                examples = [[\"s\", \"t\"]] },\n]\n";
    let got = fault(&format!("{LINKING}{word}"), "# late");
    let message =
        "a sounds pass that reads single words comes before any with `scope = \"clause\"`";
    assert_eq!(
        got.map(|(at, m, want)| (at == want, m)),
        Some((true, message.into()))
    );
}

#[test]
fn a_symbol_cannot_hold_the_boundary_mark() {
    for symbol in ["#", "t#"] {
        let pack = HEAD.replacen("\"s\", \"t\"]", &format!("\"s\", \"t\", \"{symbol}\"]"), 1);
        let error = Phonemizer::from_toml_named("t.toml", &pack).err();
        let found = error.map(|e| (e.file, e.line, e.message));
        let message = format!("bad symbol `{symbol}`: `#` marks a word boundary in a rule");
        assert_eq!(found, Some(("t.toml".into(), 10, message)));
    }
}

#[test]
fn a_boundary_mark_needs_a_clause_pass() {
    let sounds = LINKING.replace("scope = \"clause\"\n", "");
    let got = fault(&sounds, "[\"#\", \"@C\"]");
    let message = "`#` needs `scope = \"clause\"` in its pass";
    assert_eq!(
        got.map(|(at, m, want)| (at == want, m)),
        Some((true, message.into()))
    );
}

#[test]
fn a_boundary_mark_stands_alone_in_a_context() {
    for bad in ["k#", "!#"] {
        let sounds = LINKING.replace("[\"#\", \"@C\"]", &format!("[\"{bad}\"]"));
        let got = fault(&sounds, bad).map(|(at, m, want)| (at == want, m));
        let message = format!("misplaced mark in context item `{bad}`");
        assert_eq!(got, Some((true, message)));
    }
    let sounds = LINKING.replacen("match = \"r\"", "match = \"r#\"", 1);
    let got = fault(&sounds, "r#").map(|(at, _, want)| at == want);
    assert_eq!(got, Some(true));
}
