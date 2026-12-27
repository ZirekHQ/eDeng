use std::collections::{BTreeSet, VecDeque};
use std::iter::{once, Peekable};
use std::mem;
use std::vec::IntoIter;

use edeng_normalize::{NumberData, Piece as Reading};

use crate::draft::{self, Draft, Sound};
use crate::english::{names_one, possessive};
use crate::expand::listen;
use crate::lexicon::Say;
use crate::note::Notes;
use crate::part;
use crate::spoken::{readings, speaks};
use crate::token::{lone_joiners, strays, Token, TokenFormat, TokenKind};
use crate::visible::is_invisible;
use crate::when::Around;
use crate::{Break, Clause, Note, Part, Phonemizer, ReadAs, Sentence, Span, Word};

/// How often a line is read again without the respellings that ended with no
/// sound. The last time drops every respelling of the line that a rule can
/// rewrite, so a chain of notes that empty one another cannot make reading
/// quadratic.
const MAX_REREADS: usize = 8;

/// The input of one stretch of text that was not used.
#[derive(Default)]
struct Unused {
    skipped: Vec<Span>,
    ignored_notes: Vec<Span>,
}

/// The words and unused input up to one break.
pub(crate) struct Piece {
    words: Vec<Word>,
    brk: Break,
    unused: Unused,
}

impl From<(Vec<Word>, Break)> for Piece {
    fn from((words, brk): (Vec<Word>, Break)) -> Self {
        Self {
            words,
            brk,
            unused: Unused::default(),
        }
    }
}

/// A word of the open clause, not yet read.
enum Held<'n> {
    /// The spoken form of a word token, and the note that covers it.
    Written(String, Option<&'n Note>),
    /// A word of a number, and the note that covers its token.
    Number(String, Option<&'n Note>),
    /// The sounds of a fixed symbol, and the note that covers it.
    Sounds(Vec<Vec<Sound>>, Option<&'n Note>),
    /// What a note says in place of its text.
    Said(Say),
}

/// A token, the byte after its last visible character, and the words said in
/// place of its text.
type Seen<'a> = (Token<'a>, usize, Vec<Reading>);

/// The span of a note that replaces text, and what it says.
type Said = (Span, Say);

/// A sign that is read after its amount. `room` reaches from the end of the
/// token written before the sign, or the start of the line, to the start of the
/// one written after it.
struct Moved {
    sign: Span,
    room: Span,
}

/// A word token about to be read.
struct Written<'t> {
    text: &'t str,
    span: Span,
    ends_clause: bool,
    acronyms: bool,
    around: Around<'t>,
}

impl<'t> Written<'t> {
    fn new(
        text: &'t str,
        span: Span,
        (ends_clause, acronyms): (bool, bool),
        around: Around<'t>,
    ) -> Self {
        Self {
            text,
            span,
            ends_clause,
            acronyms,
            around,
        }
    }
}

fn flagged(mut word: Draft, note: Option<&Note>) -> Draft {
    flag(&mut word, note);
    word
}

struct Builder<'e> {
    engine: &'e Phonemizer,
    notes: &'e Notes,
    /// Byte offset of the line in the input.
    at: usize,
    strays: VecDeque<Span>,
    /// Where each run of lone joiners starts.
    lone_joiners: Vec<usize>,
    ignored: VecDeque<Span>,
    /// Where each note starts that this read ignores because of an earlier read.
    dropped: BTreeSet<usize>,
    /// Where each respelling that applies starts, in rising order.
    respelled: Vec<usize>,
    /// The members of `respelled` that ended with no sound.
    emptied: Vec<usize>,
    words: Vec<Word>,
    clause: Vec<(Held<'e>, Span)>,
    /// The words of the open clause that a note replaced.
    covered: Vec<String>,
    /// Whether unread input follows the last word of the clause.
    unread_last: bool,
    /// The held-word counts at which unread input stood in the open clause.
    gaps: Vec<usize>,
    unused: Unused,
    pieces: Vec<Piece>,
    /// How many of the sounds passes, from the first, read the line.
    passes: usize,
    /// The rules that fired in the last clause pass, clause after clause, when
    /// a caller wants them.
    fired: Option<Vec<usize>>,
}

