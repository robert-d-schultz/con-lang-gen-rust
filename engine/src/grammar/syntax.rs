//! Syntax: a small generative core (docs/parts/grammar.md). A clause is a
//! phrase-structure tree, and a few two-way levers decide how it is spelled
//! out. The basic order is read off the tree, never stored.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::construction::{Classifier, Construction, Linker, Pattern};
use super::copula::Copula;
use super::functions::{Auxiliary, ClassifierUse, Flavour, Force, ModalRange};
use super::terms::{Alignment, BasicOrder, PolarQuestion};
use crate::lexicon::catalogue::ConceptId;
use crate::phonology::word::Word;

/// A two-way choice in how structure is spelled out.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Lever {
    /// The verb follows its object within the verb phrase.
    VerbFinal,
    /// The verb moves to the front of the clause.
    VerbFronting,
    /// The subject follows the verb phrase.
    SubjectFinal,
    /// The object moves to the front of the clause.
    ObjectFronting,
    /// The adposition follows its noun phrase.
    Postpositions,
    GenitiveFirst,
    AdjectiveFirst,
    RelativeFirst,
    /// Content-question words move to the front of the clause.
    WhInitial,
    NegationBeforeVerb,
    /// The question particle ends the clause; only where there is one.
    QuestionParticleFinal,
    /// Subject pronouns may be left out.
    ProDrop,
    DemonstrativeFirst,
    /// Numbers, and words such as 'many', stand before the noun.
    NumeralFirst,
}

impl Lever {
    pub const ALL: [Self; 14] = [
        Self::VerbFinal,
        Self::VerbFronting,
        Self::SubjectFinal,
        Self::ObjectFronting,
        Self::Postpositions,
        Self::GenitiveFirst,
        Self::AdjectiveFirst,
        Self::RelativeFirst,
        Self::WhInitial,
        Self::NegationBeforeVerb,
        Self::QuestionParticleFinal,
        Self::ProDrop,
        Self::DemonstrativeFirst,
        Self::NumeralFirst,
    ];

    /// The levers that decide the order of subject, object and verb.
    pub const CLAUSE: [Self; 4] = [
        Self::VerbFinal,
        Self::VerbFronting,
        Self::SubjectFinal,
        Self::ObjectFronting,
    ];

    /// Whether the lever decides the order of subject, object and verb.
    #[must_use]
    pub fn is_clausal(self) -> bool {
        Self::CLAUSE.contains(&self)
    }
}

/// A corner of the grammar where a lever can be set apart from the rest.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Niche {
    Subordinate,
    Question,
    /// With a pronoun as object.
    PronounObject,
    /// With a topical object.
    Topic,
    /// Under emphasis.
    Emphasis,
    /// With a pronoun as possessor.
    PronounPossessor,
    /// A few common adjectives.
    CommonAdjective,
    /// Adpositions recently made from nouns and verbs.
    NewAdposition,
    /// A few old adpositions.
    OldAdposition,
    /// Long relative clauses.
    LongModifier,
    Prohibition,
    /// Where the subject is that of the clause before.
    SameSubject,
    /// With the numbers one and two.
    LowNumber,
}

/// A competing setting of a lever, the opposite of its main one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Rival {
    /// Where it arose.
    pub niche: Niche,
    /// Its share of use, in percent.
    pub share: u8,
}

/// How a lever is set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Setting {
    pub value: bool,
    /// The niches set the other way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exceptions: Vec<Niche>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rival: Option<Rival>,
}

impl From<bool> for Setting {
    fn from(value: bool) -> Self {
        Self {
            value,
            exceptions: Vec::new(),
            rival: None,
        }
    }
}

