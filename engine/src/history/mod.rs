//! The diachronic engine: turning a parent language into a daughter through
//! ordered, logged sound laws (DESIGN.md "Diachronic engine").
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

pub mod catalogue;
pub mod form;
mod interactions;
pub mod lexical;
pub mod split;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use catalogue::ChangeKind;
use form::{
    NO_MORPH, Unit, apply_law, finish, loose_word, restress, segments, units_of, units_of_segments,
};
pub use lexical::{LexicalChange, Successor};
pub use split::{LostSound, SoundPair, Split, SplitOutcome};

use crate::data::Catalogue;
use crate::grammar::catalogue::Host;
use crate::grammar::{Cell, Grammar, Morpheme, Paradigm, Placement, Syntax};
use crate::lexicon::{Lexeme, LexemeId, Lexicon, Origin};
use crate::phonology::allophony::{self, AllophonicRule};
use crate::phonology::catalogue::StressRule;
use crate::phonology::inventory::Inventory;
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::Prosody;
use crate::phonology::rule::{Edge, Frame, Rule};
use crate::phonology::segment::{Segment, Vowel};
use crate::phonology::vowel_space::quality;
use crate::phonology::word::{Morph, Word};
use crate::phonology::{orthography, vowel_space};
use crate::record::{Language, Phonology, Rendering};
use crate::rng::{Seed, Stream};

/// What set a change off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// The language's own drift, not contact or any world event.
    Internal,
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
    /// became of them: allophones still, or phonemes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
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
    /// How the laws moved the parent's vowels, for a chain-shift chart:
    /// each change of vowel quality, credited to the parent's vowel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vowel_shifts: Vec<VowelShift>,
    /// The parent's allophonic rules whose sounds the branch began with,
    /// in the parent's order, and what became of those sounds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inherited: Vec<InheritedAllophony>,
    /// The rule that gave stress back to words whose stressed vowel the laws
    /// removed, after the last law; absent when no word needed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restressed_by: Option<StressRule>,
    /// Concepts whose word was replaced, in the order it happened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lexical_changes: Vec<LexicalChange>,
}

/// For each lexeme a daughter inherited, where each segment of its form
/// stood in the parent's form (`None` for an inserted segment).
pub type Alignments = BTreeMap<LexemeId, Vec<Option<u16>>>;

/// One of the parent's allophonic rules, as the branch inherited it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InheritedAllophony {
    /// The rule's name in the parent.
    pub name: String,
    /// The rule itself: the rules of one law share its name.
    pub rule: Rule,
    pub split: Split,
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

/// A law that can be drawn.
struct Candidate {
    name: String,
    kind: ChangeKind,
    rules: Vec<Rule>,
    weight: u32,
}

/// One paradigm cell, traced through the history.
struct CellTrace {
    /// The cell's words: particles before, the inflected word, particles
    /// after. Each unit's morph is the index of its morpheme in the cell's
    /// morpheme list, when the parent's form could be segmented.
    words: Vec<Vec<Unit>>,
    /// Whether each word bears stress in the parent; particles do not.
    stressed: Vec<bool>,
    /// The exponent each of the parent cell's morphemes realizes, `None`
    /// for the stem.
    exponents: Vec<Option<usize>>,
    /// Whether the inflected word was segmented into its morphemes. It is
    /// not when the parent's form had to be repaired.
    traced: bool,
}

/// The forms of a language as the laws run.
struct State {
    lexemes: Vec<Vec<Unit>>,
    cells: Vec<Vec<CellTrace>>,
    /// Each exponent on its own, with an open edge on its stem side.
    exponents: Vec<(Vec<Unit>, (Edge, Edge))>,
    /// The question particle, if there is one.
    question: Option<Vec<Unit>>,
}

impl State {
    /// Applies a law to every form; `word` is the frame of a whole word.
    fn apply(&mut self, rules: &[Rule], word: Frame<'_>) {
        for l in &mut self.lexemes {
            *l = apply_law(rules, l, word, true);
        }
        for cell in self.cells.iter_mut().flatten() {
            for w in &mut cell.words {
                *w = apply_law(rules, w, word, true);
            }
        }
        if let Some(q) = &mut self.question {
            *q = apply_law(rules, q, word, true);
        }
        for (e, (left, right)) in &mut self.exponents {
            let frame = Frame {
                left: *left,
                right: *right,
                ..word
            };
            *e = apply_law(rules, e, frame, false);
        }
    }

    /// Maps new sounds back to their sources in every form.
    fn restore(&mut self, back: &BTreeMap<Segment, Segment>) {
        for l in &mut self.lexemes {
            *l = split::restore(l, back);
        }
        for cell in self.cells.iter_mut().flatten() {
            for w in &mut cell.words {
                *w = split::restore(w, back);
            }
        }
        for (e, _) in &mut self.exponents {
            *e = split::restore(e, back);
        }
        if let Some(q) = &mut self.question {
            *q = split::restore(q, back);
        }
    }

