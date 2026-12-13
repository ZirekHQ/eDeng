use edeng::{Input, LexiconError, Phonemizer, Sentence};

const HEADER: &str = "word\tsounds\treviewer\tdate";

/// One word of a golden list and the sounds a reader expects.
pub(crate) struct Row<'a> {
    word: &'a str,
    sounds: &'a str,
    reviewer: &'a str,
}

impl Row<'_> {
    pub(crate) fn is_reviewed(&self) -> bool {
        !self.reviewer.is_empty()
    }

    /// Compares without the full stop that ends every reading.
    pub(crate) fn differs(&self, engine: &Phonemizer) -> bool {
        let out = engine.phonemize(&Input::text(self.word));
        let texts: Vec<String> = out.sentences.iter().map(Sentence::text).collect();
        without_stop(&texts.join(" ")) != without_stop(self.sounds)
    }
}

fn without_stop(sounds: &str) -> &str {
    sounds.strip_suffix('.').unwrap_or(sounds)
}

/// The rows under the header line.
pub(crate) fn rows(tsv: &str) -> Result<Vec<Row<'_>>, LexiconError> {
    let mut lines = tsv.lines();
    if lines.next() != Some(HEADER) {
        let message = "expected the header `word sounds reviewer date`, tab-separated";
        return Err(LexiconError::new(1, message));
    }
    let numbered = (2..).zip(lines);
    numbered
        .map(|(number, line)| row(line).map_err(|message| LexiconError::new(number, message)))
        .collect()
}

fn row(line: &str) -> Result<Row<'_>, &'static str> {
    let cells: Vec<&str> = line.split('\t').map(str::trim).collect();
    let [word, sounds, reviewer, _date] = cells[..] else {
        return Err("expected 4 tab-separated columns");
    };
    let row = Row {
        word,
        sounds,
        reviewer,
    };
    checked(row)
}

fn checked(row: Row<'_>) -> Result<Row<'_>, &'static str> {
    if row.word.is_empty() {
        return Err("the word is empty");
    }
    if row.is_reviewed() && row.sounds.is_empty() {
        return Err("a reviewed row has no sounds");
    }
    Ok(row)
}
