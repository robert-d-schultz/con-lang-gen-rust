//! A language in the middle of a branch: its forms as strings of units, its
//! grammar, and the two things that change them, sound laws and grammatical
//! events. Everything here is deterministic: [`super::grammatical`] draws
//! the events, and a replay applies the logged ones to the same effect.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use super::events::LexicalChange;
use super::events::{GrammarEvent, Innovation};
use super::form::{
    NO_MORPH, Unit, apply_law_to, eased, finish, has_hard_cluster, has_vowel, loose_syllabify,
    loose_word, restress, segments, sounds_of, tones, units_of, units_of_segments,
};
use super::loans::adapt;
use super::{StageUnit, harmonic, split};
use crate::data::Catalogue;
use crate::grammar::functions::ClassifierUse;
use crate::grammar::terms::{Alignment, Category, Host, MorphType, PolarQuestion};
use crate::grammar::{
    CategorySystem, Cell, Exponent, Expression, Grammar, Lever, Morpheme, Morphology, Paradigm,
    Placement, Process, Rival, SoundPair, StemPlace, Suppletion, Syntax, inflection,
};
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::Gram;
use crate::lexicon::forms::FormMaker;
use crate::phonology::catalogue::Side;
use crate::phonology::catalogue::StressRule;
use crate::phonology::harmony::Harmony;
use crate::phonology::inventory::Inventory;
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::Prosody;
use crate::phonology::rule::{Edge, Frame, Rule};
use crate::phonology::segment::Segment;
use crate::phonology::tone::ToneRule;
use crate::phonology::word::{Morph, Tone, Word};
use crate::record::{Language, Phonology};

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

