use std::collections::BTreeMap;

use edeng_normalize::{NumberData, Value};
use unicode_normalization::char::is_combining_mark;

use crate::fold::{fold, FoldTable};
use crate::forms;
use crate::load::format::Numbers;
use crate::load::{Fold, Tokens};
use crate::normalize::{self, Reader};
use crate::visible::{is_invisible, visible_chars, Visible};
use crate::{Break, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token<'a> {
    pub kind: TokenKind<'a>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TokenKind<'a> {
    Word(&'a str),
    Boundary(Break),
    /// A written number, without the minus sign in front of it.
    Value(Value),
    /// A written ordinal. Its suffix is its last bytes.
    Ordinal {
        value: Value,
        suffix: &'a str,
    },
    Minus,
    /// The days of a British range. `to` is `None` when the date after the
    /// token has the last day.
    Days {
        from: u8,
        to: Option<u8>,
    },
    /// A number, a unit, a currency or `%`, and the `'s` that ends its last word.
    Possessive(Box<TokenKind<'a>>),
    /// A year that ends in 0, or a range from a year to a whole number that ends
    /// in 0, and the `s` that touches it.
    Decade(Box<TokenKind<'a>>),
    /// A currency sign, as the word of its currency, its code and the word for
    /// one hundredth of it. With `hundredth`, `word` is the word for one
    /// hundredth, as after the second amount of `5€50`.
    Currency {
        word: String,
        code: String,
        minor: Option<String>,
        hundredth: bool,
    },
    /// A symbol with a fixed reading.
    Fixed(String),
    /// A unit after a number.
    Unit {
        written: &'a str,
        word: String,
    },
    /// A title, and the full stop it absorbed.
    Title {
        written: &'a str,
        word: String,
        stop: Option<Span>,
    },
    Unread,
}

impl TokenKind<'_> {
    /// The kind that a possessive ending is on, or the kind itself.
    pub(crate) fn owner(&self) -> &Self {
        match self {
            Self::Possessive(owner) => owner,
            kind => kind,
        }
    }
}

impl<'a> Token<'a> {
    /// The first byte of the word, or of the token if it is read as none.
    pub(crate) fn start(&self) -> usize {
        self.word().map_or(self.span.start, |(_, span)| span.start)
    }

    /// The letters that are read as a word, and their bytes.
    pub(crate) fn word(&self) -> Option<(&'a str, Span)> {
        match self.kind {
            TokenKind::Word(word)
            | TokenKind::Unit { written: word, .. }
            | TokenKind::Title { written: word, .. } => Some((word, self.span)),
            TokenKind::Ordinal { suffix, .. } => {
                let start = self.span.end.saturating_sub(suffix.len());
                Some((suffix, Span::new(start, self.span.end)))
            }
            _ => None,
        }
    }
}

/// The `[tokens]` and `[fold]` sections and the written forms of `[numbers]`,
/// compiled for the tokenizer.
#[derive(Debug)]
pub(crate) struct TokenFormat {
    marks: Marks,
    pub numbers: NumberData,
    /// The IPA of each fixed symbol.
    pub fixed: BTreeMap<String, String>,
    ellipsis: Vec<String>,
    fold: FoldTable,
    lowercase_continues: bool,
    pub camel_split: bool,
}

#[derive(Debug, Default)]
struct Marks {
    joiners: String,
    comma: String,
    colon: String,
    question: String,
    exclamation: String,
    full_stop: String,
    dashes: String,
    brackets: String,
}

impl TokenFormat {
    pub(crate) fn new(tokens: Option<&Tokens>, fold: Option<&Fold>) -> Self {
        Self {
            marks: tokens.map(Marks::new).unwrap_or_default(),
            numbers: tokens.map(normalize::data).unwrap_or_default(),
            fixed: BTreeMap::new(),
            ellipsis: tokens.map(ellipsis).unwrap_or_default(),
            fold: FoldTable::new(fold),
            lowercase_continues: tokens.is_some_and(|t| t.lowercase_continues),
            camel_split: tokens.is_some_and(|t| t.camel_split),
        }
    }

    /// Also reads numbers as `numbers` says they are written.
    pub(crate) fn with_numbers(mut self, numbers: Option<&Numbers>) -> Self {
        if let Some(numbers) = numbers {
            normalize::add_numbers(&mut self.numbers, numbers);
            let fixed = numbers.fixed.iter().flatten();
            let fixed = fixed.map(|(symbol, ipa)| (symbol.clone(), ipa.get_ref().clone()));
            self.fixed = fixed.collect();
        }
        self
    }

    pub(crate) fn fold_table(&self) -> &FoldTable {
        &self.fold
    }

    /// Whether `c` may join two letters of a word.
    pub(crate) fn joins(&self, c: char) -> bool {
        self.marks.joiners.contains(c)
    }

    /// A word without the marks glued inside it and without invisible
    /// characters.
    pub(crate) fn spoken(&self, word: &str) -> String {
        let spoken = |c: &char| !self.marks.glued(*c) && !is_invisible(*c);
        word.chars().filter(spoken).collect()
    }

    /// The marks that `spoken` removes from a word, as one text each.
    pub(crate) fn glued_marks(&self) -> impl Iterator<Item = String> + '_ {
        let sets = [
            &self.marks.question,
            &self.marks.exclamation,
            &self.marks.full_stop,
            &self.marks.comma,
            &self.marks.colon,
        ];
        sets.into_iter()
            .flat_map(|set| set.chars())
            .map(String::from)
    }

    fn reads(&self, run: &str) -> bool {
        fold(run, &self.fold).chars().any(|c| c != '\'')
    }

    fn is_stray(&self, c: char) -> bool {
        let known = || self.marks.has(c) || self.ellipsis.iter().any(|e| e.contains(c));
        !c.is_whitespace() && !is_invisible(c) && !known()
    }
}

impl Marks {
    fn new(tokens: &Tokens) -> Self {
        Self {
            joiners: tokens.joiners.get_ref().clone(),
            comma: tokens.comma.get_ref().clone(),
            colon: tokens.colon.get_ref().clone(),
            question: tokens.question.get_ref().clone(),
            exclamation: tokens.exclamation.get_ref().clone(),
            full_stop: tokens.full_stop.get_ref().clone(),
            dashes: tokens.dashes.get_ref().clone(),
            brackets: tokens.brackets.get_ref().clone(),
        }
    }

    fn has(&self, c: char) -> bool {
        let sets = [
            &self.joiners,
            &self.comma,
            &self.colon,
            &self.question,
            &self.exclamation,
            &self.full_stop,
            &self.dashes,
            &self.brackets,
        ];
        sets.iter().any(|set| set.contains(c))
    }

    fn ends_sentence_run(&self, c: char) -> bool {
        [&self.question, &self.exclamation, &self.full_stop]
            .iter()
            .any(|set| set.contains(c))
    }

    /// Whether `c` may follow a question mark inside a word.
    fn glued(&self, c: char) -> bool {
        self.ends_sentence_run(c) || self.comma.contains(c) || self.colon.contains(c)
    }

    /// Whether the visible characters of `run` are all joiners, at least one.
    /// A joiner that is also a bracket does not count.
    fn only_joins(&self, run: &str) -> bool {
        let mut visible = run.chars().filter(|c| !is_invisible(*c)).peekable();
        let joins = |c| self.joiners.contains(c) && !self.brackets.contains(c);
        visible.peek().is_some() && visible.all(joins)
    }

    /// Bytes of the marks at the start of `rest` that join two letters.
    fn joint(&self, rest: &str) -> Option<usize> {
        let first = rest.chars().next()?;
        let len = if self.question.contains(first) {
            let run = rest.len() - rest.trim_start_matches(|c| self.glued(c)).len();
            crate::steps::add(run);
            run
        } else if self.joiners.contains(first) {
            first.len_utf8()
        } else {
            return None;
        };
        rest.get(len..)?.starts_with(is_letter).then_some(len)
    }
}

fn ellipsis(tokens: &Tokens) -> Vec<String> {
    let entries = tokens.ellipsis.get_ref().iter();
    let entries = entries.map(|entry| entry.get_ref().clone());
    entries.filter(|entry| !entry.is_empty()).collect()
}

/// Whether `c` is a letter. A combining mark is not one.
pub(crate) fn is_letter(c: char) -> bool {
    c.is_alphabetic() && !is_combining_mark(c)
}

fn letters_len(text: &str) -> usize {
    let in_run = |c| is_letter(c) || is_combining_mark(c);
    text.len() - text.trim_start_matches(in_run).len()
}

fn word_len(text: &str, marks: &Marks) -> usize {
    let mut end = letters_len(text);
    while let Some((rest, gap)) = text
        .get(end..)
        .and_then(|rest| Some((rest, marks.joint(rest)?)))
    {
        end += gap + rest.get(gap..).map_or(0, letters_len);
    }
    end
}

/// Spans of characters that are neither letters, spaces nor marks of the
/// pack. Neighbors share one span. A combining mark is part of a word only when
/// a letter precedes it. A hyphen that joins a number is no stray in a pack where
/// `-` is a mark.
pub(crate) fn strays(line: &str, format: &TokenFormat) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut attached = false;
    for (start, c) in line.char_indices() {
        attached = is_letter(c) || (attached && (is_combining_mark(c) || is_invisible(c)));
        let end = start + c.len_utf8();
        let joins =
            || format.marks.has('-') && forms::is_hyphen(c) && joins_number(line, start, end);
        if attached || !format.is_stray(c) || joins() {
            continue;
        }
        add(&mut spans, Span::new(start, end));
    }
    spans
}

/// Whether the bytes from `start` to `end` stand between a digit and another digit
/// or a letter. Invisible characters and the combining marks before `start` do not
/// count.
fn joins_number(line: &str, start: usize, end: usize) -> bool {
    let before = line
        .get(..start)
        .and_then(|text| visible_chars(text).rfind(|c| !is_combining_mark(*c)));
    let after = line.get(end..).and_then(|text| visible_chars(text).next());
    let sides = [before, after].map(Option::unwrap_or_default);
    let joined = sides.iter().all(|c| c.is_ascii_digit() || is_letter(*c));
    joined && sides.iter().any(char::is_ascii_digit)
}

fn add(spans: &mut Vec<Span>, next: Span) {
    match spans.last_mut() {
        Some(last) if last.end == next.start => last.end = next.end,
        _ => spans.push(next),
    }
}

/// Where each run of lone joiners, such as a spaced hyphen, starts in `line`.
pub(crate) fn lone_joiners(line: &str, format: &TokenFormat) -> Vec<usize> {
    let mut end = 0;
    let runs = line.split_inclusive(char::is_whitespace).map(|run| {
        let start = end;
        end += run.len();
        (start, run.trim_end())
    });
    let lone = runs.filter(|(_, run)| format.marks.only_joins(run));
    lone.map(|(start, _)| start).collect()
}

struct Lexer<'a> {
    line: &'a str,
    format: &'a TokenFormat,
    pos: usize,
    /// End of the last run of `.`, `!` and `?` that was skipped.
    run_end: usize,
    reader: Reader,
    tokens: Vec<Token<'a>>,
}

