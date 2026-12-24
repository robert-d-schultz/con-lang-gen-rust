//! The vowel charts: measured means on the IPA trapezoid with the regions
//! each phoneme claims, and small charts of vowel changes, one for each
//! allophonic rule or sound law.
//!
//! Coordinates are chart units (tenths of a millimetre on the measured
//! chart), y growing from close to open. Everything is integer arithmetic,
//! so the `.tex` is the same on every platform.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::history::SoundChange;
use conlang_engine::phonology::rule::{FeatureSpec, Pattern, Rule, Target};
use conlang_engine::phonology::segment::{Backness, Binary, Height, Segment, Vowel};
use conlang_engine::phonology::vowel_space::quality;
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
/// On a chart of changes, how far a symbol stands from its place: to the
/// left if unrounded, to the right if rounded. A rounding pair thus has two
/// places, and an arrow plainly leads to one of them.
const ROUNDING: i64 = 34;
/// How much further in from the sides the places are on a chart of changes,
/// to leave room for that.
const INSET: i64 = 20;
/// The least distance between two symbols on a chart of changes.
const APART: i64 = 46;
/// How near an arrow may come to the middle of a symbol it does not join.
const CLEARANCE: i64 = 22;
/// How far an arrow's middle may be pulled aside to clear other symbols,
/// the least first.
const BENDS: [i64; 15] = [
    0, 15, -15, 30, -30, 60, -60, 90, -90, 120, -120, 150, -150, 180, -180,
];

/// A vowel symbol on a chart, beside its dot.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct VowelPoint {
    pub ipa: String,
    pub x: i64,
    pub y: i64,
    /// Whether it draws the dot: of a rounding pair, which shares one,
    /// only the first does.
    pub dot: bool,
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

/// A vowel symbol on a chart of changes.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Symbol {
    pub ipa: String,
    pub x: i64,
    pub y: i64,
    /// Whether an arrow leaves or reaches it; the others are drawn grey.
    pub active: bool,
    /// Whether it is an allophone, which the template brackets.
    pub allophone: bool,
}

/// An arrow between two symbols of a chart, by their places in its list.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Arrow {
    pub from: usize,
    pub to: usize,
    /// For an arrow that has to go round a symbol, the control points of
    /// its curve.
    pub curve: Option<Line>,
}

/// The vowel changes of one rule or law, on a chart of their own.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Panel {
    /// The number of the rule or law in its list.
    pub number: usize,
    pub name: String,
    pub symbols: Vec<Symbol>,
    pub arrows: Vec<Arrow>,
    /// Whether the change happened in some surroundings only.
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
    /// Vowel allophones, a chart for each rule that moves a vowel.
    pub panels: Vec<Panel>,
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

/// Where a vowel's symbol stands on a chart of changes: at its cardinal
/// place, moved aside for its rounding.
fn stand(v: Vowel) -> Pt {
    let height = Height::ALL.iter().position(|&h| h == v.height).unwrap_or(0);
    let height = u16::try_from(height * 1000 / (Height::ALL.len() - 1)).unwrap_or(1000);
    let (backness, inset) = match v.backness {
        Backness::Front => (0, INSET),
        Backness::Central => (500, 0),
        Backness::Back => (1000, -INSET),
    };
    let p = place(height, backness);
    // The open vowels have the least room between front, central and back.
    let column = (place(height, 1000).x - place(height, 0).x - 2 * INSET) / 2;
    let aside = ROUNDING.min((column - APART) / 2);
    Pt {
        x: p.x + inset + if v.rounded { aside } else { -aside },
        y: p.y,
    }
}

/// Whether a point lies on the chart.
const fn inside(p: Pt) -> bool {
    p.y >= 0 && p.y <= HEIGHT && p.x >= SLANT * p.y / HEIGHT - 1 && p.x <= WIDTH
}

/// The square of the least distance from any of `others` to the curve from
/// `p` to `q` that is pulled towards `m` (a quadratic Bézier curve), or 0
/// if the curve leaves the chart.
fn clearance(p: Pt, m: Pt, q: Pt, others: &[Pt]) -> i64 {
    const STEPS: i64 = 24;
    let at = |a: i64, b: i64, c: i64, k: i64| {
        let r = STEPS - k;
        (r * r * a + 2 * r * k * b + k * k * c) / (STEPS * STEPS)
    };
    let curve: Vec<Pt> = (0..=STEPS)
        .map(|k| Pt {
            x: at(p.x, m.x, q.x, k),
            y: at(p.y, m.y, q.y, k),
        })
        .collect();
    if !curve.iter().all(|&c| inside(c)) {
        return 0;
    }
    curve
        .iter()
        .flat_map(|c| {
            others
                .iter()
                .map(|o| (o.x - c.x).pow(2) + (o.y - c.y).pow(2))
        })
        .min()
        .unwrap_or(i64::MAX)
}

