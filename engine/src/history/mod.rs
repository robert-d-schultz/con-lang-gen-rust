//! The diachronic engine: turning a parent language into a daughter through
//! ordered, logged sound laws (docs/parts/sound-change.md).
//!
//! A branch is a run of epochs. Each epoch draws a few laws from the
//! catalogue, one at a time, among those the language is eligible for and
//! that would visibly change its words. A law applies to every word at
//! once: the lexicon, the inflected words of the paradigms, and the
//! affixes. Every change to a lexeme is logged with its form before and
//! after, so the history chapter can be written from the log alone, and
//! [`replay`] can check that the log reproduces the daughter.
//!
//! When the laws have run, the daughter's phonology is rebuilt from its
//! forms. New sounds that are still predictable from their surroundings are
//! allophones, not phonemes (see [`split`]): the forms map them back to
//! their sources, and the laws that made them become allophonic rules. The
//! inventory is then the set of segments that occur, the phonotactics are
//! the syllables that occur, and the stress rule is the one that fits where
//! stress now falls.
//!
//! This module holds what a branch leaves in the record. [`evolve`] draws
//! it, [`lexical`], [`loans`] and [`grammatical`] each draw their part, and
//! [`replay`] plays it back.

pub mod catalogue;
pub mod causes;
mod counting;
pub mod derivational;
pub mod events;
mod evolve;
pub mod form;
pub mod grammatical;
mod harmonic;
mod interactions;
mod kin;
pub mod lexical;
pub mod loans;
mod phonemicize;
pub mod prosodic;
mod replay;
mod shifts;
pub mod split;
pub mod sporadic;
mod state;

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use catalogue::ChangeKind;
pub use derivational::FormationChange;
pub use events::{Cause, FormChange, GrammarChange, GrammarEvent, Innovation, NewParadigm};
pub use events::{Conversion, LexicalChange, Successor, WordLoss};
pub use evolve::{Branch, Evolved, evolve, possible_laws};
use form::{Unit, loose_word};
pub(crate) use grammatical::words_in;
pub use loans::Exposure;
pub use prosodic::ProsodyChange;
pub use replay::{Replayed, replay};
pub use split::{LostSound, SoundPair, Split, SplitOutcome};
pub use sporadic::{SporadicChange, SporadicKind};

use crate::lexicon::LexemeId;
use crate::lexicon::kinship::KinshipChange;
use crate::lexicon::numerals::NumeralChange;
use crate::phonology::catalogue::StressRule;
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::rule::{Frame, Rule};
use crate::phonology::segment::Segment;
use crate::phonology::word::{Tone, Word};

/// What set a change off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// The language's own drift, not contact or any world event.
    Internal,
    /// A neighbour's language had undergone the same law not long before.
    Neighbour {
        /// Its node id.
        language: String,
    },
}

impl Trigger {
    /// The neighbour that the law came from, by node id.
    #[must_use]
    pub fn neighbour(&self) -> Option<&str> {
        match self {
            Self::Neighbour { language } => Some(language),
            _ => None,
        }
    }
}

/// A lexeme a law changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Affected {
    pub lexeme: LexemeId,
    /// Its form just before the law.
    pub before: Word,
    /// Its form just after.
    pub after: Word,
}

/// One sound law as it applied on a branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SoundChange {
    pub name: String,
    pub kind: ChangeKind,
    /// Its rules, applied in order.
    pub rules: Vec<Rule>,
    /// The epoch it belongs to, counted from 1.
    pub epoch: u32,
    /// The start of that epoch, in years before the present.
    pub date_bp: u32,
    pub trigger: Trigger,
    /// Every lexeme it changed, in lexicon order.
    pub affected: Vec<Affected>,
    /// For a law that made new sounds only in some surroundings, what
    /// became of them: allophones still, or phonemes. Those that fared
    /// alike are one split.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub splits: Vec<Split>,
}

impl SoundChange {
    /// Whether it made nothing but allophones.
    #[must_use]
    pub fn is_allophonic(&self) -> bool {
        self.splits.iter().any(Split::is_whole_law)
    }

