use edeng::{LexiconError, Phonemizer};

use crate::golden::{rows, Row};

const MIN_REVIEWED: usize = 1000;

/// How many reviewed words of a held-out list the engine reads wrong.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accuracy {
    /// Rows with a reviewer.
    pub reviewed: usize,
    /// Reviewed rows that the engine reads differently.
    pub errors: usize,
}

impl Accuracy {
    /// A score of `errors` wrong words among `reviewed` words.
    pub const fn new(reviewed: usize, errors: usize) -> Self {
        Self { reviewed, errors }
    }
}

/// Scores the engine on a held-out list: tab-separated `word`, `sounds`,
/// `reviewer` and `date` under a header line of those names. A list may add a
/// last column, `source`, which no row may leave empty. Only rows with a
/// reviewer count. The full stop at the end of a reading or of `sounds` does
/// not count. A faulty line is an error.
pub fn accuracy(p: &Phonemizer, held_out_tsv: &str) -> Result<Accuracy, LexiconError> {
    let mut reviewed = rows(held_out_tsv)?;
    reviewed.retain(Row::is_reviewed);
    let errors = reviewed.iter().filter(|row| row.differs(p)).count();
    Ok(Accuracy::new(reviewed.len(), errors))
}

/// Whether `head` has at least 1,000 reviewed words and a higher word error
/// rate than `base`.
pub fn dropped(base: &Accuracy, head: &Accuracy) -> bool {
    let head_rate = head.errors as u128 * base.reviewed as u128;
    let base_rate = base.errors as u128 * head.reviewed as u128;
    head.reviewed >= MIN_REVIEWED && head_rate > base_rate
}

#[cfg(test)]
mod tests {
    use super::*;
    use edeng::Pack;
    use std::error::Error;

    const PACK: &str = r#"schema = 1
min_engine = "0.1.0"
language = "toy"
inventory_version = 1
licence = "GPL-3.0-or-later"
source = "test"

[inventory]
vowels = ["a"]
consonants = ["k"]

[classes]
V = ["a"]

[boundary.context]
suffixes = ["a"]
min_vowels = 1
repeat = false

[tokens]
joiners = "-"
comma = ","
colon = ":"
question = "?"
exclamation = "!"
full_stop = "."
ellipsis = ["..."]
dashes = "–"
brackets = "()"
minus = "−"
hyphen_minus = "-"
minus_after = "("
lowercase_continues = true
camel_split = true

[[pass]]
type = "letters"

[[pass.rule]]
match = "k"
sounds = "k"
examples = [["ka", "ka"]]

[[pass.rule]]
match = "a"
sounds = "a"
examples = [["ka", "ka"]]
"#;

    fn engine() -> Result<Phonemizer, Box<dyn Error>> {
        let files = [("language.toml", PACK.as_bytes())];
        Ok(Phonemizer::from_pack(&Pack::new(&files))?)
    }

    fn list(rows: &[(usize, &str)]) -> String {
        let body = rows.iter().map(|(n, row)| format!("{row}\n").repeat(*n));
        format!("word\tsounds\treviewer\tdate\n{}", body.collect::<String>())
    }

    const RIGHT: &str = "ka\tka\tAz\t2026-12-12";
    const WRONG: &str = "ka\tak\tAz\t2026-12-12";

    fn score(right: usize, wrong: usize) -> Result<Accuracy, Box<dyn Error>> {
        let tsv = list(&[(right, RIGHT), (wrong, WRONG)]);
        Ok(accuracy(&engine()?, &tsv)?)
    }

    const SOURCED: &str = "word\tsounds\treviewer\tdate\tsource\n";

    #[test]
    fn a_list_may_name_the_source_of_each_row() -> Result<(), Box<dyn Error>> {
        let tsv = format!("{SOURCED}{RIGHT}\tdictionary\n{WRONG}\tdictionary\n");
        assert_eq!(accuracy(&engine()?, &tsv)?, Accuracy::new(2, 1));
        Ok(())
    }