    /// Gives stress back to the words that lost their stressed vowel, by the
    /// stress rule that the other words show. Returns the rule if any word
    /// needed it.
    fn restress(&mut self, parent: &Phonology) -> Option<StressRule> {
        let base = &parent.phonotactics;
        let words: Vec<Word> = all_word_units(self)
            .iter()
            .filter_map(|u| loose_word(u, base))
            .collect();
        let rule = derive_stress(&parent.prosody, &words)?;
        let mut any = false;
        let mut fix = |units: &mut Vec<Unit>| {
            let next = restress(units, rule, (&parent.prosody, base));
            any |= next != *units;
            *units = next;
        };
        self.lexemes.iter_mut().for_each(&mut fix);
        for cell in self.cells.iter_mut().flatten() {
            for (w, _) in cell
                .words
                .iter_mut()
                .zip(&cell.stressed)
                .filter(|(_, s)| **s)
            {
                fix(w);
            }
        }
        any.then_some(rule)
    }

    /// The segments that occur in words: the current phonemes.
    fn phonemes(&self) -> BTreeSet<Segment> {
        self.phonemes_in_use(&vec![true; self.lexemes.len()])
    }

    /// The segments that occur in the lexemes in use, the paradigms and the
    /// question particle.
    fn phonemes_in_use(&self, alive: &[bool]) -> BTreeSet<Segment> {
        self.lexemes
            .iter()
            .zip(alive)
            .filter(|(_, a)| **a)
            .flat_map(|(l, _)| l)
            .chain(
                self.cells
                    .iter()
                    .flatten()
                    .flat_map(|c| c.words.iter().flatten()),
            )
            .chain(self.question.iter().flatten())
            .map(|u| u.seg)
            .collect()
    }
}

fn edges_of(placement: Placement) -> (Edge, Edge) {
    match placement {
        Placement::Prefix => (Edge::Word, Edge::Open),
        Placement::Suffix => (Edge::Open, Edge::Word),
        Placement::ParticleBefore | Placement::ParticleAfter => (Edge::Word, Edge::Word),
    }
}

/// Segments a parent cell into morphemes, as `Morphology::inflect` built
/// it: prefixes (outermost first), stem, suffixes in the inflected word,
/// then the particles before and after it as words of their own.
fn trace_cell(grammar: &Grammar, host: Host, cell: &Cell) -> CellTrace {
    let morph = &grammar.morphology;
    let pairs: Vec<_> = morph
        .host_categories(host)
        .iter()
        .map(|c| c.category)
        .zip(cell.grams.iter().cloned())
        .collect();
    let found = morph.exponents_for(host, &pairs);
    let index =
        |e: &crate::grammar::Exponent| morph.exponents.iter().position(|x| std::ptr::eq(x, e));
    let placed = |p: Placement| -> Vec<Option<usize>> {
        found
            .iter()
            .filter(|e| e.placement == p && !e.form.0.is_empty())
            .map(|e| index(e))
            .collect()
    };
    let mut prefixes = placed(Placement::Prefix);
    prefixes.reverse();
    let suffixes = placed(Placement::Suffix);
    let mut before = placed(Placement::ParticleBefore);
    before.reverse();
    let after = placed(Placement::ParticleAfter);

    let in_word = prefixes.len() + 1 + suffixes.len();
    let mut exponents: Vec<Option<usize>> = prefixes;
    exponents.push(None);
    exponents.extend(suffixes);
    exponents.extend(before.iter().copied());
    exponents.extend(after.iter().copied());
    let main = before.len();

    let shaped = cell.words.len() == before.len() + 1 + after.len()
        && cell.morphemes.len() == exponents.len();
    let concat: Vec<Segment> = cell
        .morphemes
        .iter()
        .take(in_word)
        .flat_map(|m| m.form.0.iter().copied())
        .collect();
    let traced = shaped && cell.words.get(main).is_some_and(|w| w.segments() == concat);

    let words = cell
        .words
        .iter()
        .enumerate()
        .map(|(j, w)| {
            if !shaped {
                return units_of(w, NO_MORPH);
            }
            if j != main {
                // A particle: its morpheme follows the inflected word's.
                let k = in_word + if j < main { j } else { j - 1 };
                return units_of(w, u16::try_from(k).unwrap_or(NO_MORPH));
            }
            let mut units = units_of(w, NO_MORPH);
            if traced {
                let mut pos = 0;
                for (k, m) in cell.morphemes.iter().take(in_word).enumerate() {
                    for u in units.iter_mut().skip(pos).take(m.form.0.len()) {
                        u.morph = u16::try_from(k).unwrap_or(NO_MORPH);
                    }
                    pos += m.form.0.len();
                }
            }
            units
        })
        .collect();
    CellTrace {
        words,
        stressed: cell.words.iter().map(|w| w.stress.is_some()).collect(),
        exponents,
        traced,
    }
}

