//! Constructions: the ways a language has of saying what no single word or
//! ending says (DESIGN.md "M13 as built"). Each follows one of a few
//! patterns, some of which need forms that not every language has.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{Category, Gram};
use super::syntax::Syntax;
use crate::lexicon::catalogue::ConceptId;
use crate::rng::{Probability, Stream};

/// Something that languages say in different ways.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Construction {
    /// "The bear is bigger than the wolf."
    Comparison,
    /// "The man has a dog."
    Possession,
    /// "There is a dog in the house."
    Existence,
    /// "The man took the spear and killed the bear."
    Chaining,
    /// Which objects take the accusative.
    ObjectMarking,
    /// "It was the wolf that the man killed."
    Focus,
    /// "Do not eat the meat!"
    Prohibition,
    /// "The child wants to sleep."
    Wanting,
    /// "The woman came to see the child."
    Purpose,
    /// Whether a noun after a number is plural.
    CountedNoun,
}

/// A way to say one of them.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Pattern {
    /// Big from the wolf: the standard as a place.
    FromStandard,
    /// Is big, exceeds the wolf.
    Exceed,
    /// The bear is big, the wolf is not big.
    Contrast,
    /// Big than the wolf, with a word of its own.
    ThanWord,
    /// With a verb like English *have*.
    Have,
    /// To the man is a dog.
    AtPossessor,
    /// The man's dog is.
    PossessorOf,
    /// The man, a dog is.
    PossessorTopic,
    /// The man is with a dog.
    WithPossessed,
    /// With the copula.
    Be,
    /// With a verb of posture, such as *sit* or *stand*.
    Posture,
    /// Clauses joined by 'and'.
    Coordination,
    /// All verbs but the last are participles.
    Converb,
    /// Verbs one after the other, with nothing between.
    Serial,
    /// Every object.
    Every,
    /// Only objects that are definite.
    Definite,
    /// Only objects that are people or animals.
    Animate,
    /// Moved to the front of the clause.
    Fronted,
    /// Said to be the one that a relative clause is about.
    Cleft,
    /// Where it always stands; only the voice marks it.
    InPlace,
    /// The imperative, negated.
    NegatedImperative,
    /// A form of the verb for nothing else.
    OwnForm,
    /// "You do not eat."
    NegatedStatement,
    /// With a verbal noun.
    VerbalNoun,
    /// With a clause of its own, and the word that introduces it.
    Clause,
    /// With the bare verb.
    BareVerb,
    Plural,
    Singular,
}

/// A word that introduces a kind of clause.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Linker {
    Relativizer,
    Complementizer,
    /// 'In order that'.
    Purpose,
    /// 'When'.
    Temporal,
}

impl Linker {
    /// Its gloss.
    #[must_use]
    pub const fn gloss(self) -> &'static str {
        match self {
            Self::Relativizer => "REL",
            Self::Complementizer => "COMP",
            Self::Purpose => "PURP",
            Self::Temporal => "TEMP",
        }
    }
}

/// A word that stands with a number when things of one kind are counted: 'two
/// tail dog'.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Classifier {
    /// The concept whose word it is.
    pub concept: ConceptId,
    /// The groups of meanings it counts; none for the one that counts all
    /// the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
}

/// A pattern of a construction in `data/grammar.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternData {
    pub pattern: Pattern,
    pub weight: u32,
    /// A value the grammar must have for it.
    #[serde(default)]
    pub needs: Option<(Category, Gram)>,
    /// What it turns into.
    #[serde(default)]
    pub becomes: Vec<Pattern>,
}

/// `[[constructions]]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstructionData {
    pub name: Construction,
    /// The chance that a branch takes to another pattern.
    pub per_millennium: Probability,
    pub patterns: Vec<PatternData>,
}

impl ConstructionData {
    /// The patterns that a grammar with these values can follow.
    pub fn open(&self, has: &dyn Fn(Category, &Gram) -> bool) -> Vec<&PatternData> {
        let able = |p: &&PatternData| p.needs.as_ref().is_none_or(|(c, g)| has(*c, g));
        self.patterns.iter().filter(able).collect()
    }

    /// Draws one of the open patterns.
    pub fn draw(&self, has: &dyn Fn(Category, &Gram) -> bool, rng: &mut Stream) -> Option<Pattern> {
        let open = self.open(has);
        rng.choose_weighted(&open, |p| p.weight).map(|p| p.pattern)
    }
}

/// `[classifiers]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassifiersData {
    /// The chance in a language without gender.
    pub p: Probability,
    /// The chance of each kind beside the one for all the rest.
    pub each: Probability,
    /// The words for the one that counts all the rest.
    pub general: Vec<ConceptId>,
    pub kinds: Vec<ClassifierKind>,
}

