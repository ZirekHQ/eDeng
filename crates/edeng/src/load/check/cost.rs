//! What the context of a rule costs to read.

use std::collections::HashSet;

use toml::Spanned;

use crate::fold::lower;
use crate::load::format::{Item, Rule};

/// The cost of both sides of `rule`, each walked in matching order, and 1
/// for a rule without context.
pub(super) fn context(rule: &Rule) -> usize {
    (side(rule.left.iter().rev()) + side(&rule.right)).max(1)
}

/// An item costs one for each alternative and each place it can start at.
fn side<'a>(items: impl IntoIterator<Item = &'a Spanned<Item>>) -> usize {
    let start = (0, Places { count: 1, span: 0 });
    let (cost, _) = items.into_iter().fold(start, |(cost, places), item| {
        let lengths = lengths(item.get_ref());
        (cost + lengths.len() * places.count, places.after(&lengths))
    });
    cost
}

/// At most `count` places to start at, at most `span` characters apart.
#[derive(Clone, Copy)]
struct Places {
    count: usize,
    span: usize,
}

impl Places {
    fn after(self, lengths: &[usize]) -> Self {
        let distinct: HashSet<&usize> = lengths.iter().collect();
        let shortest = lengths.iter().min().copied().unwrap_or_default();
        let longest = lengths.iter().max().copied().unwrap_or_default();
        let span = self.span + longest - shortest;
        let count = (self.count * distinct.len()).min(span + 1);
        Self { count, span }
    }
}

/// How many characters each alternative reads.
fn lengths(item: &Item) -> Vec<usize> {
    match item {
        Item::One(text) => vec![length(text)],
        Item::Any(any) => any.iter().map(|text| length(text.get_ref())).collect(),
    }
}

fn length(text: &str) -> usize {
    if matches!(text, "^" | "$") {
        0
    } else if text.strip_prefix('!').unwrap_or(text).starts_with('@') {
        1
    } else {
        lower(text).chars().count()
    }
}