fn initial_state(parent: &Language) -> State {
    let grammar = &parent.grammar;
    State {
        lexemes: parent
            .lexicon
            .lexemes
            .iter()
            .map(|l| units_of(&l.form, NO_MORPH))
            .collect(),
        cells: grammar
            .paradigms
            .iter()
            .map(|p| {
                p.cells
                    .iter()
                    .map(|c| trace_cell(grammar, p.host, c))
                    .collect()
            })
            .collect(),
        exponents: grammar
            .morphology
            .exponents
            .iter()
            .map(|e| {
                (
                    units_of_segments(&e.form.0, NO_MORPH),
                    edges_of(e.placement),
                )
            })
            .collect(),
        question: grammar
            .syntax
            .question_particle
            .as_ref()
            .map(|w| units_of(w, NO_MORPH)),
    }
}

/// The laws available now: catalogue laws not yet used that the language
/// is eligible for.
fn candidates(
    cat: &Catalogue,
    parent: &Language,
    used: &BTreeSet<String>,
    phonemes: &BTreeSet<Segment>,
) -> Vec<Candidate> {
    let d = &cat.sound_changes;
    let has_stress = parent.phonology.prosody.stress.is_some();
    d.laws
        .iter()
        .filter(|l| !used.contains(&l.name) && l.eligible(phonemes, has_stress))
        .map(|l| Candidate {
            name: l.name.clone(),
            kind: l.kind,
            rules: l.rules.clone(),
            weight: l.weight,
        })
        .collect()
}

fn changed_count(rules: &[Rule], lexemes: &[Vec<Unit>], alive: &[bool], word: Frame<'_>) -> usize {
    lexemes
        .iter()
        .zip(alive)
        .filter(|(l, a)| **a && apply_law(rules, l, word, true) != **l)
        .count()
}

/// Draws and applies the laws of a branch. `ids` names the lexemes of the
/// state, and `life` says when each was in use: a law is drawn, and its
/// effects logged, by the words in use in its epoch. Returns the log and
/// the stages of the lexicon: before the first law, then after each.
fn run_laws(
    cat: &Catalogue,
    parent: &Language,
    state: &mut State,
    rng: &mut Stream,
    branch: &Branch<'_>,
    ids: &[LexemeId],
    life: &lexical::Outcome,
) -> (Vec<SoundChange>, Vec<Vec<Vec<Unit>>>) {
    let d = &cat.sound_changes;
    let t = &d.timing;
    let base = &parent.phonology.phonotactics;
    let word = base.word_frame();
    let epochs = branch.epochs(t.epoch_years);
    let mut used = branch.used.clone();
    let mut log = Vec::new();
    let mut stages = vec![state.lexemes.clone()];
    for epoch in 1..=epochs {
        let date_bp = branch.epoch_start(epoch, t.epoch_years);
        let alive: Vec<bool> = ids.iter().map(|id| life.alive(*id, epoch)).collect();
        let n = rng.range_inclusive(t.laws_per_epoch_min, t.laws_per_epoch_max);
        for _ in 0..n {
            let phonemes = state.phonemes_in_use(&alive);
            let pool: Vec<Candidate> = candidates(cat, parent, &used, &phonemes)
                .into_iter()
                .filter(|c| {
                    changed_count(&c.rules, &state.lexemes, &alive, word) >= d.min_affected_words
                })
                .collect();
            let Some(law) = rng.choose_weighted(&pool, |c| c.weight) else {
                break;
            };
            let before = state.lexemes.clone();
            state.apply(&law.rules, word);
            let affected = before
                .iter()
                .zip(&state.lexemes)
                .zip(ids)
                .zip(&alive)
                .filter(|(_, alive)| **alive)
                .map(|(pair, _)| pair)
                .filter(|((b, a), _)| b != a)
                .filter_map(|((b, a), id)| {
                    Some(Affected {
                        lexeme: *id,
                        before: loose_word(b, base)?,
                        after: loose_word(a, base)?,
                    })
                })
                .collect();
            used.insert(law.name.clone());
            log.push(SoundChange {
                name: law.name.clone(),
                kind: law.kind,
                rules: law.rules.clone(),
                epoch,
                date_bp,
                trigger: Trigger::Internal,
                affected,
                split: None,
            });
            stages.push(state.lexemes.clone());
        }
    }
    (log, stages)
}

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

