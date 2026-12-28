//! Glyphs as pen strokes, before any pen has a width.
//!
//! A stroke is a path of lines and quadratic curves in font units (1,000 to
//! the em, y upwards, the baseline at 0). A glyph is written in the record
//! as an SVG path: `M0 700L0 0M0 350Q250 350 250 0`, where a stroke with
//! nothing after its `M` is a dot. The publisher gives the strokes their
//! width, and the viewer draws them as they are.
//!
//! Everything here is integer arithmetic, so a glyph is the same on every
//! platform.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A place in font units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// The point `num/den` of the way to `other`.
    #[must_use]
    pub const fn towards(self, other: Self, num: i32, den: i32) -> Self {
        Self {
            x: self.x + (other.x - self.x) * num / den,
            y: self.y + (other.y - self.y) * num / den,
        }
    }
}

/// One stretch of a stroke, from where the last one ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    Line(Point),
    /// A quadratic curve: its control point and its end.
    Curve(Point, Point),
}

impl Piece {
    #[must_use]
    pub const fn end(self) -> Point {
        match self {
            Self::Line(p) | Self::Curve(_, p) => p,
        }
    }
}

/// One movement of the pen. With no pieces it is a dot.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stroke {
    pub start: Point,
    pub pieces: Vec<Piece>,
}

/// Whether the path turns at `b` on its way from `a` to `c`.
const fn turns(a: Point, b: Point, c: Point) -> bool {
    (b.x - a.x) * (c.y - b.y) != (b.y - a.y) * (c.x - b.x)
}

impl Stroke {
    #[must_use]
    pub const fn dot(at: Point) -> Self {
        Self {
            start: at,
            pieces: Vec::new(),
        }
    }

    /// Straight lines through `corners`, back to the first if `closed`.
    /// Extra points on the lines beside each corner, no further from it than
    /// `reach`, mark where a curve that rounds it off would begin and end.
    #[must_use]
    pub fn through(corners: &[Point], closed: bool, reach: i32) -> Self {
        let Some((&first, rest)) = corners.split_first() else {
            return Self::dot(Point::new(0, 0));
        };
        let span = |a: Point, b: Point| (a.x - b.x).abs().max((a.y - b.y).abs()).max(1);
        // The place on the way from `v` to `to` where a curve at `v` ends.
        let beside = |v: Point, to: Point| {
            let length = span(v, to);
            v.towards(to, reach.min(length / 2), length)
        };
        let mut pieces = Vec::new();
        let mut line = |from: &mut Point, to: Point| {
            if *from != to {
                pieces.push(Piece::Line(to));
                *from = to;
            }
        };
        if closed && corners.len() > 2 {
            let n = corners.len();
            let start = first.towards(corners[1], 1, 2);
            let mut at = start;
            for k in 1..=n {
                let (before, v, after) = (corners[k - 1], corners[k % n], corners[(k + 1) % n]);
                line(&mut at, beside(v, before));
                line(&mut at, v);
                line(&mut at, beside(v, after));
            }
            line(&mut at, start);
            return Self { start, pieces };
        }
        let mut at = first;
        for (k, &v) in rest.iter().enumerate() {
            if let Some(&after) = rest.get(k + 1) {
                line(&mut at, beside(v, corners[k]));
                line(&mut at, v);
                line(&mut at, beside(v, after));
            } else {
                line(&mut at, v);
            }
        }
        Self {
            start: first,
            pieces,
        }
    }

    #[must_use]
    pub fn end(&self) -> Point {
        self.pieces.last().map_or(self.start, |p| p.end())
    }

    /// Whether it returns to where it began.
    #[must_use]
    pub fn closed(&self) -> bool {
        !self.pieces.is_empty() && self.end() == self.start
    }