/// The word of a token as its note says, else unnoted.
fn noted(engine: &Phonemizer, token: Written<'_>, note: Option<&Note>) -> Draft {
    let letters = matches!(note, Some(Note::ReadAs(ReadAs::Letters)));
    let mut word = match letters.then(|| engine.lettered(token.text)).flatten() {
        Some(parts) => part::of(token.span, parts),
        None => unnoted(engine, token),
    };
    flag(&mut word, note);
    word
}

/// A word of a number, which no caller entry or acronym reading touches.
fn numbered(engine: &Phonemizer, text: &str, span: Span, ends_clause: bool) -> Draft {
    let camel_split = engine.format().camel_split;
    let clause_final = ends_clause && part::is_single(text, camel_split);
    let sounds = |piece: &str| engine.pack_sounds(piece, clause_final, &Around::default());
    part::word(text, span, camel_split, sounds)
}

fn flag(word: &mut Draft, note: Option<&Note>) {
    word.emphasis = matches!(note, Some(Note::Emphasis));
    word.phrase_break = matches!(note, Some(Note::PhraseBreak));
}

/// The word of a token: from the caller's list, else as an acronym if its
/// clause allows them, else hyphen piece by hyphen piece.
fn unnoted(engine: &Phonemizer, token: Written<'_>) -> Draft {
    let (text, span) = (token.text, token.span);
    let camel_split = engine.format().camel_split;
    let clause_final = token.ends_clause && part::is_single(text, camel_split);
    let acronym = || token.acronyms.then(|| engine.acronym(text)).flatten();
    let listed = engine.listed(text, clause_final, &token.around);
    let sounds = |piece: &str| engine.hyphen_piece(piece, clause_final, &token.around);
    let parts = listed.or_else(acronym);
    part::of(span, parts.unwrap_or_else(|| part::by_hyphen(text, sounds)))
}

fn respelling_starts(said: &[Said]) -> Vec<usize> {
    said.iter()
        .filter(|(_, say)| matches!(say, Say::Respelling(_)))
        .map(|(span, _)| span.start)
        .collect()
}

/// Cuts one line at its breaks. The line end is a break too.
pub(crate) fn pieces(line: &str, at: usize, engine: &Phonemizer, notes: &Notes) -> Vec<Piece> {
    let read = |dropped| {
        let builder = Builder::new(at, engine, notes);
        read_line(line, Builder { dropped, ..builder })
    };
    let mut last = read(BTreeSet::new());
    for left in (0..MAX_REREADS).rev() {
        if last.emptied.is_empty() {
            break;
        }
        last = read(last.unusable(left == 0));
    }
    last.pieces
}

/// The parts of `line` after the first `count` sounds passes, the last of
/// which reads the clause, and the rules of that pass that fired.
pub(crate) fn run_passes(line: &str, engine: &Phonemizer, count: usize) -> (Vec<Part>, Vec<usize>) {
    let notes = Notes::default();
    let mut builder = Builder::new(0, engine, &notes);
    builder.passes = count;
    builder.fired = Some(Vec::new());
    let Builder { pieces, fired, .. } = read_line(line, builder);
    let words = pieces.into_iter().flat_map(|piece| piece.words);
    let parts = words.flat_map(|word| word.parts).collect();
    (parts, fired.unwrap_or_default())
}

fn read_line<'e>(line: &str, mut builder: Builder<'e>) -> Builder<'e> {
    let (at, engine) = (builder.at, builder.engine);
    let format = engine.format();
    let mut tokens = seen(line, listen(line, format), format);
    let said = builder.judge(line.len(), &in_order(tokens.iter().filter_map(whole)));
    let replaced: Vec<Span> = said.iter().map(|(span, _)| *span).collect();
    if speaks(&format.numbers) {
        unmeasure(&mut tokens, &replaced, at, &format.numbers);
    }
    builder.find_marks(line, &tokens, &replaced);
    builder.read(tokens, said, &replaced);
    builder.read_clause();
    builder.take_unused(usize::MAX);
    builder.close(Break::None);
    builder
}

/// Ends each token at its last visible character.
fn seen<'a>(line: &str, tokens: Vec<Token<'a>>, format: &TokenFormat) -> Vec<Seen<'a>> {
    let said = readings(&tokens, format);
    let end = |span: Span| {
        let text = line.get(span.start..span.end).unwrap_or_default();
        span.start + text.trim_end_matches(is_invisible).len()
    };
    let tokens = tokens.into_iter().zip(said);
    let seen = |(token, said): (Token<'a>, _)| {
        let end = end(token.span);
        (token, end, said)
    };
    tokens.map(seen).collect()
}

