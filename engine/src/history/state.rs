//! A language in the middle of a branch: its forms as strings of units, its
//! grammar, and the two things that change them, sound laws and grammatical
//! events. Everything here is deterministic: [`super::grammatical`] draws
//! the events, and a replay applies the logged ones to the same effect.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use super::form::{
    NO_MORPH, Unit, apply_law_to, finish, loose_syllabify, loose_word, restress, segments,
    sounds_of, tones, units_of, units_of_segments,
};
use super::grammatical::{GrammarEvent, Innovation};
use super::lexical::LexicalChange;
use super::sporadic::{self, SporadicKind};
use super::{harmonic, split};
use crate::grammar::catalogue::{Alignment, Category, Gram, Host, MorphType, PolarQuestion};
use crate::grammar::{
    CategorySystem, Cell, Exponent, Expression, Grammar, Lever, Morpheme, Morphology, Paradigm,
    Placement, Rival, Syntax,
};
use crate::lexicon::LexemeId;
use crate::phonology::catalogue::StressRule;
use crate::phonology::harmony::{Harmony, Side};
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

fn has_vowel(units: &[Unit]) -> bool {
    units.iter().any(|u| u.seg.is_vowel())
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
fn trace_cell(grammar: &Grammar, host: Host, cell: &Cell) -> CellTrace {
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
                        .map(|c| trace_cell(grammar, p.host, c))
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
                ..grammar.morphology.clone()
            },
            allophony: Vec::new(),
            harmonic: parent.phonology.harmony.is_some(),
            second: grammar.morphology.second_shape.iter().copied().collect(),
        };
        for c in changes {
            if let Some(source) = c.successor.source() {
                state.lexemes.push(units_of(source, NO_MORPH));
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

    /// Makes the tones that a rule gives every word's own.
    pub fn freeze_tones(&mut self, rule: ToneRule) {
        let cells = self.paradigms.iter_mut().flat_map(|p| &mut p.cells);
        let words = cells.flat_map(|c| &mut c.words);
        for w in self
            .lexemes
            .iter_mut()
            .chain(words)
            .chain(&mut self.question)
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

    /// Changes one word sporadically. It is then said as the language would
    /// say it: stressed by its rule, and with the allophones its sounds have
    /// in their new surroundings.
    pub fn strike(&mut self, id: LexemeId, kind: SporadicKind) {
        let Some(new) = self.lexeme(id).and_then(|u| sporadic::strike(kind, u)) else {
            return;
        };
        let new = self.inflected(&self.ground(), &new);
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
        for w in self.lexemes.iter_mut().chain(words) {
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
    /// counted each among the words that take it.
    pub fn usual_forms(&self) -> Vec<Shapes> {
        let mut seen: BTreeMap<(usize, bool), Tally> = BTreeMap::new();
        let cells = self
            .paradigms
            .iter()
            .flat_map(|p| p.cells.iter().map(|c| (self.is_second(p.lexeme), c)));
        for (second, cell) in cells {
            for (k, e) in cell.exponents.iter().enumerate() {
                let Some(e) = *e else { continue };
                if !cell.traced || self.exponents[e].info.placement.is_particle() {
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

    /// A newly built inflected word, stressed by the language's rule. Where
    /// stress is lexical, the stem keeps its own.
    fn inflected(&self, g: &Ground, units: &[Unit]) -> Vec<Unit> {
        let stressed = match g.stress {
            None | Some(StressRule::Lexical) => units.to_vec(),
            Some(rule) => restress(
                &unstressed(units),
                rule,
                (&self.parent.prosody, &self.parent.phonotactics),
            ),
        };
        self.said(g, &stressed)
    }

    /// Builds a cell from the citation form and the usual exponents, in their
    /// second shapes if the word takes those.
    fn realize(
        &self,
        g: &Ground,
        (stem, second): (&[Unit], bool),
        grams: &[(Category, Gram)],
    ) -> CellTrace {
        let mut found: Vec<usize> = (0..self.exponents.len())
            .filter(|&i| {
                let e = &self.exponents[i];
                let mut values = e.info.categories.iter().zip(&e.info.grams);
                e.live
                    && !(g.usual[i].first.is_empty() && e.info.form.0.is_empty())
                    && values.all(|(c, v)| grams.iter().any(|(gc, gv)| gc == c && gv == v))
            })
            .collect();
        found.sort_by_key(|&i| self.exponents[i].info.rank);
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
            .flat_map(|(k, e)| in_morph(e.map_or(stem, |e| g.usual[e].of(second)), k))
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
        CellTrace {
            grams: grams.to_vec(),
            words,
            main,
            exponents,
            traced: true,
        }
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
                self.lexeme(p.lexeme).is_some_and(|stem| {
                    p.cells.iter().any(|c| {
                        sounds(c)
                            != sounds(&self.realize(&g, (stem, self.is_second(p.lexeme)), &c.grams))
                    })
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
                self.grammaticalize(*category, *host, innovations, *placement);
            }
            GrammarEvent::Bound { category } => self.bind(*category),
            GrammarEvent::Levelled { lexeme } => {
                let g = self.ground();
                self.rebuild(|state, p, cells| {
                    let stem = state.lexeme(p.lexeme).filter(|_| p.lexeme == *lexeme);
                    match stem {
                        Some(stem) => cells
                            .into_iter()
                            .map(|c| {
                                let second = state.is_second(p.lexeme);
                                state.realize(&g, (stem, second), &c.grams)
                            })
                            .collect(),
                        None => cells,
                    }
                });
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
            match state.lexeme(p.lexeme).filter(|_| changes) {
                Some(stem) => cells
                    .into_iter()
                    .map(|c| state.realize(&g, (stem, false), &c.grams))
                    .collect(),
                None => cells,
            }
        });
        self.second.clear();
        self.refresh();
    }

    fn merge_values(&mut self, category: Category, kept: &Gram, lost: &Gram, into: &Gram) {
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
    }

    fn lose_category(&mut self, category: Category) {
        let Some(unmarked) = self
            .system(category)
            .and_then(|s| s.values.first().cloned())
        else {
            return;
        };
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
                    bare.or_else(|| {
                        Some(state.realize(
                            &g,
                            (state.lexeme(p.lexeme)?, state.is_second(p.lexeme)),
                            &c.grams,
                        ))
                    })
                })
                .collect()
        });
        let morphology = &self.morphology;
        self.paradigms
            .retain(|p| !morphology.host_categories(p.host).is_empty());
        if category == Category::Interrogative {
            self.syntax.polar_question = PolarQuestion::Intonation;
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
                    categories: vec![category],
                    grams: vec![i.gram.clone()],
                    form: Morph(segments(&units)),
                    alternant: None,
                    tones: Vec::new(),
                    placement,
                    rank,
                    source: i.source.clone(),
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
            let Some(stem) = state.lexeme(p.lexeme).filter(|_| p.host == host) else {
                return cells;
            };
            let second = state.is_second(p.lexeme);
            specs
                .iter()
                .map(|spec| {
                    let value = spec.iter().find(|(c, _)| *c == category).map(|(_, g)| g);
                    let rest: Vec<(Category, Gram)> = spec
                        .iter()
                        .filter(|(c, _)| *c != category)
                        .cloned()
                        .collect();
                    let new = added.iter().find(|(gram, _)| Some(gram) == value);
                    let wanted = if is_new { &rest } else { spec };
                    let old = cells.iter().find(|c| same_grams(&c.grams, wanted));
                    // An existing form keeps its shape under the new marking.
                    old.and_then(|c| {
                        let mut c = c.clone();
                        for &e in &replaced {
                            if c.exponents.contains(&Some(e)) {
                                c = state.strip(&g, &c, e)?;
                            }
                        }
                        c.grams.clone_from(spec);
                        if let Some((_, e)) = new {
                            state.attach(&g, &mut c, *e, g.usual[*e].of(second));
                        }
                        Some(c)
                    })
                    .unwrap_or_else(|| state.realize(&g, (stem, second), spec))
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
                        None => match state.lexeme(p.lexeme) {
                            Some(stem) => state.realize(&g, (stem, second), &c.grams),
                            None => c,
                        },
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
            .filter(|e| e.live && !e.units.is_empty())
            .map(|e| &e.info)
            .collect();
        for s in &mut self.morphology.categories {
            let of = |particle: bool| {
                overt.iter().any(|e| {
                    e.categories.contains(&s.category) && e.placement.is_particle() == particle
                })
            };
            s.expression = match (of(false), of(true)) {
                (true, true) => Expression::Mixed,
                (true, false) => Expression::Affix,
                (false, true) => Expression::Particle,
                (false, false) => s.expression,
            };
        }
        let affixes: Vec<&&Exponent> = overt
            .iter()
            .filter(|e| !e.placement.is_particle())
            .collect();
        let fused = |e: &&&Exponent| e.categories.len() > 1;
        let affixal =
            |s: &CategorySystem| matches!(s.expression, Expression::Affix | Expression::Mixed);
        self.morphology.kind = if !self.morphology.categories.iter().any(affixal) {
            MorphType::Isolating
        } else if affixes.iter().any(fused) {
            MorphType::Fusional
        } else {
            MorphType::Agglutinating
        };
        let suffixes = affixes
            .iter()
            .filter(|e| e.placement == Placement::Suffix)
            .count();
        if suffixes * 2 != affixes.len() {
            self.morphology.suffixing = suffixes * 2 > affixes.len();
        }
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
            self.system(Category::Case)
                .is_some_and(|s| s.values.iter().any(|g| g.0 == gram))
        };
        if case("ERG") {
            Alignment::Ergative
        } else if case("ACC") || self.system(Category::Agreement).is_some() {
            Alignment::Accusative
        } else {
            Alignment::Neutral
        }
    }

    /// The finished grammar, in the daughter's phonology.
    pub fn grammar(&self, pt: &Phonotactics, prosody: &Prosody) -> Grammar {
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
                form: Morph(segments(&usual.first)),
                alternant: usual.second.as_ref().map(|s| Morph(segments(s))),
                tones: affix_tones(&usual.first, prosody),
                ..e.info.clone()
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
                                    || p.gloss.clone(),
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
        .map_or_else(|| "?".to_owned(), |m| m.gloss.clone())
}
