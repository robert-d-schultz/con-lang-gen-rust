//! Counting on a branch (DESIGN.md "M11 as built"): numbers grow together
//! into words, higher ones get words, and one way of counting gives way to
//! another. The rules' changes are drawn here, and with them the words that
//! they bring, which enter like any new word.

use std::collections::BTreeSet;

use super::lexical::{Epoch, LexicalChange, Span, Successor};
use super::loans::{Exposure, adapt};
use crate::data::Catalogue;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::formation::{Built, Workshop};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::numerals::{NumeralChange, Numerals, SystemKind, fuse, fusible};
use crate::phonology::word::Word;
use crate::record::Language;
use crate::rng::{Probability, Seed, Stream};

/// The numeral changes of a branch being drawn.
struct Draw<'a> {
    seed: Seed,
    cat: &'a Catalogue,
    parent: &'a Language,
    span: &'a Span,
    contact: Option<&'a Exposure>,
    next: u32,
    used: BTreeSet<String>,
    words: Vec<LexicalChange>,
}

impl Draw<'_> {
    /// Adds a word for a concept that had none.
    fn enter(&mut self, concept: &ConceptId, epoch: u32, successor: Successor) {
        let start = self.span.epochs.get(epoch as usize - 1);
        self.used.extend(successor.source().map(Word::phonemes));
        self.words.push(LexicalChange {
            concept: concept.clone(),
            epoch,
            date_bp: start.map_or(0, |e| e.start_bp),
            old: None,
            new: LexemeId(self.next),
            successor,
        });
        self.next += 1;
    }

    /// Makes a word for a number: the neighbours' as the branch begins, a
    /// compound, or a new root.
    fn name(&mut self, value: u32, epoch: u32) -> Option<()> {
        let concept = self.cat.lexicon.number(value)?;
        if self.parent.lexicon.for_concept(&concept.id.0).is_some() {
            return None;
        }
        let maker = FormMaker::of(self.cat, self.parent);
        if epoch == 1
            && let Some(exposure) = self.contact
            && let Some(model) = exposure.words.get(&concept.id)
        {
            let source = adapt(&maker, &model.units);
            if !self.used.contains(&source.phonemes()) {
                let loan = Successor::Loan {
                    source,
                    from: exposure.lender.clone(),
                    word: model.lexeme,
                    missed: Vec::new(),
                    model: model.form.clone(),
                };
                self.enter(&concept.id, epoch, loan);
                return Some(());
            }
        }
        let shop = Workshop {
            maker,
            formation: &self.parent.formation,
            lexicon: &self.parent.lexicon,
            longest: self.cat.formation.longest,
            id: &self.span.parent,
        };
        let word = |c: &ConceptId| Some(self.parent.lexicon.for_concept(&c.0)?.id);
        let made = shop.options(concept, &word, &self.used).into_iter().next();
        let successor = if let Some((built, source)) = made {
            Successor::Coined { source, built }
        } else {
            let stream = format!("{}/lexicon", self.span.id);
            let name = format!("new/{}/{epoch}", concept.id);
            let mut rng = Stream::derive(self.seed, &stream, &name);
            Successor::NewWord {
                source: maker.root(concept.frequency, &mut rng, &self.used),
            }
        };
        self.enter(&concept.id, epoch, successor);
        Some(())
    }

    /// Lets the teens or the tens grow together. Says whether they did.
    fn fuse(&mut self, now: &Numerals, teens: bool, epoch: u32) -> bool {
        let maker = FormMaker::of(self.cat, self.parent);
        let all: Vec<(u32, Built, Word)> =
            fuse(&maker, &self.parent.lexicon, now, teens, &self.span.parent);
        if all
            .iter()
            .any(|(_, _, w)| self.used.contains(&w.phonemes()))
        {
            return false;
        }
        let any = !all.is_empty();
        for (value, built, source) in all {
            if let Some(concept) = self.cat.lexicon.number(value) {
                self.enter(&concept.id, epoch, Successor::Coined { source, built });
            }
        }
        any
    }
}

