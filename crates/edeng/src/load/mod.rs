mod check;
mod error;
pub(crate) mod format;

use std::collections::{HashMap, HashSet};

use serde::de::DeserializeOwned;
use toml::Spanned;

pub use error::LoadError;
use error::SegmentError;
pub(crate) use format::{Fold, Tokens};
use format::{Head, Manifest, Symbols};

use crate::lexicon::WORD_LISTS;
use crate::sound_pass::BOUNDARY;
use crate::{Inventory, Phoneme, Stress};

const SCHEMA: u32 = 1;
const MAX_SYMBOL_BYTES: usize = 16;
/// Most faults of one pack. A fault costs a count of the lines before it.
pub(crate) const MAX_FAULTS: usize = 100;
pub(crate) const PACK_MANIFEST: &str = "language.toml";

/// The files of a language pack, held in memory.
#[derive(Debug, Clone, Copy)]
pub struct Pack<'a> {
    files: &'a [(&'a str, &'a [u8])],
}

impl<'a> Pack<'a> {
    /// Takes `(name, bytes)` pairs. A pack needs `language.toml`.
    pub fn new(files: &'a [(&'a str, &'a [u8])]) -> Self {
        Self { files }
    }

    pub(crate) fn manifest_text(&self) -> Result<(&'static str, &'a str), LoadError> {
        Ok((PACK_MANIFEST, self.text(PACK_MANIFEST)?))
    }

    pub(crate) fn bytes(&self, name: &str) -> Option<&'a [u8]> {
        let found = self.files.iter().find(|(file, _)| *file == name);
        found.map(|(_, bytes)| *bytes)
    }

    pub(crate) fn text(&self, name: &str) -> Result<&'a str, LoadError> {
        let bytes = self
            .bytes(name)
            .ok_or_else(|| LoadError::new(name, 1, "file is missing from the pack"))?;
        std::str::from_utf8(bytes).map_err(|e| {
            let valid = bytes.get(..e.valid_up_to()).unwrap_or_default();
            LoadError::new(name, line_of(valid), "file is not UTF-8")
        })
    }
}

struct Source<'a> {
    name: &'a str,
    text: &'a str,
    /// Most faults to look for in one list of checks.
    limit: usize,
}

impl Source<'_> {
    /// The faults among `results`, as far as the limit.
    fn faults(&self, results: impl IntoIterator<Item = Result<(), LoadError>>) -> Vec<LoadError> {
        let found = results.into_iter().filter_map(Result::err);
        found.take(self.limit).collect()
    }

    fn parse<T: DeserializeOwned>(&self) -> Result<T, LoadError> {
        toml::from_str(self.text).map_err(|e| {
            let start = e.span().map_or(0, |span| span.start);
            self.error(start, e.message())
        })
    }

    fn error(&self, at: usize, message: impl Into<String>) -> LoadError {
        let before = self.text.as_bytes().get(..at).unwrap_or_default();
        LoadError::new(self.name, line_of(before), message)
    }

    fn reject<T>(&self, value: &Spanned<T>, message: impl Into<String>) -> LoadError {
        self.error(value.span().start, message)
    }
}

fn line_of(before: &[u8]) -> usize {
    before.iter().filter(|byte| **byte == b'\n').count() + 1
}

/// Where the lines of a file end, to find many line numbers in one text.
pub(crate) struct Lines(Vec<usize>);

impl Lines {
    pub(crate) fn new(text: &str) -> Self {
        Self(text.match_indices('\n').map(|(at, _)| at).collect())
    }

    /// The line of byte `at`, counted from 1.
    pub(crate) fn of(&self, at: usize) -> usize {
        self.0.partition_point(|&end| end < at) + 1
    }
}

pub(crate) fn manifest(name: &str, text: &str) -> Result<Manifest, LoadError> {
    let limit = 1;
    let source = Source { name, text, limit };
    let manifest = versioned(&source)?;
    let first = faults_of(&source, &manifest).into_iter().next();
    first.map_or(Ok(manifest), Err)
}

/// Every fault of the manifest `text`, the one [`manifest`] reports first and
/// the rest by line. A fault that hides the rest of the file comes alone.
pub(crate) fn manifest_faults(name: &str, text: &str) -> Vec<LoadError> {
    let limit = MAX_FAULTS;
    let source = Source { name, text, limit };
    let found = versioned(&source).map(|manifest| faults_of(&source, &manifest));
    let mut found = found.unwrap_or_else(|hiding| vec![hiding]);
    if let Some((_, rest)) = found.split_first_mut() {
        rest.sort_by_key(|fault| fault.line);
    }
    found.truncate(MAX_FAULTS);
    found
}

