//! The family record: everything the engine decided, as one JSON document.
//! It is the only contract between the engine and the publisher. It stands
//! on top of the engine: [`crate::generate`] fills it in once everything is
//! known, and nothing below that uses it.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::alternation::Alternation;
use crate::analysis::Analysis;
use crate::family::Node;
use crate::grammar::Grammar;
use crate::grammar::uses::Uses;
use crate::language;
use crate::lexicon::Lexicon;
use crate::lexicon::catalogue::Covering;
use crate::lexicon::catalogue::{ConceptId, PartOfSpeech};
use crate::lexicon::formation::WordFormation;
use crate::lexicon::numerals::Numerals;
use crate::names::{self, NameSource, PersonalName};
use crate::phonology::Phonology;
use crate::phonology::inventory::Inventory;
use crate::phonology::orthography::{Orthography, Romanization};
use crate::phonology::word::Word;
use crate::reconstruction::Reconstruction;
use crate::rng::Seed;
use crate::scholarship::Scholarship;
use crate::sentence::Sentences;
use crate::statistics::Statistics;
use crate::world::World;
use crate::writing::{ScriptOrigin, Writing};

/// Forms of one lexeme that the publisher needs ready-made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Rendering {
    /// The romanized spelling of the citation form.
    pub spelling: String,
    /// The surface (phonetic) form, when allophony changes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Word>,
}

// This repeats the fields of `crate::language::Language`, so that a reader of
// the record finds everything about a language in one place.
/// One language: itself, what follows from it, and what was made for it once
/// the family existed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Language {
    /// The language's name, romanized: what its speakers call it, or for one
    /// that others are descended from, what its students do. How it is
    /// printed is up to [`LanguageNode::printed_name`].
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_after: Option<NameSource>,
    pub phonology: Phonology,
    /// How often each phoneme occurs, and minimal pairs.
    pub statistics: Statistics,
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

impl Language {
    /// The language by itself, as it was grown, for asking the engine about
    /// a language of a record.
    #[must_use]
    pub fn grown(&self) -> language::Language {
        language::Language {
            phonology: self.phonology.clone(),
            lexicon: self.lexicon.clone(),
            grammar: self.grammar.clone(),
            formation: self.formation.clone(),
            numerals: self.numerals.clone(),
        }
    }
}

/// A node of the family tree, with everything about its language.
pub type LanguageNode = Node<Language>;

impl LanguageNode {
    /// The language's name in print.
    #[must_use]
    pub fn printed_name(&self) -> String {
        names::printed(&self.language.name, self.history.is_none())
    }
}

/// What a concept id means, for the publisher and viewer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ConceptInfo {
    pub gloss: String,
    pub pos: PartOfSpeech,
    pub field: String,
    pub swadesh: bool,
    /// The groups of meanings that genders and classifiers sort it by.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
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
    /// What the values of the categories of noun and verb are used for.
    pub uses: Uses,
}

impl FamilyRecord {
    /// The languages that handed a script down to the language `id`, the
    /// oldest first, and that language: back to where the script was made or
    /// borrowed. For the shapes its signs went through, see
    /// [`crate::writing::steps`].
    #[must_use]
    pub fn script_line(&self, id: &str) -> Vec<&LanguageNode> {
        let mut out = Vec::new();
        let mut at = self.root.find(id);
        while let Some(node) = at {
            let Some(w) = &node.language.writing else {
                break;
            };
            out.push(node);
            at = match &w.origin {
                ScriptOrigin::Inherited { from } => self.root.find(from),
                ScriptOrigin::Invented { .. } | ScriptOrigin::Borrowed { .. } => None,
            };
        }
        out.reverse();
        out
    }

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
