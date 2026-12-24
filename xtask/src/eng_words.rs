//! `cargo xtask eng-words <cmudict.dict>` writes the English word list.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use edeng::{LexiconError, Phonemizer};

use crate::schema::root;

const HEADER: &str = "written\tsay\tnote";
const SYMBOLS: &str = include_str!("../../crates/edeng-eng/arpabet.tsv");
const LIST: &str = "crates/edeng-eng-words/list/words.tsv";
const HOMOGRAPHS: &str = "crates/edeng-eng-words/list/homographs.tsv";

/// A converted list and how many words of the source it leaves out.
#[derive(Debug)]
struct Converted {
    list: String,
    dropped: usize,
}

/// One row of the new list. A noted row was written by hand.
struct Row {
    text: String,
    noted: bool,
}

type Rows = BTreeMap<String, Row>;

pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [source] = args else {
        return Err("usage: cargo xtask eng-words <cmudict.dict>".into());
    };
    let current = Current::read(root().join(LIST))?;
    let engine = edeng_eng::phonemizer()?;
    let cmudict = fs::read_to_string(source)?;
    let converted = convert(&engine, SYMBOLS, &cmudict, &current.text)?;
    let homographs = fs::read_to_string(root().join(HOMOGRAPHS))?;
    joins(&engine, &homographs, &converted.list)?;
    current.replace(&converted.list)?;
    let dropped = converted.dropped;
    writeln!(io::stdout(), "{dropped} words left out")?;
    Ok(())
}

/// Fails on the first line the engine refuses of `homographs` followed by the
/// rows of `list`, which the build of the word list joins in that order.
fn joins(engine: &Phonemizer, homographs: &str, list: &str) -> Result<(), String> {
    let rows = list.split_once('\n').map_or("", |(_, rows)| rows);
    let joined = format!("{homographs}{rows}");
    match refusals(engine, &joined).first() {
        Some((word, why)) => Err(format!("`{word}`: {}", why.message)),
        None => Ok(()),
    }
}

/// A word list as a run found it. A list without a file is empty.
pub(crate) struct Current {
    path: PathBuf,
    pub(crate) text: String,
}

impl Current {
    pub(crate) fn read(path: PathBuf) -> io::Result<Self> {
        let text = text_of(&path)?;
        Ok(Self { path, text })
    }

    /// Writes `text` in place of the list, which stays as it is on an error.
    /// Fails if the list is no longer as it was read, checked just before the
    /// rename, or if the staging file beside it already exists, as when another
    /// run has it.
    pub(crate) fn replace(&self, text: &str) -> io::Result<()> {
        let new = self.path.with_extension("tsv.new");
        let mut staged = create(&new)?;
        let written = staged.write_all(text.as_bytes());
        let unchanged = written.and_then(|()| self.unchanged());
        let renamed = unchanged.and_then(|()| fs::rename(&new, &self.path));
        renamed.map_err(|error| discarded(error, fs::remove_file(&new), &new))
    }

    /// Fails if the list is no longer as it was read.
    fn unchanged(&self) -> io::Result<()> {
        if text_of(&self.path)? == self.text {
            return Ok(());
        }
        let list = self.path.display();
        let message = format!("{list} changed during the run; run the command again");
        Err(io::Error::other(message))
    }
}

/// The text of the file at `path`, empty if there is none.
fn text_of(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        read => read.map_err(|error| named(path, &error)),
    }
}

/// `error` with `path` before its message.
fn named(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

/// `failed`, which also names the staging file if its removal failed too.
fn discarded(failed: io::Error, removed: io::Result<()>, staging: &Path) -> io::Error {
    let Err(left) = removed else {
        return failed;
    };
    let message = format!("{failed}; {} stays: {left}", staging.display());
    io::Error::new(failed.kind(), message)
}

/// A new file at `path`, which must not exist yet.
fn create(path: &Path) -> io::Result<fs::File> {
    let opened = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path);
    opened.map_err(|error| named(path, &error))
}