/// Reads a unit or currency by itself when a note replaces its amount.
fn unmeasure(tokens: &mut [Seen<'_>], replaced: &[Span], at: usize, data: &NumberData) {
    if replaced.is_empty() {
        return;
    }
    let all: Vec<Token<'_>> = tokens.iter().map(|(token, ..)| token.clone()).collect();
    let mut gone = false;
    for (index, (token, end, said)) in tokens.iter_mut().enumerate() {
        let before = all.get(..index).filter(|_| gone);
        if let Some(alone) = before.and_then(|before| uncounted(token, before, data)) {
            *said = alone;
        }
        let span = Span::new(at + token.span.start, at + *end);
        gone = matches!(token.kind, TokenKind::Value(_)) && within(replaced, span);
    }
}

/// The word of a unit or currency without the amount at the end of `before`, and
/// never the word for its hundredth. A sign written before the amount has no
/// `'s`, because the amount's span holds it.
fn uncounted(token: &Token<'_>, before: &[Token<'_>], data: &NumberData) -> Option<Vec<Reading>> {
    let amount = before.last()?;
    let owner = token.kind.owner();
    let (TokenKind::Unit { word, .. } | TokenKind::Currency { word, .. }) = owner else {
        return None;
    };
    let alone = (!word.is_empty()).then(|| Reading::Written(word.clone()));
    let alone: Vec<Reading> = alone.into_iter().collect();
    if *owner == token.kind || token.span.start <= amount.span.start {
        return Some(alone);
    }
    let singular = names_one(&alone, before, &without_hundredth(owner), data);
    Some(possessive(alone, singular))
}

fn without_hundredth<'a>(owner: &TokenKind<'a>) -> TokenKind<'a> {
    let mut owner = owner.clone();
    if let TokenKind::Currency { minor, .. } = &mut owner {
        *minor = None;
    }
    owner
}

/// The stray characters of a line that no note replaces.
fn unreplaced_strays(
    line: &str,
    at: usize,
    engine: &Phonemizer,
    replaced: &[Span],
) -> VecDeque<Span> {
    let strays = strays(line, engine.format()).into_iter();
    let shifted = strays.map(|span| Span::new(at + span.start, at + span.end));
    shifted.flat_map(|span| uncovered(replaced, span)).collect()
}

/// The parts of `span` outside the sorted, disjoint `replaced` spans.
fn uncovered(replaced: &[Span], span: Span) -> Vec<Span> {
    let first = replaced.partition_point(|note| note.end <= span.start);
    let later = replaced.get(first..).unwrap_or_default().iter();
    let mut rest = span;
    let mut parts = Vec::new();
    for note in later.take_while(|note| note.start < span.end) {
        parts.push(Span::new(rest.start, note.start));
        rest.start = note.end;
    }
    parts.push(rest);
    parts.retain(|part| part.start < part.end);
    parts
}

fn within(replaced: &[Span], span: Span) -> bool {
    let after = replaced.partition_point(|note| note.start <= span.start);
    let before = after.checked_sub(1).and_then(|last| replaced.get(last));
    before.is_some_and(|note| span.end <= note.end)
}

/// The notes read at their own place, then the notes that wait for a moved sign.
fn by_turn(said: Vec<Said>, signs: &[Moved]) -> [Peekable<IntoIter<Said>>; 2] {
    let parts = said.into_iter().partition(|(span, _)| !holds(signs, *span));
    let (soon, late): (Vec<Said>, Vec<Said>) = parts;
    [soon, late].map(|notes| notes.into_iter().peekable())
}

/// Whether `note` covers one of the moved `signs` and no other token.
fn holds(signs: &[Moved], note: Span) -> bool {
    let first = signs.partition_point(|moved| moved.sign.start < note.start);
    signs.get(first).is_some_and(|Moved { sign, room }| {
        room.start <= note.start && sign.end <= note.end && note.end <= room.end
    })
}

/// The bytes of a token that a note may not cut, if it has any.
fn whole((token, end, said): &Seen<'_>) -> Option<Span> {
    let unread = matches!(token.kind, TokenKind::Unread);
    let whole = (unread || !said.is_empty()).then_some(token.span);
    let text = whole.or_else(|| token.word().map(|(_, span)| span));
    text.map(|text| Span::new(text.start, *end))
}

