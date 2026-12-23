//! The typed contents of `data/grammar.toml`.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::syntax::Lever;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::forms::AffixShape;
use crate::phonology::catalogue::Weighted;
use crate::rng::Probability;

/// A grammatical category.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Number,
    Case,
    Definiteness,
    Aspect,
    Tense,
    Mood,
    Evidentiality,
    /// Subject person-number agreement on the verb.
    Agreement,
    Negation,
    /// Declarative or interrogative, where polar questions are marked on
    /// the verb.
    Interrogative,
}

impl Category {
    /// English name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Case => "case",
            Self::Definiteness => "definiteness",
            Self::Aspect => "aspect",
            Self::Tense => "tense",
            Self::Mood => "mood",
            Self::Evidentiality => "evidentiality",
            Self::Agreement => "subject agreement",
            Self::Negation => "negation",
            Self::Interrogative => "polar question",
        }
    }
}

/// The word class a category belongs to.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Host {
    Noun,
    Verb,
}

/// A grammatical value, glossed with its Leipzig abbreviation (`PL`, `ACC`).
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct Gram(pub String);

impl std::fmt::Display for Gram {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Morphological type.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MorphType {
    Isolating,
    Agglutinating,
    Fusional,
}

/// Morphosyntactic alignment of core arguments, as case or agreement shows
/// it.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    Accusative,
    Ergative,
    /// Neither case nor agreement tells the core arguments apart.
    Neutral,
}

/// Basic order of subject, object and verb.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum BasicOrder {
    Sov,
    Svo,
    Vso,
    Vos,
    Ovs,
    Osv,
}

impl BasicOrder {
    /// Whether the object precedes the verb.
    #[must_use]
    pub const fn is_ov(self) -> bool {
        matches!(self, Self::Sov | Self::Osv | Self::Ovs)
    }

    /// The order written as in typology, "SOV".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sov => "SOV",
            Self::Svo => "SVO",
            Self::Vso => "VSO",
            Self::Vos => "VOS",
            Self::Ovs => "OVS",
            Self::Osv => "OSV",
        }
    }
}

/// How polar (yes/no) questions are formed.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PolarQuestion {
    Particle,
    VerbMorphology,
    Intonation,
    WordOrder,
}

/// One value system for a category.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValueSystem {
    pub values: Vec<Gram>,
    pub weight: u32,
    #[serde(default)]
    pub alignment: Option<Alignment>,
}

/// One category in the catalogue.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryData {
    pub name: Category,
    pub pos: Host,
    pub p: Probability,
    pub rank: u8,
    pub systems: Vec<ValueSystem>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MorphologyData {
    pub types: Vec<Weighted<MorphType>>,
    pub suffixing_given_ov: Probability,
    pub suffixing_given_vo: Probability,
    pub affix_shapes: Vec<Weighted<AffixShape>>,
    pub particle_shapes: Vec<Weighted<AffixShape>>,
    pub zero_unmarked: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntaxData {
    pub order: Vec<Weighted<BasicOrder>>,
    pub postpositions_given_ov: Probability,
    pub postpositions_given_vo: Probability,
    pub genitive_first_given_ov: Probability,
    pub genitive_first_given_vo: Probability,
    pub adjective_first_given_ov: Probability,
    pub adjective_first_given_vo: Probability,
    pub relative_first_given_ov: Probability,
    pub relative_first_given_vo: Probability,
    pub ergative_given_ov: Probability,
    pub ergative_given_vo: Probability,
    pub pro_drop_given_agreement: Probability,
    pub pro_drop_otherwise: Probability,
    pub polar_questions: Vec<Weighted<PolarQuestion>>,
    pub question_particle_final_given_ov: Probability,
    pub question_particle_final_given_vo: Probability,
    pub wh_initial_given_ov: Probability,
    pub wh_initial_given_vo: Probability,
    pub negation_before_verb: Probability,
    pub relativizer_given_relative_first: Probability,
    pub relativizer_otherwise: Probability,
    pub relativizers: Vec<Weighted<ConceptId>>,
    pub complementizer: Probability,
    pub complementizers: Vec<Weighted<ConceptId>>,
}

impl SyntaxData {
    /// The share of languages with a lever on, among those whose object
    /// precedes the verb (`ov`) or not, and whose verbs agree or not. The
    /// levers of the clause have no such share: their order does.
    #[must_use]
    pub fn share_on(&self, lever: Lever, ov: bool, agreement: bool) -> Probability {
        let (if_ov, if_vo) = match lever {
            Lever::Postpositions => (self.postpositions_given_ov, self.postpositions_given_vo),
            Lever::GenitiveFirst => (self.genitive_first_given_ov, self.genitive_first_given_vo),
            Lever::AdjectiveFirst => (self.adjective_first_given_ov, self.adjective_first_given_vo),
            Lever::RelativeFirst => (self.relative_first_given_ov, self.relative_first_given_vo),
            Lever::WhInitial => (self.wh_initial_given_ov, self.wh_initial_given_vo),
            Lever::QuestionParticleFinal => (
                self.question_particle_final_given_ov,
                self.question_particle_final_given_vo,
            ),
            Lever::NegationBeforeVerb => (self.negation_before_verb, self.negation_before_verb),
            Lever::ProDrop if agreement => {
                (self.pro_drop_given_agreement, self.pro_drop_given_agreement)
            }
            Lever::ProDrop => (self.pro_drop_otherwise, self.pro_drop_otherwise),
            Lever::VerbFinal
            | Lever::VerbFronting
            | Lever::SubjectFinal
            | Lever::ObjectFronting => return Probability::from_ppm(0),
        };
        if ov { if_ov } else { if_vo }
    }

    /// The share of languages with the basic order `to`, among those with
    /// `to` or `from`.
    #[must_use]
    pub fn order_share(&self, from: BasicOrder, to: BasicOrder) -> Probability {
        let weight = |o| {
            self.order
                .iter()
                .find(|w| w.value == o)
                .map_or(0, |w| u64::from(w.weight))
        };
        let (a, b) = (weight(from), weight(to));
        let ppm = u64::from(Probability::SCALE) * b / (a + b).max(1);
        Probability::from_ppm(u32::try_from(ppm).unwrap_or(Probability::SCALE))
    }
}

/// `data/grammar.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrammarData {
    pub morphology: MorphologyData,
    pub categories: Vec<CategoryData>,
    pub syntax: SyntaxData,
    pub abbreviations: BTreeMap<String, String>,
}
