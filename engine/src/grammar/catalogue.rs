//! The typed contents of `data/grammar.toml`.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::construction::{ClassifiersData, ConstructionData, Linker};
use super::inflection::{ClassData, GenderData, MeaningGroup, ReduplicationData, SuppletionData};
use super::syntax::Lever;
use crate::lexicon::catalogue::{ConceptId, LexiconData};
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
    /// The gender of the noun, on what modifies it.
    Gender,
    /// The number of the noun, on what modifies it.
    NumberConcord,
    /// The gender of the subject, on the verb.
    VerbGender,
    /// The person of the possessor, on the noun.
    Possessor,
    /// Case on pronouns, which may keep more of it than nouns do.
    PronounCase,
    Voice,
    /// Whether a verb is finite, a command, or a noun or adjective.
    Form,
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
            Self::Gender => "gender",
            Self::NumberConcord => "number agreement",
            Self::VerbGender => "gender agreement",
            Self::Possessor => "possessor",
            Self::PronounCase => "case of pronouns",
            Self::Voice => "voice",
            Self::Form => "verb form",
        }
    }

    /// The category that shows agreement with this one, and so changes when
    /// this one does.
    #[must_use]
    pub const fn agreeing(self) -> Option<Self> {
        match self {
            Self::Gender => Some(Self::VerbGender),
            Self::Number => Some(Self::NumberConcord),
            _ => None,
        }
    }

    /// Whether its values are those of another category or of the lexicon,
    /// so that none of them can go while the others stay.
    #[must_use]
    pub const fn is_agreement(self) -> bool {
        matches!(
            self,
            Self::Agreement | Self::VerbGender | Self::NumberConcord | Self::Possessor
        )
    }

    /// Whether it belongs to the many forms of a full paradigm. The values
    /// of the others are each shown once.
    #[must_use]
    pub const fn is_crossed(self) -> bool {
        matches!(
            self,
            Self::Number
                | Self::Case
                | Self::Definiteness
                | Self::Agreement
                | Self::Tense
                | Self::Gender
                | Self::NumberConcord
                | Self::PronounCase
        )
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
    /// Adjectives and demonstratives.
    Adjective,
    Pronoun,
}

impl Host {
    pub const ALL: [Self; 4] = [Self::Noun, Self::Verb, Self::Adjective, Self::Pronoun];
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
    pub purposes: Vec<Weighted<ConceptId>>,
    pub temporals: Vec<Weighted<ConceptId>>,
    pub demonstrative_first: Probability,
    pub numeral_first_given_ov: Probability,
    pub numeral_first_given_vo: Probability,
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
            Lever::DemonstrativeFirst => (self.demonstrative_first, self.demonstrative_first),
            Lever::NumeralFirst => (self.numeral_first_given_ov, self.numeral_first_given_vo),
            Lever::VerbFinal
            | Lever::VerbFronting
            | Lever::SubjectFinal
            | Lever::ObjectFronting => return Probability::from_ppm(0),
        };
        if ov { if_ov } else { if_vo }
    }

    /// The words that may introduce a kind of clause.
    #[must_use]
    pub fn linker_words(&self, l: Linker) -> &[Weighted<ConceptId>] {
        match l {
            Linker::Relativizer => &self.relativizers,
            Linker::Complementizer => &self.complementizers,
            Linker::Purpose => &self.purposes,
            Linker::Temporal => &self.temporals,
        }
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

impl GrammarData {
    /// Every category that may arise by itself, with its frequency.
    pub fn all_categories(&self) -> impl Iterator<Item = &CategoryData> {
        self.categories.iter().chain(&self.inflections)
    }

    /// Checks what the types cannot: that groups and concepts exist.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let concepts = self.groups.values().flat_map(|g| &g.concepts);
        let words = self.suppletion.iter().flat_map(|s| &s.concepts);
        let counting = self.classifiers.kinds.iter().flat_map(|k| &k.concepts);
        let counting = counting.chain(&self.classifiers.general);
        let linkers = [
            Linker::Relativizer,
            Linker::Complementizer,
            Linker::Purpose,
            Linker::Temporal,
        ];
        let linkers = linkers
            .into_iter()
            .flat_map(|l| self.syntax.linker_words(l));
        let linkers = linkers.map(|w| &w.value);
        for c in &self.constructions {
            for p in c.patterns.iter().flat_map(|p| &p.becomes) {
                if !c.patterns.iter().any(|q| q.pattern == *p) {
                    return Err(format!("{:?} has no pattern {p:?}", c.name));
                }
            }
        }
        let kinds = self.classifiers.kinds.iter().flat_map(|k| &k.groups);
        for g in kinds {
            if !self.groups.contains_key(g) {
                return Err(format!("unknown group of meanings {g:?}"));
            }
        }
        for c in concepts.chain(words).chain(counting).chain(linkers) {
            if lexicon.concept(c).is_none() {
                return Err(format!("unknown concept {c}"));
            }
        }
        for f in self.groups.values().flat_map(|g| &g.fields) {
            if !lexicon.concepts.iter().any(|c| c.field == *f) {
                return Err(format!("no concept has the field {f:?}"));
            }
        }
        for s in &self.gender.systems {
            for g in s.values.iter().flat_map(|v| &v.groups) {
                if !self.groups.contains_key(g) {
                    return Err(format!("unknown group of meanings {g:?}"));
                }
            }
            if !s.values.iter().any(|v| v.gram == s.otherwise) {
                return Err(format!("no gender {}", s.otherwise));
            }
        }
        Ok(())
    }
}

/// `data/grammar.toml`.
/// `[distance]`: how many degrees of distance the demonstratives tell apart.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistanceData {
    /// The demonstrative that only some languages have.
    pub third: ConceptId,
    /// How likely a proto-language is to have it.
    pub three: Probability,
    pub gained_per_millennium: Probability,
    pub lost_per_millennium: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrammarData {
    pub morphology: MorphologyData,
    pub categories: Vec<CategoryData>,
    /// Categories that are drawn after the others and that only languages
    /// with affixes have.
    pub inflections: Vec<CategoryData>,
    /// Meanings that genders and classifiers go by, by name.
    pub groups: BTreeMap<String, MeaningGroup>,
    pub gender: GenderData,
    pub classes: ClassData,
    pub suppletion: Vec<SuppletionData>,
    pub reduplication: Vec<ReduplicationData>,
    pub distance: DistanceData,
    pub syntax: SyntaxData,
    pub constructions: Vec<ConstructionData>,
    pub classifiers: ClassifiersData,
    pub abbreviations: BTreeMap<String, String>,
}
