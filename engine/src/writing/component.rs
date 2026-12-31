//! Components: small, clearly different combinations of pen movements.
//!
//! A component is a list of movements between places on a 12 by 12 grid,
//! whatever hand will draw it. It is put together from motifs, such as a
//! box, a roof or a stem with bars, so that strokes meet where strokes of
//! real scripts do. Two are compared by their movements, not by pictures.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::Altered;
use super::shape::Shape;
use crate::rng::{Probability, Stream};

/// Across and up, in twelfths of the component.
pub type Place = (i32, i32);

/// The kinds of pen movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Across,
    Down,
    /// Down, with a flick at the foot.
    Hook,
    /// Down to the left, and down to the right.
    FallLeft,
    FallRight,
    /// The left and the right side of a round shape.
    BowLeft,
    BowRight,
    Ring,
    Dot,
    /// Across, then down without lifting the pen; and down, then across.
    Turn,
    Corner,
    /// One of the shapes that are more than a line.
    Shape(Shape),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Move {
    pub kind: Kind,
    /// Where it starts and where it ends. For a bow and a ring, opposite
    /// corners of the space it takes up.
    pub a: Place,
    pub b: Place,
}

/// The shapes that components are put together from.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Motif {
    /// One movement by itself.
    Line,
    Box,
    Cross,
    Bars,
    Roof,
    Comb,
    Gate,
    Ring,
    Rows,
    Saltire,
    Bows,
    Tree,
    Flag,
    Bend,
    /// A circle with something in it.
    Disc,
    /// A circle on a stem, or hung from one.
    Pin,
    Spiral,
    Crook,
    /// Two loops, joined.
    Chain,
    Eye,
    Waves,
    /// A cup, with something in it or through it.
    Cup,
    /// An arch, or one in another.
    Arch,
    /// A line that crosses itself.
    Loop,
    Drop,
    /// A circle with rays.
    Sun,
    Snake,
    Triangle,
    Zigzag,
}

impl Motif {
    pub const ALL: [Self; 29] = [
        Self::Line,
        Self::Box,
        Self::Cross,
        Self::Bars,
        Self::Roof,
        Self::Comb,
        Self::Gate,
        Self::Ring,
        Self::Rows,
        Self::Saltire,
        Self::Bows,
        Self::Tree,
        Self::Flag,
        Self::Bend,
        Self::Disc,
        Self::Pin,
        Self::Spiral,
        Self::Crook,
        Self::Chain,
        Self::Eye,
        Self::Waves,
        Self::Cup,
        Self::Arch,
        Self::Loop,
        Self::Drop,
        Self::Sun,
        Self::Snake,
        Self::Triangle,
        Self::Zigzag,
    ];

    /// Whether it has loops, curls or points, which are rare in scripts
    /// written in square blocks.
    #[must_use]
    pub const fn is_odd(self) -> bool {
        matches!(
            self,
            Self::Disc
                | Self::Pin
                | Self::Spiral
                | Self::Crook
                | Self::Chain
                | Self::Eye
                | Self::Waves
                | Self::Cup
                | Self::Arch
                | Self::Loop
                | Self::Drop
                | Self::Sun
                | Self::Snake
                | Self::Triangle
                | Self::Zigzag
        )
    }
}

/// How fond a script is of each motif.
pub type Motifs = BTreeMap<Motif, u32>;

/// A part of the grid.
#[derive(Clone, Copy)]
struct Area {
    left: i32,
    bottom: i32,
    right: i32,
    top: i32,
}

struct Pen<'a> {
    area: Area,
    rng: &'a mut Stream,
    out: Vec<Move>,
}

