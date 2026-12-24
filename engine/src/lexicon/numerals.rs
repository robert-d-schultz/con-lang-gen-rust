//! Counting (DESIGN.md "M11 as built"): which numbers have a word, and the
//! rules that put the others together from them.
//!
//! The number words are lexemes like any other, found by the `value` of
//! their concepts. Everything else about a number is computed: its parts
//! follow from the kind of system, their order and linking word from
//! [`Numerals`]. A number whose parts have grown together is a lexeme too,
//! and then goes its own way.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{ConceptId, LexiconData};
use super::formation::{self, Built, Parts};
use super::forms::FormMaker;
use super::{Lexeme, LexemeId, Lexicon, Origin};
use crate::phonology::word::Word;
use crate::rng::{Probability, Seed, Stream};

/// The kind of a counting system, after WALS 131A.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SystemKind {
    /// By tens.
    Decimal,
    /// By twenties up to a hundred, and by hundreds from there.
    VigesimalDecimal,
    /// By twenties.
    Vigesimal,
    /// By twenties, and below them by fives.
    QuinaryVigesimal,
    /// Only the lowest numbers.
    Restricted,
}

impl SystemKind {
    /// The numbers it counts by, smallest first, where it has words for them.
    const fn bases(self) -> &'static [u32] {
        match self {
            Self::Decimal => &[10, 100, 1000],
            Self::VigesimalDecimal => &[10, 20, 100, 1000],
            Self::Vigesimal => &[10, 20, 400],
            Self::QuinaryVigesimal => &[5, 10, 20, 400],
            Self::Restricted => &[5],
        }
    }

    /// Whether it multiplies by numbers that are themselves put together,
    /// such as fifteen twenties.
    const fn has_long_multipliers(self) -> bool {
        matches!(self, Self::Vigesimal | Self::QuinaryVigesimal)
    }
}

/// How a language counts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Numerals {
    pub system: SystemKind,
    /// The highest number it has a way to say.
    pub limit: u32,
    /// The numbers that are single words.
    pub words: BTreeMap<u32, LexemeId>,
    /// Those of them that were once put together from others.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub fused: BTreeSet<u32>,
    /// Whether "two" comes before "ten" in twenty.
    pub multiplier_first: bool,
    /// Whether "ten" comes before "two" in twelve.
    pub larger_first: bool,
    /// The word between the parts of a sum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linker: Option<LexemeId>,
    /// Some numbers in words: those to twenty, the tens and a few large
    /// ones. They follow from the rest.
    pub examples: BTreeMap<u32, Vec<LexemeId>>,
}

/// The numbers shown, as far as a language can count.
const SHOWN: [u32; 11] = [21, 22, 30, 40, 50, 60, 70, 80, 90, 100, 145];
const LARGE: [u32; 5] = [200, 365, 400, 1000, 2500];

impl Numerals {
    /// The words of a number, in the order they are said; `None` for zero
    /// and beyond the limit.
    #[must_use]
    pub fn compose(&self, n: u32) -> Option<Vec<LexemeId>> {
        (1..=self.limit).contains(&n).then(|| self.parts(n))?
    }

    /// The largest number with a word that `n` is counted by.
    fn base_of(&self, n: u32) -> Option<u32> {
        let mut bases = self.system.bases().iter().rev().copied();
        bases.find(|b| *b <= n && self.words.contains_key(b))
    }

    /// Whether a number is said as a sum, and not as a multiple; `None` if
    /// it is a single word or cannot be said.
    #[must_use]
    pub fn is_sum(&self, n: u32) -> Option<bool> {
        let single = n > self.limit || self.words.contains_key(&n);
        Some(!n.is_multiple_of(self.base_of(n).filter(|_| !single)?))
    }

