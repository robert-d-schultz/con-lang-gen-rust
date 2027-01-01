//! The typed contents of `data/grammar.toml`.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::construction::{ClassifiersData, ConstructionData, Linker};
use super::copula::CopulaData;
use super::degree::{DegreeData, OwnedData};
use super::reflexive::ReflexiveData;
use super::terms::{Alignment, BasicOrder, Category, Host, MorphType, PolarQuestion};
use super::uses::{Use, Uses};
use crate::lexicon::catalogue::Gram;

use super::syntax::{Lever, Syntax};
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

/// A share of the languages, the same for all or one for each order of verb and
/// object.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub enum Share {
    OfAll(Probability),
    ByOrder { ov: Probability, vo: Probability },
}

impl Share {
    /// The share among languages whose object precedes the verb, or does not.
    #[must_use]
    pub const fn given(self, object_first: bool) -> Probability {
        match self {
            Self::OfAll(p) => p,
            Self::ByOrder { ov, .. } if object_first => ov,
            Self::ByOrder { vo, .. } => vo,
        }
    }
}

/// How often the affixes of some categories are suffixes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuffixData {
    /// None for all that no other entry names.
    pub categories: Vec<Category>,
    /// In languages that mostly suffix, and in the others.
    pub suffixing: Share,
    pub otherwise: Share,
}

/// One category in the catalogue.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryData {
    pub name: Category,
    pub pos: Host,
    pub p: Share,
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
    pub suffixed: Vec<SuffixData>,
    pub affix_shapes: Vec<Weighted<AffixShape>>,
    pub particle_shapes: Vec<Weighted<AffixShape>>,
    pub zero_unmarked: Probability,
}

impl MorphologyData {
    /// The chance that a category is marked by suffixes and not prefixes, in a
    /// language that mostly suffixes (`suffixing`) or not.
    #[must_use]
    pub fn suffixes(&self, category: Category, suffixing: bool, syntax: &Syntax) -> Probability {
        // Case comes from adpositions, and stays on their side.
        if category == Category::Case && syntax.is(Lever::Postpositions) {
            return Probability::ALWAYS;
        }
        let mut named = self.suffixed.iter();
        let own = named.find(|s| s.categories.contains(&category));
        let own = own.or_else(|| self.suffixed.iter().find(|s| s.categories.is_empty()));
        own.map_or(Probability::ALWAYS, |s| {
            let share = if suffixing { s.suffixing } else { s.otherwise };
            share.given(syntax.order().is_ov())
        })
    }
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
    pub double_negation: Probability,
    pub second_negators: Vec<Weighted<ConceptId>>,
    pub relativizer_given_relative_first: Probability,
    pub relativizer_otherwise: Probability,
    pub relativizers: Vec<Weighted<ConceptId>>,
    pub complementizer: Probability,
    pub complementizers: Vec<Weighted<ConceptId>>,
    pub purposes: Vec<Weighted<ConceptId>>,
    pub temporals: Vec<Weighted<ConceptId>>,
    pub demonstrative_first_given_adjective_first: Probability,
    pub demonstrative_first_given_noun_first: Probability,
    pub numeral_first_given_adjective_first: Probability,
    pub numeral_first_given_noun_first: Probability,
}

/// What a language is like in the respects that the settings of its levers go
/// by.
#[derive(Clone, Copy, Debug)]
pub struct Traits {
    /// Whether the object precedes the verb.
    pub ov: bool,
    /// Whether verbs agree with their subject.
    pub agreement: bool,
    pub adjective_first: bool,
    /// Whether the demonstrative and the numeral come first, once that is
    /// drawn.
    pub others_first: Option<[bool; 2]>,
}

impl Traits {
    /// Those of a language whose noun phrase is still being drawn.
    #[must_use]
    pub fn drawn(syntax: &Syntax, agreement: bool) -> Self {
        Self {
            others_first: None,
            ..Self::of(syntax, agreement)
        }
    }

    #[must_use]
    pub fn of(syntax: &Syntax, agreement: bool) -> Self {
        let others = [Lever::DemonstrativeFirst, Lever::NumeralFirst];
        Self {
            ov: syntax.order().is_ov(),
            agreement,
            adjective_first: syntax.is(Lever::AdjectiveFirst),
            others_first: Some(others.map(|l| syntax.is(l))),
        }
    }
}

impl SyntaxData {
    /// The share of languages with a lever on, among those like this. The
    /// levers of the clause have no such share: their order does.
    #[must_use]
    pub fn share_on(&self, lever: Lever, like: Traits) -> Probability {
        let Traits { ov, agreement, .. } = like;
        let by_adjective = |if_before, if_after| {
            let share = if like.adjective_first {
                if_before
            } else {
                if_after
            };
            (share, share)
        };
        let (if_ov, if_vo) = match lever {
            Lever::Postpositions => (self.postpositions_given_ov, self.postpositions_given_vo),
            Lever::GenitiveFirst => (self.genitive_first_given_ov, self.genitive_first_given_vo),
            Lever::AdjectiveFirst => {
                let among = |share| self.adjective_first_beside(share, like.others_first);
                (
                    among(self.adjective_first_given_ov),
                    among(self.adjective_first_given_vo),
                )
            }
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
            Lever::DemonstrativeFirst => by_adjective(
                self.demonstrative_first_given_adjective_first,
                self.demonstrative_first_given_noun_first,
            ),
            Lever::NumeralFirst => by_adjective(
                self.numeral_first_given_adjective_first,
                self.numeral_first_given_noun_first,
            ),
            Lever::VerbFinal
            | Lever::VerbFronting
            | Lever::SubjectFinal
            | Lever::ObjectFronting => return Probability::from_ppm(0),
        };
        if ov { if_ov } else { if_vo }
    }

