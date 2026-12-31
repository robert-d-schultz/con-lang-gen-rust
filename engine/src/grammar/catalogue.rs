//! The typed contents of `data/grammar.toml`.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::construction::{ClassifiersData, ConstructionData, Linker};
use super::terms::{Alignment, BasicOrder, Category, Host, MorphType, PolarQuestion};
use crate::lexicon::catalogue::Gram;

use super::syntax::Lever;
use crate::lexicon::catalogue::{Concept, ConceptId, LexiconData};
use crate::lexicon::forms::AffixShape;
use crate::phonology::catalogue::Weighted;
use crate::rng::Probability;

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
    /// The chance that the unmarked value has no overt exponent, where it is
    /// not that of [`MorphologyData::zero_unmarked`].
    #[serde(default)]
    pub zero_unmarked: Option<Probability>,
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

/// `data/grammar.toml`.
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

/// Nouns whose meanings go together, as a gender or a classifier has them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeaningGroup {
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub concepts: Vec<ConceptId>,
}

impl MeaningGroup {
    #[must_use]
    pub fn has(&self, concept: &Concept) -> bool {
        self.concepts.contains(&concept.id) || self.fields.contains(&concept.field)
    }
}

/// One gender of a system in the data.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenderValue {
    pub gram: Gram,
    /// The groups of meanings whose nouns have it.
    #[serde(default)]
    pub groups: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenderSystem {
    pub weight: u32,
    pub values: Vec<GenderValue>,
    pub otherwise: Gram,
}

/// `[gender]` in `data/grammar.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenderData {
    pub p: Probability,
    pub by_ending: Probability,
    pub stray: Probability,
    pub verb_agrees: Probability,
    pub number_agrees: Probability,
    pub systems: Vec<GenderSystem>,
}

/// `[classes]` in `data/grammar.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassData {
    pub fusional: Probability,
    pub agglutinating: Probability,
    pub third: Probability,
    pub by_ending: Probability,
    /// The chance that a class alone beside the main one has the words that
    /// end in a consonant, if the ending tells, and not in a vowel.
    pub by_consonant: Probability,
    /// The part of the words that each class must get by its endings; if one
    /// gets fewer, no ending tells the classes.
    pub least_percent: usize,
    pub share: Vec<Weighted<Probability>>,
    pub own_exponent: Probability,
}

/// Words that may take a stem of another origin for some of their forms.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuppletionData {
    pub host: Host,
    /// The chance that a language has such words.
    pub p: Probability,
    /// How many of them it then has.
    pub words: Vec<Weighted<u32>>,
    /// The words, likeliest first.
    pub concepts: Vec<ConceptId>,
    /// The values the other stem may stand for.
    pub values: Vec<(Category, Gram)>,
}

/// A value that reduplication may express.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReduplicationData {
    pub category: Category,
    pub grams: Vec<Gram>,
    pub p: Probability,
    /// The chance that it is the whole stem that is said twice.
    pub whole: Probability,
}
