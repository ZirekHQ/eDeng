use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::process::Command;

use edeng::{Input, Phonemizer, Sentence};

const USAGE: &str = "usage: cargo xtask compare-espeak <corpus.txt>";
const PROGRAM: &str = "espeak-ng";
const OPTIONS: &[&str] = &["-v", "ku", "-q", "--ipa", "--"];
const MARKS: &str = ",.?!;:";
const NOTES: &str = "Punctuation marks and extra spaces are left out on both sides. \
    The espeak-ng command line stresses a lone unstressed word, so a one-word line \
    can differ in stress only.";

/// Prints where eDeng and eSpeak NG read the lines of `[corpus]` differently.
pub fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let [path] = args else {
        return Err(USAGE.into());
    };
    let corpus = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let report = compare(&corpus, |line| speak(espeak(PROGRAM, line)))?;
    write!(io::stdout().lock(), "{report}")?;
    Ok(())
}

/// The lines, counted from 1, that are not the same in both lists. A line that
/// one list does not have is paired with an empty string.
pub fn differences(ours: &[String], theirs: &[String]) -> Vec<(usize, String, String)> {
    let pairs = (0..ours.len().max(theirs.len())).map(|i| (i + 1, ours.get(i), theirs.get(i)));
    let unequal = pairs.filter(|(_, our, their)| our != their);
    let owned = |line: Option<&String>| line.cloned().unwrap_or_default();
    unequal
        .map(|(number, our, their)| (number, owned(our), owned(their)))
        .collect()
}

