//! Which sounds of a branch are phonemes and which are allophones: putting
//! the parent's allophones into the forms the laws act on, and, when the
//! laws have run, taking those that are still predictable out again.

use std::collections::{BTreeMap, BTreeSet};

use super::form::{Unit, apply_law, law_applied, sounds_of};
use super::split::{self, Part, Parts, Split, SplitOutcome};
use super::state::State;
use super::{InheritedAllophony, SoundChange, select};
use crate::data::Catalogue;
use crate::language::Language;
use crate::phonology::allophony::{self, AllophonicRule};
use crate::phonology::inventory::Inventory;
use crate::phonology::rule::{Frame, Rule};
use crate::phonology::segment::Segment;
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
/// split is checked against every word, latest change first; if its new
/// sounds are predictable, they are mapped back to their sources
/// everywhere. What a later allophone had hidden may show again by this, so
/// those that the lexemes called phonemes are checked too. A rule that lives on
/// also takes in the sounds that came up after it (see [`later_sounds`]). A law whose new sounds are all allophones is
/// one of the daughter's allophonic rules as it is; of another, only its
/// bearing on the sounds in question is. The laws' splits go into the log. The words
/// stood in the frame `then` while the laws ran, and stand in the frame
/// `now` in the daughter, whose secondary stress may be another.
pub(super) fn settle(
    spoken: &[AllophonicRule],
    log: &mut [SoundChange],
    splits: Vec<Parts>,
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
    // The rules of each change that are allophonic now.
    let mut kept: BTreeMap<usize, Vec<Rule>> = BTreeMap::new();
    let mut outcomes: Vec<Vec<Split>> = Vec::new();
    // Of those, the ones for sounds that came up after the change, which may
    // have had nothing to do when it happened.
    let mut for_later: Vec<Rule> = Vec::new();
    for (k, mut found) in splits.into_iter().enumerate().rev() {
        let rules = rules_of(k, log);
        if let Some(mut whole) = found.whole(&rules)
            && settled(&mut whole, state, now)
        {
            for part in later_sounds(&rules, &whole.back, state, now) {
                forget(&mut outcomes, &part);
                let bears = |r: &&Rule| part.back.values().any(|s| r.for_sound(*s).is_some());
                for_later.extend(rules.iter().filter(bears).cloned());
                whole.back.extend(part.back);
            }
            found.parts = vec![(whole, SplitOutcome::Allophonic)];
            let mut split = found.gathered();
            split.iter_mut().for_each(|s| s.rules.clear());
            outcomes.push(split);
            kept.insert(k, rules);
            continue;
        }
        // Sounds that belonged together after the law may part by the end.
        let apart = |(part, outcome): (Part, SplitOutcome)| {
            let parts = part.by_source().into_iter();
            parts.map(move |p| (p, outcome))
        };
        found.parts = found.parts.into_iter().flat_map(apart).collect();
        for (part, outcome) in found.parts.iter_mut().rev() {
            if outcome.is_here() && settled(part, state, now) {
                *outcome = SplitOutcome::Allophonic;
            } else if *outcome == SplitOutcome::Allophonic {
                *outcome = SplitOutcome::Phonemic { after: None };
            }
        }
        let mut parts = found.parts.iter();
        if parts.any(|(_, o)| *o == SplitOutcome::Allophonic) {
            // A sound that was lost may have come up again.
            let here = found.parts.iter().filter(|(_, o)| o.is_here());
            let known = here.flat_map(|(p, _)| p.back.clone()).collect();
            for part in later_sounds(&rules, &known, state, now) {
                forget(&mut outcomes, &part);
                let again = |p: &Part| p.back.keys().any(|s| part.back.contains_key(s));
                found.parts.retain(|(p, _)| !again(p));
                for_later.extend(part.rules.iter().cloned());
                found.parts.push((part, SplitOutcome::Allophonic));
            }
        }
        let split = found.gathered();
        let own: Vec<Rule> = split.iter().flat_map(|s| s.rules.clone()).collect();
        if !own.is_empty() {
            kept.insert(k, own);
        }
        outcomes.push(split);
    }
    outcomes.reverse();
    let mut inherited = Vec::new();
    for (k, splits) in outcomes.into_iter().enumerate() {
        if k < n {
            inherited.push(InheritedAllophony {
                name: spoken[k].name.clone(),
                rule: spoken[k].rule.clone(),
                splits,
            });
        } else {
            log[k - n].splits = splits;
        }
    }
    let laws = kept.split_off(&n);
    let named = |name: &str, rule: Rule| AllophonicRule {
        name: name.to_owned(),
        rule,
    };
    let from_parent = kept
        .into_iter()
        .flat_map(|(k, rules)| rules.into_iter().map(move |r| named(&spoken[k].name, r)))
        .collect();
    // A law's rules that did anything, under the law's name. One may have had
    // nothing to do until a word came that is said by it.
    let words = state.words();
    let works = |k: usize, r: &Rule| {
        let one = std::slice::from_ref(r);
        let acts = |w: &Vec<Unit>, frame| law_applied(one, w, frame, true).is_some();
        stages[k].iter().any(|w| acts(w, then)) || words.iter().any(|w| acts(w, now))
    };
    let mut from_laws = Vec::new();
    for (k, rules) in laws {
        let rules = (rules.into_iter()).filter(|r| for_later.contains(r) || works(k, r));
        from_laws.extend(rules.map(|r| named(&log[k - n].name, r)));
    }
    Settled {
        from_parent,
        from_laws,
        inherited,
    }
}