impl Pen<'_> {
    /// Draws between places given in twelfths of the area.
    fn draw(&mut self, kind: Kind, a: Place, b: Place) {
        let Area {
            left,
            bottom,
            right,
            top,
        } = self.area;
        let at = |(x, y): Place| {
            (
                left + (x * (right - left) + 6) / 12,
                bottom + (y * (top - bottom) + 6) / 12,
            )
        };
        let mark = Move {
            kind,
            a: at(a),
            b: at(b),
        };
        self.out.push(mark);
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.rng.below(n) == 0
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.rng.index(from.len())]
    }

    fn stem(&mut self) -> Kind {
        self.pick(&[Kind::Down, Kind::Down, Kind::Hook])
    }

    /// Something inside a closed or half-closed shape.
    fn inside(&mut self) {
        match self.rng.below(7) {
            0 | 1 => self.draw(Kind::Across, (0, 6), (12, 6)),
            2 => {
                self.draw(Kind::Across, (0, 8), (12, 8));
                self.draw(Kind::Across, (0, 4), (12, 4));
            }
            3 => {
                self.draw(Kind::Across, (0, 6), (12, 6));
                self.draw(Kind::Down, (6, 12), (6, 0));
            }
            4 => self.draw(Kind::Dot, (6, 6), (6, 6)),
            _ => {}
        }
    }

    fn motif(&mut self, m: Motif) {
        use Kind::{
            Across, BowLeft, BowRight, Corner, Dot, Down, FallLeft, FallRight, Hook, Ring, Turn,
        };
        match m {
            Motif::Line => self.line(),
            Motif::Box => {
                self.draw(Down, (0, 12), (0, 0));
                self.draw(Turn, (0, 12), (12, 0));
                self.inside();
                self.draw(Across, (0, 0), (12, 0));
            }
            Motif::Cross => {
                let y = self.pick(&[8, 6, 9]);
                let x = self.pick(&[6, 6, 6, 4, 8]);
                let stem = self.stem();
                self.draw(Across, (0, y), (12, y));
                self.draw(stem, (x, 12), (x, 0));
                if self.one_in(3) {
                    self.draw(Dot, (x + 4, y - 4), (x + 4, y - 4));
                }
            }
            Motif::Bars => {
                let levels: &[i32] = match self.rng.below(4) {
                    0 => &[12, 6, 0],
                    1 => &[9, 4],
                    2 => &[12, 0],
                    _ => &[10, 5, 0],
                };
                for &y in levels {
                    let inset = self.pick(&[0, 0, 2, 3]);
                    self.draw(Across, (inset, y), (12 - inset, y));
                }
                let (top, foot) = (levels[0], levels[levels.len() - 1]);
                let head = if self.one_in(2) { 12 } else { top };
                let foot = if self.one_in(2) { 0 } else { foot };
                let stem = self.stem();
                let x = self.pick(&[6, 6, 6, 3, 9]);
                self.draw(stem, (x, head), (x, foot));
            }
            Motif::Roof => {
                let split = self.pick(&[0, 0, 2]);
                self.draw(FallLeft, (6 - split, 12), (0, 0));
                self.draw(FallRight, (6 + split, 12), (12, 0));
                match self.rng.below(5) {
                    0 => self.draw(Across, (3, 5), (9, 5)),
                    1 => self.draw(Down, (6, 7), (6, 0)),
                    2 => self.draw(Dot, (6, 3), (6, 3)),
                    3 => {
                        self.draw(Across, (3, 6), (9, 6));
                        self.draw(Down, (6, 6), (6, 0));
                    }
                    _ => {}
                }
            }
            Motif::Comb => {
                let teeth = self.pick(&[2, 2, 3]);
                let levels: &[i32] = match (teeth, self.rng.below(2)) {
                    (2, 0) => &[12, 6],
                    (2, _) => &[6, 0],
                    _ => &[12, 6, 0],
                };
                let short = self.pick(&[12, 9]);
                match self.rng.below(4) {
                    0 | 1 => {
                        self.draw(Down, (0, 12), (0, 0));
                        for (k, &y) in levels.iter().enumerate() {
                            let to = if k == 1 { short } else { 12 };
                            self.draw(Across, (0, y), (to, y));
                        }
                    }
                    2 => {
                        for (k, &y) in levels.iter().enumerate() {
                            let from = if k == 1 { 12 - short } else { 0 };
                            self.draw(Across, (from, y), (12, y));
                        }
                        self.draw(Down, (12, 12), (12, 0));
                    }
                    _ => {
                        self.draw(Down, (6, 12), (6, 0));
                        self.draw(Corner, (0, 8), (12, 0));
                        self.draw(Down, (12, 8), (12, 0));
                    }
                }
            }
            Motif::Gate => {
                let foot = self.stem();
                let left = self.pick(&[Down, FallLeft]);
                let from = if left == FallLeft { 2 } else { 0 };
                self.draw(left, (from, 12), (0, 0));
                self.draw(Across, (from, 12), (12, 12));
                self.draw(foot, (12, 12), (12, 0));
                match self.rng.below(5) {
                    0 => self.draw(Down, (6, 12), (6, 0)),
                    1 => self.draw(Dot, (6, 5), (6, 5)),
                    2 => self.draw(Across, (0, 6), (12, 6)),
                    3 => {
                        self.draw(Across, (3, 6), (9, 6));
                        self.draw(Down, (6, 6), (6, 0));
                    }
                    _ => {}
                }
            }
            Motif::Ring => match self.rng.below(4) {
                0 => {
                    self.draw(Ring, (0, 12), (12, 0));
                    self.inside();
                }
                1 => {
                    self.draw(Ring, (1, 12), (11, 5));
                    self.draw(Hook, (6, 5), (6, 0));
                }
                2 => {
                    self.draw(Down, (6, 12), (6, 7));
                    self.draw(Ring, (1, 7), (11, 0));
                }
                _ => {
                    self.draw(Ring, (0, 12), (8, 4));
                    self.draw(FallRight, (7, 5), (12, 0));
                }
            },
            Motif::Rows => match self.rng.below(5) {
                0 => {
                    for x in [2, 6, 10] {
                        self.draw(Dot, (x, 6), (x, 6));
                    }
                    self.draw(Across, (0, 1), (12, 1));
                }
                1 => {
                    for y in [12, 8, 4] {
                        self.draw(FallLeft, (11, y), (2, y - 4));
                    }
                }
                2 => {
                    self.draw(FallLeft, (3, 12), (0, 0));
                    self.draw(Down, (7, 11), (7, 1));
                    self.draw(Down, (12, 12), (12, 0));
                }
                3 => {
                    self.draw(Dot, (3, 11), (3, 11));
                    self.draw(Dot, (2, 7), (2, 7));
                    self.draw(FallLeft, (11, 9), (2, 0));
                }
                _ => {
                    self.draw(Across, (1, 12), (11, 12));
                    self.draw(Across, (2, 6), (10, 6));
                    self.draw(Across, (0, 0), (12, 0));
                }
            },
            Motif::Saltire => {
                self.draw(FallLeft, (11, 12), (0, 0));
                self.draw(FallRight, (1, 12), (12, 0));
                match self.rng.below(4) {
                    0 => self.draw(Across, (1, 12), (11, 12)),
                    1 => self.draw(Across, (0, 0), (12, 0)),
                    2 => self.draw(Down, (6, 12), (6, 0)),
                    _ => {}
                }
            }
            Motif::Bows => match self.rng.below(5) {
                0 => {
                    self.draw(BowLeft, (5, 12), (0, 0));
                    self.draw(BowRight, (7, 12), (12, 0));
                    if self.one_in(2) {
                        self.draw(Down, (6, 10), (6, 2));
                    }
                }
                1 => {
                    self.draw(BowLeft, (11, 12), (1, 0));
                    self.draw(Across, (1, 6), (12, 6));
                }
                2 => {
                    self.draw(BowRight, (1, 12), (11, 6));
                    self.draw(BowRight, (1, 6), (12, 0));
                    if self.one_in(2) {
                        self.draw(Down, (1, 12), (1, 0));
                    }
                }
                3 => {
                    self.draw(BowLeft, (10, 12), (1, 4));
                    self.draw(BowRight, (10, 12), (12, 0));
                }
                _ => {
                    self.draw(Down, (6, 12), (6, 0));
                    self.draw(BowLeft, (6, 10), (0, 2));
                    self.draw(BowRight, (6, 10), (12, 2));
                }
            },
            Motif::Tree => {
                let y = self.pick(&[8, 9]);
                let stem = self.stem();
                self.draw(Across, (0, y), (12, y));
                self.draw(stem, (6, 12), (6, 0));
                self.draw(FallLeft, (6, y), (0, 1));
                self.draw(FallRight, (6, y), (12, 1));
            }
            Motif::Flag => {
                let foot = self.pick(&[0, 4, 5]);
                self.draw(Turn, (0, 12), (11, 5));
                self.draw(Across, (0, 5), (11, 5));
                let leg = self.pick(&[Down, FallLeft]);
                let from = if leg == FallLeft { 2 } else { 0 };
                self.draw(leg, (from, 12), (0, 0));
                if foot > 0 {
                    self.draw(FallRight, (foot, 5), (12, 0));
                }
            }
            Motif::Bend => match self.rng.below(5) {
                0 => {
                    self.draw(Across, (0, 12), (12, 12));
                    self.draw(FallLeft, (12, 12), (0, 0));
                    self.draw(Across, (0, 0), (12, 0));
                }
                1 => {
                    self.draw(Corner, (0, 12), (12, 0));
                    self.draw(FallLeft, (12, 10), (3, 3));
                }
                2 => {
                    self.draw(Turn, (0, 12), (12, 0));
                    self.draw(FallLeft, (6, 12), (0, 0));
                }
                3 => {
                    self.draw(Down, (3, 12), (3, 6));
                    self.draw(Turn, (3, 6), (12, 0));
                    self.draw(Across, (0, 12), (10, 12));
                }
                _ => {
                    self.draw(FallLeft, (6, 12), (0, 5));
                    self.draw(Across, (0, 5), (12, 5));
                    self.draw(Down, (9, 9), (9, 0));
                }
            },
            _ => self.odd(m),
        }
    }
}