    /// Every point of the path, control points included.
    pub fn points(&self) -> impl Iterator<Item = Point> + '_ {
        std::iter::once(self.start).chain(self.pieces.iter().flat_map(|p| {
            let (a, b) = match *p {
                Piece::Line(b) => (None, b),
                Piece::Curve(a, b) => (Some(a), b),
            };
            a.into_iter().chain(std::iter::once(b))
        }))
    }

    /// The stroke with every corner rounded off.
    #[must_use]
    pub fn rounded(&self) -> Self {
        let mut pieces: Vec<Piece> = Vec::with_capacity(self.pieces.len());
        let mut at = self.start;
        let mut rest = self.pieces.iter().copied().peekable();
        while let Some(p) = rest.next() {
            let piece = match (p, rest.peek()) {
                (Piece::Line(v), Some(&Piece::Line(q))) if turns(at, v, q) => {
                    rest.next();
                    Piece::Curve(v, q)
                }
                _ => p,
            };
            at = piece.end();
            pieces.push(piece);
        }
        Self {
            start: self.start,
            pieces,
        }
    }

    /// The stroke with every curve made a corner.
    #[must_use]
    pub fn straightened(&self) -> Self {
        let pieces = self.pieces.iter().flat_map(|p| match *p {
            Piece::Line(_) => vec![*p],
            Piece::Curve(v, q) => vec![Piece::Line(v), Piece::Line(q)],
        });
        Self {
            start: self.start,
            pieces: pieces.collect(),
        }
    }

    /// The stroke drawn from its other end.
    #[must_use]
    pub fn reversed(&self) -> Self {
        let mut ends: Vec<Point> = std::iter::once(self.start)
            .chain(self.pieces.iter().map(|p| p.end()))
            .collect();
        ends.reverse();
        let pieces = self.pieces.iter().rev().zip(ends.iter().skip(1));
        Self {
            start: self.end(),
            pieces: pieces
                .map(|(p, &to)| match *p {
                    Piece::Line(_) => Piece::Line(to),
                    Piece::Curve(c, _) => Piece::Curve(c, to),
                })
                .collect(),
        }
    }

    /// The stroke with every point moved by `f`.
    #[must_use]
    pub fn map(&self, f: impl Fn(Point) -> Point) -> Self {
        Self {
            start: f(self.start),
            pieces: self
                .pieces
                .iter()
                .map(|p| match *p {
                    Piece::Line(b) => Piece::Line(f(b)),
                    Piece::Curve(a, b) => Piece::Curve(f(a), f(b)),
                })
                .collect(),
        }
    }

    /// Calls `see` on points along the path, `steps` to each piece.
    pub(super) fn trace(&self, steps: i32, mut see: impl FnMut(Point)) {
        see(self.start);
        let mut at = self.start;
        for p in &self.pieces {
            for k in 1..=steps {
                see(match *p {
                    Piece::Line(b) => at.towards(b, k, steps),
                    Piece::Curve(c, b) => {
                        at.towards(c, k, steps)
                            .towards(c.towards(b, k, steps), k, steps)
                    }
                });
            }
            at = p.end();
        }
    }

    /// Roughly how long it is.
    #[must_use]
    pub fn length(&self) -> i32 {
        let ends = std::iter::once(self.start).chain(self.pieces.iter().map(|p| p.end()));
        let ends: Vec<Point> = ends.collect();
        ends.windows(2)
            .map(|w| (w[0].x - w[1].x).abs() + (w[0].y - w[1].y).abs())
            .sum()
    }
}

/// The shape of a sign: its strokes in the order they are drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Glyph(pub Vec<Stroke>);

/// The least and greatest coordinates of some strokes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub top: i32,
}

impl Glyph {
    /// The extent of its strokes, control points included. `None` for a
    /// glyph without strokes.
    #[must_use]
    pub fn bounds(&self) -> Option<Bounds> {
        let mut points = self.0.iter().flat_map(Stroke::points);
        let p = points.next()?;
        let first = Bounds {
            left: p.x,
            right: p.x,
            bottom: p.y,
            top: p.y,
        };
        Some(points.fold(first, |b, p| Bounds {
            left: b.left.min(p.x),
            right: b.right.max(p.x),
            bottom: b.bottom.min(p.y),
            top: b.top.max(p.y),
        }))
    }

