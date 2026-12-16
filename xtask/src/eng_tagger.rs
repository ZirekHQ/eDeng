//! `cargo xtask eng-tagger <data dir>` trains the model of the English
//! homograph tagger on the `train` sentences of the Wikipedia homograph data
//! of Google. It never reads the held-out sentences.

mod train;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use edeng::{Input, Model, Phonemizer};
use edeng_eng_tagger::features;

use crate::schema::root;
use train::{classifier, Example};

const TYPES: &str = include_str!("../../crates/edeng-eng-tagger/types.tsv");
const MODEL: &str = "crates/edeng-eng-tagger/model/model.tsv";

/// The words of each stretch that the engine asked about.
type Stretches = Arc<Mutex<Vec<Vec<String>>>>;

/// A model that types nothing and keeps the words it is asked about, so that
/// training takes its features from what the tagger will get.
#[derive(Debug)]
struct Recorder(Stretches);

impl Model for Recorder {
    fn word_types(&self, words: &[&str]) -> Vec<Option<String>> {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        seen.push(words.iter().copied().map(str::to_owned).collect());
        Vec::new()
    }
}

/// The word type of each `wordid`.
type Types = BTreeMap<&'static str, &'static str>;
type Examples = BTreeMap<String, Vec<Example>>;

struct Reader {
    engine: Phonemizer,
    seen: Stretches,
}

/// A sentence of the data with its marked word, which starts at byte `start`.
struct Sentence {
    word: String,
    wordid: String,
    text: String,
    start: usize,
}

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [data] = args else {
        return Err("usage: cargo xtask eng-tagger <data dir>".into());
    };
    let (model, unread) = model(&Path::new(data).join("train"))?;
    fs::write(root().join(MODEL), model)?;
    writeln!(io::stdout(), "{unread} sentences left out")?;
    Ok(())
}

/// The model of the sentences in `dir`, and how many of them are left out
/// because the engine does not read the marked word as often as their text has
/// it.
fn model(dir: &Path) -> Result<(String, usize), Box<dyn Error>> {
    let sentences = sentences(dir)?;
    if sentences.is_empty() {
        return Err(format!("{}: no sentences", dir.display()).into());
    }
    let homographs: BTreeSet<String> = sentences.iter().map(|s| s.word.clone()).collect();
    let (words, unread) = examples(sentences)?;
    if let Some(word) = homographs.iter().find(|word| !words.contains_key(*word)) {
        return Err(format!("`{word}`: no sentence gives an example").into());
    }
    let model = words.iter().map(|(word, all)| classifier(word, all));
    Ok((model.collect(), unread))
}

/// The examples of each word, and how many sentences give none.
fn examples(sentences: Vec<Sentence>) -> Result<(Examples, usize), Box<dyn Error>> {
    let types: Types = TYPES.lines().filter_map(|l| l.split_once('\t')).collect();
    let reader = Reader::new()?;
    let (mut words, mut unread) = (Examples::new(), 0);
    for sentence in sentences {
        match reader.example(&types, &sentence)? {
            Some(example) => words.entry(sentence.word).or_default().push(example),
            None => unread += 1,
        }
    }
    Ok((words, unread))
}

/// The rows of every file of `dir` after its header line, in the order of the
/// file names.
fn sentences(dir: &Path) -> Result<Vec<Sentence>, Box<dyn Error>> {
    let named = |error: io::Error| format!("{}: {error}", dir.display());
    let entries = fs::read_dir(dir).map_err(named)?;
    let entries = entries.map(|entry| entry.map(|e| e.path()));
    let mut files: Vec<PathBuf> = entries.collect::<io::Result<_>>().map_err(named)?;
    files.sort();
    let mut all = Vec::new();
    for file in files {
        for (index, line) in fs::read_to_string(&file)?.lines().enumerate().skip(1) {
            let fault = || format!("{}:{}: faulty row", file.display(), index + 1);
            all.push(row(line).ok_or_else(fault)?);
        }
    }
    Ok(all)
}

/// A row: `homograph`, `wordid`, `sentence` and `start`. Later cells are
/// ignored.
fn row(line: &str) -> Option<Sentence> {
    let mut cells = line.split('\t').map(unquoted);
    Some(Sentence {
        word: cells.next()?,
        wordid: cells.next()?,
        text: cells.next()?,
        start: cells.next()?.parse().ok()?,
    })
}

