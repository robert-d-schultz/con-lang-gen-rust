//! A language in the middle of a branch: its forms as strings of units, its
//! grammar, and the two things that change them, sound laws and grammatical
//! events. Everything here is deterministic: [`super::grammatical`] draws
//! the events, and a replay applies the logged ones to the same effect.

mod enact;
mod inflected;

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use super::events::LexicalChange;
use super::form::{
    NO_MORPH, Unit, apply_law_to, finish, loose_syllabify, loose_word, restress, segments,
    sounds_of, tones, units_of, units_of_segments,
};
use super::loans::adapt;
use super::{StageUnit, harmonic, split};
use crate::data::Catalogue;
use crate::grammar::terms::{Category, Host, MorphType, Person};
use crate::grammar::{
    CategorySystem, Cell, Exponent, Expression, Grammar, Morpheme, Morphology, Paradigm, Placement,
    Process, SoundPair, StemPlace, Suppletion, Syntax, inflection,
};
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::{ConceptId, Gram};
use crate::lexicon::forms::FormMaker;
use crate::phonology::Phonology;
use crate::phonology::catalogue::Side;
use crate::phonology::catalogue::StressRule;
use crate::phonology::harmony::Harmony;
use crate::phonology::inventory::Inventory;
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::{Prosody, place_of_stress};
use crate::phonology::rule::{Edge, Frame, Rule};
use crate::phonology::segment::Segment;
use crate::phonology::tone::ToneRule;
use crate::phonology::word::{Morph, Tone, Word};

/// One paradigm cell, traced through the history.
#[derive(Clone)]
pub(super) struct CellTrace {
    /// The value of every category of the host.
    pub grams: Vec<(Category, Gram)>,
    /// The cell's words: particles before, the inflected word, particles
    /// after. Each unit's morph is the index of its morpheme in
    /// `exponents`, when the form could be segmented.
    pub words: Vec<Vec<Unit>>,
    /// Which word is the inflected one; the others are particles, which
    /// bear no stress.
    pub main: usize,
    /// The exponent each morpheme realizes, `None` for the stem: prefixes
    /// (outermost first), stem, suffixes, then the particles before and
    /// after.
    pub exponents: Vec<Option<usize>>,
    /// Whether the inflected word was segmented into its morphemes. It is
    /// not when the parent's form had to be repaired.
    pub traced: bool,
}

#[derive(Clone)]
pub(super) struct ParadigmTrace {
    pub lexeme: LexemeId,
    pub host: Host,
    /// The person, if it is a personal pronoun.
    pub person: Option<Person>,
    /// The gloss of the stem.
    pub gloss: String,
    pub cells: Vec<CellTrace>,
}

/// An exponent on its own, as if said with an open edge on its stem side.
#[derive(Clone)]
pub(super) struct ExponentTrace {
    /// Its place in the grammar. The form is out of date: `units` has it.
    pub info: Exponent,
    pub units: Vec<Unit>,
    /// Its other shape, for the words that take second shapes.
    pub second: Option<Vec<Unit>>,
    /// Whether it is still in use. Exponents keep their index for good.
    pub live: bool,
}

impl ExponentTrace {
    /// Whether it can be heard, at least in some words.
    pub const fn is_overt(&self) -> bool {
        !self.units.is_empty() || self.info.process.is_some()
    }

    const fn reduplicates(&self) -> Option<bool> {
        match self.info.process {
            Some(Process::Reduplication { whole }) => Some(whole),
            _ => None,
        }
    }

    const fn stem_change(&self) -> Option<(StemPlace, &Vec<SoundPair>)> {
        match &self.info.process {
            Some(Process::StemChange { place, pairs }) => Some((*place, pairs)),
            _ => None,
        }
    }
}

/// What has been done to every form since the branch began.
#[derive(Clone)]
enum Step {
    Law(Vec<Rule>),
    Restored(BTreeMap<Segment, Segment>),
}

/// What made allophones: a change, or its bearing on one sound; its rules,
/// and the map from each new sound back to its source.
type Allophones = (Vec<Rule>, BTreeMap<Segment, Segment>);

/// What building a new form needs to know of the language as it stands.
struct Ground {
    /// The allophony still at work, latest change first.
    living: Vec<Allophones>,
    stress: Option<StressRule>,
    /// Each exponent's usual form.
    usual: Vec<Shapes>,
    /// The vowel to break up hard clusters with, if the language has none.
    easing: Option<Segment>,
}

/// Forms and how often each occurs, in the order they were met.
type Tally = Vec<(Vec<Unit>, usize)>;

/// An exponent's usual form, in each of its shapes.
#[derive(Clone)]
pub(super) struct Shapes {
    pub first: Vec<Unit>,
    /// Only if it is another than the first.
    pub second: Option<Vec<Unit>>,
}