    fn parts(&self, n: u32) -> Option<Vec<LexemeId>> {
        if let Some(word) = self.words.get(&n) {
            return Some(vec![*word]);
        }
        let base = self.base_of(n)?;
        let (times, rest) = (n / base, n % base);
        let power = *self.words.get(&base)?;
        // A multiple that has grown into one word is used in sums as well.
        let mut larger = if times == 1 {
            vec![power]
        } else if let Some(whole) = self.words.get(&(times * base)) {
            vec![*whole]
        } else {
            let mut times = self.parts(times)?;
            if self.multiplier_first {
                times.push(power);
            } else {
                times.insert(0, power);
            }
            times
        };
        if rest == 0 {
            return Some(larger);
        }
        let mut smaller = self.parts(rest)?;
        let linker = self.linker;
        Some(if self.larger_first {
            larger.extend(linker);
            larger.extend(smaller);
            larger
        } else {
            smaller.extend(linker);
            smaller.extend(larger);
            smaller
        })
    }

    /// Whether a sum could be heard as a product without a linking word.
    #[must_use]
    pub const fn needs_linker(&self) -> bool {
        self.multiplier_first != self.larger_first
    }

    /// Works out what follows from the rest: the limit and the examples.
    /// `adds` is whether a restricted system goes on beyond its words.
    fn settle(&mut self, adds: bool) {
        let top = self
            .words
            .keys()
            .copied()
            .filter(|v| self.system.bases().contains(v));
        let top = top.max().unwrap_or(5);
        self.limit = match (self.system, top) {
            (SystemKind::Restricted, _) if adds => 9,
            (SystemKind::Restricted, _) => 5,
            (_, 1000) => 9999,
            (_, 400) => 7999,
            (SystemKind::Vigesimal | SystemKind::QuinaryVigesimal, _) => 399,
            (_, 100) => 999,
            _ => 99,
        };
        let shown = (1..=20).chain(SHOWN).chain(LARGE);
        self.examples = shown.filter_map(|n| Some((n, self.compose(n)?))).collect();
    }
}

/// `[[systems]]` of `data/numerals.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemData {
    pub kind: SystemKind,
    pub weight: u32,
    pub words: Vec<u32>,
    pub powers: Vec<PowerData>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerData {
    pub value: u32,
    pub p: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleData {
    pub ten_in_quinary: Probability,
    pub restricted_adds: Probability,
    pub multiplier_first: Probability,
    pub larger_first: Probability,
    pub linker: Probability,
    pub linkers: Vec<ConceptId>,
    pub twenty_is_person: Probability,
    pub teens_fused: Probability,
    pub tens_fused: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShiftData {
    pub from: SystemKind,
    pub to: SystemKind,
    pub p: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeData {
    pub teens_fuse: Probability,
    pub tens_fuse: Probability,
    pub power_gained: Probability,
    pub sum_turns: Probability,
    pub linker_gained: Probability,
    pub linker_lost: Probability,
    pub shifts: Vec<ShiftData>,
}

/// `data/numerals.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumeralData {
    pub systems: Vec<SystemData>,
    pub rules: RuleData,
    pub change: ChangeData,
}

impl NumeralData {
    /// Checks that every number mentioned has a concept, and that each kind
    /// of system has its one entry.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        if self.systems.is_empty() || self.rules.linkers.is_empty() {
            return Err("no system, or no linking word".to_owned());
        }
        for s in &self.systems {
            if self.systems.iter().filter(|x| x.kind == s.kind).count() != 1 {
                return Err(format!("two systems are {:?}", s.kind));
            }
            let mut values = s
                .words
                .iter()
                .copied()
                .chain(s.powers.iter().map(|p| p.value));
            if let Some(v) = values.find(|v| lexicon.number(*v).is_none()) {
                return Err(format!("no concept has the value {v}"));
            }
        }
        let shifts = self.change.shifts.iter().flat_map(|s| [s.from, s.to]);
        let kinds = shifts.collect::<BTreeSet<_>>();
        if let Some(k) = kinds.iter().find(|k| self.system(**k).is_none()) {
            return Err(format!("no system is {k:?}"));
        }
        let mut linkers = self.rules.linkers.iter();
        match linkers.find(|c| lexicon.concept(c).is_none()) {
            Some(c) => Err(format!("unknown concept {c}")),
            None => Ok(()),
        }
    }

    #[must_use]
    pub fn system(&self, kind: SystemKind) -> Option<&SystemData> {
        self.systems.iter().find(|s| s.kind == kind)
    }
}

