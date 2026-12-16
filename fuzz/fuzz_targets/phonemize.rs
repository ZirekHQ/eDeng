#![no_main]
#![forbid(unsafe_code)]

use std::cell::{Cell, OnceCell};

use edeng::{Input, Lexicon, Note, Phonemization, Phonemizer, ReadAs, Span};
use libfuzzer_sys::fuzz_target;

const HEADER: &str = "written\tsay\tnote";

/// Text, rows of a caller word list, and notes as start, end, kind and content.
type Case = (String, String, Vec<(u16, u16, u8, String)>);

thread_local! {
    static ENGINE: Cell<Option<Phonemizer>> = const { Cell::new(None) };
    static ENGLISH: OnceCell<Phonemizer> = const { OnceCell::new() };
}

fuzz_target!(|case: Case| {
    let (text, rows, notes) = case;
    let input = noted(&text, notes);
    kurmanji(&text, &rows, &input);
    english(&text, &input);
});

/// The Kurmanji pack with a caller word list.
fn kurmanji(text: &str, rows: &str, input: &Input) {
    let engine = ENGINE.take().unwrap_or_else(load);
    let list = word_list(&engine, rows);
    let engine = engine.with_lexicon(list).unwrap_or_else(|error| {
        eprintln!("the engine refuses its own word list: {error}");
        std::process::exit(1)
    });
    check(&engine, text, input);
    engine.trace(text);
    ENGINE.set(Some(engine));
}

/// The English pack with its word list and tagger.
fn english(text: &str, input: &Input) {
    ENGLISH.with(|cell| {
        let engine = cell.get_or_init(load_english);
        check(engine, text, input);
        engine.trace(text);
    });
}

fn load_english() -> Phonemizer {
    let engine = edeng_eng_words::phonemizer().unwrap_or_else(|error| {
        eprintln!("the English pack does not load: {error}");
        std::process::exit(1)
    });
    let tagger = edeng_eng_tagger::tagger().unwrap_or_else(|error| {
        eprintln!("the English model does not load: {error}");
        std::process::exit(1)
    });
    engine.with_model(Box::new(tagger))
}

/// Exits, so that a pack that does not load fails the run.
fn load() -> Phonemizer {
    edeng_kmr::phonemizer().unwrap_or_else(|error| {
        eprintln!("the Kurmanji pack does not load: {error}");
        std::process::exit(1)
    })
}

/// The rows that parse on their own, so that one faulty row does not discard
/// the others. Rows that then clash give an empty list.
fn word_list(engine: &Phonemizer, rows: &str) -> Lexicon {
    let alone = |row: &&str| engine.parse_lexicon(&format!("{HEADER}\n{row}")).is_ok();
    let good: Vec<&str> = rows.lines().filter(alone).collect();
    let source = format!("{HEADER}\n{}", good.join("\n"));
    engine.parse_lexicon(&source).unwrap_or_default()
}

/// The text with every note that it takes.
fn noted(text: &str, notes: Vec<(u16, u16, u8, String)>) -> Input {
    let bound = text.len() + 2;
    let start = Input::text(text);
    notes
        .into_iter()
        .fold(start, |input, (from, to, kind, content)| {
            let span = Span::new(usize::from(from) % bound, usize::from(to) % bound);
            let next = input.clone().with_note(span, note(kind, content));
            next.unwrap_or(input)
        })
}

fn note(kind: u8, content: String) -> Note {
    match kind % 7 {
        0 => Note::Phonemes(content),
        1 => Note::Respell(content),
        2 => Note::ReadAs(ReadAs::Letters),
        3 => Note::ReadAs(ReadAs::Number),
        4 => Note::ReadAs(ReadAs::Date),
        5 => Note::Emphasis,
        _ => Note::PhraseBreak,
    }
}

/// Every phoneme is an inventory symbol, and every span lies in `text`.
fn check(engine: &Phonemizer, text: &str, input: &Input) {
    let out = engine.phonemize(input);
    let sliceable = |span: Span| text.get(span.start..span.end).is_some();
    assert!(spans(&out).all(sliceable), "a span does not fit the text");
    let inventory = engine.inventory();
    let known = |symbol: &str| {
        let mut all = inventory.vowels.iter().chain(inventory.consonants);
        all.any(|one| one == symbol)
    };
    assert!(symbols(&out).all(known), "a symbol is not in the inventory");
}

/// The spans of words, skipped input and ignored notes.
fn spans(out: &Phonemization) -> impl Iterator<Item = Span> + '_ {
    let clauses = out.sentences.iter().flat_map(|s| &s.clauses);
    let words = clauses.flat_map(|c| &c.words).map(|w| w.span);
    let skipped = out.sentences.iter().flat_map(|s| &s.skipped);
    let ignored = out.sentences.iter().flat_map(|s| &s.ignored_notes);
    let whole = out.skipped.iter().chain(&out.ignored_notes);
    words.chain(skipped.chain(ignored).chain(whole).copied())
}

fn symbols(out: &Phonemization) -> impl Iterator<Item = &str> {
    let clauses = out.sentences.iter().flat_map(|s| &s.clauses);
    let parts = clauses.flat_map(|c| &c.words).flat_map(|w| &w.parts);
    parts.flat_map(|p| &p.phonemes).map(|p| p.symbol.as_str())
}
