//! Writing a list again without losing the rows that native speakers filled.

use super::rows::{columns, header_fault};
use super::table;

/// A row of a list that a speaker filled, at least in part.
struct Filled<'o> {
    line: usize,
    text: &'o str,
    row: &'o str,
}

/// The list of `picked` with each filled row of the list `old` as it is. A text
/// that several rows of `old` fill keeps them all. An empty `old` has no rows.
///
/// # Errors
///
/// Names the first line of `old` that is not a header or a row of a list, or
/// each filled row whose text is not in `picked`.
pub fn refilled(old: &str, first: &str, picked: &[String]) -> Result<String, String> {
    let filled = filled_rows(old, first)?;
    let lost = filled
        .iter()
        .filter(|old| !picked.iter().any(|new| new == old.text));
    let lost: String = lost
        .map(|old| format!("\nline {}: {}", old.line, old.row))
        .collect();
    if !lost.is_empty() {
        return Err(format!("the new list lacks these filled rows:{lost}"));
    }
    let rows: String = picked.iter().map(|text| rows_of(text, &filled)).collect();
    Ok(table(first, &[]) + &rows)
}

fn filled_rows<'o>(old: &'o str, first: &str) -> Result<Vec<Filled<'o>>, String> {
    if old.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(fault) = header_fault(old, first) {
        return Err(format!("line 1: {fault}"));
    }
    let rows = (1..).zip(old.lines()).skip(1);
    rows.map(|(line, row)| filled(line, row))
        .filter_map(Result::transpose)
        .collect()
}

/// The row, when a column after the first holds anything.
fn filled(line: usize, row: &str) -> Result<Option<Filled<'_>>, String> {
    let [text, rest @ ..] = columns(row).map_err(|fault| format!("line {line}: {fault}"))?;
    let holds_any = rest.iter().any(|cell| !cell.is_empty());
    Ok(holds_any.then_some(Filled { line, text, row }))
}

/// The filled rows of `text`, or else its empty row.
fn rows_of(text: &str, filled: &[Filled<'_>]) -> String {
    let own = filled.iter().filter(|old| old.text == text);
    let rows: String = own.map(|old| format!("{}\n", old.row)).collect();
    if rows.is_empty() {
        format!("{text}\t\t\t\n")
    } else {
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "word\tsounds\treviewer\tdate\n";
    const FILLED: &str = "av\tɑːv\tA. Speaker\t2026-12-27\n";

    fn texts(words: &[&str]) -> Vec<String> {
        words.iter().map(|&word| word.to_owned()).collect()
    }

    fn refill(old: &str, words: &[&str]) -> Result<String, String> {
        refilled(old, "word", &texts(words))
    }

    #[test]
    fn a_list_without_filled_rows_is_written_as_new() {
        let new = table("word", &texts(&["nan", "av"]));
        assert_eq!(refill("", &["nan", "av"]), Ok(new.clone()));
        let old = table("word", &texts(&["şîr", "av"]));
        assert_eq!(refill(&old, &["nan", "av"]), Ok(new));
    }

    #[test]
    fn a_filled_row_stays_at_the_new_place_of_its_text() {
        let old = format!("{HEADER}{FILLED}nan\t\t\t\n");
        let new = format!("{HEADER}nan\t\t\t\n{FILLED}");
        assert_eq!(refill(&old, &["nan", "av"]), Ok(new));
    }

    #[test]
    fn a_row_that_is_filled_in_part_stays() {
        let old = format!("{HEADER}av\tɑːv\t\t\n");
        assert_eq!(refill(&old, &["av"]), Ok(old));
    }

    #[test]
    fn two_filled_rows_of_one_text_both_stay() {
        let old = format!("{HEADER}{FILLED}av\tɑv\tB. Speaker\t2026-12-28\n");
        assert_eq!(refill(&old, &["av"]), Ok(old));
    }

    #[test]
    fn a_filled_row_that_the_new_list_lacks_is_an_error_that_shows_it() {
        let old = format!("{HEADER}{FILLED}nan\t\t\t\n");
        let error = refill(&old, &["nan"]).err().unwrap_or_default();
        assert!(error.contains(FILLED.trim_end()), "{error}");
        assert!(!error.contains("nan"), "{error}");
    }

    #[test]
    fn a_header_with_another_column_is_an_error() {
        let old = "word\tsounds\treviewer\tdate\tnote\nav\t\t\t\t\n";
        assert!(refill(old, &["av"]).is_err());
    }

    #[test]
    fn a_lost_row_is_shown_with_its_line() {
        let error = refusal(&format!("{HEADER}av\t\t\t\nnan\tnɑːn\t\t\n"));
        assert!(error.ends_with("\nline 3: nan\tnɑːn\t\t"), "{error}");
    }

    fn refusal(old: &str) -> String {
        refill(old, &["av"]).err().unwrap_or_default()
    }

    #[test]
    fn a_list_with_another_separator_is_an_error() {
        for separator in [",", ";", "    "] {
            let old = format!("{HEADER}{FILLED}").replace('\t', separator);
            let error = refusal(&old);
            assert!(error.starts_with("line 1: the header"), "{error}");
        }
    }

    #[test]
    fn a_row_with_other_columns_is_an_error_that_names_its_line() {
        let row = FILLED.replace('\t', "    ");
        let error = refusal(&format!("{HEADER}nan\t\t\t\n{row}"));
        assert_eq!(error, "line 3: the row has 1 columns, not 4");
        let error = refusal(&format!("{HEADER}av\t\t\t\tnote\n"));
        assert_eq!(error, "line 2: the row has 5 columns, not 4");
    }
}
