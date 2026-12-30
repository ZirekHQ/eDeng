/// A byte range of the input text. `end` is exclusive.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Span {
    /// First byte.
    pub start: usize,
    /// Byte after the last one.
    pub end: usize,
}

impl Span {
    /// The bytes from `start` up to `end`.
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// How strongly a vowel is stressed.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stress {
    /// Written `ˈ`.
    Primary,
    /// Written `ˌ`.
    Secondary,
}

/// One sound of the inventory.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phoneme {
    /// IPA symbol, without a stress mark.
    pub symbol: String,
    /// Stress of a vowel.
    pub stress: Option<Stress>,
}

/// A piece of a word that is spoken apart from the rest.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Sounds in order.
    pub phonemes: Vec<Phoneme>,
}

/// One word of the input.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// Where the word is in the input. Words come in reading order, so spans
    /// need not increase: a currency word follows its amount, even when the
    /// sign precedes it.
    pub span: Span,
    /// Parts in order.
    pub parts: Vec<Part>,
    /// A phrase break belongs to this word.
    pub phrase_break: bool,
    /// The word is emphasized.
    pub emphasis: bool,
}

/// The mark that ends a clause.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Break {
    /// Comma or dash.
    Comma,
    /// Colon.
    Colon,
    /// Full stop.
    FullStop,
    /// Question mark.
    Question,
    /// Exclamation mark.
    Exclamation,
    /// Ellipsis.
    Ellipsis,
    /// No mark.
    None,
}

/// Words up to a break.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    /// Words in order.
    pub words: Vec<Word>,
    /// What ends the clause.
    pub brk: Break,
}

/// Clauses that a voice speaks as one unit.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    /// Clauses in order.
    pub clauses: Vec<Clause>,
    /// Input the engine could not read.
    pub skipped: Vec<Span>,
    /// Spans of replacing notes that the engine could not apply, each listed
    /// once. Their text is read as if it had no note.
    pub ignored_notes: Vec<Span>,
}

impl Sentence {
    /// The sentence as one IPA string. Words and parts are separated by a
    /// space, clauses are not. A clause without words adds nothing.
    pub fn text(&self) -> String {
        self.text_as(|symbol| symbol)
    }

    /// [`Sentence::text`] with each symbol written as `form` gives it.
    pub(crate) fn text_as<'a>(&'a self, form: impl Fn(&'a str) -> &'a str) -> String {
        let clauses = self.clauses.iter();
        clauses.map(|clause| clause.text_as(&form)).collect()
    }
}

/// Everything the engine read from an input.
#[non_exhaustive]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Phonemization {
    /// Sentences in order.
    pub sentences: Vec<Sentence>,
    /// All input the engine could not read, also outside any sentence.
    pub skipped: Vec<Span>,
    /// All replacing notes the engine could not apply, also outside any
    /// sentence.
    pub ignored_notes: Vec<Span>,
}

impl Clause {
    fn text_as<'a>(&'a self, form: &impl Fn(&'a str) -> &'a str) -> String {
        if self.words.is_empty() {
            return String::new();
        }
        let parts = self.words.iter().flat_map(|word| &word.parts);
        Part::joined_as(parts, form) + self.brk.suffix()
    }
}

impl Part {
    /// The parts that have sounds, separated by a space.
    pub(crate) fn joined<'a>(parts: impl Iterator<Item = &'a Part>) -> String {
        Self::joined_as(parts, &|symbol| symbol)
    }

    fn joined_as<'a>(
        parts: impl Iterator<Item = &'a Part>,
        form: &impl Fn(&'a str) -> &'a str,
    ) -> String {
        let texts = parts.map(|part| part.text_as(form));
        let texts = texts.filter(|text| !text.is_empty());
        let words: Vec<String> = texts.collect();
        words.join(" ")
    }

    fn text_as<'a>(&'a self, form: &impl Fn(&'a str) -> &'a str) -> String {
        let mut text = String::new();
        for phoneme in &self.phonemes {
            text.extend(phoneme.stress.map(Stress::mark));
            text.push_str(form(&phoneme.symbol));
        }
        text
    }
}

impl Stress {
    /// The IPA mark that comes before a sound with this stress.
    pub fn mark(self) -> char {
        match self {
            Self::Primary => 'ˈ',
            Self::Secondary => 'ˌ',
        }
    }
}

impl Break {
    fn suffix(self) -> &'static str {
        match self {
            Self::Comma => ",",
            Self::Question => "?",
            Self::Exclamation => "!",
            Self::FullStop | Self::Colon | Self::None => ".",
            Self::Ellipsis => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(symbols: &[(&str, Option<Stress>)]) -> Word {
        let phonemes = symbols
            .iter()
            .map(|(symbol, stress)| Phoneme {
                symbol: (*symbol).to_string(),
                stress: *stress,
            })
            .collect();
        Word {
            span: Span::new(0, 0),
            parts: vec![Part { phonemes }],
            phrase_break: false,
            emphasis: false,
        }
    }

    fn text(clauses: Vec<(Vec<Word>, Break)>) -> String {
        let clauses = clauses
            .into_iter()
            .map(|(words, brk)| Clause { words, brk })
            .collect();
        Sentence {
            clauses,
            skipped: Vec::new(),
            ignored_notes: Vec::new(),
        }
        .text()
    }

    #[test]
    fn words_and_parts_are_spaced_and_stress_precedes_its_vowel() {
        let mut two_parts = word(&[("b", None), ("ɛ", Some(Stress::Primary))]);
        two_parts
            .parts
            .extend(word(&[("a", Some(Stress::Secondary))]).parts);
        let words = vec![two_parts, word(&[("t", None)])];
        assert_eq!(text(vec![(words, Break::Question)]), "bˈɛ ˌa t?");
    }

    #[test]
    fn each_break_has_its_suffix_and_an_empty_clause_has_none() {
        let cases = [
            (Break::Comma, "a,"),
            (Break::Colon, "a."),
            (Break::FullStop, "a."),
            (Break::Question, "a?"),
            (Break::Exclamation, "a!"),
            (Break::Ellipsis, "a"),
            (Break::None, "a."),
        ];
        for (brk, expected) in cases {
            let clauses = vec![(vec![word(&[("a", None)])], brk), (vec![], Break::FullStop)];
            assert_eq!(text(clauses), expected, "{brk:?}");
        }
    }
}
