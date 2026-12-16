//! Conditions of a reading in a word list.

use std::iter;

use crate::fold::{fold, FoldTable};

pub(crate) const MAX_WHEN_CHARS: usize = 128;
const MAX_NEIGHBOR_CHARS: usize = 64;
const MAX_TYPE_CHARS: usize = 16;

/// What a reading needs of the words around its token. Every `prev` and `next`
/// that is set must match. A set `kind` must equal the type of the token.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct When {
    /// The folded written word before the token, in its clause.
    pub(crate) prev: Option<String>,
    /// The folded written word after the token, in its clause.
    pub(crate) next: Option<String>,
    /// The type a [`Model`](crate::Model) gives the token.
    pub(crate) kind: Option<String>,
}

/// What a condition can ask about a token: the spoken written words next to it
/// in its clause, not yet folded, and its type. A list folds the words with its
/// own table.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Around<'a> {
    pub(crate) prev: Option<&'a str>,
    pub(crate) next: Option<&'a str>,
    pub(crate) kind: Option<&'a str>,
}

/// [`Around`] with each word folded.
#[derive(Debug, Clone, Default)]
pub(crate) struct Folded {
    prev: Option<String>,
    next: Option<String>,
    kind: Option<String>,
}

impl Folded {
    pub(crate) fn around(&self) -> Around<'_> {
        Around {
            prev: self.prev.as_deref(),
            next: self.next.as_deref(),
            kind: self.kind.as_deref(),
        }
    }
}

/// The terms of a condition, borrowed. They sort as a [`When`] does, which is
/// the order of the readings of one key in a compiled list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Terms<'a> {
    pub(crate) prev: Option<&'a str>,
    pub(crate) next: Option<&'a str>,
    pub(crate) kind: Option<&'a str>,
}

impl Terms<'_> {
    pub(crate) fn to_when(self) -> When {
        let owned = |term: Option<&str>| term.map(str::to_string);
        When {
            prev: owned(self.prev),
            next: owned(self.next),
            kind: owned(self.kind),
        }
    }
}

impl<'a> Around<'a> {
    pub(crate) fn folded(self, table: &FoldTable) -> Folded {
        let folding = |word: &str| fold(word, table);
        Folded {
            prev: self.prev.map(folding),
            next: self.next.map(folding),
            kind: self.kind.map(str::to_string),
        }
    }

    /// Every condition that holds here: every combination of `prev`, `next` and
    /// `kind`, each absent or set to its known value. A word has at most one
    /// reading for each, so these bound the readings a lookup has to consider.
    pub(crate) fn conditions(self) -> impl Iterator<Item = Terms<'a>> {
        fn or_not(term: Option<&str>) -> impl Iterator<Item = Option<&str>> {
            iter::once(None).chain(term.map(Some))
        }
        or_not(self.prev).flat_map(move |prev| {
            or_not(self.next)
                .flat_map(move |next| or_not(self.kind).map(move |kind| Terms { prev, next, kind }))
        })
    }
}

impl When {
    pub(crate) fn always(&self) -> bool {
        *self == Self::default()
    }

    /// The reason a term is malformed or the condition is too long, or `None`
    /// when the condition is valid.
    pub(crate) fn fault(&self) -> Option<String> {
        let neighbors = [("prev", &self.prev), ("next", &self.next)];
        let bad = neighbors.into_iter().find_map(|(name, value)| {
            let word = value.as_deref()?;
            neighbor_fault(word).map(|why| format!("`{name}` {why}"))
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

fn neighbor_fault(word: &str) -> Option<&'static str> {
    if word.is_empty() || word.chars().nth(MAX_NEIGHBOR_CHARS).is_some() {
        Some("is empty or longer than 64 characters")
    } else if word.chars().any(char::is_whitespace) {
        Some("is not one word")
    } else {
        None
    }
}

/// Whether a rule can name `kind` as a word type.
#[doc(hidden)]
#[must_use]
pub fn is_word_type(kind: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    let sized = !kind.is_empty() && kind.chars().count() <= MAX_TYPE_CHARS;
    sized && kind.chars().all(plain)
}

fn type_fault(kind: &str) -> Option<String> {
    (!is_word_type(kind))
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

    fn terms(when: &When) -> Terms<'_> {
        Terms {
            prev: when.prev.as_deref(),
            next: when.next.as_deref(),
            kind: when.kind.as_deref(),
        }
    }

    fn holds(when: &When, around: Around<'_>) -> bool {
        around.conditions().any(|found| found == terms(when))
    }

    #[test]
    fn terms_all_have_to_hold() {
        let when = When::parse("prev=the, next=of", same).unwrap_or_default();
        let around = |prev, next| Around {
            prev,
            next,
            kind: None,
        };
        assert!(holds(&when, around(Some("the"), Some("of"))));
        assert!(!holds(&when, around(Some("the"), None)));
        assert!(!holds(&when, around(Some("a"), Some("of"))));
    }

    #[test]
    fn a_type_never_holds_without_a_tagger() {
        let when = When::parse("type=noun", same).unwrap_or_default();
        assert!(!holds(&when, Around::default()));
    }

    #[test]
    fn no_neighbor_leaves_only_the_condition_that_always_holds() {
        let found: Vec<_> = Around::default().conditions().collect();
        assert_eq!(found, vec![Terms::default()]);
    }

    #[test]
    fn two_neighbors_leave_four_conditions() {
        let around = Around {
            prev: Some("a"),
            next: Some("e"),
            kind: None,
        };
        assert_eq!(around.conditions().count(), 4);
    }

    #[test]
    fn terms_sort_as_a_condition_does() {
        let columns = ["prev=b", "next=a", "prev=a,next=a", "type=n", ""];
        let parsed: Result<Vec<_>, _> = columns
            .map(|column| When::parse(column, same))
            .into_iter()
            .collect();
        let mut whens = parsed.unwrap_or_default();
        assert_eq!(whens.len(), columns.len());
        whens.sort_by(|a, b| terms(a).cmp(&terms(b)));
        let mut again = whens.clone();
        again.sort();
        assert_eq!(whens, again);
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
        assert_eq!(kind("noun").fault(), None);
        assert!(kind("").fault().is_some());
        assert!(kind("Noun").fault().is_some());
        assert!(kind(&"a".repeat(17)).fault().is_some());
    }
}
