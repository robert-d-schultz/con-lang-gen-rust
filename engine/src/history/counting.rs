//! Counting on a branch (docs/parts/words.md): numbers grow together
//! into words, higher ones get words, and one way of counting gives way to
//! another. The rules' changes are drawn here, and with them the words that
//! they bring, which enter like any new word. Numbers that the laws make
//! sound alike get new words too.

use std::collections::{BTreeMap, BTreeSet};

use super::Stage;
use super::events::{Epoch, LexicalChange, Span, Successor};
use super::loans::{Exposure, adapt};
use crate::data::Catalogue;
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::Lexicon;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::formation::{self, Built, Parts, Workshop};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::numerals::{NumeralChange, Numerals, SystemKind, fuse, fusible};
use crate::phonology::word::Word;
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
        let shop = Workshop::of(self.cat, self.parent, &self.span.parent);
        if epoch == 1
            && let Some(exposure) = self.contact
            && let Some(model) = exposure.words.get(&concept.id)
        {
            let source = adapt(&shop.maker, &model.units);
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
        let word = |c: &ConceptId| Some(self.parent.lexicon.for_concept(&c.0)?.id);
        let made = shop.options(concept, &word, &self.used).into_iter().next();
        let successor = if let Some((built, source)) = made {
            Successor::Coined { source, built }
        } else {
            let stream = format!("{}/lexicon", self.span.id);
            let name = format!("new/{}/{epoch}", concept.id);
            let mut rng = Stream::derive(self.seed, &stream, &name);
            Successor::NewWord {
                source: shop.maker.root(concept.frequency, &mut rng, &self.used),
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

/// The new words that a branch needs to keep its numbers apart.
pub(super) type Renewals = BTreeMap<u32, Renewal>;

/// When a number gets its new word, and how often one was tried before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Renewal {
    epoch: u32,
    attempt: u32,
}

/// Adds a renewal for each number of a finished branch that sounds like
/// another. Of the numbers alike, a simple one keeps its word before one put
/// together, and the least before the rest. The word is replaced in the
/// first epoch at whose end, as `stages` show, it had come to sound like the
/// other for good. Says whether there were any.
pub(super) fn tell_apart(
    renewals: &mut Renewals,
    (numerals, lexicon): (&Numerals, &Lexicon),
    stages: &[Stage],
) -> bool {
    let mut words: Vec<(bool, u32, LexemeId)> = (numerals.words.iter())
        .map(|(&n, &id)| (numerals.fused.contains(&n), n, id))
        .collect();
    words.sort_unstable();
    let mut heard: BTreeMap<&Word, LexemeId> = BTreeMap::new();
    let mut any = false;
    for (_, value, id) in words {
        let Some(l) = lexicon.get(id) else { continue };
        let Some(&other) = heard.get(&l.form) else {
            heard.insert(&l.form, id);
            continue;
        };
        if other == id {
            continue;
        }
        any = true;
        let said = |s: &Stage, id| -> Option<Vec<_>> {
            Some(s.get(&id)?.iter().map(|u| (u.seg, u.tone)).collect())
        };
        let apart = stages.iter().rposition(|s| said(s, id) != said(s, other));
        let last = stages.len().saturating_sub(1).max(1);
        let since = apart.map_or(1, |k| k + 1).min(last);
        let epoch = u32::try_from(since).unwrap_or(1);
        renewals
            .entry(value)
            .and_modify(|r| r.attempt += 1)
            .or_insert(Renewal { epoch, attempt: 0 });
    }
    any
}

/// Gives the numbers in `renewals` their new words. A number put together is
/// put together again from its parts as they are now, first in the old order
/// and then in the other; any other gets a compound or a new root. If the
/// branch had a new word for it already, that word is another one.
pub(super) fn renew(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    span: &Span,
    renewals: &Renewals,
    changes: &mut Vec<LexicalChange>,
) {
    let forms = parent.lexicon.forms_in_use().into_iter();
    let entered = changes.iter().filter_map(|c| c.successor.source());
    let mut used: BTreeSet<String> = forms.chain(entered.map(Word::phonemes)).collect();
    let shop = Workshop::of(cat, parent, &span.parent);
    for (&value, renewal) in renewals {
        let Some(concept) = cat.lexicon.number(value) else {
            continue;
        };
        let numerals = &parent.numerals;
        let fused = numerals.fused.contains(&value) && renewal.attempt < 2;
        let again = fused.then(|| recompose(&shop.maker, parent, value, renewal.attempt == 1));
        let again = again.flatten().map(|(parts, source)| {
            let with = span.parent.clone();
            (Built { parts, with }, source)
        });
        let successor = again
            .filter(|(_, w)| !used.contains(&w.phonemes()))
            .map(|(built, source)| Successor::Coined { source, built })
            .unwrap_or_else(|| {
                let stream = format!("{}/numerals", span.id);
                let name = format!("renewed/{value}/{}", renewal.attempt);
                let mut rng = Stream::derive(seed, &stream, &name);
                Successor::NewWord {
                    source: shop.maker.root(concept.frequency, &mut rng, &used),
                }
            });
        used.extend(successor.source().map(Word::phonemes));
        let own = |c: &&mut LexicalChange| c.concept == concept.id;
        if let Some(c) = changes.iter_mut().rev().find(own) {
            c.successor = successor;
            continue;
        }
        let new = changes.iter().filter(|c| c.successor.source().is_some());
        let new = new.map(|c| c.new.0 + 1).max().unwrap_or(span.first_id);
        let start = span.epochs.get(renewal.epoch as usize - 1);
        changes.push(LexicalChange {
            concept: concept.id.clone(),
            epoch: renewal.epoch,
            date_bp: start.map_or(0, |e| e.start_bp),
            old: numerals.words.get(&value).copied(),
            new: LexemeId(new),
            successor,
        });
    }
    changes.sort_by_key(|c| c.epoch);
}

/// A teen or a ten put together again from the parent's words, in the order
/// of its other numbers or, if `turned`, in the opposite one.
fn recompose(
    maker: &FormMaker<'_>,
    parent: &Language,
    value: u32,
    turned: bool,
) -> Option<(Parts, Word)> {
    let n = &parent.numerals;
    let (unit, ten_first) = match value {
        11..=19 => (value - 10, n.larger_first),
        _ => (value / 10, !n.multiplier_first),
    };
    let ten_first = ten_first != turned;
    let word = |n: u32| parent.lexicon.get(*parent.numerals.words.get(&n)?);
    let (ten, unit) = (word(10)?, word(unit)?);
    let (first, second) = if ten_first { (ten, unit) } else { (unit, ten) };
    let form = formation::compound(maker, &first.form, &second.form)?;
    let parts = Parts::Compound {
        first: first.id,
        second: second.id,
        head_last: !ten_first,
    };
    Some((parts, form))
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
    let forms = parent.lexicon.forms_in_use().into_iter();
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
