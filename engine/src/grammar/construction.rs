//! Constructions: the ways a language has of saying what no single word or
//! ending says (docs/parts/grammar.md). Each follows one of a few
//! patterns, some of which need forms that not every language has.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::terms::Category;
use crate::lexicon::catalogue::{AffixUse, ConceptId, Gram};
use crate::phonology::catalogue::{Weighted, pick};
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
    /// "The father gave the son a knife."
    Giving,
    /// "The house burned" and "he burned the house".
    VerbPairs,
    /// "The water is cold."
    Quality,
    /// "The man is a hunter."
    Identity,
    /// How one speaks to somebody with respect.
    Address,
    /// "The woman washed herself."
    Reflexive,
    /// "The man and the woman saw each other."
    Reciprocal,
    /// How kin and parts of the body go with the one who has them.
    Owned,
    /// "The man and the woman came and sat."
    Joining,
    /// "The water is very cold."
    Degree,
    /// "The water is too cold."
    Excess,
    /// Which objects the verb agrees with.
    ObjectIndexing,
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
    /// Gave a knife to the son: with the dative, or like a goal.
    RecipientMarked,
    /// Gave the son a knife, both of them bare objects.
    TwoObjects,
    /// Gave the son with a knife.
    RecipientAsObject,
    /// The house burned, he burned-CAUS the house.
    Causative,
    /// The house burned-PASS, he burned the house.
    Anticausative,
    /// The same verb in both, as in English.
    Labile,
    /// Two verbs that have nothing to do with each other.
    TwoRoots,
    /// The water colds: an adjective used as a verb.
    AsVerb,
    /// The water colds, but the water is good: all but a few common
    /// adjectives are used as verbs.
    SomeAsVerbs,
    /// In the same way as a noun.
    AsNoun,
    /// The man was a hunter, but the man a hunter: no copula in the present.
    NotInPresent,
    /// The man a hunter, whenever it is.
    Never,
    /// 'You', as to anybody.
    PlainYou,
    /// The 'you' of several people.
    PluralYou,
    /// 'They'.
    PoliteThey,
    /// 'The lord', in place of a pronoun.
    Title,
    /// With a form of the verb.
    OnVerb,
    /// Washed self, or washed body: a noun without a possessor, as if it were
    /// a pronoun.
    OwnWord,
    /// Washed her body.
    PossessedNoun,
    /// Saw other.
    OtherWord,
    /// As if they did it to themselves.
    AsReflexive,
    /// The man saw the woman, and the woman saw the man.
    TwoClauses,
    /// Like any other noun.
    Alike,
    /// The possessor stands beside them without the genitive.
    Unmarked,
    /// They always have a possessor.
    MustHave,
    /// One word for clauses and nouns.
    SameWord,
    /// The man with the woman came, and sat.
    WithForNouns,
    /// The man the woman came, sat.
    Juxtaposed,
    /// Big cold.
    DegreeWord,
    /// Cold cold.
    Repeated,
    /// Very cold.
    AsVery,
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

/// A word that sorts things by kind and stands with a number or another
/// word of the noun phrase: 'two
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
    /// Whether a language that comes to have what it needs takes to it at
    /// once.
    #[serde(default)]
    pub always: bool,
    /// A value the grammar must have for it.
    #[serde(default)]
    pub needs: Option<(Category, Gram)>,
    /// A value it must not have.
    #[serde(default)]
    pub without: Option<(Category, Gram)>,
    /// A value whose marker must be heard.
    #[serde(default)]
    pub heard: Option<(Category, Gram)>,
    /// A use for which the language must have a derivational affix.
    #[serde(default)]
    pub affix: Option<AffixUse>,
    /// Whether it needs words that not every language has.
    #[serde(default)]
    pub words: bool,
    /// A pattern that another construction must follow for it.
    #[serde(default)]
    pub beside: Option<(Construction, Pattern)>,
    /// What it turns into.
    #[serde(default)]
    pub becomes: Vec<Pattern>,
}

/// What a language has that a pattern may need.
#[derive(Clone, Copy)]
pub struct Available<'a> {
    /// Whether the grammar has a value.
    pub has: &'a dyn Fn(Category, &Gram) -> bool,
    /// Whether the marker of a value can be heard.
    pub heard: &'a dyn Fn(Category, &Gram) -> bool,
    /// Whether a derivational affix has a use.
    pub affix: &'a dyn Fn(AffixUse) -> bool,
    /// Whether the lexicon has the words that only some patterns need.
    pub words: bool,
}

/// `[[constructions]]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstructionData {
    pub name: Construction,
    /// The chance that a branch weighs taking to another pattern.
    pub per_millennium: Probability,
    /// Whether its changes are drawn apart from those of the rest of the
    /// grammar, which then do not hang on them.
    #[serde(default)]
    pub apart: bool,
    pub patterns: Vec<PatternData>,
}

impl ConstructionData {
    /// The patterns that a grammar with these values can follow, if its other
    /// constructions follow these.
    pub fn open(
        &self,
        means: &Available<'_>,
        others: &BTreeMap<Construction, Pattern>,
    ) -> Vec<&PatternData> {
        let has = means.has;
        let able = |p: &&PatternData| {
            p.affix.is_none_or(means.affix)
                && (means.words || !p.words)
                && p.needs.as_ref().is_none_or(|(c, g)| has(*c, g))
                && p.heard.as_ref().is_none_or(|(c, g)| (means.heard)(*c, g))
                && !p.without.as_ref().is_some_and(|(c, g)| has(*c, g))
                && p.beside.is_none_or(|(c, q)| others.get(&c) == Some(&q))
        };
        self.patterns.iter().filter(able).collect()
    }

