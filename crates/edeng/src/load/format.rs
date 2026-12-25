use std::collections::BTreeMap;
use std::fmt;

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use toml::Spanned;

use crate::stress::StressRule;

/// A list whose length and items are checked after parsing.
pub(crate) type List = Spanned<Vec<Spanned<String>>>;

/// Names and their words.
pub(crate) type Words = BTreeMap<String, Spanned<String>>;

/// Notations by name.
pub(crate) type Notations = BTreeMap<String, Spanned<Words>>;

/// The version keys alone and of any type, so that a newer pack reports its
/// version even when the rest does not parse.
#[derive(Deserialize)]
pub(crate) struct Head {
    pub schema: Option<Spanned<toml::Value>>,
    pub min_engine: Option<Spanned<toml::Value>>,
}

/// The `language.toml` file of an eDeng language pack.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    /// Version of this file format.
    #[cfg_attr(feature = "schema", schemars(with = "u32"))]
    pub schema: Spanned<u32>,
    /// Oldest engine version that reads the pack.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub min_engine: Spanned<String>,
    /// Language code.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub language: Spanned<String>,
    /// Changes when a symbol of the inventory changes.
    pub inventory_version: u32,
    /// Licence of the pack.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub licence: Spanned<String>,
    /// Where the pack comes from.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub source: Spanned<String>,
    /// The sounds of the language.
    pub inventory: Symbols,
    /// Other ways to show the sounds, by name. Each gives a written form for
    /// every symbol of the inventory. A name is not empty. A form has 1 to 16
    /// bytes of UTF-8, and no whitespace, stress mark or clause mark.
    #[serde(default, rename = "notation")]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "BTreeMap<String, BTreeMap<String, String>>")
    )]
    pub notations: Notations,
    /// How letters are folded before the passes run.
    pub fold: Option<Fold>,
    /// Named sets of letters that rule contexts refer to as `@Name`.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<BTreeMap<String, Vec<String>>>")
    )]
    pub classes: Option<BTreeMap<String, List>>,
    /// Named sets of inventory symbols that the contexts of a sounds pass refer
    /// to as `@Name`.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<BTreeMap<String, Vec<String>>>")
    )]
    pub sound_classes: Option<BTreeMap<String, List>>,
    /// The mark sets of the tokenizer.
    pub tokens: Option<Tokens>,
    /// Suffix sets that mark boundaries.
    pub boundary: Option<Boundaries>,
    /// Passes in the order they run.
    #[serde(default, rename = "pass")]
    pub passes: Vec<Pass>,
    /// Endings that are read apart from their stem. The first that holds wins.
    #[serde(default, rename = "suffix")]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Suffix>"))]
    pub suffixes: Vec<Spanned<Suffix>>,
    /// Named lists of stem repairs, for the suffixes.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, Vec<Repair>>"))]
    pub repairs: BTreeMap<String, Vec<Spanned<Repair>>>,
    /// Examples that run the whole chain.
    #[serde(default, rename = "example")]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Example>"))]
    pub examples: Vec<Spanned<Example>>,
    /// Letter names, for words that are spelled.
    pub spelling: Option<Spelling>,
    /// Which capital words are spelled.
    pub acronym: Option<Acronym>,
    /// Number, date, unit and title readings.
    pub numbers: Option<Numbers>,
    /// Every other file of the pack.
    #[serde(default)]
    pub data: Vec<DataFile>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Symbols {
    /// IPA symbols that can carry stress. A symbol has at most 16 bytes of
    /// UTF-8 and no `#`.
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub vowels: Vec<Spanned<String>>,
    /// All other IPA symbols. A symbol has at most 16 bytes of UTF-8 and no
    /// `#`.
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub consonants: Vec<Spanned<String>>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Fold {
    /// Letters that are kept as written.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub alphabet: Spanned<String>,
    /// Letters that are read as another letter. A value has at most 16
    /// characters.
    #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, String>"))]
    pub map: Words,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Tokens {
    /// Marks that join two letters into one word. Between spaces they separate
    /// the words around them, except those that are also `brackets`.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub joiners: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub comma: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub colon: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub question: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub exclamation: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub full_stop: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub ellipsis: List,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub dashes: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub brackets: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub minus: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub hyphen_minus: Spanned<String>,
    /// Marks after which a hyphen-minus is a minus sign.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub minus_after: Spanned<String>,
    /// A full stop before a lowercase word does not end a sentence.
    pub lowercase_continues: bool,
    /// Camel case is split into words.
    pub camel_split: bool,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Boundaries {
    /// Limits the right context of rules.
    pub context: Option<Boundary>,
    /// Removed before stress is placed.
    pub stress: Option<Boundary>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Boundary {
    /// Endings that can be removed. None is empty.
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub suffixes: Vec<Spanned<String>>,
    /// Vowels the whole word needs before a suffix is removed. The vowels are
    /// the members of the class `V`.
    pub min_vowels: u32,
    /// Removes more than one suffix.
    pub repeat: bool,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Pass {
    #[serde(rename = "type")]
    #[cfg_attr(feature = "schema", schemars(with = "PassKind"))]
    pub kind: Spanned<PassKind>,
    #[serde(default, rename = "rule")]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Rule>"))]
    pub rules: Vec<Spanned<Rule>>,
    /// What a sounds pass reads at once. Without it, one word.
    #[cfg_attr(feature = "schema", schemars(with = "Option<PassScope>"))]
    pub scope: Option<Spanned<PassScope>>,
    /// How a stress pass places stress.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Strategy>"))]
    pub strategy: Option<Spanned<Strategy>>,
    /// The suffix set a stress pass removes before it counts vowels.
    #[cfg_attr(feature = "schema", schemars(with = "Option<BoundaryName>"))]
    pub boundary: Option<Spanned<BoundaryName>>,
    /// The plural ending.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    pub plural: Option<Spanned<String>>,
    /// Words that carry no stress.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<String>>"))]
    pub unstressed: Option<List>,
    /// Words that carry no stress unless they end a clause.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<String>>"))]
    pub unless_final: Option<List>,
    /// Stems that are stressed on their first vowel.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<String>>"))]
    pub initial: Option<List>,
    /// Vowels of the inventory that take primary stress only when every vowel of
    /// the word is reduced. Read by `first-full` only.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<String>>"))]
    pub reduced: Option<List>,
    /// Vowels of the inventory that make their syllable heavy. Read by
    /// `syllable-weight` only.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<String>>"))]
    pub long: Option<List>,
    /// Examples of a stress pass.
    #[serde(default, rename = "example")]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<StressExample>"))]
    pub examples: Vec<Spanned<StressExample>>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
pub(crate) enum PassKind {
    Letters,
    Stress,
    Sounds,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
pub(crate) enum PassScope {
    /// All words of the clause, with a boundary between two of them. A phrase
    /// break, unread input or a joiner between spaces ends what a context sees,
    /// as the clause end does.
    Clause,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Strategy {
    SuffixFinal,
    FirstFull,
    SyllableWeight,
}

/// A suffix set of `[boundary]`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
pub(crate) enum BoundaryName {
    Context,
    Stress,
}

/// A word, the output of the stress pass for it, and the branch that places
/// the stress. The word is read alone, so it ends its clause.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct StressExample {
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub word: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub out: Spanned<String>,
    pub rule: StressRule,
}

/// An ending with its sounds. The stem is what is left of the word.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Suffix {
    /// Letters of the ending, at most 16 characters.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub spelling: Spanned<String>,
    /// Letters the stem needs, at least 1.
    #[cfg_attr(feature = "schema", schemars(with = "u32"))]
    pub min_stem: Spanned<u32>,
    /// A class, such as `@V`, that one letter of the stem belongs to.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    pub stem_needs: Option<Spanned<String>>,
    /// Context at the end of the stem, in text order. At most 8 items.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Item>", length(max = 8)))]
    pub left: Vec<Spanned<Item>>,
    /// Name of a list in `repairs` that restores the stem.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    pub repair: Option<Spanned<String>>,
    /// Sounds of the ending. The first form that holds wins.
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Form>", length(min = 1)))]
    pub forms: Spanned<Vec<Form>>,
    /// Pairs of a word and its output of the whole chain.
    #[serde(default)]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Vec<(String, String)>", length(min = 1))
    )]
    pub examples: Vec<List>,
}

/// The sounds of an ending after some sounds.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Form {
    /// Last sounds of a stem that take this form. Empty takes any stem, and
    /// only the last form is empty.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub after: Vec<Spanned<String>>,
    /// IPA the ending writes, at most 16 phonemes.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub sounds: Spanned<String>,
}

/// Changes the end of a stem where its context holds.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Repair {
    /// Letters the stem ends with, at most 16 characters.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub ends: Spanned<String>,
    /// Letters that take their place, at most 16 characters.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub becomes: Spanned<String>,
    /// Context before `ends`, in text order. At most 8 items.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Item>", length(max = 8)))]
    pub left: Vec<Spanned<Item>>,
    /// Pairs of a word and its output of the whole chain.
    #[serde(default)]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Vec<(String, String)>", length(min = 1))
    )]
    pub examples: Vec<List>,
}