impl Pen<'_> {
    /// A shape, one way round or the other.
    fn shape(&mut self, shape: Shape, a: Place, b: Place) {
        let kind = Kind::Shape(shape);
        if self.one_in(3) {
            self.draw(kind, (b.0, a.1), (a.0, b.1));
        } else {
            self.draw(kind, a, b);
        }
    }

    /// One movement, or two that meet at a point.
    fn line(&mut self) {
        use Kind::{BowLeft, BowRight, Corner, Down, FallLeft, FallRight, Hook, Turn};
        match self.rng.below(12) {
            0 => self.draw(Down, (6, 12), (6, 0)),
            1 => self.draw(Hook, (8, 12), (8, 0)),
            2 => self.draw(Corner, (1, 12), (11, 0)),
            3 => self.draw(Turn, (1, 12), (11, 0)),
            4 => self.draw(BowLeft, (11, 12), (1, 0)),
            5 => self.draw(BowRight, (1, 12), (11, 0)),
            6 => {
                self.draw(FallRight, (0, 12), (6, 0));
                self.draw(FallLeft, (12, 12), (6, 0));
            }
            7 => {
                self.draw(FallLeft, (6, 12), (0, 0));
                self.draw(FallRight, (6, 12), (12, 0));
            }
            8 => {
                self.draw(FallLeft, (9, 12), (2, 6));
                self.draw(FallRight, (2, 6), (9, 0));
            }
            9 => {
                self.draw(FallRight, (3, 12), (10, 6));
                self.draw(FallLeft, (10, 6), (3, 0));
            }
            10 => self.draw(Kind::Shape(Shape::Arch), (0, 12), (12, 0)),
            _ => self.draw(Kind::Shape(Shape::Arch), (0, 0), (12, 12)),
        }
    }

    fn odd(&mut self, m: Motif) {
        use Kind::{Across, Dot, Down, Ring};
        match m {
            Motif::Disc => {
                self.draw(Ring, (0, 12), (12, 0));
                match self.rng.below(6) {
                    0 => self.draw(Dot, (6, 6), (6, 6)),
                    1 => self.draw(Across, (0, 6), (12, 6)),
                    2 => self.draw(Down, (6, 12), (6, 0)),
                    3 => {
                        self.draw(Across, (0, 6), (12, 6));
                        self.draw(Down, (6, 12), (6, 0));
                    }
                    4 => self.draw(Ring, (4, 8), (8, 4)),
                    _ => {}
                }
            }
            Motif::Pin => {
                let up = self.one_in(2);
                let (ring, from, to, bar) = if up { (12, 5, 0, 2) } else { (7, 12, 7, 10) };
                self.draw(Ring, (2, ring), (10, ring - 7));
                self.draw(Down, (6, from), (6, to));
                match self.rng.below(3) {
                    0 => self.draw(Across, (1, bar), (11, bar)),
                    1 => self.draw(Dot, (6, ring - 3), (6, ring - 3)),
                    _ => {}
                }
            }
            Motif::Spiral => {
                let foot = self.pick(&[0, 0, 4]);
                self.shape(Shape::Spiral, (0, 12), (12, foot));
                if foot > 0 {
                    let level = self.one_in(2);
                    if level {
                        self.draw(Across, (0, 0), (12, 0));
                    } else {
                        self.draw(Down, (6, foot), (6, 0));
                    }
                }
            }
            Motif::Crook => {
                self.shape(Shape::Crook, (1, 12), (11, 0));
                match self.rng.below(4) {
                    0 => self.draw(Across, (0, 3), (8, 3)),
                    1 => self.draw(Dot, (7, 2), (7, 2)),
                    _ => {}
                }
            }
            Motif::Chain => match self.rng.below(3) {
                0 => self.shape(Shape::Eight, (1, 12), (11, 0)),
                1 => {
                    self.draw(Ring, (0, 9), (5, 3));
                    self.draw(Across, (5, 6), (7, 6));
                    self.draw(Ring, (7, 9), (12, 3));
                }
                _ => {
                    self.draw(Ring, (3, 12), (9, 7));
                    self.draw(Down, (6, 7), (6, 5));
                    self.draw(Ring, (3, 5), (9, 0));
                }
            },
            Motif::Eye => {
                self.draw(Kind::Shape(Shape::Eye), (0, 10), (12, 2));
                match self.rng.below(4) {
                    0 => self.draw(Dot, (6, 6), (6, 6)),
                    1 => self.draw(Down, (6, 10), (6, 2)),
                    2 => self.draw(Down, (6, 2), (6, -1)),
                    _ => self.draw(Ring, (4, 8), (8, 4)),
                }
            }
            Motif::Waves => {
                let levels: &[i32] = match self.rng.below(3) {
                    0 => &[8],
                    1 => &[11, 4],
                    _ => &[12, 7, 2],
                };
                for &y in levels {
                    self.draw(Kind::Shape(Shape::Wave), (0, y), (12, y - 2));
                }
                match (levels.len(), self.rng.below(3)) {
                    (1, 0) => self.draw(Down, (6, 12), (6, 0)),
                    (1, 1) => self.draw(Ring, (3, 5), (9, 0)),
                    (1, _) => self.draw(Across, (1, 1), (11, 1)),
                    _ => {}
                }
            }
            Motif::Cup => {
                let top = self.pick(&[12, 9]);
                self.draw(Kind::Shape(Shape::Arch), (0, 3), (12, top));
                match self.rng.below(5) {
                    0 | 1 => self.draw(Down, (6, 12), (6, 0)),
                    2 => self.draw(Dot, (6, 9), (6, 9)),
                    3 => self.draw(Ring, (4, 12), (8, 7)),
                    _ => self.draw(Down, (6, 3), (6, 0)),
                }
            }
            Motif::Arch => {
                self.draw(Kind::Shape(Shape::Arch), (0, 12), (12, 0));
                match self.rng.below(5) {
                    0 | 1 => self.draw(Kind::Shape(Shape::Arch), (4, 7), (8, 0)),
                    2 => self.draw(Dot, (6, 4), (6, 4)),
                    3 => self.draw(Down, (6, 12), (6, 0)),
                    _ => self.draw(Ring, (4, 7), (8, 2)),
                }
            }
            Motif::Loop => {
                let shape = self.pick(&[Shape::Fish, Shape::Ribbon]);
                let turned = self.one_in(2);
                if turned {
                    self.shape(shape, (0, 0), (12, 12));
                } else {
                    self.shape(shape, (0, 12), (12, 0));
                }
                if self.one_in(3) {
                    self.draw(Dot, (6, 6), (6, 6));
                }
            }
            Motif::Drop => {
                let (top, foot) = self.pick(&[(12, 0), (0, 12)]);
                self.draw(Kind::Shape(Shape::Drop), (2, top), (10, foot));
                match self.rng.below(4) {
                    0 => self.draw(Dot, (6, 6), (6, 6)),
                    1 => self.draw(Across, (0, 6), (12, 6)),
                    2 => self.draw(Down, (6, 12), (6, 0)),
                    _ => {}
                }
            }
            Motif::Sun => {
                self.draw(Ring, (3, 9), (9, 3));
                let four = self.one_in(2);
                if four {
                    self.draw(Down, (6, 12), (6, 9));
                    self.draw(Down, (6, 3), (6, 0));
                }
                self.draw(Across, (0, 6), (3, 6));
                self.draw(Across, (9, 6), (12, 6));
            }
            Motif::Snake => {
                self.shape(Shape::Snake, (1, 12), (11, 0));
                match self.rng.below(4) {
                    0 => self.draw(Dot, (3, 3), (3, 3)),
                    1 => self.draw(Dot, (9, 9), (9, 9)),
                    _ => {}
                }
            }
            Motif::Triangle => {
                let (top, foot) = self.pick(&[(12, 0), (12, 0), (0, 12)]);
                self.draw(Kind::Shape(Shape::Triangle), (0, top), (12, foot));
                match self.rng.below(4) {
                    0 => self.draw(Dot, (6, 5), (6, 5)),
                    1 => self.draw(Down, (6, 12), (6, 0)),
                    2 => self.draw(Across, (1, 6), (11, 6)),
                    _ => {}
                }
            }
            Motif::Zigzag => {
                let (top, foot) = self.pick(&[(12, 4), (8, 0)]);
                self.draw(Kind::Shape(Shape::Zigzag), (0, top), (12, foot));
                let y = if foot == 0 { 12 } else { 0 };
                match self.rng.below(3) {
                    0 => self.draw(Across, (0, y), (12, y)),
                    1 => self.draw(Dot, (6, (y + 6) / 2), (6, (y + 6) / 2)),
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

const FULL: Area = Area {
    left: 0,
    bottom: 0,
    right: 12,
    top: 12,
};

/// What a script likes its components to be made of.
pub struct Taste<'a> {
    pub motifs: &'a Motifs,
    /// The chance that a component is built around an odd motif.
    pub odd: Probability,
}

impl Taste<'_> {
    /// A motif, odd or plain, by the liking for each. `None` stands for any.
    fn pick(&self, odd: bool, not: &[Motif], rng: &mut Stream) -> Motif {
        let some: Vec<(Motif, u32)> = self
            .motifs
            .iter()
            .filter(|(m, _)| m.is_odd() == odd && !not.contains(m))
            .map(|(&m, &w)| (m, w))
            .collect();
        let any = if odd { Motif::Disc } else { Motif::Cross };
        rng.choose_weighted(&some, |s| s.1).map_or(any, |s| s.0)
    }

    fn either(&self, rng: &mut Stream) -> Motif {
        let odd = rng.chance(self.odd);
        self.pick(odd, &[], rng)
    }
}

fn pen(rng: &mut Stream) -> Pen<'_> {
    Pen {
        area: FULL,
        rng,
        out: Vec::new(),
    }
}

/// How tall the letters of a script are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// All alike.
    Even,
    /// Low ones, with stems above and below them and dots for telling them
    /// apart, as in hands that are written fast.
    Varied,
}