    /// The rightmost of the lowest places its strokes pass through. The
    /// corners that curves round off are not among them.
    #[must_use]
    pub fn foot(&self) -> Option<Point> {
        let ends = |s: &Stroke| -> Vec<Point> {
            let ends = s.pieces.iter().map(|p| p.end());
            std::iter::once(s.start).chain(ends).collect()
        };
        let places = self.0.iter().flat_map(ends);
        places.min_by_key(|p| (p.y, -p.x))
    }

    #[must_use]
    pub fn map(&self, f: impl Fn(Point) -> Point) -> Self {
        Self(self.0.iter().map(|s| s.map(&f)).collect())
    }

    #[must_use]
    pub fn rounded(&self) -> Self {
        Self(self.0.iter().map(Stroke::rounded).collect())
    }

    #[must_use]
    pub fn straightened(&self) -> Self {
        Self(self.0.iter().map(Stroke::straightened).collect())
    }

    /// The cells its strokes pass through.
    #[must_use]
    pub fn raster(&self) -> Raster {
        let mut cells = [0; Raster::ROWS];
        let left = self.bounds().map_or(0, |b| b.left);
        for s in &self.0 {
            s.trace(Raster::STEPS, |p| Raster::mark(&mut cells, p.x - left, p.y));
        }
        Raster::of(cells)
    }
}

impl Glyph {
    /// The raster of a mark, which is too small for that of a letter: three
    /// times as large, and lifted onto the line if it hangs below.
    #[must_use]
    pub fn mark_raster(&self) -> Raster {
        const SCALE: i32 = 3;
        let hangs = self.bounds().is_some_and(|b| b.bottom < 0);
        let lift = if hangs { MARK_HEIGHT } else { 0 };
        let large = self.map(|p| Point::new(p.x * SCALE, (p.y + lift) * SCALE));
        large.raster()
    }
}

/// The height of the grid of a mark.
pub const MARK_HEIGHT: i32 = 120;

/// A coarse picture of a glyph, moved to the left edge, for telling whether
/// two look alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Raster {
    cells: [u32; Self::ROWS],
    /// The cells marked or next to one that is. Kept, since each raster is
    /// compared with many.
    near: [u32; Self::ROWS],
}

impl Raster {
    const ROWS: usize = 26;
    /// The side of a cell, in font units.
    const CELL: i32 = 50;
    /// The bottom of the lowest row.
    const FLOOR: i32 = -300;
    /// How finely strokes are followed, so that no cell is skipped.
    const STEPS: i32 = 24;

    fn mark(cells: &mut [u32; Self::ROWS], x: i32, y: i32) {
        let column = (x / Self::CELL).clamp(0, 31);
        let row = ((y - Self::FLOOR) / Self::CELL).max(0);
        let row = usize::try_from(row).unwrap_or(0).min(Self::ROWS - 1);
        cells[row] |= 1 << column;
    }

    fn of(cells: [u32; Self::ROWS]) -> Self {
        let wide = cells.map(|r| r | r << 1 | r >> 1);
        let mut near = wide;
        for (k, r) in near.iter_mut().enumerate() {
            if k > 0 {
                *r |= wide[k - 1];
            }
            *r |= wide.get(k + 1).copied().unwrap_or(0);
        }
        Self { cells, near }
    }

    /// How many cells of either picture are not matched by a cell of the
    /// other in the same place or next to it.
    #[must_use]
    pub fn distance(&self, other: &Self) -> u32 {
        (0..Self::ROWS)
            .map(|k| {
                (self.cells[k] & !other.near[k]).count_ones()
                    + (other.cells[k] & !self.near[k]).count_ones()
            })
            .sum()
    }
}