    /// The share of languages with the adjective before the noun, among those
    /// that have the demonstrative and the numeral before it or after it so.
    /// `share` is that among all languages (Bayes' rule).
    fn adjective_first_beside(
        &self,
        share: Probability,
        others_first: Option<[bool; 2]>,
    ) -> Probability {
        let Some([demonstrative, numeral]) = others_first else {
            return share;
        };
        let scale = u128::from(Probability::SCALE);
        let so = |p: Probability, first: bool| {
            let p = u128::from(p.ppm());
            if first { p } else { scale - p }
        };
        let before = so(share, true)
            * so(
                self.demonstrative_first_given_adjective_first,
                demonstrative,
            )
            * so(self.numeral_first_given_adjective_first, numeral);
        let after = so(share, false)
            * so(self.demonstrative_first_given_noun_first, demonstrative)
            * so(self.numeral_first_given_noun_first, numeral);
        let ppm = scale * before / (before + after).max(1);
        Probability::from_ppm(u32::try_from(ppm).unwrap_or(Probability::SCALE))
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
        for (i, c) in self.constructions.iter().enumerate() {
            for (other, _) in c.patterns.iter().filter_map(|p| p.beside) {
                if !self.constructions[..i].iter().any(|b| b.name == other) {
                    return Err(format!("{other:?} must stand before {:?}", c.name));
                }
            }
            for p in c.patterns.iter().flat_map(|p| &p.becomes) {
                if !c.patterns.iter().any(|q| q.pattern == *p) {
                    return Err(format!("{:?} has no pattern {p:?}", c.name));
                }
            }
        }
        self.copula.validate(lexicon)?;
        self.reflexive.validate(lexicon)?;
        self.degree.validate(lexicon)?;
        let suffixed = &self.morphology.suffixed;
        if !suffixed.iter().any(|s| s.categories.is_empty()) {
            return Err("no share of suffixes for the other categories".to_owned());
        }
        let kinds = self.classifiers.kinds.iter().flat_map(|k| &k.groups);
        for g in kinds {
            if !self.groups.contains_key(g) {
                return Err(format!("unknown group of meanings {g:?}"));
            }
        }
        let named = concepts.chain(words).chain(counting).chain(linkers);
        for c in named.chain(&self.owned.except) {
            if lexicon.concept(c).is_none() {
                return Err(format!("unknown concept {c}"));
            }
        }
        let fields = self.groups.values().flat_map(|g| &g.fields);
        for f in fields.chain(&self.owned.fields) {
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
        let whole = self.uses.whole.iter().flat_map(|w| &w.uses);
        for name in whole.chain(&Use::ALL) {
            if self.uses.single.iter().filter(|u| u.name == *name).count() != 1 {
                return Err(format!("the use {name:?} must be described once"));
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
    pub pronouns: PronounData,
    pub classes: ClassData,
    pub suppletion: Vec<SuppletionData>,
    pub reduplication: Vec<ReduplicationData>,
    pub distance: DistanceData,
    pub syntax: SyntaxData,
    pub constructions: Vec<ConstructionData>,
    pub classifiers: ClassifiersData,
    pub copula: CopulaData,
    pub reflexive: ReflexiveData,
    pub degree: DegreeData,
    pub owned: OwnedData,
    pub uses: Uses,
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

/// `[pronouns]` in `data/grammar.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PronounData {
    /// The chance that the verb marks the person of its subject before that
    /// of its object, where both are on the same side.
    pub subject_before_object: Probability,
    /// The chance of a 'we' that takes in the one spoken to beside another.
    pub inclusive: Probability,
    /// The chance that a verb that agrees then tells the two apart.
    pub inclusive_on_verb: Probability,
    /// The chance that a language with gender shows it on 'he'.
    pub gender: Probability,
    /// The chance of a dual in pronouns where nouns have none.
    pub dual_alone: Probability,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;

    /// The share of the adjective by the places of the other two gives back
    /// the share among all languages, and hardly any language puts the
    /// adjective alone before the noun.
    #[test]
    fn the_adjective_goes_with_demonstrative_and_numeral() {
        let data = &Catalogue::load_default().unwrap().grammar.syntax;
        for ov in [true, false] {
            let like = |adjective_first, others_first| Traits {
                ov,
                agreement: false,
                adjective_first,
                others_first,
            };
            let share = |lever, like, on: bool| {
                let p = f64::from(data.share_on(lever, like).ppm()) / 1e6;
                if on { p } else { 1.0 - p }
            };
            let plain = share(Lever::AdjectiveFirst, like(false, None), true);
            let mut total = 0.0;
            for others in [[true, true], [true, false], [false, true], [false, false]] {
                let with = |adjective: bool| {
                    let like = like(adjective, None);
                    share(Lever::DemonstrativeFirst, like, others[0])
                        * share(Lever::NumeralFirst, like, others[1])
                };
                let such = plain * with(true) + (1.0 - plain) * with(false);
                let beside = share(Lever::AdjectiveFirst, like(false, Some(others)), true);
                total += such * beside;
                if others == [false, false] {
                    assert!(beside < 0.02, "{beside}");
                }
            }
            assert!((total - plain).abs() < 1e-4, "{total}, not {plain}");
        }
    }
}