/// The height of a low letter, in twelfths of a tall one, and how far one
/// goes below the line.
const LOW: i32 = 7;
const DEPTH: i32 = -4;

/// A new letter: a motif, or a line with something small.
pub fn letter(taste: &Taste<'_>, build: Build, rng: &mut Stream) -> Vec<Move> {
    let body = match build {
        Build::Even => FULL,
        Build::Varied => Area { top: LOW, ..FULL },
    };
    let motif = taste.either(rng);
    let line = rng.below(10);
    let mut pen = pen(rng);
    pen.area = body;
    match (build, pen.rng.below(10)) {
        (Build::Varied, k @ 0..5) => {
            // A stem that stands out of the line, and what leans on it.
            let left = pen.one_in(2);
            let kind = if left { Kind::Down } else { pen.stem() };
            let x = if left { 0 } else { 12 };
            let (top, foot) = if k < 3 { (12, 0) } else { (LOW, DEPTH) };
            pen.area = FULL;
            pen.draw(kind, (x, top), (x, foot));
            pen.area = body;
            match pen.rng.below(5) {
                0 | 1 if left => pen.draw(Kind::BowRight, (0, 12), (10, 0)),
                0 | 1 => pen.draw(Kind::BowLeft, (12, 12), (2, 0)),
                2 => pen.draw(Kind::Shape(Shape::Arch), (0, 12), (12, 0)),
                3 => pen.draw(Kind::Across, (0, 6), (12, 6)),
                _ => pen.motif(motif),
            }
        }
        (_, _) if line < 3 => {
            pen.line();
            match pen.rng.below(4) {
                0 => pen.draw(Kind::Across, (1, 6), (11, 6)),
                1 => pen.draw(Kind::Dot, (6, 6), (6, 6)),
                2 => pen.draw(Kind::BowRight, (6, 12), (12, 5)),
                _ => pen.draw(Kind::Across, (0, 12), (12, 12)),
            }
        }
        _ => pen.motif(motif),
    }
    without_repeats(pen.out)
}