/// Whether the new sounds of `part` are said and predictable in every word. If so,
/// they are mapped back to their sources everywhere, and only those that
/// were still said are left in it.
fn settled(part: &mut Part, state: &mut State<'_>, now: Frame<'_>) -> bool {
    let words = state.words();
    let plain: Vec<&[Unit]> = words.iter().map(|w| w.as_slice()).collect();
    if !split::occurs(&part.back, words.iter().copied())
        || !split::predictable(&part.rules, &part.back, &plain, now)
    {
        return false;
    }
    let said = sounds_of(words.into_iter().flatten());
    state.restore(&part.back);
    part.back.retain(|to, _| said.contains(to));
    true
}

/// What a change's rules, which live on, make of sounds that came up only
/// after it. Where vowels are nasal after a nasal, and the stressed ones then
/// became long, [ãː] comes from [ã]; but with /aː/ in the language it is as
/// predictable as [ã], and by the same rule. These sounds too are mapped back
/// to their sources everywhere. `known` has those that the change itself made.
fn later_sounds(
    rules: &[Rule],
    known: &BTreeMap<Segment, Segment>,
    state: &mut State<'_>,
    now: Frame<'_>,
) -> Vec<Part> {
    let said = sounds_of(state.words().into_iter().flatten());
    let mut out: Vec<Part> = Vec::new();
    for &source in &said {
        let own: Vec<Rule> = rules.iter().filter_map(|r| r.for_sound(source)).collect();
        let made: BTreeSet<Segment> = (rules.iter())
            .filter_map(|r| r.context_free_effect(source).flatten())
            .collect();
        let (1, Some(&new)) = (made.len(), made.first()) else {
            continue;
        };
        // Maps that share a sound would depend on their order.
        let meets = |a: &Segment, b: &Segment| *a == new || *b == new || *a == source;
        let mut others = (known.iter()).chain(out.iter().flat_map(|p| &p.back));
        if new == source || !said.contains(&new) || others.any(|(a, b)| meets(a, b)) {
            continue;
        }
        let mut part = Part {
            rules: own,
            back: BTreeMap::from([(new, source)]),
        };
        if settled(&mut part, state, now) {
            out.push(part);
        }
    }
    out
}

/// Takes the sounds of `part` out of what later changes are said to have
/// made: an allophone is made by its rule alone.
fn forget(outcomes: &mut [Vec<Split>], part: &Part) {
    for splits in outcomes {
        for s in splits.iter_mut() {
            s.sounds.retain(|p| !part.back.contains_key(&p.to));
        }
        splits.retain(|s| !s.sounds.is_empty());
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