impl Shapes {
    /// The shape for a word, which may be one that takes second shapes.
    fn of(&self, second: bool) -> &Vec<Unit> {
        let other = self.second.as_ref().filter(|_| second);
        other.unwrap_or(&self.first)
    }

    const fn only(first: Vec<Unit>) -> Self {
        Self {
            first,
            second: None,
        }
    }
}

#[derive(Clone)]
pub(super) struct State<'a> {
    /// The parent's phonology, by which forms are syllabified until the
    /// daughter's exists.
    parent: &'a Phonology,
    /// The ids of `lexemes`.
    pub ids: Vec<LexemeId>,
    pub lexemes: Vec<Vec<Unit>>,
    pub paradigms: Vec<ParadigmTrace>,
    pub exponents: Vec<ExponentTrace>,
    /// The question particle, if there is one.
    pub question: Option<Vec<Unit>>,
    pub syntax: Syntax,
    /// Categories and type. Its own exponents are left empty.
    pub morphology: Morphology,
    /// Every change so far that made allophones, in order.
    allophony: Vec<Allophones>,
    /// Whether vowel harmony, the parent's or a new one, is a rule.
    harmonic: bool,
    /// The harmony that came up on this branch.
    arose: Option<Harmony>,
    /// The words that take the second shapes of affixes that have two.
    second: BTreeSet<LexemeId>,
    /// The gender of the parent's nouns.
    pub genders: BTreeMap<LexemeId, Gram>,
    /// The inflection class of the parent's words outside the main ones.
    pub classes: BTreeMap<LexemeId, u8>,
    /// The stems of another origin. The form in the first part is out of
    /// date.
    pub suppletive: Vec<(Suppletion, Vec<Unit>)>,
    /// The parent's grammar and words, to follow a form it had.
    origin: &'a Language,
    steps: Vec<Step>,
}

const fn edges_of(placement: Placement) -> (Edge, Edge) {
    match placement {
        Placement::Prefix => (Edge::Word, Edge::Open),
        Placement::Suffix => (Edge::Open, Edge::Word),
        Placement::ParticleBefore | Placement::ParticleAfter => (Edge::Word, Edge::Word),
    }
}

fn same_grams(a: &[(Category, Gram)], b: &[(Category, Gram)]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

fn morph_index(k: usize) -> u16 {
    u16::try_from(k).unwrap_or(NO_MORPH)
}

/// Units with their morpheme set, as part of a longer word.
fn in_morph(units: &[Unit], k: usize) -> impl Iterator<Item = Unit> + '_ {
    let morph = morph_index(k);
    units.iter().map(move |u| Unit { morph, ..*u })
}

fn unstressed(units: &[Unit]) -> Vec<Unit> {
    units
        .iter()
        .map(|u| Unit {
            stressed: false,
            ..*u
        })
        .collect()
}

/// What is left of a word that joins another as an affix: its first
/// syllable, without the coda.
pub(super) fn reduced(units: &[Unit], base: &Phonotactics) -> Vec<Unit> {
    let kept = loose_syllabify(&segments(units), base)
        .and_then(|w| w.syllables.first().map(|s| s.onset.len() + 1))
        .unwrap_or(units.len());
    units.iter().take(kept).copied().collect()
}

/// Segments a parent cell into morphemes. A morpheme whose gloss is that of
/// no exponent is the stem.
fn trace_cell(
    grammar: &Grammar,
    (host, person): (Host, Option<Person>),
    class: Option<u8>,
    cell: &Cell,
) -> CellTrace {
    let morph = &grammar.morphology;
    let grams: Vec<(Category, Gram)> = morph
        .categories_of(host, person)
        .iter()
        .map(|c| c.category)
        .zip(cell.grams.iter().cloned())
        .collect();
    let found = inflection::fitting(morph.exponents.iter().enumerate(), class, &grams);
    let exponents: Vec<Option<usize>> = cell
        .morphemes
        .iter()
        .map(|m| {
            let mut same = found.iter().copied();
            same.find(|&i| morph.exponents[i].gloss() == m.gloss)
        })
        .collect();
    let placement = |k: usize| exponents[k].map(|e| morph.exponents[e].placement);
    let count = |p: Placement| {
        (0..exponents.len())
            .filter(|&k| placement(k) == Some(p))
            .count()
    };
    let before = count(Placement::ParticleBefore);
    let particles = before + count(Placement::ParticleAfter);
    let in_word = exponents.len() - particles;
    let shaped =
        cell.words.len() == particles + 1 && exponents.iter().filter(|e| e.is_none()).count() == 1;
    let concat: Vec<Segment> = cell
        .morphemes
        .iter()
        .take(in_word)
        .flat_map(|m| m.form.0.iter().copied())
        .collect();
    let main = before.min(cell.words.len().saturating_sub(1));
    let traced = shaped && cell.words[main].segments() == concat;
    let words = cell
        .words
        .iter()
        .enumerate()
        .map(|(j, w)| {
            if shaped && j != main {
                // A particle: its morpheme follows the inflected word's.
                return units_of(w, morph_index(in_word + if j < main { j } else { j - 1 }));
            }
            let mut units = units_of(w, NO_MORPH);
            if traced {
                let mut pos = 0;
                for (k, m) in cell.morphemes.iter().take(in_word).enumerate() {
                    for u in units.iter_mut().skip(pos).take(m.form.0.len()) {
                        u.morph = morph_index(k);
                    }
                    pos += m.form.0.len();
                }
            }
            units
        })
        .collect();
    CellTrace {
        grams,
        words,
        main,
        exponents,
        traced,
    }
}