/// Writes sounds where its context holds: for letters in a letters pass, for
/// sounds in a sounds pass. In a sounds pass, its `match`, literal context items and `sounds` are
/// inventory symbols without stress marks.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Rule {
    /// Letters or sounds the rule reads, at most 16 characters.
    #[serde(rename = "match")]
    #[cfg_attr(
        feature = "schema",
        schemars(with = "String", length(min = 1, max = 16))
    )]
    pub pattern: Spanned<String>,
    /// Context before `match`, in text order. At most 8 items.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Item>", length(max = 8)))]
    pub left: Vec<Spanned<Item>>,
    /// Context after `match`, in text order. At most 8 items.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<Item>", length(max = 8)))]
    pub right: Vec<Spanned<Item>>,
    /// Whether the right context stops at the context boundary. Letters pass
    /// only.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Scope>"))]
    pub scope: Option<Spanned<Scope>>,
    /// IPA the rule writes, at most 16 phonemes. Empty for a silent letter or
    /// a dropped sound.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub sounds: Spanned<String>,
    /// Pairs of a word and the output of this pass for it.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Vec<(String, String)>", length(min = 1))
    )]
    pub examples: Vec<List>,
}

/// What decides where a rule fires: `match`, `left`, `right` and `scope`.
pub(crate) type Condition<'a> = (
    &'a str,
    &'a [Spanned<Item>],
    &'a [Spanned<Item>],
    Option<&'a Scope>,
);

