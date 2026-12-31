use toml::Spanned;

use super::{at_fault, Checker, CONTEXT_MARKS};
use crate::load::format::{List, Pass, PassKind, Rule};
use crate::load::symbol_fault;
use crate::sound_pass::BOUNDARY;
use crate::LoadError;

const STRESS_MARKS: [char; 2] = ['ˈ', 'ˌ'];
const MAX_GROWTH: usize = 16;

impl Checker<'_, '_> {
    pub(super) fn sound_class_members(&self) -> Vec<LoadError> {
        let classes = self.sound_classes.into_iter().flatten();
        let classes = classes.map(|(name, members)| self.sound_class(name, members));
        self.source.faults(classes)
    }

    fn sound_class(&self, name: &str, members: &List) -> Result<(), LoadError> {
        if members.get_ref().is_empty() {
            let message = format!("sound class `{name}` is empty");
            return Err(self.source.reject(members, message));
        }
        let members = members.get_ref().iter();
        let mut members =
            members.filter(|member| !self.faulty.contains(&member.get_ref().as_str()));
        members.try_for_each(|member| {
            let text = member.get_ref();
            symbol_fault(text, self.sounds).map_or(Ok(()), |fault| {
                let message = format!("`{text}` in sound class `{name}`: {fault}");
                Err(self.source.reject(member, message))
            })
        })
    }

    /// Only a sounds pass has a `scope`.
    pub(super) fn pass_scope(&self, pass: &Pass) -> Result<(), LoadError> {
        match &pass.scope {
            Some(scope) if *pass.kind.get_ref() != PassKind::Sounds => {
                let message = "`scope` is for a sounds pass only";
                Err(self.source.reject(scope, message))
            }
            _ => Ok(()),
        }
    }

    /// Rejects a sounds pass over single words after one over the clause.
    pub(super) fn clause_passes_last(&self, passes: &[Pass]) -> Result<(), LoadError> {
        let sounds = |pass: &&Pass| *pass.kind.get_ref() == PassKind::Sounds;
        let after = passes.iter().filter(sounds).skip(1);
        let mut pairs = passes.iter().filter(sounds).zip(after);
        let late = pairs.find(|(before, pass)| before.scope.is_some() && pass.scope.is_none());
        late.map_or(Ok(()), |(_, pass)| {
            let message = "a sounds pass that reads single words comes before any with \
                           `scope = \"clause\"`";
            Err(self.source.reject(&pass.kind, message))
        })
    }

    pub(super) fn sound_rules(&self, pass: &Pass) -> Vec<LoadError> {
        let (rules, clause) = (&pass.rules, pass.scope.is_some());
        let found = self.source.faults(rules.iter().map(|rule| {
            let checked = self.sound_rule(rule, clause);
            checked.map_err(|e| at_fault(e, rule))
        }));
        self.or_over_budget(found, rules, "character")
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
            let error = self.source.reject(&rule.get_ref().sounds, message);
            Err(at_fault(error, rule))
        })?;
        Ok(())
    }

    /// The rule that grows a reading most, among those whose sounds can be read.
    fn largest_growth<'r>(
        &self,
        rules: &'r [Spanned<Rule>],
    ) -> Result<Option<(usize, &'r Spanned<Rule>)>, LoadError> {
        let growth = |rule: &'r Spanned<Rule>| {
            let matched = self.phonemes(&rule.get_ref().pattern)?;
            let written = self.phonemes(&rule.get_ref().sounds)?;
            let counts = matched.zip(written);
            Ok(counts.map(|(matched, written)| (written.div_ceil(matched.max(1)), rule)))
        };
        let grown: Result<Vec<_>, LoadError> = rules.iter().map(growth).collect();
        Ok(grown?.into_iter().flatten().max_by_key(|(most, _)| *most))
    }

    fn sound_rule(&self, spanned: &Spanned<Rule>, clause: bool) -> Result<(), LoadError> {
        let rule = spanned.get_ref();
        self.filled(&rule.pattern, "match")?;
        self.unstressed(rule.pattern.get_ref(), rule.pattern.span().start)?;
        let marks = |edge| {
            if clause {
                vec![edge, BOUNDARY]
            } else {
                vec![edge]
            }
        };
        self.items(&rule.left, |text, at| {
            self.sound_context(text, at, &marks("^"))
        })?;
        self.items(&rule.right, |text, at| {
            self.sound_context(text, at, &marks("$"))
        })?;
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
        let text = sounds.get_ref();
        if text.contains(STRESS_MARKS) && !self.holds_faulty(text) {
            let message = "a sounds rule writes no stress mark";
            return Err(self.source.reject(sounds, message));
        }
        self.rule_sounds(sounds)
    }

    /// Checks one context item. `marks` are the items that this context allows
    /// besides symbols and classes.
    fn sound_context(&self, text: &str, at: usize, marks: &[&str]) -> Result<(), LoadError> {
        if text.is_empty() {
            return Err(self.source.error(at, "empty context item"));
        }
        if marks.contains(&text) {
            return Ok(());
        }
        match text.strip_prefix('!').unwrap_or(text).strip_prefix('@') {
            Some(name) => self.known_sound_class(name, at),
            None if self.holds_faulty(text) => Ok(()),
            None if text == BOUNDARY => {
                let message = "`#` needs `scope = \"clause\"` in its pass";
                Err(self.source.error(at, message))
            }
            None if text.contains(CONTEXT_MARKS) || text.contains(BOUNDARY) => {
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
    /// [`Self::LITERAL_CHARS`] characters. Text that holds a faulty symbol
    /// passes, because the symbol has its own fault.
    fn unstressed(&self, text: &str, at: usize) -> Result<(), LoadError> {
        if self.holds_faulty(text) {
            return Ok(());
        }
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