/// The rules that say where stress falls, the simplest first.
const PREDICTABLE: [StressRule; 6] = [
    StressRule::Initial,
    StressRule::Penultimate,
    StressRule::Final,
    StressRule::Antepenultimate,
    StressRule::Second,
    StressRule::WeightSensitive,
];

/// The stress rule that predicts where stress falls in every word that
/// kept its stress: the parent's if it still fits, else the first that
/// does, else lexical stress. A language without stress stays without.
pub(super) fn derive_stress(parent: &Prosody, words: &[Word]) -> Option<StressRule> {
    rule_that_fits(parent.stress?, |rule| {
        let mut stressed = words.iter().filter(|w| w.stress.is_some());
        stressed.all(|w| place_of_stress(rule, w.len(), |s| w.is_heavy(s), None) == w.stress)
    })
}

fn rule_that_fits(parent: StressRule, fits: impl Fn(StressRule) -> bool) -> Option<StressRule> {
    std::iter::once(parent)
        .chain(PREDICTABLE)
        .filter(|r| *r != StressRule::Lexical)
        .find(|r| fits(*r))
        .or(Some(StressRule::Lexical))
}

impl<'a> State<'a> {
    /// The parent's forms at the start of a branch, with the words that
    /// enter on it.
    pub fn new(parent: &'a Language, changes: &[LexicalChange]) -> Self {
        let grammar = &parent.grammar;
        let mut state = Self {
            parent: &parent.phonology,
            ids: parent.lexicon.lexemes.iter().map(|l| l.id).collect(),
            lexemes: parent
                .lexicon
                .lexemes
                .iter()
                .map(|l| units_of(&l.form, NO_MORPH))
                .collect(),
            paradigms: grammar
                .paradigms
                .iter()
                .map(|p| ParadigmTrace {
                    lexeme: p.lexeme,
                    host: p.host,
                    person: p.person,
                    gloss: stem_gloss(grammar, p),
                    cells: p
                        .cells
                        .iter()
                        .map(|c| {
                            let class = parent.lexicon.get(p.lexeme).and_then(|l| l.class);
                            trace_cell(grammar, (p.host, p.person), class, c)
                        })
                        .collect(),
                })
                .collect(),
            exponents: grammar
                .morphology
                .exponents
                .iter()
                .map(|e| {
                    let units = |m: &Morph| {
                        let mut units = units_of_segments(&m.0, NO_MORPH);
                        let vowels = units.iter_mut().filter(|u| u.seg.is_vowel());
                        for (u, t) in vowels.zip(&e.tones) {
                            u.tone = Some(*t);
                        }
                        units
                    };
                    ExponentTrace {
                        info: e.clone(),
                        units: units(&e.form),
                        second: e.alternant.as_ref().map(units),
                        live: true,
                    }
                })
                .collect(),
            question: grammar
                .syntax
                .question_particle
                .as_ref()
                .map(|w| units_of(w, NO_MORPH)),
            syntax: grammar.syntax.clone(),
            morphology: Morphology {
                exponents: Vec::new(),
                second_shape: Vec::new(),
                suppletive: Vec::new(),
                ..grammar.morphology.clone()
            },
            allophony: Vec::new(),
            harmonic: parent.phonology.harmony.is_some(),
            arose: None,
            second: grammar.morphology.second_shape.iter().copied().collect(),
            genders: (parent.lexicon.lexemes.iter())
                .filter_map(|l| Some((l.id, l.gender.clone()?)))
                .collect(),
            classes: (parent.lexicon.lexemes.iter())
                .filter_map(|l| Some((l.id, l.class?)))
                .collect(),
            suppletive: (grammar.morphology.suppletive.iter())
                .map(|s| (s.clone(), units_of(&s.stem, NO_MORPH)))
                .collect(),
            origin: parent,
            steps: Vec::new(),
        };
        for c in changes {
            if let Some(source) = c.successor.source() {
                // A word that is yet to come has no form.
                let late = c.enters_late();
                let units = (!late).then(|| units_of(source, NO_MORPH));
                state.lexemes.push(units.unwrap_or_default());
                state.ids.push(c.new);
            }
        }
        if let Some(h) = &parent.phonology.harmony {
            let second = |l: &Vec<Unit>| h.class(&segments(l)) == Side::Second;
            let words = state.ids.iter().zip(&state.lexemes);
            state.second = words.filter(|(_, l)| second(l)).map(|(i, _)| *i).collect();
        }
        state
    }