/// The list of the unnumbered entry of each word of `cmudict`, with the noted
/// rows of `current` in place of theirs. A word whose spelling the engine
/// cannot list is left out. A sound or a noted row that the engine refuses is
/// an error.
fn convert(
    engine: &Phonemizer,
    symbols: &str,
    cmudict: &str,
    current: &str,
) -> Result<Converted, Box<dyn Error>> {
    let mut rows = generated(symbols, cmudict)?;
    if rows.is_empty() {
        return Err("cmudict.dict: no words".into());
    }
    rows.extend(noted(current)?);
    let unlisted = unlisted(engine, &rows)?;
    let dropped = unlisted.len();
    let kept = rows.iter().filter(|(word, _)| !unlisted.contains(*word));
    let list = text(kept.map(|(_, row)| row.text.as_str()));
    match refusals(engine, &list).first() {
        Some((word, why)) => Err(format!("`{word}`: {}", why.message).into()),
        None => Ok(Converted { list, dropped }),
    }
}

fn text<'r>(rows: impl Iterator<Item = &'r str>) -> String {
    let lines = std::iter::once(HEADER).chain(rows);
    lines.flat_map(|line| [line, "\n"]).collect()
}

/// Each line of `list` that the engine refuses, with its word.
pub(crate) fn refusals<'l>(engine: &Phonemizer, list: &'l str) -> Vec<(&'l str, LexiconError)> {
    let errors = engine.parse_lexicon(list).err().unwrap_or_default();
    let lines: Vec<&str> = list.lines().collect();
    let word = |error: LexiconError| {
        let line = lines.get(error.line.saturating_sub(1));
        let word = line.and_then(|line| line.split('\t').next());
        (word.unwrap_or_default(), error)
    };
    errors.into_iter().map(word).collect()
}

/// The words whose spelling the engine cannot list, found by giving every word
/// a sound that it can say. A noted row among them is an error.
fn unlisted(engine: &Phonemizer, rows: &Rows) -> Result<BTreeSet<String>, String> {
    let probes: Vec<_> = rows.keys().map(|word| format!("{word}\t/ə/")).collect();
    let list = text(probes.iter().map(String::as_str));
    let check = |(word, error): (&str, LexiconError)| match rows.get(word) {
        Some(row) if !row.noted => Ok(word.to_string()),
        _ => Err(format!("`{word}`: {}", error.message)),
    };
    refusals(engine, &list).into_iter().map(check).collect()
}

fn generated(symbols: &str, cmudict: &str) -> Result<Rows, String> {
    let symbols: HashMap<&str, &str> = symbols
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect();
    let mut rows = Rows::new();
    for (at, line) in cmudict.lines().enumerate() {
        let entry = line.split_once(" #").map_or(line, |(entry, _)| entry);
        let mut parts = entry.split_whitespace();
        let Some(word) = parts.next().filter(|word| !word.contains('(')) else {
            continue;
        };
        let ipa = ipa(parts, &symbols);
        let ipa = ipa.map_err(|why| format!("cmudict.dict:{}: {why}", at + 1))?;
        let text = format!("{word}\t/{ipa}/");
        rows.insert(word.to_string(), Row { text, noted: false });
    }
    Ok(rows)
}

fn ipa<'p>(
    phones: impl Iterator<Item = &'p str>,
    symbols: &HashMap<&str, &str>,
) -> Result<String, String> {
    let sound = |phone: &str| {
        let symbol = symbols.get(phone);
        let symbol = symbol.ok_or_else(|| format!("unknown symbol `{phone}`"))?;
        let stress = match phone.chars().last() {
            Some('1') => "ˈ",
            Some('2') => "ˌ",
            _ => "",
        };
        Ok(format!("{stress}{symbol}"))
    };
    phones.map(sound).collect()
}

