//! The stroke grammar: how a hand builds the signs of a script.
//!
//! A sign is a frame, a main stroke through a few places of a grid, with up
//! to three smaller strokes added where the frame passes. All the signs of
//! a script are drawn by one hand, which decides how they are proportioned,
//! which frames it favours, and whether it rounds corners off, so that they
//! look like one script. A sign too like one already drawn is drawn again.

use super::catalogue::{Frame, GridPath, HandData, WritingData};
use super::script::Hand;
use super::stroke::{Bounds, Glyph, MARK_HEIGHT, Point, Raster, Stroke};
use crate::rng::Stream;

/// The height of a letter, and of a row of its grid.
pub const LETTER_HEIGHT: i32 = 700;
const ROW: i32 = LETTER_HEIGHT / 4;
/// The columns and rows of the grid of a mark.
const MARK_COLUMN: i32 = 75;
const MARK_ROW: i32 = MARK_HEIGHT / 2;
/// How often to try for a sign unlike all others before taking the most
/// unlike of those tried.
const ATTEMPTS: u32 = 240;

/// A way to make a new letter of an old one with a small addition, as G was
/// made from C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Addition {
    Tick,
    Dot,
    Underline,
    Bar,
    TwoDots,
    Tail,
}

impl Addition {
    pub const ALL: [Self; 6] = [
        Self::Tick,
        Self::Dot,
        Self::Underline,
        Self::Bar,
        Self::TwoDots,
        Self::Tail,
    ];

    /// The glyph with the addition, far enough from it for a pen
    /// `thickness` wide.
    #[must_use]
    pub fn apply(self, glyph: &Glyph, thickness: i32) -> Glyph {
        let b = glyph.bounds().unwrap_or(Bounds {
            left: 0,
            right: 0,
            bottom: 0,
            top: LETTER_HEIGHT,
        });
        let p = Point::new;
        let line = |a, b| Stroke::through(&[a, b], false, 0);
        let middle = i32::midpoint(b.bottom, b.top);
        // Dots are heavier than lines.
        let (beside, dot) = (b.right + thickness + 60, b.right + thickness * 6 / 5 + 60);
        let under = b.bottom - (thickness + 60).max(130);
        let out = 70.max(thickness / 2 + 60);
        let foot = glyph.foot().unwrap_or(p(b.right, b.bottom));
        let extra = match self {
            Self::Tick => vec![line(p(beside, b.top - 170), p(beside + 80, b.top))],
            Self::Dot => vec![Stroke::dot(p(dot, middle))],
            Self::Underline => vec![line(p(b.left, under), p(b.right.max(b.left + 200), under))],
            Self::Bar => vec![line(p(b.left - out, middle), p(b.right + out, middle))],
            Self::TwoDots => vec![
                Stroke::dot(p(dot, middle + 110)),
                Stroke::dot(p(dot, middle - 110)),
            ],
            Self::Tail => vec![line(foot, p(foot.x + 100, foot.y - 170))],
        };
        Glyph(glyph.0.iter().cloned().chain(extra).collect())
    }
}

/// Fits a glyph into a box, centring it where it has no extent to stretch.
fn fit(glyph: &Glyph, to: Bounds) -> Vec<Stroke> {
    let Some(from) = glyph.bounds() else {
        return Vec::new();
    };
    let axis = |v: i32, (lo, hi): (i32, i32), (a, b): (i32, i32)| {
        if hi - lo < 40 {
            i32::midpoint(a, b) + v - lo
        } else {
            a + (v - lo) * (b - a) / (hi - lo)
        }
    };
    glyph
        .map(|p| Point {
            x: axis(p.x, (from.left, from.right), (to.left, to.right)),
            y: axis(p.y, (from.bottom, from.top), (to.bottom, to.top)),
        })
        .0
}

/// A sign being drawn.
struct Sketch {
    strokes: Vec<Stroke>,
    /// The places of the grid its strokes pass through.
    places: Vec<(u8, u8)>,
    /// Where its strokes end.
    ends: Vec<(u8, u8)>,
}