/// The stress rule that predicts where stress falls in every word that
/// kept its stress: the parent's if it still fits, else the first that
/// does, else lexical stress. A language without stress stays without.
fn derive_stress(parent: &Prosody, words: &[Word]) -> Option<StressRule> {
    let parent_rule = parent.stress?;
    let stressed: Vec<&Word> = words.iter().filter(|w| w.stress.is_some()).collect();
    let fits = |rule: StressRule| {
        let p = Prosody {
            stress: Some(rule),
            ..parent.clone()
        };
        stressed
            .iter()
            .all(|w| p.stress_position(w, None) == w.stress)
    };
    [
        parent_rule,
        StressRule::Initial,
        StressRule::Penultimate,
        StressRule::Final,
        StressRule::Antepenultimate,
        StressRule::Second,
        StressRule::WeightSensitive,
    ]
    .into_iter()
    .filter(|r| *r != StressRule::Lexical)
    .find(|r| fits(*r))
    .or(Some(StressRule::Lexical))
}

/// The affixes' new forms: each one's most frequent realization in the
/// paradigms (ties go to the first seen), or, for an affix no paradigm
/// shows, its own evolution with the stem side left open.
fn exponent_forms(parent: &Grammar, state: &State) -> Vec<Morph> {
    let mut seen: BTreeMap<usize, Vec<(Morph, usize)>> = BTreeMap::new();
    for cell in state.cells.iter().flatten().filter(|c| c.traced) {
        for (k, e) in cell.exponents.iter().enumerate() {
            let Some(e) = *e else { continue };
            let affix = matches!(
                parent.morphology.exponents.get(e).map(|x| x.placement),
                Some(Placement::Prefix | Placement::Suffix)
            );
            if !affix {
                continue;
            }
            let m = Morph(
                cell.words
                    .iter()
                    .flatten()
                    .filter(|u| usize::from(u.morph) == k)
                    .map(|u| u.seg)
                    .collect(),
            );
            let tally = seen.entry(e).or_default();
            match tally.iter_mut().find(|(x, _)| *x == m) {
                Some((_, n)) => *n += 1,
                None => tally.push((m, 1)),
            }
        }
    }
    state
        .exponents
        .iter()
        .enumerate()
        .map(|(i, (units, _))| {
            let best = seen.get(&i).and_then(|t| {
                t.iter()
                    .enumerate()
                    .max_by_key(|(order, (_, n))| (*n, std::cmp::Reverse(*order)))
                    .map(|(_, (m, _))| m.clone())
            });
            best.unwrap_or_else(|| Morph(segments(units)))
        })
        .collect()
}

/// The words of every form that counts for phonotactics: the lexicon, the
/// paradigm cells and the question particle.
fn all_word_units(state: &State) -> Vec<&Vec<Unit>> {
    state
        .lexemes
        .iter()
        .chain(state.cells.iter().flatten().flat_map(|c| c.words.iter()))
        .chain(&state.question)
        .collect()
}

fn finish_all(units: &[&Vec<Unit>], pt: &Phonotactics, prosody: &Prosody) -> Vec<Word> {
    units
        .iter()
        .filter_map(|u| finish(u, pt, prosody))
        .collect()
}

/// The daughter's phonotactics and prosody, from its forms.
fn rebuild_phonology(
    cat: &Catalogue,
    parent: &Language,
    state: &State,
    inventory: &Inventory,
) -> (Phonotactics, Prosody) {
    let base = &parent.phonology.phonotactics;
    let prefs = &cat.phonology.syllables.epenthetic;
    let units = all_word_units(state);
    let loose: Vec<Word> = units.iter().filter_map(|u| loose_word(u, base)).collect();
    // First pass: syllabify by the clusters that occur, allowing anything
    // the forms show.
    let mut open = Phonotactics::from_words(base, &loose, inventory, prefs);
    open.onset_required = false;
    open.hiatus = true;
    let words = finish_all(&units, &open, &parent.phonology.prosody);
    let prosody = Prosody {
        stress: derive_stress(&parent.phonology.prosody, &words),
        ..parent.phonology.prosody.clone()
    };
    // The phonotactics are exactly what the finished words show.
    let pt = Phonotactics::from_words(base, &words, inventory, prefs);
    (pt, prosody)
}

/// The parent's allophonic rules that were not in the forms the branch
/// began with (those whose sounds cannot be mapped back, such as a rule
/// that neutralizes two phonemes) and that the daughter keeps: still
/// allowed by its inventory, and still visibly active.
fn inherited_allophony(
    cat: &Catalogue,
    parent: &Language,
    spoken: &[AllophonicRule],
    inventory: &Inventory,
    phonotactics: &Phonotactics,
    words: &[&Word],
) -> Vec<AllophonicRule> {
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
                .is_none_or(|c| c.eligible(inventory))
        })
        .filter(|r| {
            words
                .iter()
                .filter(|w| {
                    let segs = w.segments();
                    r.rule.apply_in(&segs, phonotactics.word_frame()) != segs
                })
                .count()
                >= cat.allophony.min_affected_words
        })
        .cloned()
        .collect()
}

