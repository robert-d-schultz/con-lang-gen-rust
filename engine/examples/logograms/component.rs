//! Components: small, clearly different combinations of pen movements.
//!
//! A component is a list of movements between places on a 12 by 12 grid,
//! whatever hand will draw it. It is put together from motifs, such as a
//! box, a roof or a stem with bars, so that strokes meet where strokes of
//! real scripts do. Two are compared by their movements, not by pictures.

use conlang_engine::rng::{Probability, Stream};

use crate::shape::Shape;

/// Across and up, in twelfths of the component.
pub type Place = (i32, i32);

/// The kinds of pen movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub kind: Kind,
    /// Where it starts and where it ends. For a bow and a ring, opposite
    /// corners of the space it takes up.
    pub a: Place,
    pub b: Place,
}

/// The shapes that components are put together from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif {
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
}

pub const MOTIFS: [Motif; 13] = [
    Motif::Box,
    Motif::Cross,
    Motif::Bars,
    Motif::Roof,
    Motif::Comb,
    Motif::Gate,
    Motif::Ring,
    Motif::Rows,
    Motif::Saltire,
    Motif::Bows,
    Motif::Tree,
    Motif::Flag,
    Motif::Bend,
];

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
    out: Vec<Mark>,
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
        let mark = Mark {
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
        }
    }
}

/// Motifs with loops, curls and points, which are rare in scripts written
/// in square blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Odd {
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

