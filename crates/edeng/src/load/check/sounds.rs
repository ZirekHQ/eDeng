use toml::Spanned;

use super::{Checker, CONTEXT_MARKS};
use crate::load::format::{List, Pass, PassKind, Rule};
use crate::load::symbol_fault;
use crate::LoadError;

const STRESS_MARKS: [char; 2] = ['ˈ', 'ˌ'];
const MAX_GROWTH: usize = 16;

impl Checker<'_, '_> {
    pub(super) fn sound_class_members(&self) -> Result<(), LoadError> {
        let mut classes = self.sound_classes.into_iter().flatten();
        classes.try_for_each(|(name, members)| self.sound_class(name, members))
    }

    fn sound_class(&self, name: &str, members: &List) -> Result<(), LoadError> {
        if members.get_ref().is_empty() {
            let message = format!("sound class `{name}` is empty");
            return Err(self.source.reject(members, message));
        }
        members.get_ref().iter().try_for_each(|member| {
            let text = member.get_ref();
            symbol_fault(text, self.sounds).map_or(Ok(()), |fault| {
                let message = format!("`{text}` in sound class `{name}`: {fault}");
                Err(self.source.reject(member, message))
            })
        })
    }

    pub(super) fn sound_rules(
        &self,
        kind: &Spanned<PassKind>,
        rules: &[Spanned<Rule>],
    ) -> Result<(), LoadError> {
        if rules.is_empty() {
            return Err(self.source.reject(kind, "a sounds pass has no rules"));
        }
        rules.iter().try_for_each(|rule| self.sound_rule(rule))?;
        self.context_budget(rules, "character")
    }

    /// Rejects sounds passes whose rules together can make a reading more
    /// than [`MAX_GROWTH`] times longer.
    pub(super) fn sounds_growth(&self, passes: &[Pass]) -> Result<(), LoadError> {
        let mut sounds = passes
            .iter()
            .filter(|pass| matches!(pass.kind.get_ref(), PassKind::Sounds));
        sounds.try_fold(1usize, |growth, pass| {
            let Some((most, rule)) = self.largest_growth(&pass.rules)? else {
                return Ok(growth);
            };
            let growth = growth.saturating_mul(most.max(1));
            if growth <= MAX_GROWTH {
                return Ok(growth);
            }
            let message =
                format!("the sounds passes can make a reading more than {MAX_GROWTH} times longer");
            Err(self.source.reject(&rule.get_ref().sounds, message))
        })?;
        Ok(())
    }

    fn largest_growth<'r>(
        &self,
        rules: &'r [Spanned<Rule>],
    ) -> Result<Option<(usize, &'r Spanned<Rule>)>, LoadError> {
        let growth = |rule: &'r Spanned<Rule>| {
            let matched = self.phonemes(&rule.get_ref().pattern)?.max(1);
            let written = self.phonemes(&rule.get_ref().sounds)?;
            Ok((written.div_ceil(matched), rule))
        };
        let grown: Result<Vec<_>, LoadError> = rules.iter().map(growth).collect();
        Ok(grown?.into_iter().max_by_key(|(most, _)| *most))
    }

    fn sound_rule(&self, spanned: &Spanned<Rule>) -> Result<(), LoadError> {
        let rule = spanned.get_ref();
        self.filled(&rule.pattern, "match")?;
        self.unstressed(rule.pattern.get_ref(), rule.pattern.span().start)?;
        self.items(&rule.left, |text, at| self.sound_context(text, at, "^"))?;
        self.items(&rule.right, |text, at| self.sound_context(text, at, "$"))?;
        if let Some(scope) = &rule.scope {
            let message = "`scope` is for a letters rule only";
            return Err(self.source.reject(scope, message));
        }
        self.rewritten_sounds(&rule.sounds)?;
        if rule.examples.is_empty() {
            return Err(self.source.reject(spanned, "rule has no examples"));
        }
        let mut examples = rule.examples.iter();
        examples.try_for_each(|example| self.example(rule, example))
    }

    fn rewritten_sounds(&self, sounds: &Spanned<String>) -> Result<(), LoadError> {
        if sounds.get_ref().contains(STRESS_MARKS) {
            let message = "a sounds rule writes no stress mark";
            return Err(self.source.reject(sounds, message));
        }
        self.rule_sounds(sounds)
    }

    fn sound_context(&self, text: &str, at: usize, anchor: &str) -> Result<(), LoadError> {
        if text.is_empty() {
            return Err(self.source.error(at, "empty context item"));
        }
        if text == anchor {
            return Ok(());
        }
        match text.strip_prefix('!').unwrap_or(text).strip_prefix('@') {
            Some(name) => self.known_sound_class(name, at),
            None if text.contains(CONTEXT_MARKS) => {
                let message = format!("misplaced mark in context item `{text}`");
                Err(self.source.error(at, message))
            }
            None => self.unstressed(text, at),
        }
    }

    fn known_sound_class(&self, name: &str, at: usize) -> Result<(), LoadError> {
        if self.sound_classes.is_some_and(|c| c.contains_key(name)) {
            return Ok(());
        }
        Err(self
            .source
            .error(at, format!("unknown sound class `@{name}`")))
    }

    /// Accepts inventory symbols without stress marks, at most
    /// [`Self::LITERAL_CHARS`] characters.
    fn unstressed(&self, text: &str, at: usize) -> Result<(), LoadError> {
        self.short(text, at)?;
        if text.contains(STRESS_MARKS) {
            let message = format!("`{text}` holds a stress mark");
            return Err(self.source.error(at, message));
        }
        self.sounds
            .segment(text)
            .map(drop)
            .map_err(|e| self.source.error(at, format!("bad sounds `{text}`: {e}")))
    }
}
