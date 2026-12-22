use std::collections::BTreeMap;

use crate::load::format;
use crate::Sentence;

/// The written form of each inventory symbol.
type Forms = BTreeMap<String, String>;

/// The notations of a pack, by name.
#[derive(Debug, Default)]
pub(crate) struct Notations(BTreeMap<String, Forms>);

impl Notations {
    pub(crate) fn new(sections: &format::Notations) -> Self {
        let forms = |section: &format::Words| {
            let forms = section.iter();
            let forms = forms.map(|(symbol, form)| (symbol.clone(), form.get_ref().clone()));
            forms.collect()
        };
        let sections = sections.iter();
        let named = sections.map(|(name, section)| (name.clone(), forms(section.get_ref())));
        Self(named.collect())
    }

    pub(crate) fn get(&self, name: &str) -> Option<Notation<'_>> {
        self.0.get(name).map(|forms| Notation { forms })
    }
}

/// Another way to write the sounds of a language, for people to read. Voices
/// take the symbols of the inventory. A notation never changes those.
#[derive(Debug, Clone, Copy)]
pub struct Notation<'a> {
    forms: &'a Forms,
}

impl Notation<'_> {
    /// [`Sentence::text`] in the symbols of this notation. A symbol that is not
    /// in the inventory of the pack is written unchanged.
    pub fn text(&self, sentence: &Sentence) -> String {
        sentence.text_as(|symbol| self.forms.get(symbol).map_or(symbol, String::as_str))
    }
}