/// Word-order and clause-structure parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Syntax {
    /// The basic order, read off the clause that the levers give: here for
    /// readers of the record, and kept in step by every change of a lever.
    order: BasicOrder,
    levers: BTreeMap<Lever, Setting>,
    pub alignment: Alignment,
    pub polar_question: PolarQuestion,
    /// The question particle, if questions use one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_particle: Option<Word>,
    /// The concept whose word negates, where that is no longer the word for
    /// 'not' and no affix either.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub negator: Option<ConceptId>,
    /// The concept whose word is said beside the negator, on the other side of
    /// the verb, where negation has two parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_negator: Option<ConceptId>,
    /// The concept whose word introduces relative clauses, if one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relativizer: Option<ConceptId>,
    /// The concept whose word introduces complement clauses, if one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complementizer: Option<ConceptId>,
    /// The concept whose word introduces clauses of purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<ConceptId>,
    /// The concept whose word introduces clauses of time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temporal: Option<ConceptId>,
    /// The pattern each construction follows.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub constructions: BTreeMap<Construction, Pattern>,
    /// The classifiers, the one for all the rest last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classifiers: Vec<Classifier>,
    /// What they stand with; empty where there are none.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub classifier_uses: BTreeSet<ClassifierUse>,
    /// Whether an article is also said beside a demonstrative or a possessor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub article_stacks: bool,
    /// The verbs that mark possibility and necessity. Particles and affixes
    /// that do are values of the verb's modality.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modals: Vec<Auxiliary>,
    /// The copula, if there is one in any tense.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copula: Option<Copula>,
    /// The concept whose word stands for oneself as an object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflexive: Option<ConceptId>,
    /// The concept whose word is used for 'very'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degree: Option<ConceptId>,
}

/// What a word does in a clause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Subject,
    Object,
    Verb,
}

/// A node of a clause's phrase-structure tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Phrase(Phrase, Vec<Node>),
    Word(Role),
    /// The place a fronted constituent moved from, which is silent.
    Trace(Role),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phrase {
    Clause,
    VerbPhrase,
}

impl Node {
    /// The words in the order they are said.
    #[must_use]
    pub fn words(&self) -> Vec<Role> {
        match self {
            Self::Phrase(_, children) => children.iter().flat_map(Self::words).collect(),
            Self::Word(r) => vec![*r],
            Self::Trace(_) => Vec::new(),
        }
    }

    /// Moves the word with `role` to the front of a clause of its own.
    fn front(self, role: Role) -> Self {
        fn leave_trace(node: Node, role: Role) -> Node {
            match node {
                Node::Word(r) if r == role => Node::Trace(r),
                Node::Phrase(p, children) => Node::Phrase(
                    p,
                    children.into_iter().map(|c| leave_trace(c, role)).collect(),
                ),
                other => other,
            }
        }
        Self::Phrase(
            Phrase::Clause,
            vec![Self::Word(role), leave_trace(self, role)],
        )
    }
}

/// The clausal levers behind an order: verb-final, verb fronting, final
/// subject, object fronting. No order needs more than one of the last three.
const fn clause_levers(order: BasicOrder) -> [bool; 4] {
    match order {
        BasicOrder::Sov => [true, false, false, false],
        BasicOrder::Svo => [false, false, false, false],
        BasicOrder::Vso => [false, true, false, false],
        BasicOrder::Vos => [false, false, true, false],
        BasicOrder::Ovs => [true, false, true, false],
        BasicOrder::Osv => [true, false, false, true],
    }
}

/// The tree of a transitive clause under the given clausal levers.
fn clause([verb_final, verb_fronting, subject_final, object_fronting]: [bool; 4]) -> Node {
    let word = Node::Word;
    let vp = if verb_final {
        vec![word(Role::Object), word(Role::Verb)]
    } else {
        vec![word(Role::Verb), word(Role::Object)]
    };
    let vp = Node::Phrase(Phrase::VerbPhrase, vp);
    let mut tree = Node::Phrase(
        Phrase::Clause,
        if subject_final {
            vec![vp, word(Role::Subject)]
        } else {
            vec![word(Role::Subject), vp]
        },
    );
    if object_fronting {
        tree = tree.front(Role::Object);
    }
    if verb_fronting {
        tree = tree.front(Role::Verb);
    }
    tree
}