    /// Whether it would change `word` in more than its allophones.
    fn would_change(&self, word: &[Unit], frame: Frame<'_>) -> bool {
        let Some(mut after) = form::law_applied(&self.rules, word, frame, true) else {
            return false;
        };
        let mut before = word.to_vec();
        for s in self.splits.iter().filter(|s| s.is_allophonic()) {
            let back = s.restore_map();
            split::restore(&mut before, &back);
            split::restore(&mut after, &back);
        }
        before != after
    }

    /// The rules that changed a word, applied in the frame `word` of the
    /// parent. Of a law on both voiceless and voiced stops, in a language
    /// without the voiced ones, only half can be inferred.
    #[must_use]
    pub fn rules_at_work(&self, word: Frame<'_>) -> Vec<&Rule> {
        let mut works = vec![false; self.rules.len()];
        for a in &self.affected {
            let mut form = form::units_of(&a.before, 0);
            for (rule, works) in self.rules.iter().zip(&mut works) {
                let rule = std::slice::from_ref(rule);
                if let Some(next) = form::law_applied(rule, &form, word, true) {
                    form = next;
                    *works = true;
                }
            }
        }
        let shown = self.rules.iter().zip(&works);
        shown.filter(|(_, works)| **works).map(|(r, _)| r).collect()
    }
}

/// How an earlier law bears on a later one.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum InteractionKind {
    /// The earlier law made forms the later one applied to.
    Feeds,
    /// The earlier law removed forms the later one would have applied to.
    Bleeds,
    /// Had the later law come first, it would have made forms the earlier
    /// one applies to: their order kept the earlier law from applying.
    Counterfeeds,
    /// Had the later law come first, it would have removed forms the
    /// earlier one applied to.
    Counterbleeds,
}

/// Evidence for the relative order of two laws.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Interaction {
    /// Index of the earlier law in the branch's `sound_changes`.
    pub earlier: usize,
    /// Index of the later law.
    pub later: usize,
    pub kind: InteractionKind,
    /// Lexemes that show it, in lexicon order.
    pub lexemes: Vec<LexemeId>,
}

/// Everything that happened on the edge from a parent to this language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct History {
    /// When the branch began: the parent's date, in years before present.
    pub start_bp: u32,
    /// The daughter's date.
    pub end_bp: u32,
    pub epoch_years: u32,
    /// The sound laws in the order they applied: the relative chronology.
    pub sound_changes: Vec<SoundChange>,
    pub interactions: Vec<Interaction>,
    /// Changes of single words, in order. Those of an epoch come after its
    /// laws. No word they struck is evidence in `interactions` or in what
    /// became of a split.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sporadic_changes: Vec<SporadicChange>,
    /// How the laws moved the parent's vowels, for a chain-shift chart:
    /// each change of vowel quality, credited to the parent's vowel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vowel_shifts: Vec<VowelShift>,
    /// The parent's allophonic rules whose sounds the branch began with,
    /// in the parent's order, and what became of those sounds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inherited: Vec<InheritedAllophony>,
    /// The rule that stressed the words that had no stress after the last
    /// law; absent when no word needed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restressed_by: Option<StressRule>,
    /// What happened over the branch to the secondary stress and the tone
    /// rules.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prosody_changes: Vec<ProsodyChange>,
    /// What happened to the grammar, in order. Within an epoch these come
    /// after the sound laws, whose output they act on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grammar_changes: Vec<GrammarChange>,
    /// Concepts whose word was replaced, in the order it happened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lexical_changes: Vec<LexicalChange>,
    /// Concepts that were left without a word, in the order it happened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lexical_losses: Vec<WordLoss>,
    /// Inherited words that are another part of speech at the end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conversions: Vec<Conversion>,
    /// What happened over the branch to the ways of making words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formation_changes: Vec<FormationChange>,
    /// What happened to the way of counting. The number words that came
    /// with it are among the lexical changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub numeral_changes: Vec<NumeralChange>,
    /// Which relatives came to share a term, or no longer do. The words are
    /// among the lexical changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinship_changes: Vec<KinshipChange>,
}

/// For each lexeme a daughter inherited, where each segment of its form
/// stood in the parent's form (`None` for an inserted segment).
pub type Alignments = BTreeMap<LexemeId, Vec<Option<u16>>>;

/// For each inherited word, what changed each sound of the parent's form on
/// the branch, in order.
pub type Causes = BTreeMap<LexemeId, Vec<Vec<causes::Cause>>>;

