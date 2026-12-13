use std::error::Error;
use std::fmt;
use std::io::{self, Write};

use edeng::{LoadError, TraceStep};

#[derive(Debug)]
pub(crate) enum TraceError {
    Usage,
    Language(String),
    Load(LoadError),
}

impl fmt::Display for TraceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage => f.write_str("usage: cargo xtask trace <language> <word>"),
            Self::Language(name) => write!(f, "no language `{name}`; known: kmr"),
            Self::Load(error) => error.fmt(f),
        }
    }
}

impl Error for TraceError {}

/// One line for each rule that reads the word of `[language, word]`.
pub(crate) fn lines(args: &[String]) -> Result<Vec<String>, TraceError> {
    let [language, word] = args else {
        return Err(TraceError::Usage);
    };
    if word.is_empty() {
        return Err(TraceError::Usage);
    }
    if language != "kmr" {
        return Err(TraceError::Language(language.clone()));
    }
    let engine = edeng_kmr::phonemizer().map_err(TraceError::Load)?;
    Ok(engine.trace(word).iter().map(line).collect())
}

fn line(step: &TraceStep) -> String {
    let TraceStep {
        pass,
        file,
        line,
        input,
        output,
        ..
    } = step;
    format!("{pass} {file}:{line} {input} -> {output}")
}

pub(crate) fn print(args: &[String]) -> Result<(), Box<dyn Error>> {
    let mut out = io::stdout().lock();
    lines(args)?
        .iter()
        .try_for_each(|line| writeln!(out, "{line}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::*;

    fn run(args: &[&str]) -> Result<Vec<String>, TraceError> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        lines(&args)
    }

    #[test]
    fn one_line_names_pass_place_and_change() -> Result<(), Box<dyn Error>> {
        let first = run(&["kmr", "gîha"])?.into_iter().next();
        let first = first.ok_or("no step")?;
        assert!(first.starts_with("letters language.toml:"), "{first}");
        assert!(first.ends_with(" g -> ɟ"), "{first}");
        Ok(())
    }

    #[test]
    fn a_wrong_language_or_a_missing_word_is_an_error() {
        let message = |args: &[&str]| run(args).map_err(|e| e.to_string());
        let unknown = Err("no language `xx`; known: kmr".to_string());
        assert_eq!(message(&["xx", "a"]), unknown);
        let usage = Err("usage: cargo xtask trace <language> <word>".to_string());
        assert_eq!(message(&["kmr"]), usage);
        assert_eq!(message(&["kmr", ""]), usage);
        assert_eq!(message(&["kmr", "a", "b"]), usage);
    }
}