/// The curve of an arrow from `p` to `q` that keeps clear of `others`:
/// `None` if a straight one does, else the control points of the gentlest
/// curve that does, or of the one that comes nearest to it.
fn route(p: Pt, q: Pt, others: &[Pt]) -> Option<Line> {
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let length = (dx * dx + dy * dy).isqrt().max(1);
    let pulled = |bend: i64| Pt {
        x: i64::midpoint(p.x, q.x) - dy * bend / length,
        y: i64::midpoint(p.y, q.y) + dx * bend / length,
    };
    let clear = |bend: i64| clearance(p, pulled(bend), q, others).min(CLEARANCE * CLEARANCE);
    let mut best = BENDS[0];
    for bend in BENDS {
        if clear(bend) > clear(best) {
            best = bend;
        }
    }
    // The same curve as a cubic, which is what TikZ draws.
    let m = pulled(best);
    (best != 0).then_some(Line {
        x1: p.x + (m.x - p.x) * 2 / 3,
        y1: p.y + (m.y - p.y) * 2 / 3,
        x2: q.x + (m.x - q.x) * 2 / 3,
        y2: q.y + (m.y - q.y) * 2 / 3,
    })
}

/// The chart of one rule's or law's `moves`, over the language's `vowels`.
/// With `phonetic`, qualities that are not among them are allophones.
fn panel(
    number: usize,
    name: &str,
    vowels: &BTreeSet<Vowel>,
    moves: &BTreeSet<(Vowel, Vowel)>,
    phonetic: bool,
    dashed: bool,
) -> Panel {
    let moving: BTreeSet<Vowel> = moves.iter().flat_map(|&(a, b)| [a, b]).collect();
    let shown: Vec<Vowel> = vowels.union(&moving).copied().collect();
    let index = |v: Vowel| shown.iter().position(|&s| s == v);
    let arrows = moves
        .iter()
        .filter_map(|&(a, b)| {
            let (from, to) = (index(a)?, index(b)?);
            let others: Vec<Pt> = shown
                .iter()
                .filter(|&&v| v != a && v != b)
                .map(|&v| stand(v))
                .collect();
            Some(Arrow {
                from,
                to,
                curve: route(stand(a), stand(b), &others),
            })
        })
        .collect();
    let symbols = shown
        .iter()
        .map(|&v| {
            let p = stand(v);
            Symbol {
                ipa: Segment::Vowel(v).to_string(),
                x: p.x,
                y: p.y,
                active: moving.contains(&v),
                allophone: phonetic && !vowels.contains(&v),
            }
        })
        .collect();
    Panel {
        number,
        name: name.to_owned(),
        symbols,
        arrows,
        dashed,
    }
}

/// A language's vowel qualities.
fn qualities(lang: &Language) -> BTreeSet<Vowel> {
    let vowels = lang.phonology.inventory.vowels.iter();
    vowels.filter_map(|s| s.vowel()).map(quality).collect()
}

/// Whether a rule reaches only some occurrences of the sounds it changes.
fn conditioned(rule: &Rule) -> bool {
    let picky = |s: &FeatureSpec| {
        matches!(
            s,
            FeatureSpec::Stress(_)
                | FeatureSpec::MainStress(_)
                | FeatureSpec::Tone(_)
                | FeatureSpec::Binary(Binary::Long | Binary::Nasal, _)
        )
    };
    !rule.left.is_empty()
        || !rule.right.is_empty()
        || matches!(&rule.target, Target::Pattern(Pattern::Class(c)) if c.0.iter().any(picky))
}

/// The changes of vowel quality a law made, from the words it changed: the
/// quality just before the law and the one just after, so that a vowel
/// moved by two laws takes one step on the chart of each. Words whose
/// length the law changed are not compared.
fn moves(law: &SoundChange) -> BTreeSet<(Vowel, Vowel)> {
    law.affected
        .iter()
        .map(|a| (a.before.segments(), a.after.segments()))
        .filter(|(before, after)| before.len() == after.len())
        .flat_map(|(before, after)| before.into_iter().zip(after))
        .filter_map(|(b, a)| Some((quality(b.vowel()?), quality(a.vowel()?))))
        .filter(|(b, a)| b != a)
        .collect()
}

/// A chart, over the parent's vowels, for each law that moved a vowel.
/// `laws` are the laws with their numbers.
#[must_use]
pub fn shift_panels<'a>(
    parent: &Language,
    laws: impl IntoIterator<Item = (usize, &'a SoundChange)>,
) -> Vec<Panel> {
    let vowels = qualities(parent);
    laws.into_iter()
        .map(|(number, law)| (number, law, moves(law)))
        .filter(|(_, _, moves)| !moves.is_empty())
        .map(|(number, law, moves)| {
            let dashed = law.rules.iter().any(conditioned);
            panel(number, &law.name, &vowels, &moves, false, dashed)
        })
        .collect()
}