/// The daughter's paradigms: the parent's cells as their words evolved,
/// segmented into morphemes where the parent's form could be.
fn daughter_paradigms(
    parent: &Grammar,
    state: &State,
    exponent_forms: &[Morph],
    stems: &BTreeMap<LexemeId, Vec<Segment>>,
    pt: &Phonotactics,
    prosody: &Prosody,
) -> Vec<Paradigm> {
    parent
        .paradigms
        .iter()
        .zip(&state.cells)
        .map(|(p, traces)| Paradigm {
            lexeme: p.lexeme,
            host: p.host,
            cells: p
                .cells
                .iter()
                .zip(traces)
                .map(|(cell, trace)| {
                    let words = trace
                        .words
                        .iter()
                        .filter_map(|u| finish(u, pt, prosody))
                        .collect();
                    let morphemes = cell
                        .morphemes
                        .iter()
                        .enumerate()
                        .map(|(k, m)| {
                            let realized: Vec<Segment> = trace
                                .words
                                .iter()
                                .flatten()
                                .filter(|u| usize::from(u.morph) == k)
                                .map(|u| u.seg)
                                .collect();
                            // Particles are traced even where the inflected
                            // word could not be segmented.
                            let form = if trace.traced || !realized.is_empty() {
                                Morph(realized)
                            } else {
                                match trace.exponents.get(k).copied().flatten() {
                                    Some(e) => exponent_forms.get(e).cloned().unwrap_or_default(),
                                    None => {
                                        Morph(stems.get(&p.lexeme).cloned().unwrap_or_default())
                                    }
                                }
                            };
                            Morpheme {
                                form,
                                gloss: m.gloss.clone(),
                            }
                        })
                        .collect();
                    Cell {
                        grams: cell.grams.clone(),
                        words,
                        morphemes,
                    }
                })
                .collect(),
        })
        .collect()
}

/// One edge of the family tree, as [`evolve`] runs it.
#[derive(Clone, Copy, Debug)]
pub struct Branch<'a> {
    /// The daughter's node id, which names its random streams.
    pub id: &'a str,
    /// The parent's date, in years before the present.
    pub start_bp: u32,
    /// The daughter's date.
    pub end_bp: u32,
    /// The laws already applied on the lineage above this branch. A law
    /// applies at most once along a lineage, so each stage of a language's
    /// history has changes of its own.
    pub used: &'a BTreeSet<String>,
    /// The id for the branch's first new word. Ids are unique across the
    /// family, so lexemes with one id are always cognate.
    pub first_lexeme_id: u32,
}

impl Branch<'_> {
    /// How many epochs the branch is cut into.
    #[must_use]
    pub fn epochs(&self, epoch_years: u32) -> u32 {
        self.start_bp
            .saturating_sub(self.end_bp)
            .div_ceil(epoch_years.max(1))
    }

    /// The years an epoch (counted from 1) covers: all of `epoch_years`,
    /// except that the last epoch stops at the daughter's date.
    #[must_use]
    pub fn epoch_length(&self, epoch: u32, epoch_years: u32) -> u32 {
        self.epoch_start(epoch, epoch_years)
            .saturating_sub(self.end_bp)
            .min(epoch_years)
    }

    /// The start of an epoch (counted from 1), in years before the present.
    #[must_use]
    pub fn epoch_start(&self, epoch: u32, epoch_years: u32) -> u32 {
        self.start_bp
            .saturating_sub(epoch.saturating_sub(1) * epoch_years)
    }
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

