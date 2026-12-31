//! Checks of the `[[suffix]]` and `repairs` sections.

use toml::Spanned;

use super::Checker;
use crate::load::format::{Form, List, Manifest, Repair, Strategy, Suffix};
use crate::load::LoadError;

/// Most `[[suffix]]` sections, and most repairs of one list. Every word tries
/// them in turn, so this bounds the cost of a word.
const SECTIONS: usize = 64;

impl Checker<'_, '_> {
    /// A list over its limit is not read further.
    pub(super) fn endings(&self, manifest: &Manifest) -> Vec<LoadError> {
        if let Err(fault) = self.ending_limits(manifest) {
            return vec![fault];
        }
        let stress = std::iter::once_with(|| self.stress_allows_suffixes(manifest));
        let repairs = manifest.repairs.values().flatten();
        let repairs = repairs.map(|repair| self.repair(repair));
        let suffixes = manifest.suffixes.iter();
        let suffixes = suffixes.map(|suffix| self.ending(manifest, suffix));
        self.source.faults(stress.chain(repairs).chain(suffixes))
    }

    fn ending_limits(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let mut lists = manifest.repairs.values();
        lists.try_for_each(|list| self.within(list, "repairs"))?;
        self.within(&manifest.suffixes, "suffixes")
    }

    fn within<T>(&self, list: &[Spanned<T>], kind: &str) -> Result<(), LoadError> {
        list.get(SECTIONS).map_or(Ok(()), |extra| {
            let message = format!("more than {SECTIONS} {kind}");
            Err(self.source.reject(extra, message))
        })
    }

    /// `suffix-final` stress looks words up as written, but a suffix hands it
    /// the repaired spelling.
    fn stress_allows_suffixes(&self, manifest: &Manifest) -> Result<(), LoadError> {
        let passes = manifest.passes.iter();
        let mut strategies = passes.filter_map(|pass| pass.strategy.as_ref());
        let final_stress = strategies.any(|one| matches!(one.get_ref(), Strategy::SuffixFinal));
        let first = manifest.suffixes.first().filter(|_| final_stress);
        first.map_or(Ok(()), |suffix| {
            let message = "a suffix cannot be used with `suffix-final` stress";
            Err(self.source.reject(suffix, message))
        })
    }

    fn ending(&self, manifest: &Manifest, spanned: &Spanned<Suffix>) -> Result<(), LoadError> {
        let suffix = spanned.get_ref();
        self.filled(&suffix.spelling, "spelling")?;
        self.short(suffix.spelling.get_ref(), suffix.spelling.span().start)?;
        if *suffix.min_stem.get_ref() == 0 {
            let message = "`min_stem` is 0";
            return Err(self.source.reject(&suffix.min_stem, message));
        }
        self.stem_needs(suffix)?;
        self.context(&suffix.left, "^")?;
        self.repair_name(manifest, suffix)?;
        self.forms(&suffix.forms)?;
        self.chain_pairs(spanned, "suffix", &suffix.examples)
    }

    fn stem_needs(&self, suffix: &Suffix) -> Result<(), LoadError> {
        let Some(needs) = &suffix.stem_needs else {
            return Ok(());
        };
        match needs.get_ref().strip_prefix('@') {
            Some(name) => self.known_class(name, needs.span().start),
            None => Err(self.source.reject(needs, "`stem_needs` is not a class")),
        }
    }

    fn repair_name(&self, manifest: &Manifest, suffix: &Suffix) -> Result<(), LoadError> {
        let unknown = suffix.repair.as_ref();
        let unknown = unknown.filter(|name| !manifest.repairs.contains_key(name.get_ref()));
        unknown.map_or(Ok(()), |name| {
            let message = format!("unknown repair `{}`", name.get_ref());
            Err(self.source.reject(name, message))
        })
    }

    fn forms(&self, forms: &Spanned<Vec<Form>>) -> Result<(), LoadError> {
        let Some((last, earlier)) = forms.get_ref().split_last() else {
            return Err(self.source.reject(forms, "a suffix has no form"));
        };
        if let Some(sound) = last.after.first() {
            let message = "the last form has an `after`, so some stems have no form";
            return Err(self.source.reject(sound, message));
        }
        if earlier.iter().any(|form| form.after.is_empty()) {
            let message = "only the last form may have no `after`";
            return Err(self.source.reject(forms, message));
        }
        forms.get_ref().iter().try_for_each(|form| self.form(form))
    }

    fn form(&self, form: &Form) -> Result<(), LoadError> {
        self.rule_sounds(&form.sounds)?;
        form.after
            .iter()
            .try_for_each(|sound| self.last_sound(sound))
    }

    /// An `after` sound is one sound with no stress mark, since a stem holds its
    /// last sound without stress.
    fn last_sound(&self, sound: &Spanned<String>) -> Result<(), LoadError> {
        let fault = match self.phonemes(sound)? {
            None => return Ok(()),
            Some(1) if !sound.get_ref().contains(['ˈ', 'ˌ']) => return Ok(()),
            Some(1) => "has a stress mark",
            _ => "is not one sound",
        };
        let message = format!("`{}` {fault}", sound.get_ref());
        Err(self.source.reject(sound, message))
    }

    fn repair(&self, spanned: &Spanned<Repair>) -> Result<(), LoadError> {
        let repair = spanned.get_ref();
        self.short(repair.ends.get_ref(), repair.ends.span().start)?;
        self.short(repair.becomes.get_ref(), repair.becomes.span().start)?;
        if repair.ends.get_ref() == repair.becomes.get_ref() {
            return Err(self.source.reject(spanned, "the repair changes nothing"));
        }
        self.context(&repair.left, "^")?;
        self.chain_pairs(spanned, "repair", &repair.examples)
    }

    fn chain_pairs<T>(
        &self,
        owner: &Spanned<T>,
        kind: &str,
        examples: &[List],
    ) -> Result<(), LoadError> {
        if examples.is_empty() {
            let message = format!("{kind} has no examples");
            return Err(self.source.reject(owner, message));
        }
        examples.iter().try_for_each(|pair| self.chain_pair(pair))
    }

    fn chain_pair(&self, pair: &List) -> Result<(), LoadError> {
        let [word, out] = pair.get_ref().as_slice() else {
            let message = "an example is a word and its output";
            return Err(self.source.reject(pair, message));
        };
        self.filled(word, "example word")?;
        self.filled(out, "example output")
    }
}