/// The letter with one to three dots above or below it, if it is low.
fn dotted(moves: &[Move], rng: &mut Stream) -> Option<Vec<Move>> {
    let inside = |p: Place| (0..=LOW).contains(&p.1);
    if !moves.iter().all(|m| inside(m.a) && inside(m.b)) {
        return None;
    }
    let y = *rng.choose(&[LOW + 3, LOW + 3, -4])?;
    let further = if y > 0 { y + 4 } else { y - 4 };
    let places = match rng.below(4) {
        0 | 1 => vec![(6, y)],
        2 => vec![(3, y), (9, y)],
        _ => vec![(3, y), (9, y), (6, further)],
    };
    let dots = places.into_iter().map(|p| Move {
        kind: Kind::Dot,
        a: p,
        b: p,
    });
    Some(moves.iter().copied().chain(dots).collect())
}

/// A new component of a sign of many strokes.
pub fn grow(taste: &Taste<'_>, rng: &mut Stream) -> Vec<Move> {
    if rng.chance(taste.odd) {
        grow_odd(taste, rng)
    } else {
        grow_plain(taste, rng)
    }
}

/// Built around an odd motif: alone, under or over something small, or with
/// another motif, plain or odd.
fn grow_odd(taste: &Taste<'_>, rng: &mut Stream) -> Vec<Move> {
    let mut pen = pen(rng);
    let motif = |pen: &mut Pen| {
        let m = taste.pick(true, &[], pen.rng);
        pen.motif(m);
    };
    match pen.rng.below(100) {
        0..45 => motif(&mut pen),
        45..60 => {
            pen.area.top = 8;
            motif(&mut pen);
            pen.area = FULL;
            match pen.rng.below(3) {
                0 => pen.draw(Kind::Dot, (6, 11), (6, 11)),
                1 => pen.draw(Kind::Across, (2, 12), (10, 12)),
                _ => {
                    pen.draw(Kind::Dot, (3, 11), (3, 11));
                    pen.draw(Kind::Dot, (9, 11), (9, 11));
                }
            }
        }
        _ => {
            let high = pen.one_in(2);
            let line = pen.pick(&[6, 7]);
            let gap = pen.pick(&[0, 0, 2]);
            let (upper, lower) = ((line, 12), (0, line - gap));
            let (first, second) = if high { (upper, lower) } else { (lower, upper) };
            for (k, (bottom, top)) in [first, second].into_iter().enumerate() {
                let inset = pen.pick(&[0, 2, 3]);
                pen.area = Area {
                    left: inset,
                    bottom,
                    right: 12 - inset,
                    top,
                };
                if k == 0 || pen.one_in(3) {
                    motif(&mut pen);
                } else {
                    // Boxes and gates would make a block of it.
                    let square = [Motif::Box, Motif::Gate, Motif::Flag, Motif::Comb];
                    let m = taste.pick(false, &square, pen.rng);
                    pen.motif(m);
                }
            }
        }
    }
    without_repeats(pen.out)
}

