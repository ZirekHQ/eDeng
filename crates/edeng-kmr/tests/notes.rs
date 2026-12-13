//! Text notes and offsets with the Kurmanji pack.

use std::error::Error;

use edeng::{Input, Note, Phonemization, Sentence, Span};
use edeng_kmr::phonemizer as kmr;

fn word_spans(out: &Phonemization) -> Vec<Span> {
    let clauses = out.sentences.iter().flat_map(|s| &s.clauses);
    clauses.flat_map(|c| &c.words).map(|w| w.span).collect()
}

fn texts(out: &Phonemization) -> Vec<String> {
    out.sentences.iter().map(Sentence::text).collect()
}

#[test]
fn bad_spans_are_errors() -> Result<(), Box<dyn Error>> {
    let input = || Input::text("şev baş");
    let span = Span::new;
    assert!(input().with_note(span(0, 99), Note::Emphasis).is_err());
    assert!(input().with_note(span(1, 4), Note::Emphasis).is_err());
    let one = input().with_note(span(0, 4), Note::Emphasis)?;
    assert!(one.with_note(span(0, 4), Note::Emphasis).is_err());
    Ok(())
}

#[test]
fn words_carry_offsets_and_unread_text_is_skipped() -> Result<(), Box<dyn Error>> {
    let out = kmr()?.phonemize(&Input::text("baş سلاو\nbaş"));
    assert_eq!(word_spans(&out), [Span::new(0, 4), Span::new(14, 18)]);
    assert_eq!(out.skipped, [Span::new(5, 13)]);
    Ok(())
}

#[test]
fn a_phoneme_note_replaces_the_word() -> Result<(), Box<dyn Error>> {
    let note = Note::Phonemes("sɪlˈaw".into());
    let input = Input::text("silav").with_note(Span::new(0, 5), note)?;
    assert_eq!(texts(&kmr()?.phonemize(&input)), ["sɪlˈaw."]);
    Ok(())
}
