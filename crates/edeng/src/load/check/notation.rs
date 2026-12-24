//! Checks of the `[notation.<name>]` sections.

use toml::Spanned;

use super::super::format::{Manifest, Words};
use super::super::{in_file_order, MAX_SYMBOL_BYTES};
use super::Checker;
use crate::LoadError;

/// The stress marks, and the marks that end a clause in the text form.
const RESERVED: [char; 6] = ['ˈ', 'ˌ', ',', '.', '?', '!'];

impl Checker<'_, '_> {
    pub(super) fn notations(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let symbols = in_file_order(&manifest.inventory);
        let mut notations: Vec<_> = manifest.notations.iter().collect();
        notations.sort_by_key(|(_, notation)| notation.span().start);
        notations.into_iter().try_for_each(|(name, notation)| {
            if name.trim().is_empty() {
                return Err(self.source.reject(notation, "a notation has an empty name"));
            }
            self.written_forms(name, notation.get_ref())?;
            self.complete(name, notation, &symbols)
        })
    }

    fn written_forms(&self, name: &str, forms: &Words) -> Result<(), LoadError> {
        let mut forms: Vec<_> = forms.iter().collect();
        forms.sort_by_key(|(_, form)| form.span().start);
        let mut forms = forms.into_iter();
        forms.try_for_each(|(symbol, form)| self.written_form(name, symbol, form))
    }

    fn written_form(
        &self,
        name: &str,
        symbol: &str,
        form: &Spanned<String>,
    ) -> Result<(), LoadError> {
        let fault = self.entry_fault(name, symbol, form.get_ref());
        fault.map_or(Ok(()), |message| Err(self.source.reject(form, message)))
    }

    fn entry_fault(&self, name: &str, symbol: &str, form: &str) -> Option<String> {
        if !self.sounds.has(symbol) {
            return Some(format!(
                "notation `{name}` has an entry for `{symbol}`, which is not in the inventory"
            ));
        }
        let fault = form_fault(form)?;
        Some(format!("bad form `{form}` in notation `{name}`: {fault}"))
    }

    fn complete(
        &self,
        name: &str,
        notation: &Spanned<Words>,
        symbols: &[&Spanned<String>],
    ) -> Result<(), LoadError> {
        let mut symbols = symbols.iter().map(|symbol| symbol.get_ref());
        let missing = symbols.find(|symbol| !notation.get_ref().contains_key(*symbol));
        missing.map_or(Ok(()), |symbol| {
            let message = format!("notation `{name}` has no entry for the symbol `{symbol}`");
            Err(self.source.reject(notation, message))
        })
    }
}

fn form_fault(form: &str) -> Option<String> {
    if form.is_empty() {
        return Some("it is empty".to_string());
    }
    if form.len() > MAX_SYMBOL_BYTES {
        return Some(format!("longer than {MAX_SYMBOL_BYTES} bytes"));
    }
    form.contains(|c: char| c.is_whitespace() || RESERVED.contains(&c))
        .then(|| "it has a space, a stress mark or a clause mark".to_string())
}