/// A motif, or one above another, and often something small added.
fn grow_plain(taste: &Taste<'_>, rng: &mut Stream) -> Vec<Move> {
    let mut pen = pen(rng);
    let motif = |pen: &mut Pen| {
        let m = taste.pick(false, &[], pen.rng);
        pen.motif(m);
    };
    match pen.rng.below(100) {
        0..45 => motif(&mut pen),
        45..65 => {
            // A cap over it.
            pen.area.top = 8;
            motif(&mut pen);
            let body = pen.out.len();
            pen.area = FULL;
            match pen.rng.below(4) {
                0 => pen.draw(Kind::Dot, (6, 11), (6, 11)),
                1 => pen.draw(Kind::Across, (1, 12), (11, 12)),
                2 => {
                    pen.draw(Kind::Dot, (3, 11), (3, 11));
                    pen.draw(Kind::Dot, (9, 11), (9, 11));
                }
                _ => pen.draw(Kind::FallLeft, (8, 12), (2, 9)),
            }
            // It is drawn first.
            pen.out.rotate_left(body);
        }
        _ => {
            let narrow = pen.pick(&[0, 2, 3]);
            pen.area = Area {
                left: narrow,
                bottom: 7,
                right: 12 - narrow,
                top: 12,
            };
            motif(&mut pen);
            let narrow = pen.pick(&[0, 0, 2]);
            // They touch, or leave white between them.
            let top = pen.pick(&[7, 4]);
            pen.area = Area {
                left: narrow,
                bottom: 0,
                right: 12 - narrow,
                top,
            };
            motif(&mut pen);
        }
    }
    without_repeats(pen.out)
}

fn without_repeats(mut moves: Vec<Move>) -> Vec<Move> {
    let mut seen: Vec<Move> = Vec::new();
    moves.retain(|m| {
        let new = !seen.contains(m);
        seen.push(*m);
        new
    });
    moves
}

/// A mark to go with letters: a movement or two in a small space.
pub fn mark(rng: &mut Stream) -> Vec<Move> {
    use Kind::{Across, BowLeft, BowRight, Corner, Dot, Down, FallLeft, FallRight, Ring, Turn};
    let mut pen = pen(rng);
    match pen.rng.below(15) {
        0 => pen.draw(Across, (0, 6), (12, 6)),
        1 => pen.draw(FallLeft, (11, 12), (1, 0)),
        2 => pen.draw(FallRight, (1, 12), (11, 0)),
        3 => pen.draw(Down, (6, 12), (6, 0)),
        4 => pen.draw(Dot, (6, 6), (6, 6)),
        5 => pen.draw(Ring, (1, 12), (11, 0)),
        6 => pen.draw(Kind::Shape(Shape::Arch), (0, 11), (12, 1)),
        7 => pen.draw(Kind::Shape(Shape::Arch), (0, 1), (12, 11)),
        8 => pen.draw(Kind::Shape(Shape::Wave), (0, 11), (12, 1)),
        9 => {
            pen.draw(FallLeft, (6, 12), (0, 0));
            pen.draw(FallRight, (6, 12), (12, 0));
        }
        10 => {
            pen.draw(FallRight, (0, 12), (6, 0));
            pen.draw(FallLeft, (12, 12), (6, 0));
        }
        11 => pen.draw(BowLeft, (10, 12), (2, 0)),
        12 => pen.draw(BowRight, (2, 12), (10, 0)),
        13 => pen.draw(Turn, (0, 12), (12, 0)),
        _ => pen.draw(Corner, (0, 12), (12, 0)),
    }
    // Something beside it, for the plainest of them.
    if pen.out.len() == 1 {
        let Move { kind, .. } = pen.out[0];
        match (kind, pen.rng.below(5)) {
            (Dot, 0..3) => {
                pen.out.clear();
                pen.draw(Dot, (0, 6), (0, 6));
                pen.draw(Dot, (12, 6), (12, 6));
                if pen.one_in(3) {
                    pen.draw(Dot, (6, 14), (6, 14));
                }
            }
            (Across, 0) => {
                pen.out.clear();
                pen.draw(Across, (0, 12), (12, 12));
                pen.draw(Across, (0, 0), (12, 0));
            }
            (Across, 1) => pen.draw(Down, (6, 12), (6, 0)),
            (Across, 2) => {
                pen.out.clear();
                pen.draw(Across, (0, 2), (12, 2));
                pen.draw(Dot, (6, 14), (6, 14));
            }
            (FallLeft | FallRight | Down, 0 | 1) => {
                // The same again, next to it.
                let first = pen.out[0];
                pen.out.clear();
                for by in [-5, 5] {
                    let at = |p: Place| (p.0 / 2 + 3 + by, p.1);
                    pen.out.push(Move {
                        a: at(first.a),
                        b: at(first.b),
                        ..first
                    });
                }
            }
            _ => {}
        }
    }
    pen.out
}

/// A sign to stand between words or at the end of a text: one to three
/// small movements, in a row or in a pile.
pub fn point(rng: &mut Stream) -> Vec<Move> {
    use Kind::{Across, Dot, Down, FallLeft, Ring};
    let mut pen = pen(rng);
    let kinds = [(Dot, 6), (Down, 3), (FallLeft, 2), (Across, 1), (Ring, 1)];
    let kind = pen
        .rng
        .choose_weighted(&kinds, |k| k.1)
        .map_or(Dot, |k| k.0);
    let count = i32::try_from(pen.rng.below(3)).unwrap_or(0) + 1;
    let pile = pen.one_in(2);
    let low = pen.one_in(3);
    // Three rings in a pile would rise above the letters.
    let count = if pile && kind == Ring {
        count.min(2)
    } else {
        count
    };
    for k in 0..count {
        let (a, b) = match kind {
            Down => ((k * 4, 12), (k * 4, 0)),
            FallLeft => ((k * 4 + 3, 10), (k * 4, 2)),
            Across => ((0, 3 + k * 3), (8, 3 + k * 3)),
            Ring if pile => ((0, 5 + k * 6), (5, k * 6)),
            Ring => ((k * 7, 8), (k * 7 + 5, 3)),
            _ => {
                let level = if low { 0 } else { 6 };
                let p = if pile { (0, k * 5) } else { (k * 5, level) };
                let p = if count == 1 { (0, level) } else { p };
                (p, p)
            }
        };
        pen.draw(kind, a, b);
    }
    pen.out
}

