//! Signs for numbers.
//!
//! There are three ways to write numbers here. In an additive one, as in
//! Egypt and Rome, a few large numbers have signs, each written as often as
//! it is needed. In an alphabetic one, as in Greece and Israel, the letters
//! in their order stand for the units, the tens and the hundreds. In one by
//! place, as with the Maya and in India, a digit counts for more the
//! further it stands from the end, and a sign for nothing holds a place
//! open.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::change::Change;
use super::hand::Artist;
use super::script::{Role, Script, ScriptKind, Sign, SignId};
use super::stroke::{Glyph, Raster};
use super::{Practice, Scribe, over};
use crate::lexicon::numerals::SystemKind;
use crate::record::Language;
use crate::rng::Stream;

/// How the signs of a number add up to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NumberSystem {
    /// Signs of its own for a few numbers, repeated as often as needed.
    Additive,
    /// The letters in their order.
    Alphabetic,
    /// Digits that count by their place, with one for nothing.
    Place,
}

/// The signs a script writes numbers with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NumberSigns {
    pub system: NumberSystem,
    /// What it counts by: ten or twenty.
    pub base: u32,
    /// The sign of each number that has one. Some are letters, or signs for
    /// words.
    pub signs: BTreeMap<u32, SignId>,
}

/// The most places of a number written by place that are looked at.
const PLACES: u32 = 6;

impl NumberSigns {
    /// The highest number it is used for.
    #[must_use]
    pub fn limit(&self) -> u32 {
        let top = self.signs.keys().next_back().copied().unwrap_or(0);
        match self.system {
            NumberSystem::Place => self.base.saturating_pow(PLACES) - 1,
            // The highest power of the base with a sign, or a multiple of
            // it, repeated until the next would need a new one.
            NumberSystem::Additive | NumberSystem::Alphabetic => {
                let mut power = 1;
                while power <= top {
                    power *= self.base;
                }
                power - 1
            }
        }
    }

    /// The signs of a number, the largest part first; `None` for nothing and
    /// beyond the limit.
    #[must_use]
    pub fn write(&self, n: u32) -> Option<Vec<SignId>> {
        if !(1..=self.limit()).contains(&n) {
            return None;
        }
        let mut out = Vec::new();
        let mut rest = n;
        if self.system == NumberSystem::Place {
            while rest > 0 {
                out.push(*self.signs.get(&(rest % self.base))?);
                rest /= self.base;
            }
            out.reverse();
        } else {
            for (&value, &sign) in self.signs.iter().rev() {
                while value > 0 && rest >= value {
                    out.push(sign);
                    rest -= value;
                }
            }
        }
        Some(out)
    }

    /// The number that some signs write.
    #[must_use]
    pub fn read(&self, signs: &[SignId]) -> Option<u32> {
        let value = |id: &SignId| self.signs.iter().find(|s| s.1 == id).map(|s| *s.0);
        signs.iter().try_fold(0u32, |sum, id| {
            let sum = match self.system {
                NumberSystem::Place => sum.checked_mul(self.base)?,
                NumberSystem::Additive | NumberSystem::Alphabetic => sum,
            };
            sum.checked_add(value(id)?)
        })
    }
}

impl Script {
    /// A number as text in the script, in the order it is read.
    #[must_use]
    pub fn number(&self, n: u32) -> Option<String> {
        let ids = self.numbers.as_ref()?.write(n)?;
        let char_of = |id| self.signs.iter().find(|s| s.id == id).map(|s| s.char);
        ids.into_iter().map(char_of).collect()
    }

    /// Gives up writing numbers with signs.
    pub(super) fn drop_numbers(&mut self) {
        self.numbers = None;
        let is_number = |s: &Sign| matches!(s.role, Role::Number { .. });
        self.signs.retain(|s| !is_number(s));
    }

