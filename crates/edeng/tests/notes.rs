//! Text notes, with a synthetic pack.

use std::error::Error;

use edeng::{Input, Note, Phonemization, Phonemizer, ReadAs, Sentence, Span, Word};
use edeng_testkit::check_linear;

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
match = "o"
sounds = "o"
examples = [["o", "o"]]
[[pass.rule]]
match = "b"
sounds = "b"
examples = [["b", "b"]]
[spelling]
group = 3
max_unsplit = 4
names = { b = ["b", "e"], d = ["d", "a"] }
vowel_names = { a = ["", "a"] }
[acronym]
min = 2
max = 3
lowercase_over = 1
"#;

type Outcome = Result<(), Box<dyn Error>>;

fn engine() -> Result<Phonemizer, Box<dyn Error>> {
    let engine = Phonemizer::from_toml_named("language.toml", PACK)?;
    let list = engine.parse_lexicon("written\tsay\tnote\nbo\t/do/\t\n");
    let list = list.map_err(|errors| format!("{errors:?}"))?;
    Ok(engine.with_lexicon(list)?)
}

fn noted(text: &str, notes: &[(usize, usize, Note)]) -> Result<Phonemization, Box<dyn Error>> {
    let mut input = Input::text(text);
    for (start, end, note) in notes {
        input = input.with_note(Span::new(*start, *end), note.clone())?;
    }
    Ok(engine()?.phonemize(&input))
}

#[test]
fn a_note_inside_a_number_applies_as_on_other_unread_digits() -> Outcome {
    let out = noted("-12 a", &[(0, 2, Note::Respell("bo".into()))])?;
    assert!(out.ignored_notes.is_empty(), "{:?}", out.ignored_notes);
    Ok(())
}

fn said(out: &Phonemization) -> String {
    let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
    texts.join(" ")
}

fn words(out: &Phonemization) -> Vec<&Word> {
    let clauses = out.sentences.iter().flat_map(|s| &s.clauses);
    clauses.flat_map(|c| &c.words).collect()
}

fn spans(out: &Phonemization) -> Vec<Span> {
    words(out).iter().map(|w| w.span).collect()
}

fn phonemes(ipa: &str) -> Note {
    Note::Phonemes(ipa.into())
}

fn respell(say: &str) -> Note {
    Note::Respell(say.into())
}

#[test]
fn bad_spans_are_errors_that_name_the_span() -> Outcome {
    for (start, end) in [(1, 1), (3, 2), (0, 9), (0, 4), (8, 9)] {
        let input = Input::text("ba é ba");
        let error = input.with_note(Span::new(start, end), Note::Emphasis);
        let error = error.err().ok_or("no error")?;
        assert_eq!(error.span, Span::new(start, end));
        let error: Box<dyn Error> = Box::new(error);
        assert!(error
            .to_string()
            .starts_with(&format!("bytes {start}..{end}: ")));
    }
    Ok(())
}

#[test]
fn overlapping_spans_are_errors_and_adjacent_ones_are_not() -> Outcome {
    let noted = Input::text("ba ba ba").with_note(Span::new(2, 5), Note::Emphasis)?;
    for (start, end) in [(2, 5), (0, 3), (4, 8), (3, 4), (0, 8)] {
        let other = noted
            .clone()
            .with_note(Span::new(start, end), Note::Emphasis);
        assert!(other.is_err(), "{start}..{end}");
    }
    let both = noted.with_note(Span::new(0, 2), Note::Emphasis)?;
    both.with_note(Span::new(5, 8), Note::PhraseBreak)?;
    Ok(())
}

#[test]
fn a_replacing_note_cannot_span_lines() -> Outcome {
    for note in [phonemes("a"), respell("a")] {
        let input = Input::text("ba\nba").with_note(Span::new(0, 5), note);
        assert!(input.is_err());
    }
    let out = noted("ba\nba", &[(0, 5, Note::Emphasis)])?;
    assert_eq!(words(&out).iter().filter(|w| w.emphasis).count(), 2);
    Ok(())
}

#[test]
fn flags_go_to_every_word_wholly_inside_the_span() -> Outcome {
    let notes = [(0, 5, Note::Emphasis), (6, 8, Note::PhraseBreak)];
    let out = noted("ba ba ba", &notes)?;
    let flags: Vec<_> = words(&out)
        .iter()
        .map(|w| (w.emphasis, w.phrase_break))
        .collect();
    assert_eq!(flags, [(true, false), (true, false), (false, true)]);
    Ok(())
}

#[test]
fn a_span_that_cuts_a_word_applies_to_no_part_of_it() -> Outcome {
    let out = noted("bab ba", &[(1, 6, Note::Emphasis)])?;
    let flags: Vec<_> = words(&out).iter().map(|w| w.emphasis).collect();
    assert_eq!(flags, [false, true]);
    for note in [phonemes("o"), respell("o")] {
        let out = noted("bab ba", &[(1, 6, note)])?;
        assert_eq!(said(&out), "bab ba.");
        assert_eq!(out.ignored_notes, [Span::new(1, 6)]);
    }
    Ok(())
}

#[test]
fn a_replacing_note_makes_one_word_of_the_covered_text() -> Outcome {
    for note in [phonemes("dˈo a"), respell("/dˈo a/")] {
        let out = noted("ba, ٣ ba. ba", &[(0, 10, note)])?;
        assert_eq!(said(&out), "dˈo a ba.");
        assert_eq!(spans(&out), [Span::new(0, 10), Span::new(11, 13)]);
        assert!(out.skipped.is_empty());
    }
    Ok(())
}