fn order_of(tree: &Node) -> BasicOrder {
    match tree.words().as_slice() {
        [Role::Subject, Role::Verb, _] => BasicOrder::Svo,
        [Role::Verb, Role::Subject, _] => BasicOrder::Vso,
        [Role::Verb, Role::Object, _] => BasicOrder::Vos,
        [Role::Object, Role::Verb, _] => BasicOrder::Ovs,
        [Role::Object, Role::Subject, _] => BasicOrder::Osv,
        _ => BasicOrder::Sov,
    }
}

impl Syntax {
    /// A syntax with the levers of a basic order and no others.
    #[must_use]
    pub fn new(order: BasicOrder, alignment: Alignment, polar_question: PolarQuestion) -> Self {
        Self {
            order,
            levers: Lever::CLAUSE
                .into_iter()
                .zip(clause_levers(order).map(Setting::from))
                .collect(),
            alignment,
            polar_question,
            question_particle: None,
            negator: None,
            second_negator: None,
            relativizer: None,
            complementizer: None,
            purpose: None,
            temporal: None,
            constructions: BTreeMap::new(),
            classifiers: Vec::new(),
            classifier_uses: BTreeSet::new(),
            article_stacks: false,
            modals: Vec::new(),
            copula: None,
            reflexive: None,
            degree: None,
        }
    }

    /// Sets a lever everywhere, dropping its exceptions and any rival.
    pub fn set(&mut self, lever: Lever, value: bool) {
        self.levers.insert(lever, value.into());
        self.order = order_of(&self.clause());
    }

    /// The levers the language has, with their settings.
    #[must_use]
    pub fn levers(&self) -> &BTreeMap<Lever, Setting> {
        &self.levers
    }

    /// Changes a lever's setting, if the language has the lever.
    pub fn adjust(&mut self, lever: Lever, change: impl FnOnce(&mut Setting)) {
        if let Some(s) = self.levers.get_mut(&lever) {
            change(s);
        }
        self.order = order_of(&self.clause());
    }

    /// A lever's main setting; one the language lacks counts as off.
    #[must_use]
    pub fn is(&self, lever: Lever) -> bool {
        self.levers.get(&lever).is_some_and(|s| s.value)
    }

    /// A lever's setting in a niche.
    #[must_use]
    pub fn is_in(&self, lever: Lever, niche: Niche) -> bool {
        self.levers
            .get(&lever)
            .is_some_and(|s| s.value != s.exceptions.contains(&niche))
    }

    /// A lever's setting in a clause that is in all of these niches at once:
    /// the other way from its main one if it is an exception in any of them,
    /// or a rival setting arose there.
    #[must_use]
    pub fn is_among(&self, lever: Lever, niches: &[Niche]) -> bool {
        self.levers.get(&lever).is_some_and(|s| {
            let apart = |n: &Niche| {
                s.exceptions.contains(n) || s.rival.as_ref().is_some_and(|r| r.niche == *n)
            };
            s.value != niches.iter().any(apart)
        })
    }

    /// The tree of a transitive clause that is in all of these niches.
    #[must_use]
    pub fn clause_among(&self, niches: &[Niche]) -> Node {
        clause(Lever::CLAUSE.map(|l| self.is_among(l, niches)))
    }

    /// The tree of a plain transitive clause.
    #[must_use]
    pub fn clause(&self) -> Node {
        clause(Lever::CLAUSE.map(|l| self.is(l)))
    }

    /// The basic order of subject, object and verb.
    #[must_use]
    pub fn order(&self) -> BasicOrder {
        self.order
    }

    /// The order in a niche.
    #[must_use]
    pub fn order_in(&self, niche: Niche) -> BasicOrder {
        order_of(&clause(Lever::CLAUSE.map(|l| self.is_in(l, niche))))
    }

