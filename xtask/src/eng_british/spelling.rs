//! The British spellings of American words.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use toml::Spanned;

use super::{allows, cells, credited, key, line, line_of, Rows, END};

const SPELLINGS: &str = include_str!("spellings.toml");
const SPELLINGS_PATH: &str = "xtask/src/eng_british/spellings.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    licence: Spanned<String>,
    source: Spanned<String>,
    spelling: Vec<Spanned<Spelling>>,
}

/// American letters and the British ones. An empty condition holds everywhere.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spelling {
    letters: BTreeMap<String, String>,
    #[serde(default)]
    stems: Vec<String>,
    #[serde(default)]
    rest: Vec<String>,
    #[serde(default)]
    except: Vec<String>,
    examples: Vec<[String; 2]>,
    #[serde(skip)]
    line: usize,
}

/// A place in a word where the American letters stand.
struct Site<'s> {
    stem: &'s str,
    british: &'s str,
    rest: &'s str,
}

pub(super) struct Spellings(Vec<Spelling>);

impl Site<'_> {
    /// What follows the letters, without a possessive ending.
    fn ending(&self) -> &str {
        self.rest.strip_suffix("'s").unwrap_or(self.rest)
    }

    fn respelled(&self) -> String {
        [self.stem, self.british, self.rest].concat()
    }
}

impl Spelling {
    fn checked(self, line: usize) -> Result<Self, String> {
        match self.examples.is_empty() {
            true => Err(format!(
                "{SPELLINGS_PATH}:{line}: the spelling has no example"
            )),
            false => Ok(Self { line, ..self }),
        }
    }

    fn sites<'s>(&'s self, word: &'s str) -> Vec<Site<'s>> {
        let sites = self.letters.iter().flat_map(|(american, british)| {
            let places = word.match_indices(american.as_str());
            places.filter_map(move |(at, american)| {
                Some(Site {
                    stem: word.get(..at)?,
                    british,
                    rest: word.get(at + american.len()..)?,
                })
            })
        });
        sites.filter(|site| self.fits(site)).collect()
    }

    fn fits(&self, site: &Site<'_>) -> bool {
        allows(&self.stems, site.stem) && allows(&self.rest, site.ending())
    }

    fn excepts(&self, word: &str) -> bool {
        let whole = format!("{word}{END}");
        self.except.iter().any(|begins| whole.starts_with(begins))
    }

    fn respelled(&self, word: &str) -> Vec<String> {
        let sites = self.sites(word);
        match !sites.is_empty() && self.excepts(word) {
            true => Vec::new(),
            false => sites.iter().map(Site::respelled).collect(),
        }
    }
}

impl Spellings {
    pub(super) fn new() -> Result<Self, String> {
        Self::read(SPELLINGS)
    }

    /// An error names the line of the spelling.
    fn read(text: &str) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| format!("{SPELLINGS_PATH}: {e}"))?;
        credited(SPELLINGS_PATH, text, &file.licence, &file.source)?;
        let spellings = file.spelling.into_iter().map(|spelling| {
            let line = line_of(text, &spelling);
            spelling.into_inner().checked(line)
        });
        Ok(Self(spellings.collect::<Result<_, _>>()?))
    }

    /// The British spellings of an American `word`, each with the line of the
    /// last entry that changed it. Empty when no entry applies.
    fn british(&self, word: &str) -> Vec<(String, usize)> {
        let mut known = vec![(word.to_string(), 0)];
        for spelling in &self.0 {
            let more = known.iter().flat_map(|(w, _)| spelling.respelled(w));
            let more: Vec<_> = more.map(|made| (made, spelling.line)).collect();
            known.extend(more);
        }
        known.split_off(1)
    }

    /// Gives each British spelling the readings of its American word, in place of
    /// any rows that the spelling had. One spelling with two readings is an error.
    pub(super) fn add(&self, mut rows: Rows) -> Result<Rows, String> {
        let made = self.made(&rows)?;
        let words: BTreeSet<&str> = made.keys().map(|(word, ..)| word.as_str()).collect();
        rows.retain(|(word, ..), _| !words.contains(word.as_str()));
        rows.extend(made);
        Ok(rows)
    }

    fn made(&self, rows: &Rows) -> Result<Rows, String> {
        let mut made = Rows::new();
        for row in rows.values() {
            let (word, say, _, when) = cells(&row.text);
            for (british, at) in self.british(word) {
                let text = line(&british, say, when);
                let old = made.insert(key(&british, when), row.with_text(text.clone()));
                if old.is_some_and(|old| old.text != text) {
                    let error = format!("`{british}` gets two readings");
                    return Err(format!("{SPELLINGS_PATH}:{at}: {error}"));
                }
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests;