/// Draws signs in one hand.
pub struct Artist<'a> {
    data: &'a WritingData,
    style: &'a HandData,
    hand: &'a Hand,
}

impl<'a> Artist<'a> {
    #[must_use]
    pub fn new(data: &'a WritingData, hand: &'a Hand) -> Self {
        let style = data.hands.iter().find(|h| h.name == hand.name);
        Self {
            data,
            // The data has at least one hand; a record's names come from it.
            style: style.unwrap_or(&data.hands[0]),
            hand,
        }
    }

    fn width(&self) -> i32 {
        i32::from(self.hand.width)
    }

    fn pen(&self) -> i32 {
        i32::from(self.hand.thickness)
    }

    /// From the middle of one stroke to that of the next, with white between
    /// them that can be seen.
    fn apart(&self) -> i32 {
        self.pen() + self.data.shapes.legible.opening(self.pen())
    }

    /// Whether a glyph is clear in this hand.
    #[must_use]
    pub fn clear(&self, glyph: &Glyph) -> bool {
        self.data.shapes.legible.clear(glyph, self.pen())
    }

    fn at(&self, (column, row): (u8, u8)) -> Point {
        Point::new(i32::from(column) * self.width() / 2, i32::from(row) * ROW)
    }

    fn stroke(&self, corners: &[Point], closed: bool) -> Stroke {
        let s = Stroke::through(corners, closed, LETTER_HEIGHT);
        if self.hand.round { s.rounded() } else { s }
    }

    /// Adds a stroke through places of the grid to a sketch.
    fn add(&self, sketch: &mut Sketch, corners: &[(u8, u8)], closed: bool) {
        let points: Vec<Point> = corners.iter().map(|&c| self.at(c)).collect();
        sketch.strokes.push(self.stroke(&points, closed));
        let mut note = |p: (u8, u8)| {
            if !sketch.places.contains(&p) {
                sketch.places.push(p);
            }
        };
        let after = corners.iter().skip(1).chain(closed.then(|| &corners[0]));
        for (k, (&a, &b)) in corners.iter().zip(after).enumerate() {
            // A curve leaves out the corners it rounds off.
            let bent = self.hand.round && (closed || corners.len() > 2);
            for step in 0..=4u8 {
                let between = |a: u8, b: u8| {
                    let v = i16::from(a) * 4 + (i16::from(b) - i16::from(a)) * i16::from(step);
                    (v % 4 == 0).then(|| u8::try_from(v / 4).unwrap_or(0))
                };
                let end = (step == 0 && k == 0) || (step == 4 && k + 2 == corners.len());
                if (!bent || step == 2 || (end && !closed))
                    && let (Some(c), Some(r)) = (between(a.0, b.0), between(a.1, b.1))
                {
                    note((c, r));
                }
            }
        }
        if !closed && let (Some(&a), Some(&b)) = (corners.first(), corners.last()) {
            sketch.ends.extend([a, b]);
        }
        if corners.len() == 1 {
            sketch.places.extend(corners);
        }
    }

    fn frame(&self, rng: &mut Stream) -> Sketch {
        let weight = |f: &Frame| if self.hand.round { f.round } else { f.angular };
        let mut sketch = Sketch {
            strokes: Vec::new(),
            places: Vec::new(),
            ends: Vec::new(),
        };
        if let Some(f) = rng.choose_weighted(&self.data.frames, weight) {
            for (corners, closed) in &f.path.0 {
                self.add(&mut sketch, corners, *closed);
            }
        }
        sketch
    }