impl Rule {
    /// Of two rules with equal conditions, only the first can fire.
    pub(crate) fn condition(&self) -> Condition<'_> {
        let scope = self.scope.as_ref().map(Spanned::get_ref);
        (self.pattern.get_ref(), &self.left, &self.right, scope)
    }
}

#[derive(Deserialize, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
pub(crate) enum Scope {
    Context,
}

/// A literal, `@Class`, `!@Class`, `^`, `$`, or a list of alternatives. In a
/// sounds pass over the clause, `#` is the boundary between two words. A
/// literal has at most 16 characters, and a list at most 32 alternatives.
#[derive(PartialEq, Eq, Hash)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[cfg_attr(feature = "schema", schemars(untagged))]
pub(crate) enum Item {
    One(String),
    Any(
        #[cfg_attr(
            feature = "schema",
            schemars(with = "Vec<String>", length(min = 1, max = 32))
        )]
        Vec<Spanned<String>>,
    ),
}

impl<'de> Deserialize<'de> for Item {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ItemVisitor)
    }
}

struct ItemVisitor;

impl<'de> Visitor<'de> for ItemVisitor {
    type Value = Item;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string or a list of strings")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Item, E> {
        Ok(Item::One(text.to_string()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Item, A::Error> {
        let mut any = Vec::new();
        while let Some(text) = seq.next_element()? {
            any.push(text);
        }
        Ok(Item::Any(any))
    }
}

/// Letters and their names. A name is `[onset]` or `[onset, vowel]` in IPA,
/// with 1 to 8 phonemes.
pub(crate) type LetterNames = BTreeMap<String, List>;

/// A word whose every letter has a name is spelled.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Spelling {
    /// Letters in a group of a long word, at least 1.
    #[cfg_attr(feature = "schema", schemars(with = "u32", range(min = 1)))]
    pub group: Spanned<u32>,
    /// Most letters that stay one group, at least `group`.
    #[cfg_attr(feature = "schema", schemars(with = "u32", range(min = 1)))]
    pub max_unsplit: Spanned<u32>,
    /// Letter to name. A name is `[onset]` or `[onset, vowel]`.
    #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, Vec<String>>"))]
    pub names: LetterNames,
    /// Names of the vowel letters, which do not make a word spelled.
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, Vec<String>>"))]
    pub vowel_names: LetterNames,
}

/// A word of capitals in a clause of lowercase text is spelled, with the names
/// of `[spelling]`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Acronym {
    /// Fewest letters of an acronym, at least 1.
    #[cfg_attr(feature = "schema", schemars(with = "u32", range(min = 1)))]
    pub min: Spanned<u32>,
    /// Most letters of an acronym, at least `min`.
    #[cfg_attr(feature = "schema", schemars(with = "u32", range(min = 1)))]
    pub max: Spanned<u32>,
    /// A clause allows acronyms when it has more lowercase letters than this,
    /// and no more capitals than lowercase letters.
    pub lowercase_over: u32,
}

