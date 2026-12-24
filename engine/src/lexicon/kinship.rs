//! Kinship systems (DESIGN.md "M11 as built"): which relatives share a
//! term. The patterns are drawn for the family like the stage of its colour
//! terms, and may give way to others on the branches.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Lexicon;
use super::catalogue::{ConceptId, LexiconData};
use crate::rng::Stream;

/// A part of the kin terms that is arranged on its own.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum KinPart {
    Siblings,
    /// Parents with their brothers and sisters.
    Parents,
    Grandparents,
}

impl KinPart {
    pub const ALL: [Self; 3] = [Self::Siblings, Self::Parents, Self::Grandparents];
}

/// `[[kinship]]` of `data/colexification.toml`: one way to arrange a part.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KinPattern {
    pub part: KinPart,
    pub name: String,
    pub weight: u32,
    /// The relatives that share a term: every relative of the part is in one
    /// group.
    pub groups: Vec<Vec<ConceptId>>,
}

/// `[[covering]]`: the gloss of a word that covers these concepts, and
/// perhaps more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Covering {
    pub concepts: Vec<ConceptId>,
    pub gloss: String,
}

/// Checks that each part has a pattern and that its patterns arrange the
/// same known concepts, each once.
pub(super) fn validate(data: &LexiconData) -> Result<(), String> {
    for part in KinPart::ALL {
        let mut seen: Option<BTreeSet<&ConceptId>> = None;
        for p in data.colex.kinship.iter().filter(|p| p.part == part) {
            let all: Vec<&ConceptId> = p.groups.iter().flatten().collect();
            let set: BTreeSet<&ConceptId> = all.iter().copied().collect();
            if set.len() != all.len() || seen.as_ref().is_some_and(|s| *s != set) {
                return Err(format!("the pattern {} does not fit {part:?}", p.name));
            }
            seen = Some(set);
        }
        let known = |c: &&ConceptId| data.concept(c).is_none();
        match seen {
            None => return Err(format!("{part:?} has no pattern")),
            Some(set) => {
                if let Some(c) = set.into_iter().find(known) {
                    return Err(format!("unknown concept {c}"));
                }
            }
        }
    }
    let mut covered = data.colex.covering.iter().flat_map(|c| &c.concepts);
    match covered.find(|c| data.concept(c).is_none()) {
        Some(c) => Err(format!("unknown concept {c}")),
        None => Ok(()),
    }
}

impl LexiconData {
    /// The pattern of a part with this name.
    #[must_use]
    pub fn kin_pattern(&self, part: KinPart, name: &str) -> Option<&KinPattern> {
        let mut patterns = self.colex.kinship.iter();
        patterns.find(|p| p.part == part && p.name == name)
    }

    /// The relatives whose terms the patterns arrange.
    #[must_use]
    pub fn kin(&self) -> BTreeSet<&ConceptId> {
        let patterns = self.colex.kinship.iter();
        patterns.flat_map(|p| p.groups.iter().flatten()).collect()
    }
}

/// Draws a pattern for each part.
pub(super) fn draw<'a>(data: &'a LexiconData, rng: &mut Stream) -> Vec<&'a KinPattern> {
    let of = |part| data.colex.kinship.iter().filter(move |p| p.part == part);
    let mut one = |part| {
        let all: Vec<&KinPattern> = of(part).collect();
        rng.choose_weighted(&all, |p| p.weight).copied()
    };
    KinPart::ALL.into_iter().filter_map(&mut one).collect()
}

/// One part's pattern gave way to another on a branch. The words that
/// changed with it are among the lexical changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KinshipChange {
    pub part: KinPart,
    pub from: String,
    pub to: String,
}

/// The patterns after the changes.
#[must_use]
pub fn follow(
    parent: &BTreeMap<KinPart, String>,
    changes: &[KinshipChange],
) -> BTreeMap<KinPart, String> {
    let mut out = parent.clone();
    out.extend(changes.iter().map(|c| (c.part, c.to.clone())));
    out
}

/// Whether the words for a part's relatives are shared just as the pattern
/// has it.
#[must_use]
pub fn fits(pattern: &KinPattern, lexicon: &Lexicon) -> bool {
    let word = |c: &ConceptId| lexicon.for_concept(&c.0).map(|l| l.id);
    let words: Vec<_> = pattern
        .groups
        .iter()
        .map(|g| g.iter().map(word).collect::<BTreeSet<_>>())
        .collect();
    let single = words.iter().all(|w| w.len() == 1 && !w.contains(&None));
    single && words.iter().collect::<BTreeSet<_>>().len() == words.len()
}
