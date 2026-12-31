use std::collections::HashSet;

use unicode_normalization::char::is_combining_mark;

use crate::acronym::{clause_allows_acronyms, Acronym};
use crate::boundary::{cut, Boundary};
use crate::compiled::{WordList, COMPILED_LIST};
use crate::draft::{self, Draft, Sound};
use crate::fold::{fold, Classes};
use crate::letters::{apply_letters, joined, Applied, LettersPass};
use crate::lexicon::{read_say, Lexicon, Say};
use crate::load::format::{Manifest, PassKind};
use crate::load::{self, LoadError, Pack};
use crate::notation::{Notation, Notations};
use crate::part::Pieces;
use crate::sound_pass::{SoundClasses, SoundPass};
use crate::spelling::{spell, spelled_prefix, Spelling};
use crate::stress::{assign_stress, default_stress, StressPass, StressRule};
use crate::suffix::{Suffix, Suffixes};
use crate::token::TokenFormat;
use crate::trace::Origin;
use crate::{steps, Input, Model, Note, Part, Phoneme};

/// A loaded language.
#[derive(Debug)]
pub struct Phonemizer {
    format: TokenFormat,
    context: Option<Boundary>,
    letters: Option<LettersPass>,
    stress: Option<StressPass>,
    /// Each sounds pass in file order, with its index among all passes.
    sound_passes: Vec<(usize, SoundPass)>,
    suffixes: Option<Suffixes>,
    spelling: Option<Spelling>,
    acronym: Option<Acronym>,
    inventory_version: u32,
    vowels: Vec<String>,
    consonants: Vec<String>,
    notations: Notations,
    /// The word list of the pack.
    pub(crate) words: WordList,
    /// The word list of the caller.
    pub(crate) caller: Lexicon,
    model: Option<Box<dyn Model>>,
}

/// The sound set of a language. A voice is trained on one version of it.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inventory<'a> {
    /// Changes when a symbol changes.
    pub version: u32,
    /// Symbols that can carry stress.
    pub vowels: &'a [String],
    /// All other symbols.
    pub consonants: &'a [String],
}

impl Phonemizer {
    /// Loads one TOML source. `name` is the file name that errors report. The
    /// data files the source declares are not loaded.
    pub fn from_toml_named(name: &str, source: &str) -> Result<Self, LoadError> {
        let manifest = load::manifest(name, source)?;
        Ok(Self::compile(&manifest, (name, source)))
    }

    fn compile(manifest: &Manifest, (name, source): (&str, &str)) -> Self {
        let classes = Classes::new(manifest.classes.as_ref());
        let mut engine = Self::without_passes(manifest);
        engine.context = context_boundary(manifest, &classes);
        engine.letters = letters_pass(manifest, &classes, &engine.inventory(), (name, source));
        engine.stress = StressPass::new(manifest, &classes, &engine.format);
        engine.sound_passes = sound_passes(manifest, &engine.inventory());
        engine.suffixes = suffixes(manifest, &classes, &engine.inventory(), (name, source));
        engine.spelling = engine.compile_spelling(manifest);
        engine.acronym = manifest.acronym.as_ref().map(Acronym::new);
        engine
    }

    fn compile_spelling(&self, manifest: &Manifest) -> Option<Spelling> {
        let sounds = load::Sounds::new(&self.inventory());
        let spec = manifest.spelling.as_ref()?;
        Some(Spelling::new(spec, &sounds, &self.vowels))
    }

    /// The phonemes of a piece that is spelled, or that has a spelled prefix.
    pub(crate) fn spelled(&self, piece: &str) -> Option<Vec<Phoneme>> {
        let table = self.spelling.as_ref()?;
        let word = fold(piece, self.format.fold_table());
        spell(&word, table, false).or_else(|| {
            let (mut phonemes, rest) = spelled_prefix(&word, table)?;
            phonemes.extend(self.default_stressed(rest));
            Some(phonemes)
        })
    }

