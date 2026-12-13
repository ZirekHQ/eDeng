use std::error::Error;
use std::fs;
use std::io::{self, Write};

use edeng::{Input, Phonemizer, Sentence};

use crate::compare::differences;

const USAGE: &str = "usage: cargo xtask compare-file <corpus.txt> <expected.txt>";
const BETWEEN: &str = " | ";

/// Prints the lines of the corpus that eDeng does not read as the same line of
/// the expected file says, where ` | ` stands between two sentences.
pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [corpus, expected] = args else {
        return Err(USAGE.into());
    };
    let (corpus, expected) = (read(corpus)?, read(expected)?);
    compare(&corpus, &expected, &mut io::stdout().lock())
}

fn read(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))
}

fn ours(engine: &Phonemizer, line: &str) -> String {
    let read = engine.phonemize(&Input::text(line));
    let sentences: Vec<_> = read.sentences.iter().map(Sentence::text).collect();
    sentences.join(BETWEEN)
}

fn compare(corpus: &str, expected: &str, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let engine = edeng_kmr::phonemizer()?;
    let lines: Vec<&str> = corpus.lines().collect();
    let our: Vec<String> = lines.iter().map(|line| ours(&engine, line)).collect();
    let their: Vec<String> = expected.lines().map(str::to_owned).collect();
    Ok(report(out, &lines, &differences(&our, &their))?)
}

fn report(
    out: &mut impl Write,
    lines: &[&str],
    differing: &[(usize, String, String)],
) -> io::Result<()> {
    let (count, total) = (differing.len(), lines.len());
    writeln!(out, "{count} lines differ. The corpus has {total} lines.")?;
    differing
        .iter()
        .try_for_each(|difference| entry(out, lines, difference))
}

fn entry(
    out: &mut impl Write,
    lines: &[&str],
    (number, our, their): &(usize, String, String),
) -> io::Result<()> {
    let index = number.checked_sub(1);
    let text = index.and_then(|i| lines.get(i)).copied();
    let text = text.unwrap_or_default();
    writeln!(out, "line {number}: {text}")?;
    writeln!(out, "  eDeng:    {our}\n  expected: {their}")
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io::{self, ErrorKind};

    use super::*;

    type Outcome = Result<(), Box<dyn Error>>;

    const SAME: &str = "ɛz dɪtʃˈɪm.";

    struct Closed;

    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn printed(corpus: &str, expected: &str) -> Result<String, Box<dyn Error>> {
        let mut out = Vec::new();
        compare(corpus, expected, &mut out)?;
        Ok(String::from_utf8(out)?)
    }

    fn list(args: &[&str]) -> Vec<String> {
        args.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn equal_output_is_not_listed() -> Outcome {
        let got = printed("Ez diçim.\n", &format!("{SAME}\n"))?;
        assert_eq!(got, "0 lines differ. The corpus has 1 lines.\n");
        Ok(())
    }

    #[test]
    fn a_differing_line_is_listed_with_both_readings() -> Outcome {
        let got = printed("Ez diçim.\nEz diçim.\n", &format!("{SAME}\nx\n"))?;
        let entry = format!("line 2: Ez diçim.\n  eDeng:    {SAME}\n  expected: x\n");
        let want = format!("1 lines differ. The corpus has 2 lines.\n{entry}");
        assert_eq!(got, want);
        Ok(())
    }

    #[test]
    fn sentences_of_a_line_are_joined_with_a_bar() -> Outcome {
        let got = printed("Ez diçim. Ez diçim.", &format!("{SAME} | {SAME}"))?;
        assert!(got.starts_with("0 lines differ."), "{got}");
        Ok(())
    }

    #[test]
    fn punctuation_is_compared() -> Outcome {
        let got = printed("Ez diçim.", "ɛz dɪtʃˈɪm")?;
        assert!(got.starts_with("1 lines differ."), "{got}");
        Ok(())
    }

    #[test]
    fn a_line_only_one_file_has_is_a_difference() -> Outcome {
        let longer = printed("Ez diçim.", &format!("{SAME}\n\n"))?;
        assert!(longer.contains("\nline 2: \n"), "{longer}");
        let shorter = printed("Ez diçim.\n\n", SAME)?;
        assert!(shorter.contains("\nline 2: \n"), "{shorter}");
        Ok(())
    }

    #[test]
    fn a_closed_output_is_an_error() -> Outcome {
        let error = compare("Ez diçim.", "", &mut Closed).err();
        let error = error.ok_or("no error")?;
        let kind = error.downcast_ref::<io::Error>().map(io::Error::kind);
        assert_eq!(kind, Some(ErrorKind::BrokenPipe));
        Ok(())
    }

    #[test]
    fn a_missing_argument_or_file_is_an_error() -> Outcome {
        let usage = run(&list(&["one"])).err().ok_or("no usage")?;
        assert!(usage.to_string().contains("compare-file"), "{usage}");
        let missing = run(&list(&["no-such-file", "other"])).err();
        let missing = missing.ok_or("no error")?.to_string();
        assert!(missing.starts_with("no-such-file:"), "{missing}");
        Ok(())
    }
}
