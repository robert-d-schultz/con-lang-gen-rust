//! "Measured" vowel qualities: where each vowel phoneme's tokens fall on
//! average, and how widely they scatter.
//!
//! Each oral vowel quality starts at its cardinal place on the IPA vowel
//! trapezoid. The qualities then repel one another, as in dispersion theory
//! (Liljencrants and Lindblom 1972), so a sparse system spreads into the
//! space it has: the /e/ of a five-vowel system settles between close-mid
//! and open-mid. A little seeded noise follows. Formants are read off the
//! final place. All arithmetic is on integers, so every platform agrees.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::VowelSpaceData;
use super::inventory::Inventory;
use super::segment::{Backness, Segment, Vowel};
use crate::rng::Stream;

/// One vowel quality's measurements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VowelMeasure {
    /// The quality, as a short oral vowel. Long and nasal vowels share it.
    pub vowel: Segment,
    /// Mean height, in thousandths of the chart from close (0) to open (1000).
    pub height: u16,
    /// Mean backness, in thousandths of the chart's width at that height,
    /// from front (0) to back (1000).
    pub backness: u16,
    /// Mean first formant, Hz.
    pub f1: u16,
    /// Mean second formant, Hz.
    pub f2: u16,
    /// Standard deviation of the first formant across tokens, Hz.
    pub f1_spread: u16,
    /// Standard deviation of the second formant across tokens, Hz.
    pub f2_spread: u16,
}

/// An allophone of a vowel phoneme that moves it on the chart.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VowelAllophone {
    /// The allophonic rule that makes it, counted from 1 in rule order.
    pub rule: usize,
    /// The phoneme's quality.
    pub phoneme: Segment,
    /// The allophone's quality.
    pub allophone: Segment,
    /// Mean place, as in [`VowelMeasure`]: the phoneme's measured place,
    /// moved as far as the rule moves the cardinal vowels.
    pub height: u16,
    pub backness: u16,
}

/// A vowel's quality: the same vowel, short and oral.
#[must_use]
pub const fn quality(v: Vowel) -> Vowel {
    Vowel {
        nasal: false,
        long: false,
        ..v
    }
}

/// A point on the chart, in chart units; y grows from close to open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point {
    x: i64,
    y: i64,
}

/// The chart's shape, guarded against degenerate data.
struct Chart {
    width: i64,
    slant: i64,
    height: i64,
}

impl Chart {
    fn new(d: &VowelSpaceData) -> Self {
        let width = d.chart_width.max(2);
        Self {
            width,
            slant: d.chart_slant.clamp(0, width - 1),
            height: d.chart_height.max(1),
        }
    }

    /// The front edge's x at height `y`.
    fn front(&self, y: i64) -> i64 {
        self.slant * y / self.height
    }

    fn clamp(&self, p: Point) -> Point {
        let y = p.y.clamp(0, self.height);
        Point {
            x: p.x.clamp(self.front(y), self.width),
            y,
        }
    }

    fn cardinal(&self, v: Vowel) -> Point {
        let y = i64::from(v.height.rank()) * self.height / 6;
        let front = self.front(y);
        let x = match v.backness {
            Backness::Front => front,
            Backness::Central => (front + self.width) / 2,
            Backness::Back => self.width,
        };
        Point { x, y }
    }

    /// The point at height and backness in thousandths.
    fn point_at(&self, height: i64, backness: i64) -> Point {
        let y = height * self.height / 1000;
        let front = self.front(y);
        Point {
            x: front + backness * (self.width - front) / 1000,
            y,
        }
    }

    /// Height and backness in thousandths.
    fn permille(&self, p: Point) -> (i64, i64) {
        let front = self.front(p.y);
        let span = (self.width - front).max(1);
        (p.y * 1000 / self.height, (p.x - front) * 1000 / span)
    }
}

/// The distinct oral short qualities of an inventory, in order.
fn qualities(inventory: &Inventory) -> Vec<Vowel> {
    inventory
        .vowels
        .iter()
        .filter_map(|s| s.vowel())
        .map(quality)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// One step of mutual repulsion plus the pull back to the cardinal places.
fn disperse(d: &VowelSpaceData, chart: &Chart, vowels: &[Vowel], home: &[Point], at: &mut [Point]) {
    let r2 = d.dispersion_rounding_distance * d.dispersion_rounding_distance;
    let next: Vec<Point> = at
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (mut fx, mut fy) = (0_i64, 0_i64);
            for (j, q) in at.iter().enumerate() {
                if i == j {
                    continue;
                }
                let (dx, dy) = (p.x - q.x, p.y - q.y);
                let extra = if vowels[i].rounded == vowels[j].rounded {
                    0
                } else {
                    r2
                };
                let d2 = (dx * dx + dy * dy + extra).max(1);
                fx += dx * d.dispersion_strength / d2;
                fy += dy * d.dispersion_strength / d2;
            }
            fx += (home[i].x - p.x) * d.dispersion_anchor / 100;
            fy += (home[i].y - p.y) * d.dispersion_anchor / 100;
            chart.clamp(Point {
                x: p.x + fx,
                y: p.y + fy,
            })
        })
        .collect();
    at.copy_from_slice(&next);
}

/// A signed offset in `-max..=max`, peaking at zero.
fn noise(stream: &mut Stream, max: u32) -> i64 {
    i64::from(stream.triangular(0, max, max.saturating_mul(2))) - i64::from(max)
}

fn to_u16(n: i64) -> u16 {
    u16::try_from(n.max(0)).unwrap_or(u16::MAX)
}