/// Tokens of `line`. Invisible characters change no token; spans and words
/// keep their bytes.
pub(crate) fn tokenize<'a>(line: &'a str, format: &TokenFormat) -> Vec<Token<'a>> {
    crate::steps::add(line.len());
    let visible = Visible::new(line);
    let tokens = lex(&visible.text, format).into_iter();
    tokens.map(|token| restore(token, line, &visible)).collect()
}

fn restore<'a>(token: Token<'_>, line: &'a str, visible: &Visible<'_>) -> Token<'a> {
    let span = visible.original(token.span);
    let written = line.get(span.start..span.end).unwrap_or_default();
    let kind = rewritten(token.kind, written);
    Token { kind, span }
}

/// `kind` with its text taken from `written`, the bytes of the line.
fn rewritten<'a>(kind: TokenKind<'_>, written: &'a str) -> TokenKind<'a> {
    match kind {
        TokenKind::Word(_) => TokenKind::Word(written),
        TokenKind::Boundary(brk) => TokenKind::Boundary(brk),
        TokenKind::Value(value) => TokenKind::Value(value),
        TokenKind::Ordinal { value, .. } => TokenKind::Ordinal {
            value,
            suffix: suffix_of(written),
        },
        TokenKind::Minus => TokenKind::Minus,
        TokenKind::Days { from, to } => TokenKind::Days { from, to },
        TokenKind::Unread => TokenKind::Unread,
        listed => rewritten_listed(listed, written),
    }
}

