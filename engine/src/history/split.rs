//! Whether a law's new sounds are allophones or phonemes.
//!
//! A sound law that changes a sound only in some surroundings (u > y before
//! i) leaves the new sound predictable: wherever [y] occurs an i follows,
//! and every u before i has become [y]. Speakers need not store it, so it
//! is an allophone of /u/. It becomes a phoneme of its own (a split) only
//! when a later law makes it unpredictable: by removing or changing the
//! sounds that conditioned it, by making new u in those surroundings, or by
//! changing every remaining u. This is how phonemic splits happen (Hock
//! 1991, ch. 4), and the test for predictability is the analyst's: map the
//! new sounds back to their sources, and see whether the law, run again,
//! gives exactly the forms there are.
//!
//! A law whose new sound could come from more than one source (every vowel
//! reduced to ə) is a neutralization: nothing in a word says which sound
//! the ə stands for, so it is a phoneme, with a restricted distribution.

use std::borrow::{Borrow, Cow};
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::form::{Unit, law_applied, same_sounds, sounds_of};
use crate::phonology::inventory::Inventory;
use crate::phonology::rule::{Carrier, Frame, Rule};
use crate::phonology::segment::Segment;

/// A new sound a law made, and the sound it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SoundPair {
    pub from: Segment,
    pub to: Segment,
}

/// What became of the new sounds of a law that changed sounds only in
/// some surroundings, while they were still predictable just after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum SplitOutcome {
    /// Still predictable in the daughter: allophones of their sources, and
    /// the law is one of the daughter's allophonic rules.
    Allophonic,
    /// They became phonemes, and are phonemes of the daughter except those
    /// in [`Split::lost`]. `after` is the law (counted from 1) that made
    /// them unpredictable, when one law did.
    Phonemic { after: Option<usize> },
    /// Changed again by a later law (counted from 1) before they could
    /// become phonemes.
    Lost { after: Option<usize> },
}

/// A new sound that became a phoneme and then disappeared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LostSound {
    pub sound: Segment,
    /// The law (counted from 1) after which no word had it, when one law
    /// removed it.
    pub after: Option<usize>,
}

/// A law's new sounds and what became of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Split {
    pub sounds: Vec<SoundPair>,
    pub outcome: SplitOutcome,
    /// Of new sounds that became phonemes, those the daughter no longer has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<LostSound>,
}

impl Split {
    /// Notes which sounds of a split that made phonemes are not in the
    /// daughter's `inventory`, and when each went. `stages` runs from just
    /// after the split's own change, each with the law that led to it.
    pub(super) fn note_lost(
        &mut self,
        inventory: &Inventory,
        stages: &[(Option<usize>, &Vec<Vec<Unit>>)],
    ) {
        if !matches!(self.outcome, SplitOutcome::Phonemic { .. }) {
            return;
        }
        self.lost = self
            .sounds
            .iter()
            .filter(|p| !inventory.contains(p.to))
            .map(|p| LostSound {
                sound: p.to,
                after: stages
                    .iter()
                    .find(|(_, words)| !words.iter().flatten().any(|u| u.seg == p.to))
                    .and_then(|(law, _)| *law),
            })
            .collect();
    }

    /// The map from each new sound back to its source.
    #[must_use]
    pub fn restore_map(&self) -> BTreeMap<Segment, Segment> {
        self.sounds.iter().map(|p| (p.to, p.from)).collect()
    }
}

/// The new sounds of a law that only replaced sounds, as a map back to
/// their sources, if each came from one source and none occurred before.
pub(super) fn new_sounds(
    before: &[Vec<Unit>],
    after: &[Vec<Unit>],
) -> Option<BTreeMap<Segment, Segment>> {
    let present = sounds_of(before.iter().flatten());
    let mut back = BTreeMap::new();
    for (b, a) in before.iter().zip(after) {
        if b.len() != a.len() {
            return None;
        }
        for (x, y) in b.iter().zip(a) {
            if x.seg != y.seg && back.insert(y.seg, x.seg).is_some_and(|s| s != x.seg) {
                return None;
            }
        }
    }
    (!back.is_empty() && !back.keys().any(|s| present.contains(s))).then_some(back)
}

/// Maps every new sound of a word back to its source.
pub(super) fn restore(word: &mut [Unit], back: &BTreeMap<Segment, Segment>) {
    for u in word {
        if let Some(&s) = back.get(&u.seg) {
            *u = u.replaced(s);
        }
    }
}

/// Whether a word has any of the new sounds.
pub(super) fn has_any(word: &[Unit], back: &BTreeMap<Segment, Segment>) -> bool {
    word.iter().any(|u| back.contains_key(&u.seg))
}

/// Whether any of the new sounds still occurs in `words`.
pub(super) fn occurs<'a>(
    back: &BTreeMap<Segment, Segment>,
    words: impl IntoIterator<Item = &'a Vec<Unit>>,
) -> bool {
    words
        .into_iter()
        .flatten()
        .any(|u| back.contains_key(&u.seg))
}