/// The manifest, if it parses and this engine reads its versions.
fn versioned(source: &Source<'_>) -> Result<Manifest, LoadError> {
    let manifest = source.parse::<Manifest>().map_err(|strict| {
        let head = source.parse::<Head>().ok();
        head.and_then(|head| version_finding(source, &head))
            .unwrap_or(strict)
    })?;
    check_versions(source, &manifest.schema, &manifest.min_engine)?;
    Ok(manifest)
}

/// The faults in the order they are checked. The sections are not checked when
/// the faults before them reach the limit.
fn faults_of(source: &Source<'_>, manifest: &Manifest) -> Vec<LoadError> {
    let mut found = provenance_faults(source, manifest);
    let (symbols, faulty) = inventory_faults(source, &manifest.inventory);
    found.extend(symbols);
    if found.len() < source.limit {
        found.extend(section_faults(source, manifest, &faulty));
    }
    found
}

/// Fails when the manifest declares a data file that the engine does not read.
pub(crate) fn check_data_read(manifest: &Manifest, file: (&str, &str)) -> Result<(), LoadError> {
    let first = unread_data(manifest, file, 1).into_iter().next();
    first.map_or(Ok(()), Err)
}

/// The faults of the `[[data]]` entries that the engine does not read, one for
/// each entry, at most `limit`.
pub(crate) fn unread_data(
    manifest: &Manifest,
    (name, text): (&str, &str),
    limit: usize,
) -> Vec<LoadError> {
    let source = Source { name, text, limit };
    let files = manifest.data.iter().map(|entry| &entry.file);
    let unread = files.filter(|file| !WORD_LISTS.contains(&file.get_ref().as_str()));
    source.faults(unread.map(|file| {
        let message = format!("`{}` is not a data file the engine reads", file.get_ref());
        Err(source.reject(file, message))
    }))
}

/// The faults of the symbols, and the symbols that cannot be read.
fn inventory_faults<'m>(
    source: &Source<'_>,
    symbols: &'m Symbols,
) -> (Vec<LoadError>, Vec<&'m str>) {
    let (vowels, consonants) = (plain(&symbols.vowels), plain(&symbols.consonants));
    let sounds = Sounds::new(&unversioned(&vowels, &consonants));
    let found = symbol_faults(source, symbols, &sounds);
    if found.is_empty() {
        return (found, Vec::new());
    }
    let all = symbols.vowels.iter().chain(&symbols.consonants);
    let all = all.map(|symbol| symbol.get_ref().as_str());
    let faulty = all.filter(|text| symbol_fault(text, &sounds).is_some());
    (found, faulty.collect())
}

fn section_faults(source: &Source<'_>, manifest: &Manifest, faulty: &[&str]) -> Vec<LoadError> {
    // A rule that writes a faulty symbol without its mark is not at fault.
    let vowels = unstressed(&manifest.inventory.vowels);
    let consonants = unstressed(&manifest.inventory.consonants);
    let sounds = Sounds::new(&unversioned(&vowels, &consonants));
    check::sections(source, manifest, &sounds, faulty)
}

fn unversioned<'a>(vowels: &'a [String], consonants: &'a [String]) -> Inventory<'a> {
    Inventory {
        version: 0,
        vowels,
        consonants,
    }
}

fn unstressed(symbols: &[Spanned<String>]) -> Vec<String> {
    let texts = symbols.iter().map(|symbol| symbol.get_ref());
    texts.map(|text| text.replace(['ˈ', 'ˌ'], "")).collect()
}

/// The JSON schema of `language.toml`.
#[cfg(feature = "schema")]
pub fn pack_schema() -> schemars::Schema {
    let bounds = schemars::transform::RecursiveTransform(bound_u32);
    let settings = schemars::generate::SchemaSettings::default().with_transform(bounds);
    settings.into_generator().into_root_schema_for::<Manifest>()
}

/// Gives a `uint32` schema a `maximum`, because validators do not enforce
/// `format`.
#[cfg(feature = "schema")]
fn bound_u32(schema: &mut schemars::Schema) {
    if schema.get("format").and_then(|format| format.as_str()) == Some("uint32") {
        schema.insert("maximum".to_string(), u32::MAX.into());
    }
}

fn check_versions(
    source: &Source<'_>,
    schema: &Spanned<u32>,
    min_engine: &Spanned<String>,
) -> Result<(), LoadError> {
    check_engine(source, min_engine)?;
    match other_schema(i64::from(*schema.get_ref())) {
        Some(message) => Err(source.reject(schema, message)),
        None => Ok(()),
    }
}