    /// Lets a word in that comes in the middle of the branch.
    pub fn enter(&mut self, change: &LexicalChange) {
        let Some(source) = change.successor.source().filter(|_| change.enters_late()) else {
            return;
        };
        let units = units_of(source, NO_MORPH);
        self.second.remove(&change.new);
        if let Some(h) = &self.parent.harmony
            && h.class(&segments(&units)) == Side::Second
        {
            self.second.insert(change.new);
        }
        if let Some(at) = self.ids.iter().position(|i| *i == change.new) {
            self.lexemes[at] = units;
        }
    }

    /// Foreign words as the language would say them now: with the sounds, the
    /// syllables and the stress its words have, and the allophones.
    pub fn naturalized(&self, cat: &Catalogue, foreign: &[&[StageUnit]]) -> Vec<Word> {
        let ground = self.ground();
        let base = &self.parent.phonotactics;
        let mut words: Vec<Vec<Unit>> = self.words().into_iter().cloned().collect();
        for (_, back) in &ground.living {
            words.iter_mut().for_each(|w| split::restore(w, back));
        }
        let inventory = Inventory::from_segments(sounds_of(words.iter().flatten()));
        let loose = words.iter().filter_map(|w| loose_word(w, base));
        let loose: Vec<Word> = loose.collect();
        let prefs = &cat.phonology.syllables.epenthetic;
        let phonotactics = Phonotactics::from_words(base, &loose, &inventory, prefs);
        let prosody = Prosody {
            stress: ground.stress,
            ..self.parent.prosody.with_tones(&self.tones())
        };
        let harmony = self.harmony();
        let maker = FormMaker {
            words: &cat.phonology.words,
            frequency: &cat.phonology.segment_frequency,
            inventory: &inventory,
            phonotactics: &phonotactics,
            prosody: &prosody,
            harmony: harmony.as_ref(),
        };
        let one = |units: &&[StageUnit]| {
            let word = adapt(&maker, units);
            let said = self.said(&ground, &units_of(&word, NO_MORPH));
            loose_word(&said, base).unwrap_or(word)
        };
        foreign.iter().map(one).collect()
    }

    /// Makes the tones that a rule gives every word's own.
    pub fn freeze_tones(&mut self, rule: ToneRule) {
        let cells = self.paradigms.iter_mut().flat_map(|p| &mut p.cells);
        let words = cells.flat_map(|c| &mut c.words);
        for w in self
            .lexemes
            .iter_mut()
            .chain(words)
            .chain(&mut self.question)
            .chain(self.suppletive.iter_mut().map(|(_, u)| u))
        {
            let after = rule.apply(&tones(w));
            for (u, t) in w.iter_mut().filter(|u| u.seg.is_vowel()).zip(after) {
                u.tone = t;
            }
        }
    }