/// The lexemes for numbers in a lexicon, by value.
#[must_use]
pub fn number_words(concepts: &LexiconData, lexicon: &Lexicon) -> BTreeMap<u32, LexemeId> {
    let of = |l: &Lexeme| -> Vec<(u32, LexemeId)> {
        let values = l.concepts.iter().filter_map(|c| concepts.concept(c)?.value);
        values.map(|v| (v, l.id)).collect()
    };
    lexicon.lexemes.iter().flat_map(of).collect()
}

/// The numbers that a system puts together from ten: eleven to nineteen, or
/// the tens it multiplies out. Each with its smaller part and ten.
#[must_use]
pub fn fusible(
    system: SystemKind,
    words: &BTreeMap<u32, LexemeId>,
    teens: bool,
) -> Vec<(u32, u32)> {
    if !words.contains_key(&10) || !words.contains_key(&9) {
        return Vec::new();
    }
    match (teens, system) {
        (true, _) => (1..=9).map(|n| (10 + n, n)).collect(),
        (false, SystemKind::Decimal) => (2..=9).map(|n| (10 * n, n)).collect(),
        (false, _) => Vec::new(),
    }
}

/// The words that eleven to nineteen or the tens give when their parts grow
/// together, without a linking word: all of them, or none if two would be
/// alike or sound like another word.
pub fn fuse(
    maker: &FormMaker<'_>,
    lexicon: &Lexicon,
    numerals: &Numerals,
    teens: bool,
    with: &str,
) -> Vec<(u32, Built, Word)> {
    let mut used: BTreeSet<String> = lexicon.lexemes.iter().map(|l| l.form.phonemes()).collect();
    let ten_first = if teens {
        numerals.larger_first
    } else {
        !numerals.multiplier_first
    };
    let numbers = fusible(numerals.system, &numerals.words, teens);
    let word = |value: u32| Some(lexicon.get(*numerals.words.get(&value)?)?.id);
    let mut fused = |(value, part): (u32, u32)| {
        if numerals.words.contains_key(&value) {
            return None;
        }
        let (ten, unit) = (word(10)?, word(part)?);
        let (first, second) = if ten_first { (ten, unit) } else { (unit, ten) };
        let form = |id| lexicon.get(id).map(|l| &l.form);
        let form = formation::compound(maker, form(first)?, form(second)?)?;
        let built = Built {
            parts: Parts::Compound {
                first,
                second,
                head_last: !ten_first,
            },
            with: with.to_owned(),
        };
        used.insert(form.phonemes()).then_some((value, built, form))
    };
    let all: Option<Vec<_>> = numbers.into_iter().map(&mut fused).collect();
    all.unwrap_or_default()
}

/// Draws how a proto-language counts, and gives its lexicon the words for
/// numbers above five, each new root from a stream of its own.
pub fn generate(
    data: &NumeralData,
    concepts: &LexiconData,
    maker: &FormMaker<'_>,
    (seed, stream): (Seed, &str),
    lexicon: &mut Lexicon,
) -> Numerals {
    let mut rng = Stream::derive(seed, stream, "system");
    let chosen = rng.choose_weighted(&data.systems, |s| s.weight);
    let system = chosen.or(data.systems.first());
    let system = system.expect("the data were checked to have a system");
    let rules = &data.rules;
    let mut values: BTreeSet<u32> = system.words.iter().copied().collect();
    if system.kind == SystemKind::QuinaryVigesimal && rng.chance(rules.ten_in_quinary) {
        values.insert(10);
    }
    for p in &system.powers {
        if !rng.chance(p.p) {
            break;
        }
        values.insert(p.value);
    }
    let multiplier_first = rng.chance(rules.multiplier_first);
    let mut larger_first = rng.chance(rules.larger_first);
    if system.kind.has_long_multipliers() {
        larger_first = multiplier_first;
    }
    let person = rng.chance(rules.twenty_is_person);
    let mut used: BTreeSet<String> = lexicon.lexemes.iter().map(|l| l.form.phonemes()).collect();
    for value in values {
        let concept = concepts.number(value);
        let concept = concept.expect("the data were checked to have every number");
        if lexicon.for_concept(&concept.id.0).is_some() {
            continue;
        }
        if value == 20
            && person
            && let Some(l) = lexicon.lexemes.iter_mut().find(|l| l.has("person"))
        {
            l.concepts.push(concept.id.clone());
            continue;
        }
        let mut word_rng = Stream::derive(seed, stream, &concept.id.0);
        let form = maker.root(concept.frequency, &mut word_rng, &used);
        used.insert(form.phonemes());
        lexicon.add(concept, form, Origin::ProtoRoot, None);
    }
    let words = number_words(concepts, lexicon);
    let mut out = Numerals {
        system: system.kind,
        limit: 0,
        words,
        fused: BTreeSet::new(),
        multiplier_first,
        larger_first,
        linker: None,
        examples: BTreeMap::new(),
    };
    if out.needs_linker() || rng.chance(rules.linker) {
        let word = rng.choose(&rules.linkers);
        out.linker = word.and_then(|c| Some(lexicon.for_concept(&c.0)?.id));
    }
    let adds = rng.chance(rules.restricted_adds);
    out.settle(adds);
    out
}

