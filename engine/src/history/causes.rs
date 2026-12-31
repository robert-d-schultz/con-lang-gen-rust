//! What changed each sound of a word on a branch: the evidence for the
//! conditions in the tables of correspondences.

use std::collections::{BTreeMap, BTreeSet};

use super::form::{Unit, law_applied};
use crate::phonology::rule::{Frame, Rule};
use crate::phonology::segment::Segment;

/// What changed or removed a sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    /// A rule of a law, both counted from 0.
    Law { law: usize, rule: usize },
    /// A rule of the parent's allophony that made phonemes, by its place in
    /// the branch's inherited rules, counted from 0.
    Inherited(usize),
    /// A sporadic change.
    Sporadic,
}

/// A step from one stage of the words to the next.
pub(super) struct Step<'a> {
    pub rules: &'a [Rule],
    /// What its first rule is as a cause; `None` if it only made sounds that
    /// are still allophones, which are none of the daughter's phonemes.
    pub cause: Option<Cause>,
    /// Those of its new sounds that are still allophones.
    pub allophones: BTreeSet<Segment>,
}

/// The sounds of a word by their places in the parent's form.
fn by_source(units: &[Unit]) -> BTreeMap<u16, Segment> {
    let placed = units.iter().filter_map(|u| Some((u.source?, u.seg)));
    placed.collect()
}

/// For each word, what changed each sound of its first form, in order.
/// `stages` holds the words before the first step and after each, standing
/// in the frame `word`.
pub(super) fn trace<Id: Copy + Ord>(
    steps: &[Step<'_>],
    stages: &[Vec<Vec<Unit>>],
    ids: &[Id],
    word: Frame<'_>,
) -> BTreeMap<Id, Vec<Vec<Cause>>> {
    let mut out = BTreeMap::new();
    for (w, id) in ids.iter().enumerate() {
        let Some(first) = stages.first().and_then(|s| s.get(w)) else {
            continue;
        };
        let mut causes: Vec<Vec<Cause>> = vec![Vec::new(); first.len()];
        let none = BTreeSet::new();
        let mut note = |before: &[Unit], after: &[Unit], cause, but: &BTreeSet<Segment>| {
            let after = by_source(after);
            for (p, seg) in by_source(before) {
                let now = after.get(&p);
                if now != Some(&seg)
                    && now.is_none_or(|s| !but.contains(s))
                    && let Some(own) = causes.get_mut(usize::from(p))
                {
                    own.push(cause);
                }
            }
        };
        for (step, pair) in steps.iter().zip(stages.windows(2)) {
            let (Some(before), Some(after)) = (pair[0].get(w), pair[1].get(w)) else {
                continue;
            };
            let mut form = before.clone();
            for (r, rule) in step.rules.iter().enumerate() {
                let Some(next) = law_applied(std::slice::from_ref(rule), &form, word, true) else {
                    continue;
                };
                match step.cause {
                    Some(Cause::Law { law, .. }) => {
                        note(&form, &next, Cause::Law { law, rule: r }, &step.allophones);
                    }
                    Some(cause) => note(&form, &next, cause, &step.allophones),
                    None => {}
                }
                form = next;
            }
            // What the rules do not account for struck this word alone.
            if form != *after {
                note(&form, after, Cause::Sporadic, &none);
            }
        }
        out.insert(*id, causes);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::form::{apply_law, units_of_segments};
    use crate::phonology::ipa::parse_segments;
    use crate::phonology::rule::WORD_EDGES;

    #[test]
    fn each_sound_knows_what_changed_it() {
        let rule = |s: &str| -> Vec<Rule> { vec![s.parse().expect("parses")] };
        let laws = [rule("p > b / V _ V"), rule("V > Ø / C _ #")];
        let form = |s: &str| units_of_segments(&parse_segments(s).expect("parses"), 0);
        let start = form("papa");
        let voiced = apply_law(&laws[0], &start, WORD_EDGES, true);
        let mut short = apply_law(&laws[1], &voiced, WORD_EDGES, true);
        // A sporadic change after the last law.
        short[0].seg = parse_segments("m").expect("parses")[0];
        let stages = vec![vec![start], vec![voiced], vec![short]];
        let steps: Vec<Step<'_>> = laws
            .iter()
            .enumerate()
            .map(|(law, rules)| Step {
                rules,
                cause: Some(Cause::Law { law, rule: 0 }),
                allophones: BTreeSet::new(),
            })
            .collect();
        let got = trace(&steps, &stages, &[7], WORD_EDGES);
        assert_eq!(
            got[&7],
            [
                vec![Cause::Sporadic],
                vec![],
                vec![Cause::Law { law: 0, rule: 0 }],
                vec![Cause::Law { law: 1, rule: 0 }],
            ]
        );
    }
}
