//! The typed contents of `data/concepts.toml` and `data/colexification.toml`.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::formation::Way;
use super::kinship::{self, Covering, KinPattern};
use crate::rng::Probability;

/// A concept's identifier, such as `hand` or `you_sg`.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct ConceptId(pub String);

impl std::fmt::Display for ConceptId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Part of speech.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PartOfSpeech {
    Noun,
    Verb,
    Adjective,
    Pronoun,
    Numeral,
    Adverb,
    Adposition,
    Conjunction,
    Particle,
    Determiner,
    Question,
}

impl PartOfSpeech {
    /// Whether words of this class take inflection.
    #[must_use]
    pub const fn is_open_class(self) -> bool {
        matches!(self, Self::Noun | Self::Verb | Self::Adjective)
    }
}

/// One concept.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concept {
    pub id: ConceptId,
    pub gloss: String,
    pub pos: PartOfSpeech,
    pub field: String,
    /// 1 (most stable) to 5.
    pub stability: u8,
    /// 1 (most frequent) to 5.
    pub frequency: u8,
    #[serde(default)]
    pub swadesh: bool,
    /// Only languages that tell an inclusive from an exclusive 'we' have a
    /// word for it.
    #[serde(default)]
    pub only_with_clusivity: bool,
    /// Its gloss in such a language, where that differs.
    #[serde(default)]
    pub clusivity_gloss: Option<String>,
    /// Usual ways to make a word for it out of others.
    #[serde(default)]
    pub made: Vec<Way>,
    /// For a number, which one. Above five it has a word only where the
    /// language's way of counting gives it one.
    #[serde(default)]
    pub value: Option<u32>,
}

impl Concept {
    /// Whether every language has a word for it.
    #[must_use]
    pub fn is_universal(&self) -> bool {
        !self.only_with_clusivity && self.value.is_none_or(|v| v <= 5)
    }

    /// The first word of the gloss, as Leipzig glosses use one word.
    #[must_use]
    pub fn short_gloss(&self) -> &str {
        self.gloss
            .split([',', ' ', '('])
            .next()
            .unwrap_or(&self.gloss)
    }

    /// The English gloss, in a family that does or does not tell an
    /// inclusive from an exclusive 'we'.
    #[must_use]
    pub fn gloss_in(&self, clusivity: bool) -> &str {
        match &self.clusivity_gloss {
            Some(g) if clusivity => g,
            _ => &self.gloss,
        }
    }
}

/// `data/concepts.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConceptFile {
    pub concepts: Vec<Concept>,
}

/// A colexification and its probability.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColexPair {
    pub concepts: [ConceptId; 2],
    pub p: Probability,
}

/// One Berlin–Kay stage: which colour concepts share a word.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourStage {
    pub stage: String,
    pub weight: u32,
    pub groups: Vec<Vec<ConceptId>>,
}

/// `data/colexification.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColexFile {
    pub pairs: Vec<ColexPair>,
    pub colour_stages: Vec<ColourStage>,
    /// The chance within a thousand years that a part of the kin terms is
    /// arranged anew.
    pub kinship_change: Probability,
    pub kinship: Vec<KinPattern>,
    pub covering: Vec<Covering>,
}

/// The lexicon catalogues, cross-checked.
#[derive(Clone, Debug)]
pub struct LexiconData {
    pub concepts: Vec<Concept>,
    pub colex: ColexFile,
}

impl LexiconData {
    /// The concepts that some languages use one word for with this one.
    pub fn related<'a>(&'a self, id: &'a ConceptId) -> impl Iterator<Item = &'a ConceptId> {
        self.colex
            .pairs
            .iter()
            .filter_map(move |p| match &p.concepts {
                [a, b] if a == id => Some(b),
                [a, b] if b == id => Some(a),
                _ => None,
            })
    }

    /// Combines the two files, checking that every concept they mention
    /// exists and that ids are unique.
    pub fn from_parts(concepts: ConceptFile, colex: ColexFile) -> Result<Self, String> {
        let mut ids = BTreeSet::new();
        for c in &concepts.concepts {
            if !ids.insert(&c.id) {
                return Err(format!("duplicate concept id {}", c.id));
            }
            if !(1..=5).contains(&c.stability) || !(1..=5).contains(&c.frequency) {
                return Err(format!(
                    "concept {}: stability and frequency are 1 to 5",
                    c.id
                ));
            }
        }
        for c in &concepts.concepts {
            for way in &c.made {
                way.validate(c, &concepts.concepts)?;
            }
        }
        let mentioned = colex.pairs.iter().flat_map(|p| p.concepts.iter()).chain(
            colex
                .colour_stages
                .iter()
                .flat_map(|s| s.groups.iter().flatten()),
        );
        for id in mentioned {
            if !ids.contains(id) {
                return Err(format!("colexification.toml mentions unknown concept {id}"));
            }
        }
        let data = Self {
            concepts: concepts.concepts,
            colex,
        };
        kinship::validate(&data)?;
        Ok(data)
    }

    /// The concept of a number.
    #[must_use]
    pub fn number(&self, value: u32) -> Option<&Concept> {
        self.concepts.iter().find(|c| c.value == Some(value))
    }

    /// Looks up a concept.
    #[must_use]
    pub fn concept(&self, id: &ConceptId) -> Option<&Concept> {
        self.concepts.iter().find(|c| &c.id == id)
    }
}