    /// Keeps the signs that numbers are written with, though the script has
    /// no other use for them any more, as the Greeks kept *koppa* for
    /// ninety. `old` are its signs from before. Says whether it could: it
    /// cannot if one has since become like another sign.
    pub(super) fn keep_number_signs(&mut self, old: &[Sign]) -> bool {
        let Some(numbers) = self.numbers.clone() else {
            return true;
        };
        for (value, id) in numbers.signs {
            if self.signs.iter().any(|s| s.id == id) {
                continue;
            }
            let kept = old.iter().find(|s| s.id == id);
            let raster = kept.map(Sign::raster);
            let clash = |s: &Sign| {
                s.mark.is_none() && raster.is_some_and(|r| s.glyph.raster().distance(&r) == 0)
            };
            let (Some(sign), false) = (kept, self.signs.iter().any(clash)) else {
                self.drop_numbers();
                return false;
            };
            self.signs.push(Sign {
                role: Role::Number { value },
                final_form: None,
                ..sign.clone()
            });
        }
        true
    }
}

/// What a language counts by when it writes; `None` if it hardly counts.
fn counting_base(language: &Language) -> Option<u32> {
    match language.numerals.system {
        SystemKind::Decimal | SystemKind::VigesimalDecimal => Some(10),
        SystemKind::Vigesimal | SystemKind::QuinaryVigesimal => Some(20),
        SystemKind::Restricted => None,
    }
}

fn rasters(signs: &[Sign]) -> Vec<Raster> {
    let signs = signs.iter().filter(|s| s.mark.is_none());
    signs.map(Sign::raster).collect()
}

