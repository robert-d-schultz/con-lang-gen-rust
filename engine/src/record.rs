//! The family record: everything the engine decided, as one JSON document.
//! It is the only contract between the engine and the publisher.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::alternation::Alternation;
use crate::analysis::Analysis;
use crate::grammar::Grammar;
use crate::history::History;
use crate::lexicon::Lexicon;
use crate::lexicon::catalogue::Covering;
use crate::lexicon::catalogue::{ConceptId, PartOfSpeech};
use crate::lexicon::formation::WordFormation;
use crate::lexicon::numerals::Numerals;
use crate::phonology::allophony::AllophonicRule;
use crate::phonology::harmony::Harmony;
use crate::phonology::inventory::Inventory;
use crate::phonology::orthography::{Orthography, Romanization};
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::Prosody;
use crate::phonology::rule::Frame;
use crate::phonology::vowel_space::{VowelAllophone, VowelMeasure};
use crate::phonology::word::Word;
use crate::phonology::word_frame;
use crate::reconstruction::Reconstruction;
use crate::rng::Seed;
use crate::scholarship::Scholarship;
use crate::sentence::Sentences;
use crate::statistics::Statistics;
use crate::world::{RegionId, World};
use crate::writing::Writing;

/// A language's sound system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Phonology {
    pub inventory: Inventory,
    pub phonotactics: Phonotactics,
    pub prosody: Prosody,
    /// Vowel harmony, if every word shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harmony: Option<Harmony>,
    /// Ordered rules from phonemic to surface forms.
    pub allophony: Vec<AllophonicRule>,
    /// Mean place and spread of each oral vowel quality, as if measured.
    pub vowel_space: Vec<VowelMeasure>,
    /// Allophones that move a vowel on the chart, by rule.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vowel_allophones: Vec<VowelAllophone>,
    /// How often each phoneme occurs, and minimal pairs.
    pub statistics: Statistics,
}

impl Phonology {
    /// What a rule needs to know to apply to a whole word of this language.
    #[must_use]
    pub fn word_frame(&self) -> Frame<'_> {
        word_frame(&self.phonotactics, &self.prosody)
    }
}

/// Forms of one lexeme that the publisher needs ready-made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Rendering {
    /// The romanized spelling of the citation form.
    pub spelling: String,
    /// The surface (phonetic) form, when allophony changes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Word>,
}

/// What somebody may be called.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PersonalName {
    /// What it is made of: a word, or a modifier and the word it modifies.
    pub meaning: Vec<ConceptId>,
    pub form: Word,
    /// Romanized.
    pub name: String,
    /// Whether the parent language had a name of the same meaning.
    pub inherited: bool,
}

/// What a language is named after.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NameSource {
    /// Its own word for this.
    Word(ConceptId),
    /// The land where it was spoken: a name its students gave it.
    Land(RegionId),
}

/// One language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Language {
    /// The language's name, romanized: what its speakers call it, or for one
    /// that others are descended from, what its students do. How it is
    /// printed is up to [`LanguageNode::printed_name`].
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_after: Option<NameSource>,
    pub phonology: Phonology,
    pub orthography: Orthography,
    pub lexicon: Lexicon,
    /// Spelling and surface form per lexeme, keyed by lexeme id.
    pub renderings: BTreeMap<u32, Rendering>,
    pub grammar: Grammar,
    /// How it makes new words from its own.
    pub formation: WordFormation,
    pub numerals: Numerals,
    /// How morphemes change where they meet, with words that show it.
    pub alternations: Vec<Alternation>,
    /// Example sentences, and the family's parallel text, in the language.
    pub sentences: Sentences,
    /// Names that its speakers bear.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub personal_names: Vec<PersonalName>,
    /// Its writing; `None` for a language that is not written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writing: Option<Writing>,
}

/// A node of the family tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LanguageNode {
    /// Stable identifier: `proto` for the root, and otherwise the path of
    /// letters from the root, such as `ab` for the second daughter of the
    /// root's first daughter.
    pub id: String,
    /// When the language was spoken, in years before the present: the date
    /// of its split into daughters for an ancestor, the date of the texts
    /// it is known from for an extinct language, 0 for a living one.
    pub date_bp: u32,
    pub language: Language,
    /// How the language came from its parent; `None` for the root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    pub children: Vec<LanguageNode>,
}

impl LanguageNode {
    /// The language's name in print. One that others are descended from is
    /// "Proto-" and its name if it is only reconstructed, and "Old" and its
    /// name if something written in it is left.
    #[must_use]
    pub fn printed_name(&self) -> String {
        let name = &self.language.name;
        if self.children.is_empty() {
            name.clone()
        } else if self.language.writing.is_some() {
            format!("Old {name}")
        } else {
            format!("Proto-{name}")
        }
    }

    /// This node and all below it, in tree order: a parent comes right
    /// before its first child, and each child before the next one's branch.
    #[must_use]
    pub fn nodes(&self) -> Vec<&Self> {
        let mut out = vec![self];
        for c in &self.children {
            out.extend(c.nodes());
        }
        out
    }

    /// The node with this id, at or below this one.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Self> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }
}

/// What a concept id means, for the publisher and viewer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ConceptInfo {
    pub gloss: String,
    pub pos: PartOfSpeech,
    pub field: String,
    pub swadesh: bool,
}

/// A language of another family: as much of it as its neighbours took over
/// words from. It is not followed through time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OutsideLanguage {
    /// `x1`, `x2` and so on, as in the world's peoples.
    pub id: String,
    pub name: String,
    pub inventory: Inventory,
    pub orthography: Orthography,
    pub lexicon: Lexicon,
    /// Its writing, if its people wrote before or beside the family. It is
    /// not followed through time either.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writing: Option<Writing>,
}

/// The whole record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FamilyRecord {
    pub schema_version: u32,
    pub engine_version: String,
    pub seed: Seed,
    /// Fingerprint of the `data/` files used.
    pub data_fingerprint: String,
    /// The family's name, as in "the Varn languages".
    pub family_name: String,
    /// How the languages are written in Latin letters: one scheme for all.
    pub romanization: Romanization,
    /// The land the family lives in, its peoples, and what happened to them.
    pub world: World,
    pub root: LanguageNode,
    /// The languages of the peoples of other families.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outsiders: Vec<OutsideLanguage>,
    /// The title of the parallel text that every language tells.
    pub text_title: String,
    /// The comparison of the attested languages: cognates,
    /// correspondences and core-vocabulary retention.
    pub analysis: Analysis,
    /// How much of the proto-language the attested languages alone give back.
    pub reconstruction: Reconstruction,
    /// The invented author, literature and disputes of the book, and the
    /// evidence for the order of the sound laws.
    pub scholarship: Scholarship,
    /// Every concept the lexicons mention.
    pub concepts: BTreeMap<ConceptId, ConceptInfo>,
    /// What a word that covers several concepts is called; the first that
    /// fits holds.
    pub covering: Vec<Covering>,
    /// Gloss abbreviations used anywhere in the record, with their meanings.
    pub abbreviations: BTreeMap<String, String>,
}

impl FamilyRecord {
    /// The record as pretty JSON with a trailing newline: the canonical,
    /// byte-reproducible serialization.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        let mut s = serde_json::to_string_pretty(self)?;
        s.push('\n');
        Ok(s)
    }

    /// The JSON Schema of the record, as pretty JSON.
    pub fn schema_json() -> Result<String, serde_json::Error> {
        let schema = schemars::schema_for!(FamilyRecord);
        let mut s = serde_json::to_string_pretty(&schema)?;
        s.push('\n');
        Ok(s)
    }
}