fn check_engine(source: &Source<'_>, min_engine: &Spanned<String>) -> Result<(), LoadError> {
    let wanted = min_engine.get_ref();
    let message = match release(wanted) {
        None => Some(format!("`{wanted}` is not a version")),
        Some(_) => newer_engine(wanted),
    };
    message.map_or(Ok(()), |message| Err(source.reject(min_engine, message)))
}

/// What the version keys prove about a pack that does not parse.
fn version_finding(source: &Source<'_>, head: &Head) -> Option<LoadError> {
    let engine = head.min_engine.as_ref().and_then(|value| {
        let message = newer_engine(value.get_ref().as_str()?)?;
        Some(source.reject(value, message))
    });
    engine.or_else(|| {
        let value = head.schema.as_ref()?;
        let message = other_schema(value.get_ref().as_integer()?)?;
        Some(source.reject(value, message))
    })
}

fn newer_engine(wanted: &str) -> Option<String> {
    let engine = env!("CARGO_PKG_VERSION");
    (release(wanted) > release(engine))
        .then(|| format!("pack needs engine {wanted}, this is {engine}"))
}

fn other_schema(found: i64) -> Option<String> {
    (found != i64::from(SCHEMA)).then(|| format!("unsupported schema {found}"))
}

fn release(version: &str) -> Option<[u64; 3]> {
    // `+` splits first, because build metadata may contain `-`.
    let (rest, build) = suffix(version, '+');
    let (core, pre) = suffix(rest, '-');
    if !build.into_iter().chain(pre).all(are_identifiers) {
        return None;
    }
    let numbers: Option<Vec<u64>> = core.split('.').map(|part| part.parse().ok()).collect();
    numbers?.try_into().ok()
}

fn suffix(version: &str, mark: char) -> (&str, Option<&str>) {
    let split = version.split_once(mark);
    split.map_or((version, None), |(head, tail)| (head, Some(tail)))
}

/// Whether `suffix` is a list of identifiers separated by dots, each made of
/// ASCII letters, digits and hyphens and none empty.
fn are_identifiers(suffix: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let mut identifiers = suffix.split('.');
    identifiers.all(|one| !one.is_empty() && one.chars().all(allowed))
}

fn provenance_faults(source: &Source<'_>, manifest: &Manifest) -> Vec<LoadError> {
    let fields = [
        ("language", &manifest.language),
        ("licence", &manifest.licence),
        ("source", &manifest.source),
    ];
    let empty = fields.iter().filter(|(_, v)| v.get_ref().trim().is_empty());
    source.faults(empty.map(|(key, value)| Err(source.reject(value, format!("`{key}` is empty")))))
}

/// Each symbol is listed once and reads back as itself.
fn symbol_faults(source: &Source<'_>, symbols: &Symbols, sounds: &Sounds<'_>) -> Vec<LoadError> {
    let mut seen = HashSet::new();
    let all = in_file_order(symbols).into_iter();
    source.faults(all.map(|symbol| check_symbol(source, symbol, sounds, &mut seen)))
}

fn check_symbol<'a>(
    source: &Source<'_>,
    symbol: &'a Spanned<String>,
    sounds: &Sounds<'_>,
    seen: &mut HashSet<&'a str>,
) -> Result<(), LoadError> {
    let text = symbol.get_ref().as_str();
    let repeat = || (!seen.insert(text)).then(|| "it is listed twice".to_string());
    let fault = symbol_fault(text, sounds).or_else(repeat);
    fault.map_or(Ok(()), |fault| {
        let error = source.reject(symbol, format!("bad symbol `{text}`: {fault}"));
        Err(error.of_sound(text))
    })
}

fn in_file_order(symbols: &Symbols) -> Vec<&Spanned<String>> {
    let mut all: Vec<_> = symbols.vowels.iter().chain(&symbols.consonants).collect();
    all.sort_by_key(|symbol| symbol.span().start);
    all
}

fn symbol_fault(text: &str, sounds: &Sounds<'_>) -> Option<String> {
    if text.len() > MAX_SYMBOL_BYTES {
        return Some(format!("longer than {MAX_SYMBOL_BYTES} bytes"));
    }
    if text.contains(['ˈ', 'ˌ']) {
        return Some("it has a stress mark".to_string());
    }
    if text.contains(BOUNDARY) {
        return Some(format!("`{BOUNDARY}` marks a word boundary in a rule"));
    }
    match sounds.segment(text) {
        Ok(read) if matches!(read.as_slice(), [one] if one.symbol == text) => None,
        Ok(_) => Some("it is not one phoneme".to_string()),
        Err(error) => Some(error.to_string()),
    }
}