    /// The frame of a whole word.
    pub fn frame(&self) -> Frame<'a> {
        self.parent.word_frame()
    }

    /// Keeps the lexemes whose flag is set.
    pub fn keep(&mut self, flags: &[bool]) {
        self.lexemes = super::select(&self.lexemes, flags);
        self.ids = super::select(&self.ids, flags);
    }

    /// A lexeme's form as it stands.
    pub fn lexeme(&self, id: LexemeId) -> Option<&Vec<Unit>> {
        let at = self.ids.iter().position(|i| *i == id)?;
        self.lexemes.get(at)
    }

    /// Applies a law to every form.
    pub fn apply(&mut self, rules: &[Rule]) {
        let word = self.frame();
        let before = self.lexemes.clone();
        for l in &mut self.lexemes {
            apply_law_to(rules, l, word, true);
        }
        let made = split::parts(rules, &before, &self.lexemes, word).parts;
        let made = made.into_iter().map(|(p, _)| (p.rules, p.back));
        self.allophony.extend(made);
        for cell in self.paradigms.iter_mut().flat_map(|p| &mut p.cells) {
            for w in &mut cell.words {
                apply_law_to(rules, w, word, true);
            }
        }
        if let Some(q) = &mut self.question {
            apply_law_to(rules, q, word, true);
        }
        for (_, stem) in &mut self.suppletive {
            apply_law_to(rules, stem, word, true);
        }
        self.steps.push(Step::Law(rules.to_vec()));
        for e in &mut self.exponents {
            let (left, right) = edges_of(e.info.placement);
            // A particle is a word, which no law empties.
            let particle = e.info.placement.is_particle();
            // An affix alone has no main stress to count from.
            let frame = Frame {
                left,
                right,
                rhythm: None,
                ..word
            };
            apply_law_to(rules, &mut e.units, frame, particle);
            if let Some(second) = &mut e.second {
                apply_law_to(rules, second, frame, particle);
            }
        }
    }

    /// The lexemes that have a sample paradigm.
    /// The word that the parent had for a concept.
    pub fn parent_word(&self, concept: &ConceptId) -> Option<LexemeId> {
        let word = self.origin.lexicon.for_concept(&concept.0);
        word.map(|l| l.id)
    }

    pub fn shown_lexemes(&self) -> BTreeSet<LexemeId> {
        self.paradigms.iter().map(|p| p.lexeme).collect()
    }

    /// Gives one word new sounds. It is then said as the language would say
    /// it: stressed by its rule, and with the allophones its sounds have in
    /// their new surroundings.
    pub fn respell(&mut self, id: LexemeId, new: &[Unit]) {
        let new = self.inflected(&self.ground(), new);
        if let Some(at) = self.ids.iter().position(|i| *i == id) {
            self.lexemes[at] = new;
        }
    }

    /// Maps new sounds back to their sources in every form.
    pub fn restore(&mut self, back: &BTreeMap<Segment, Segment>) {
        for l in &mut self.lexemes {
            split::restore(l, back);
        }
        for cell in self.paradigms.iter_mut().flat_map(|p| &mut p.cells) {
            for w in &mut cell.words {
                split::restore(w, back);
            }
        }
        for e in &mut self.exponents {
            split::restore(&mut e.units, back);
            if let Some(second) = &mut e.second {
                split::restore(second, back);
            }
        }
        if let Some(q) = &mut self.question {
            split::restore(q, back);
        }
        for (_, stem) in &mut self.suppletive {
            split::restore(stem, back);
        }
        self.steps.push(Step::Restored(back.clone()));
    }

    /// The tones that the words have.
    pub fn tones(&self) -> BTreeSet<Tone> {
        let words = self.words();
        words.iter().flat_map(|w| tones(w)).flatten().collect()
    }

    /// Whether a word takes second shapes.
    fn is_second(&self, id: LexemeId) -> bool {
        self.second.contains(&id)
    }

    /// Whether two words take the same shapes of affixes.
    pub fn sides_with(&self, a: LexemeId, b: LexemeId) -> bool {
        self.is_second(a) == self.is_second(b)
    }

    /// Whether any affix in use has two shapes.
    pub fn alternates(&self) -> bool {
        self.exponents.iter().any(|e| e.live && e.second.is_some())
    }

    /// How many words take first shapes, and how many second.
    pub fn class_sizes(&self) -> [u32; 2] {
        let second = self.ids.iter().filter(|i| self.is_second(**i)).count();
        [self.ids.len() - second, second].map(|n| u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// Which words of the lexicon take second shapes.
    pub fn classes(&self) -> Vec<bool> {
        self.ids.iter().map(|i| self.is_second(*i)).collect()
    }

    /// The vowel harmony as the words show it now, if they do.
    pub fn harmony(&self) -> Option<Harmony> {
        let words = self.lexemes.iter().zip(self.classes());
        if let Some(new) = &self.arose {
            let inventory = Inventory::from_segments(self.phonemes());
            let now = new.over(&inventory);
            return now.filter(|h| harmonic::shows(h, words));
        }
        let parent = self.parent.harmony.as_ref().filter(|_| self.harmonic)?;
        harmonic::follow(parent, self.words()).filter(|h| harmonic::shows(h, words))
    }

    /// The daughter's vowel harmony: that of its words, if its inflected
    /// words and its affixes obey it too.
    pub fn lasting_harmony(&self) -> Option<Harmony> {
        let h = self.harmony()?;
        let mut paradigms = self.paradigms.iter();
        let words = paradigms.all(|p| {
            let second = self.is_second(p.lexeme);
            let side = if second { Side::Second } else { Side::First };
            let mut cells = p.cells.iter();
            cells.all(|c| h.fits(&segments(&c.words[c.main]), side))
        });
        let mut affixes = self.exponents.iter().zip(self.usual_forms());
        let affixes = affixes.all(|(e, usual)| {
            let shapes = [(Side::First, false), (Side::Second, true)];
            !e.live
                || e.info.placement.is_particle()
                || shapes
                    .iter()
                    .all(|(side, second)| h.fits(&segments(usual.of(*second)), *side))
        });
        (words && affixes).then_some(h)
    }

    /// Whether harmony has not been said to be gone.
    pub const fn is_harmonic(&self) -> bool {
        self.harmonic
    }

    /// Gives a new affix a shape for each set of vowels, while there is
    /// harmony.
    fn alternating(&self, units: &[Unit]) -> Shapes {
        let Some(h) = self.harmony() else {
            return Shapes::only(units.to_vec());
        };
        let of = |side: Side| -> Vec<Unit> {
            let shifted = |u: &Unit| Unit {
                seg: h.to_side(u.seg, side),
                ..*u
            };
            units.iter().map(shifted).collect()
        };
        let (first, second) = (of(Side::First), of(Side::Second));
        Shapes {
            second: (segments(&first) != segments(&second)).then_some(second),
            first,
        }
    }

    /// Every form that counts for phonotactics: the lexicon, the paradigm
    /// cells and the question particle.
    pub fn words(&self) -> Vec<&Vec<Unit>> {
        self.lexemes
            .iter()
            .chain(
                self.paradigms
                    .iter()
                    .flat_map(|p| &p.cells)
                    .flat_map(|c| &c.words),
            )
            .chain(&self.question)
            .chain(self.suppletive.iter().map(|(_, stem)| stem))
            .collect()
    }

    /// The parent's stress rule.
    pub const fn parent_stress(&self) -> Option<StressRule> {
        self.parent.prosody.stress
    }

    /// The rule by which the words are stressed now.
    pub fn stress_rule(&self) -> Option<StressRule> {
        let base = &self.parent.phonotactics;
        let words = self.words();
        // Most rules need no more than the vowels, so that the words are
        // seldom divided into syllables.
        let stressed: Vec<(&Vec<Unit>, usize, usize)> = (words.into_iter())
            .filter_map(|w| {
                let nuclei = || w.iter().filter(|u| u.seg.is_vowel());
                Some((w, nuclei().count(), nuclei().position(|u| u.stressed)?))
            })
            .collect();
        rule_that_fits(self.parent.prosody.stress?, |rule| {
            stressed.iter().all(|&(w, n, at)| {
                let heavy = |s| loose_word(w, base).is_some_and(|w| w.is_heavy(s));
                place_of_stress(rule, n, heavy, None) == Some(at)
            })
        })
    }

    /// The rule that most words are stressed by, if at least `share` percent
    /// of them are.
    pub fn usual_stress(&self, share: usize) -> Option<StressRule> {
        let base = &self.parent.phonotactics;
        let words = self.words().into_iter();
        let words: Vec<Word> = words
            .filter_map(|u| loose_word(u, base))
            .filter(|w| w.stress.is_some())
            .collect();
        let following = |rule: &StressRule| {
            let p = Prosody {
                stress: Some(*rule),
                ..self.parent.prosody.clone()
            };
            let fits = |w: &&Word| p.stress_position(w, None) == w.stress;
            words.iter().filter(fits).count()
        };
        // The parent's rule wins a tie.
        let rules = PREDICTABLE.into_iter().chain(self.parent_stress());
        let best = rules
            .filter(|r| *r != StressRule::Lexical)
            .max_by_key(following)?;
        (following(&best) * 100 >= words.len() * share).then_some(best)
    }

    /// Gives stress to the words that have none, by the
    /// stress rule that the other words show. Returns the rule if any word
    /// needed it.
    pub fn restress(&mut self) -> Option<StressRule> {
        let rule = self.stress_rule()?;
        self.restress_by(rule).then_some(rule)
    }

    /// Stresses by `rule` the words without stress. Says whether any was.
    pub fn restress_by(&mut self, rule: StressRule) -> bool {
        let parent = (&self.parent.prosody, &self.parent.phonotactics);
        let mut any = false;
        let mut fix = |units: &mut Vec<Unit>| {
            let next = restress(units, rule, parent);
            any |= next != *units;
            *units = next;
        };
        self.lexemes.iter_mut().for_each(&mut fix);
        self.suppletive.iter_mut().for_each(|(_, s)| fix(s));
        for cell in self.paradigms.iter_mut().flat_map(|p| &mut p.cells) {
            if let Some(w) = cell.words.get_mut(cell.main) {
                fix(w);
            }
        }
        any
    }

    /// Stresses every word but the particles by `rule`, or takes the stress
    /// away.
    pub fn shift_stress(&mut self, rule: Option<StressRule>) {
        let cells = self.paradigms.iter_mut().flat_map(|p| &mut p.cells);
        let words = cells.filter_map(|c| c.words.get_mut(c.main));
        let stems = self.suppletive.iter_mut().map(|(_, s)| s);
        for w in self.lexemes.iter_mut().chain(words).chain(stems) {
            *w = unstressed(w);
        }
        if let Some(rule) = rule {
            self.restress_by(rule);
        }
    }

    /// The segments that occur in words: the current phonemes.
    pub fn phonemes(&self) -> BTreeSet<Segment> {
        self.phonemes_in_use(&vec![true; self.lexemes.len()])
    }

    /// The segments that occur in the lexemes in use, the paradigms and the
    /// question particle.
    pub fn phonemes_in_use(&self, alive: &[bool]) -> BTreeSet<Segment> {
        // The lexemes come first.
        let used = |i: usize| alive.get(i).copied().unwrap_or(true);
        let words = self.words().into_iter().enumerate();
        sounds_of(words.filter(|(i, _)| used(*i)).flat_map(|(_, w)| w))
    }

    /// Each exponent's usual form: for an affix, its most frequent
    /// realization in the paradigms (ties go to the first seen), with the
    /// tones it most often has there, or, for one no paradigm shows, its own
    /// evolution with the stem side left open. The two shapes of an affix are
    /// counted each among the words that take it. An exponent that is not an
    /// affix has none.
    pub fn usual_forms(&self) -> Vec<Shapes> {
        let mut seen: BTreeMap<(usize, bool), Tally> = BTreeMap::new();
        let cells = self
            .paradigms
            .iter()
            .flat_map(|p| p.cells.iter().map(|c| (self.is_second(p.lexeme), c)));
        for (second, cell) in cells {
            for (k, e) in cell.exponents.iter().enumerate() {
                let Some(e) = *e else { continue };
                let info = &self.exponents[e].info;
                if !cell.traced || info.placement.is_particle() || info.process.is_some() {
                    continue;
                }
                let m = unstressed(&cell.morpheme(k));
                let second = second && self.exponents[e].second.is_some();
                let tally = seen.entry((e, second)).or_default();
                let same = |x: &[Unit]| segments(x) == segments(&m) && tones(x) == tones(&m);
                match tally.iter_mut().find(|(x, _)| same(x)) {
                    Some((_, n)) => *n += 1,
                    None => tally.push((m, 1)),
                }
            }
        }
        self.exponents
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let usual = |second: bool, own: &Vec<Unit>| {
                    let best = seen.get(&(i, second)).and_then(|t| {
                        // The sounds first, whatever their tones.
                        let of_sounds = |m: &[Unit]| -> usize {
                            let alike = t.iter().filter(|(x, _)| segments(x) == segments(m));
                            alike.map(|(_, n)| n).sum()
                        };
                        let first =
                            |m: &[Unit]| t.iter().position(|(x, _)| segments(x) == segments(m));
                        t.iter().enumerate().max_by_key(|(order, (m, n))| {
                            (of_sounds(m), Reverse(first(m)), *n, Reverse(*order))
                        })
                    });
                    best.map_or_else(|| own.clone(), |(_, (m, _))| m.clone())
                };
                let first = usual(false, &e.units);
                let second = e.second.as_ref().map(|s| usual(true, s));
                Shapes {
                    second: second.filter(|s| segments(s) != segments(&first)),
                    first,
                }
            })
            .collect()
    }

    /// The finished grammar, in the daughter's phonology.
    pub fn grammar(&mut self, pt: &Phonotactics, prosody: &Prosody) -> Grammar {
        self.follow_stem_changes();
        let usual = self.usual_forms();
        let mut syntax = self.syntax.clone();
        syntax.question_particle = self.question.as_ref().and_then(|q| finish(q, pt, prosody));
        let mut morphology = self.morphology.clone();
        morphology.exponents = self
            .exponents
            .iter()
            .zip(&usual)
            .filter(|(e, _)| e.live)
            .map(|(e, usual)| Exponent {
                process: e.info.process.clone(),
                form: Morph(segments(&usual.first)),
                alternant: usual.second.as_ref().map(|s| Morph(segments(s))),
                tones: affix_tones(&usual.first, prosody),
                ..e.info.clone()
            })
            .collect();
        // A paradigm may keep a form of an affix that says nothing on its own.
        let overt: Vec<&Exponent> = morphology
            .exponents
            .iter()
            .filter(|e| e.is_overt())
            .collect();
        morphology.kind = settle(&mut morphology.categories, &overt);
        morphology.suppletive = (self.suppletive.iter())
            .filter_map(|(s, units)| {
                let stem = finish(units, pt, prosody)?;
                Some(Suppletion { stem, ..s.clone() })
            })
            .collect();
        // While there is harmony, a word's vowels say which shapes it takes.
        let alternating = morphology.exponents.iter().any(|e| e.alternant.is_some());
        if alternating && !self.harmonic {
            let ids = self.ids.iter().copied();
            morphology.second_shape = ids.filter(|i| self.is_second(*i)).collect();
        }
        let paradigms = self
            .paradigms
            .iter()
            .map(|p| {
                let order: Vec<Category> = morphology
                    .categories_of(p.host, p.person)
                    .iter()
                    .map(|s| s.category)
                    .collect();
                let citation = self.lexeme(p.lexeme).map(|u| segments(u));
                let class = self.classes.get(&p.lexeme).copied();
                // The value that a change of the stem marks, if it does.
                let marked = |c: &CellTrace, k: usize| -> Option<String> {
                    let found = self.exponents_for(class, &c.grams).into_iter();
                    let mut e = found.map(|i| &self.exponents[i]);
                    let e = e.rfind(|e| e.stem_change().is_some())?;
                    let changed = Some(segments(&c.morpheme(k))) != citation;
                    changed.then(|| format!("{}\\{}", p.gloss, e.info.gloss()))
                };
                let cells = p.cells.iter().map(|c| Cell {
                    grams: order.iter().filter_map(|x| c.value(*x).cloned()).collect(),
                    words: c
                        .words
                        .iter()
                        .filter_map(|u| finish(u, pt, prosody))
                        .collect(),
                    morphemes: c
                        .exponents
                        .iter()
                        .enumerate()
                        .map(|(k, e)| {
                            let realized = segments(&c.morpheme(k));
                            // Particles are traced even where the inflected
                            // word could not be segmented.
                            let form = if c.traced || !realized.is_empty() {
                                Morph(realized)
                            } else {
                                match e {
                                    Some(e) => {
                                        let second = self.is_second(p.lexeme);
                                        Morph(segments(usual[*e].of(second)))
                                    }
                                    None => Morph(
                                        self.lexeme(p.lexeme)
                                            .map(|u| segments(u))
                                            .unwrap_or_default(),
                                    ),
                                }
                            };
                            Morpheme {
                                form,
                                gloss: e.map_or_else(
                                    || marked(c, k).unwrap_or_else(|| p.gloss.clone()),
                                    |e| self.exponents[e].info.gloss(),
                                ),
                            }
                        })
                        .collect(),
                });
                Paradigm {
                    lexeme: p.lexeme,
                    host: p.host,
                    person: p.person,
                    cells: cells.collect(),
                }
            })
            .collect();
        Grammar {
            syntax,
            morphology,
            paradigms,
        }
    }

    /// A cell's words as they stand, loosely syllabified.
    pub fn loose_cell(&self, cell: &CellTrace) -> Vec<Word> {
        cell.words
            .iter()
            .filter_map(|w| loose_word(w, &self.parent.phonotactics))
            .collect()
    }

    /// A lexeme's form as it stands, loosely syllabified.
    pub fn loose_word(&self, id: LexemeId) -> Option<Word> {
        loose_word(self.lexeme(id)?, &self.parent.phonotactics)
    }

    /// What is left of a lexeme's form when it becomes an affix.
    pub fn reduced(&self, id: LexemeId) -> Option<Vec<Segment>> {
        let units = self.lexeme(id)?;
        Some(segments(&reduced(units, &self.parent.phonotactics)))
    }
}