pub const ODD: [Odd; 15] = [
    Odd::Disc,
    Odd::Pin,
    Odd::Spiral,
    Odd::Crook,
    Odd::Chain,
    Odd::Eye,
    Odd::Waves,
    Odd::Cup,
    Odd::Arch,
    Odd::Loop,
    Odd::Drop,
    Odd::Sun,
    Odd::Snake,
    Odd::Triangle,
    Odd::Zigzag,
];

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

    fn odd(&mut self, m: Odd) {
        use Kind::{Across, Dot, Down, Ring};
        match m {
            Odd::Disc => {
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
            Odd::Pin => {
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
            Odd::Spiral => {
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
            Odd::Crook => {
                self.shape(Shape::Crook, (1, 12), (11, 0));
                match self.rng.below(4) {
                    0 => self.draw(Across, (0, 3), (8, 3)),
                    1 => self.draw(Dot, (7, 2), (7, 2)),
                    _ => {}
                }
            }
            Odd::Chain => match self.rng.below(3) {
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
            Odd::Eye => {
                self.draw(Kind::Shape(Shape::Eye), (0, 10), (12, 2));
                match self.rng.below(4) {
                    0 => self.draw(Dot, (6, 6), (6, 6)),
                    1 => self.draw(Down, (6, 10), (6, 2)),
                    2 => self.draw(Down, (6, 2), (6, -1)),
                    _ => self.draw(Ring, (4, 8), (8, 4)),
                }
            }
            Odd::Waves => {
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
            Odd::Cup => {
                let top = self.pick(&[12, 9]);
                self.draw(Kind::Shape(Shape::Arch), (0, 3), (12, top));
                match self.rng.below(5) {
                    0 | 1 => self.draw(Down, (6, 12), (6, 0)),
                    2 => self.draw(Dot, (6, 9), (6, 9)),
                    3 => self.draw(Ring, (4, 12), (8, 7)),
                    _ => self.draw(Down, (6, 3), (6, 0)),
                }
            }
            Odd::Arch => {
                self.draw(Kind::Shape(Shape::Arch), (0, 12), (12, 0));
                match self.rng.below(5) {
                    0 | 1 => self.draw(Kind::Shape(Shape::Arch), (4, 7), (8, 0)),
                    2 => self.draw(Dot, (6, 4), (6, 4)),
                    3 => self.draw(Down, (6, 12), (6, 0)),
                    _ => self.draw(Ring, (4, 7), (8, 2)),
                }
            }
            Odd::Loop => {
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
            Odd::Drop => {
                let (top, foot) = self.pick(&[(12, 0), (0, 12)]);
                self.draw(Kind::Shape(Shape::Drop), (2, top), (10, foot));
                match self.rng.below(4) {
                    0 => self.draw(Dot, (6, 6), (6, 6)),
                    1 => self.draw(Across, (0, 6), (12, 6)),
                    2 => self.draw(Down, (6, 12), (6, 0)),
                    _ => {}
                }
            }
            Odd::Sun => {
                self.draw(Ring, (3, 9), (9, 3));
                let four = self.one_in(2);
                if four {
                    self.draw(Down, (6, 12), (6, 9));
                    self.draw(Down, (6, 3), (6, 0));
                }
                self.draw(Across, (0, 6), (3, 6));
                self.draw(Across, (9, 6), (12, 6));
            }
            Odd::Snake => {
                self.shape(Shape::Snake, (1, 12), (11, 0));
                match self.rng.below(4) {
                    // Not a line down through it: that is a dollar sign.
                    0 => self.draw(Dot, (3, 3), (3, 3)),
                    1 => self.draw(Dot, (9, 9), (9, 9)),
                    _ => {}
                }
            }
            Odd::Triangle => {
                let (top, foot) = self.pick(&[(12, 0), (12, 0), (0, 12)]);
                self.draw(Kind::Shape(Shape::Triangle), (0, top), (12, foot));
                match self.rng.below(4) {
                    0 => self.draw(Dot, (6, 5), (6, 5)),
                    1 => self.draw(Down, (6, 12), (6, 0)),
                    2 => self.draw(Across, (1, 6), (11, 6)),
                    _ => {}
                }
            }
            Odd::Zigzag => {
                let (top, foot) = self.pick(&[(12, 4), (8, 0)]);
                self.draw(Kind::Shape(Shape::Zigzag), (0, top), (12, foot));
                let y = if foot == 0 { 12 } else { 0 };
                match self.rng.below(3) {
                    0 => self.draw(Across, (0, y), (12, y)),
                    1 => self.draw(Dot, (6, (y + 6) / 2), (6, (y + 6) / 2)),
                    _ => {}
                }
            }
        }
    }
}

/// A new component built around an odd motif: alone, under or over
/// something small, or with another motif, plain or odd.
pub fn grow_odd(taste: &Taste, odd: &OddTaste, rng: &mut Stream) -> Vec<Mark> {
    let full = Area {
        left: 0,
        bottom: 0,
        right: 12,
        top: 12,
    };
    let mut pen = Pen {
        area: full,
        rng,
        out: Vec::new(),
    };
    let motif = |pen: &mut Pen| {
        let k = pen.rng.weighted_index(odd).unwrap_or(0);
        pen.odd(ODD[k]);
    };
    match pen.rng.below(100) {
        0..45 => motif(&mut pen),
        45..60 => {
            pen.area.top = 8;
            motif(&mut pen);
            pen.area = full;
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
            // Boxes and gates would make a block of it.
            let mut plain = *taste;
            for (w, m) in plain.iter_mut().zip(MOTIFS) {
                if matches!(m, Motif::Box | Motif::Gate | Motif::Flag | Motif::Comb) {
                    *w = 0;
                }
            }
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
                    let k = pen.rng.weighted_index(&plain).unwrap_or(0);
                    pen.motif(MOTIFS[k]);
                }
            }
        }
    }
    pen.out
}

/// How fond a script is of each motif, and of each odd one.
pub type Taste = [u32; MOTIFS.len()];
pub type OddTaste = [u32; ODD.len()];

/// A new component: a motif, or one above another, and often something
/// small added.
pub fn grow(taste: &Taste, rng: &mut Stream) -> Vec<Mark> {
    let full = Area {
        left: 0,
        bottom: 0,
        right: 12,
        top: 12,
    };
    let mut pen = Pen {
        area: full,
        rng,
        out: Vec::new(),
    };
    let motif = |pen: &mut Pen| {
        let k = pen.rng.weighted_index(taste).unwrap_or(0);
        pen.motif(MOTIFS[k]);
    };
    match pen.rng.below(100) {
        0..45 => motif(&mut pen),
        45..65 => {
            // A cap over it.
            pen.area.top = 8;
            motif(&mut pen);
            let body = pen.out.len();
            pen.area = full;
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
    let mut out = pen.out;
    let mut seen: Vec<Mark> = Vec::new();
    out.retain(|m| {
        let new = !seen.contains(m);
        seen.push(*m);
        new
    });
    out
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

fn seen(marks: &[Mark]) -> Vec<Seen> {
    let mut out = Vec::new();
    for &Mark { kind, a, b } in marks {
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
pub fn strokes(marks: &[Mark]) -> usize {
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

/// How unlike two components are: the cheapest way of matching the
/// movements of one with those of the other, some being left over.
pub fn distance(a: &[Mark], b: &[Mark]) -> u32 {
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
/// two that look alike.
pub fn altered(marks: &[Mark], rng: &mut Stream) -> Vec<Mark> {
    let mut out = marks.to_vec();
    let percent = Probability::percent;
    if rng.chance(percent(35)) {
        // Another movement in place of one of its own.
        let k = rng.index(out.len());
        let Mark { kind, a, b } = &mut out[k];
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
    let y = *rng.choose(&[0, 3, 6, 9, 12]).unwrap_or(&6);
    let snake = marks.iter().any(|m| m.kind == Kind::Shape(Shape::Snake));
    let extra = match rng.below(if snake { 3 } else { 4 }) {
        0 | 1 => Mark {
            kind: Kind::Across,
            a: (1, y),
            b: (11, y),
        },
        2 => Mark {
            kind: Kind::FallLeft,
            a: (9, 5),
            b: (4, 0),
        },
        _ => Mark {
            kind: Kind::Down,
            a: (6, 12),
            b: (6, 0),
        },
    };
    out.push(extra);
    out
}
