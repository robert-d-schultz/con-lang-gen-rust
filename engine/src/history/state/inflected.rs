//! Inflected forms as they stand: made of the words and the exponents,
//! remade, taken apart, and told from one another.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::super::form::{
    NO_MORPH, Unit, apply_law_to, eased, has_hard_cluster, has_vowel, restress, segments, units_of,
    units_of_segments,
};
use super::super::split;
use super::{CellTrace, Ground, State, Step, in_morph, morph_index, same_grams, unstressed};
use crate::grammar::terms::{Category, Host};
use crate::grammar::{CategorySystem, Placement, Process, SoundPair, StemPlace, inflection};
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::Gram;
use crate::phonology::catalogue::StressRule;
use crate::phonology::segment::Segment;

impl State<'_> {
    pub(super) fn ground(&self) -> Ground {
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
            easing: (!self.has_clusters())
                .then(|| self.easing_vowel())
                .flatten(),
        }
    }

    /// A newly built form as it is said: with the allophones its sounds
    /// have in their new surroundings.
    pub(super) fn said(&self, g: &Ground, units: &[Unit]) -> Vec<Unit> {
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
    pub(super) fn has_clusters(&self) -> bool {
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
    pub(super) fn inflected(&self, g: &Ground, units: &[Unit]) -> Vec<Unit> {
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
    pub(super) fn exponents_for(
        &self,
        class: Option<u8>,
        grams: &[(Category, Gram)],
    ) -> Vec<usize> {
        let live = self.exponents.iter().enumerate().filter(|(_, e)| e.live);
        inflection::fitting(live.map(|(i, e)| (i, &e.info)), class, grams)
    }

    /// Builds a cell from the citation form, or the stem of another origin
    /// that the word has for it, and the usual exponents of its class, in
    /// their second shapes if the word takes those. `None` if there is no
    /// such word.
    pub(super) fn realize(
        &self,
        g: &Ground,
        id: LexemeId,
        grams: &[(Category, Gram)],
    ) -> Option<CellTrace> {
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
    pub(super) fn remake(&mut self, g: &Ground, lexeme: LexemeId) {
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
    pub(super) fn followed(
        &self,
        stem: &[Unit],
        marked: (Vec<Unit>, u16),
    ) -> (Vec<Segment>, Vec<Segment>) {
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
    pub(super) fn strip(&self, g: &Ground, cell: &CellTrace, e: usize) -> Option<CellTrace> {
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
    pub(super) fn attach(&self, g: &Ground, cell: &mut CellTrace, e: usize, form: &[Unit]) {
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
    pub(super) fn arrange(&self, cell: &mut CellTrace) {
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
    pub(super) fn next_rank(&self, host: Host) -> u8 {
        let of_host = |c: &Category| self.system(*c).is_some_and(|s| s.host == host);
        self.exponents
            .iter()
            .filter(|e| e.live && e.info.categories.iter().any(of_host))
            .map(|e| e.info.rank)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }
}