    /// The basic order with one lever set the other way, if the language
    /// could shift to it: `None` for a lever that decides no order, or a
    /// combination of movements that would only restate another order.
    #[must_use]
    pub fn order_with(&self, lever: Lever) -> Option<BasicOrder> {
        if !lever.is_clausal() {
            return None;
        }
        let set = Lever::CLAUSE.map(|l| self.is(l) != (l == lever));
        let order = order_of(&clause(set));
        (clause_levers(order) == set).then_some(order)
    }
}

impl Syntax {
    /// The pattern a construction follows.
    #[must_use]
    pub fn pattern(&self, c: Construction) -> Option<Pattern> {
        self.constructions.get(&c).copied()
    }

    /// The verb that marks this kind of possibility or necessity, if one does.
    #[must_use]
    pub fn auxiliary(&self, force: Force, flavour: Flavour) -> Option<&Auxiliary> {
        let covers = |r: ModalRange| r.covers(force, flavour);
        let mut all = self.modals.iter();
        all.find(|m| ModalRange::of(&m.gram).is_some_and(covers))
    }

    /// Whether classifiers have this use.
    #[must_use]
    pub fn classifies(&self, u: ClassifierUse) -> bool {
        self.classifier_uses.contains(&u)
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

    const ORDERS: [BasicOrder; 6] = [
        BasicOrder::Sov,
        BasicOrder::Svo,
        BasicOrder::Vso,
        BasicOrder::Vos,
        BasicOrder::Ovs,
        BasicOrder::Osv,
    ];

    fn syntax(order: BasicOrder) -> Syntax {
        Syntax::new(order, Alignment::Neutral, PolarQuestion::Intonation)
    }

    #[test]
    fn every_order_follows_from_its_levers() {
        for order in ORDERS {
            assert_eq!(syntax(order).order(), order);
        }
    }

    #[test]
    fn every_order_can_be_reached_by_single_shifts() {
        let mut seen = vec![BasicOrder::Sov];
        let mut at = 0;
        while let Some(&order) = seen.get(at) {
            for l in Lever::CLAUSE {
                if let Some(next) = syntax(order).order_with(l) {
                    // A shift can be undone by the same lever.
                    assert_eq!(syntax(next).order_with(l), Some(order));
                    if !seen.contains(&next) {
                        seen.push(next);
                    }
                }
            }
            at += 1;
        }
        assert_eq!(seen.len(), ORDERS.len());
    }

    #[test]
    fn a_fronted_verb_leaves_a_trace() {
        let tree = syntax(BasicOrder::Vso).clause();
        let Node::Phrase(Phrase::Clause, children) = &tree else {
            panic!("a clause");
        };
        assert_eq!(children[0], Node::Word(Role::Verb));
        assert_eq!(tree.words(), [Role::Verb, Role::Subject, Role::Object]);
        assert!(format!("{tree:?}").contains("Trace(Verb)"));
    }

    #[test]
    fn a_rival_rules_the_niche_it_arose_in() {
        let mut s = syntax(BasicOrder::Svo);
        let rival = Rival {
            niche: Niche::Question,
            share: 20,
        };
        s.adjust(Lever::VerbFinal, |l| l.rival = Some(rival));
        let order = |niches: &[Niche]| order_of(&s.clause_among(niches));
        assert_eq!(order(&[]), BasicOrder::Svo);
        assert_eq!(order(&[Niche::Topic]), BasicOrder::Svo);
        assert_eq!(order(&[Niche::Topic, Niche::Question]), BasicOrder::Sov);
    }

    #[test]
    fn a_niche_can_keep_another_order() {
        let mut s = syntax(BasicOrder::Svo);
        s.adjust(Lever::VerbFinal, |l| l.exceptions.push(Niche::Subordinate));
        assert_eq!(s.order(), BasicOrder::Svo);
        assert_eq!(s.order_in(Niche::Subordinate), BasicOrder::Sov);
        assert_eq!(s.order_in(Niche::Question), BasicOrder::Svo);
    }
}
