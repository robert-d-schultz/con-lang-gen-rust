//! What happens on a branch to what is predictable in stress and tone. These
//! are changes of the language's rules, not of its forms, so they are drawn
//! once for a branch and logged without an epoch.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::SoundChange;
use super::catalogue::StressShiftData;
use crate::phonology::allophony::AllophonyData;
use crate::phonology::catalogue::{RhythmData, StressRule, Weighted};
use crate::phonology::prosody::{Prosody, Rhythm};
use crate::phonology::rule::Rule;
use crate::phonology::tone::{self, NamedToneRule, ToneRuleData};
use crate::phonology::word::Tone;
use crate::rng::{Probability, Stream};

/// One change of the prosody.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ProsodyChange {
    /// Stress has come to fall by another rule in every word, after the
    /// laws. `None` is no stress.
    StressShifted {
        from: Option<StressRule>,
        to: Option<StressRule>,
    },
    /// The laws had left some words with stress elsewhere than the rest have
    /// it, and these came to follow the rule as well.
    StressLevelled {
        rule: StressRule,
        /// How many words of the lexicon had to change.
        words: usize,
    },
    SecondaryStressArose {
        rhythm: Rhythm,
    },
    /// Also when too few words are long enough to show it any more.
    SecondaryStressLost,
    /// It is now counted from elsewhere, or the last syllable began or
    /// ceased to bear it.
    SecondaryStressShifted {
        from: Rhythm,
        to: Rhythm,
    },
    ToneRuleArose {
        rule: NamedToneRule,
    },
    /// Its tones are said as the words have them again, or too few words
    /// show it any more.
    ToneRuleLost {
        rule: NamedToneRule,
    },
    /// The tones it gave became the words' own as the branch began, so that
    /// it is no longer a rule.
    ToneRuleFrozen {
        rule: NamedToneRule,
    },
    /// A language without tone has come to have these, by a law (counted
    /// from 1).
    TonesArose {
        tones: Vec<Tone>,
        law: Option<usize>,
    },
    /// Tone is gone, by a law (counted from 1).
    TonesLost {
        law: Option<usize>,
    },
    /// The language has other tones than before. No law is named where
    /// several, or none, had to do with it.
    TonesChanged {
        from: Vec<Tone>,
        to: Vec<Tone>,
        law: Option<usize>,
    },
}

/// What becomes of the parent's tone rules as the branch begins: those that
/// go, in either way, over `years`.
pub(super) fn leave_tone_rules(
    data: &ToneRuleData,
    parent: &Prosody,
    years: u32,
    rng: &mut Stream,
) -> Vec<ProsodyChange> {
    let over = |p: Probability| p.scaled(u64::from(years), 1000);
    let mut changes = Vec::new();
    for rule in &parent.tone_rules {
        let (lost, frozen) = (rng.chance(over(data.lost)), rng.chance(over(data.frozen)));
        // Freezing would give the language a tone it does not have.
        let may_freeze = parent.tones.contains(&rule.rule.to);
        let rule = rule.clone();
        if frozen && may_freeze {
            changes.push(ProsodyChange::ToneRuleFrozen { rule });
        } else if lost {
            changes.push(ProsodyChange::ToneRuleLost { rule });
        }
    }
    changes
}

/// Whether stress comes to fall by another rule over `years`, and by which:
/// `Some(None)` gives it up. `by_weight` is whether it may go by the weight of
/// syllables. A language always has tone or stress, so one
/// that lost its tones and has no stress gets one.
pub(super) fn shift_stress(
    data: StressShiftData,
    rules: &[Weighted<StressRule>],
    (from, tonal, by_weight): (Option<StressRule>, bool, bool),
    years: u32,
    rng: &mut Stream,
) -> Option<Option<StressRule>> {
    let over = |p: Probability| p.scaled(u64::from(years), 1000);
    let (shifts, lost) = (
        rng.chance(over(data.per_millennium)),
        rng.chance(over(data.lost_with_tone)),
    );
    // The weight of a syllable may still change when the forms are done, so
    // whether a rule can go by it has to be tried.
    let open = |r: StressRule| match r {
        StressRule::Lexical => false,
        StressRule::WeightSensitive => by_weight,
        _ => true,
    };
    let pool: Vec<&Weighted<StressRule>> = rules
        .iter()
        .filter(|w| open(w.value) && Some(w.value) != from)
        .collect();
    let to = rng.choose_weighted(&pool, |w| w.weight).map(|w| w.value);
    match from {
        None => to.filter(|_| !tonal).map(Some),
        Some(_) if tonal && lost => Some(None),
        Some(_) => to.filter(|_| shifts).map(Some),
    }
}