/// Evolves `parent` into a daughter along one edge of the tree. Returns the
/// daughter, the history of the branch, and how the daughter's inherited
/// words align with their etyma.
#[must_use]
pub fn evolve(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    branch: &Branch<'_>,
) -> (Language, History, Alignments) {
    let id = branch.id;
    let stream = |name: &str| Stream::new(seed, &format!("{id}/{name}"));
    let t = &cat.sound_changes.timing;
    let mut rng = stream("history");

    // Which words are replaced, and when. New words join the forms from the
    // start, so every law of the branch shapes them.
    let span = lexical::Span {
        id: id.to_owned(),
        epochs: (1..=branch.epochs(t.epoch_years))
            .map(|e| lexical::Epoch {
                start_bp: branch.epoch_start(e, t.epoch_years),
                years: branch.epoch_length(e, t.epoch_years),
            })
            .collect(),
        first_id: branch.first_lexeme_id,
    };
    let lexical_changes = lexical::draw(seed, cat, parent, &span);
    let life = lexical::outcome(&parent.lexicon, &lexical_changes);
    let mut state = initial_state(parent);
    let mut ids: Vec<LexemeId> = parent.lexicon.lexemes.iter().map(|l| l.id).collect();
    for c in &lexical_changes {
        if let Successor::NewWord { source } = &c.successor {
            state.lexemes.push(units_of(source, NO_MORPH));
            ids.push(c.new);
        }
    }

    // Sound change acts on how words are said: the branch begins with the
    // parent's allophones in its forms.
    let survivors: BTreeSet<LexemeId> = life.survivors().collect();
    let keep: Vec<bool> = ids.iter().map(|i| survivors.contains(i)).collect();
    let (spoken, stages) = speak(parent, &mut state, &keep);
    let (mut log, law_stages) = run_laws(cat, parent, &mut state, &mut rng, branch, &ids, &life);

    // From here on only the words that survive count: the forms the
    // daughter's phonology is analysed from.
    state.lexemes = select(&state.lexemes, &keep);
    let mut stages: Vec<Vec<Vec<Unit>>> = stages.iter().map(|s| select(s, &keep)).collect();
    let law_stages: Vec<Vec<Vec<Unit>>> = law_stages.iter().map(|s| select(s, &keep)).collect();
    let ids = select(&ids, &keep);
    // A word that lost its stressed vowel is stressed anew before its sounds
    // are analysed, since stress may be what makes a sound predictable.
    let restressed_by = state.restress(&parent.phonology);

    let word = parent.phonology.phonotactics.word_frame();
    let laws: Vec<&[Rule]> = log.iter().map(|c| c.rules.as_slice()).collect();
    let mut interactions = interactions::find(
        &law_stages,
        &laws,
        &ids,
        word,
        cat.sound_changes.max_interaction_examples,
    );
    // A new word is evidence only for laws after it entered.
    for i in &mut interactions {
        let epoch = log.get(i.earlier).map_or(0, |c| c.epoch);
        i.lexemes.retain(|l| life.alive(*l, epoch));
    }
    interactions.retain(|i| !i.lexemes.is_empty());
    let changes: Vec<&[Rule]> = spoken
        .iter()
        .map(|r| std::slice::from_ref(&r.rule))
        .chain(laws)
        .collect();
    stages.extend(law_stages.iter().skip(1).cloned());
    let splits = split::follow(&changes, &stages, spoken.len(), word);
    let (kept_allophony, law_allophony, mut inherited) =
        phonemicize(&spoken, &mut log, splits, &stages, &mut state, word);
    let all_stages = stages;
    // The vowel shifts are those of the parent's own words.
    let from_parent: Vec<bool> = ids.iter().map(|i| !life.born.contains_key(i)).collect();
    let stages: Vec<Vec<Vec<Unit>>> = law_stages.iter().map(|s| select(s, &from_parent)).collect();

    // The daughter's forms and phonemes.
    let exponent_forms = exponent_forms(&parent.grammar, &state);
    let inventory = Inventory::from_segments(
        state
            .phonemes()
            .into_iter()
            .chain(exponent_forms.iter().flat_map(|m| m.0.iter().copied())),
    );
    // Change `k` (the parent's rules, then the laws) led to stage `k + 1`.
    let since = |k: usize| -> Vec<(Option<usize>, &Vec<Vec<Unit>>)> {
        let law = |s: usize| s.checked_sub(spoken.len()).filter(|&n| n > 0);
        (0..).map(law).zip(&all_stages).skip(k + 1).collect()
    };
    for (k, i) in inherited.iter_mut().enumerate() {
        i.split.note_lost(&inventory, &since(k));
    }
    for (k, c) in log.iter_mut().enumerate() {
        if let Some(s) = &mut c.split {
            s.note_lost(&inventory, &since(spoken.len() + k));
        }
    }
    let (phonotactics, prosody) = rebuild_phonology(cat, parent, &state, &inventory);

    let units: BTreeMap<LexemeId, &Vec<Unit>> = ids.iter().copied().zip(&state.lexemes).collect();
    let mut alignments = Alignments::new();
    let lexemes: Vec<Lexeme> = life
        .survivors()
        .filter_map(|lid| {
            let u = units.get(&lid)?;
            let concepts = life.concepts.get(&lid).cloned().unwrap_or_default();
            let form = finish(u, &phonotactics, &prosody);
            match parent.lexicon.get(lid) {
                Some(l) => {
                    alignments.insert(lid, u.iter().map(|x| x.source).collect());
                    Some(Lexeme {
                        concepts,
                        form: form.unwrap_or_else(|| l.form.clone()),
                        origin: Origin::Inherited,
                        ..l.clone()
                    })
                }
                None => {
                    let pos = concepts
                        .first()
                        .and_then(|c| cat.lexicon.concept(c))
                        .map(|c| c.pos)?;
                    Some(Lexeme {
                        id: lid,
                        concepts,
                        pos,
                        form: form?,
                        origin: Origin::NewWord,
                    })
                }
            }
        })
        .collect();
    let lexicon = Lexicon {
        lexemes,
        colour_stage: parent.lexicon.colour_stage.clone(),
    };
    let stems: BTreeMap<LexemeId, Vec<Segment>> = lexicon
        .lexemes
        .iter()
        .map(|l| (l.id, l.form.segments()))
        .collect();
    let mut morphology = parent.grammar.morphology.clone();
    for (e, form) in morphology.exponents.iter_mut().zip(&exponent_forms) {
        e.form = form.clone();
    }
    let grammar = Grammar {
        syntax: Syntax {
            question_particle: state
                .question
                .as_ref()
                .and_then(|q| finish(q, &phonotactics, &prosody)),
            ..parent.grammar.syntax.clone()
        },
        paradigms: daughter_paradigms(
            &parent.grammar,
            &state,
            &exponent_forms,
            &stems,
            &phonotactics,
            &prosody,
        ),
        morphology,
    };

    let words: Vec<&Word> = lexicon.lexemes.iter().map(|l| &l.form).collect();
    // The parent's allophony acts on the forms the laws left, which the
    // daughter's own allophonic laws give back from its phonemic forms.
    let surfaced: Vec<Word> = words
        .iter()
        .map(|w| allophony::surface(&law_allophony, &phonotactics, w))
        .collect();
    let mut allophony = kept_allophony;
    allophony.extend(law_allophony);
    allophony.extend(inherited_allophony(
        cat,
        parent,
        &spoken,
        &inventory,
        &phonotactics,
        &surfaced.iter().collect::<Vec<_>>(),
    ));
    let vowel_space = vowel_space::generate(
        &cat.phonology.vowel_space,
        &inventory,
        &mut stream("phonology/vowel-space"),
    );
    let vowel_allophones = vowel_space::allophones(
        &cat.phonology.vowel_space,
        &vowel_space,
        &allophony::vowel_changes(&allophony, &words, &phonotactics),
    );
    // One romanization serves the whole family: the same conventions as
    // the proto-language's, drawn from the same stream.
    let orthography = orthography::generate(
        &cat.romanization,
        &inventory,
        !prosody.tones.is_empty(),
        &mut Stream::new(seed, "proto/orthography"),
    );
    let renderings = lexicon
        .lexemes
        .iter()
        .map(|l| {
            let surface = allophony::surface(&allophony, &phonotactics, &l.form);
            (
                l.id.0,
                Rendering {
                    spelling: orthography.spell(&l.form),
                    surface: (surface != l.form).then_some(surface),
                },
            )
        })
        .collect();
    // Named once the whole family exists, so names stay distinct.
    let name = id.to_uppercase();

    let language = Language {
        name,
        phonology: Phonology {
            inventory,
            phonotactics,
            prosody,
            allophony,
            vowel_space,
            vowel_allophones,
        },
        orthography,
        lexicon,
        renderings,
        grammar,
    };
    // A shift that ends in a vowel of the daughter ends at its measured
    // place, so the arrows of a merger meet at one point.
    let counts = vowel_changes(&stages);
    let vowel_shifts = vowel_space::allophones(
        &cat.phonology.vowel_space,
        &parent.phonology.vowel_space,
        &counts.keys().copied().collect(),
    )
    .into_iter()
    .filter_map(|s| {
        let (from, to) = (s.phoneme.vowel()?, s.allophone.vowel()?);
        let &(changed, of) = counts.get(&(s.rule - 1, from, to))?;
        let measured = language
            .phonology
            .vowel_space
            .iter()
            .find(|m| m.vowel == s.allophone);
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
    .collect();
    let history = History {
        start_bp: branch.start_bp,
        end_bp: branch.end_bp,
        epoch_years: t.epoch_years,
        sound_changes: log,
        interactions,
        vowel_shifts,
        inherited,
        restressed_by,
        lexical_changes,
    };
    (language, history, alignments)
}

/// Puts the parent's allophones into the forms, rule by rule, where the
/// rule's new sounds can be mapped back to one source each (a split, in
/// the sense of [`split`]): every such rule is recorded in the history. Only
/// the lexemes flagged in `keep`, those that survive the branch, are
/// evidence, as they are when [`split::follow`] judges the outcome; judged
/// by other words, a rule could act on the forms and be missing from the
/// history. Returns those rules and the stages of the lexemes: before them,
/// then after each.
fn speak(
    parent: &Language,
    state: &mut State,
    keep: &[bool],
) -> (Vec<AllophonicRule>, Vec<Vec<Vec<Unit>>>) {
    let word = parent.phonology.phonotactics.word_frame();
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
        let keeps = split::new_sounds(&before, &after).is_some_and(|back| {
            split::predictable(rules, &back, &after.iter().collect::<Vec<_>>(), word)
        });
        if keeps {
            state.apply(rules, word);
            spoken.push(r.clone());
            stages.push(state.lexemes.clone());
        }
    }
    (spoken, stages)
}

/// Settles which new sounds are allophones. `splits` holds one entry per
/// change: the parent's rules in `spoken`, then the laws in `log`. Each
/// split still allophonic in the lexemes is checked against every word,
/// latest change first; if it holds, its new sounds are mapped back to
/// their sources everywhere. Returns the daughter's allophonic rules from
/// the parent's and from the laws, each in order, and the record of the
/// parent's rules; the laws' splits go into the log.
fn phonemicize(
    spoken: &[AllophonicRule],
    log: &mut [SoundChange],
    splits: Vec<Option<Split>>,
    stages: &[Vec<Vec<Unit>>],
    state: &mut State,
    word: Frame<'_>,
) -> (
    Vec<AllophonicRule>,
    Vec<AllophonicRule>,
    Vec<InheritedAllophony>,
) {
    let n = spoken.len();
    let rules_of = |k: usize, log: &[SoundChange]| -> Vec<Rule> {
        if k < n {
            vec![spoken[k].rule.clone()]
        } else {
            log[k - n].rules.clone()
        }
    };
    let mut kept = BTreeSet::new();
    let mut settled: Vec<Option<Split>> = Vec::new();
    for (k, s) in splits.into_iter().enumerate().rev() {
        let s = s.map(|mut s| {
            if s.outcome == SplitOutcome::Allophonic {
                let back = s.restore_map();
                let words = all_word_units(state);
                if split::predictable(&rules_of(k, log), &back, &words, word) {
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
        settled.push(s);
    }
    settled.reverse();
    let mut inherited = Vec::new();
    for (k, s) in settled.into_iter().enumerate() {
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
                        .any(|w| apply_law(std::slice::from_ref(*r), w, word, true) != *w)
                })
                .map(|r| AllophonicRule {
                    name: change.name.clone(),
                    rule: r.clone(),
                })
        })
        .collect();
    (from_parent, from_laws, inherited)
}

impl History {
    /// For each law or inherited rule whose new sounds are allophones in
    /// the daughter, latest first, the map from each new sound back to its source: the order in
    /// which to apply them to the laws' output to get phonemic forms.
    #[must_use]
    pub fn restore_maps(&self) -> Vec<BTreeMap<Segment, Segment>> {
        self.sound_changes
            .iter()
            .rev()
            .filter_map(|c| c.split.as_ref())
            .chain(self.inherited.iter().rev().map(|i| &i.split))
            .filter(|s| s.outcome == SplitOutcome::Allophonic)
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

/// Replays a branch on the parent's lexicon: its lexical changes, then its
/// laws on every word, inherited or new, stressing anew the words that lost
/// their stress, finishing the forms with the daughter's phonotactics and prosody and mapping the new sounds that are
/// allophones back to their sources. For a daughter made by [`evolve`],
/// this gives exactly its lexicon's ids and forms, in order.
#[must_use]
pub fn replay(
    parent: &Language,
    history: &History,
    phonotactics: &Phonotactics,
    prosody: &Prosody,
) -> Vec<(LexemeId, Option<Word>)> {
    let life = lexical::outcome(&parent.lexicon, &history.lexical_changes);
    let mut sources: BTreeMap<LexemeId, &Word> = parent
        .lexicon
        .lexemes
        .iter()
        .map(|l| (l.id, &l.form))
        .collect();
    for c in &history.lexical_changes {
        if let Successor::NewWord { source } = &c.successor {
            sources.insert(c.new, source);
        }
    }
    life.survivors()
        .map(|id| {
            let Some(form) = sources.get(&id) else {
                return (id, None);
            };
            let word = parent.phonology.phonotactics.word_frame();
            let mut units = units_of(form, NO_MORPH);
            for i in &history.inherited {
                units = apply_law(std::slice::from_ref(&i.rule), &units, word, true);
            }
            for change in &history.sound_changes {
                units = apply_law(&change.rules, &units, word, true);
            }
            if let Some(rule) = history.restressed_by {
                let p = &parent.phonology;
                units = restress(&units, rule, (&p.prosody, &p.phonotactics));
            }
            for back in history.restore_maps() {
                units = split::restore(&units, &back);
            }
            (id, finish(&units, phonotactics, prosody))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phonology::ipa::parse_segments;
    use crate::phonology::rule::WORD_EDGES;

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
    fn the_epochs_cover_the_branch_exactly() {
        let used = BTreeSet::new();
        for (start_bp, end_bp) in [(3000, 2400), (3000, 2000), (700, 0), (400, 0)] {
            let b = Branch {
                id: "a",
                start_bp,
                end_bp,
                used: &used,
                first_lexeme_id: 0,
            };
            let lengths: Vec<u32> = (1..=b.epochs(500))
                .map(|e| b.epoch_length(e, 500))
                .collect();
            assert_eq!(lengths.iter().sum::<u32>(), start_bp - end_bp);
            assert!(lengths.iter().all(|&y| (1..=500).contains(&y)));
        }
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