/// Measures every oral vowel quality of `inventory`.
#[must_use]
pub fn generate(
    d: &VowelSpaceData,
    inventory: &Inventory,
    stream: &mut Stream,
) -> Vec<VowelMeasure> {
    let chart = Chart::new(d);
    let vowels = qualities(inventory);
    let home: Vec<Point> = vowels.iter().map(|v| chart.cardinal(*v)).collect();
    let mut at = home.clone();
    for _ in 0..d.dispersion_steps {
        disperse(d, &chart, &vowels, &home, &mut at);
    }
    vowels
        .iter()
        .zip(at)
        .map(|(v, p)| {
            let p = chart.clamp(Point {
                x: p.x + noise(stream, d.jitter),
                y: p.y + noise(stream, d.jitter),
            });
            let (h, b) = chart.permille(p);
            let f1 = d.f1_close + (d.f1_open - d.f1_close) * h / 1000;
            let front = d.f2_front_close + (d.f2_front_open - d.f2_front_close) * h / 1000;
            let back = d.f2_back_close + (d.f2_back_open - d.f2_back_close) * h / 1000;
            let f2 = front + (back - front) * b / 1000 - if v.rounded { d.f2_rounding } else { 0 };
            let mut spread = |f: i64, pct: i64| {
                let base = f * pct / 100;
                base + base * noise(stream, d.spread_jitter) / 100
            };
            let f1_spread = spread(f1, d.f1_spread);
            let f2_spread = spread(f2, d.f2_spread);
            VowelMeasure {
                vowel: Segment::Vowel(*v),
                height: to_u16(h),
                backness: to_u16(b),
                f1: to_u16(f1),
                f2: to_u16(f2),
                f1_spread: to_u16(f1_spread),
                f2_spread: to_u16(f2_spread),
            }
        })
        .collect()
}

/// Places each vowel allophone: `changes` holds, for each rule (counted
/// from 0), a phoneme quality and the quality the rule gives it.
#[must_use]
pub fn allophones(
    d: &VowelSpaceData,
    measures: &[VowelMeasure],
    changes: &BTreeSet<(usize, Vowel, Vowel)>,
) -> Vec<VowelAllophone> {
    let chart = Chart::new(d);
    changes
        .iter()
        .filter_map(|&(rule, from, to)| {
            let m = measures.iter().find(|m| m.vowel == Segment::Vowel(from))?;
            let at = chart.point_at(i64::from(m.height), i64::from(m.backness));
            let (a, b) = (chart.cardinal(from), chart.cardinal(to));
            let p = chart.clamp(Point {
                x: at.x + b.x - a.x,
                y: at.y + b.y - a.y,
            });
            let (h, k) = chart.permille(p);
            Some(VowelAllophone {
                rule: rule + 1,
                phoneme: Segment::Vowel(from),
                allophone: Segment::Vowel(to),
                height: to_u16(h),
                backness: to_u16(k),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::phonology::segment::Height;
    use crate::rng::Seed;

    fn vowel(height: Height, backness: Backness, rounded: bool) -> Segment {
        Segment::Vowel(Vowel {
            height,
            backness,
            rounded,
            nasal: false,
            long: false,
        })
    }

    fn measure(segments: &[Segment], seed: u64) -> Vec<VowelMeasure> {
        let cat = Catalogue::load_default().expect("the default catalogue loads");
        let inventory = Inventory::from_segments(segments.iter().copied());
        generate(
            &cat.phonology.vowel_space,
            &inventory,
            &mut Stream::new(Seed(seed), "test"),
        )
    }

    fn five() -> Vec<Segment> {
        vec![
            vowel(Height::Close, Backness::Front, false),
            vowel(Height::CloseMid, Backness::Front, false),
            vowel(Height::Open, Backness::Central, false),
            vowel(Height::CloseMid, Backness::Back, true),
            vowel(Height::Close, Backness::Back, true),
        ]
    }

    #[test]
    fn measurements_stay_on_the_chart_and_keep_the_vowels_in_order() {
        for seed in 0..50 {
            let m = measure(&five(), seed);
            assert_eq!(m.len(), 5);
            for v in &m {
                assert!(v.height <= 1000 && v.backness <= 1000, "{v:?}");
                assert!((200..=900).contains(&v.f1), "{v:?}");
                assert!((500..=2500).contains(&v.f2), "{v:?}");
                assert!(v.f1_spread > 0 && v.f2_spread > 0, "{v:?}");
            }
            let f1 = |ipa: &str| m.iter().find(|v| v.vowel.to_string() == ipa).map(|v| v.f1);
            // Close vowels have the lowest F1, open the highest.
            assert!(f1("i") < f1("e") && f1("e") < f1("a"), "{m:?}");
            assert!(f1("u") < f1("o") && f1("o") < f1("a"), "{m:?}");
            let f2 = |ipa: &str| m.iter().find(|v| v.vowel.to_string() == ipa).map(|v| v.f2);
            assert!(f2("i") > f2("a") && f2("a") > f2("u"), "{m:?}");
        }
    }

    #[test]
    fn a_sparse_system_lowers_its_mid_vowels() {
        // With nothing between close-mid and open, /e/ drifts down on average.
        let heights: Vec<u64> = (0..40)
            .filter_map(|seed| {
                measure(&five(), seed)
                    .iter()
                    .find(|v| v.vowel.to_string() == "e")
                    .map(|v| u64::from(v.height))
            })
            .collect();
        assert_eq!(heights.len(), 40);
        let mean = heights.iter().sum::<u64>() / 40;
        assert!(mean > 333 + 30, "mean height {mean}");
    }

    #[test]
    fn long_and_nasal_vowels_share_their_quality() {
        let mut segs = five();
        segs.push(Segment::Vowel(Vowel {
            height: Height::Close,
            backness: Backness::Front,
            rounded: false,
            nasal: true,
            long: true,
        }));
        assert_eq!(measure(&segs, 3), measure(&five(), 3));
    }
}