/// Lets a proto-language's teens and tens be single words, once the words
/// they are made of have their final forms.
pub fn fuse_some(
    data: &NumeralData,
    concepts: &LexiconData,
    maker: &FormMaker<'_>,
    rng: &mut Stream,
    lexicon: &mut Lexicon,
    numerals: &mut Numerals,
) {
    for (teens, p) in [
        (true, data.rules.teens_fused),
        (false, data.rules.tens_fused),
    ] {
        if !rng.chance(p) {
            continue;
        }
        for (value, built, form) in fuse(maker, lexicon, numerals, teens, "proto") {
            if let Some(concept) = concepts.number(value) {
                let id = lexicon.add(concept, form, Origin::Coined, Some(built));
                numerals.words.insert(value, id);
                numerals.fused.insert(value);
            }
        }
    }
    let adds = numerals.limit > 5;
    numerals.settle(adds);
}

/// A change in how a language counts, beside the words it gains or replaces,
/// which are among its lexical changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NumeralChange {
    /// It counts by another number.
    System {
        from: SystemKind,
        to: SystemKind,
    },
    /// Eleven to nineteen, or the tens, became single words.
    Fused {
        teens: bool,
    },
    /// It got a word for a higher number.
    Power {
        value: u32,
    },
    /// The parts of new sums stand the other way round.
    SumTurned {
        larger_first: bool,
    },
    LinkerGained {
        word: LexemeId,
    },
    LinkerLost,
}

/// How a daughter counts: as its parent did, but for the changes, with the
/// words of its own lexicon. `parent_words` is the parent's.
#[must_use]
pub fn follow(
    concepts: &LexiconData,
    (parent, parent_words): (&Numerals, &Lexicon),
    changes: &[NumeralChange],
    lexicon: &Lexicon,
) -> Numerals {
    let mut out = parent.clone();
    let mut linker = parent.linker;
    for c in changes {
        match c {
            NumeralChange::System { to, .. } => out.system = *to,
            NumeralChange::Fused { teens } => {
                let numbers = fusible(out.system, &number_words(concepts, lexicon), *teens);
                out.fused.extend(numbers.into_iter().map(|(v, _)| v));
            }
            NumeralChange::Power { .. } => {}
            NumeralChange::SumTurned { larger_first } => out.larger_first = *larger_first,
            NumeralChange::LinkerGained { word } => linker = Some(*word),
            NumeralChange::LinkerLost => linker = None,
        }
    }
    out.words = number_words(concepts, lexicon);
    // Where the linking word was replaced, its successor links.
    out.linker = linker.and_then(|id| {
        let now = lexicon.get(id).or_else(|| {
            let mut concepts = parent_words.get(id)?.concepts.iter();
            concepts.find_map(|c| lexicon.for_concept(&c.0))
        });
        Some(now?.id)
    });
    out.settle(parent.limit > 5);
    out
}