/// A movement as the eye takes it: one that turns counts as two.
#[derive(Clone, Copy)]
struct Seen {
    kind: Kind,
    a: Place,
    b: Place,
}

impl Seen {
    /// Whether another runs along part of this one.
    fn covers(self, other: Self) -> bool {
        let level = |k| k == Kind::Across;
        let upright = |k| matches!(k, Kind::Down | Kind::Hook);
        if level(self.kind) && level(other.kind) {
            self.a.1 == other.a.1 && self.a.0 <= other.a.0 && self.b.0 >= other.b.0
        } else if upright(self.kind) && upright(other.kind) {
            self.a.0 == other.a.0 && self.a.1 >= other.a.1 && self.b.1 <= other.b.1
        } else {
            false
        }
    }
}

fn seen(marks: &[Move]) -> Vec<Seen> {
    let mut out = Vec::new();
    for &Move { kind, a, b } in marks {
        let mut add = |kind, a, b| out.push(Seen { kind, a, b });
        match kind {
            Kind::Turn => {
                add(Kind::Across, a, (b.0, a.1));
                add(Kind::Down, (b.0, a.1), b);
            }
            Kind::Corner => {
                add(Kind::Down, a, (a.0, b.1));
                add(Kind::Across, (a.0, b.1), b);
            }
            _ => add(kind, a, b),
        }
    }
    // A line along part of another is not seen.
    let mut k = 0;
    while k < out.len() {
        let hidden = (0..out.len()).any(|j| j != k && out[j].covers(out[k]));
        if hidden {
            out.remove(k);
        } else {
            k += 1;
        }
    }
    out
}

/// How many movements the eye takes a component for.
pub fn strokes(marks: &[Move]) -> usize {
    let shapes = marks.iter().filter(|m| matches!(m.kind, Kind::Shape(_)));
    seen(marks).len() + shapes.count()
}

/// The most that are compared.
pub const MOST: usize = 9;

/// What it takes to notice that a movement is there or not.
fn weight(s: Seen) -> u32 {
    let span = s.a.0.abs_diff(s.b.0).max(s.a.1.abs_diff(s.b.1));
    match s.kind {
        Kind::Ring | Kind::Shape(_) => 5 + span / 2,
        _ => 3 + span / 3,
    }
}

/// How unlike two movements are, by kind and by place.
fn unlike(p: Seen, q: Seen) -> u32 {
    use Kind::{BowLeft, BowRight, Down, FallLeft, FallRight, Hook, Ring};
    let kinds = match (p.kind, q.kind) {
        (a, b) if a == b => 0,
        (Ring, Kind::Shape(Shape::Eye | Shape::Drop))
        | (Kind::Shape(Shape::Eye | Shape::Drop), Ring) => 3,
        (Down, Hook) | (Hook, Down) => 1,
        (Down | Hook | FallLeft, BowLeft | FallLeft | Down | Hook)
        | (BowLeft, Down | Hook | FallLeft)
        | (Down | Hook | FallRight, BowRight | FallRight | Down | Hook)
        | (BowRight, Down | Hook | FallRight) => 2,
        _ => 20,
    };
    let gap = |a: Place, b: Place| a.0.abs_diff(b.0) + a.1.abs_diff(b.1);
    // Nobody notices a small shift.
    kinds + (gap(p.a, q.a) + gap(p.b, q.b)).saturating_sub(2) / 2
}

/// A component as the eye takes it, ready to be compared with others.
#[derive(Clone)]
pub struct Sight(Vec<Seen>);

impl Sight {
    #[must_use]
    pub fn of(marks: &[Move]) -> Self {
        Self(seen(marks))
    }

    /// Whether the [`distance`] from another is less than `least`. Most
    /// components are soon seen to be further apart than that, long before
    /// the cheapest way of matching them is known.
    #[must_use]
    pub fn is_like(&self, other: &Self, least: u32) -> bool {
        let (few, many) = if self.0.len() <= other.0.len() {
            (&self.0, &other.0)
        } else {
            (&other.0, &self.0)
        };
        let rest = many.iter().map(|&q| weight(q)).sum();
        matched_within(few, many, 0, rest, least)
    }
}

/// Whether the movements `few` can be matched with those of `many` that are
/// not in the set `used` for less than `budget`. `rest` is the weight of
/// those not used.
fn matched_within(few: &[Seen], many: &[Seen], used: u64, rest: u32, budget: u32) -> bool {
    let Some((&p, few)) = few.split_first() else {
        return rest < budget;
    };
    let with = |(k, &q): (usize, &Seen)| {
        let cost = unlike(p, q);
        used & 1 << k == 0
            && cost < budget
            && matched_within(few, many, used | 1 << k, rest - weight(q), budget - cost)
    };
    let alone = weight(p);
    many.iter().enumerate().any(with)
        || (alone < budget && matched_within(few, many, used, rest, budget - alone))
}