    #[test]
    fn a_row_of_a_sourced_list_needs_a_source() -> Result<(), Box<dyn Error>> {
        for row in [RIGHT.to_owned(), format!("{RIGHT}\t ")] {
            let tsv = format!("{SOURCED}{row}\n");
            let error = accuracy(&engine()?, &tsv).err();
            assert_eq!(error.map(|e| e.line), Some(2), "{row}");
        }
        Ok(())
    }

    #[test]
    fn a_worse_rate_below_the_minimum_passes() -> Result<(), Box<dyn Error>> {
        let (base, head) = (score(999, 0)?, score(998, 1)?);
        assert_eq!((head.reviewed, head.errors), (999, 1));
        assert!(!dropped(&base, &head));
        Ok(())
    }

    #[test]
    fn a_worse_rate_at_the_minimum_is_a_drop() -> Result<(), Box<dyn Error>> {
        let (base, head) = (score(1000, 0)?, score(999, 1)?);
        assert_eq!((head.reviewed, head.errors), (1000, 1));
        assert!(dropped(&base, &head));
        Ok(())
    }

    #[test]
    fn an_equal_or_better_rate_is_not_a_drop() -> Result<(), Box<dyn Error>> {
        let (base, head) = (score(999, 1)?, score(999, 1)?);
        assert_eq!((head.reviewed, head.errors), (1000, 1));
        assert!(!dropped(&base, &head));
        assert!(!dropped(&base, &score(1000, 0)?));
        Ok(())
    }

    #[test]
    fn rates_are_compared_and_not_error_counts() -> Result<(), Box<dyn Error>> {
        let (base, head) = (Accuracy::new(1000, 2), Accuracy::new(2000, 3));
        assert!(!dropped(&base, &head));
        let (base, head) = (Accuracy::new(2000, 2), Accuracy::new(1000, 2));
        assert!(dropped(&base, &head));
        Ok(())
    }

    #[test]
    fn rows_without_a_reviewer_are_not_counted() -> Result<(), Box<dyn Error>> {
        let tsv = list(&[(1, RIGHT), (1, "ka\tak\t\t"), (1, "ka\t\t   \t")]);
        assert_eq!(accuracy(&engine()?, &tsv)?, Accuracy::new(1, 0));
        Ok(())
    }

    #[test]
    fn the_final_full_stop_does_not_count() -> Result<(), Box<dyn Error>> {
        let tsv = list(&[(1, "ka\tka.\tAz\t"), (1, "ka\t ka \tAz\t")]);
        assert_eq!(accuracy(&engine()?, &tsv)?, Accuracy::new(2, 0));
        Ok(())
    }

    #[test]
    fn a_header_alone_scores_nothing() -> Result<(), Box<dyn Error>> {
        assert_eq!(accuracy(&engine()?, &list(&[]))?, Accuracy::new(0, 0));
        Ok(())
    }

    fn faulty_line(tsv: &str) -> Result<Option<usize>, Box<dyn Error>> {
        Ok(accuracy(&engine()?, tsv).err().map(|e| e.line))
    }

    const BAD_ROWS: [&str; 5] = [
        "ka\tka\tAz",
        "ka\tka\tAz\td\tx",
        "",
        "\tka\tAz\t",
        "ka\t \tAz\t",
    ];

    #[test]
    fn a_malformed_row_names_the_line() -> Result<(), Box<dyn Error>> {
        for row in BAD_ROWS {
            let tsv = list(&[(1, RIGHT), (1, row)]);
            assert_eq!(faulty_line(&tsv)?, Some(3), "{row:?}");
        }
        Ok(())
    }

    #[test]
    fn a_missing_header_names_the_first_line() -> Result<(), Box<dyn Error>> {
        for tsv in ["", "word\tsounds\n", "ka\tka\tAz\t\n"] {
            assert_eq!(faulty_line(tsv)?, Some(1), "{tsv:?}");
        }
        Ok(())
    }
}