/// What the laws did to the set of tones, if anything.
pub(super) fn follow_tones(
    from: &[Tone],
    to: &[Tone],
    laws: &[SoundChange],
) -> Option<ProsodyChange> {
    let toned = |c: &SoundChange| c.rules.iter().any(Rule::sets_tone);
    let mut by = (1..).zip(laws).filter(|(_, c)| toned(c)).map(|(n, _)| n);
    let law = by.next().filter(|_| by.next().is_none());
    match (from.is_empty(), to.is_empty()) {
        _ if from == to => None,
        (true, _) => Some(ProsodyChange::TonesArose {
            tones: to.to_vec(),
            law,
        }),
        (_, true) => Some(ProsodyChange::TonesLost { law }),
        _ => Some(ProsodyChange::TonesChanged {
            from: from.to_vec(),
            to: to.to_vec(),
            law,
        }),
    }
}

/// The daughter's tone rules: the parent's that have not gone and still
/// change enough of its `words`, and perhaps a new one, of its own `tones`.
/// Logs what happens.
pub(super) fn follow_tone_rules(
    data: &AllophonyData,
    (parent, tones): (&Prosody, &[Tone]),
    words: &[Vec<Option<Tone>>],
    years: u32,
    changes: &mut Vec<ProsodyChange>,
    rng: &mut Stream,
) -> Vec<NamedToneRule> {
    let gone: Vec<NamedToneRule> = changes
        .iter()
        .filter_map(|c| match c {
            ProsodyChange::ToneRuleLost { rule } | ProsodyChange::ToneRuleFrozen { rule } => {
                Some(rule.clone())
            }
            _ => None,
        })
        .collect();
    let mut rules = Vec::new();
    for r in parent.tone_rules.iter().filter(|r| !gone.contains(r)) {
        if r.rule.words_changed(words) >= data.tone.min_affected_words {
            rules.push(r.clone());
        } else {
            changes.push(ProsodyChange::ToneRuleLost { rule: r.clone() });
        }
    }
    let arises = rng.chance(data.tone.arises.scaled(u64::from(years), 1000));
    if arises && rules.len() < tone::MAX_RULES {
        let not = [rules.clone(), parent.tone_rules.clone()].concat();
        if let Some(rule) = tone::draw(&data.tone, &data.tone_rules, tones, words, &not, rng) {
            rules.push(rule.clone());
            changes.push(ProsodyChange::ToneRuleArose { rule });
        }
    }
    rules
}

/// What becomes of a parent's secondary stress over `years`. `words` are the
/// daughter's, each its number of syllables and its stressed one.
pub(super) fn follow_rhythm(
    data: &RhythmData,
    parent: Option<Rhythm>,
    words: &[(usize, usize)],
    years: u32,
    rng: &mut Stream,
) -> (Option<Rhythm>, Option<ProsodyChange>) {
    let over = |p: Probability| p.scaled(u64::from(years), 1000);
    let (gone, moved) = (rng.chance(over(data.lost)), rng.chance(over(data.shifts)));
    let arises = rng.chance(over(data.arises));
    let new = Rhythm::draw(data, rng);
    match parent {
        None if arises && new.shows(data, words) => (
            Some(new),
            Some(ProsodyChange::SecondaryStressArose { rhythm: new }),
        ),
        None => (None, None),
        Some(old) => {
            let now = if moved { new } else { old };
            if gone || !now.shows(data, words) {
                (None, Some(ProsodyChange::SecondaryStressLost))
            } else if now == old {
                (Some(old), None)
            } else {
                let change = ProsodyChange::SecondaryStressShifted { from: old, to: now };
                (Some(now), Some(change))
            }
        }
    }
}