/// A segment of a word at some moment of a branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageUnit {
    /// The phoneme, as an analyst of the time would have it.
    pub seg: Segment,
    pub tone: Option<Tone>,
    /// Where it stood in the word's form at the start of the branch; `None`
    /// if inserted.
    pub source: Option<u16>,
}

/// The forms, at some moment of a branch, of the words that survive it.
pub type Stage = BTreeMap<LexemeId, Vec<StageUnit>>;

/// One of the parent's allophonic rules, as the branch inherited it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InheritedAllophony {
    /// The rule's name in the parent.
    pub name: String,
    /// The rule itself: the rules of one law share its name.
    pub rule: Rule,
    /// What became of its new sounds; those that fared alike are one split.
    pub splits: Vec<Split>,
}

impl InheritedAllophony {
    /// Whether all its sounds are still allophones.
    #[must_use]
    pub fn is_allophonic(&self) -> bool {
        self.splits.iter().any(Split::is_whole_law)
    }
}

/// A law's change of one of the parent's vowels to a new quality, in some
/// or all of the places that vowel still occurred.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VowelShift {
    /// The law, counted from 1 in the order the laws applied.
    pub law: usize,
    /// The parent's vowel (its quality: short and oral).
    pub from: Segment,
    /// The quality the law gave it.
    pub to: Segment,
    /// Where `to` sits, as in a vowel measure: the daughter's measured mean
    /// when `to` is a vowel of the daughter, else the parent's vowel moved
    /// as far as the law moves the cardinal vowels.
    pub height: u16,
    pub backness: u16,
    /// How many of the parent vowel's occurrences in the lexicon the law
    /// changed to `to`, out of how many it could have changed: those that
    /// were not already `to` just before the law. A conditioned change,
    /// such as reduction in final syllables, changes only a few.
    pub changed: u32,
    pub of: u32,
}

/// When a word changed: the epoch, and the place among its changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub epoch: u32,
    phase: Phase,
    /// Its place in the log of laws or that of sporadic changes.
    pub index: usize,
}

/// What comes after what within an epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Phase {
    Laws,
    Sporadic,
    /// The law that sets up vowel harmony.
    Harmony,
}

impl Place {
    /// Whether the word changed alone, and not by a law.
    #[must_use]
    pub fn is_sporadic(self) -> bool {
        self.phase == Phase::Sporadic
    }

    /// Whether the grammar of the epoch had changed already.
    #[must_use]
    pub fn follows_grammar(self) -> bool {
        self.phase == Phase::Harmony
    }
}

/// A change of one word.
#[derive(Clone, Copy, Debug)]
pub struct WordStep<'a> {
    pub at: Place,
    pub lexeme: LexemeId,
    pub before: &'a Word,
    pub after: &'a Word,
}

impl History {
    /// The law that set up vowel harmony, if one did. It is the last, and
    /// comes after everything else that happened on the branch.
    #[must_use]
    pub fn harmonizing_law(&self) -> Option<usize> {
        let mut events = self.grammar_changes.iter().map(|c| &c.event);
        let arose = events.any(|e| matches!(e, GrammarEvent::HarmonyArose { .. }));
        self.sound_changes.len().checked_sub(1).filter(|_| arose)
    }