impl Scribe<'_> {
    /// Draws a way of writing numbers for a language, and makes its signs.
    /// Returns the new ones, or `None` if the language hardly counts.
    pub(super) fn make_numbers(
        &mut self,
        p: &mut Practice,
        k: usize,
        rng: &mut Stream,
    ) -> Option<Vec<SignId>> {
        let language = self.branches[k].language;
        let base = counting_base(language)?;
        if base == 10
            && let Some(signs) = alphabetic(&p.script)
            && rng.chance(self.cat.writing.numbers.alphabetic)
        {
            p.script.numbers = Some(NumberSigns {
                system: NumberSystem::Alphabetic,
                base,
                signs,
            });
            return Some(Vec::new());
        }
        let d = &self.cat.writing.numbers;
        let (fives, words) = (rng.chance(d.fives), rng.chance(d.from_words));
        let mut values = BTreeSet::new();
        let mut power = 1;
        // As far as the language itself counts.
        while power < language.numerals.limit && power <= 1000 {
            values.insert(power);
            let next = power * base;
            if fives && next / 2 < language.numerals.limit {
                values.insert(5 * power);
            }
            power = next;
        }
        let mut signs: BTreeMap<u32, SignId> = BTreeMap::new();
        let mut new = Vec::new();
        for value in values {
            let word = (words && value >= 5).then(|| first_sign(language, p, value));
            let word = word.flatten().filter(|id| !signs.values().any(|s| s == id));
            let id = word.unwrap_or_else(|| {
                let glyph = {
                    let artist = Artist::new(&self.cat.writing, &p.script.hand);
                    let taken = rasters(&p.script.signs);
                    let strokes = (value == 1).then(|| artist.tally(1, 0, false));
                    own_or_drawn(&artist, strokes, &taken, rng)
                };
                let id = self.add_sign(p, Role::Number { value }, glyph);
                new.push(id);
                id
            });
            signs.insert(value, id);
        }
        p.script.numbers = Some(NumberSigns {
            system: NumberSystem::Additive,
            base,
            signs,
        });
        Some(new)
    }

    /// Makes digits for a script that has written numbers in another way,
    /// or takes them over from the script of `lender`.
    fn make_digits(
        &mut self,
        p: &mut Practice,
        base: u32,
        lender: Option<usize>,
        rng: &mut Stream,
    ) -> Vec<SignId> {
        let of = |script: &Script, value: u32| -> Option<Sign> {
            let id = *script.numbers.as_ref()?.signs.get(&value)?;
            script.signs.iter().find(|s| s.id == id).cloned()
        };
        // The digits for the lowest numbers go on from the signs there were.
        let own: BTreeMap<u32, Glyph> = (1..base)
            .filter_map(|v| Some((v, of(&p.script, v)?)))
            .filter(|(_, s)| matches!(s.role, Role::Number { .. }))
            .map(|(v, s)| (v, s.glyph))
            .collect();
        let foreign: BTreeMap<u32, Sign> = lender
            .and_then(|j| self.practices[j].as_ref())
            .map(|l| (0..base).filter_map(|v| Some((v, of(&l.script, v)?))))
            .map(Iterator::collect)
            .unwrap_or_default();
        p.script.drop_numbers();
        let lying = rng.index(2) == 0;
        let mut signs = BTreeMap::new();
        for value in 0..base {
            let taken = rasters(&p.script.signs);
            let role = Role::Number { value };
            let theirs = foreign.get(&value).filter(|s| {
                let (raster, known) = (s.raster(), |x: &Sign| x.id == s.id);
                taken.iter().all(|t| t.distance(&raster) > 0) && !p.script.signs.iter().any(known)
            });
            let id = if let Some(s) = theirs {
                p.script.signs.push(Sign {
                    first: Some(s.glyph.clone()),
                    ..s.clone()
                });
                s.id
            } else {
                let glyph = {
                    let artist = Artist::new(&self.cat.writing, &p.script.hand);
                    let strokes = match (value, base) {
                        (0, _) => None,
                        (1..=3, _) if base == 10 => Some(artist.tally(value, 0, lying)),
                        (_, 20) => Some(artist.tally(value % 5, value / 5, false)),
                        _ => None,
                    };
                    let known = own.get(&value).cloned().or(strokes);
                    own_or_drawn(&artist, known, &taken, rng)
                };
                self.add_sign(p, role, glyph)
            };
            signs.insert(value, id);
        }
        let new = signs.values().copied().collect();
        p.script.numbers = Some(NumberSigns {
            system: NumberSystem::Place,
            base,
            signs,
        });
        new
    }

    /// The signs for numbers of a script that is new to a language.
    pub(super) fn begin_numbers(
        &mut self,
        p: &mut Practice,
        k: usize,
        e: usize,
        made_here: bool,
    ) -> Option<Change> {
        let mut rng = self.stream(k, e, "numbers");
        let d = &self.cat.writing.numbers;
        if made_here {
            if rng.chance(d.chance) {
                self.make_numbers(p, k, &mut rng);
            }
            return None;
        }
        let keeps =
            rng.chance(d.kept_by_borrowers) && counting_base(self.branches[k].language).is_some();
        (p.script.numbers.is_some() && !keeps).then(|| {
            p.script.drop_numbers();
            Change::no_numbers()
        })
    }

    /// What changes in how numbers are written over an epoch: signs come
    /// into use where there were none, or give way to digits, which are
    /// invented, or, likelier, learned from neighbours.
    pub(super) fn change_numbers(
        &mut self,
        p: &mut Practice,
        k: usize,
        e: usize,
    ) -> Option<Change> {
        let b = &self.branches[k];
        let (date_bp, years) = (b.dates[e], b.dates[e] - b.dates[e + 1]);
        let mut rng = self.stream(k, e, "numbers/change");
        let d = &self.cat.writing.numbers;
        // Each is drawn, whatever there is.
        let gained = rng.chance(over(d.gained, years));
        let learned = rng.chance(over(d.place_learned, years));
        let invented = rng.chance(over(d.place_invented, years));
        let base = counting_base(b.language)?;
        let system = p.script.numbers.as_ref().map(|n| n.system);
        if system == Some(NumberSystem::Place) {
            return None;
        }
        let by_place = |j: &usize| {
            let theirs = self.practices[*j].as_ref();
            let numbers = theirs.and_then(|p| p.script.numbers.as_ref());
            numbers.is_some_and(|n| n.system == NumberSystem::Place && n.base == base)
                && (self.world).in_reach(&self.cat.world, &b.id, &self.branches[*j].id)
        };
        let teachers: Vec<usize> = self
            .lenders(k, date_bp, None)
            .into_iter()
            .filter(by_place)
            .collect();
        let teacher = rng.choose(&teachers).copied().filter(|_| learned);
        let from = teacher.map(|j| self.branches[j].id.clone());
        let new = if teacher.is_some() {
            self.make_digits(p, base, teacher, &mut rng)
        } else if system.is_some() && invented && date_bp <= d.place_since_bp {
            self.make_digits(p, base, None, &mut rng)
        } else if system.is_none() && gained {
            self.make_numbers(p, k, &mut rng)?
        } else {
            return None;
        };
        Some(Change::Numbers {
            system: p.script.numbers.as_ref().map(|n| n.system),
            from,
            signs: new,
        })
    }
}