    /// Adds the model that types words for the `type=` conditions of the word
    /// lists, in place of any earlier one. Without a model, no such condition
    /// holds.
    #[must_use]
    pub fn with_model(mut self, model: Box<dyn Model>) -> Self {
        self.model = Some(model);
        self
    }

    /// One type for each entry of `words`, by position, and `None` for an entry
    /// that is `None`. Empty when there is no model or no word.
    pub(crate) fn word_types(&self, words: &[Option<String>]) -> Vec<Option<String>> {
        let Some(model) = &self.model else {
            return Vec::new();
        };
        let written: Vec<&str> = words.iter().flatten().map(String::as_str).collect();
        if written.is_empty() {
            return Vec::new();
        }
        let mut types = model.word_types(&written).into_iter();
        let typed = |word: &Option<String>| word.as_ref().and_then(|_| types.next().flatten());
        words.iter().map(typed).collect()
    }

    /// Whether the words of one clause let its capital words be acronyms.
    pub(crate) fn allows_acronyms(&self, words: &[&str]) -> bool {
        let limits = self.acronym.as_ref();
        limits.is_some_and(|limits| clause_allows_acronyms(words, limits))
    }

    /// The parts of a token that is an acronym, in a clause that allows them.
    pub(crate) fn acronym(&self, token: &str) -> Option<Vec<Vec<Sound>>> {
        self.acronym.as_ref().filter(|a| a.matches(token))?;
        self.lettered(token)
    }

    /// The letters of a word spelled by name, if the pack names them all.
    pub(crate) fn lettered(&self, token: &str) -> Option<Vec<Vec<Sound>>> {
        let letter = |c: &char| c.is_alphabetic() || is_combining_mark(*c);
        let letters: String = token.chars().filter(letter).collect();
        let word = fold(&letters, self.format.fold_table());
        let phonemes = spell(&word, self.spelling.as_ref()?, true)?;
        Some(self.rewritten(vec![vec![phonemes]]))
    }

    /// `parts` after every sounds pass that reads single words, each hyphen
    /// piece read alone and then joined to the piece before it. A clause pass
    /// may still rewrite them.
    pub(crate) fn rewritten(&self, parts: Vec<Pieces>) -> Vec<Vec<Sound>> {
        let mut passes = self.sound_passes.iter();
        let clause = passes.position(|(_, pass)| pass.reads_clause());
        let count = clause.unwrap_or(self.sound_passes.len());
        let piece = |piece| self.sounds_run(piece, count);
        let part = |pieces: Pieces| Part {
            phonemes: pieces.into_iter().flat_map(piece).collect(),
        };
        draft::open(parts.into_iter().map(part).collect())
    }

    /// Rewrites the words of one clause with each clause pass among the first
    /// `count` sounds passes. Gives the rules that fired in the last of them.
    pub(crate) fn rewrite_clause(&self, words: &mut [Draft], count: usize) -> Vec<usize> {
        let passes = self.sound_passes.iter().take(count);
        let passes = passes.map(|(_, pass)| pass);
        draft::rewrite(words, passes.filter(|pass| pass.reads_clause()))
    }

    /// `phonemes` after the first `count` sounds passes.
    pub(crate) fn sounds_run(&self, phonemes: Vec<Phoneme>, count: usize) -> Vec<Phoneme> {
        let passes = self.sound_passes.iter().take(count);
        passes.fold(phonemes, |phonemes, (_, pass)| pass.run(&phonemes).0)
    }

    /// The position among the sounds passes of the pass at index `pass` of
    /// the manifest, and that pass. `None` unless it is a sounds pass.
    pub(crate) fn sound_pass(&self, pass: usize) -> Option<(usize, &SoundPass)> {
        let mut passes = self.sound_passes.iter().enumerate();
        passes.find_map(|(order, (index, sounds))| (*index == pass).then_some((order, sounds)))
    }