fn unquoted(cell: &str) -> String {
    let inner = cell.strip_prefix('"').and_then(|c| c.strip_suffix('"'));
    inner.map_or_else(|| cell.to_string(), |c| c.replace("\"\"", "\""))
}

/// How many times `word`, given in lower case, is a word of `text` in any case.
fn occurrences(text: &str, word: &str) -> usize {
    let tokens = text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'));
    tokens.filter(|t| t.to_lowercase() == word).count()
}

impl Reader {
    fn new() -> Result<Self, Box<dyn Error>> {
        let seen = Stretches::default();
        let recorder = Box::new(Recorder(Arc::clone(&seen)));
        let engine = edeng_eng_words::phonemizer()?.with_model(recorder);
        Ok(Self { engine, seen })
    }

    fn stretches(&self, text: &str) -> Vec<Vec<String>> {
        let input = Input::text(text);
        self.engine.sentences(&input).for_each(drop);
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *seen)
    }

    fn example(
        &self,
        types: &Types,
        sentence: &Sentence,
    ) -> Result<Option<Example>, Box<dyn Error>> {
        let kind = types.get(sentence.wordid.as_str());
        let kind = kind.ok_or_else(|| format!("`{}` has no type", sentence.wordid))?;
        let features = self.features(sentence)?;
        Ok(features.map(|features| Example {
            features,
            kind: kind.to_string(),
        }))
    }

    /// The features of the marked word of `sentence`: the same occurrence of
    /// the word in the stretches as in the text. `None` when the engine reads
    /// the word another number of times than the text has it.
    fn features(&self, sentence: &Sentence) -> Result<Option<Vec<String>>, Box<dyn Error>> {
        let before = sentence.text.get(..sentence.start);
        let before = before.ok_or_else(|| format!("bad start in `{}`", sentence.text))?;
        let stretches = self.stretches(&sentence.text);
        let places: Vec<_> = places(&stretches, &sentence.word).collect();
        if places.len() != occurrences(&sentence.text, &sentence.word) {
            return Ok(None);
        }
        let marked = places.get(occurrences(before, &sentence.word));
        Ok(marked.map(|(words, index)| features(words, *index)))
    }
}

/// Each place of `word` in the stretches: the words of the stretch and the
/// index of the word.
fn places<'s>(
    stretches: &'s [Vec<String>],
    word: &'s str,
) -> impl Iterator<Item = (Vec<&'s str>, usize)> {
    stretches.iter().flat_map(move |stretch| {
        let words: Vec<&str> = stretch.iter().map(String::as_str).collect();
        let hits = stretch.iter().enumerate();
        let hits = hits.filter(move |(_, w)| w.to_lowercase() == word);
        let hits: Vec<_> = hits.map(|(index, _)| (words.clone(), index)).collect();
        hits
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sentence(word: &str, text: &str, start: usize) -> Sentence {
        Sentence {
            word: word.to_string(),
            wordid: String::new(),
            text: text.to_string(),
            start,
        }
    }

    #[test]
    fn the_features_are_those_of_the_marked_occurrence() -> Result<(), Box<dyn Error>> {
        let reader = Reader::new()?;
        let got = reader.features(&sentence("read", "I read, to Read it.", 11))?;
        assert_eq!(got, Some(features(&["to", "Read", "it"], 1)));
        Ok(())
    }

    #[test]
    fn data_that_gives_a_homograph_no_example_is_an_error() -> Result<(), Box<dyn Error>> {
        let dir = std::env::temp_dir().join(format!("edeng-tagger-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let fault = |dir: &Path| model(dir).err().map(|error| error.to_string());
        let empty = fault(&dir);
        let rows = "homograph\twordid\tsentence\tstart\nabsent\tread_past\tI read.\t0\n";
        fs::write(dir.join("rows.tsv"), rows)?;
        let unread = fault(&dir);
        fs::remove_dir_all(&dir)?;
        assert!(empty.is_some_and(|why| why.ends_with("no sentences")));
        assert_eq!(
            unread,
            Some("`absent`: no sentence gives an example".into())
        );
        Ok(())
    }

    #[test]
    fn a_quoted_cell_loses_its_quotes() {
        let got = row("\"read\"\t\"read_past\"\t\"A \"\"read\"\" book\"\t3\t7");
        let got = got.map(|s| (s.word, s.wordid, s.text, s.start));
        let want = ("read", "read_past", "A \"read\" book", 3);
        assert_eq!(
            got,
            Some((want.0.into(), want.1.into(), want.2.into(), want.3))
        );
    }
}