/// `rewritten` for the kinds that the lists of a pack name.
fn rewritten_listed<'a>(kind: TokenKind<'_>, written: &'a str) -> TokenKind<'a> {
    match kind {
        TokenKind::Currency {
            word,
            code,
            minor,
            hundredth,
        } => TokenKind::Currency {
            word,
            code,
            minor,
            hundredth,
        },
        TokenKind::Fixed(symbol) => TokenKind::Fixed(symbol),
        TokenKind::Unit { word, .. } => TokenKind::Unit { written, word },
        TokenKind::Title { word, stop, .. } => TokenKind::Title {
            written,
            word,
            stop,
        },
        _ => TokenKind::Unread,
    }
}

/// A written ordinal without its digits and hyphen.
fn suffix_of(ordinal: &str) -> &str {
    let lead = |c: char| c.is_ascii_digit() || forms::is_hyphen(c) || is_invisible(c);
    ordinal.trim_start_matches(lead)
}

fn lex<'a>(line: &'a str, format: &'a TokenFormat) -> Vec<Token<'a>> {
    let mut lexer = Lexer {
        line,
        format,
        pos: 0,
        run_end: 0,
        reader: Reader::default(),
        tokens: Vec::new(),
    };
    while let Some(c) = lexer.from(lexer.pos).chars().next() {
        lexer.step(c);
    }
    lexer.tokens
}

