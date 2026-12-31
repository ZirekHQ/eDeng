use toml::Spanned;

use super::Checker;
use crate::boundary::VOWEL_CLASS;
use crate::load::format::{BoundaryName, List, Manifest, Pass, Strategy};
use crate::LoadError;

impl Checker<'_, '_> {
    /// A letters pass takes none of the keys of a stress pass.
    pub(super) fn letters_keys(&self, pass: &Pass) -> Result<(), LoadError> {
        let lists = [
            &pass.unstressed,
            &pass.unless_final,
            &pass.initial,
            &pass.reduced,
            &pass.long,
        ];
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
        let Some(strategy) = &pass.strategy else {
            return Err(self
                .source
                .reject(&pass.kind, "a stress pass needs `strategy`"));
        };
        match strategy.get_ref() {
            Strategy::SuffixFinal => self.suffix_final(manifest, pass)?,
            Strategy::FirstFull => self.first_full(manifest, pass)?,
            Strategy::SyllableWeight => self.syllable_weight(manifest, pass)?,
        }
        self.stress_examples(pass)
    }

    fn suffix_final(&self, manifest: &Manifest, pass: &Pass) -> Result<(), LoadError> {
        self.absent(&pass.reduced, "`suffix-final` takes no `reduced`")?;
        self.absent(&pass.long, "`suffix-final` takes no `long`")?;
        self.stress_boundary(manifest, pass)?;
        self.stress_words(pass)
    }

    fn first_full(&self, manifest: &Manifest, pass: &Pass) -> Result<(), LoadError> {
        if let Some(at) = suffix_final_key(pass) {
            let message = "`first-full` takes no `boundary`, `plural` or word list";
            return Err(self.source.error(at, message));
        }
        self.absent(&pass.long, "`first-full` takes no `long`")?;
        self.vowel_list(manifest, pass, &pass.reduced, "reduced")
    }

    fn syllable_weight(&self, manifest: &Manifest, pass: &Pass) -> Result<(), LoadError> {
        if let Some(at) = suffix_final_key(pass) {
            let message = "`syllable-weight` takes no `boundary`, `plural` or word list";
            return Err(self.source.error(at, message));
        }
        self.absent(&pass.reduced, "`syllable-weight` takes no `reduced`")?;
        self.vowel_list(manifest, pass, &pass.long, "long")
    }

    fn absent<T>(&self, key: &Option<Spanned<T>>, message: &str) -> Result<(), LoadError> {
        key.as_ref()
            .map_or(Ok(()), |key| Err(self.source.reject(key, message)))
    }

    /// The list `key` that the pass's strategy needs: present, filled, and
    /// made of inventory vowels.
    fn vowel_list(
        &self,
        manifest: &Manifest,
        pass: &Pass,
        list: &Option<List>,
        key: &str,
    ) -> Result<(), LoadError> {
        let Some(list) = list else {
            let message = format!("a `{}` pass needs `{key}`", strategy_name(pass));
            return Err(self.source.reject(&pass.kind, message));
        };
        if list.get_ref().is_empty() {
            return Err(self.source.reject(list, format!("`{key}` is empty")));
        }
        let mut listed = list.get_ref().iter();
        listed.try_for_each(|sound| self.inventory_vowel(manifest, sound, key))
    }

    fn inventory_vowel(
        &self,
        manifest: &Manifest,
        sound: &Spanned<String>,
        key: &str,
    ) -> Result<(), LoadError> {
        let text = sound.get_ref();
        let mut vowels = manifest.inventory.vowels.iter();
        if self.sounds.is_vowel(text) || vowels.any(|vowel| vowel.get_ref() == text) {
            return Ok(());
        }
        let message = format!("`{text}` in `{key}` is not a vowel of the inventory");
        Err(self.source.reject(sound, message))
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

fn suffix_final_key(pass: &Pass) -> Option<usize> {
    let lists = [&pass.unstressed, &pass.unless_final, &pass.initial];
    let at = [
        pass.boundary.as_ref().map(|v| v.span().start),
        pass.plural.as_ref().map(|v| v.span().start),
        lists.into_iter().flatten().map(|v| v.span().start).next(),
    ];
    at.into_iter().flatten().next()
}

fn strategy_name(pass: &Pass) -> &'static str {
    match pass.strategy.as_ref().map(Spanned::get_ref) {
        Some(Strategy::SuffixFinal) => "suffix-final",
        Some(Strategy::FirstFull) => "first-full",
        Some(Strategy::SyllableWeight) => "syllable-weight",
        None => "stress",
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