/// A chart for each allophonic rule that moves a vowel.
fn allophone_panels(lang: &Language) -> Vec<Panel> {
    let mut by_rule: BTreeMap<usize, BTreeSet<(Vowel, Vowel)>> = BTreeMap::new();
    for a in &lang.phonology.vowel_allophones {
        if let (Some(from), Some(to)) = (a.phoneme.vowel(), a.allophone.vowel()) {
            by_rule.entry(a.rule).or_default().insert((from, to));
        }
    }
    let vowels = qualities(lang);
    by_rule
        .iter()
        .map(|(&number, moves)| {
            let rule = lang.phonology.allophony.get(number.wrapping_sub(1));
            let name = rule.map_or("", |r| r.name.as_str());
            panel(number, name, &vowels, moves, true, false)
        })
        .collect()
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

/// Lays out the vowel charts of a language: its measured vowels, and its
/// vowel allophones.
#[must_use]
pub fn charts(lang: &Language) -> VowelCharts {
    let mut points: Vec<VowelPoint> = Vec::new();
    let mut groups: BTreeMap<(Height, Backness), Vec<Pt>> = BTreeMap::new();
    let mut formants = Vec::new();
    let measured: Vec<_> = lang
        .phonology
        .vowel_space
        .iter()
        .filter_map(|m| Some((m, m.vowel.vowel()?)))
        .collect();
    for (m, v) in &measured {
        let p = place(m.height, m.backness);
        groups.entry((v.height, v.backness)).or_default().push(p);
        formants.push(Formants {
            ipa: m.vowel.to_string(),
            f1: m.f1,
            f2: m.f2,
            f1_spread: m.f1_spread,
            f2_spread: m.f2_spread,
        });
    }
    // A rounding pair shares one dot and one region, at its mean: the chart
    // has no rounding axis, and two dots so close would run together.
    let sites: BTreeMap<(Height, Backness), Pt> = groups
        .into_iter()
        .map(|(key, ps)| {
            let n = i64::try_from(ps.len()).unwrap_or(1).max(1);
            let mean = Pt {
                x: ps.iter().map(|p| p.x).sum::<i64>() / n,
                y: ps.iter().map(|p| p.y).sum::<i64>() / n,
            };
            (key, mean)
        })
        .collect();
    let mut dotted = BTreeSet::new();
    for (m, v) in &measured {
        let key = (v.height, v.backness);
        if let Some(p) = sites.get(&key) {
            points.push(VowelPoint {
                ipa: m.vowel.to_string(),
                x: p.x,
                y: p.y,
                dot: dotted.insert(key),
                anchor: anchor(v.height, v.rounded),
            });
        }
    }
    let sites: Vec<Pt> = sites.into_values().collect();
    VowelCharts {
        points,
        boundaries: boundaries(&sites),
        panels: allophone_panels(lang),
        formants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn vowel(height: Height, backness: Backness, rounded: bool) -> Vowel {
        Vowel {
            height,
            backness,
            rounded,
            nasal: false,
            long: false,
        }
    }

    #[test]
    fn every_vowel_has_a_place_of_its_own() {
        let mut places = Vec::new();
        for h in Height::ALL {
            for b in Backness::ALL {
                for r in [false, true] {
                    places.push(stand(vowel(h, b, r)));
                }
            }
        }
        for (i, a) in places.iter().enumerate() {
            assert!(inside(*a), "{a:?}");
            for b in &places[i + 1..] {
                let apart = (a.x - b.x).pow(2) + (a.y - b.y).pow(2);
                assert!(apart >= 45 * 45, "{a:?} and {b:?} would overlap");
            }
        }
    }

    #[test]
    fn a_fronted_vowel_goes_to_the_rounded_symbol() {
        let i = vowel(Height::Close, Backness::Front, false);
        let y = vowel(Height::Close, Backness::Front, true);
        let u = vowel(Height::Close, Backness::Back, true);
        let p = panel(1, "", &[i, u].into(), &[(u, y)].into(), false, false);
        assert_eq!(p.symbols[p.arrows[0].to].ipa, "y");
        assert_eq!(p.arrows[0].curve, None, "nothing is in the way");
        let of = |ipa: &str| p.symbols.iter().find(|s| s.ipa == ipa).expect("is shown");
        assert!(!of("i").active, "/i/ takes no part");
        assert!(of("i").x < of("y").x && of("y").x < of("u").x);
    }

    #[test]
    fn arrows_go_round_the_symbols_between() {
        let front = |rounded| stand(vowel(Height::Close, Backness::Front, rounded));
        let back = stand(vowel(Height::Close, Backness::Back, true));
        // From /i/ to /u/, /y/ is in the way.
        let (p, q, y) = (front(false), back, front(true));
        assert!(clearance(p, p, q, &[y]) < CLEARANCE * CLEARANCE);
        let c = route(p, q, &[y]).expect("the arrow bends");
        assert!(c.y1 == c.y2 && c.y1 != p.y, "{c:?}");
    }
}