    /// What a note says in place of its text, unless it has no sound or
    /// phonemes outside the inventory.
    pub(crate) fn replacement(&self, note: &Note) -> Option<Say> {
        let say = match note {
            Note::Phonemes(ipa) => Say::Phonemes(self.exact(ipa)?),
            Note::Respell(text) => self.respelling(text)?,
            _ => return None,
        };
        let parts = self.say(&say, false);
        let sounds = parts.iter().any(|part| !part.is_empty());
        sounds.then_some(say)
    }

    fn respelling(&self, text: &str) -> Option<Say> {
        let inventory = self.inventory();
        read_say(
            text,
            &load::Sounds::new(&inventory),
            self.format.fold_table(),
        )
        .ok()
    }

    /// One part for each space-separated group, without any rule, if every
    /// group is made of inventory symbols.
    pub(crate) fn exact(&self, ipa: &str) -> Option<Vec<Part>> {
        let inventory = self.inventory();
        let sounds = load::Sounds::new(&inventory);
        let part = |group| sounds.segment(group).map(|phonemes| Part { phonemes });
        let parts: Result<Vec<_>, _> = ipa.split_whitespace().map(part).collect();
        parts.ok()
    }

    /// A folded word as the passes and suffixes read it, without word lists.
    fn default_stressed(&self, word: &str) -> Vec<Phoneme> {
        let Reading { word, applied, .. } = self.read_folded(word.to_string());
        match &self.stress {
            Some(pass) => default_stress(&word, applied, pass),
            None => joined(applied),
        }
    }