    /// Every change of a word by a law or alone, in the order it happened.
    #[must_use]
    pub fn word_steps(&self) -> Vec<WordStep<'_>> {
        let harmonizing = self.harmonizing_law();
        let laws = self.sound_changes.iter().enumerate();
        let laws = laws.flat_map(|(index, c)| {
            let phase = if harmonizing == Some(index) {
                Phase::Harmony
            } else {
                Phase::Laws
            };
            let at = Place {
                epoch: c.epoch,
                phase,
                index,
            };
            c.affected.iter().map(move |a| WordStep {
                at,
                lexeme: a.lexeme,
                before: &a.before,
                after: &a.after,
            })
        });
        let single = self.sporadic_changes.iter().enumerate();
        let single = single.map(|(index, c)| WordStep {
            at: Place {
                epoch: c.epoch,
                phase: Phase::Sporadic,
                index,
            },
            lexeme: c.lexeme,
            before: &c.before,
            after: &c.after,
        });
        let mut all: Vec<WordStep<'_>> = laws.chain(single).collect();
        all.sort_by_key(|s| (s.at, s.lexeme));
        all
    }

    /// The languages that words were borrowed from, in the order of the first
    /// loan, and how many came from each.
    #[must_use]
    pub fn lenders(&self) -> Vec<(&str, usize)> {
        let mut out: Vec<(&str, usize)> = Vec::new();
        for c in &self.lexical_changes {
            let Successor::Loan { from, .. } = &c.successor else {
                continue;
            };
            match out.iter_mut().find(|(l, _)| l == from) {
                Some((_, n)) => *n += 1,
                None => out.push((from, 1)),
            }
        }
        out
    }

    /// For the new sounds of each law or inherited rule that are allophones
    /// in the daughter, latest first, the map from each back to its source: the order in
    /// which to apply them to the laws' output to get phonemic forms.
    #[must_use]
    pub fn restore_maps(&self) -> Vec<BTreeMap<Segment, Segment>> {
        self.sound_changes
            .iter()
            .rev()
            .flat_map(|c| &c.splits)
            .chain(self.inherited.iter().rev().flat_map(|i| &i.splits))
            .filter(|s| s.is_allophonic())
            .map(Split::restore_map)
            .collect()
    }

    /// Segments the laws produced, as the daughter's phonemes.
    #[must_use]
    pub fn phonemic(&self, segs: &[Segment]) -> Vec<Segment> {
        let mut out = segs.to_vec();
        for back in self.restore_maps() {
            for s in &mut out {
                if let Some(&source) = back.get(s) {
                    *s = source;
                }
            }
        }
        out
    }
}

/// A word's sounds, as those of a stage are given.
pub(crate) fn stage_units(word: &Word) -> Vec<StageUnit> {
    let units = form::units_of(word, 0);
    let unit = |u: &Unit| StageUnit {
        seg: u.seg,
        tone: u.tone,
        source: None,
    };
    units.iter().map(unit).collect()
}

/// A word as said at a stage, syllabified loosely by `base`; the stages do
/// not keep its stress.
pub(crate) fn stage_word(units: &[StageUnit], base: &Phonotactics) -> Option<Word> {
    let units: Vec<Unit> = units
        .iter()
        .map(|u| Unit {
            seg: u.seg,
            stressed: false,
            secondary: false,
            tone: u.tone,
            morph: 0,
            seam: false,
            origin: None,
            source: u.source,
        })
        .collect();
    loose_word(&units, base)
}

/// Keeps the items whose flag is set.
fn select<T: Clone>(items: &[T], keep: &[bool]) -> Vec<T> {
    items
        .iter()
        .zip(keep)
        .filter(|(_, k)| **k)
        .map(|(x, _)| x.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phonology::rule::WORD_EDGES;

    #[test]
    fn a_rule_that_changed_no_word_is_not_at_work() {
        let word = |s: &str| -> Word { s.parse().expect("parses") };
        let affected = |(k, (before, after)): (u32, (&str, &str))| Affected {
            lexeme: LexemeId(k),
            before: word(before),
            after: word(after),
        };
        let mut law = SoundChange {
            name: "palatalization".to_owned(),
            kind: ChangeKind::Palatalization,
            rules: ["k > t͡ʃ / _ i", "ɡ > d͡ʒ / _ i", "t͡ʃ > ʃ / # _"]
                .map(|r| r.parse().expect("parses"))
                .to_vec(),
            epoch: 1,
            date_bp: 1000,
            trigger: Trigger::Internal,
            affected: (0..).zip([("a.ki", "a.t͡ʃi")]).map(affected).collect(),
            splits: Vec::new(),
        };
        let shown = |law: &SoundChange| -> Vec<String> {
            let rules = law.rules_at_work(WORD_EDGES);
            rules.iter().map(ToString::to_string).collect()
        };
        assert_eq!(shown(&law), [law.rules[0].to_string()]);
        // The third is fed by the first.
        law.affected = (0..).zip([("ki", "ʃi")]).map(affected).collect();
        assert_eq!(
            shown(&law),
            [law.rules[0].to_string(), law.rules[2].to_string()]
        );
    }
}