/// How unlike two components are: the cheapest way of matching the
/// movements of one with those of the other, some being left over.
#[cfg(test)]
pub fn distance(a: &[Move], b: &[Move]) -> u32 {
    let (a, b) = (seen(a), seen(b));
    let (few, many) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    // The cheapest cost so far for each set of the many already matched.
    let mut best = vec![u32::MAX; 1 << many.len()];
    best[0] = 0;
    for p in few {
        let mut next = vec![u32::MAX; best.len()];
        for (set, &cost) in best.iter().enumerate().filter(|(_, c)| **c < u32::MAX) {
            let alone = cost + weight(p);
            next[set] = next[set].min(alone);
            for (k, &q) in many.iter().enumerate() {
                if set & 1 << k == 0 {
                    let with = &mut next[set | 1 << k];
                    *with = (*with).min(cost + unlike(p, q));
                }
            }
        }
        best = next;
    }
    let rest = |set: usize| -> u32 {
        let left = many.iter().enumerate().filter(|(k, _)| set & 1 << k == 0);
        left.map(|(_, &q)| weight(q)).sum()
    };
    let ends = best.iter().enumerate().filter(|(_, c)| **c < u32::MAX);
    ends.map(|(set, &c)| c + rest(set)).min().unwrap_or(0)
}

/// The component with one small change, such as writers make to tell apart
/// two that look alike: a dot, a bar, or one movement in place of another.
pub fn altered(moves: &[Move], build: Build, data: &Altered, rng: &mut Stream) -> Vec<Move> {
    if build == Build::Varied
        && rng.chance(data.dot)
        && let Some(out) = dotted(moves, rng)
    {
        return out;
    }
    let mut out = moves.to_vec();
    let top = out.iter().map(|m| m.a.1.max(m.b.1)).max().unwrap_or(12);
    if !out.is_empty() && rng.chance(data.other_movement) {
        // Another movement in place of one of its own.
        let k = rng.index(out.len());
        let Move { kind, a, b } = &mut out[k];
        match kind {
            Kind::Down | Kind::Hook => {
                *kind = Kind::FallLeft;
                if b.0 >= 4 {
                    b.0 -= 4;
                } else {
                    a.0 += 4;
                }
            }
            Kind::FallLeft if a.0 >= b.0 + 3 => *kind = Kind::BowLeft,
            Kind::FallRight if b.0 >= a.0 + 3 => *kind = Kind::BowRight,
            _ => {}
        }
        return out;
    }
    let y = rng.choose(&[0, 3, 6, 9, 12]).copied().unwrap_or(6).min(top);
    let extra = match rng.below(4) {
        0 | 1 => Move {
            kind: Kind::Across,
            a: (1, y),
            b: (11, y),
        },
        2 => Move {
            kind: Kind::FallLeft,
            a: (9, 5),
            b: (4, 0),
        },
        _ => Move {
            kind: Kind::Down,
            a: (6, top),
            b: (6, 0),
        },
    };
    out.push(extra);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Seed;
    use proptest::prelude::*;

    fn motifs() -> Motifs {
        Motif::ALL.into_iter().map(|m| (m, 1)).collect()
    }

    fn drawn(seed: u64, odd: u32, sort: u32) -> Vec<Move> {
        let mut rng = Stream::new(Seed(seed), "test/component");
        let motifs = motifs();
        let taste = Taste {
            motifs: &motifs,
            odd: Probability::percent(odd),
        };
        match sort {
            0 => letter(&taste, Build::Even, &mut rng),
            1 => letter(&taste, Build::Varied, &mut rng),
            2 => mark(&mut rng),
            3 => point(&mut rng),
            _ => grow(&taste, &mut rng),
        }
    }

    fn few(m: &[Move]) -> bool {
        strokes(m) <= MOST
    }

    proptest! {
        /// Nothing drawn is empty or far out of its space.
        #[test]
        fn components_keep_to_their_space(seed in 0u64..1 << 40, odd in 0u32..=100, sort in 0u32..5) {
            let c = drawn(seed, odd, sort);
            prop_assert!(!c.is_empty());
            for m in &c {
                for (x, y) in [m.a, m.b] {
                    prop_assert!((-2..=19).contains(&x) && (DEPTH..=15).contains(&y), "{m:?}");
                }
            }
        }

        #[test]
        fn distance_is_a_symmetric_unlikeness(a in 0u64..1 << 40, b in 0u64..1 << 40, sort in 0u32..5) {
            let (a, b) = (drawn(a, 50, sort), drawn(b, 50, sort));
            prop_assume!(few(&a) && few(&b));
            prop_assert_eq!(distance(&a, &b), distance(&b, &a));
            prop_assert_eq!(distance(&a, &a), 0);
            let (seen_a, seen_b) = (Sight::of(&a), Sight::of(&b));
            for least in [1, 5, distance(&a, &b), distance(&a, &b) + 1] {
                let like = seen_a.is_like(&seen_b, least);
                prop_assert_eq!(like, distance(&a, &b) < least);
            }
        }

        /// A change made to tell two apart leaves the rest as it was.
        #[test]
        fn altering_is_a_small_change(seed in 0u64..1 << 40, sort in 0u32..2) {
            let c = drawn(seed, 50, sort);
            let build = if sort == 0 { Build::Even } else { Build::Varied };
            let mut rng = Stream::new(Seed(seed), "test/altered");
            let (dot, other_movement) = (Probability::percent(60), Probability::percent(35));
            let after = altered(&c, build, &Altered { dot, other_movement }, &mut rng);
            let kept = c.iter().filter(|m| after.contains(m)).count();
            prop_assert!(kept + 1 >= c.len() && after.len() <= c.len() + 3);
        }
    }

    /// Odd motifs come as often as they are asked for.
    #[test]
    fn odd_shapes_are_drawn_by_their_share() {
        let motifs = motifs();
        let taste = Taste {
            motifs: &motifs,
            odd: Probability::percent(30),
        };
        let mut rng = Stream::new(Seed(1), "test/odd");
        let odd = (0..10_000).filter(|_| taste.either(&mut rng).is_odd());
        assert!(odd.count().abs_diff(3000) < 200);
    }
}
