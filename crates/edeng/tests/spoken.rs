//! Numbers that are read in words, with a synthetic pack.

use std::error::Error;

use edeng::{Input, Note, Phonemization, Phonemizer, Span, Word};

const PACK: &str = r#"schema = 1
min_engine = "0.1.0-alpha.1"
language = "x"
inventory_version = 1
licence = "x"
source = "x"
[inventory]
vowels = ["a", "e", "o"]
consonants = ["b", "d"]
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
[[pass]]
type = "letters"
[[pass.rule]]
match = "a"
sounds = "a"
examples = [["a", "a"]]
[[pass.rule]]
match = "e"
sounds = "e"
examples = [["e", "e"]]
[[pass.rule]]
match = "o"
sounds = "o"
examples = [["o", "o"]]
[[pass.rule]]
match = "b"
sounds = "b"
examples = [["b", "b"]]
[[pass.rule]]
match = "d"
sounds = "d"
examples = [["d", "d"]]
[spelling]
group = 3
max_unsplit = 4
names = { b = ["b", "e"], d = ["d", "a"] }
vowel_names = { a = ["", "a"] }
[acronym]
min = 2
max = 3
lowercase_over = 1
[numbers.format]
group = "."
decimal = ","
[numbers.units]
d = "bab"
dd = "o"
[numbers.currencies]
EUR = { sign = "€", word = "beb" }
[numbers.titles]
Ob = "dad"
[numbers.fixed]
"%" = "bo"
[numbers.words]
units = ["ab", "bo", "da", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba", "ba"]
tens = ["dob", "dob", "dob", "dob", "dob", "dob", "dob", "dob"]
hundred = "ded"
thousand = "bod"
million = "dod"
and = "e"
minus = "abo"
vowels = "aeo"
date_linking = ["o", "do"]
[numbers.calendar]
months = ["eb", "eb", "eb", "eb", "eb", "eb", "eb", "eb", "eb", "eb", "eb", "eb"]
[numbers.clock]
hour = "de"
quarter = "od"
half = "ade"
to = "ed"
minute = "bed"
second = "deb"
[numbers.ordinal]
plain = ["ed", "ded"]
formal = ["edo", "dedo"]
"#;

type Outcome = Result<(), Box<dyn Error>>;

fn engine() -> Result<Phonemizer, Box<dyn Error>> {
    Ok(Phonemizer::from_toml_named("language.toml", PACK)?)
}

fn listing(entries: &str) -> Result<Phonemizer, Box<dyn Error>> {
    let engine = engine()?;
    let list = engine.parse_lexicon(&format!("written\tsay\tnote\n{entries}"));
    let list = list.map_err(|errors| format!("{errors:?}"))?;
    Ok(engine.with_lexicon(list)?)
}

fn read(text: &str) -> Result<Phonemization, Box<dyn Error>> {
    Ok(engine()?.phonemize(&Input::text(text)))
}

fn words(out: &Phonemization) -> Vec<&Word> {
    let clauses = out.sentences.iter().flat_map(|s| &s.clauses);
    clauses.flat_map(|c| &c.words).collect()
}

fn said(out: &Phonemization) -> String {
    let texts: Vec<_> = out.sentences.iter().map(|s| s.text()).collect();
    texts.join(" ")
}

fn noted(text: &str, end: usize, note: Note) -> Result<Phonemization, Box<dyn Error>> {
    let input = Input::text(text).with_note(Span::new(0, end), note)?;
    Ok(engine()?.phonemize(&input))
}

const AS_TYPED: [(&str, &str); 6] = [
    ("1ed", "boded"),
    ("2,5", "da e ade"),
    ("0,25", "od"),
    ("2.1.2000", "dado ebo da bod"),
    ("1:15", "de bo e od"),
    ("-1ed", "abo boded"),
];

#[test]
fn numbers_in_words_read_like_the_typed_words() -> Outcome {
    for (written, typed) in AS_TYPED {
        let out = read(written)?;
        assert_eq!(said(&out), said(&read(typed)?), "{written}");
        assert!(out.sentences.iter().all(|s| s.skipped.is_empty()));
    }
    Ok(())
}

#[test]
fn a_minus_is_spoken_before_digits_that_stay_unread() -> Outcome {
    let out = read("-5")?;
    assert_eq!(said(&out), said(&read("abo")?));
    let skipped: Vec<_> = out.sentences.iter().flat_map(|s| &s.skipped).collect();
    assert_eq!(skipped, [&Span::new(1, 2)]);
    Ok(())
}

fn skipped(out: &Phonemization) -> Vec<Span> {
    let spans = out.sentences.iter().flat_map(|s| &s.skipped);
    spans.copied().collect()
}

fn assert_reads(rows: &[(&str, &str)]) -> Outcome {
    for (written, typed) in rows {
        assert_eq!(said(&read(written)?), said(&read(typed)?), "{written}");
    }
    Ok(())
}

fn first_parts(out: &Phonemization) -> Option<usize> {
    let first = words(out).first().map(|w| w.parts.clone())?;
    Some(first.iter().map(|part| part.phonemes.len()).sum())
}

#[test]
fn a_fraction_with_a_unit_is_read_after_the_unread_number() -> Outcome {
    let out = read("2,5 d")?;
    assert_eq!(said(&out), said(&read("bab e ade")?));
    assert_eq!(skipped(&out), [Span::new(0, 1), Span::new(2, 3)]);
    assert_reads(&[("0,5 d", "ade bab"), ("0,25 d", "od bab")])?;
    assert!(skipped(&read("0,5 d")?).is_empty());
    Ok(())
}

#[test]
fn money_units_titles_and_symbols_are_spoken() -> Outcome {
    assert_reads(&[
        ("5 d", "bab"),
        ("€5", "beb"),
        ("5 €", "beb"),
        ("€", "beb"),
        ("€2,5", "da e ade beb"),
        ("-€2,5", "abo da e ade beb"),
        ("Ob. ba", "dad ba"),
        ("Ob.", "dad."),
        ("%", "bo"),
    ])?;
    assert!(skipped(&read("€ % Ob. ba")?).is_empty());
    Ok(())
}

#[test]
fn a_unit_word_counts_in_the_acronym_decision() -> Outcome {
    let spelled = first_parts(&read("BA ba")?);
    assert_ne!(spelled, first_parts(&read("BA")?));
    assert_eq!(first_parts(&read("BA 5 d")?), spelled);
    assert_eq!(first_parts(&read("BA €")?), spelled);
    Ok(())
}

#[test]
fn a_caller_entry_changes_a_currency_word_and_no_fixed_symbol() -> Outcome {
    let engine = listing("beb\t/do/\t\nbo\t/da/\t\n")?;
    let money = engine.phonemize(&Input::text("€5"));
    assert_eq!(said(&money), said(&engine.phonemize(&Input::text("beb"))));
    assert_ne!(said(&money), said(&read("beb")?));
    let symbol = engine.phonemize(&Input::text("%"));
    assert_eq!(said(&symbol), said(&read("bo")?));
    Ok(())
}

#[test]
fn a_replacing_note_silences_the_word_of_the_token_it_covers() -> Outcome {
    let respelled = || Note::Respell("do".to_owned());
    for (text, end, typed) in [("€", 3, "do"), ("€5", 4, "do"), ("Ob. ba", 3, "do ba")] {
        let out = noted(text, end, respelled())?;
        assert_eq!(said(&out), said(&read(typed)?), "{text}");
    }
    Ok(())
}

fn assert_unit_alone(text: &str) -> Outcome {
    let out = noted(text, 3, Note::Respell("do".to_owned()))?;
    assert_eq!(said(&out), said(&read("do bab")?), "{text}");
    Ok(())
}

#[test]
fn a_unit_is_read_alone_when_a_note_replaces_its_amount_of_two_and_a_half() -> Outcome {
    assert_unit_alone("2,5 d")
}

#[test]
fn a_unit_is_read_alone_when_a_note_replaces_its_amount_of_a_half() -> Outcome {
    assert_unit_alone("0,5 d")
}

#[test]
fn a_currency_word_is_read_alone_when_a_note_replaces_its_amount() -> Outcome {
    for (text, start, end) in [("€2,5", 3, 6), ("2,5 €", 0, 3)] {
        let note = Note::Respell("do".to_owned());
        let input = Input::text(text).with_note(Span::new(start, end), note)?;
        let out = engine()?.phonemize(&input);
        assert_eq!(said(&out), said(&read("do beb")?), "{text}");
    }
    Ok(())
}

#[test]
fn a_replaced_unit_still_counts_as_written_text() -> Outcome {
    let note = Note::Respell("do".to_owned());
    let input = Input::text("BA 5 dd").with_note(Span::new(5, 7), note)?;
    let out = engine()?.phonemize(&input);
    assert_eq!(first_parts(&out), first_parts(&read("BA ba")?));
    Ok(())
}

#[test]
fn a_note_that_cuts_the_amount_beside_a_sign_is_ignored() -> Outcome {
    let out = noted("€2,5", 4, Note::Respell("do".to_owned()))?;
    let ignored = out.sentences.iter().flat_map(|s| &s.ignored_notes);
    assert_eq!(ignored.count(), 1);
    assert_eq!(said(&out), said(&read("€2,5")?));
    Ok(())
}

#[test]
fn a_phrase_break_over_money_goes_on_each_last_word() -> Outcome {
    let out = noted("€5", 4, Note::PhraseBreak)?;
    let breaks: Vec<_> = words(&out).iter().map(|w| w.phrase_break).collect();
    assert_eq!(breaks, [true]);
    Ok(())
}

#[test]
fn a_pack_without_number_words_reads_names_as_before() -> Outcome {
    let (head, tail) = PACK.split_once("[numbers.words]").ok_or("words")?;
    let (_, rest) = tail.split_once("date_linking").ok_or("linking")?;
    let (_, sections) = rest.split_once("[numbers.calendar]").ok_or("calendar")?;
    let pack = format!("{head}[numbers.calendar]{sections}");
    let engine = Phonemizer::from_toml_named("language.toml", &pack)?;
    let out = engine.phonemize(&Input::text("Ob. 5 d €"));
    assert_eq!(out.sentences.len(), 2);
    assert_eq!(said(&out), said(&read("ob. d")?));
    Ok(())
}

#[test]
fn every_spoken_word_has_the_span_of_its_token() -> Outcome {
    let out = read("ba 1:15")?;
    let spans: Vec<_> = words(&out).iter().map(|w| w.span).collect();
    let token = Span::new(3, 7);
    assert_eq!(spans, [Span::new(0, 2), token, token, token, token]);
    Ok(())
}

#[test]
fn a_caller_entry_does_not_change_a_number_word() -> Outcome {
    let engine = listing("boded\t/do/\t\n")?;
    let out = engine.phonemize(&Input::text("1ed"));
    assert_eq!(said(&out), said(&read("boded")?));
    let typed = engine.phonemize(&Input::text("boded"));
    assert_ne!(said(&typed), said(&out));
    Ok(())
}

#[test]
fn number_words_do_not_count_toward_acronyms() -> Outcome {
    let spelled = read("BA ba")?;
    let beside_number = read("BA 1ed")?;
    let first = words(&beside_number).first().map(|w| &w.parts);
    assert_eq!(first, words(&read("BA")?).first().map(|w| &w.parts));
    assert_ne!(first, words(&spelled).first().map(|w| &w.parts));
    Ok(())
}

#[test]
fn a_trace_lists_the_rules_of_the_spoken_words() -> Outcome {
    let engine = engine()?;
    assert_eq!(engine.trace("1:15"), engine.trace("de bo e od"));
    assert_eq!(engine.trace("1ed"), engine.trace("boded"));
    Ok(())
}

#[test]
fn a_note_on_a_sign_is_heard_where_the_sign_is_read() -> Outcome {
    let out = noted("€2,5", 3, Note::Respell("do".to_owned()))?;
    assert_eq!(said(&out), said(&read("2,5 do")?));
    Ok(())
}

#[test]
fn a_note_that_covers_more_than_a_moved_sign_is_heard_where_it_starts() -> Outcome {
    let cases = [
        ("bb €2,5", 6, "do 2,5"),
        ("bb € 2,5", 7, "do 2,5"),
        ("€ €2,5", 7, "do 2,5"),
        ("€-2,5", 4, "do 2,5"),
    ];
    for (text, end, typed) in cases {
        let out = noted(text, end, Note::Respell("do".to_owned()))?;
        assert_eq!(said(&out), said(&read(typed)?), "{text}");
    }
    Ok(())
}

#[test]
fn a_note_on_a_sign_skips_the_invisible_character_after_it() -> Outcome {
    let out = noted("€\u{200b}2,5", 3, Note::Respell("do".to_owned()))?;
    assert_eq!(said(&out), said(&read("2,5 do")?));
    Ok(())
}

#[test]
fn a_listed_currency_sign_with_an_invisible_character_keeps_the_minus() -> Outcome {
    let pack = PACK.replace(r#"sign = "€""#, "sign = \"€\u{200b}\"");
    let engine = Phonemizer::from_toml_named("language.toml", &pack)?;
    for text in ["€-2,5", "-€2,5"] {
        let out = engine.phonemize(&Input::text(text));
        assert_eq!(said(&out), said(&read(text)?), "{text}");
    }
    Ok(())
}

#[test]
fn a_listed_sign_with_an_invisible_character_is_met() -> Outcome {
    let pack = PACK.replace(r#""%" = "bo""#, "\"*\u{200b}\" = \"bo\"");
    let engine = Phonemizer::from_toml_named("language.toml", &pack)?;
    for text in ["2 *", "2 *\u{200b}"] {
        let out = engine.phonemize(&Input::text(text));
        assert_eq!(said(&out), said(&read("2 %")?), "{text:?}");
    }
    Ok(())
}

#[test]
fn a_number_mark_holds_no_invisible_character() {
    let pack = PACK.replace(r#"group = ".""#, "group = \"\u{200b}\"");
    assert!(Phonemizer::from_toml_named("language.toml", &pack).is_err());
}

#[test]
fn a_trace_reads_each_line_alone() -> Outcome {
    let engine = engine()?;
    let apart = [engine.trace("5"), engine.trace("dd")].concat();
    assert_eq!(engine.trace("5\ndd"), apart);
    Ok(())
}

#[test]
fn a_note_over_a_number_flags_its_words() -> Outcome {
    let loud = noted("1:15", 4, Note::Emphasis)?;
    assert!(words(&loud).iter().all(|w| w.emphasis));
    let broken = noted("1:15", 4, Note::PhraseBreak)?;
    let breaks: Vec<_> = words(&broken).iter().map(|w| w.phrase_break).collect();
    assert_eq!(breaks, [false, false, false, true]);
    Ok(())
}

#[test]
fn a_replacing_note_that_cuts_a_spoken_number_is_ignored() -> Outcome {
    let out = noted("1:15", 1, Note::Respell("ba".to_owned()))?;
    assert_eq!(
        out.sentences.iter().flat_map(|s| &s.ignored_notes).count(),
        1
    );
    assert_eq!(said(&out), said(&read("1:15")?));
    Ok(())
}