    /// A folded word as the letters pass and the suffixes read it.
    pub(crate) fn read_folded(&self, word: String) -> Reading<'_> {
        let split = self.suffixes.as_ref().and_then(|set| {
            let (suffix, stem) = set.split(&word)?;
            Some((set, suffix, stem))
        });
        match split {
            Some((set, suffix, stem)) => self.read_suffixed((set, suffix), stem),
            None => Reading {
                applied: self.apply_folded(&word),
                word,
                suffix: None,
            },
        }
    }

    fn read_suffixed<'e>(
        &'e self,
        (set, suffix): (&'e Suffixes, &'e Suffix),
        stem: String,
    ) -> Reading<'e> {
        let mut applied = self.apply_folded(&stem);
        Reading {
            word: suffix.appended(stem, &mut applied),
            applied,
            suffix: Some((set, suffix)),
        }
    }

    fn token_format(manifest: &Manifest) -> TokenFormat {
        let format = TokenFormat::new(manifest.tokens.as_ref(), manifest.fold.as_ref());
        let mut format = format.with_numbers(manifest.numbers.as_ref());
        format.numbers.sounds.vowels = load::plain(&manifest.inventory.vowels);
        format
    }

    fn without_passes(manifest: &Manifest) -> Self {
        Self {
            format: Self::token_format(manifest),
            context: None,
            letters: None,
            stress: None,
            sound_passes: Vec::new(),
            suffixes: None,
            spelling: None,
            acronym: None,
            inventory_version: manifest.inventory_version,
            vowels: load::plain(&manifest.inventory.vowels),
            consonants: load::plain(&manifest.inventory.consonants),
            notations: Notations::new(&manifest.notations),
            words: WordList::default(),
            caller: Lexicon::default(),
            model: None,
        }
    }

    /// Loads a language pack from memory. Its word lists are `words.tsv` and
    /// `volunteers.tsv`, and a `[[data]]` entry for any other file is an error.
    /// The declared lists act as one, `words.tsv` first. In place of them the
    /// pack may hold `words.bin`, as [`Phonemizer::compile_pack`] makes it, if
    /// the manifest still declares a `[[data]]` entry. It may not hold
    /// `words.bin` and a list.
    pub fn from_pack(pack: &Pack<'_>) -> Result<Self, LoadError> {
        let (name, source) = pack.manifest_text()?;
        let manifest = load::manifest(name, source)?;
        Self::with_data(&manifest, (name, source), pack)
    }

    /// The faults that keep `pack` from loading, at most 100, and none when
    /// [`Phonemizer::from_pack`] loads it. The first is the error that
    /// `from_pack` gives, and the rest come by line. A check that depends on a
    /// faulty part is left out, so a later check can find more. A fault that
    /// hides other parts of the pack comes alone. The faults of the data files
    /// come only when the manifest has none, those of `words.tsv` first.
    pub fn check_pack(pack: &Pack<'_>) -> Vec<LoadError> {
        let Err(first) = Self::from_pack(pack) else {
            return Vec::new();
        };
        let text = pack.manifest_text();
        let found = text.map(|(name, source)| load::manifest_faults(name, source));
        let mut found = found.unwrap_or_default();
        if found.is_empty() {
            found = Self::data_faults(pack).unwrap_or_default();
        }
        if found.is_empty() {
            return vec![first];
        }
        found
    }

    /// The faults of the `[[data]]` entries, at most [`load::MAX_FAULTS`].
    /// Without any, those of the word lists, and none when the pack holds
    /// compiled lists. An error when the manifest does not load.
    fn data_faults(pack: &Pack<'_>) -> Result<Vec<LoadError>, LoadError> {
        let file = pack.manifest_text()?;
        let manifest = load::manifest(file.0, file.1)?;
        let unread = load::unread_data(&manifest, file, load::MAX_FAULTS);
        if !unread.is_empty() || pack.bytes(COMPILED_LIST).is_some() {
            return Ok(unread);
        }
        let read = Self::compile(&manifest, file).pack_lexicon(&manifest, pack);
        let mut found = read.err().unwrap_or_default();
        found.truncate(load::MAX_FAULTS);
        Ok(found)
    }

    /// The engine of `pack` before it reads a data file, and its manifest.
    /// Errors when the manifest does not load, or declares a data file the
    /// engine does not read.
    pub(crate) fn without_data(pack: &Pack<'_>) -> Result<(Self, Manifest), LoadError> {
        let (name, source) = pack.manifest_text()?;
        let manifest = load::manifest(name, source)?;
        load::check_data_read(&manifest, (name, source))?;
        Ok((Self::compile(&manifest, (name, source)), manifest))
    }

    /// [`Phonemizer::from_pack`] and the work it does on the data files: the
    /// bytes it checks and composes. The same pack gives the same count. For
    /// tests only.
    #[doc(hidden)]
    pub fn from_pack_step_count(pack: &Pack<'_>) -> (Result<Self, LoadError>, u64) {
        let before = steps::total();
        let loaded = Self::from_pack(pack);
        (loaded, steps::total().wrapping_sub(before))
    }

    /// The engine of `manifest`, with the data files it declares. `file` is the
    /// name and the text the manifest was read from.
    pub(crate) fn with_data(
        manifest: &Manifest,
        file: (&str, &str),
        pack: &Pack<'_>,
    ) -> Result<Self, LoadError> {
        load::check_data_read(manifest, file)?;
        let mut engine = Self::compile(manifest, file);
        engine.words = engine.pack_words(manifest, pack)?;
        Ok(engine)
    }

    pub(crate) fn format(&self) -> &TokenFormat {
        &self.format
    }

    /// The suffix of `word` and its stem, folded, with the first repair that
    /// holds.
    pub(crate) fn suffix_split(&self, word: &str) -> Option<(&Suffix, String)> {
        let word = fold(word, self.format.fold_table());
        self.suffixes.as_ref()?.split(&word)
    }

    /// Lines of the suffix and the repair that read one hyphen piece.
    pub(crate) fn piece_sections(&self, piece: &str) -> Vec<usize> {
        let word = fold(piece, self.format.fold_table());
        let set = self.suffixes.as_ref();
        set.map_or_else(Vec::new, |set| set.sections(&word).collect())
    }

    /// [`Suffixes::moved_dots`], and `dots` as they are without suffixes.
    pub(crate) fn moved_dots(&self, word: &str, dots: HashSet<usize>) -> HashSet<usize> {
        match &self.suffixes {
            Some(set) if !dots.is_empty() => set.moved_dots(word, dots),
            _ => dots,
        }
    }

    pub(crate) fn letters(&self) -> Option<&LettersPass> {
        self.letters.as_ref()
    }

    /// The phonemes of one hyphen piece of a word as the passes read it, with
    /// the stress branch if the pack has a stress pass.
    pub(crate) fn stressed(
        &self,
        piece: &str,
        clause_final: bool,
    ) -> (Vec<Phoneme>, Option<StressRule>) {
        let word = fold(piece, self.format.fold_table());
        let Reading { word, applied, .. } = self.read_folded(word);
        let Some(pass) = &self.stress else {
            return (joined(applied), None);
        };
        let (phonemes, rule) = assign_stress(&word, applied, pass, clause_final);
        (phonemes, Some(rule))
    }

    /// The rules that read one hyphen piece of a word.
    pub(crate) fn applied(&self, piece: &str) -> Vec<Applied> {
        self.apply_folded(&fold(piece, self.format.fold_table()))
    }

    pub(crate) fn apply_folded(&self, word: &str) -> Vec<Applied> {
        let Some(pass) = &self.letters else {
            return Vec::new();
        };
        let context = self.context.as_ref();
        let end = context.map_or(word.len(), |boundary| cut(word, boundary).end);
        apply_letters(word, pass, end)
    }

    /// The work [`Phonemizer::phonemize`] does on `input`: the bytes it scans
    /// for words and marks, the bytes it folds, including those for word-list
    /// lookups, and the letter rules and suffixes it tries. The same engine and
    /// input give the same count. For tests only.
    #[doc(hidden)]
    pub fn step_count(&self, input: &Input) -> u64 {
        let before = steps::total();
        self.phonemize(input);
        steps::total().wrapping_sub(before)
    }

    /// The notation that the pack names `name`, to show output in symbols other
    /// than those of the inventory. `None` when the pack has no such notation.
    pub fn notation(&self, name: &str) -> Option<Notation<'_>> {
        self.notations.get(name)
    }

    /// The sounds this language can produce.
    pub fn inventory(&self) -> Inventory<'_> {
        Inventory {
            version: self.inventory_version,
            vowels: &self.vowels,
            consonants: &self.consonants,
        }
    }
}