    /// The chance per thousand years that a language gives up the pattern
    /// `from` for one of `to`, all of them `open`. It is the chance that it
    /// weighs a change, times their part of the weight of all, so that each
    /// pattern is reached as often as it is left when the languages stand to
    /// each other as the weights do.
    #[must_use]
    pub fn leaves(&self, open: &[&PatternData], to: &[&PatternData]) -> Probability {
        let sum = |of: &[&PatternData]| of.iter().map(|p| u64::from(p.weight)).sum::<u64>();
        self.per_millennium.scaled(sum(to), sum(open).max(1))
    }

    /// Draws one of the open patterns.
    pub fn draw(
        &self,
        means: &Available<'_>,
        others: &BTreeMap<Construction, Pattern>,
        rng: &mut Stream,
    ) -> Option<Pattern> {
        let open = self.open(means, others);
        rng.choose_weighted(&open, |p| p.weight).map(|p| p.pattern)
    }
}

/// `[classifiers]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassifiersData {
    /// The chance in a language without gender.
    pub p: Probability,
    /// How many tiers of kinds it tells apart.
    pub depth: Vec<Weighted<u8>>,
    /// The chance of each kind of those tiers.
    pub each: Probability,
    /// The words for the one that counts all the rest.
    pub general: Vec<ConceptId>,
    pub kinds: Vec<ClassifierKind>,
}

/// One kind of things to be counted.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassifierKind {
    /// 1 for people and animals, 2 for shapes, 3 for what things are for.
    pub tier: u8,
    pub groups: Vec<String>,
    pub concepts: Vec<ConceptId>,
}

/// Draws the pattern of every construction. Each has a stream of its own.
pub(super) fn draw_constructions(
    data: &[ConstructionData],
    means: &Available<'_>,
    stream: &dyn Fn(&str) -> Stream,
) -> BTreeMap<Construction, Pattern> {
    let mut out = BTreeMap::new();
    for c in data {
        let mut rng = stream(&format!("grammar/constructions/{:?}", c.name));
        if let Some(pattern) = c.draw(means, &out, &mut rng) {
            out.insert(c.name, pattern);
        }
    }
    out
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
    let depth = pick(rng, &data.depth).unwrap_or(0);
    for kind in data.kinds.iter().filter(|k| k.tier <= depth) {
        if rng.chance(data.each) {
            add(&kind.concepts, &kind.groups, rng);
        }
    }
    add(&data.general, &[], rng);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    /// The constructions that let every pattern be open (`true`) or none that
    /// needs another beside it.
    fn others(data: &ConstructionData, able: bool) -> BTreeMap<Construction, Pattern> {
        let beside = data.patterns.iter().filter_map(|p| p.beside);
        beside.filter(|_| able).collect()
    }

    /// Patterns are drawn as often as their weights say, and never one that
    /// needs a form the grammar lacks.
    #[test]
    fn patterns_follow_their_weights() {
        const DRAWS: u32 = 20_000;
        let cat = Catalogue::load_default().unwrap();
        for data in &cat.grammar.constructions {
            for able in [true, false] {
                let means = Available {
                    has: &|_, _| able,
                    heard: &|_, _| able,
                    affix: &|_| able,
                    words: able,
                };
                let others = others(data, able);
                let open = data.open(&means, &others);
                let total: u32 = open.iter().map(|p| p.weight).sum();
                let mut rng = Stream::derive(Seed(1), "test", &format!("{:?}", data.name));
                let mut counts: BTreeMap<Pattern, u32> = BTreeMap::new();
                for _ in 0..DRAWS {
                    if let Some(p) = data.draw(&means, &others, &mut rng) {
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

    /// Where change leads to in the long run is what the weights say, with all
    /// forms and without them: every step can be taken back, and each pattern
    /// can be reached from the others.
    #[test]
    fn change_keeps_to_the_weights() {
        let cat = Catalogue::load_default().unwrap();
        for data in &cat.grammar.constructions {
            for able in [true, false] {
                let means = Available {
                    has: &|_, _| able,
                    heard: &|_, _| able,
                    affix: &|_| able,
                    words: able,
                };
                let open = data.open(&means, &others(data, able));
                let total: u32 = open.iter().map(|p| p.weight).sum();
                // One that is always chosen where it can be is never left.
                if open.iter().any(|p| p.weight * 100 > total * 99) {
                    continue;
                }
                let n = open.len();
                let turns = |i: usize, j: usize| open[i].becomes.contains(&open[j].pattern);
                let mut shares = vec![0.0; n];
                if let Some(first) = shares.first_mut() {
                    *first = 1.0;
                }
                for _ in 0..3_000 {
                    let mut next = shares.clone();
                    for i in 0..n {
                        let to: Vec<&PatternData> =
                            (0..n).filter(|&j| turns(i, j)).map(|j| open[j]).collect();
                        let all: u32 = to.iter().map(|p| p.weight).sum();
                        let leaves = f64::from(data.leaves(&open, &to).ppm()) / 1e6;
                        for j in (0..n).filter(|&j| turns(i, j)) {
                            let part = f64::from(open[j].weight) / f64::from(all);
                            let moved = shares[i] * leaves * part;
                            next[i] -= moved;
                            next[j] += moved;
                        }
                    }
                    shares = next;
                }
                for (p, share) in open.iter().zip(shares) {
                    let expected = f64::from(p.weight) / f64::from(total);
                    let name = (data.name, p.pattern);
                    assert!(
                        (share - expected).abs() < 0.01,
                        "{name:?}: {share}, not {expected}"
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
