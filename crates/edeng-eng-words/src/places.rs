//! Finds the file and line of a fault. The build script joins the manifest from
//! the English pack, an empty line and `list/data.toml`, and `words.tsv` from
//! the homograph list and the rows of `list/words.tsv`.

/// A fault of the joined pack as `file:line: message`, with every line of a
/// joined file turned into the line of its source file. `base` is as for
/// [`source`], and `first` counts the lines of the homograph list.
pub(crate) fn located(
    (file, line): (&str, usize),
    message: &str,
    base: &str,
    first: usize,
) -> String {
    let (file, line) = match file {
        "language.toml" => source(line, base),
        "words.tsv" => listed(line, first),
        "volunteers.tsv" => ("list/volunteers.tsv", line),
        other => (other, line),
    };
    format!("{file}:{line}: {}", relisted(message, file, first))
}

/// The file and line of `line` of the joined list, whose first `first` lines
/// are the homograph list.
fn listed(line: usize, first: usize) -> (&'static str, usize) {
    if line > first {
        ("list/words.tsv", line - first + 1)
    } else {
        ("list/homographs.tsv", line)
    }
}

/// `message`, a fault of the source file `own`, with each `on line N` of the
/// joined list as a line of its source file. The text up to the last quoted
/// value stays as it is: a word or a `say` can read like a line.
fn relisted(message: &str, own: &str, first: usize) -> String {
    let after_quotes = message.rfind('`').map_or(0, |at| at + 1);
    let (quoted, plain) = message.split_at(after_quotes);
    let mut parts = plain.split("on line ");
    let head = quoted.to_string() + parts.next().unwrap_or_default();
    parts.fold(head, |done, part| {
        done + "on line " + &renumbered(part, own, first)
    })
}

/// `part`, the text after `on line `, with a line of the joined list as the line
/// of its source file. The file is named unless it is `own`. Text about any
/// other file stays as it is.
fn renumbered(part: &str, own: &str, first: usize) -> String {
    let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = part.strip_suffix(rest).unwrap_or_default();
    let Ok(line) = digits.parse() else {
        return part.to_string();
    };
    let (file, line) = listed(line, first);
    match rest.strip_prefix(" of words.tsv") {
        Some(tail) => format!("{line} of {file}{tail}"),
        None if rest.starts_with(" of ") || own == "list/volunteers.tsv" => part.to_string(),
        None if file == own => format!("{line}{rest}"),
        None => format!("{line} of {file}{rest}"),
    }
}

/// The file and line in that file of `line` of the joined manifest, where
/// `base` is the text of the pack, which ends in a newline.
pub(crate) fn source(line: usize, base: &str) -> (&'static str, usize) {
    let start = base.matches('\n').count() + 2;
    match line.checked_sub(start) {
        Some(past) => ("list/data.toml", past + 1),
        None => ("../edeng-eng/pack/language.toml", line),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use edeng::Phonemizer;

    use super::{located, source};

    #[test]
    fn a_line_of_the_joined_list_is_reported_in_its_own_file() {
        let base = "a = 1\n";
        let at = |line| located(("words.tsv", line), "bad", base, 3);
        assert_eq!(at(3), "list/homographs.tsv:3: bad");
        assert_eq!(at(4), "list/words.tsv:2: bad");
    }

    #[test]
    fn a_volunteer_fault_names_both_source_files() {
        let message = "`a` on line 2 of volunteers.tsv is already on line 5 of words.tsv";
        let found = located(("volunteers.tsv", 2), message, "a = 1\n", 3);
        let want = "list/volunteers.tsv:2: \
            `a` on line 2 of volunteers.tsv is already on line 3 of list/words.tsv";
        assert_eq!(found, want);
    }

    #[test]
    fn a_word_that_is_twice_names_both_lines_of_their_files() {
        let at = |line, first| {
            let message = format!("`a` is already on line {first}");
            located(("words.tsv", line), &message, "a = 1\n", 3)
        };
        let want = "list/words.tsv:4: `a` is already on line 2";
        assert_eq!(at(6, 4), want);
        let want = "list/words.tsv:4: `a` is already on line 3 of list/homographs.tsv";
        assert_eq!(at(6, 3), want);
    }

    #[test]
    fn a_quoted_value_that_reads_like_a_line_keeps_its_number() {
        let at = |message| located(("words.tsv", 5), message, "a = 1\n", 3);
        let message = "bad IPA `/on line 5/`: unknown sound";
        assert_eq!(at(message), format!("list/words.tsv:3: {message}"));
        let want = "list/words.tsv:3: `on line 5` is already on line 2";
        assert_eq!(at("`on line 5` is already on line 4"), want);
    }

    fn place(data: &str) -> Result<(&'static str, usize), Box<dyn Error>> {
        let manifest = format!("{}\n{data}", edeng_eng::MANIFEST);
        let loaded = Phonemizer::from_toml_named("language.toml", &manifest);
        let error = loaded.err().ok_or("the manifest loaded")?;
        Ok(source(error.line, edeng_eng::MANIFEST))
    }

    #[test]
    fn a_fault_in_the_word_list_data_is_reported_there() -> Result<(), Box<dyn Error>> {
        assert_eq!(place("[[data")?, ("list/data.toml", 1));
        assert_eq!(place("\n\n[[data")?, ("list/data.toml", 3));
        Ok(())
    }

    #[test]
    fn a_line_of_the_pack_keeps_its_number() {
        let pack = "../edeng-eng/pack/language.toml";
        assert_eq!(source(1, "a = 1\nb = 2\n"), (pack, 1));
        assert_eq!(source(2, "a = 1\nb = 2\n"), (pack, 2));
        assert_eq!(source(4, "a = 1\nb = 2\n"), ("list/data.toml", 1));
    }
}
