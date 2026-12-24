//! Kinship systems (DESIGN.md "M11 as built"): which relatives share a
//! term. The patterns are drawn for the family like the stage of its colour
//! terms, and may give way to others on the branches.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Lexicon;
use super::catalogue::{ConceptId, LexiconData};
use super::catalogue::{KinPart, KinPattern};
use crate::rng::Stream;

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
