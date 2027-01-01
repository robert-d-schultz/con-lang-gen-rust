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
//!
//! Each sound that a law splits is judged by itself, and by the words the
//! branch ends with: what a law has made unpredictable another may make
//! predictable again.

use std::borrow::{Borrow, Cow};
use std::collections::{BTreeMap, BTreeSet};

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

impl SplitOutcome {
    /// Whether the sounds were not changed again.
    pub(super) const fn is_here(self) -> bool {
        !matches!(self, Self::Lost { .. })
    }
}

/// A new sound that became a phoneme and then disappeared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LostSound {
    pub sound: Segment,
    /// The law (counted from 1) after which no word had it, when one law
    /// removed it.
    pub after: Option<usize>,
}

/// New sounds of a law that fared alike, and what became of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Split {
    pub sounds: Vec<SoundPair>,
    pub outcome: SplitOutcome,
    /// Of new sounds that became phonemes, those the daughter no longer has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<LostSound>,
    /// The rules that make them, where they are allophones and other sounds
    /// that the law changed are not. Empty if the law's own rules do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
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

    /// Whether the sounds are allophones in the daughter.
    #[must_use]
    pub fn is_allophonic(&self) -> bool {
        self.outcome == SplitOutcome::Allophonic
    }

    /// Whether they are all that the law made, and all allophones: the law
    /// is an allophonic rule of the daughter.
    #[must_use]
    pub fn is_whole_law(&self) -> bool {
        self.is_allophonic() && self.rules.is_empty()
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

/// The new sounds that a law made of one sound, or of several that it cannot
/// be taken apart by, and the rules that make them.
#[derive(Clone, Debug)]
pub(super) struct Part {
    pub rules: Vec<Rule>,
    pub back: BTreeMap<Segment, Segment>,
}

/// The parts of a split, each with what became of it.
#[derive(Clone, Debug, Default)]
pub(super) struct Parts {
    pub parts: Vec<(Part, SplitOutcome)>,
    /// Whether they are all the new sounds of the law, and were predictable
    /// by its own rules just after it.
    pub complete: bool,
}

/// The splits that a change made, which turned the words `before` into those
/// `after`, all allophonic so far: one for each sound that was split, since
/// [t͡s] may be as predictable as ever when [d͡z] no longer is. A sound that
/// was changed wherever it stood was shifted, not split, and is left out.
/// Where the rules cannot be taken apart by sound, there is one split of all.
pub(super) fn parts(
    rules: &[Rule],
    before: &[Vec<Unit>],
    after: &[Vec<Unit>],
    frame: Frame<'_>,
) -> Parts {
    let Some(back) = new_sounds(before, after) else {
        return Parts::default();
    };
    let complete = predictable(rules, &back, after, frame);
    let whole = Part {
        rules: rules.to_vec(),
        back,
    };
    let mut parts = whole.by_source();
    let sources = parts.len();
    parts.retain(|p| predictable(&p.rules, &p.back, after, frame));
    if complete && parts.len() < sources {
        parts = vec![whole];
    }
    let parts = parts.into_iter().map(|p| (p, SplitOutcome::Allophonic));
    Parts {
        parts: parts.collect(),
        complete,
    }
}

impl Part {
    /// The part of each sound that was split.
    pub fn by_source(&self) -> Vec<Self> {
        let sources: BTreeSet<Segment> = self.back.values().copied().collect();
        let of = |source: Segment| Self {
            rules: (self.rules.iter())
                .filter_map(|r| r.for_sound(source))
                .collect(),
            back: (self.back.iter())
                .filter(|(_, from)| **from == source)
                .map(|(to, from)| (*to, *from))
                .collect(),
        };
        sources.into_iter().map(of).collect()
    }

    /// What becomes of the sounds in the `later` stages, each with the law
    /// that led to it. The last one decides: a sound that a law made
    /// unpredictable is an allophone again if another law restores the order.
    fn outcome<'a>(
        &self,
        later: impl Iterator<Item = (Option<usize>, &'a Vec<Vec<Unit>>)>,
        frame: Frame<'_>,
    ) -> SplitOutcome {
        let mut phonemic: Option<Option<usize>> = None;
        for (law, stage) in later {
            if !occurs(&self.back, stage) {
                if phonemic.is_none() {
                    return SplitOutcome::Lost { after: law };
                }
                break;
            }
            if predictable(&self.rules, &self.back, stage, frame) {
                phonemic = None;
            } else {
                phonemic.get_or_insert(law);
            }
        }
        phonemic.map_or(SplitOutcome::Allophonic, |after| SplitOutcome::Phonemic {
            after,
        })
    }
}

impl Parts {
    /// The whole law as one split, if all its new sounds are still there.
    pub fn whole(&self, rules: &[Rule]) -> Option<Part> {
        let all = self.complete && self.parts.iter().all(|(_, o)| o.is_here());
        (all && !self.parts.is_empty()).then(|| Part {
            rules: rules.to_vec(),
            back: self
                .parts
                .iter()
                .flat_map(|(p, _)| p.back.clone())
                .collect(),
        })
    }

    /// The splits for the record: the parts that came to the same are one.
    pub fn gathered(self) -> Vec<Split> {
        let mut out: Vec<Split> = Vec::new();
        for (part, outcome) in self.parts {
            let sounds = part.back.iter().map(|(&to, &from)| SoundPair { from, to });
            let allophonic = outcome == SplitOutcome::Allophonic;
            let rules = if allophonic { part.rules } else { Vec::new() };
            if let Some(s) = out.iter_mut().find(|s| s.outcome == outcome) {
                s.sounds.extend(sounds);
                s.rules.extend(rules);
            } else {
                out.push(Split {
                    sounds: sounds.collect(),
                    outcome,
                    lost: Vec::new(),
                    rules,
                });
            }
        }
        for s in &mut out {
            s.sounds.sort_by_key(|p| p.to);
        }
        out
    }
}

/// Follows each change that made new sounds in some surroundings through
/// the later stages of the lexicon (`stages[0]` before any change,
/// `stages[k + 1]` after change `k`). The first `inherited` changes are the
/// parent's allophonic rules; the rest are the laws, which outcomes number
/// from 1. The outcomes are provisional: the caller confirms an allophonic
/// one against every word, not just the lexemes.
pub(super) fn follow(
    laws: &[&[Rule]],
    stages: &[Vec<Vec<Unit>>],
    inherited: usize,
    frame: Frame<'_>,
) -> Vec<Parts> {
    // Stage `s` follows change `s - 1`, which is law `s - inherited`.
    let law = |s: usize| s.checked_sub(inherited).filter(|&n| n > 0);
    let followed = |(k, rules): (usize, &&[Rule])| {
        let (Some(before), Some(after)) = (stages.get(k), stages.get(k + 1)) else {
            return Parts::default();
        };
        let mut found = parts(rules, before, after, frame);
        for (part, outcome) in &mut found.parts {
            let later = (0..).map(law).zip(stages).skip(k + 2);
            *outcome = part.outcome(later, frame);
        }
        found
    };
    laws.iter().enumerate().map(followed).collect()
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

    /// The splits found in the stages of `words` through `laws`.
    fn run(words: &[&str], laws: &[&str]) -> Vec<Vec<Split>> {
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
        let all = follow(&laws, &stages, 0, WORD_EDGES);
        all.into_iter().map(Parts::gathered).collect()
    }

    const UMLAUT: &str = "u > y / _ C i";

    #[test]
    fn a_conditioned_change_leaves_an_allophone() {
        let s = run(&["kuti", "kuta", "puma"], &[UMLAUT]);
        let split = s[0].first().expect("a split");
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
            s[0].first().expect("a split").outcome,
            SplitOutcome::Phonemic { after: Some(2) }
        );
    }

    #[test]
    fn changing_every_remaining_source_makes_a_phoneme() {
        let s = run(&["kuti", "kuta", "puma"], &[UMLAUT, "u > o"]);
        assert_eq!(
            s[0].first().expect("a split").outcome,
            SplitOutcome::Phonemic { after: Some(2) }
        );
    }

    /// The laws of a language that assibilates /t/ and /d/ before i.
    const ASSIBILATION: &str = "[place=alveolar manner=stop] > [+delrel] / _ i";

    #[test]
    fn each_sound_is_judged_by_itself() {
        let words = ["tika", "taku", "dika", "daku", "ɡiku", "ɡuku"];
        // New d before i makes [d͡z] unpredictable, and leaves [t͡s] as it was.
        let s = run(&words, &[ASSIBILATION, "ɡ > d / _ i"]);
        let [ts, dz] = &s[0][..] else {
            panic!("{:?}", s[0]);
        };
        assert_eq!(ts.sounds[0].to, seg("t͡s"));
        assert_eq!(ts.outcome, SplitOutcome::Allophonic);
        assert_eq!(ts.rules, ["t > t͡s / _ i".parse().expect("parses")]);
        assert_eq!(dz.sounds[0].to, seg("d͡z"));
        assert_eq!(dz.outcome, SplitOutcome::Phonemic { after: Some(2) });
        // The law would change this later /d/ too, but [t͡s] is of /t/.
        let s = run(&["tika", "taku", "ɡiku"], &[ASSIBILATION, "ɡ > d / _ i"]);
        assert_eq!(s[0][0].outcome, SplitOutcome::Allophonic);
        // Alike, they are one.
        let s = run(&words, &[ASSIBILATION]);
        assert_eq!((s[0].len(), s[0][0].sounds.len()), (1, 2));
    }

    #[test]
    fn the_last_stage_decides() {
        // New u before i makes [y] unpredictable, until it is gone again.
        let words = ["kuti", "kuta", "koti", "puma"];
        let s = run(&words, &[UMLAUT, "o > u / _ C i"]);
        assert_eq!(s[0][0].outcome, SplitOutcome::Phonemic { after: Some(2) });
        let s = run(&words, &[UMLAUT, "o > u / _ C i", "u > y / _ C i"]);
        assert_eq!(s[0][0].outcome, SplitOutcome::Allophonic);
    }

    #[test]
    fn a_new_sound_changed_again_is_lost() {
        let s = run(&["kuti", "kuta", "puma"], &[UMLAUT, "y > i"]);
        assert_eq!(
            s[0].first().expect("a split").outcome,
            SplitOutcome::Lost { after: Some(2) }
        );
    }

    #[test]
    fn an_unconditioned_shift_is_not_a_split() {
        assert_eq!(run(&["kuti", "kuta", "puma"], &["u > y"]), vec![vec![]]);
    }

    #[test]
    fn a_neutralization_is_not_a_split() {
        // ə stands for two vowels: nothing says which to map it back to.
        assert_eq!(
            run(&["kuta", "kati", "puma"], &["V > ə / C _ #"]),
            vec![vec![]]
        );
    }

    #[test]
    fn a_merger_with_an_existing_sound_is_not_a_split() {
        assert_eq!(run(&["kuti", "kyta", "puma"], &[UMLAUT]), vec![vec![]]);
    }
}