/// How numbers, units, titles and symbols are read. Each word and reading has
/// at most 128 characters.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Numbers {
    pub format: Option<NumberFormat>,
    /// Word readings. Setting `minus`, `vowels` or `date_linking` requires all
    /// three, and also `calendar`, `clock` and `ordinal`. Without those three
    /// keys the words are not read.
    #[cfg_attr(feature = "schema", schemars(with = "Option<NumberWords>"))]
    pub words: Option<Spanned<NumberWords>>,
    /// Sound readings, in IPA.
    pub sounds: Option<NumberSounds>,
    pub calendar: Option<Calendar>,
    pub clock: Option<Clock>,
    pub ordinal: Option<Ordinal>,
    /// Unit symbol to word.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<BTreeMap<String, String>>")
    )]
    pub units: Option<Words>,
    /// Currency code to sign and word.
    pub currencies: Option<BTreeMap<String, Currency>>,
    /// Abbreviated title to word.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<BTreeMap<String, String>>")
    )]
    pub titles: Option<Words>,
    /// Symbol to IPA.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<BTreeMap<String, String>>")
    )]
    pub fixed: Option<Words>,
    /// Words of the English reading of values.
    #[cfg_attr(feature = "schema", schemars(with = "Option<English>"))]
    pub english: Option<Spanned<English>>,
}

/// `[numbers.english]`. A pack with it reads dates, times, years, fractions,
/// ranges and amounts the American way, or the British way with `british`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct English {
    /// 0 to 19.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 20]"))]
    pub units: List,
    /// 20 to 90.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 8]"))]
    pub tens: List,
    /// The ordinals of 0 to 19.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 20]"))]
    pub ordinal_units: List,
    /// The ordinals of 20 to 90.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 8]"))]
    pub ordinal_tens: List,
    /// The ordinals of a hundred, a thousand, a million and a billion.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 4]"))]
    pub ordinal_scales: List,
    /// The letters that make a number an ordinal.
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub ordinal_suffixes: List,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub hundred: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub thousand: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub million: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub billion: Spanned<String>,
    /// The word for the decimal mark.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub point: Spanned<String>,
    /// The word for a leading zero of a pair of digits.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub oh: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub and: Spanned<String>,
    /// The word between the two ends of a range.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub to: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub oclock: Spanned<String>,
    /// The word for a minus sign.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub minus: Spanned<String>,
    /// The words before noon, separated by spaces.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub am: Spanned<String>,
    /// The words after noon, separated by spaces.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub pm: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub second: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub half: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub quarter: Spanned<String>,
    /// January to December.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 12]"))]
    pub months: List,
    /// Singular word to its plural, for a plural that is not the word and `s`.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<BTreeMap<String, String>>")
    )]
    pub plurals: Option<Words>,
    /// Written symbol to its word.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<BTreeMap<String, String>>")
    )]
    pub symbols: Option<Words>,
    /// Turns on the British reading.
    pub british: Option<British>,
}