#[test]
fn a_replacing_note_may_cover_text_without_words() -> Outcome {
    let out = noted("ba ٣ ba", &[(3, 5, respell("bo"))])?;
    assert_eq!(said(&out), "ba bo ba.");
    assert!(out.skipped.is_empty());
    Ok(())
}

fn unusable() -> impl Iterator<Item = Note> {
    let long = "a".repeat(129);
    let said = ["", "٣", "/zz/", "e", &long].map(respell);
    let written = [" ", "zzz", "a."].map(phonemes);
    said.into_iter().chain(written)
}

#[test]
fn a_note_that_cannot_be_applied_is_listed_and_its_text_is_read() -> Outcome {
    for note in unusable() {
        let out = noted("ba ba", &[(0, 2, note.clone())])?;
        assert_eq!(out.ignored_notes, [Span::new(0, 2)], "{note:?}");
        assert!(out.skipped.is_empty(), "{note:?}");
        assert_eq!(said(&out), "ba ba.", "{note:?}");
    }
    Ok(())
}

#[test]
fn a_note_that_cuts_a_word_is_listed_once_in_its_sentence() -> Outcome {
    let out = noted("ba. bab ba", &[(5, 10, respell("o"))])?;
    assert_eq!(said(&out), "ba. bab ba.");
    assert_eq!(out.ignored_notes, [Span::new(5, 10)]);
    let listed: Vec<_> = out.sentences.iter().map(|s| &s.ignored_notes).collect();
    assert_eq!(listed, [&vec![], &vec![Span::new(5, 10)]]);
    Ok(())
}

#[test]
fn an_ignored_note_on_a_line_without_words_is_listed() -> Outcome {
    let out = noted("ba\n \nba", &[(3, 4, phonemes("zz"))])?;
    assert_eq!(out.ignored_notes, [Span::new(3, 4)]);
    assert_eq!(out.sentences.len(), 2);
    Ok(())
}

#[test]
fn invisible_characters_after_a_word_are_not_part_of_it_for_notes() -> Outcome {
    for mark in ['\u{ad}', '\u{200c}', '\u{200f}', '\u{feff}'] {
        let text = format!("ba{mark} ba");
        let out = noted(&text, &[(0, 2, respell("o"))])?;
        assert_eq!(said(&out), "o ba.", "{mark:?}");
        assert!(out.ignored_notes.is_empty(), "{mark:?}");
        let flagged = noted(&text, &[(0, 2, Note::Emphasis)])?;
        let flags: Vec<_> = words(&flagged).iter().map(|w| w.emphasis).collect();
        assert_eq!(flags, [true, false], "{mark:?}");
        let stop = noted(&format!("ba.{mark} ba"), &[(0, 3, respell("o"))])?;
        assert_eq!(said(&stop), "o ba.", "{mark:?}");
    }
    Ok(())
}

#[test]
fn skipped_text_never_overlaps_an_applied_replacement() -> Outcome {
    let out = noted("100%", &[(3, 4, respell("bo"))])?;
    assert_eq!(out.skipped, [Span::new(0, 3)]);
    let split = noted("100%", &[(1, 2, respell("bo"))])?;
    assert_eq!(split.skipped, [Span::new(0, 1), Span::new(2, 4)]);
    Ok(())
}

#[test]
fn a_note_beats_both_word_lists_and_acronym_reading() -> Outcome {
    assert_eq!(said(&noted("bo", &[])?), "do.");
    assert_eq!(said(&noted("bo", &[(0, 2, phonemes("a"))])?), "a.");
    assert_eq!(said(&noted("bo", &[(0, 2, respell("ba"))])?), "ba.");
    assert_eq!(said(&noted("BA o o", &[(0, 2, phonemes("a"))])?), "a o o.");
    Ok(())
}

#[test]
fn a_replaced_word_still_counts_as_written_text_for_acronyms() -> Outcome {
    let out = noted("oo BA", &[(0, 2, phonemes("a"))])?;
    assert_eq!(said(&out), "a bˌeˈa.");
    Ok(())
}

#[test]
fn read_as_letters_spells_each_covered_word() -> Outcome {
    let letters = Note::ReadAs(ReadAs::Letters);
    let out = noted("ba b-a bo", &[(0, 9, letters.clone())])?;
    assert_eq!(said(&out), "bˌeˈa bˌeˈa do.");
    assert_eq!(said(&noted("ba", &[(0, 1, letters)])?), "ba.");
    Ok(())
}

#[test]
fn read_as_number_and_date_change_nothing_yet() -> Outcome {
    for kind in [ReadAs::Number, ReadAs::Date] {
        let out = noted("ba bo", &[(0, 5, Note::ReadAs(kind))])?;
        assert_eq!(out, noted("ba bo", &[])?);
    }
    Ok(())
}

#[test]
fn notes_count_bytes_across_lines() -> Outcome {
    let out = noted("ba\nba ba", &[(6, 8, phonemes("o"))])?;
    assert_eq!(said(&out), "ba. ba o.");
    assert_eq!(spans(&out).last(), Some(&Span::new(6, 8)));
    Ok(())
}

#[test]
fn many_notes_are_added_and_read_in_linear_time() -> Outcome {
    for unit in ["ba ", "ba\n"] {
        let input = |size: usize| {
            let notes = (0..size).map(|i| (i * 3, i * 3 + 2, respell("o")));
            (unit.repeat(size), notes.collect::<Vec<_>>())
        };
        let read = |(text, notes): &(String, Vec<_>)| {
            let out = noted(text, notes);
            assert!(out.is_ok_and(|out| words(&out).len() == notes.len()));
        };
        check_linear(16_000, input, read).map_err(|error| format!("{unit:?}: {error}"))?;
    }
    Ok(())
}
