use toml::Spanned;

use super::Checker;
use crate::boundary::VOWEL_CLASS;
use crate::load::format::{BoundaryName, Manifest, Pass};
use crate::LoadError;

impl Checker<'_, '_> {
    /// A letters pass takes none of the keys of a stress pass.
    pub(super) fn letters_keys(&self, pass: &Pass) -> Result<(), LoadError> {
        let lists = [&pass.unstressed, &pass.unless_final, &pass.initial];
        let at = [
            pass.strategy.as_ref().map(|v| v.span().start),
            pass.boundary.as_ref().map(|v| v.span().start),
            pass.plural.as_ref().map(|v| v.span().start),
            lists.into_iter().flatten().map(|v| v.span().start).next(),
            pass.examples.first().map(|v| v.span().start),
        ];
        at.into_iter().flatten().next().map_or(Ok(()), |at| {
            Err(self.source.error(at, "this key is for a stress pass only"))
        })
    }

    pub(super) fn stress(&self, manifest: &Manifest, pass: &Pass) -> Result<(), LoadError> {
        if let Some(rule) = pass.rules.first() {
            return Err(self.source.reject(rule, "a stress pass has no rules"));
        }
        if pass.strategy.is_none() {
            return Err(self
                .source
                .reject(&pass.kind, "a stress pass needs `strategy`"));
        }
        self.stress_boundary(manifest, pass)?;
        self.stress_words(pass)?;
        self.stress_examples(pass)
    }

    fn stress_boundary(&self, manifest: &Manifest, pass: &Pass) -> Result<(), LoadError> {
        let Some(name) = &pass.boundary else {
            let message = "a stress pass needs `boundary`";
            return Err(self.source.reject(&pass.kind, message));
        };
        let (found, section) = section(manifest, name.get_ref());
        if !found {
            let message = format!("`boundary` needs [boundary.{section}]");
            return Err(self.source.reject(name, message));
        }
        self.stem_vowels(name)
    }

    fn stem_vowels(&self, name: &Spanned<BoundaryName>) -> Result<(), LoadError> {
        if self.has_class(VOWEL_CLASS) {
            return Ok(());
        }
        let message = format!("the `boundary` of a stress pass needs the class `{VOWEL_CLASS}`");
        Err(self.source.reject(name, message))
    }

    fn stress_words(&self, pass: &Pass) -> Result<(), LoadError> {
        if let Some(plural) = &pass.plural {
            self.filled(plural, "plural")?;
        }
        let lists = [
            ("unstressed", &pass.unstressed),
            ("unless_final", &pass.unless_final),
            ("initial", &pass.initial),
        ];
        lists.into_iter().try_for_each(|(key, list)| {
            let mut words = list.iter().flat_map(|list| list.get_ref());
            words.try_for_each(|word| self.filled(word, key))
        })
    }

    fn stress_examples(&self, pass: &Pass) -> Result<(), LoadError> {
        if pass.examples.is_empty() {
            let message = "a stress pass has no examples";
            return Err(self.source.reject(&pass.kind, message));
        }
        pass.examples.iter().try_for_each(|example| {
            self.filled(&example.get_ref().word, "word")?;
            self.filled(&example.get_ref().out, "out")?;
            self.ipa(&example.get_ref().out)
        })
    }
}

/// Whether the manifest has the boundary section of `name`, and its name.
fn section(manifest: &Manifest, name: &BoundaryName) -> (bool, &'static str) {
    let boundaries = manifest.boundary.as_ref();
    match name {
        BoundaryName::Context => (boundaries.is_some_and(|b| b.context.is_some()), "context"),
        BoundaryName::Stress => (boundaries.is_some_and(|b| b.stress.is_some()), "stress"),
    }
}