/// The words that only the British reading says, as in "the third of April".
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct British {
    /// The word before the day of a date.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub the: Spanned<String>,
    /// The word between the day and the month of a date.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub of: Spanned<String>,
    /// The other words that take the place of `the` before the day of a date,
    /// as in "every first of May". Each entry is one word that
    /// `titles` does not read as another word.
    #[cfg_attr(feature = "schema", schemars(with = "Option<Vec<String>>"))]
    pub determiners: Option<List>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct NumberFormat {
    /// Mark between groups of three digits.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub group: Spanned<String>,
    /// Decimal mark.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub decimal: Spanned<String>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct NumberWords {
    /// 0 to 19.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 20]"))]
    pub units: List,
    /// 20 to 90.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 8]"))]
    pub tens: List,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub hundred: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub thousand: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub million: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub and: Spanned<String>,
    /// The word for a minus sign.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    pub minus: Option<Spanned<String>>,
    /// Letters that are vowels at the end of a word.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    pub vowels: Option<Spanned<String>>,
    /// Ending of a day or month of a date, after a consonant and after a
    /// vowel.
    #[cfg_attr(feature = "schema", schemars(with = "Option<[String; 2]>"))]
    pub date_linking: Option<List>,
}

impl NumberWords {
    /// Whether the pack asks for numbers, dates and times in words.
    pub(crate) fn speaks(&self) -> bool {
        self.minus.is_some() || self.vowels.is_some() || self.date_linking.is_some()
    }
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct NumberSounds {
    /// 0 to 9.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 10]"))]
    pub units: List,
    /// 10 to 19.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 10]"))]
    pub teens: List,
    /// 20 to 90.
    #[cfg_attr(feature = "schema", schemars(with = "[String; 8]"))]
    pub tens: List,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub and: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub hundred: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub thousand: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub million: Spanned<String>,
    /// The written word for the decimal mark, not IPA.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub decimal_word: Spanned<String>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Calendar {
    #[cfg_attr(feature = "schema", schemars(with = "[String; 12]"))]
    pub months: List,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Clock {
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub hour: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub quarter: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub half: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub to: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub minute: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub second: Spanned<String>,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Ordinal {
    #[cfg_attr(feature = "schema", schemars(with = "[String; 2]"))]
    pub plain: List,
    #[cfg_attr(feature = "schema", schemars(with = "[String; 2]"))]
    pub formal: List,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Currency {
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub sign: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub word: Spanned<String>,
    /// The word for one hundredth of the currency, read after a two-digit
    /// amount that the sign stands before, as in `5€50`.
    #[cfg_attr(feature = "schema", schemars(with = "Option<String>"))]
    pub minor: Option<Spanned<String>>,
}

/// A text and what the whole chain reads in it.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct Example {
    /// Text to read.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub text: Spanned<String>,
    /// The text of each sentence, joined with a space.
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub out: Spanned<String>,
}

/// A file of the pack and its provenance.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFile {
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub file: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub licence: Spanned<String>,
    #[cfg_attr(feature = "schema", schemars(with = "String"))]
    pub source: Spanned<String>,
}
