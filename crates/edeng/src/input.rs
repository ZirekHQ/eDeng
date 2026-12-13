use crate::clause::{assemble, pieces};
use crate::note::Notes;
use crate::{Note, NoteError, Phonemization, Phonemizer, Sentence, Span};

/// What to phonemize.
#[non_exhaustive]
#[derive(Debug, Clone, Default)]
pub struct Input {
    text: String,
    notes: Notes,
}

impl Input {
    /// Plain text. Each line is a paragraph.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            notes: Notes::default(),
        }
    }

    /// Adds a note on the bytes of `span`, counted from the start of the whole
    /// text.
    ///
    /// # Errors
    ///
    /// The span is empty, is outside the text, splits a character or overlaps
    /// another note, or a note that replaces text spans lines.
    pub fn with_note(mut self, span: Span, note: Note) -> Result<Self, NoteError> {
        self.notes.add(&self.text, span, note)?;
        Ok(self)
    }
}

impl Phonemizer {
    /// The sentences that have words, in order. A line is read when the
    /// iterator reaches it. The skipped input and ignored notes of a sentence
    /// without words show only in [`Phonemizer::phonemize`].
    pub fn sentences<'a>(&'a self, input: &'a Input) -> impl Iterator<Item = Sentence> + 'a {
        self.read(input).filter(has_words)
    }

    /// Reads the whole input.
    pub fn phonemize(&self, input: &Input) -> Phonemization {
        let mut out = Phonemization::default();
        for sentence in self.read(input) {
            out.skipped.extend(&sentence.skipped);
            out.ignored_notes.extend(&sentence.ignored_notes);
            if has_words(&sentence) {
                out.sentences.push(sentence);
            }
        }
        out
    }

    /// Also yields sentences that hold only unread input.
    fn read<'a>(&'a self, input: &'a Input) -> impl Iterator<Item = Sentence> + 'a {
        let lines = input.text.split_inclusive('\n').scan(0, |next, line| {
            let at = *next;
            *next += line.len();
            Some((at, line))
        });
        lines.flat_map(|(at, line)| assemble(pieces(line, at, self, &input.notes)))
    }
}

fn has_words(sentence: &Sentence) -> bool {
    !sentence.clauses.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LoadError, Span};

    const PACK: &str = r#"
schema = 1
min_engine = "0.1.0"
language = "kmr"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"

[inventory]
vowels = ["a"]
consonants = ["b"]

[fold]
alphabet = "abşş"
map = {}

[tokens]
joiners = "-"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = ["…", "..."]
dashes = "–"
brackets = "()"
minus = "−"
hyphen_minus = "-"
minus_after = "("
lowercase_continues = true
camel_split = true
"#;

    fn kmr() -> Result<Phonemizer, LoadError> {
        Phonemizer::from_toml_named("language.toml", PACK)
    }

    fn word_spans(out: &Phonemization) -> Vec<Span> {
        let clauses = out.sentences.iter().flat_map(|s| &s.clauses);
        clauses.flat_map(|c| &c.words).map(|w| w.span).collect()
    }

    #[test]
    fn offsets_count_bytes_of_the_whole_input() -> Result<(), LoadError> {
        let out = kmr()?.phonemize(&Input::text("baş سلاو\nbaş ٣"));
        assert_eq!(word_spans(&out), [Span::new(0, 4), Span::new(14, 18)]);
        assert_eq!(out.skipped, [Span::new(5, 13), Span::new(19, 21)]);
        Ok(())
    }

    #[test]
    fn each_line_is_a_paragraph_and_unread_text_alone_makes_no_sentence() -> Result<(), LoadError> {
        let engine = kmr()?;
        let input = Input::text("a\r\n٣. A\n\nb, ٣ سلاو b");
        let sentences: Vec<_> = engine.sentences(&input).collect();
        assert_eq!(sentences.len(), 3);
        let out = engine.phonemize(&input);
        assert_eq!(out.sentences, sentences);
        assert_eq!(out.skipped.len(), 3);
        let skipped = sentences.last().map(|s| s.skipped.len());
        assert_eq!(skipped, Some(2));
        Ok(())
    }

    const HOSTILE_UNITS: [&str; 11] = [
        "?",
        ". ",
        "?!.",
        "a?",
        "a-",
        "…",
        "(",
        "٣ ",
        "\u{200b}",
        ".\u{200b}",
        "a?\u{ad}",
    ];

    #[test]
    fn hostile_input_is_read_in_linear_time() -> Result<(), LoadError> {
        let engine = kmr()?;
        for unit in HOSTILE_UNITS {
            let text = unit.repeat(1_000_000 / unit.len());
            engine.phonemize(&Input::text(text));
        }
        let glued = format!("a{}a{}", "?".repeat(1_000_000), " ".repeat(1_000_000));
        assert_eq!(word_spans(&engine.phonemize(&Input::text(glued))).len(), 1);
        let spaced = format!("a.{}b", " ".repeat(1_000_000));
        assert_eq!(engine.phonemize(&Input::text(spaced)).sentences.len(), 1);
        Ok(())
    }
}
