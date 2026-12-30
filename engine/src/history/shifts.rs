//! How the laws of a branch moved the parent's vowels, for the chain-shift
//! charts.

use std::collections::BTreeMap;

use super::VowelShift;
use super::form::Unit;
use crate::data::Catalogue;
use crate::language::Language;
use crate::phonology::segment::Vowel;
use crate::phonology::vowel_space::{self, quality};

/// Every change of vowel quality a law made in the lexicon, keyed by (law
/// index, the parent's vowel, the new quality), with how many occurrences
/// of the parent's vowel it changed and how many were there to change.
/// Words whose length a law changes are not compared for that law, and
/// inserted vowels are not followed.
fn vowel_changes(stages: &[Vec<Vec<Unit>>]) -> BTreeMap<(usize, Vowel, Vowel), (u32, u32)> {
    let mut changed: BTreeMap<(usize, Vowel, Vowel), u32> = BTreeMap::new();
    // Occurrences of each parent vowel before each law, by current quality.
    let mut present: BTreeMap<(usize, Vowel, Vowel), u32> = BTreeMap::new();
    let mut total: BTreeMap<(usize, Vowel), u32> = BTreeMap::new();
    for (k, pair) in stages.windows(2).enumerate() {
        for (before, after) in pair[0].iter().zip(&pair[1]) {
            if before.len() != after.len() {
                continue;
            }
            for (b, a) in before.iter().zip(after) {
                let (Some(bv), Some(ov)) = (b.seg.vowel(), b.origin.and_then(|o| o.vowel())) else {
                    continue;
                };
                let (bq, oq) = (quality(bv), quality(ov));
                *total.entry((k, oq)).or_default() += 1;
                *present.entry((k, oq, bq)).or_default() += 1;
                if let Some(av) = a.seg.vowel()
                    && bq != quality(av)
                    && oq != quality(av)
                {
                    *changed.entry((k, oq, quality(av))).or_default() += 1;
                }
            }
        }
    }
    changed
        .into_iter()
        .map(|((k, from, to), n)| {
            let there = total.get(&(k, from)).copied().unwrap_or(n);
            let already = present.get(&(k, from, to)).copied().unwrap_or(0);
            ((k, from, to), (n, there.saturating_sub(already).max(n)))
        })
        .collect()
}

/// The vowel shifts of a branch. `stages` holds the words the daughter has
/// from its parent, before the first law and after each.
pub(super) fn follow(
    cat: &Catalogue,
    parent: &Language,
    daughter: &Language,
    stages: &[Vec<Vec<Unit>>],
) -> Vec<VowelShift> {
    let counts = vowel_changes(stages);
    let moved = vowel_space::allophones(
        &cat.phonology.vowel_space,
        &parent.phonology.vowel_space,
        &counts.keys().copied().collect(),
    );
    moved
        .into_iter()
        .filter_map(|s| {
            let (from, to) = (s.phoneme.vowel()?, s.allophone.vowel()?);
            let &(changed, of) = counts.get(&(s.rule - 1, from, to))?;
            // A shift that ends in a vowel of the daughter ends at its
            // measured place, so the arrows of a merger meet at one point.
            let mut measures = daughter.phonology.vowel_space.iter();
            let measured = measures.find(|m| m.vowel == s.allophone);
            Some(VowelShift {
                law: s.rule,
                from: s.phoneme,
                to: s.allophone,
                height: measured.map_or(s.height, |m| m.height),
                backness: measured.map_or(s.backness, |m| m.backness),
                changed,
                of,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::form::{apply_law, units_of_segments};
    use crate::phonology::ipa::parse_segments;
    use crate::phonology::rule::{Rule, WORD_EDGES};

    fn vowel(s: &str) -> Vowel {
        parse_segments(s).expect("parses")[0]
            .vowel()
            .expect("a vowel")
    }

    /// Runs laws over words and returns the vowel changes they made.
    fn changes(words: &[&str], laws: &[&str]) -> BTreeMap<(usize, Vowel, Vowel), (u32, u32)> {
        let mut stage: Vec<Vec<Unit>> = words
            .iter()
            .map(|w| units_of_segments(&parse_segments(w).expect("parses"), 0))
            .collect();
        let mut stages = vec![stage.clone()];
        for law in laws {
            let rule: Rule = law.parse().expect("rule parses");
            stage = stage
                .iter()
                .map(|u| apply_law(std::slice::from_ref(&rule), u, WORD_EDGES, true))
                .collect();
            stages.push(stage.clone());
        }
        vowel_changes(&stages)
    }

    #[test]
    fn an_unconditioned_shift_changes_every_occurrence() {
        let c = changes(&["kuta", "pumu", "sila"], &["u > y"]);
        assert_eq!(c.get(&(0, vowel("u"), vowel("y"))), Some(&(3, 3)));
    }

    #[test]
    fn a_conditioned_change_counts_only_the_positions_it_reached() {
        // Final a reduces; the other three a stay.
        let c = changes(&["kata", "pama", "sila"], &["a > ə / _ #"]);
        assert_eq!(c.get(&(0, vowel("a"), vowel("ə"))), Some(&(3, 5)));
    }

    #[test]
    fn a_later_law_is_credited_to_the_parent_vowel() {
        // o > u, then u > y: the o that became u is counted against o's
        // occurrences, and the occurrences already u do not count as o.
        let c = changes(&["kotu", "polo"], &["o > u", "u > y"]);
        assert_eq!(c.get(&(0, vowel("o"), vowel("u"))), Some(&(3, 3)));
        assert_eq!(c.get(&(1, vowel("o"), vowel("y"))), Some(&(3, 3)));
        assert_eq!(c.get(&(1, vowel("u"), vowel("y"))), Some(&(1, 1)));
    }
}
