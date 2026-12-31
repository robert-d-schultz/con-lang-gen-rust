//! What contact did to the languages: who met whom and what came of it, and
//! a feature that spread from neighbour to neighbour.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::Lever;
use conlang_engine::history::{GrammarEvent, Trigger};
use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::world::Relation;
use serde::Serialize;

use crate::grammar_view;
use crate::history_view::loans;

/// A contact and what the borrower had from it.
#[derive(Debug, Serialize)]
pub struct ContactView {
    /// When it began: that of a people with its rulers, by the conquest.
    pub date_bp: u32,
    /// When the influence of the rulers began, if that was before.
    pub influence_bp: Option<u32>,
    pub borrower: String,
    pub lender: String,
    /// Whether the lender's language is of another family.
    pub outside: bool,
    pub dominant: bool,
    /// Whether the lender's people ruled the borrowers.
    pub ruled: bool,
    /// How many of the borrower's words came by it, out of how many.
    pub words: usize,
    pub vocabulary: usize,
    /// The sound laws the borrower had after the lender.
    pub laws: usize,
    /// The settings of the syntax that arose under the lender's influence.
    pub settings: usize,
}

/// One language getting a feature from another.
#[derive(Debug, Serialize)]
pub struct Passage {
    pub date_bp: u32,
    pub to: String,
    pub from: String,
}

/// A feature that spread by contact.
#[derive(Debug, Serialize)]
pub struct AreaView {
    /// `law` or `setting`.
    pub kind: &'static str,
    /// The law's name, or the setting as a noun phrase.
    pub feature: String,
    pub passages: Vec<Passage>,
    /// The attested languages that have it, and those that do not.
    pub with: Vec<String>,
    pub without: Vec<String>,
    /// The node ids of those that have it, for the map.
    #[serde(skip)]
    pub ids: BTreeSet<String>,
}

/// Every contact, in the order of time.
#[must_use]
pub fn contacts(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<ContactView> {
    let mut out = Vec::new();
    for node in record.root.nodes() {
        let Some(history) = &node.history else {
            continue;
        };
        for m in record.world.meetings(&node.id) {
            let laws = history.sound_changes.iter();
            let settings = history.grammar_changes.iter();
            out.push(ContactView {
                date_bp: m.conquest_bp.unwrap_or(m.date_bp),
                influence_bp: m
                    .conquest_bp
                    .and_then(|d| (d < m.date_bp).then_some(m.date_bp)),
                borrower: name_of(&node.id),
                lender: name_of(m.lender),
                outside: record.world.is_outside(m.lender),
                dominant: m.relation == Relation::Dominance,
                ruled: m.relation == Relation::Rule,
                words: loans(node).filter(|(from, _)| *from == m.lender).count(),
                vocabulary: node.language.lexicon.lexemes.len(),
                laws: laws
                    .filter(|c| c.trigger.neighbour() == Some(m.lender))
                    .count(),
                settings: settings
                    .filter(|c| c.neighbour.as_deref() == Some(m.lender))
                    .count(),
            });
        }
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.date_bp));
    out
}

/// The attested languages, each with its line of descent from the root.
fn lineages(root: &LanguageNode) -> Vec<Vec<&LanguageNode>> {
    let mut out = Vec::new();
    let mut stack = vec![vec![root]];
    while let Some(line) = stack.pop() {
        let Some(last) = line.last() else { continue };
        if last.children.is_empty() {
            out.push(line);
            continue;
        }
        for c in last.children.iter().rev() {
            let mut next = line.clone();
            next.push(c);
            stack.push(next);
        }
    }
    out
}

/// The feature that went from neighbour to neighbour most often: a sound law
/// if any did, or else a setting of the syntax that won.
#[must_use]
pub fn area(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Option<AreaView> {
    let nodes = record.root.nodes();
    let lines = lineages(&record.root);
    let mut laws: BTreeMap<&str, Vec<Passage>> = BTreeMap::new();
    let mut settings: BTreeMap<(Lever, bool), Vec<Passage>> = BTreeMap::new();
    for node in &nodes {
        let Some(history) = &node.history else {
            continue;
        };
        let passage = |date_bp: u32, from: &str| Passage {
            date_bp,
            to: name_of(&node.id),
            from: name_of(from),
        };
        for c in &history.sound_changes {
            if let Trigger::Neighbour { language } = &c.trigger {
                let all = laws.entry(&c.name).or_default();
                all.push(passage(c.date_bp, language));
            }
        }
        let mut open: BTreeMap<Lever, Passage> = BTreeMap::new();
        for c in &history.grammar_changes {
            match (&c.event, &c.neighbour) {
                (GrammarEvent::RivalArose { lever, .. }, Some(from)) => {
                    open.insert(*lever, passage(c.date_bp, from));
                }
                (GrammarEvent::RivalWon { lever, .. }, _) => {
                    let now = node.language.grammar.syntax.is(*lever);
                    if let Some(p) = open.remove(lever).filter(|_| !lever.is_clausal()) {
                        settings.entry((*lever, now)).or_default().push(p);
                    }
                }
                (GrammarEvent::RivalFaded { lever } | GrammarEvent::RivalSettled { lever }, _) => {
                    open.remove(lever);
                }
                _ => {}
            }
        }
    }
    let share = |has: &dyn Fn(&[&LanguageNode]) -> bool| -> Leaves<'_> {
        let (with, without) = lines.iter().partition(|l| has(l.as_slice()));
        let ids = |lines: Vec<&Vec<&'_ LanguageNode>>| {
            let last = lines.into_iter().filter_map(|l| l.last());
            last.map(|n| n.id.clone()).collect()
        };
        Leaves {
            with: ids(with),
            without: ids(without),
            name_of,
        }
    };
    let laws = laws.into_iter().map(|(name, passages)| {
        let had = |n: &&LanguageNode| {
            let mut histories = n.history.iter();
            histories.any(|h| h.sound_changes.iter().any(|c| c.name == name))
        };
        share(&|l| l.iter().any(had)).area("law", name, passages)
    });
    let settings = settings.into_iter().map(|((lever, value), passages)| {
        let set = |l: &[&LanguageNode]| {
            let last = l.last().map(|n| &n.language.grammar.syntax);
            last.is_some_and(|s| s.levers().contains_key(&lever) && s.is(lever) == value)
        };
        share(&set).area("setting", grammar_view::setting(lever, value), passages)
    });
    let widest = |all: Vec<AreaView>| {
        // A feature that all share, or one, says nothing on a map.
        let telling = all
            .into_iter()
            .filter(|a| a.with.len() > 1 && !a.without.is_empty());
        telling.reduce(|a, b| if b.score() > a.score() { b } else { a })
    };
    widest(laws.collect()).or_else(|| widest(settings.collect()))
}

/// The attested languages with and without a feature, by node id.
struct Leaves<'a> {
    with: Vec<String>,
    without: Vec<String>,
    name_of: &'a dyn Fn(&str) -> String,
}

impl Leaves<'_> {
    fn area(self, kind: &'static str, feature: &str, mut passages: Vec<Passage>) -> AreaView {
        passages.sort_by_key(|p| std::cmp::Reverse(p.date_bp));
        let named = |ids: &[String]| ids.iter().map(|id| (self.name_of)(id)).collect();
        AreaView {
            kind,
            feature: feature.to_owned(),
            passages,
            with: named(&self.with),
            without: named(&self.without),
            ids: self.with.into_iter().collect(),
        }
    }
}

impl AreaView {
    /// How often it was passed on, and how well it divides the languages.
    fn score(&self) -> (usize, usize) {
        (self.passages.len(), self.with.len().min(self.without.len()))
    }
}