impl std::fmt::Display for Glyph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for s in &self.0 {
            write!(f, "M{} {}", s.start.x, s.start.y)?;
            for p in &s.pieces {
                match p {
                    Piece::Line(b) => write!(f, "L{} {}", b.x, b.y)?,
                    Piece::Curve(a, b) => write!(f, "Q{} {} {} {}", a.x, a.y, b.x, b.y)?,
                }
            }
        }
        Ok(())
    }
}

/// A string that is not a glyph.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("bad glyph path {0:?}")]
pub struct GlyphError(String);

impl std::str::FromStr for Glyph {
    type Err = GlyphError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bad = || GlyphError(s.to_owned());
        let mut strokes: Vec<Stroke> = Vec::new();
        let mut rest = s;
        while let Some(command) = rest.chars().next() {
            let body = rest.get(1..).ok_or_else(bad)?;
            let end = body.find(['M', 'L', 'Q']).unwrap_or(body.len());
            let numbers: Vec<i32> = body[..end]
                .split_whitespace()
                .map(|n| n.parse().map_err(|_| bad()))
                .collect::<Result<_, _>>()?;
            match (command, numbers.as_slice(), strokes.last_mut()) {
                ('M', &[x, y], _) => strokes.push(Stroke::dot(Point::new(x, y))),
                ('L', &[x, y], Some(s)) => s.pieces.push(Piece::Line(Point::new(x, y))),
                ('Q', &[a, b, x, y], Some(s)) => s
                    .pieces
                    .push(Piece::Curve(Point::new(a, b), Point::new(x, y))),
                _ => return Err(bad()),
            }
            rest = &body[end..];
        }
        Ok(Self(strokes))
    }
}

impl Serialize for Glyph {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Glyph {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Glyph {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Glyph".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "The strokes of a glyph as an SVG path (commands M, L and Q), in font units with y upwards. An M with nothing after it is a dot."
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn point() -> impl Strategy<Value = Point> {
        (-300..1000i32, -300..1000i32).prop_map(|(x, y)| Point::new(x, y))
    }

    fn glyph() -> impl Strategy<Value = Glyph> {
        let stroke = (proptest::collection::vec(point(), 1..6), any::<bool>())
            .prop_map(|(corners, closed)| Stroke::through(&corners, closed, 200));
        proptest::collection::vec(stroke, 0..4).prop_map(Glyph)
    }

    proptest! {
        #[test]
        fn glyphs_round_trip(g in glyph(), round in any::<bool>()) {
            let g = if round { g.rounded() } else { g };
            prop_assert_eq!(g.to_string().parse::<Glyph>(), Ok(g));
        }

        /// Rounding corners off only replaces them, so making the curves
        /// corners again gives back the strokes there were.
        #[test]
        fn straightening_undoes_rounding(g in glyph()) {
            prop_assert_eq!(g.rounded().straightened(), g);
        }

        #[test]
        fn reversing_twice_changes_nothing(g in glyph()) {
            for s in g.rounded().0 {
                prop_assert_eq!(s.reversed().reversed(), s);
            }
        }

        #[test]
        fn distance_is_a_symmetric_unlikeness(a in glyph(), b in glyph()) {
            let (ra, rb) = (a.raster(), b.raster());
            prop_assert_eq!(ra.distance(&rb), rb.distance(&ra));
            prop_assert_eq!(ra.distance(&ra), 0);
        }
    }

    #[test]
    fn bad_paths_are_rejected() {
        for s in ["L0 0", "M0", "M0 0Q1 1", "x", "M0 0 0", "é"] {
            assert!(s.parse::<Glyph>().is_err(), "{s}");
        }
    }

    #[test]
    fn a_ring_closes() {
        let p = |x, y| Point::new(x, y);
        let ring = Stroke::through(&[p(0, 0), p(400, 0), p(400, 400), p(0, 400)], true, 200);
        assert!(ring.closed() && ring.rounded().closed());
        assert!(
            ring.rounded()
                .pieces
                .iter()
                .all(|p| matches!(p, Piece::Curve(..)))
        );
    }
}