    /// Adds one stroke of a random kind. `None` if that kind has no place on
    /// this sketch.
    fn attach(&self, sketch: &mut Sketch, rng: &mut Stream) -> Option<()> {
        let a = &self.data.attachments;
        let weights = [
            a.branch, a.elbow, a.bowl, a.bar, a.strap, a.hook, a.ring, a.dot,
        ];
        let kind = rng.weighted_index(&weights)?;
        let grid = (0..3u8).flat_map(|c| (0..5u8).map(move |r| (c, r)));
        let free: Vec<(u8, u8)> = grid.filter(|p| !sketch.places.contains(p)).collect();
        let near = |a: (u8, u8), b: (u8, u8)| a.1.abs_diff(b.1) <= 2;
        let side = if rng.index(2) == 0 { -1 } else { 1 };
        match kind {
            0 | 1 => {
                let from = *rng.choose(&sketch.places)?;
                let to: Vec<_> = free.into_iter().filter(|&p| near(from, p)).collect();
                let to = *rng.choose(&to)?;
                if kind == 0 {
                    self.add(sketch, &[from, to], false);
                } else {
                    let corner = if rng.index(2) == 0 {
                        (to.0, from.1)
                    } else {
                        (from.0, to.1)
                    };
                    if corner == from || corner == to {
                        return None;
                    }
                    self.add(sketch, &[from, corner, to], false);
                }
            }
            2 => {
                let (c, r) = *rng.choose(&sketch.places)?;
                let others = sketch.places.iter().copied();
                let others: Vec<_> = others
                    .filter(|p| p.0 == c && (2..=3).contains(&p.1.abs_diff(r)))
                    .collect();
                let other = *rng.choose(&others)?;
                let columns: Vec<u8> = (0..3).filter(|&x| x != c).collect();
                let out = *rng.choose(&columns)?;
                self.add(sketch, &[(c, r), (out, r), (out, other.1), other], false);
            }
            3 => {
                let p = self.at(*rng.choose(&sketch.places)?);
                let half = (self.width() / 4).max(self.pen() / 2 + 60);
                let ends = [Point::new(p.x - half, p.y), Point::new(p.x + half, p.y)];
                sketch.strokes.push(self.stroke(&ends, false));
            }
            4 => {
                let from = *rng.choose(&sketch.places)?;
                let across = |p: &(u8, u8)| p.0 != from.0 && near(from, *p);
                let to = sketch.places.iter().copied().filter(across);
                let to = *rng.choose(&to.collect::<Vec<_>>())?;
                self.add(sketch, &[from, to], false);
            }
            5 => {
                let end = *rng.choose(&sketch.ends)?;
                let p = self.at(end);
                let up = if end.1 >= 2 { -1 } else { 1 };
                // Wide enough that it does not close up.
                let out = p.x + side * (self.width() / 4).max(self.apart());
                let tip = p.y + up * (ROW * 2 / 3).max(self.apart());
                let hook = [p, Point::new(out, p.y), Point::new(out, tip)];
                sketch.strokes.push(self.stroke(&hook, false));
            }
            6 => {
                // Beside the end of the stroke and within the line, and large
                // enough to see into.
                let end = *rng.choose(&sketch.ends)?;
                let p = self.at(end);
                let up = if end.1 >= 2 { -1 } else { 1 };
                let opening = self.data.shapes.legible.opening(self.pen());
                let r = 90.max(self.pen() / 2 + opening * 3 / 4);
                let c = Point::new(p.x + side * r, p.y + up * r);
                let ring = [
                    Point::new(c.x - r, c.y - r),
                    Point::new(c.x + r, c.y - r),
                    Point::new(c.x + r, c.y + r),
                    Point::new(c.x - r, c.y + r),
                ];
                sketch.strokes.push(self.stroke(&ring, true));
            }
            _ => {
                let apart = |p: &(u8, u8)| {
                    let mut near = sketch.places.iter();
                    near.all(|q| p.0.abs_diff(q.0).max(p.1.abs_diff(q.1)) >= 1)
                };
                let open: Vec<_> = free.into_iter().filter(apart).collect();
                let p = self.at(*rng.choose(&open)?);
                sketch.strokes.push(Stroke::dot(p));
            }
        }
        Some(())
    }