/// Whether the new sounds in `words` are predictable by the law `rules`:
/// each source still occurs where its new sound does, and the law run on
/// the restored words gives back exactly the words, which stand in `frame`.
pub(super) fn predictable(
    rules: &[Rule],
    back: &BTreeMap<Segment, Segment>,
    words: &[impl Borrow<[Unit]>],
    frame: Frame<'_>,
) -> bool {
    let present = sounds_of(words.iter().flat_map(Borrow::borrow));
    let sources_survive = back
        .iter()
        .filter(|(new, _)| present.contains(new))
        .all(|(_, source)| present.contains(source));
    sources_survive
        && words.iter().all(|w| {
            let w: &[Unit] = w.borrow();
            let mut restored = Cow::Borrowed(w);
            if has_any(w, back) {
                restore(restored.to_mut(), back);
            }
            let after = law_applied(rules, &restored, frame, true);
            same_sounds(after.as_deref().unwrap_or(&restored), w)
        })
}

/// Follows each change that made new sounds in some surroundings through
/// the later stages of the lexicon (`stages[0]` before any change,
/// `stages[k + 1]` after change `k`). The first `inherited` changes are the
/// parent's allophonic rules; the rest are the laws, which outcomes number
/// from 1. The outcome is provisional: the caller confirms an allophonic
/// one against every word, not just the lexemes.
pub(super) fn follow(
    laws: &[&[Rule]],
    stages: &[Vec<Vec<Unit>>],
    inherited: usize,
    frame: Frame<'_>,
) -> Vec<Option<Split>> {
    // Stage `s` follows change `s - 1`, which is law `s - inherited`.
    let law = |s: usize| s.checked_sub(inherited).filter(|&n| n > 0);
    laws.iter()
        .enumerate()
        .map(|(k, rules)| {
            let back = new_sounds(stages.get(k)?, stages.get(k + 1)?)?;
            // A law that changed every occurrence leaves no source behind:
            // that is a shift, not a split.
            if !predictable(rules, &back, stages.get(k + 1)?, frame) {
                return None;
            }
            let mut outcome = SplitOutcome::Allophonic;
            for (s, stage) in stages.iter().enumerate().skip(k + 2) {
                if !occurs(&back, stage) {
                    outcome = SplitOutcome::Lost { after: law(s) };
                    break;
                }
                if !predictable(rules, &back, stage, frame) {
                    outcome = SplitOutcome::Phonemic { after: law(s) };
                    break;
                }
            }
            Some(Split {
                sounds: back
                    .iter()
                    .map(|(&to, &from)| SoundPair { from, to })
                    .collect(),
                outcome,
                lost: Vec::new(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::form::{apply_law, units_of_segments};
    use crate::phonology::ipa::parse_segments;
    use crate::phonology::rule::WORD_EDGES;

    fn seg(s: &str) -> Segment {
        parse_segments(s).expect("parses")[0]
    }

    /// The stages of `words` through `laws`, and the splits found.
    fn run(words: &[&str], laws: &[&str]) -> Vec<Option<Split>> {
        let rules: Vec<Vec<Rule>> = laws
            .iter()
            .map(|l| vec![l.parse().expect("rule parses")])
            .collect();
        let mut stage: Vec<Vec<Unit>> = words
            .iter()
            .map(|w| units_of_segments(&parse_segments(w).expect("parses"), 0))
            .collect();
        let mut stages = vec![stage.clone()];
        for r in &rules {
            stage = stage
                .iter()
                .map(|u| apply_law(r, u, WORD_EDGES, true))
                .collect();
            stages.push(stage.clone());
        }
        let laws: Vec<&[Rule]> = rules.iter().map(Vec::as_slice).collect();
        follow(&laws, &stages, 0, WORD_EDGES)
    }

    const UMLAUT: &str = "u > y / _ C i";

    #[test]
    fn a_conditioned_change_leaves_an_allophone() {
        let s = run(&["kuti", "kuta", "puma"], &[UMLAUT]);
        let split = s[0].as_ref().expect("a split");
        assert_eq!(
            split.sounds,
            vec![SoundPair {
                from: seg("u"),
                to: seg("y")
            }]
        );
        assert_eq!(split.outcome, SplitOutcome::Allophonic);
    }

    #[test]
    fn losing_the_conditioning_makes_a_phoneme() {
        // Apocope removes the i that conditioned [y]: kyt and kut contrast.
        let s = run(&["kuti", "kuta", "puma"], &[UMLAUT, "V > Ø / C _ #"]);
        assert_eq!(
            s[0].as_ref().expect("a split").outcome,
            SplitOutcome::Phonemic { after: Some(2) }
        );
    }

    #[test]
    fn changing_every_remaining_source_makes_a_phoneme() {
        let s = run(&["kuti", "kuta", "puma"], &[UMLAUT, "u > o"]);
        assert_eq!(
            s[0].as_ref().expect("a split").outcome,
            SplitOutcome::Phonemic { after: Some(2) }
        );
    }

    #[test]
    fn a_new_sound_changed_again_is_lost() {
        let s = run(&["kuti", "kuta", "puma"], &[UMLAUT, "y > i"]);
        assert_eq!(
            s[0].as_ref().expect("a split").outcome,
            SplitOutcome::Lost { after: Some(2) }
        );
    }

    #[test]
    fn an_unconditioned_shift_is_not_a_split() {
        assert_eq!(run(&["kuti", "kuta", "puma"], &["u > y"]), vec![None]);
    }

    #[test]
    fn a_neutralization_is_not_a_split() {
        // ə stands for two vowels: nothing says which to map it back to.
        assert_eq!(
            run(&["kuta", "kati", "puma"], &["V > ə / C _ #"]),
            vec![None]
        );
    }

    #[test]
    fn a_merger_with_an_existing_sound_is_not_a_split() {
        assert_eq!(run(&["kuti", "kyta", "puma"], &[UMLAUT]), vec![None]);
    }
}
