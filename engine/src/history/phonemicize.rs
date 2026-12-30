//! Which sounds of a branch are phonemes and which are allophones: putting
//! the parent's allophones into the forms the laws act on, and, when the
//! laws have run, taking those that are still predictable out again.

use std::collections::BTreeSet;

use super::form::{Unit, apply_law, law_applied};
use super::split::{self, Split, SplitOutcome};
use super::state::State;
use super::{InheritedAllophony, SoundChange, select};
use crate::data::Catalogue;
use crate::language::Language;
use crate::phonology::allophony::{self, AllophonicRule};
use crate::phonology::inventory::Inventory;
use crate::phonology::rule::{Frame, Rule};
use crate::phonology::word::Word;

/// Puts the parent's allophones into the forms, rule by rule, where the
/// rule's new sounds can be mapped back to one source each (a split, in
/// the sense of [`split`]): every such rule is recorded in the history. Only
/// the lexemes flagged in `keep`, those that survive the branch, are
/// evidence, as they are when [`split::follow`] judges the outcome; judged
/// by other words, a rule could act on the forms and be missing from the
/// history. Returns those rules and the stages of the lexemes: before them,
/// then after each.
pub(super) fn speak(
    parent: &Language,
    state: &mut State<'_>,
    keep: &[bool],
) -> (Vec<AllophonicRule>, Vec<Vec<Vec<Unit>>>) {
    let word = parent.phonology.word_frame();
    let mut spoken = Vec::new();
    let mut stages = vec![state.lexemes.clone()];
    for r in &parent.phonology.allophony {
        let rules = std::slice::from_ref(&r.rule);
        let before = select(&state.lexemes, keep);
        let after: Vec<Vec<Unit>> = before
            .iter()
            .map(|l| apply_law(rules, l, word, true))
            .collect();
        // A rule that left none of its source behind would be no allophony
        // but a shift; the parent's rules always leave some.
        let keeps = split::new_sounds(&before, &after)
            .is_some_and(|back| split::predictable(rules, &back, &after, word));
        if keeps {
            state.apply(rules);
            spoken.push(r.clone());
            stages.push(state.lexemes.clone());
        }
    }
    (spoken, stages)
}

/// What [`settle`] finds of the sounds that are allophones.
pub(super) struct Settled {
    /// The daughter's allophonic rules that were the parent's, in order.
    pub from_parent: Vec<AllophonicRule>,
    /// Those that the laws left, in order.
    pub from_laws: Vec<AllophonicRule>,
    /// What became of the parent's rules, for the record.
    pub inherited: Vec<InheritedAllophony>,
}

/// Settles which new sounds are allophones. `splits` holds one entry per
/// change: the parent's rules in `spoken`, then the laws in `log`. Each
/// split still allophonic in the lexemes is checked against every word,
/// latest change first; if it holds, its new sounds are mapped back to
/// their sources everywhere. The laws' splits go into the log. The words
/// stood in the frame `then` while the laws ran, and stand in the frame
/// `now` in the daughter, whose secondary stress may be another.
pub(super) fn settle(
    spoken: &[AllophonicRule],
    log: &mut [SoundChange],
    splits: Vec<Option<Split>>,
    stages: &[Vec<Vec<Unit>>],
    state: &mut State<'_>,
    (then, now): (Frame<'_>, Frame<'_>),
) -> Settled {
    let n = spoken.len();
    let rules_of = |k: usize, log: &[SoundChange]| -> Vec<Rule> {
        if k < n {
            vec![spoken[k].rule.clone()]
        } else {
            log[k - n].rules.clone()
        }
    };
    let mut kept = BTreeSet::new();
    let mut outcomes: Vec<Option<Split>> = Vec::new();
    for (k, s) in splits.into_iter().enumerate().rev() {
        let s = s.map(|mut s| {
            if s.outcome == SplitOutcome::Allophonic {
                let back = s.restore_map();
                let words = state.words();
                let plain: Vec<&[Unit]> = words.iter().map(|w| w.as_slice()).collect();
                if split::predictable(&rules_of(k, log), &back, &plain, now) {
                    // Only the new sounds still said are allophones now.
                    s.sounds
                        .retain(|p| words.iter().copied().flatten().any(|u| u.seg == p.to));
                    state.restore(&back);
                    kept.insert(k);
                } else {
                    s.outcome = SplitOutcome::Phonemic { after: None };
                }
            }
            s
        });
        outcomes.push(s);
    }
    outcomes.reverse();
    let mut inherited = Vec::new();
    for (k, s) in outcomes.into_iter().enumerate() {
        if k < n {
            if let Some(split) = s {
                inherited.push(InheritedAllophony {
                    name: spoken[k].name.clone(),
                    rule: spoken[k].rule.clone(),
                    split,
                });
            }
        } else {
            log[k - n].split = s;
        }
    }
    let from_parent = spoken
        .iter()
        .enumerate()
        .filter(|(k, _)| kept.contains(k))
        .map(|(_, r)| r.clone())
        .collect();
    // A law's rules that did anything, under the law's name.
    let from_laws = kept
        .iter()
        .filter(|&&k| k >= n)
        .flat_map(|&k| {
            let change = &log[k - n];
            change
                .rules
                .iter()
                .filter(move |r| {
                    stages[k]
                        .iter()
                        .any(|w| law_applied(std::slice::from_ref(*r), w, then, true).is_some())
                })
                .map(|r| AllophonicRule {
                    name: change.name.clone(),
                    rule: r.clone(),
                })
        })
        .collect();
    Settled {
        from_parent,
        from_laws,
        inherited,
    }
}

/// The parent's allophonic rules that were not in the forms the branch
/// began with (those whose sounds cannot be mapped back, such as a rule
/// that neutralizes two phonemes) and that the daughter keeps: still
/// allowed by its inventory, and still visibly active.
pub(super) fn unspoken(
    cat: &Catalogue,
    parent: &Language,
    spoken: &[AllophonicRule],
    inventory: &Inventory,
    frame: Frame<'_>,
    words: &[&Word],
) -> Vec<AllophonicRule> {
    let has_stress = parent.phonology.prosody.stress.is_some();
    parent
        .phonology
        .allophony
        .iter()
        .filter(|r| !spoken.contains(r))
        .filter(|r| {
            cat.allophony
                .rules
                .iter()
                .find(|c| c.name == r.name)
                .is_none_or(|c| c.eligible(inventory, has_stress))
        })
        .filter(|r| {
            allophony::words_changed(&r.rule, words, frame) >= cat.allophony.min_affected_words
        })
        .cloned()
        .collect()
}