impl<'a> Lexer<'a> {
    fn from(&self, at: usize) -> &'a str {
        self.line.get(at..).unwrap_or_default()
    }

    fn step(&mut self, c: char) {
        if is_letter(c) {
            return self.word();
        }
        if c.is_ascii_digit() {
            return self.number();
        }
        if let Some((value, len)) = crate::english::cents(&self.format.numbers, self.line, self.pos)
        {
            return self.push(TokenKind::Value(value), len);
        }
        match normalize::minus(&self.format.numbers, self.line, self.pos) {
            Some(len) => self.push(TokenKind::Minus, len),
            None => self.punctuation(c),
        }
    }

    /// A range of days, time, date or ordinal at the current position, and its bytes.
    fn form(&self) -> Option<(TokenKind<'a>, usize)> {
        let data = &self.format.numbers;
        let days = crate::english::days(data, self.tokens.last(), self.line, self.pos);
        if days.is_some() {
            return days;
        }
        if let Some((value, len)) = crate::english::form(data, self.line, self.pos) {
            return Some((TokenKind::Value(value), len));
        }
        if let Some((value, suffix, len)) = forms::ordinal(data, self.from(self.pos), letters_len) {
            return Some((TokenKind::Ordinal { value, suffix }, len));
        }
        let (value, len) = forms::moment(data, self.line, self.pos)?;
        Some((TokenKind::Value(value), len))
    }

    fn number(&mut self) {
        if let Some((kind, len)) = self.form() {
            return self.push(kind, len);
        }
        let numbers = &self.format.numbers;
        match self.reader.number(numbers, self.line, self.pos) {
            Some((value, len)) => self.push(TokenKind::Value(value), len),
            None => self.pos += 1,
        }
    }

    fn punctuation(&mut self, c: char) {
        let len = self.ellipsis_len();
        let (len, brk) = match len {
            Some(len) => (len, Some(Break::Ellipsis)),
            None => (c.len_utf8(), self.mark(c)),
        };
        match brk {
            Some(Break::FullStop) => self.full_stop(len),
            Some(brk) => self.push(TokenKind::Boundary(brk), len),
            None => self.pos += len,
        }
    }

    /// Pushes a full stop that also covers the full stops touching it.
    fn full_stop(&mut self, len: usize) {
        let start = self.take_stops();
        let run = self.pos - start;
        self.pos = start;
        self.push(TokenKind::Boundary(Break::FullStop), run + len);
    }

    /// Takes back a full stop token that touches the current position. Returns
    /// where the run of full stops starts.
    fn take_stops(&mut self) -> usize {
        let end = self.tokens.last().map_or(0, |token| token.span.end);
        let head = self.line.get(end..self.pos).unwrap_or_default();
        let marks = &self.format.marks.full_stop;
        let start = end + head.trim_end_matches(|c| marks.contains(c)).len();
        crate::steps::add(self.pos - start);
        let stop = TokenKind::Boundary(Break::FullStop);
        let touching = self.tokens.last();
        let touching = touching.filter(|token| token.span.end == start && token.kind == stop);
        let Some(from) = touching.map(|token| token.span.start) else {
            return start;
        };
        self.tokens.pop();
        from
    }

    fn push(&mut self, kind: TokenKind<'a>, len: usize) {
        let span = Span::new(self.pos, self.pos + len);
        self.tokens.push(Token { kind, span });
        self.pos += len;
    }

    fn word(&mut self) {
        let rest = self.from(self.pos);
        let len = word_len(rest, &self.format.marks);
        let run = rest.get(..len).unwrap_or_default();
        let kind = if self.format.reads(run) {
            TokenKind::Word(run)
        } else {
            TokenKind::Unread
        };
        self.push(kind, len);
    }

    /// An ellipsis also takes the full stops that follow it.
    fn ellipsis_len(&self) -> Option<usize> {
        let rest = self.from(self.pos);
        let mut entries = self.format.ellipsis.iter();
        let entry = entries.find(|entry| rest.starts_with(entry.as_str()))?;
        let full_stop = &self.format.marks.full_stop;
        let tail = rest.get(entry.len()..).unwrap_or_default();
        let after = tail.trim_start_matches(|c| full_stop.contains(c));
        Some(rest.len() - after.len())
    }

    fn mark(&mut self, c: char) -> Option<Break> {
        let marks = &self.format.marks;
        let after = self.pos + c.len_utf8();
        if marks.question.contains(c) {
            self.may_end_after_run(after).then_some(Break::Question)
        } else if marks.exclamation.contains(c) {
            self.may_end_after_run(after).then_some(Break::Exclamation)
        } else if marks.full_stop.contains(c) {
            self.stops(after).then_some(Break::FullStop)
        } else {
            self.clause_mark(c).filter(|_| self.may_end(after))
        }
    }

    fn clause_mark(&self, c: char) -> Option<Break> {
        let marks = &self.format.marks;
        if marks.comma.contains(c) || marks.dashes.contains(c) {
            return Some(Break::Comma);
        }
        marks.colon.contains(c).then_some(Break::Colon)
    }

    fn may_end(&self, at: usize) -> bool {
        let brackets = &self.format.marks.brackets;
        let next = self.from(at).chars().next();
        next.is_none_or(|c| c.is_whitespace() || brackets.contains(c))
    }

    /// Scans each run of `.`, `!` and `?` once.
    fn may_end_after_run(&mut self, after: usize) -> bool {
        if after > self.run_end {
            let marks = &self.format.marks;
            let rest = self.from(after);
            let left = rest.trim_start_matches(|c| marks.ends_sentence_run(c));
            crate::steps::add(rest.len() - left.len());
            self.run_end = after + (rest.len() - left.len());
        }
        self.may_end(self.run_end)
    }

    fn stops(&self, after: usize) -> bool {
        let lowercase = || {
            let rest = self.from(after);
            let next = rest.trim_start();
            crate::steps::add(rest.len() - next.len());
            next.chars().next().is_some_and(char::is_lowercase)
        };
        self.may_end(after) && !(self.format.lowercase_continues && lowercase())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::TokenKind::{Boundary, Unread, Word};
    use super::*;
    use crate::part::split_parts;
    use crate::Break;

    const KMR: &str = r#"
        joiners = "-'’"
        comma = ",;"
        colon = ":"
        question = "?"
        exclamation = "!"
        full_stop = "."
        ellipsis = ["…", "..."]
        dashes = "–—⸺⸻︱︲"
        brackets = "()[]{}<>\"'`«»《》—―‖‗‘’‚‛“”„‟"
        minus = "−"
        hyphen_minus = "-"
        minus_after = "([,;:\"“"
        lowercase_continues = true
        camel_split = true
    "#;

    fn kmr() -> Result<TokenFormat, toml::de::Error> {
        let tokens: Tokens = toml::from_str(KMR)?;
        Ok(TokenFormat::new(Some(&tokens), None))
    }

    fn folding() -> Result<TokenFormat, toml::de::Error> {
        let tokens: Tokens = toml::from_str(KMR)?;
        let fold: Fold = toml::from_str("alphabet = \"abez\"\nmap = { x = \"a\" }")?;
        Ok(TokenFormat::new(Some(&tokens), Some(&fold)))
    }

    fn kinds<'a>(line: &'a str, format: &'a TokenFormat) -> Vec<TokenKind<'a>> {
        tokenize(line, format).into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn apostrophes_between_letters_stay_inside_the_word() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(kinds("Qur’anê", &f), [Word("Qur’anê")]);
        assert_eq!(kinds("Sen'an", &f), [Word("Sen'an")]);
        assert_eq!(kinds("'ez'", &f), [Word("ez")]);
        Ok(())
    }

    #[test]
    fn dot_only_ends_a_sentence_before_a_capital_or_the_end() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(kinds("hat. min", &f), [Word("hat"), Word("min")]);
        assert_eq!(kinds("hat.Min", &f), [Word("hat"), Word("Min")]);
        let stop = Boundary(Break::FullStop);
        assert_eq!(kinds("hat. Min", &f), [Word("hat"), stop, Word("Min")]);
        assert_eq!(kinds("hwd. zêdetir", &f).len(), 2);
        Ok(())
    }

    #[test]
    fn comma_colon_and_semicolon_break_only_before_whitespace() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        let comma = Boundary(Break::Comma);
        assert_eq!(kinds("a, b", &f), [Word("a"), comma, Word("b")]);
        assert_eq!(kinds("a; b", &f).len(), 3);
        assert_eq!(kinds("a,b", &f).len(), 2);
        assert_eq!(kinds("a: b", &f).get(1), Some(&Boundary(Break::Colon)));
        Ok(())
    }

    #[test]
    fn question_and_exclamation_break_before_a_space_bracket_or_the_end(
    ) -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(kinds("a? b", &f).get(1), Some(&Boundary(Break::Question)));
        assert_eq!(kinds("a!", &f).get(1), Some(&Boundary(Break::Exclamation)));
        assert_eq!(kinds("a!)", &f).len(), 2);
        Ok(())
    }

    #[test]
    fn a_question_mark_between_letters_joins_them() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(kinds("a?b", &f), [Word("a?b")]);
        assert_eq!(kinds("a!b", &f), [Word("a"), Word("b")]);
        assert_eq!(kinds("a?!b", &f), [Word("a?!b")]);
        assert_eq!(kinds("a?.,b", &f), [Word("a?.,b")]);
        assert_eq!(kinds("a?!,b!c", &f), [Word("a?!,b"), Word("c")]);
        let question = Boundary(Break::Question);
        assert_eq!(
            kinds("a?! b", &f).get(..2),
            Some(&[Word("a"), question][..])
        );
        Ok(())
    }

    #[test]
    fn long_runs_of_glued_marks_tokenize_to_one_word_each() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        let text = "a!".repeat(5000);
        let words = kinds(&text, &f)
            .iter()
            .filter(|kind| matches!(kind, Word(_)))
            .count();
        assert_eq!(words, 5000);
        Ok(())
    }

    fn dot_bracket() -> Result<TokenFormat, toml::de::Error> {
        let pack = KMR.replace("brackets = \"", "brackets = \".");
        let pack = pack.replace(", \"...\"", "");
        let tokens: Tokens = toml::from_str(&pack)?;
        Ok(TokenFormat::new(Some(&tokens), None))
    }

    fn steps_for(dots: usize, format: &TokenFormat) -> u64 {
        let text = ".".repeat(dots);
        let before = crate::steps::total();
        tokenize(&text, format);
        crate::steps::total().wrapping_sub(before)
    }

    #[test]
    fn a_long_run_of_full_stops_is_lexed_in_linear_time() -> Result<(), Box<dyn Error>> {
        let f = dot_bracket()?;
        assert!(steps_for(8000, &f) <= 3 * steps_for(4000, &f));
        Ok(())
    }

    #[test]
    fn one_full_stop_covers_the_whole_run() -> Result<(), Box<dyn Error>> {
        for format in [kmr()?, dot_bracket()?] {
            let stops = tokenize("a.. B", &format).into_iter();
            let stops = stops.filter(|t| t.kind == Boundary(Break::FullStop));
            let spans: Vec<Span> = stops.map(|t| t.span).collect();
            assert_eq!(spans, [Span::new(1, 3)]);
        }
        Ok(())
    }

    #[test]
    fn hyphen_between_letters_keeps_one_word() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(kinds("Hip-Hopê", &f), [Word("Hip-Hopê")]);
        assert_eq!(kinds("a - b", &f), [Word("a"), Word("b")]);
        assert_eq!(kinds("a-", &f), [Word("a")]);
        assert_eq!(kinds("a--b", &f), [Word("a"), Word("b")]);
        assert_eq!(kinds("-", &f), []);
        Ok(())
    }

    #[test]
    fn brackets_quotes_and_dashes_are_ignored() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(kinds("(a) \"b\" c", &f).len(), 3);
        Ok(())
    }

    #[test]
    fn spaced_extended_dashes_break_like_a_comma() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        let comma = Boundary(Break::Comma);
        assert_eq!(kinds("a — b", &f), [Word("a"), comma, Word("b")]);
        assert_eq!(kinds("a— b", &f).len(), 3);
        assert_eq!(kinds("a—b", &f).len(), 2);
        Ok(())
    }

    #[test]
    fn three_dots_or_an_ellipsis_break() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        let ellipsis = [Word("a"), Boundary(Break::Ellipsis), Word("B")];
        for text in ["a... B", "a…B", "a.... B"] {
            assert_eq!(kinds(text, &f), ellipsis, "{text}");
        }
        assert_eq!(kinds("a.. b", &f).len(), 2);
        Ok(())
    }

    #[test]
    fn a_closing_quote_lets_a_clause_mark_break() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        let stop = Some(Boundary(Break::FullStop));
        assert_eq!(kinds("a,” b", &f).get(1), Some(&Boundary(Break::Comma)));
        assert_eq!(kinds("a.” b", &f).get(1), stop.as_ref());
        assert_eq!(kinds("a. “b", &f).get(1), stop.as_ref());
        Ok(())
    }

    #[test]
    fn a_letter_run_that_folds_to_nothing_is_unread() -> Result<(), Box<dyn Error>> {
        let f = folding()?;
        assert_eq!(kinds("Ez سلاو ٣ X", &f), [Word("Ez"), Unread, Word("X")]);
        assert_eq!(kinds("ßæ", &f), [Unread]);
        assert_eq!(kinds("❤\u{fe0f}", &f), []);
        assert_eq!(kinds("سلاو", &kmr()?), [Word("سلاو")]);
        Ok(())
    }

    #[test]
    fn combining_marks_belong_to_the_word() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(kinds("s\u{327}ev", &f), [Word("s\u{327}ev")]);
        Ok(())
    }

    #[test]
    fn an_alphabetic_mark_without_a_letter_does_not_start_a_word() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        assert_eq!(strays("\u{345}a", &f), [Span::new(0, 2)]);
        assert_eq!(kinds("a\u{345}", &f), [Word("a\u{345}")]);
        Ok(())
    }

    #[test]
    fn strays_are_merged_and_marks_are_not_strays() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        let found = strays("a, $12 (٣) ² ...", &f);
        assert_eq!(
            found,
            [Span::new(3, 6), Span::new(8, 10), Span::new(12, 14)]
        );
        Ok(())
    }

    fn spoken_kinds(line: &str, format: &TokenFormat) -> Vec<String> {
        let spoken = |kind| match kind {
            Word(word) => format.spoken(word),
            other => format!("{other:?}"),
        };
        kinds(line, format).into_iter().map(spoken).collect()
    }

    fn with_one_invisible(line: &str) -> Vec<String> {
        let ends = line.char_indices().map(|(at, _)| at).chain([line.len()]);
        let split = ends.filter_map(|at| Some((line.get(..at)?, line.get(at..)?)));
        split
            .flat_map(|(head, tail)| invisible().map(move |c| format!("{head}{c}{tail}")))
            .collect()
    }

    fn invisible() -> impl Iterator<Item = char> {
        let singles = ['\u{ad}', '\u{34f}', '\u{61c}', '\u{180e}', '\u{feff}'];
        let ranges = ('\u{200b}'..='\u{200f}')
            .chain('\u{202a}'..='\u{202e}')
            .chain('\u{2060}'..='\u{2064}')
            .chain('\u{2066}'..='\u{206f}');
        singles.into_iter().chain(ranges)
    }

    #[test]
    fn invisible_characters_change_no_camel_part() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        for c in invisible() {
            let words = spoken_kinds(&format!("i{c}Phone"), &f);
            let parts: Vec<_> = words.iter().flat_map(|word| split_parts(word)).collect();
            assert_eq!(parts, split_parts("iPhone"), "{c:?}");
        }
        Ok(())
    }

    const LINES_WITH_BREAKS: [&str; 16] = [
        "a, b",
        "a. B",
        "a? b",
        "a! b",
        "hat. min",
        "hat. Min",
        "a.. b",
        "a... B",
        "a?.b",
        "a?!b",
        "a-b",
        "a: “b”",
        "a — b",
        "a?! b",
        "a,) b",
        "iPhone",
    ];

    #[test]
    fn invisible_characters_change_no_break() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        for line in LINES_WITH_BREAKS {
            let plain = spoken_kinds(line, &f);
            for text in with_one_invisible(line) {
                assert_eq!(spoken_kinds(&text, &f), plain, "{text:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn spans_keep_the_bytes_of_invisible_characters() -> Result<(), Box<dyn Error>> {
        let f = kmr()?;
        let found = tokenize("\u{feff}ab\u{200b}, c", &f);
        let spans: Vec<Span> = found.iter().map(|token| token.span).collect();
        assert_eq!(spans, [Span::new(3, 8), Span::new(8, 9), Span::new(10, 11)]);
        Ok(())
    }

    #[test]
    fn without_tokens_nothing_breaks() {
        let f = TokenFormat::new(None, None);
        assert_eq!(kinds("a, b. C?d", &f).len(), 4);
    }
}