fn plain(ipa: &str) -> String {
    let words = ipa.split(|c: char| c.is_whitespace() || MARKS.contains(c));
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

fn espeak(program: &str, line: &str) -> Command {
    let mut command = Command::new(program);
    command.args(OPTIONS).arg(line);
    command
}

fn speak(mut command: Command) -> Result<String, String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.output();
    let output = output.map_err(|e| format!("`{name}` did not start: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("`{name}` failed: {}: {stderr}", output.status));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn ours(engine: &Phonemizer, line: &str) -> String {
    let read = engine.phonemize(&Input::text(line));
    let sentences: Vec<_> = read.sentences.iter().map(Sentence::text).collect();
    plain(&sentences.join(" "))
}

fn compare(
    corpus: &str,
    theirs: impl Fn(&str) -> Result<String, String>,
) -> Result<String, Box<dyn Error>> {
    let engine = edeng_kmr::phonemizer()?;
    let lines: Vec<&str> = corpus.lines().collect();
    let our: Vec<String> = lines.iter().map(|line| ours(&engine, line)).collect();
    let their = lines.iter().zip(1..).map(|(line, number)| {
        let read = theirs(line).map_err(|e| format!("line {number}: {e}"))?;
        Ok(plain(&read))
    });
    let their: Vec<String> = their.collect::<Result<_, String>>()?;
    Ok(report(&lines, &differences(&our, &their)))
}

/// Markdown, with the differences in a code block so that IPA stays as it is.
fn report(lines: &[&str], differing: &[(usize, String, String)]) -> String {
    let (count, total) = (differing.len(), lines.len());
    let title = format!("eDeng and eSpeak NG (Kurmanji) differ on {count} of {total} lines.");
    let entries: String = differing
        .iter()
        .map(|difference| entry(lines, difference))
        .collect();
    format!("{title}\n\n{NOTES}\n\n```text\n{entries}```\n")
}

fn entry(lines: &[&str], (number, our, their): &(usize, String, String)) -> String {
    let index = number.checked_sub(1);
    let text = index
        .and_then(|i| lines.get(i))
        .copied()
        .unwrap_or_default();
    format!("line {number}: {text}\n  eDeng:     {our}\n  eSpeak NG: {their}\n")
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;

    type Outcome = Result<(), Box<dyn Error>>;

    const CORPUS: &str = include_str!("../../crates/edeng-kmr/tests/compare.txt");

    fn list(lines: &[&str]) -> Vec<String> {
        lines.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn two_lists_differing_on_line_two_give_one_entry() -> Outcome {
        let got = differences(&list(&["a", "b", "c"]), &list(&["a", "x", "c"]));
        assert_eq!(got, [(2, "b".to_owned(), "x".to_owned())]);
        Ok(())
    }

    #[test]
    fn a_line_only_one_list_has_is_a_difference() -> Outcome {
        let longer = differences(&list(&["a"]), &list(&["a", "x", ""]));
        let want = [
            (2, String::new(), "x".to_owned()),
            (3, String::new(), String::new()),
        ];
        assert_eq!(longer, want);
        let ours = differences(&list(&["a"]), &[]);
        assert_eq!(ours, [(1, "a".to_owned(), String::new())]);
        Ok(())
    }

    #[test]
    fn punctuation_and_spacing_are_not_compared() -> Outcome {
        assert_eq!(plain("sɪlˈav,tʊ jˈi?"), "sɪlˈav tʊ jˈi");
        assert_eq!(plain(" hˈat.\n mˈɪn dˈit!\n"), "hˈat mˈɪn dˈit");
        Ok(())
    }

    #[test]
    fn a_line_starting_with_a_dash_is_not_an_option() -> Outcome {
        let command = espeak("espeak-ng", "-5");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["-v", "ku", "-q", "--ipa", "--", "-5"]);
        Ok(())
    }

    #[test]
    fn a_missing_program_is_an_error_that_names_it() -> Outcome {
        let error = speak(Command::new("no-such-program")).err();
        let error = error.ok_or("no error")?;
        assert!(error.contains("no-such-program"), "{error}");
        Ok(())
    }

    #[test]
    fn a_successful_command_gives_its_standard_output() -> Outcome {
        let mut git = Command::new("git");
        git.arg("--version");
        let output = speak(git)?;
        assert!(output.starts_with("git version"), "{output}");
        Ok(())
    }

    #[test]
    fn a_non_zero_exit_is_an_error() -> Outcome {
        let mut git = Command::new("git");
        git.args(["config", "--get", "edeng.no-such-key"]);
        assert!(speak(git).is_err());
        Ok(())
    }

    #[test]
    fn the_report_shows_each_differing_line() -> Outcome {
        let report = compare("Ez diçim\n", |_| Ok("x\n".to_owned()))?;
        assert!(report.contains("differ on 1 of 1 lines"), "{report}");
        assert!(
            report.contains("stresses a lone unstressed word"),
            "{report}"
        );
        let entry = "line 1: Ez diçim\n  eDeng:     ɛz dɪtʃˈɪm\n  eSpeak NG: x\n";
        assert!(report.contains(entry), "{report}");
        Ok(())
    }

    #[test]
    fn equal_output_is_not_listed() -> Outcome {
        let theirs = |_: &str| Ok(" ɛz\n dɪtʃˈɪm\n ɛz\n dɪtʃˈɪm\n".to_owned());
        let report = compare("Ez diçim, ez diçim.\n", theirs)?;
        assert!(report.contains("differ on 0 of 1 lines"), "{report}");
        assert!(!report.contains("line 1"), "{report}");
        Ok(())
    }

    #[test]
    fn a_failure_names_the_corpus_line() -> Outcome {
        let theirs = |line: &str| match line {
            "b" => Err("boom".to_owned()),
            _ => Ok(String::new()),
        };
        let error = compare("a\nb\n", theirs).err().ok_or("no error")?;
        assert_eq!(error.to_string(), "line 2: boom");
        Ok(())
    }

    #[test]
    fn a_missing_corpus_argument_or_file_is_an_error() -> Outcome {
        let usage = run(&[]).err().ok_or("no usage")?;
        assert!(usage.to_string().contains("compare-espeak"), "{usage}");
        let missing = run(&list(&["no-such-file"])).err().ok_or("no error")?;
        assert!(
            missing.to_string().starts_with("no-such-file:"),
            "{missing}"
        );
        Ok(())
    }

    #[test]
    fn edeng_reads_every_line_of_the_committed_corpus() -> Outcome {
        let report = compare(CORPUS, |_| Ok(String::new()))?;
        let lines = CORPUS.lines().count();
        let all = format!("differ on {lines} of {lines} lines");
        assert!(lines > 0 && report.contains(&all), "{report}");
        Ok(())
    }
}