/// `spans` in the order written. A currency sign moves past its minus and
/// amount only, so each span has few to pass.
fn in_order(spans: impl Iterator<Item = Span>) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    for span in spans {
        let later = out.iter().rev().take_while(|o| o.start > span.start);
        let at = out.len() - later.count();
        out.insert(at, span);
    }
    out
}

/// Whether an end of `span` falls inside one of `wholes` of the line at `at`.
fn cuts(wholes: &[Span], at: usize, span: Span) -> bool {
    let inside = |edge: usize| {
        let next = wholes.get(wholes.partition_point(|whole| whole.end <= edge));
        next.is_some_and(|whole| whole.start < edge)
    };
    inside(span.start - at) || inside(span.end - at)
}

fn move_before(from: &mut VecDeque<Span>, before: usize, to: &mut Vec<Span>) {
    let count = from.partition_point(|span| span.start < before);
    to.extend(from.drain(..count));
}

impl<'e> Builder<'e> {
    fn new(at: usize, engine: &'e Phonemizer, notes: &'e Notes) -> Self {
        Self {
            engine,
            notes,
            at,
            strays: VecDeque::new(),
            lone_joiners: Vec::new(),
            ignored: VecDeque::new(),
            dropped: BTreeSet::new(),
            respelled: Vec::new(),
            emptied: Vec::new(),
            words: Vec::new(),
            clause: Vec::new(),
            covered: Vec::new(),
            unread_last: false,
            gaps: Vec::new(),
            unused: Unused::default(),
            pieces: Vec::new(),
            passes: usize::MAX,
            fired: None,
        }
    }

    /// The notes to drop in the next read: with `all`, every respelling, else
    /// those that ended with no sound.
    fn unusable(mut self, all: bool) -> BTreeSet<usize> {
        let more = if all { self.respelled } else { self.emptied };
        self.dropped.extend(more);
        self.dropped
    }

    /// Splits the replacing notes of the line into those that apply, which are
    /// returned, and those to report as ignored.
    fn judge(&mut self, len: usize, wholes: &[Span]) -> Vec<Said> {
        let mut said = Vec::new();
        let line = Span::new(self.at, self.at + len);
        for (span, note) in self.notes.replacing(line) {
            let unusable = self.dropped.contains(&span.start) || cuts(wholes, self.at, span);
            let say = (!unusable).then(|| self.engine.replacement(note));
            match say.flatten() {
                Some(say) => said.push((span, say)),
                None => self.ignored.push_back(span),
            }
        }
        self.respelled = respelling_starts(&said);
        said
    }

    /// Takes the tokens in order, with each replacing note at its place.
    fn read(&mut self, tokens: Vec<Seen<'_>>, said: Vec<Said>, replaced: &[Span]) {
        let [mut soon, mut late] = by_turn(said, &self.moved_signs(&tokens));
        let mut last = 0;
        for next in tokens {
            let moved = mem::replace(&mut last, next.0.span.start) > next.0.span.start;
            let seen = self.seen_span(&next);
            self.replace_up_to(&mut soon, seen.start);
            if moved {
                self.replace_up_to(&mut late, seen.start);
            }
            self.take(next, seen, replaced);
        }
        soon.chain(late)
            .for_each(|(span, say)| self.replace(span, say));
    }

    /// The bytes a token covers in the whole text.
    fn seen_span(&self, (token, end, said): &Seen<'_>) -> Span {
        let whole = (!said.is_empty()).then_some(token.span.start);
        let start = whole.unwrap_or_else(|| token.start());
        self.shift(Span::new(start, *end))
    }

    fn replace_up_to(&mut self, pending: &mut Peekable<IntoIter<Said>>, start: usize) {
        while let Some((span, say)) = pending.next_if(|(s, _)| s.start <= start) {
            self.replace(span, say);
        }
    }