/// A change that made allophones: its rules, and the map from each new
/// sound back to its source.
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
    /// Whether the parent's vowel harmony is still a rule.
    harmonic: bool,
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
fn trace_cell(grammar: &Grammar, host: Host, class: Option<u8>, cell: &Cell) -> CellTrace {
    let morph = &grammar.morphology;
    let grams: Vec<(Category, Gram)> = morph
        .host_categories(host)
        .iter()
        .map(|c| c.category)
        .zip(cell.grams.iter().cloned())
        .collect();
    let found: Vec<usize> = morph
        .exponents
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let mut values = e.categories.iter().zip(&e.grams);
            values.all(|(c, g)| grams.iter().any(|(gc, gg)| gc == c && gg == g))
        })
        .map(|(i, _)| i)
        .collect();
    let found = inflection::by_class(found, class, |i| {
        let e = &morph.exponents[i];
        (e.class, e.categories.clone(), e.grams.clone())
    });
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
    std::iter::once(parent_rule)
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
                    gloss: stem_gloss(grammar, p),
                    cells: p
                        .cells
                        .iter()
                        .map(|c| {
                            let class = parent.lexicon.get(p.lexeme).and_then(|l| l.class);
                            trace_cell(grammar, p.host, class, c)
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
        if let Some(back) = split::new_sounds(&before, &self.lexemes)
            && split::predictable(rules, &back, &self.lexemes, word)
        {
            self.allophony.push((rules.to_vec(), back));
        }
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
        let parent = self.parent.harmony.as_ref().filter(|_| self.harmonic)?;
        let words = self.lexemes.iter().zip(self.classes());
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

    /// Whether the parent's harmony has not been said to be gone.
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
        let words: Vec<Word> = self
            .words()
            .iter()
            .filter_map(|u| loose_word(u, base))
            .collect();
        derive_stress(&self.parent.prosody, &words)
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

    /// Gives stress back to the words that lost their stressed vowel, by the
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

    fn ground(&self) -> Ground {
        let word = self.frame();
        let words = self.words().into_iter().map(Vec::as_slice);
        let mut words: Vec<Cow<'_, [Unit]>> = words.map(Cow::Borrowed).collect();
        let mut living = Vec::new();
        for (rules, back) in self.allophony.iter().rev() {
            if split::predictable(rules, back, &words, word) {
                for w in &mut words {
                    if split::has_any(w, back) {
                        split::restore(w.to_mut(), back);
                    }
                }
                living.push((rules.clone(), back.clone()));
            }
        }
        Ground {
            living,
            stress: self.stress_rule(),
            usual: self.usual_forms(),
            easing: self.easing_vowel().filter(|_| !self.has_clusters()),
        }
    }

    /// A newly built form as it is said: with the allophones its sounds
    /// have in their new surroundings.
    fn said(&self, g: &Ground, units: &[Unit]) -> Vec<Unit> {
        let mut out = units.to_vec();
        for (_, back) in &g.living {
            split::restore(&mut out, back);
        }
        for (rules, _) in g.living.iter().rev() {
            apply_law_to(rules, &mut out, self.frame(), true);
        }
        out
    }

    /// The vowel that breaks up a cluster: the parent's, if it is still there.
    pub fn easing_vowel(&self) -> Option<Segment> {
        let vowel = self.parent.phonotactics.epenthetic_vowel;
        self.phonemes().contains(&vowel).then_some(vowel)
    }

    /// Whether any word of the lexicon has a cluster that is hard to say.
    fn has_clusters(&self) -> bool {
        self.lexemes.iter().any(|l| has_hard_cluster(l))
    }

    /// The shape of that vowel in a word, which it goes with where there is
    /// harmony.
    pub fn easing_vowel_in(&self, units: &[Unit], vowel: Segment) -> Segment {
        self.harmony().map_or(vowel, |h| {
            let side = h.class(&segments(units));
            h.to_side(vowel, side)
        })
    }

    /// Breaks up the hard clusters of inflected words in a language that has
    /// none in its lexicon, where they come from affixes of a consonant.
    pub fn ease_inflection(&mut self) {
        let hard = |c: &CellTrace| has_hard_cluster(&c.words[c.main]);
        let any = self.paradigms.iter().flat_map(|p| &p.cells).any(hard);
        if !any || self.has_clusters() {
            return;
        }
        let g = self.ground();
        self.rebuild(|state, _, mut cells| {
            for c in cells.iter_mut().filter(|c| hard(c)) {
                c.words[c.main] = state.inflected(&g, &c.words[c.main]);
            }
            cells
        });
    }

    /// A newly built inflected word, stressed by the language's rule. Where
    /// stress is lexical, the stem keeps its own. A language without hard
    /// clusters allows none here either.
    fn inflected(&self, g: &Ground, units: &[Unit]) -> Vec<Unit> {
        let mended = match g.easing {
            Some(vowel) if has_hard_cluster(units) => {
                eased(units, self.easing_vowel_in(units, vowel))
            }
            _ => units.to_vec(),
        };
        let units = &mended;
        let stressed = match g.stress {
            None | Some(StressRule::Lexical) => units.clone(),
            Some(rule) => restress(
                &unstressed(units),
                rule,
                (&self.parent.prosody, &self.parent.phonotactics),
            ),
        };
        self.said(g, &stressed)
    }

    /// The exponents that a word of a class has for these values, inner
    /// first, whether they can be heard or not.
    fn exponents_for(&self, class: Option<u8>, grams: &[(Category, Gram)]) -> Vec<usize> {
        let found: Vec<usize> = (0..self.exponents.len())
            .filter(|&i| {
                let e = &self.exponents[i];
                let mut values = e.info.categories.iter().zip(&e.info.grams);
                e.live
                    && inflection::shows(&e.info.categories, grams)
                    && values.all(|(c, v)| grams.iter().any(|(gc, gv)| gc == c && gv == v))
            })
            .collect();
        let mut found = inflection::by_class(found, class, |i| {
            let e = &self.exponents[i].info;
            (e.class, e.categories.clone(), e.grams.clone())
        });
        found.sort_by_key(|&i| self.exponents[i].info.rank);
        found
    }

    /// Builds a cell from the citation form, or the stem of another origin
    /// that the word has for it, and the usual exponents of its class, in
    /// their second shapes if the word takes those. `None` if there is no
    /// such word.
    fn realize(&self, g: &Ground, id: LexemeId, grams: &[(Category, Gram)]) -> Option<CellTrace> {
        let second = self.is_second(id);
        let mut found = self.exponents_for(self.classes.get(&id).copied(), grams);
        let other = self.suppletive.iter().find(|(s, _)| {
            s.lexeme == id && grams.iter().any(|(c, g)| (*c, g) == (s.category, &s.gram))
        });
        let mut stem = other
            .map_or_else(|| self.lexeme(id), |(_, u)| Some(u))?
            .clone();
        for &i in &found {
            if let Some((place, pairs)) = self.exponents[i].stem_change()
                && let Some((at, seg)) = inflection::changed(place, pairs, &segments(&stem))
            {
                stem[at].seg = seg;
            }
        }
        found.retain(|&i| {
            let e = &self.exponents[i];
            let silent = g.usual[i].first.is_empty() && e.info.form.0.is_empty();
            e.reduplicates().is_some() || (!silent && e.info.process.is_none())
        });
        let copy = |e: usize| -> Option<Vec<Unit>> {
            let whole = self.exponents[e].reduplicates()?;
            let units = &stem[..inflection::copied(whole, &segments(&stem))];
            let plain = |u: &Unit| Unit { tone: None, ..*u };
            Some(unstressed(units).iter().map(plain).collect())
        };
        let said_as = |e: Option<usize>| match e {
            None => stem.clone(),
            Some(e) => copy(e).unwrap_or_else(|| g.usual[e].of(second).clone()),
        };
        let placed = |p: Placement, outermost_first: bool| {
            let mut v: Vec<usize> = found
                .iter()
                .copied()
                .filter(|&i| self.exponents[i].info.placement == p)
                .collect();
            if outermost_first {
                v.reverse();
            }
            v
        };
        let mut exponents: Vec<Option<usize>> = Vec::new();
        exponents.extend(placed(Placement::Prefix, true).into_iter().map(Some));
        exponents.push(None);
        exponents.extend(placed(Placement::Suffix, false).into_iter().map(Some));
        let word: Vec<Unit> = exponents
            .iter()
            .enumerate()
            .flat_map(|(k, e)| in_morph(&said_as(*e), k).collect::<Vec<_>>())
            .collect();
        let mut particles = |list: Vec<usize>| -> Vec<Vec<Unit>> {
            list.into_iter()
                .map(|e| {
                    let k = exponents.len();
                    exponents.push(Some(e));
                    let units: Vec<Unit> =
                        in_morph(&unstressed(g.usual[e].of(second)), k).collect();
                    self.said(g, &units)
                })
                .collect()
        };
        let mut words = particles(placed(Placement::ParticleBefore, true));
        let after = particles(placed(Placement::ParticleAfter, false));
        let main = words.len();
        words.push(self.inflected(g, &word));
        words.extend(after);
        Some(CellTrace {
            grams: grams.to_vec(),
            words,
            main,
            exponents,
            traced: true,
        })
    }

    /// Remakes the paradigm of a word from its stems and the usual
    /// exponents.
    fn remake(&mut self, g: &Ground, lexeme: LexemeId) {
        self.rebuild(|state, p, cells| {
            if p.lexeme != lexeme {
                return cells;
            }
            let made = |c: CellTrace| state.realize(g, p.lexeme, &c.grams).unwrap_or(c);
            cells.into_iter().map(made).collect()
        });
    }

    /// A stem of the parent's with the change of form that a value had,
    /// followed through the branch: the stem alone, and the stem in the
    /// marked form without its ending.
    fn followed(&self, stem: &[Unit], marked: (Vec<Unit>, u16)) -> (Vec<Segment>, Vec<Segment>) {
        let word = self.frame();
        let run = |mut units: Vec<Unit>| {
            for s in &self.steps {
                match s {
                    Step::Law(rules) => apply_law_to(rules, &mut units, word, true),
                    Step::Restored(back) => split::restore(&mut units, back),
                }
            }
            units
        };
        let (with, of) = marked;
        let mut with = run(with);
        with.retain(|u| u.morph == of);
        (segments(&run(stem.to_vec())), segments(&with))
    }

    /// What a value that once had an affix, or a change of stem, does to
    /// stems now: the place and the sounds of the change that the most words
    /// show, if enough do. It follows from the parent's words and the laws.
    pub fn stem_change(&self, e: usize) -> Option<(StemPlace, Vec<SoundPair>)> {
        let parent = self.origin;
        let own = parent.grammar.morphology.exponents.get(e)?;
        let [category] = own.categories[..] else {
            return None;
        };
        let system = parent.grammar.morphology.system(category)?;
        let base = (&parent.phonology.prosody, &parent.phonology.phonotactics);
        let tally = |place: StemPlace| {
            let mut all: BTreeMap<Segment, BTreeMap<Segment, usize>> = BTreeMap::new();
            let mut words = 0;
            let mut changed = 0;
            for l in &parent.lexicon.lexemes {
                let of_host = inflection::host_of(l.pos) == Some(system.host);
                if !of_host || own.class.is_some_and(|c| l.class != Some(c)) {
                    continue;
                }
                words += 1;
                let stem = units_of(&l.form, 0);
                let mut with = stem.clone();
                if let Some(Process::StemChange { place, pairs }) = &own.process {
                    if let Some((at, seg)) = inflection::changed(*place, pairs, &segments(&stem)) {
                        with[at].seg = seg;
                    }
                } else {
                    let harmony = parent.phonology.harmony.as_ref();
                    let second = parent.grammar.morphology.takes_second(harmony, l);
                    let affix = units_of_segments(&own.shape(second).0, 1);
                    with = if own.placement == Placement::Prefix {
                        [affix, with].concat()
                    } else {
                        [with, affix].concat()
                    };
                    if let Some(rule) = base.0.stress.filter(|r| *r != StressRule::Lexical) {
                        with = restress(&unstressed(&with), rule, base);
                    }
                }
                let (bare, marked) = self.followed(&stem, (with, 0));
                let (Some(i), true) = (place.of(&bare), bare.len() == marked.len()) else {
                    continue;
                };
                let same = (0..bare.len()).all(|k| k == i || bare[k] == marked[k]);
                if same && bare[i].is_vowel() == marked[i].is_vowel() {
                    let to = all.entry(bare[i]).or_default();
                    *to.entry(marked[i]).or_default() += 1;
                    changed += usize::from(bare[i] != marked[i]);
                }
            }
            (all, changed, words)
        };
        let (place, (all, changed, words)) = StemPlace::ALL
            .into_iter()
            .map(|p| (p, tally(p)))
            .max_by_key(|(p, (_, changed, _))| (*changed, Reverse(*p)))?;
        if changed * 7 < words || changed == 0 {
            return None;
        }
        let phonemes = self.phonemes();
        let pairs: Vec<SoundPair> = all
            .into_iter()
            .filter_map(|(from, to)| {
                // The usual outcome of each sound; a sound that mostly stays
                // is not in the list.
                let (to, _) = to.into_iter().max_by_key(|(s, n)| (*n, Reverse(*s)))?;
                (to != from && phonemes.contains(&to)).then_some(SoundPair { from, to })
            })
            .collect();
        (!pairs.is_empty()).then_some((place, pairs))
    }

    /// Whether an affix has worn away that the parent's grammar still had.
    pub fn worn_away(&self) -> Vec<usize> {
        let usual = self.usual_forms();
        let had = |i: usize| {
            let parent = &self.origin.grammar.morphology.exponents;
            parent.get(i).is_some_and(|e| !e.form.0.is_empty())
        };
        (0..self.exponents.len())
            .filter(|&i| {
                let e = &self.exponents[i];
                e.live
                    && had(i)
                    && e.info.process.is_none()
                    && e.info.categories.len() == 1
                    && !e.info.placement.is_particle()
                    && usual[i].first.is_empty()
            })
            .collect()
    }

    /// Whether every exponent of a class sounds as the main class's does.
    pub fn class_is_idle(&self, class: u8) -> bool {
        let usual = self.usual_forms();
        let own = (0..self.exponents.len()).filter(|&i| {
            let e = &self.exponents[i];
            e.live && e.info.class == Some(class)
        });
        own.into_iter().all(|i| {
            let e = &self.exponents[i].info;
            let main = self.exponents.iter().position(|x| {
                x.live
                    && x.info.class.is_none()
                    && (&x.info.categories, &x.info.grams) == (&e.categories, &e.grams)
            });
            main.is_some_and(|m| segments(&usual[m].first) == segments(&usual[i].first))
        })
    }

    /// Takes an exponent out of a cell. Fails if the cell cannot be
    /// segmented or nothing sayable would be left of the word.
    fn strip(&self, g: &Ground, cell: &CellTrace, e: usize) -> Option<CellTrace> {
        let Some(k) = cell.exponents.iter().position(|x| *x == Some(e)) else {
            return cell.traced.then(|| cell.clone());
        };
        let mut out = cell.clone();
        out.exponents.remove(k);
        let gone = morph_index(k);
        for w in &mut out.words {
            w.retain(|u| u.morph != gone);
            for u in w.iter_mut().filter(|u| u.morph != NO_MORPH) {
                u.morph -= u16::from(u.morph > gone);
            }
        }
        if self.exponents[e].info.placement.is_particle() {
            let before = out.words.iter().take(cell.main).any(Vec::is_empty);
            out.words.retain(|w| !w.is_empty());
            out.main -= usize::from(before);
        } else {
            if !cell.traced || !has_vowel(&out.words[out.main]) {
                return None;
            }
            out.words[out.main] = self.inflected(g, &out.words[out.main]);
        }
        Some(out)
    }

    /// Adds a new, outermost exponent of the given form to a cell.
    fn attach(&self, g: &Ground, cell: &mut CellTrace, e: usize, form: &[Unit]) {
        let k = cell.exponents.len();
        cell.exponents.push(Some(e));
        let units: Vec<Unit> = in_morph(&unstressed(form), k).collect();
        match self.exponents[e].info.placement {
            Placement::ParticleBefore => {
                cell.words.insert(0, self.said(g, &units));
                cell.main += 1;
            }
            Placement::ParticleAfter => cell.words.push(self.said(g, &units)),
            Placement::Prefix => {
                let word = [units, cell.words[cell.main].clone()].concat();
                cell.words[cell.main] = self.inflected(g, &word);
            }
            Placement::Suffix => {
                let word = [cell.words[cell.main].clone(), units].concat();
                cell.words[cell.main] = self.inflected(g, &word);
            }
        }
        self.arrange(cell);
    }

    /// Puts a cell's morphemes back in their standard order.
    fn arrange(&self, cell: &mut CellTrace) {
        let place = |k: usize| {
            cell.exponents[k].map_or((1, 0), |e| {
                let info = &self.exponents[e].info;
                let rank = i16::from(info.rank);
                match info.placement {
                    Placement::Prefix => (0, -rank),
                    Placement::Suffix => (2, rank),
                    Placement::ParticleBefore => (3, -rank),
                    Placement::ParticleAfter => (4, rank),
                }
            })
        };
        let mut order: Vec<usize> = (0..cell.exponents.len()).collect();
        order.sort_by_key(|&k| place(k));
        cell.exponents = order.iter().map(|&k| cell.exponents[k]).collect();
        for u in cell.words.iter_mut().flatten() {
            if let Some(k) = order.iter().position(|&k| morph_index(k) == u.morph) {
                u.morph = morph_index(k);
            }
        }
    }

    /// Whether a paradigm has a form that its citation form and the usual
    /// affixes do not give.
    pub fn irregular(&self) -> Vec<bool> {
        let g = self.ground();
        let sounds =
            |c: &CellTrace| -> Vec<Vec<Segment>> { c.words.iter().map(|w| segments(w)).collect() };
        self.paradigms
            .iter()
            .map(|p| {
                p.cells.iter().any(|c| {
                    let regular = self.realize(&g, p.lexeme, &c.grams);
                    regular.is_some_and(|r| sounds(&r) != sounds(c))
                })
            })
            .collect()
    }

    /// Whether two values of a category sound the same wherever the
    /// paradigms show both, all else being equal, and they do show both.
    pub fn alike(&self, category: Category, a: &Gram, b: &Gram) -> bool {
        let mut shown = false;
        for p in &self.paradigms {
            for x in p.cells.iter().filter(|c| c.value(category) == Some(a)) {
                let other: Vec<(Category, Gram)> = x
                    .grams
                    .iter()
                    .map(|(c, g)| (*c, if *c == category { b } else { g }.clone()))
                    .collect();
                for y in p.cells.iter().filter(|c| same_grams(&c.grams, &other)) {
                    shown = true;
                    let same = x.words.len() == y.words.len()
                        && x.words.iter().zip(&y.words).all(|(v, w)| {
                            v.len() == w.len()
                                && v.iter().zip(w).all(|(p, q)| {
                                    (p.seg, p.stressed, p.tone) == (q.seg, q.stressed, q.tone)
                                })
                        });
                    if !same {
                        return false;
                    }
                }
            }
        }
        shown
    }

    /// The system of a category, if the language has it.
    pub fn system(&self, category: Category) -> Option<&CategorySystem> {
        self.morphology
            .categories
            .iter()
            .find(|s| s.category == category)
    }

    /// The exponents in use that express a category.
    pub fn exponents_of(&self, category: Category) -> impl Iterator<Item = usize> + '_ {
        self.exponents
            .iter()
            .enumerate()
            .filter(move |(_, e)| e.live && e.info.categories.contains(&category))
            .map(|(i, _)| i)
    }

    /// Whether a category shares its exponents with another.
    pub fn fused(&self, category: Category) -> bool {
        self.exponents_of(category)
            .any(|e| self.exponents[e].info.categories.len() > 1)
    }

    /// The rank of a new outermost exponent.
    fn next_rank(&self, host: Host) -> u8 {
        let of_host = |c: &Category| self.system(*c).is_some_and(|s| s.host == host);
        self.exponents
            .iter()
            .filter(|e| e.live && e.info.categories.iter().any(of_host))
            .map(|e| e.info.rank)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }

    /// Changes the grammar, and the forms with it, as an event says.
    pub fn enact(&mut self, event: &GrammarEvent) {
        match event {
            GrammarEvent::RivalArose {
                lever,
                niche,
                share,
            } => {
                let rival = Rival {
                    niche: *niche,
                    share: *share,
                };
                self.syntax.adjust(*lever, |s| s.rival = Some(rival));
            }
            GrammarEvent::RivalSpread { lever, share } => self.syntax.adjust(*lever, |s| {
                if let Some(r) = &mut s.rival {
                    r.share = *share;
                }
            }),
            GrammarEvent::RivalFaded { lever } => self.syntax.adjust(*lever, |s| s.rival = None),
            GrammarEvent::RivalSettled { lever } => self.syntax.adjust(*lever, |s| {
                if let Some(r) = s.rival.take()
                    && !s.exceptions.contains(&r.niche)
                {
                    s.exceptions.push(r.niche);
                    s.exceptions.sort_unstable();
                }
            }),
            GrammarEvent::RivalWon { lever, relic, .. } => self.syntax.adjust(*lever, |s| {
                // The old exceptions had the winning setting already.
                s.value = !s.value;
                s.exceptions = relic.iter().copied().collect();
                s.rival = None;
            }),
            GrammarEvent::RelicLost { lever, niche } => self
                .syntax
                .adjust(*lever, |s| s.exceptions.retain(|n| n != niche)),
            GrammarEvent::ValuesMerged {
                category,
                kept,
                lost,
                into,
                ..
            } => self.merge_values(*category, kept, lost, into),
            GrammarEvent::CategoryLost { category } => self.lose_category(*category),
            GrammarEvent::Grammaticalized {
                category,
                host,
                innovations,
                placement,
                paradigms,
            } => {
                let new = paradigms.iter().map(|p| ParadigmTrace {
                    lexeme: p.lexeme,
                    host: *host,
                    gloss: p.gloss.clone(),
                    cells: Vec::new(),
                });
                self.paradigms.extend(new);
                // An auxiliary worn to a particle is no verb any more.
                if *category == Category::Modality {
                    let worn = |g: &Gram| innovations.iter().any(|i| i.gram == *g);
                    self.syntax.modals.retain(|m| !worn(&m.gram));
                }
                self.grammaticalize(*category, *host, innovations, *placement);
            }
            GrammarEvent::Bound { category } => self.bind(*category),
            GrammarEvent::Levelled { lexeme } => {
                let g = self.ground();
                self.remake(&g, *lexeme);
            }
            GrammarEvent::StemChanged {
                category,
                gram,
                class,
                place,
                pairs,
            } => {
                let worn = self.exponents.iter_mut().filter(|e| {
                    e.live
                        && e.info.class == *class
                        && e.info.categories == [*category]
                        && e.info.grams == [gram.clone()]
                });
                for e in worn {
                    e.info.form = Morph(Vec::new());
                    e.units.clear();
                    e.second = None;
                    e.info.process = Some(Process::StemChange {
                        place: *place,
                        pairs: pairs.clone(),
                    });
                }
                self.refresh();
            }
            GrammarEvent::SuppletionArose {
                lexeme,
                from,
                host,
                category,
                gram,
                stem,
                paradigm,
            } => {
                if let Some(units) = self.lexeme(from.lexeme).cloned() {
                    let new = Suppletion {
                        lexeme: *lexeme,
                        host: *host,
                        category: *category,
                        gram: gram.clone(),
                        stem: stem.clone(),
                    };
                    self.suppletive.push((new, units));
                }
                let g = self.ground();
                if let Some(p) = paradigm {
                    let specs = self.morphology.cell_specs(*host);
                    let cells = specs.iter().filter_map(|s| self.realize(&g, *lexeme, s));
                    let new = ParadigmTrace {
                        lexeme: *lexeme,
                        host: *host,
                        gloss: p.gloss.clone(),
                        cells: cells.collect(),
                    };
                    self.paradigms.push(new);
                }
                self.rebuild(|state, p, cells| {
                    let made = |c: CellTrace| {
                        if p.lexeme == *lexeme && c.value(*category) == Some(gram) {
                            state.realize(&g, p.lexeme, &c.grams).unwrap_or(c)
                        } else {
                            c
                        }
                    };
                    cells.into_iter().map(made).collect()
                });
            }
            GrammarEvent::SuppletionLost { lexeme } => {
                self.suppletive.retain(|(s, _)| s.lexeme != *lexeme);
                let g = self.ground();
                self.remake(&g, *lexeme);
            }
            GrammarEvent::ClassEmptied { class, kept } => {
                let moved: Vec<LexemeId> = self
                    .classes
                    .iter()
                    .filter(|(id, c)| **c == *class && !kept.contains(id))
                    .map(|(id, _)| *id)
                    .collect();
                for id in &moved {
                    self.classes.remove(id);
                }
                if kept.is_empty() {
                    for e in &mut self.exponents {
                        e.live &= e.info.class != Some(*class);
                    }
                }
                for c in self
                    .morphology
                    .classes
                    .iter_mut()
                    .filter(|c| c.id == *class)
                {
                    c.endings.clear();
                }
                let g = self.ground();
                for id in moved {
                    if self.paradigms.iter().any(|p| p.lexeme == id) {
                        self.remake(&g, id);
                    }
                }
                self.refresh();
            }
            GrammarEvent::HarmonyLost { .. } => self.harmonic = false,
            GrammarEvent::AffixesLevelled { kept } => self.level_affixes(*kept),
            GrammarEvent::QuestionParticle { source, last } => {
                let g = self.ground();
                self.question = self
                    .lexeme(source.lexeme)
                    .map(|u| self.said(&g, &unstressed(u)));
                self.syntax.polar_question = PolarQuestion::Particle;
                self.syntax.set(Lever::QuestionParticleFinal, *last);
            }
            GrammarEvent::PatternChanged {
                construction, to, ..
            } => {
                let all = &mut self.syntax.constructions;
                match to {
                    Some(p) => all.insert(*construction, *p),
                    None => all.remove(construction),
                };
            }
            GrammarEvent::LinkerChanged { linker, to, .. } => {
                self.syntax.set_linker(*linker, to.clone());
            }
            GrammarEvent::ClassifierArose { classifier } => {
                let all = &mut self.syntax.classifiers;
                if all.is_empty() {
                    self.syntax.classifier_uses.insert(ClassifierUse::Counted);
                }
                let general = all.pop();
                all.push(classifier.clone());
                all.extend(general);
            }
            GrammarEvent::ClassifierLost { concept } => {
                self.syntax.classifiers.retain(|c| c.concept != *concept);
                if self.syntax.classifiers.is_empty() {
                    self.syntax.classifier_uses.clear();
                }
            }
            GrammarEvent::ClassifierUseGained { usage } => {
                self.syntax.classifier_uses.insert(*usage);
            }
            GrammarEvent::ClassifierUseLost { usage } => {
                self.syntax.classifier_uses.remove(usage);
            }
            GrammarEvent::RangeChanged { category, from, to } => {
                // Nothing had the new range before.
                self.merge_values(*category, from, to, to);
                if *category == Category::Modality {
                    for m in self.syntax.modals.iter_mut().filter(|m| m.gram == *from) {
                        m.gram = to.clone();
                    }
                }
            }
            GrammarEvent::AuxiliaryArose { auxiliary } => {
                self.syntax.modals.push(auxiliary.clone());
            }
            GrammarEvent::AuxiliaryLost { gram } => {
                self.syntax.modals.retain(|m| m.gram != *gram);
            }
        }
    }

    /// Remakes the cells of every paradigm.
    fn rebuild(
        &mut self,
        mut make: impl FnMut(&Self, &ParadigmTrace, Vec<CellTrace>) -> Vec<CellTrace>,
    ) {
        for i in 0..self.paradigms.len() {
            let cells = std::mem::take(&mut self.paradigms[i].cells);
            let cells = make(self, &self.paradigms[i], cells);
            self.paradigms[i].cells = cells;
        }
    }

    /// Leaves each affix that has two shapes only one, and remakes the
    /// paradigms of the words that took the other.
    fn level_affixes(&mut self, kept: Side) {
        let mut g = self.ground();
        for (e, usual) in self.exponents.iter_mut().zip(&mut g.usual) {
            let shape = usual.of(kept == Side::Second).clone();
            if e.second.take().is_some() {
                e.units.clone_from(&shape);
            }
            *usual = Shapes::only(shape);
        }
        self.harmonic = false;
        self.rebuild(|state, p, cells| {
            let changes = state.is_second(p.lexeme) != (kept == Side::Second);
            if !changes {
                return cells;
            }
            let made = |c: CellTrace| state.realize(&g, p.lexeme, &c.grams).unwrap_or(c);
            cells.into_iter().map(made).collect()
        });
        self.second.clear();
        self.refresh();
    }

    fn merge_values(&mut self, category: Category, kept: &Gram, lost: &Gram, into: &Gram) {
        if category == Category::Gender {
            if let Some(rules) = &mut self.morphology.gender {
                rules.rename(&[kept, lost], into);
            }
            for g in self
                .genders
                .values_mut()
                .filter(|g| **g == *kept || **g == *lost)
            {
                *g = into.clone();
            }
        }
        self.suppletive
            .retain(|(s, _)| (s.category, &s.gram) != (category, lost));
        for (s, _) in &mut self.suppletive {
            if (s.category, &s.gram) == (category, kept) {
                s.gram = into.clone();
            }
        }
        for e in &mut self.exponents {
            for (c, g) in e.info.categories.iter().zip(&mut e.info.grams) {
                if *c == category {
                    e.live &= g != lost;
                    if g == kept {
                        *g = into.clone();
                    }
                }
            }
        }
        for s in &mut self.morphology.categories {
            if s.category == category {
                s.values.retain(|g| g != lost);
                for g in s.values.iter_mut().filter(|g| *g == kept) {
                    *g = into.clone();
                }
            }
        }
        for p in &mut self.paradigms {
            p.cells.retain(|c| c.value(category) != Some(lost));
            for (c, g) in p.cells.iter_mut().flat_map(|c| &mut c.grams) {
                if *c == category && g == kept {
                    *g = into.clone();
                }
            }
        }
        self.refresh();
        // What agrees with it loses the value too.
        if let Some(c) = category.agreeing().filter(|c| self.system(*c).is_some()) {
            self.merge_values(c, kept, lost, into);
        }
    }

    fn lose_category(&mut self, category: Category) {
        let Some(unmarked) = self
            .system(category)
            .and_then(|s| s.values.first().cloned())
        else {
            return;
        };
        self.suppletive.retain(|(s, _)| s.category != category);
        let g = self.ground();
        let own: Vec<usize> = self
            .exponents_of(category)
            .filter(|&e| self.exponents[e].info.categories.len() == 1)
            .collect();
        for p in &mut self.paradigms {
            p.cells
                .retain(|c| c.value(category).is_none_or(|v| *v == unmarked));
            for c in &mut p.cells {
                c.grams.retain(|(x, _)| *x != category);
            }
        }
        for &e in &own {
            self.exponents[e].live = false;
        }
        // What the category shared its exponents with keeps them.
        for e in &mut self.exponents {
            if let Some(at) = e.info.categories.iter().position(|c| *c == category)
                && e.info.categories.len() > 1
            {
                e.live &= e.info.grams[at] == unmarked;
                e.info.categories.remove(at);
                e.info.grams.remove(at);
            }
        }
        self.morphology
            .categories
            .retain(|s| s.category != category);
        self.rebuild(|state, p, cells| {
            cells
                .into_iter()
                .filter_map(|c| {
                    let mut bare = Some(c.clone());
                    for &e in own.iter().filter(|e| c.exponents.contains(&Some(**e))) {
                        bare = bare.and_then(|b| state.strip(&g, &b, e));
                    }
                    bare.or_else(|| state.realize(&g, p.lexeme, &c.grams))
                })
                .collect()
        });
        let morphology = &self.morphology;
        self.paradigms
            .retain(|p| !morphology.host_categories(p.host).is_empty());
        if category == Category::Interrogative {
            self.syntax.polar_question = PolarQuestion::Intonation;
        }
        if category == Category::Definiteness {
            self.syntax.article_stacks = false;
        }
        if let Some(c) = category.agreeing().filter(|c| self.system(*c).is_some()) {
            self.lose_category(c);
        }
        if self.system(Category::Gender).is_none() && self.system(Category::VerbGender).is_none() {
            self.genders.clear();
            self.morphology.gender = None;
        }
        self.refresh();
    }

    fn grammaticalize(
        &mut self,
        category: Category,
        host: Host,
        innovations: &[Innovation],
        placement: Placement,
    ) {
        let mut g = self.ground();
        let is_new = self.system(category).is_none();
        let rank = self.next_rank(host);
        if is_new {
            self.morphology.categories.push(CategorySystem {
                category,
                host,
                values: Vec::new(),
                expression: if placement.is_particle() {
                    Expression::Particle
                } else {
                    Expression::Affix
                },
                rank,
            });
        }
        // The exponents to add to the cells that have each value, and those
        // they replace.
        let mut added: Vec<(Gram, usize)> = Vec::new();
        let mut replaced: Vec<usize> = Vec::new();
        for i in innovations {
            replaced.extend(
                self.exponents_of(category)
                    .filter(|&e| self.exponents[e].info.grams == [i.gram.clone()]),
            );
            let source = i.source.as_ref().and_then(|s| self.lexeme(s.lexeme));
            let units = source.map_or_else(Vec::new, |u| {
                let u = unstressed(u);
                if placement.is_particle() {
                    self.said(&g, &u)
                } else {
                    reduced(&u, &self.parent.phonotactics)
                }
            });
            if !units.is_empty() {
                added.push((i.gram.clone(), self.exponents.len()));
            }
            let shapes = if placement.is_particle() {
                Shapes::only(units)
            } else {
                self.alternating(&units)
            };
            let units = shapes.first.clone();
            g.usual.push(shapes.clone());
            self.exponents.push(ExponentTrace {
                info: Exponent {
                    source: i.source.clone(),
                    ..Exponent::new(
                        vec![category],
                        vec![i.gram.clone()],
                        Morph(segments(&units)),
                        placement,
                        rank,
                    )
                },
                units,
                second: shapes.second,
                live: true,
            });
            for s in &mut self.morphology.categories {
                if s.category == category && !s.values.contains(&i.gram) {
                    s.values.push(i.gram.clone());
                }
            }
        }
        for &e in &replaced {
            self.exponents[e].live = false;
        }
        let specs = self.morphology.cell_specs(host);
        self.rebuild(|state, p, cells| {
            if p.host != host || state.lexeme(p.lexeme).is_none() {
                return cells;
            }
            let second = state.is_second(p.lexeme);
            specs
                .iter()
                .filter_map(|spec| {
                    let value = spec.iter().find(|(c, _)| *c == category).map(|(_, g)| g);
                    let rest: Vec<(Category, Gram)> = spec
                        .iter()
                        .filter(|(c, _)| *c != category)
                        .cloned()
                        .collect();
                    let new = added.iter().find(|(gram, _)| Some(gram) == value);
                    let wanted = if is_new { &rest } else { spec };
                    // A form that is not finite is no finite one with more.
                    let shown = inflection::shows(&[category], spec);
                    let bare =
                        category == Category::Form && !inflection::shows(&[Category::Tense], spec);
                    let old = cells.iter().filter(|_| !bare);
                    let old = old.into_iter().find(|c| same_grams(&c.grams, wanted));
                    // An existing form keeps its shape under the new marking.
                    old.and_then(|c| {
                        let mut c = c.clone();
                        for &e in &replaced {
                            if c.exponents.contains(&Some(e)) {
                                c = state.strip(&g, &c, e)?;
                            }
                        }
                        c.grams.clone_from(spec);
                        if let Some((_, e)) = new.filter(|_| shown) {
                            state.attach(&g, &mut c, *e, g.usual[*e].of(second));
                        }
                        Some(c)
                    })
                    .or_else(|| state.realize(&g, p.lexeme, spec))
                })
                .collect()
        });
        self.refresh();
    }

    /// Joins a category's particles to their hosts as affixes, worn down to
    /// a syllable.
    fn bind(&mut self, category: Category) {
        let mut g = self.ground();
        let Some(host) = self.system(category).map(|s| s.host) else {
            return;
        };
        let rank = self.next_rank(host);
        let particles: Vec<usize> = self
            .exponents_of(category)
            .filter(|&e| self.exponents[e].info.placement.is_particle())
            .collect();
        let old = self.clone();
        for &e in &particles {
            let worn = reduced(
                &unstressed(&self.exponents[e].units),
                &self.parent.phonotactics,
            );
            let shapes = self.alternating(&worn);
            let x = &mut self.exponents[e];
            x.info.placement = if x.info.placement == Placement::ParticleBefore {
                Placement::Prefix
            } else {
                Placement::Suffix
            };
            x.info.rank = rank;
            x.units.clone_from(&shapes.first);
            x.second.clone_from(&shapes.second);
            g.usual[e] = shapes;
        }
        self.rebuild(|state, p, cells| {
            cells
                .into_iter()
                .map(|c| {
                    let Some(&e) = particles.iter().find(|e| c.exponents.contains(&Some(**e)))
                    else {
                        return c;
                    };
                    let second = state.is_second(p.lexeme);
                    match old.strip(&g, &c, e) {
                        Some(mut bare) => {
                            state.attach(&g, &mut bare, e, g.usual[e].of(second));
                            bare
                        }
                        None => state.realize(&g, p.lexeme, &c.grams).unwrap_or(c),
                    }
                })
                .collect()
        });
        self.refresh();
    }

    /// Brings what follows from the categories and exponents up to date:
    /// how each category is expressed, the morphological type, alignment,
    /// and the side of the verb that negation is on.
    fn refresh(&mut self) {
        let overt: Vec<&Exponent> = self
            .exponents
            .iter()
            .filter(|e| e.live && e.is_overt())
            .map(|e| &e.info)
            .collect();
        self.morphology.kind = settle(&mut self.morphology.categories, &overt);
        let affixes: Vec<&&Exponent> = overt
            .iter()
            .filter(|e| !e.placement.is_particle())
            .collect();
        let affixes = affixes.iter().filter(|e| e.process.is_none());
        let (suffixes, prefixes): (Vec<&&Exponent>, Vec<&&Exponent>) = affixes
            .copied()
            .partition(|e| e.placement == Placement::Suffix);
        if suffixes.len() != prefixes.len() {
            self.morphology.suffixing = suffixes.len() > prefixes.len();
        }
        let live: BTreeSet<u8> = (self.exponents.iter().filter(|e| e.live))
            .filter_map(|e| e.info.class)
            .collect();
        self.morphology.classes.retain(|c| live.contains(&c.id));
        self.classes.retain(|_, c| live.contains(c));
        let negator = overt
            .iter()
            .find(|e| e.categories.contains(&Category::Negation))
            .map(|e| e.placement);
        if let Some(p) = negator {
            let before = matches!(p, Placement::Prefix | Placement::ParticleBefore);
            if self.syntax.is(Lever::NegationBeforeVerb) != before {
                self.syntax.set(Lever::NegationBeforeVerb, before);
            }
        }
        self.syntax.alignment = self.alignment();
    }

    /// The alignment that case and agreement show.
    fn alignment(&self) -> Alignment {
        let case = |gram: &str| {
            [Category::Case, Category::PronounCase].iter().any(|c| {
                self.system(*c)
                    .is_some_and(|s| s.values.iter().any(|g| g.0 == gram))
            })
        };
        if case("ERG") {
            Alignment::Ergative
        } else if case("ACC") || self.system(Category::Agreement).is_some() {
            Alignment::Accusative
        } else {
            Alignment::Neutral
        }
    }

    /// Brings the changes of stem that the parent had up to date with the
    /// laws. One that no longer shows is no mark any more.
    fn follow_stem_changes(&mut self) {
        for i in 0..self.exponents.len() {
            if self.exponents[i].live && self.exponents[i].stem_change().is_some() {
                let now = self.stem_change(i);
                self.exponents[i].info.process =
                    now.map(|(place, pairs)| Process::StemChange { place, pairs });
            }
        }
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
                    .host_categories(p.host)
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