/// One kind of things to be counted.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassifierKind {
    pub groups: Vec<String>,
    pub concepts: Vec<ConceptId>,
}

/// Draws the pattern of every construction. Each has a stream of its own.
pub(super) fn draw_constructions(
    data: &[ConstructionData],
    has: &dyn Fn(Category, &Gram) -> bool,
    stream: &dyn Fn(&str) -> Stream,
) -> BTreeMap<Construction, Pattern> {
    let one = |c: &ConstructionData| {
        let mut rng = stream(&format!("grammar/constructions/{:?}", c.name));
        Some((c.name, c.draw(has, &mut rng)?))
    };
    data.iter().filter_map(one).collect()
}

/// Draws the classifiers of a language without gender.
pub(super) fn draw_classifiers(data: &ClassifiersData, rng: &mut Stream) -> Vec<Classifier> {
    if !rng.chance(data.p) {
        return Vec::new();
    }
    let mut out: Vec<Classifier> = Vec::new();
    let mut add = |concepts: &[ConceptId], groups: &[String], rng: &mut Stream| {
        let free = |c: &&ConceptId| out.iter().all(|x| x.concept != **c);
        let free: Vec<&ConceptId> = concepts.iter().filter(free).collect();
        if let Some(concept) = rng.choose(&free) {
            out.push(Classifier {
                concept: (*concept).clone(),
                groups: groups.to_vec(),
            });
        }
    };
    for kind in &data.kinds {
        if rng.chance(data.each) {
            add(&kind.concepts, &kind.groups, rng);
        }
    }
    add(&data.general, &[], rng);
    out
}

impl Syntax {
    /// The pattern a construction follows.
    #[must_use]
    pub fn pattern(&self, c: Construction) -> Option<Pattern> {
        self.constructions.get(&c).copied()
    }

    /// The concept whose word introduces a kind of clause, if one does.
    #[must_use]
    pub const fn linker(&self, l: Linker) -> Option<&ConceptId> {
        match l {
            Linker::Relativizer => self.relativizer.as_ref(),
            Linker::Complementizer => self.complementizer.as_ref(),
            Linker::Purpose => self.purpose.as_ref(),
            Linker::Temporal => self.temporal.as_ref(),
        }
    }

    pub fn set_linker(&mut self, l: Linker, word: Option<ConceptId>) {
        match l {
            Linker::Relativizer => self.relativizer = word,
            Linker::Complementizer => self.complementizer = word,
            Linker::Purpose => self.purpose = word,
            Linker::Temporal => self.temporal = word,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    /// Patterns are drawn as often as their weights say, and never one that
    /// needs a form the grammar lacks.
    #[test]
    fn patterns_follow_their_weights() {
        const DRAWS: u32 = 20_000;
        let cat = Catalogue::load_default().unwrap();
        for data in &cat.grammar.constructions {
            for able in [true, false] {
                let has = |_: Category, _: &Gram| able;
                let open = data.open(&has);
                let total: u32 = open.iter().map(|p| p.weight).sum();
                let mut rng = Stream::derive(Seed(1), "test", &format!("{:?}", data.name));
                let mut counts: BTreeMap<Pattern, u32> = BTreeMap::new();
                for _ in 0..DRAWS {
                    if let Some(p) = data.draw(&has, &mut rng) {
                        *counts.entry(p).or_default() += 1;
                    }
                }
                assert!(counts.keys().all(|p| open.iter().any(|o| o.pattern == *p)));
                for p in open {
                    let drawn = counts.get(&p.pattern).copied().unwrap_or_default();
                    let expected = DRAWS * p.weight / total;
                    let off = drawn.abs_diff(expected);
                    assert!(
                        off <= DRAWS / 50,
                        "{:?}: {drawn}, not {expected}",
                        p.pattern
                    );
                }
            }
        }
    }

    /// The classifier for all the rest is always there, last, and no word
    /// serves twice.
    #[test]
    fn classifiers_count_everything() {
        let cat = Catalogue::load_default().unwrap();
        let data = &cat.grammar.classifiers;
        let mut some = 0;
        let mut rng = Stream::derive(Seed(1), "test", "classifiers");
        for _ in 0..2_000 {
            let drawn = draw_classifiers(data, &mut rng);
            let Some((last, rest)) = drawn.split_last() else {
                continue;
            };
            some += 1;
            assert!(last.groups.is_empty());
            assert!(rest.iter().all(|c| !c.groups.is_empty()));
            let words: std::collections::BTreeSet<_> = drawn.iter().map(|c| &c.concept).collect();
            assert_eq!(words.len(), drawn.len());
        }
        assert!((100..1_900).contains(&some), "{some}");
    }
}