impl CellTrace {
    /// The cell's value of a category.
    pub fn value(&self, category: Category) -> Option<&Gram> {
        self.grams
            .iter()
            .find(|(c, _)| *c == category)
            .map(|(_, g)| g)
    }

    /// The units of a morpheme.
    fn morpheme(&self, k: usize) -> Vec<Unit> {
        let morph = morph_index(k);
        let units = self.words.iter().flatten();
        units.filter(|u| u.morph == morph).copied().collect()
    }
}

/// Says of each category how the exponents that can be heard express it, and
/// gives the morphological type that they add up to.
fn settle(categories: &mut [CategorySystem], overt: &[&Exponent]) -> MorphType {
    for s in &mut *categories {
        let of = |particle: bool| {
            let mut all = overt.iter().filter(|e| e.categories.contains(&s.category));
            all.any(|e| e.placement.is_particle() == particle)
        };
        s.expression = match (of(false), of(true)) {
            (true, true) => Expression::Mixed,
            (true, false) => Expression::Affix,
            (false, true) => Expression::Particle,
            // Worn away altogether, they are of neither kind or both.
            (false, false) if s.expression == Expression::Mixed => Expression::Affix,
            (false, false) => s.expression,
        };
    }
    let mut affixes = overt.iter().filter(|e| !e.placement.is_particle());
    if categories
        .iter()
        .all(|s| s.expression == Expression::Particle)
    {
        MorphType::Isolating
    } else if affixes.any(|e| e.categories.len() > 1) {
        MorphType::Fusional
    } else {
        MorphType::Agglutinating
    }
}

/// The tones of an affix that has any but the language's default tone.
fn affix_tones(units: &[Unit], prosody: &Prosody) -> Vec<Tone> {
    let Some(default) = prosody.default_tone() else {
        return Vec::new();
    };
    let own = |t: Option<Tone>| t.filter(|t| prosody.tones.contains(t));
    let all = tones(units).into_iter();
    let all: Vec<Tone> = all.map(|t| own(t).unwrap_or(default)).collect();
    if all.iter().all(|t| *t == default) {
        Vec::new()
    } else {
        all
    }
}

/// The gloss of a paradigm's stem: the one no exponent has.
fn stem_gloss(grammar: &Grammar, p: &Paradigm) -> String {
    let glosses: BTreeSet<String> = grammar
        .morphology
        .exponents
        .iter()
        .map(Exponent::gloss)
        .collect();
    p.cells
        .iter()
        .flat_map(|c| &c.morphemes)
        .find(|m| !glosses.contains(&m.gloss))
        .and_then(|m| m.gloss.split('\\').next())
        .map_or_else(|| "?".to_owned(), str::to_owned)
}
