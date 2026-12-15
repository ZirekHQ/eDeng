//! Conditions of a reading in a word list.

use crate::fold::{fold, FoldTable};

pub(crate) const MAX_WHEN_CHARS: usize = 128;
const MAX_NEIGHBOR_CHARS: usize = 64;
const MAX_TYPE_CHARS: usize = 16;

/// What a reading needs of the words around its token. Every `prev` and `next`
/// that is set must match. A set `kind` never matches yet.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct When {
    /// The folded written word before the token, in its clause.
    pub(crate) prev: Option<String>,
    /// The folded written word after the token, in its clause.
    pub(crate) next: Option<String>,
    /// A word type. No tagger supplies types yet, so it never holds.
    pub(crate) kind: Option<String>,
}

/// The folded written words that stand next to a token in its clause.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Around<'a> {
    pub(crate) prev: Option<&'a str>,
    pub(crate) next: Option<&'a str>,
}

impl When {
    pub(crate) fn always(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn holds(&self, around: &Around<'_>) -> bool {
        let neighbor = |wanted: &Option<String>, found: Option<&str>| {
            wanted.as_deref().is_none_or(|wanted| found == Some(wanted))
        };
        self.kind.is_none()
            && neighbor(&self.prev, around.prev)
            && neighbor(&self.next, around.next)
    }

    /// The reason a term is malformed or the condition is too long, or `None`
    /// when the condition is valid.
    pub(crate) fn fault(&self, table: &FoldTable) -> Option<String> {
        let neighbors = [("prev", &self.prev), ("next", &self.next)];
        let bad = neighbors.into_iter().find_map(|(name, value)| {
            let word = value.as_deref()?;
            neighbor_fault(word, table).map(|why| format!("`{name}` {why}"))
        });
        let bad = bad.or_else(|| self.kind.as_deref().and_then(type_fault));
        bad.or_else(|| self.too_long())
    }

    fn too_long(&self) -> Option<String> {
        let terms = [
            ("prev", &self.prev),
            ("next", &self.next),
            ("type", &self.kind),
        ];
        let chars: usize = terms
            .iter()
            .filter_map(|(name, value)| Some(name.len() + 1 + value.as_deref()?.chars().count()))
            .sum();
        let joins = terms
            .iter()
            .filter(|(_, value)| value.is_some())
            .count()
            .saturating_sub(1);
        (chars + joins > MAX_WHEN_CHARS)
            .then(|| format!("the condition is longer than {MAX_WHEN_CHARS} characters"))
    }

    /// Reads the `when` column. `word` folds and checks one written word.
    pub(crate) fn parse(
        column: &str,
        word: impl Fn(&str) -> Result<String, String>,
    ) -> Result<Self, String> {
        let mut when = Self::default();
        let terms = column.split(',').filter(|_| !column.trim().is_empty());
        for term in terms {
            let (name, value) = term
                .trim()
                .split_once('=')
                .ok_or_else(|| format!("`{}` is not `name=value`", term.trim()))?;
            when.set(name.trim(), value.trim(), &word)?;
        }
        Ok(when)
    }

    fn set(
        &mut self,
        name: &str,
        value: &str,
        word: &impl Fn(&str) -> Result<String, String>,
    ) -> Result<(), String> {
        let (slot, value) = match name {
            "prev" => (&mut self.prev, word(value)?),
            "next" => (&mut self.next, word(value)?),
            "type" => (&mut self.kind, value.to_string()),
            _ => return Err(format!("`{name}` is not `prev`, `next` or `type`")),
        };
        if slot.replace(value).is_some() {
            return Err(format!("`{name}` is given twice"));
        }
        Ok(())
    }
}

fn neighbor_fault(word: &str, table: &FoldTable) -> Option<&'static str> {
    if word.is_empty() || word.chars().nth(MAX_NEIGHBOR_CHARS).is_some() {
        Some("is empty or longer than 64 characters")
    } else if word.chars().any(char::is_whitespace) || fold(word, table) != word {
        Some("is not a folded word")
    } else {
        None
    }
}

fn type_fault(kind: &str) -> Option<String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let sized = !kind.is_empty() && kind.chars().count() <= MAX_TYPE_CHARS;
    (!(sized && kind.chars().all(plain)))
        .then(|| format!("`type` is 1 to {MAX_TYPE_CHARS} of a to z, 0 to 9 and `_`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(text: &str) -> Result<String, String> {
        Ok(text.to_string())
    }

    #[test]
    fn an_empty_column_always_holds() {
        let when = When::parse("", same);
        assert_eq!(when.map(|w| w.always()), Ok(true));
    }

    #[test]
    fn terms_all_have_to_hold() {
        let when = When::parse("prev=the, next=of", same).unwrap_or_default();
        let around = |prev, next| Around { prev, next };
        assert!(when.holds(&around(Some("the"), Some("of"))));
        assert!(!when.holds(&around(Some("the"), None)));
        assert!(!when.holds(&around(Some("a"), Some("of"))));
    }

    #[test]
    fn a_type_never_holds_without_a_tagger() {
        let when = When::parse("type=noun", same).unwrap_or_default();
        assert!(!when.holds(&Around::default()));
    }

    #[test]
    fn a_bad_term_is_named() {
        let cases = [
            ("prev", "`prev` is not `name=value`"),
            ("far=a", "`far` is not `prev`, `next` or `type`"),
            ("prev=a,prev=b", "`prev` is given twice"),
        ];
        for (column, message) in cases {
            assert_eq!(When::parse(column, same), Err(message.to_string()));
        }
    }

    #[test]
    fn a_type_has_a_plain_name() {
        let kind = |text: &str| When {
            kind: Some(text.into()),
            ..When::default()
        };
        let table = FoldTable::default();
        assert_eq!(kind("noun").fault(&table), None);
        assert!(kind("").fault(&table).is_some());
        assert!(kind("Noun").fault(&table).is_some());
        assert!(kind(&"a".repeat(17)).fault(&table).is_some());
    }
}
