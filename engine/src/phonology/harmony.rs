//! Vowel harmony: the vowels of a word belong to one of two sets.
//!
//! A rewrite rule (see [`super::rule`]) may bring it in, but what lives on is
//! not one: it holds between vowels
//! any number of consonants and neutral vowels apart, and it says which words
//! there can be as much as how affixes change. So it is a set of its own, of
//! pairs of vowels, that builds words and picks the shapes of affixes.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{HarmonyData, HarmonyFeature, HarmonySystem, Side};
use super::inventory::Inventory;
use super::segment::{Segment, Vowel, distance};
use crate::rng::Stream;

/// A language's vowel harmony.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Harmony {
    /// The feature it began with. Sound change may since have moved the
    /// vowels.
    pub feature: HarmonyFeature,
    /// The vowels of the two sets, and those that go with either.
    pub first: Vec<Segment>,
    pub second: Vec<Segment>,
    pub neutral: Vec<Segment>,
    /// Which vowel of the second set answers to which of the first.
    pub pairs: Vec<[Segment; 2]>,
    /// The set whose affixes a stem of neutral vowels takes.
    pub default: Side,
}

impl Harmony {
    /// The set a segment belongs to, if either.
    #[must_use]
    pub fn side(&self, seg: Segment) -> Option<Side> {
        if self.first.contains(&seg) {
            Some(Side::First)
        } else if self.second.contains(&seg) {
            Some(Side::Second)
        } else {
            None
        }
    }

    /// The set a stem belongs to: that of its first vowel that has one.
    #[must_use]
    pub fn class(&self, segs: &[Segment]) -> Side {
        let first = segs.iter().find_map(|s| self.side(*s));
        first.unwrap_or(self.default)
    }

    /// Whether every vowel that belongs to a set belongs to the same one.
    #[must_use]
    pub fn obeys(&self, segs: &[Segment]) -> bool {
        let sides: BTreeSet<Side> = segs.iter().filter_map(|s| self.side(*s)).collect();
        sides.len() < 2
    }

    /// Whether every vowel may stand in a word of this set.
    #[must_use]
    pub fn fits(&self, segs: &[Segment], side: Side) -> bool {
        segs.iter().all(|s| self.side(*s) != Some(side.other()))
    }

    /// The segment as it is in words of a set: its partner if it belongs to
    /// the other set, or, if it has none, the likest vowel there may be.
    #[must_use]
    pub fn to_side(&self, seg: Segment, side: Side) -> Segment {
        if self.side(seg) != Some(side.other()) {
            return seg;
        }
        let (from, to, own) = match side {
            Side::First => (1, 0, &self.first),
            Side::Second => (0, 1, &self.second),
        };
        if let Some(p) = self.pairs.iter().find(|p| p[from] == seg) {
            return p[to];
        }
        let allowed = own.iter().chain(&self.neutral).copied();
        allowed
            .min_by_key(|&s| (distance(seg, s), s))
            .unwrap_or(seg)
    }

    /// Segments as they are in words of a set.
    #[must_use]
    pub fn shifted(&self, segs: &[Segment], side: Side) -> Vec<Segment> {
        segs.iter().map(|s| self.to_side(*s, side)).collect()
    }

    /// Segments made to agree with the first vowel that belongs to a set.
    #[must_use]
    pub fn harmonized(&self, segs: &[Segment]) -> Vec<Segment> {
        self.shifted(segs, self.class(segs))
    }

    /// The harmony of a language with these vowels, whose short oral ones
    /// pair up so; long and nasal ones go with them.
    #[must_use]
    pub fn of_pairs(
        feature: HarmonyFeature,
        qualities: &[[Segment; 2]],
        default: Side,
        inventory: &Inventory,
    ) -> Self {
        let place = |v: Segment| {
            let q = quality(v)?;
            let pair = qualities.iter().find(|p| p.contains(&q))?;
            Some(if pair[0] == q {
                Side::First
            } else {
                Side::Second
            })
        };
        let of = |side: Option<Side>| -> Vec<Segment> {
            let vowels = inventory.vowels.iter().copied();
            vowels.filter(|v| place(*v) == side).collect()
        };
        let mut pairs = Vec::new();
        for [a, b] in qualities {
            for v in inventory.vowels.iter().filter(|v| quality(**v) == Some(*a)) {
                let (Some(v0), Some(b)) = (v.vowel(), b.vowel()) else {
                    continue;
                };
                let partner = Segment::Vowel(Vowel {
                    long: v0.long,
                    nasal: v0.nasal,
                    ..b
                });
                if inventory.contains(partner) {
                    pairs.push([*v, partner]);
                }
            }
        }
        Self {
            feature,
            first: of(Some(Side::First)),
            second: of(Some(Side::Second)),
            neutral: of(None),
            pairs,
            default,
        }
    }

    /// The same harmony in a language with these vowels, if both sets have
    /// any.
    #[must_use]
    pub fn over(&self, inventory: &Inventory) -> Option<Self> {
        let short = |p: &[Segment; 2]| Some([quality(p[0])?, quality(p[1])?]);
        let mut qualities: Vec<[Segment; 2]> = self.pairs.iter().filter_map(short).collect();
        qualities.sort();
        qualities.dedup();
        let out = Self::of_pairs(self.feature, &qualities, self.default, inventory);
        (!out.first.is_empty() && !out.second.is_empty()).then_some(out)
    }