    /// One try at a sign. `None` if a stroke came to lie on the others, or if
    /// there is too much of it.
    fn sketch(&self, extra: usize, rng: &mut Stream) -> Option<Glyph> {
        let mut sketch = self.frame(rng);
        let n = rng.weighted_index(&self.style.attachments).unwrap_or(1) + extra;
        for _ in 0..n {
            let before = Glyph(sketch.strokes.clone()).raster();
            self.attach(&mut sketch, rng)?;
            let added = Glyph(sketch.strokes.last().cloned().into_iter().collect());
            // Compared where it stands, not moved to the left edge.
            let whole = Glyph(sketch.strokes.clone()).raster();
            if added.0.is_empty() || whole.distance(&before) < 2 {
                return None;
            }
        }
        let length: i32 = sketch.strokes.iter().map(Stroke::length).sum();
        (n == 0 || length <= self.data.shapes.longest).then_some(Glyph(sketch.strokes))
    }

    /// Draws until a sign is unlike every one in `taken` and clear. Failing
    /// that, takes one that is only unlike them, or else the most unlike of
    /// those it drew.
    fn unlike(
        taken: &[Raster],
        least: u32,
        picture: impl Fn(&Glyph) -> Raster,
        clear: impl Fn(&Glyph) -> bool,
        mut draw: impl FnMut(u32) -> Option<Glyph>,
    ) -> Glyph {
        let mut best: Option<(u32, Glyph)> = None;
        let mut unclear: Option<Glyph> = None;
        for attempt in 0..ATTEMPTS {
            let Some(glyph) = draw(attempt) else {
                continue;
            };
            let raster = picture(&glyph);
            // Once it is too like one sign, and no more unlike than the best
            // so far, the rest of the signs cannot save it.
            let hopeless = |a: u32| a < least && best.as_ref().is_some_and(|(b, _)| a <= *b);
            let apart = taken.iter().try_fold(u32::MAX, |apart, t| {
                let apart = apart.min(t.distance(&raster));
                (!hopeless(apart)).then_some(apart)
            });
            let Some(apart) = apart else {
                continue;
            };
            if apart >= least {
                if clear(&glyph) {
                    return glyph;
                }
                unclear.get_or_insert(glyph);
                continue;
            }
            if best.as_ref().is_none_or(|(b, _)| apart > *b) {
                best = Some((apart, glyph));
            }
        }
        unclear.or(best.map(|(_, g)| g)).unwrap_or_default()
    }

    /// A new sign, unlike those in `taken`.
    #[must_use]
    pub fn sign(&self, taken: &[Raster], rng: &mut Stream) -> Glyph {
        Self::unlike(
            taken,
            self.data.shapes.min_distance,
            Glyph::raster,
            |g| self.clear(g),
            |attempt| {
                // When simple signs are used up, add strokes.
                let extra = usize::try_from(attempt / 80).unwrap_or(0);
                self.sketch(extra, rng)
            },
        )
    }

    /// A simple sign, to be one element of a sign for a word. It is clear at
    /// the size it has there.
    #[must_use]
    pub fn element(&self, taken: &[Raster], rng: &mut Stream) -> Glyph {
        Self::unlike(
            taken,
            self.data.shapes.min_distance,
            Glyph::raster,
            |g| {
                let fits = |to| self.clear(&Glyph(fit(g, to)));
                self.boxes(false).into_iter().all(fits) && self.boxes(true).into_iter().all(fits)
            },
            |attempt| {
                let sketch = self.frame(rng);
                if attempt < 60 {
                    Some(Glyph(sketch.strokes))
                } else {
                    self.sketch(0, rng)
                }
            },
        )
    }

    /// The places of two elements in one sign.
    fn boxes(&self, stacked: bool) -> [Bounds; 2] {
        let w = self.width() * 3 / 2;
        let whole = Bounds {
            left: 0,
            right: w,
            bottom: 0,
            top: LETTER_HEIGHT,
        };
        if stacked {
            [
                Bounds {
                    bottom: LETTER_HEIGHT * 3 / 5,
                    ..whole
                },
                Bounds {
                    top: LETTER_HEIGHT * 2 / 5,
                    ..whole
                },
            ]
        } else {
            [
                Bounds {
                    right: w * 9 / 25,
                    ..whole
                },
                Bounds {
                    left: w * 14 / 25,
                    ..whole
                },
            ]
        }
    }