/// The rows of `current` that have a note.
fn noted(current: &str) -> Result<Rows, String> {
    let mut lines = current.lines();
    if lines.next().is_some_and(|header| header != HEADER) {
        return Err(format!("{LIST}: the converter keeps only three columns"));
    }
    let mut rows = Rows::new();
    for line in lines {
        let mut cells = line.split('\t');
        let (word, note) = (cells.next().unwrap_or_default(), cells.nth(1));
        if note.is_none_or(str::is_empty) {
            continue;
        }
        let text = line.to_string();
        let earlier = rows.insert(word.to_string(), Row { text, noted: true });
        if earlier.is_some() {
            return Err(format!("`{word}`: two noted rows"));
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn converted(cmudict: &str, current: &str) -> Result<Converted, Box<dyn Error>> {
        convert(&edeng_eng::phonemizer()?, SYMBOLS, cmudict, current)
    }

    #[test]
    fn a_sound_that_the_engine_refuses_is_an_error() -> Result<(), Box<dyn Error>> {
        let engine = edeng_eng::phonemizer()?;
        let got = convert(&engine, "K\tk\nIY1\ty\n", "key K IY1\n", "");
        let message = got.map_err(|error| error.to_string());
        assert!(
            matches!(&message, Err(why) if why.starts_with("`key`: ")),
            "{message:?}"
        );
        Ok(())
    }

    #[test]
    fn a_write_that_cannot_finish_keeps_the_old_list() -> Result<(), Box<dyn Error>> {
        let dir = std::env::temp_dir().join(format!("eng-words-{}", std::process::id()));
        fs::create_dir_all(dir.join("words.tsv.new"))?;
        let list = dir.join("words.tsv");
        fs::write(&list, "old")?;
        let written = Current::read(list.clone())?.replace("new");
        let kept = fs::read_to_string(&list)?;
        fs::remove_dir_all(&dir)?;
        assert!(written.is_err());
        assert_eq!(kept, "old");
        Ok(())
    }

    #[test]
    fn a_list_that_changes_during_the_run_is_kept() -> Result<(), Box<dyn Error>> {
        let dir = std::env::temp_dir().join(format!("eng-words-edited-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let list = dir.join("words.tsv");
        fs::write(&list, "old")?;
        let current = Current::read(list.clone())?;
        fs::write(&list, "corrected")?;
        let written = current.replace("new");
        let kept = fs::read_to_string(&list)?;
        let staged = dir.join("words.tsv.new").exists();
        fs::remove_dir_all(&dir)?;
        let why = written.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(why.contains("words.tsv changed"), "{why}");
        assert_eq!((kept.as_str(), staged), ("corrected", false));
        Ok(())
    }

    #[test]
    fn a_list_without_a_file_is_empty_and_can_be_written() -> Result<(), Box<dyn Error>> {
        let dir = std::env::temp_dir().join(format!("eng-words-first-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let list = dir.join("words.tsv");
        let current = Current::read(list.clone())?;
        let written = current.replace("new");
        let made = fs::read_to_string(&list);
        fs::remove_dir_all(&dir)?;
        written?;
        assert_eq!((current.text.as_str(), made?.as_str()), ("", "new"));
        Ok(())
    }

    #[test]
    fn the_staging_file_of_another_run_is_left_alone() -> Result<(), Box<dyn Error>> {
        let dir = std::env::temp_dir().join(format!("eng-words-other-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let (list, staging) = (dir.join("words.tsv"), dir.join("words.tsv.new"));
        fs::write(&list, "old")?;
        fs::write(&staging, "theirs")?;
        let written = Current::read(list.clone())?.replace("new");
        let kept = (fs::read_to_string(&list)?, fs::read_to_string(&staging)?);
        fs::remove_dir_all(&dir)?;
        let why = written.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(why.contains("words.tsv.new"), "{why}");
        assert_eq!(kept, ("old".to_string(), "theirs".to_string()));
        Ok(())
    }

    #[test]
    fn a_staging_file_that_stays_behind_is_reported() {
        let failed = || io::Error::other("disk full");
        let left = io::Error::other("read only");
        let both = discarded(failed(), Err(left), Path::new("words.tsv.new")).to_string();
        for part in ["disk full", "words.tsv.new", "read only"] {
            assert!(both.contains(part), "{both}");
        }
        let alone = discarded(failed(), Ok(()), Path::new("words.tsv.new"));
        assert_eq!(alone.to_string(), "disk full");
    }

    #[test]
    fn a_row_that_repeats_a_homograph_fallback_is_an_error() -> Result<(), Box<dyn Error>> {
        let engine = edeng_eng::phonemizer()?;
        let list = converted("pasty P EY1 S T IY0\n", "")?.list;
        let conditional = "written\tsay\tnote\twhen\npasty\t/pˈæsti/\t\ttype=noun\n";
        assert_eq!(joins(&engine, conditional, &list), Ok(()));
        let fallback = format!("{conditional}pasty\t/pˈeɪsti/\n");
        let got = joins(&engine, &fallback, &list);
        assert!(
            matches!(&got, Err(why) if why.starts_with("`pasty`: ")),
            "{got:?}"
        );
        Ok(())
    }

    #[test]
    fn a_source_with_no_word_is_an_error() {
        let got = converted("", "").map(|got| got.list);
        let message = got.map_err(|error| error.to_string());
        assert_eq!(message, Err("cmudict.dict: no words".to_string()));
    }

    #[test]
    fn two_noted_rows_for_a_word_are_an_error() {
        let current = "written\tsay\tnote\nnew\t/nˈu/\tadded\nnew\t/njˈu/\tadded\n";
        let got = converted("cat K AE1 T\n", current);
        assert!(got.is_err());
    }

    #[test]
    fn a_row_holds_the_first_pronunciation_with_its_stress() -> Result<(), Box<dyn Error>> {
        let cmudict = "abdicate AE1 B D AH0 K EY2 T\n\
                       a AH0\n\
                       a(2) EY1\n\
                       aalto AA1 L T OW2 # name, finnish\n";
        let got = converted(cmudict, "")?;
        let want = "written\tsay\tnote\na\t/ə/\naalto\t/ˈɑltˌoʊ/\nabdicate\t/ˈæbdəkˌeɪt/\n";
        assert_eq!((got.list.as_str(), got.dropped), (want, 0));
        Ok(())
    }

    #[test]
    fn a_word_the_engine_refuses_is_left_out() -> Result<(), Box<dyn Error>> {
        let got = converted("a. EY1\ncats' K AE1 T S\na's EY1 Z\n", "")?;
        let want = "written\tsay\tnote\na's\t/ˈeɪz/\n";
        assert_eq!((got.list.as_str(), got.dropped), (want, 2));
        Ok(())
    }

    #[test]
    fn a_row_with_a_note_survives_a_new_conversion() -> Result<(), Box<dyn Error>> {
        let current = "written\tsay\tnote\ngif\t/dʒˈɪf/\tits author\nnew\t/nˈu/\tadded\n\
                       old\t/ˈoʊld/\n";
        let got = converted("gif G IH1 F\n", current)?;
        let want = "written\tsay\tnote\ngif\t/dʒˈɪf/\tits author\nnew\t/nˈu/\tadded\n";
        assert_eq!(got.list, want);
        Ok(())
    }

    #[test]
    fn an_unknown_cmudict_symbol_is_an_error() {
        let got = converted("cat K QQ1 T\n", "").map(|got| got.list);
        let message = got.map_err(|error| error.to_string());
        assert_eq!(
            message,
            Err("cmudict.dict:1: unknown symbol `QQ1`".to_string())
        );
    }

    #[test]
    fn a_noted_row_the_engine_refuses_is_an_error() {
        let current = "written\tsay\tnote\nnew\t/nˈy/\tadded\n";
        let got = converted("cat K AE1 T\n", current).map(|got| got.list);
        let message = got.map_err(|error| error.to_string());
        assert!(
            matches!(&message, Err(why) if why.starts_with("`new`: ")),
            "{message:?}"
        );
    }

    #[test]
    fn a_list_with_another_header_is_not_overwritten() {
        let got = converted("cat K AE1 T\n", "written\tsay\tnote\twhen\n");
        assert!(got.is_err());
    }
}