pub(crate) fn plain(symbols: &[Spanned<String>]) -> Vec<String> {
    symbols.iter().map(|s| s.get_ref().clone()).collect()
}

/// The inventory, indexed by symbol. The value is `true` for a vowel, also when
/// the symbol is listed as a consonant too.
pub(crate) struct Sounds<'a> {
    vowel: HashMap<&'a str, bool>,
}

impl<'a> Sounds<'a> {
    pub(crate) fn new(inventory: &Inventory<'a>) -> Self {
        let vowels = inventory.vowels.iter().map(|s| (s.as_str(), true));
        let consonants = inventory.consonants.iter().map(|s| (s.as_str(), false));
        Self {
            vowel: consonants.chain(vowels).collect(),
        }
    }

    pub(crate) fn has(&self, symbol: &str) -> bool {
        self.vowel.contains_key(symbol)
    }

    pub(crate) fn is_vowel(&self, symbol: &str) -> bool {
        self.vowel.get(symbol).copied().unwrap_or(false)
    }

    /// Splits IPA into the inventory's symbols, longest symbol first.
    pub(crate) fn segment(&self, ipa: &str) -> Result<Vec<Phoneme>, SegmentError> {
        let mut phonemes = Vec::new();
        let mut rest = ipa;
        while !rest.is_empty() {
            let (phoneme, after) = self.next_phoneme(rest, ipa.len() - rest.len())?;
            phonemes.push(phoneme);
            rest = after;
        }
        Ok(phonemes)
    }

    fn next_phoneme<'i>(
        &self,
        rest: &'i str,
        at: usize,
    ) -> Result<(Phoneme, &'i str), SegmentError> {
        let (stress, body) = strip_stress(rest);
        let found = self.longest(body);
        let found = found.filter(|(_, vowel)| stress.is_none() || *vowel);
        let missing = stress.map_or(SegmentError::Unknown(at), |_| SegmentError::Stress(at));
        let (symbol, _) = found.ok_or(missing)?;
        let after = body.get(symbol.len()..).unwrap_or_default();
        let symbol = symbol.to_string();
        Ok((Phoneme { symbol, stress }, after))
    }

    /// The longest symbol that starts `text`, and whether it is a vowel.
    fn longest<'t>(&self, text: &'t str) -> Option<(&'t str, bool)> {
        (1..=text.len().min(MAX_SYMBOL_BYTES))
            .rev()
            .filter_map(|end| text.get(..end))
            .find_map(|prefix| self.vowel.get(prefix).map(|vowel| (prefix, *vowel)))
    }
}

fn strip_stress(text: &str) -> (Option<Stress>, &str) {
    if let Some(body) = text.strip_prefix('ˈ') {
        (Some(Stress::Primary), body)
    } else if let Some(body) = text.strip_prefix('ˌ') {
        (Some(Stress::Secondary), body)
    } else {
        (None, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(symbols: &[&str]) -> Vec<String> {
        symbols.iter().map(|s| (*s).to_string()).collect()
    }

    fn phoneme(symbol: &str, stress: Option<Stress>) -> Phoneme {
        Phoneme {
            symbol: symbol.to_string(),
            stress,
        }
    }

    fn split(ipa: &str) -> Result<Vec<Phoneme>, SegmentError> {
        let (vowels, consonants) = (owned(&["ɛ"]), owned(&["p", "pʰ", "t", "q"]));
        let inventory = Inventory {
            version: 1,
            vowels: &vowels,
            consonants: &consonants,
        };
        Sounds::new(&inventory).segment(ipa)
    }

    #[test]
    fn the_longest_symbol_wins_and_stress_marks_its_vowel() {
        let expected = vec![
            phoneme("pʰ", None),
            phoneme("t", None),
            phoneme("ɛ", Some(Stress::Primary)),
            phoneme("q", None),
        ];
        assert_eq!(split("pʰtˈɛq"), Ok(expected));
        assert_eq!(split("ˌɛ"), Ok(vec![phoneme("ɛ", Some(Stress::Secondary))]));
    }

    #[test]
    fn stress_needs_a_vowel_and_symbols_must_be_known() {
        for ipa in ["ˈt", "ɛˈ", "ˈˌɛ", "ψ"] {
            assert!(split(ipa).is_err(), "{ipa}");
        }
    }
}