    /// Whether every vowel of either set has its partner in the other.
    #[must_use]
    pub fn is_even(&self) -> bool {
        self.first.len() == self.pairs.len() && self.second.len() == self.pairs.len()
    }

    /// The harmony of a language that has only these vowels, if any is left.
    #[must_use]
    pub fn among(&self, inventory: &Inventory) -> Option<Self> {
        let keep = |list: &[Segment]| -> Vec<Segment> {
            let known = list.iter().filter(|s| inventory.contains(**s));
            known.copied().collect()
        };
        let out = Self {
            first: keep(&self.first),
            second: keep(&self.second),
            neutral: keep(&self.neutral),
            pairs: self
                .pairs
                .iter()
                .filter(|p| p.iter().all(|s| inventory.contains(*s)))
                .copied()
                .collect(),
            ..self.clone()
        };
        (!out.first.is_empty() && !out.second.is_empty()).then_some(out)
    }
}

fn quality(seg: Segment) -> Option<Segment> {
    let v = seg.vowel()?;
    Some(Segment::Vowel(Vowel {
        long: false,
        nasal: false,
        ..v
    }))
}

impl HarmonySystem {
    fn eligible(&self, inventory: &Inventory) -> bool {
        self.pairs.iter().flatten().all(|s| inventory.contains(*s))
            && !self.forbids.iter().any(|s| inventory.contains(*s))
    }

    /// The system in a language with these vowels.
    fn of(&self, inventory: &Inventory) -> Harmony {
        Harmony::of_pairs(self.feature, &self.pairs, self.default, inventory)
    }
}

/// The harmony in this feature that could come up in a language with these
/// vowels: each that takes part must have its partner.
#[must_use]
pub fn possible(
    data: &HarmonyData,
    feature: HarmonyFeature,
    inventory: &Inventory,
) -> Option<Harmony> {
    let mut systems = data.systems.iter().filter(|s| s.feature == feature);
    let system = systems.find(|s| s.eligible(inventory))?;
    Some(system.of(inventory)).filter(Harmony::is_even)
}

/// Draws a language's vowel harmony, if its vowels allow any.
pub fn generate(data: &HarmonyData, inventory: &Inventory, rng: &mut Stream) -> Option<Harmony> {
    let pool: Vec<&HarmonySystem> = data
        .systems
        .iter()
        .filter(|s| s.eligible(inventory))
        .collect();
    let system = rng.choose_weighted(&pool, |s| s.weight)?;
    rng.chance(data.p).then(|| system.of(inventory))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::phonology::ipa::{parse_segments, render_segments};
    use crate::rng::Seed;

    fn harmony(vowels: &str) -> Harmony {
        let cat = Catalogue::load_default().expect("data loads");
        let inventory = Inventory::from_segments(parse_segments(vowels).expect("parses"));
        (0..50)
            .find_map(|s| {
                let mut rng = Stream::new(Seed(s), "h");
                generate(&cat.phonology.harmony, &inventory, &mut rng)
            })
            .expect("the vowels allow harmony")
    }

    #[test]
    fn words_take_the_set_of_their_first_vowel() {
        let h = harmony("ieɛaɔoueːɛː");
        assert_eq!(h.feature, HarmonyFeature::TongueRoot);
        let fix = |s: &str| render_segments(&h.harmonized(&parse_segments(s).expect("parses")));
        assert_eq!(fix("ketɔ"), "keto");
        assert_eq!(fix("kɔtipeː"), "kɔtipɛː");
        assert_eq!(fix("kita"), "kita");
        assert_eq!(
            h.class(&parse_segments("kita").expect("parses")),
            Side::Second
        );
        assert!(!h.obeys(&parse_segments("ketɔ").expect("parses")));
    }

    #[test]
    fn a_vowel_with_no_partner_gives_way_to_the_likest() {
        // /oː/ has no partner /ɔː/.
        let h = harmony("ieɛaɔouoː");
        let fixed = h.harmonized(&parse_segments("kɛtoː").expect("parses"));
        assert!(h.obeys(&fixed));
        assert_eq!(fixed.len(), 4);
    }

    #[test]
    fn harmony_is_as_common_as_the_data_says() {
        let cat = Catalogue::load_default().expect("data loads");
        let inventory = Inventory::from_segments(parse_segments("ieɛaɔou").expect("parses"));
        let n = (0..4000)
            .filter(|&s| {
                let mut rng = Stream::new(Seed(s), "h");
                generate(&cat.phonology.harmony, &inventory, &mut rng).is_some()
            })
            .count();
        let expected = f64::from(cat.phonology.harmony.p.ppm()) / 1e6 * 4000.0;
        assert!((n as f64 - expected).abs() < 130.0, "{n} of 4000");
        let plain = Inventory::from_segments(parse_segments("ieaou").expect("parses"));
        assert!(
            generate(
                &cat.phonology.harmony,
                &plain,
                &mut Stream::new(Seed(1), "h")
            )
            .is_none()
        );
    }
}