/// One word, as read.
pub(crate) struct Reading<'e> {
    /// The word the sounds came from, which has the repaired stem.
    pub word: String,
    pub applied: Vec<Applied>,
    /// The suffix that wrote the last of `applied`.
    pub suffix: Option<(&'e Suffixes, &'e Suffix)>,
}

fn suffixes(
    manifest: &Manifest,
    classes: &Classes,
    inventory: &Inventory<'_>,
    file: (&str, &str),
) -> Option<Suffixes> {
    let sounds = load::Sounds::new(inventory);
    let any = !manifest.suffixes.is_empty();
    any.then(|| Suffixes::new(manifest, classes, sounds, file))
}

fn context_boundary(manifest: &Manifest, classes: &Classes) -> Option<Boundary> {
    let context = manifest.boundary.as_ref()?.context.as_ref()?;
    Some(Boundary::new(context, classes))
}

fn letters_pass(
    manifest: &Manifest,
    classes: &Classes,
    inventory: &Inventory<'_>,
    (name, source): (&str, &str),
) -> Option<LettersPass> {
    let sounds = load::Sounds::new(inventory);
    let pass = manifest.passes.first()?;
    let origin = Origin::new(name, source, manifest);
    Some(LettersPass::new(pass, classes, &sounds, origin))
}

fn sound_passes(manifest: &Manifest, inventory: &Inventory<'_>) -> Vec<(usize, SoundPass)> {
    let sounds = load::Sounds::new(inventory);
    let classes = SoundClasses::new(manifest.sound_classes.as_ref());
    let passes = manifest.passes.iter().enumerate();
    let passes = passes.filter(|(_, pass)| *pass.kind.get_ref() == PassKind::Sounds);
    let compiled = passes.map(|(index, pass)| (index, SoundPass::new(pass, &classes, &sounds)));
    compiled.collect()
}
