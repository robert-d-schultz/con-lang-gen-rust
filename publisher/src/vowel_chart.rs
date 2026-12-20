//! The vowel charts: measured means on the IPA trapezoid, the regions each
//! phoneme claims, and arrows from phonemes to their allophones.
//!
//! Coordinates are chart units (tenths of a millimetre), y growing from
//! close to open. Everything is integer arithmetic, so the `.tex` is the
//! same on every platform.

use std::collections::BTreeMap;

use conlang_engine::history::VowelShift;
use conlang_engine::phonology::segment::{Backness, Height};
use conlang_engine::phonology::vowel_space::{VowelAllophone, VowelMeasure};
use conlang_engine::record::Language;
use serde::Serialize;

/// Width of the close (top) edge.
const WIDTH: i64 = 600;
/// How far in the open-front corner sits from the close-front corner.
const SLANT: i64 = 300;
/// Height of the chart.
const HEIGHT: i64 = 420;
/// How far dots stay in from the outline, so no dot or arrow sits on an edge.
const MARGIN: i64 = 50;

/// A vowel symbol on a chart, beside its dot.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct VowelPoint {
    pub ipa: String,
    pub x: i64,
    pub y: i64,
    /// Where the symbol sits relative to its dot, as a TikZ anchor: left of
    /// the dot if unrounded, right if rounded (the IPA chart's convention),
    /// and raised off the bottom edge for open vowels.
    pub anchor: &'static str,
}

/// A straight line on a chart.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Line {
    pub x1: i64,
    pub y1: i64,
    pub x2: i64,
    pub y2: i64,
}

/// An arrow from a phoneme to one of its allophones.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Arrow {
    pub line: Line,
    /// The allophone, which the template brackets.
    pub allophone: String,
    /// Where its label sits: beyond the arrowhead, clear of the arrow.
    pub anchor: &'static str,
    /// The rule's number in the allophony list.
    pub rule: usize,
    /// Whether this arrow draws its target's dot and label: only the first
    /// of several arrows that meet at one point does.
    pub label: bool,
    /// Whether the change reached only some of the vowel's occurrences.
    pub dashed: bool,
}

/// Everything the templates draw.
#[derive(Clone, Debug, Serialize, Default)]
pub struct VowelCharts {
    /// Each oral vowel quality at its measured mean.
    pub points: Vec<VowelPoint>,
    /// The boundaries between the regions of vowels (or rounding pairs),
    /// each drawn once.
    pub boundaries: Vec<Line>,
    /// Vowel allophones; empty when no rule moves a vowel.
    pub arrows: Vec<Arrow>,
    /// Mean formants, for the measurements table.
    pub formants: Vec<Formants>,
}

/// One row of the measurements table.
#[derive(Clone, Debug, Serialize)]
pub struct Formants {
    pub ipa: String,
    pub f1: u16,
    pub f2: u16,
    pub f1_spread: u16,
    pub f2_spread: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pt {
    x: i64,
    y: i64,
}

/// The point at a height and backness given in thousandths, mapped into
/// the chart less a margin on every side.
fn place(height: u16, backness: u16) -> Pt {
    let y = MARGIN + i64::from(height.min(1000)) * (HEIGHT - 2 * MARGIN) / 1000;
    let front = SLANT * y / HEIGHT + MARGIN;
    let back = WIDTH - MARGIN;
    Pt {
        x: front + i64::from(backness.min(1000)) * (back - front) / 1000,
        y,
    }
}

fn anchor(height: Height, rounded: bool) -> &'static str {
    match (height == Height::Open, rounded) {
        (false, false) => "east",
        (false, true) => "west",
        (true, false) => "south east",
        (true, true) => "south west",
    }
}

/// Where an arrow's target symbol sits: on its side of the dot by the
/// IPA chart's convention, as for the vowels themselves, so that a target
/// sharing a place with a vowel of the other rounding (/u/ fronted to [y]
/// at /i/'s place) does not cover it. When the arrow comes in from that
/// side, along `(dx, dy)`, the symbol moves up or down off the arrow.
fn target_anchor(height: Height, rounded: bool, dx: i64, dy: i64) -> &'static str {
    let from_label_side = if rounded { dx < 0 } else { dx > 0 };
    if !from_label_side || dx.abs() <= dy.abs() {
        return anchor(height, rounded);
    }
    // y runs downwards: dy > 0 means the arrow comes from above. Only a
    // clearly falling arrow (steeper than about 1 in 3) puts the symbol
    // below; a level one leaves it above.
    match (3 * dy > dx.abs(), rounded) {
        (true, false) => "north east",
        (true, true) => "north west",
        (false, false) => "south east",
        (false, true) => "south west",
    }
}