/// A shape, if it is unlike the signs there are, and otherwise a new one.
fn own_or_drawn(
    artist: &Artist<'_>,
    shape: Option<Glyph>,
    taken: &[Raster],
    rng: &mut Stream,
) -> Glyph {
    shape
        .filter(|g| {
            let raster = g.raster();
            taken.iter().all(|t| t.distance(&raster) >= artist.least())
        })
        .unwrap_or_else(|| artist.sign(taken, rng))
}

/// The letters in their order as numbers: one to nine, then the tens, and,
/// if there are more than eighteen, the hundreds.
fn alphabetic(script: &Script) -> Option<BTreeMap<u32, SignId>> {
    if !matches!(script.kind, ScriptKind::Alphabet | ScriptKind::Abjad) {
        return None;
    }
    let letters = &script.abecedary.as_ref()?.letters;
    let values = (0..3).flat_map(|k| (1..10).map(move |d| d * 10u32.pow(k)));
    (letters.len() >= 18).then(|| values.zip(letters.iter().map(|l| l.sign)).collect())
}

/// The first sign of the word for a number, or the sign for the whole word.
fn first_sign(language: &Language, p: &Practice, value: u32) -> Option<SignId> {
    let id = *language.numerals.words.get(&value)?;
    let word = p.words.get(&id)?;
    let own = p.script.word_sign(&language.lexicon.get(id)?.concepts);
    let clusters = p.script.clusters(&word.letters);
    let role = clusters.first().and_then(|c| c.roles.first());
    let first = role.filter(|r| **r != Role::Carrier);
    let sign = own.or_else(|| p.script.sign(first?));
    sign.map(|s| s.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn signs(system: NumberSystem, base: u32, values: &[u32]) -> NumberSigns {
        let ids = (0..).map(SignId);
        NumberSigns {
            system,
            base,
            signs: values.iter().copied().zip(ids).collect(),
        }
    }

    fn all() -> Vec<NumberSigns> {
        let digits = |b: u32| (0..b).collect::<Vec<_>>();
        let letters: Vec<u32> = (1..10)
            .chain((1..10).map(|d| d * 10))
            .chain((1..5).map(|d| d * 100))
            .collect();
        vec![
            signs(NumberSystem::Additive, 10, &[1, 10, 100, 1000]),
            signs(NumberSystem::Additive, 10, &[1, 5, 10, 50, 100, 500]),
            signs(NumberSystem::Additive, 20, &[1, 5, 20, 100, 400]),
            signs(NumberSystem::Alphabetic, 10, &letters),
            signs(NumberSystem::Place, 10, &digits(10)),
            signs(NumberSystem::Place, 20, &digits(20)),
        ]
    }

    proptest! {
        #[test]
        fn written_numbers_read_back(n in 1u32..100_000) {
            for s in all() {
                match s.write(n) {
                    Some(w) => prop_assert_eq!(s.read(&w), Some(n)),
                    None => prop_assert!(n > s.limit()),
                }
            }
        }
    }

    #[test]
    fn numbers_look_as_they_should() {
        let at = |s: &NumberSigns, n| {
            let ids = s.write(n).expect("within the limit").into_iter();
            ids.map(|i| i.0).collect::<Vec<_>>()
        };
        let all = all();
        // Like MDCCLXXVI, but with nothing taken away.
        assert_eq!(at(&all[1], 276), [4, 4, 3, 2, 2, 1, 0]);
        assert_eq!(all[1].limit(), 999);
        // Five hundred is four hundred and one hundred, as in Hebrew.
        assert_eq!(at(&all[3], 512), [21, 18, 9, 1]);
        assert_eq!(all[3].limit(), 999);
        assert_eq!(at(&all[4], 1030), [1, 0, 3, 0]);
        assert_eq!(at(&all[5], 405), [1, 0, 5]);
    }
}