    /// Sets two elements side by side, or one above the other.
    #[must_use]
    pub fn compose(&self, stacked: bool, first: &Glyph, second: &Glyph) -> Glyph {
        let [a, b] = self.boxes(stacked);
        let mut strokes = fit(first, a);
        strokes.extend(fit(second, b));
        Glyph(strokes)
    }

    /// How unlike each other two simple signs must be.
    #[must_use]
    pub const fn least(&self) -> u32 {
        self.data.shapes.min_mark_distance
    }

    /// Strokes to count by: one for each unit, standing or lying, and a bar
    /// below them for each five.
    #[must_use]
    pub fn tally(&self, ones: u32, fives: u32, lying: bool) -> Glyph {
        // Between one stroke and the next.
        let gap = self.apart().max(150);
        let count = |n: u32| 0..i32::try_from(n).unwrap_or(0);
        let foot = if fives > 0 { LETTER_HEIGHT - 250 } else { 0 };
        let one = |k: i32| {
            if lying {
                let y = LETTER_HEIGHT / 2 + k * gap;
                [Point::new(0, y), Point::new(self.width(), y)]
            } else {
                let x = k * gap;
                [Point::new(x, LETTER_HEIGHT), Point::new(x, foot)]
            }
        };
        let five = |k: i32| {
            // The topmost keeps its distance from the strokes above.
            let sunk = 0.min(foot - gap * i32::try_from(fives).unwrap_or(0));
            let y = k * gap + sunk;
            [Point::new(0, y), Point::new(3 * gap, y)]
        };
        let lines = count(ones).map(one).chain(count(fives).map(five));
        Glyph(lines.map(|l| Stroke::through(&l, false, 0)).collect())
    }

    /// A sign that divides text, such as a dot or a bar. These are the same
    /// in every hand but for their corners.
    #[must_use]
    pub fn point(&self, taken: &[Raster], rng: &mut Stream) -> Glyph {
        let least = self.data.shapes.min_mark_distance;
        let column = self.apart().max(90);
        let clear = |g: &Glyph| self.clear(g);
        Self::unlike(taken, least, Glyph::raster, clear, |_| {
            let shape = rng.choose(&self.data.points)?;
            let strokes = shape.path.0.iter().map(|(places, closed)| {
                let at = |&(c, r): &(u8, u8)| Point::new(i32::from(c) * column, i32::from(r) * ROW);
                let points: Vec<Point> = places.iter().map(at).collect();
                self.stroke(&points, *closed)
            });
            Some(Glyph(strokes.collect()))
        })
    }

    /// A mark to set above or below letters, unlike those in `taken`.
    #[must_use]
    pub fn mark(&self, above: bool, taken: &[Raster], rng: &mut Stream) -> Glyph {
        // Two strokes at its sides stay apart.
        let column = MARK_COLUMN.max(self.apart() / 2);
        let draw = |path: &GridPath| {
            let strokes = path.0.iter().map(|(places, closed)| {
                let points: Vec<Point> = places
                    .iter()
                    .map(|&(c, r)| {
                        let floor = if above { 0 } else { -MARK_HEIGHT };
                        Point::new((i32::from(c) - 1) * column, floor + i32::from(r) * MARK_ROW)
                    })
                    .collect();
                self.stroke(&points, *closed)
            });
            Glyph(strokes.collect())
        };
        let least = self.data.shapes.min_mark_distance;
        let clear = |g: &Glyph| self.data.shapes.legible.clear_mark(g, self.pen());
        Self::unlike(taken, least, Glyph::mark_raster, clear, |_| {
            rng.choose(&self.data.marks).map(|m| draw(&m.path))
        })
    }
}