/// Which side of a cell's edge it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    /// The chart's outline.
    Border,
    /// The bisector with another site.
    Site(usize),
}

/// The trapezoid as a polygon whose edges are tagged.
fn trapezoid() -> Vec<(Pt, Edge)> {
    [
        Pt { x: 0, y: 0 },
        Pt { x: WIDTH, y: 0 },
        Pt {
            x: WIDTH,
            y: HEIGHT,
        },
        Pt {
            x: SLANT,
            y: HEIGHT,
        },
    ]
    .into_iter()
    .map(|p| (p, Edge::Border))
    .collect()
}

/// Cuts a convex polygon down to the points nearer `a` than `b`; the new
/// edge, along their bisector, is tagged `Edge::Site(other)`. Each entry's
/// tag is that of the edge leaving it.
fn clip(poly: &[(Pt, Edge)], a: Pt, b: Pt, other: usize) -> Vec<(Pt, Edge)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    // Twice the signed distance past the bisector, scaled: > 0 is b's side.
    let side = |p: Pt| (2 * p.x - a.x - b.x) * dx + (2 * p.y - a.y - b.y) * dy;
    let cross = |p: Pt, q: Pt| {
        let (fp, fq) = (side(p), side(q));
        let den = fp - fq;
        Pt {
            x: p.x + (q.x - p.x) * fp / den,
            y: p.y + (q.y - p.y) * fp / den,
        }
    };
    let mut out = Vec::new();
    for (i, &(p, tag)) in poly.iter().enumerate() {
        let (q, _) = poly[(i + 1) % poly.len()];
        let (p_in, q_in) = (side(p) <= 0, side(q) <= 0);
        match (p_in, q_in) {
            (true, true) => out.push((p, tag)),
            (true, false) => {
                out.push((p, tag));
                out.push((cross(p, q), Edge::Site(other)));
            }
            (false, true) => out.push((cross(p, q), tag)),
            (false, false) => {}
        }
    }
    out
}

/// The boundaries between the Voronoi cells of `sites`, clipped to the
/// chart, each drawn once.
fn boundaries(sites: &[Pt]) -> Vec<Line> {
    let mut lines = Vec::new();
    for (i, &a) in sites.iter().enumerate() {
        let mut cell = trapezoid();
        for (j, &b) in sites.iter().enumerate() {
            if i != j && a != b && !cell.is_empty() {
                cell = clip(&cell, a, b, j);
            }
        }
        for (k, &(p, tag)) in cell.iter().enumerate() {
            let (q, _) = cell[(k + 1) % cell.len()];
            if matches!(tag, Edge::Site(j) if j > i) && p != q {
                lines.push(Line {
                    x1: p.x,
                    y1: p.y,
                    x2: q.x,
                    y2: q.y,
                });
            }
        }
    }
    lines
}

/// Lays out the vowel charts of a language: its measured vowels, and
/// arrows to its vowel allophones.
#[must_use]
pub fn charts(lang: &Language) -> VowelCharts {
    let ph = &lang.phonology;
    let moved: Vec<(VowelAllophone, bool)> = ph
        .vowel_allophones
        .iter()
        .map(|a| (a.clone(), false))
        .collect();
    layout(&ph.vowel_space, &moved)
}

/// Lays out a chart of the parent's vowels with arrows to the qualities
/// that a branch's sound laws turned them into, numbered by law. A shift
/// that reached only some of a vowel's occurrences is dashed.
#[must_use]
pub fn shift_chart(parent: &Language, shifts: &[&VowelShift]) -> VowelCharts {
    let moved: Vec<(VowelAllophone, bool)> = shifts
        .iter()
        .map(|s| {
            (
                VowelAllophone {
                    rule: s.law,
                    phoneme: s.from,
                    allophone: s.to,
                    height: s.height,
                    backness: s.backness,
                },
                s.changed < s.of,
            )
        })
        .collect();
    layout(&parent.phonology.vowel_space, &moved)
}