/// Draws what happens to a parent's way of counting on a branch, and adds
/// the words that come of it to `changes`, in order of their epochs.
pub(super) fn draw(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    span: &Span,
    contact: Option<&Exposure>,
    changes: &mut Vec<LexicalChange>,
) -> Vec<NumeralChange> {
    let data = &cat.numerals.change;
    let was = &parent.numerals;
    let mut rng = Stream::new(seed, &format!("{}/numerals", span.id));
    let years: u64 = span.epochs.iter().map(|e: &Epoch| u64::from(e.years)).sum();
    let over = |p: Probability| p.scaled(years, 1000);
    let epochs = u32::try_from(span.epochs.len()).unwrap_or(1).max(1);
    let forms = parent.lexicon.lexemes.iter().map(|l| l.form.phonemes());
    let entered = changes.iter().filter_map(|c| c.successor.source());
    let next = changes.iter().filter(|c| c.successor.source().is_some());
    let mut d = Draw {
        seed,
        cat,
        parent,
        span,
        contact,
        next: next.map(|c| c.new.0 + 1).max().unwrap_or(span.first_id),
        used: forms.chain(entered.map(Word::phonemes)).collect(),
        words: Vec::new(),
    };
    let mut out = Vec::new();

    let mut system = was.system;
    let tens = |kind| fusible(kind, &was.words, false);
    let tens_fused = tens(was.system).iter().any(|(v, _)| was.fused.contains(v));
    for shift in data.shifts.iter().filter(|s| s.from == was.system) {
        let shifts = rng.chance(over(shift.p));
        let epoch = rng.range_inclusive(1, epochs);
        // Tens that are single words, and a word for 400, hold a system up.
        let held =
            tens_fused || (was.words.contains_key(&400) && shift.to != SystemKind::Vigesimal);
        let Some(to) = cat.numerals.system(shift.to).filter(|_| shifts && !held) else {
            continue;
        };
        if system != was.system {
            continue;
        }
        system = shift.to;
        for &value in &to.words {
            d.name(value, epoch);
        }
        if shift.to != SystemKind::Vigesimal {
            d.name(100, epoch);
        }
        out.push(NumeralChange::System {
            from: shift.from,
            to: shift.to,
        });
    }

    let shifted = system != was.system;
    let powers = cat.numerals.system(system).map(|s| s.powers.as_slice());
    let missing = powers.unwrap_or_default().iter();
    let mut missing = missing.filter(|p| !was.words.contains_key(&p.value));
    let gains = rng.chance(over(data.power_gained));
    let epoch = rng.range_inclusive(1, epochs);
    if let Some(p) = missing.next().filter(|_| gains && !shifted)
        && d.name(p.value, epoch).is_some()
    {
        out.push(NumeralChange::Power { value: p.value });
    }

    for (teens, p) in [(true, data.teens_fuse), (false, data.tens_fuse)] {
        let fuses = rng.chance(over(p));
        let epoch = rng.range_inclusive(1, epochs);
        if fuses && !shifted && d.fuse(was, teens, epoch) {
            out.push(NumeralChange::Fused { teens });
        }
    }

    // Only a system without long multiples can do with either order of sums.
    let turns = rng.chance(over(data.sum_turns));
    let free = !matches!(
        system,
        SystemKind::Vigesimal | SystemKind::QuinaryVigesimal | SystemKind::Restricted
    );
    let mut larger_first = was.larger_first;
    if turns && free && !shifted {
        larger_first = !larger_first;
        out.push(NumeralChange::SumTurned { larger_first });
    }
    let needed = larger_first != was.multiplier_first;
    let gained = rng.chance(over(data.linker_gained));
    let lost = rng.chance(over(data.linker_lost));
    if was.linker.is_none() && (needed || gained) {
        let word = rng.choose(&cat.numerals.rules.linkers);
        let word = word.and_then(|c| parent.lexicon.for_concept(&c.0));
        out.extend(word.map(|l| NumeralChange::LinkerGained { word: l.id }));
    } else if was.linker.is_some() && !needed && lost {
        out.push(NumeralChange::LinkerLost);
    }

    changes.append(&mut d.words);
    changes.sort_by_key(|c| c.epoch);
    out
}