    /// Where each sign that is read after its amount starts in the whole text,
    /// in rising order.
    fn moved_starts(&self, tokens: &[Seen<'_>]) -> Vec<usize> {
        let pairs = tokens.windows(2).filter_map(|pair| match pair {
            [(amount, ..), (sign, ..)] => {
                (sign.span.start < amount.span.start).then_some(self.at + sign.span.start)
            }
            _ => None,
        });
        pairs.collect()
    }

    /// Each sign that is read after its amount, in the order written.
    fn moved_signs(&self, tokens: &[Seen<'_>]) -> Vec<Moved> {
        let moved = self.moved_starts(tokens);
        let trimmed = |(token, end, _): &Seen<'_>| self.shift(Span::new(token.span.start, *end));
        let written = in_order(tokens.iter().map(trimmed));
        let ends = once(self.at).chain(written.iter().map(|span| span.end));
        let around = ends.zip(written.iter().zip(written.iter().skip(1)));
        let around = around.filter(|(_, (sign, _))| moved.binary_search(&sign.start).is_ok());
        let room = |(start, (&sign, next)): (usize, (&Span, &Span))| {
            let room = Span::new(start, next.start);
            Moved { sign, room }
        };
        around.map(room).collect()
    }

    fn take(&mut self, (token, _, said): Seen<'_>, seen: Span, replaced: &[Span]) {
        match (within(replaced, seen), said.is_empty()) {
            (true, true) => self.cover(token),
            (true, false) if matches!(token.kind, TokenKind::Ordinal { .. }) => {}
            (true, false) => self.cover(token),
            (false, true) => self.token(token, seen),
            (false, false) => self.utter(said, self.shift(token.span), seen),
        }
    }

    /// Keeps the words of a token until its clause ends. A phrase break goes on
    /// the last one.
    fn utter(&mut self, said: Vec<Reading>, span: Span, seen: Span) {
        let note = self.notes.covering(seen);
        let last = said.len().saturating_sub(1);
        for (at, reading) in said.into_iter().enumerate() {
            let note = note.filter(|n| at == last || **n != Note::PhraseBreak);
            let held = self.held(reading, note);
            self.clause.extend(held.map(|held| (held, span)));
        }
        self.unread_last = false;
    }

    fn held(&self, reading: Reading, note: Option<&'e Note>) -> Option<Held<'e>> {
        let spoken = |text: &str| self.engine.format().spoken(text);
        match reading {
            Reading::Word(text) => Some(Held::Number(spoken(&text), note)),
            Reading::Written(text) => Some(Held::Written(spoken(&text), note)),
            Reading::Sounds(ipa) => {
                let parts = self.engine.exact(&ipa);
                parts.map(|parts| {
                    let sounds = self.engine.rewritten(part::whole(parts));
                    Held::Sounds(sounds, note)
                })
            }
            Reading::Fixed(ipa) => self
                .engine
                .exact(&ipa)
                .map(|parts| Held::Sounds(draft::fixed(parts), note)),
            _ => None,
        }
    }

    /// Finds the unread digits and signs of `line` and its lone joiners.
    fn find_marks(&mut self, line: &str, tokens: &[Seen<'_>], replaced: &[Span]) {
        self.strays = unreplaced_strays(line, self.at, self.engine, replaced);
        self.drop_spoken_strays(tokens);
        let lone = lone_joiners(line, self.engine.format()).into_iter();
        self.lone_joiners = lone.map(|start| self.at + start).collect();
    }

    /// Takes the digits and signs that are read in words off the unread ones.
    fn drop_spoken_strays(&mut self, tokens: &[Seen<'_>]) {
        let spoken = tokens.iter().filter(|(_, _, said)| !said.is_empty());
        let spans = in_order(spoken.map(|(token, ..)| self.shift(token.span)));
        let strays = mem::take(&mut self.strays).into_iter();
        self.strays = strays.flat_map(|span| uncovered(&spans, span)).collect();
    }

    fn replace(&mut self, span: Span, say: Say) {
        self.unread_last = false;
        self.clause.push((Held::Said(say), span));
    }

    fn cover(&mut self, token: Token<'_>) {
        if let Some((text, _)) = token.word() {
            self.covered.push(self.engine.format().spoken(text));
        }
    }

    fn token(&mut self, token: Token<'_>, seen: Span) {
        if let Some((text, span)) = token.word() {
            return self.hold(text, self.shift(span), seen);
        }
        let span = self.shift(token.span);
        match token.kind {
            TokenKind::Unread => {
                self.unread_last = true;
                self.gaps.push(self.clause.len());
                self.unused.skipped.push(span);
            }
            TokenKind::Boundary(brk) => self.boundary(brk, span.start),
            _ => {}
        }
    }

    /// Keeps a word until its clause ends.
    fn hold(&mut self, text: &str, span: Span, seen: Span) {
        let spoken = self.engine.format().spoken(text);
        let note = self.notes.covering(seen);
        self.clause.push((Held::Written(spoken, note), span));
        self.unread_last = false;
    }

    fn boundary(&mut self, brk: Break, at: usize) {
        self.read_clause();
        self.take_unused(at);
        self.close(brk);
    }

    /// Reads the held words, now that the whole clause is known.
    fn read_clause(&mut self) {
        let clause = mem::take(&mut self.clause);
        let acronyms = self.allows_acronyms(&clause);
        let ends = !mem::take(&mut self.unread_last);
        let last = clause.len().saturating_sub(1);
        let folded = Self::spoken_words(&clause);
        let types = self.engine.word_types(&folded);
        let blocked = self.take_blocked(&clause);
        let neighbor = |at: Option<usize>, gap: usize| {
            let open = !blocked.get(gap).copied().unwrap_or(false);
            at.filter(|_| open)
                .and_then(|at| folded.get(at)?.as_deref())
        };
        let mut words = Vec::new();
        for (at, (held, span)) in clause.into_iter().enumerate() {
            let around = Around {
                prev: neighbor(at.checked_sub(1), at),
                next: neighbor(at.checked_add(1), at + 1),
                kind: types.get(at).and_then(Option::as_deref),
            };
            let mut word = self.word(held, span, (ends && at == last, acronyms), around);
            word.gap_after = blocked.get(at + 1).copied().unwrap_or(false);
            words.push(word);
        }
        self.finish(words);
    }

    /// Adds the words of a clause after its clause passes.
    fn finish(&mut self, mut words: Vec<Draft>) {
        let fired = self.engine.rewrite_clause(&mut words, self.passes);
        if let Some(all) = &mut self.fired {
            all.extend(fired);
        }
        let silent = words.iter().filter(|word| word.is_silent());
        let starts = silent.map(|word| word.span.start);
        let respelled = &self.respelled;
        self.emptied
            .extend(starts.filter(|start| respelled.binary_search(start).is_ok()));
        self.words.extend(words.into_iter().map(Word::from));
    }

    /// Whether unread input stands before each word of the clause, then after
    /// the last one. A digit, sign or lone joiner counts only between two words.
    fn take_blocked(&mut self, clause: &[(Held<'_>, Span)]) -> Vec<bool> {
        let gaps = mem::take(&mut self.gaps);
        let pairs = clause.iter().zip(clause.iter().skip(1));
        let marks = pairs.map(|((_, word), (_, next))| self.mark_between(*word, *next));
        let marks = once(false).chain(marks).chain(once(false));
        let blocked = |(at, mark)| mark || gaps.binary_search(&at).is_ok();
        marks.enumerate().map(blocked).collect()
    }

    /// Whether an unread digit or sign, or a lone joiner, stands between `word`
    /// and `next`.
    fn mark_between(&self, word: Span, next: Span) -> bool {
        let stray = self.strays.partition_point(|stray| stray.start < word.end);
        let stray = self.strays.get(stray).map(|stray| stray.start);
        let joiner = self.lone_joiners.partition_point(|start| *start < word.end);
        let joiner = self.lone_joiners.get(joiner).copied();
        stray.into_iter().chain(joiner).any(|at| at < next.start)
    }

    /// The spoken written word of each held word, if it is one, not folded.
    fn spoken_words(clause: &[(Held<'_>, Span)]) -> Vec<Option<String>> {
        let written = |held: &Held<'_>| match held {
            Held::Written(text, _) => Some(text.to_string()),
            Held::Number(..) | Held::Sounds(..) | Held::Said(_) => None,
        };
        clause.iter().map(|(held, _)| written(held)).collect()
    }

    /// Replaced words count as written text of their clause.
    fn allows_acronyms(&mut self, clause: &[(Held<'_>, Span)]) -> bool {
        let covered = mem::take(&mut self.covered);
        let written = clause.iter().filter_map(|(held, _)| match held {
            Held::Written(text, _) => Some(text),
            Held::Number(..) | Held::Sounds(..) | Held::Said(_) => None,
        });
        let words: Vec<&str> = written.chain(&covered).map(String::as_str).collect();
        self.engine.allows_acronyms(&words)
    }

    fn word(
        &self,
        held: Held<'_>,
        span: Span,
        (ends_clause, acronyms): (bool, bool),
        around: Around<'_>,
    ) -> Draft {
        match held {
            Held::Said(say) => part::of(span, self.engine.say(&say, ends_clause)),
            Held::Sounds(parts, note) => flagged(part::of(span, parts), note),
            Held::Number(text, note) => {
                flagged(numbered(self.engine, &text, span, ends_clause), note)
            }
            Held::Written(text, note) => {
                let token = Written::new(&text, span, (ends_clause, acronyms), around);
                noted(self.engine, token, note)
            }
        }
    }

    fn shift(&self, span: Span) -> Span {
        Span::new(self.at + span.start, self.at + span.end)
    }

    /// Gives the open piece the unused input that starts before `before`.
    fn take_unused(&mut self, before: usize) {
        move_before(&mut self.strays, before, &mut self.unused.skipped);
        move_before(&mut self.ignored, before, &mut self.unused.ignored_notes);
    }

    fn close(&mut self, brk: Break) {
        self.unused.skipped.sort_by_key(|span| span.start);
        self.pieces.push(Piece {
            words: mem::take(&mut self.words),
            brk,
            unused: mem::take(&mut self.unused),
        });
    }
}

/// Groups pieces into sentences. The last one needs no closing mark. A
/// sentence without words is kept only for its unused input.
pub(crate) fn assemble<P: Into<Piece>>(pieces: impl IntoIterator<Item = P>) -> Vec<Sentence> {
    let mut sentences = Vec::new();
    let mut open = empty();
    for piece in pieces.into_iter().map(Into::into) {
        let ends = ends_sentence(piece.brk);
        add(&mut open, piece);
        if ends {
            sentences.push(mem::replace(&mut open, empty()));
        }
    }
    sentences.push(open);
    sentences.retain(holds_anything);
    sentences
}

fn holds_anything(sentence: &Sentence) -> bool {
    let unused = !sentence.skipped.is_empty() || !sentence.ignored_notes.is_empty();
    !sentence.clauses.is_empty() || unused
}

pub(crate) fn ends_sentence(brk: Break) -> bool {
    matches!(brk, Break::FullStop | Break::Question | Break::Exclamation)
}

fn empty() -> Sentence {
    Sentence {
        clauses: Vec::new(),
        skipped: Vec::new(),
        ignored_notes: Vec::new(),
    }
}

fn add(sentence: &mut Sentence, piece: Piece) {
    sentence.skipped.extend(piece.unused.skipped);
    sentence.ignored_notes.extend(piece.unused.ignored_notes);
    if !piece.words.is_empty() {
        sentence.clauses.push(Clause {
            words: piece.words,
            brk: piece.brk,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Part, Phoneme};

    fn word(symbol: &str) -> Word {
        let phonemes = vec![Phoneme {
            symbol: symbol.to_string(),
            stress: None,
        }];
        Word {
            span: Span::new(0, 0),
            parts: vec![Part { phonemes }],
            phrase_break: false,
            emphasis: false,
        }
    }

    fn texts(sentences: &[Sentence]) -> Vec<String> {
        sentences.iter().map(Sentence::text).collect()
    }

    #[test]
    fn suffixes_and_sentence_ends() {
        let s = assemble([
            (vec![word("a")], Break::Colon),
            (vec![word("b")], Break::Ellipsis),
            (vec![word("t")], Break::None),
        ]);
        assert_eq!(texts(&s), ["a.bt."]);
    }

    #[test]
    fn an_empty_clause_still_closes_the_sentence() {
        let s = assemble([
            (vec![word("a")], Break::Comma),
            (vec![], Break::FullStop),
            (vec![word("b")], Break::None),
        ]);
        assert_eq!(texts(&s), ["a,", "b."]);
    }

    #[test]
    fn question_and_exclamation_close_a_sentence_and_empty_ones_are_dropped() {
        let s = assemble([
            (vec![word("a")], Break::Question),
            (vec![], Break::Question),
            (vec![word("b")], Break::Exclamation),
            (vec![], Break::None),
        ]);
        assert_eq!(texts(&s), ["a?", "b!"]);
    }
}