fn layout(space: &[VowelMeasure], moved: &[(VowelAllophone, bool)]) -> VowelCharts {
    let mut points = Vec::new();
    let mut groups: BTreeMap<(Height, Backness), Vec<Pt>> = BTreeMap::new();
    let mut formants = Vec::new();
    for m in space {
        let Some(v) = m.vowel.vowel() else { continue };
        let p = place(m.height, m.backness);
        points.push(VowelPoint {
            ipa: m.vowel.to_string(),
            x: p.x,
            y: p.y,
            anchor: anchor(v.height, v.rounded),
        });
        // A rounding pair shares one region: the chart has no rounding axis.
        groups.entry((v.height, v.backness)).or_default().push(p);
        formants.push(Formants {
            ipa: m.vowel.to_string(),
            f1: m.f1,
            f2: m.f2,
            f1_spread: m.f1_spread,
            f2_spread: m.f2_spread,
        });
    }
    let sites: Vec<Pt> = groups
        .values()
        .map(|ps| {
            let n = i64::try_from(ps.len()).unwrap_or(1).max(1);
            Pt {
                x: ps.iter().map(|p| p.x).sum::<i64>() / n,
                y: ps.iter().map(|p| p.y).sum::<i64>() / n,
            }
        })
        .collect();
    let mut targets = std::collections::BTreeSet::new();
    let arrows = moved
        .iter()
        .filter_map(|(a, dashed)| {
            let from = space.iter().find(|m| m.vowel == a.phoneme)?;
            let p = place(from.height, from.backness);
            let q = place(a.height, a.backness);
            let anchor = match a.allophone.vowel() {
                Some(v) => target_anchor(v.height, v.rounded, q.x - p.x, q.y - p.y),
                None => "west",
            };
            Some(Arrow {
                line: Line {
                    x1: p.x,
                    y1: p.y,
                    x2: q.x,
                    y2: q.y,
                },
                allophone: a.allophone.to_string(),
                anchor,
                rule: a.rule,
                label: targets.insert((q.x, q.y, a.allophone)),
                dashed: *dashed,
            })
        })
        .collect();
    VowelCharts {
        points,
        boundaries: boundaries(&sites),
        arrows,
        formants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(p: Pt) -> bool {
        p.y >= 0 && p.y <= HEIGHT && p.x >= SLANT * p.y / HEIGHT - 1 && p.x <= WIDTH
    }

    #[test]
    fn two_sites_split_the_chart_down_the_bisector() {
        let lines = boundaries(&[Pt { x: 100, y: 200 }, Pt { x: 500, y: 200 }]);
        assert_eq!(lines.len(), 1);
        let l = lines[0];
        assert_eq!((l.x1, l.x2), (300, 300));
        assert_eq!((l.y1.min(l.y2), l.y1.max(l.y2)), (0, HEIGHT));
    }

    #[test]
    fn boundaries_stay_on_the_chart_and_are_drawn_once() {
        let sites = [
            place(0, 0),
            place(0, 1000),
            place(400, 30),
            place(400, 970),
            place(1000, 520),
            place(700, 0),
        ];
        let lines = boundaries(&sites);
        assert!(!lines.is_empty());
        for l in &lines {
            assert!(inside(Pt { x: l.x1, y: l.y1 }), "{l:?}");
            assert!(inside(Pt { x: l.x2, y: l.y2 }), "{l:?}");
        }
        let mut sorted: Vec<_> = lines
            .iter()
            .map(|l| {
                let (a, b) = ((l.x1, l.y1), (l.x2, l.y2));
                if a < b { (a, b) } else { (b, a) }
            })
            .collect();
        sorted.sort_unstable();
        let n = sorted.len();
        sorted.dedup();
        assert_eq!(sorted.len(), n, "no boundary is drawn twice");
    }

    #[test]
    fn places_stay_a_margin_inside_the_chart() {
        assert_eq!(
            place(0, 1000),
            Pt {
                x: WIDTH - MARGIN,
                y: MARGIN
            }
        );
        assert_eq!(place(1000, 1000).y, HEIGHT - MARGIN);
        for h in (0..=1000).step_by(50) {
            for b in (0..=1000).step_by(50) {
                let p = place(h, b);
                assert!(p.y >= MARGIN && p.y <= HEIGHT - MARGIN, "{p:?}");
                let front = SLANT * p.y / HEIGHT;
                assert!(p.x >= front + MARGIN && p.x <= WIDTH - MARGIN, "{p:?}");
            }
        }
    }

    #[test]
    fn arrow_targets_keep_the_rounding_side_and_clear_the_arrow() {
        // /u/ fronted to [y], arriving from the right on the rounded side:
        // the symbol goes right of the dot, lifted off the arrow, not over
        // the /i/ that shares its place.
        assert_eq!(target_anchor(Height::Close, true, -400, 0), "south west");
        assert_eq!(target_anchor(Height::Close, true, -400, 20), "south west");
        // Arriving from the other side, or from above, it sits beside its dot.
        assert_eq!(target_anchor(Height::Close, true, 400, 0), "west");
        assert_eq!(target_anchor(Height::Close, false, 0, 200), "east");
        // An unrounded target reached from the left and above goes below.
        assert_eq!(target_anchor(Height::Mid, false, 300, 150), "north east");
    }
}
