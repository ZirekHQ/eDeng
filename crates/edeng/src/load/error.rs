use std::error::Error;
use std::fmt;

/// Why a language pack did not load.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    /// Name of the file at fault.
    pub file: String,
    /// Line at fault, counted from 1. It is 1 when the whole file is at fault.
    pub line: usize,
    /// What is wrong.
    pub message: String,
    /// The `match` value of the rule at fault, if one rule is at fault.
    pub rule: Option<String>,
    /// The symbol of the inventory at fault, if one symbol is at fault.
    pub sound: Option<String>,
}

impl LoadError {
    pub(crate) fn new(file: &str, line: usize, message: impl Into<String>) -> Self {
        Self {
            file: file.to_string(),
            line,
            message: message.into(),
            rule: None,
            sound: None,
        }
    }

    pub(crate) fn of_sound(self, symbol: &str) -> Self {
        Self {
            sound: Some(symbol.to_string()),
            ..self
        }
    }

    pub(crate) fn in_rule(self, pattern: &str) -> Self {
        Self {
            rule: Some(pattern.to_string()),
            ..self
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

impl Error for LoadError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SegmentError {
    Unknown(usize),
    Stress(usize),
}

impl fmt::Display for SegmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(at) => write!(f, "unknown symbol at byte {at}"),
            Self::Stress(at) => write!(f, "stress mark without a vowel at byte {at}"),
        }
    }
}
