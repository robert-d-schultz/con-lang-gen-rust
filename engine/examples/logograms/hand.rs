//! Hands: how a tool draws the movements of a component.
//!
//! A hand turns a component into strokes in the space it is given, and
//! strokes into ink. What the strokes are is integer arithmetic, as in the
//! engine; only the outlines of the ink, which decide nothing, are not.

use conlang_engine::writing::stroke::{Glyph, Piece, Point, Stroke};

use crate::component::{Kind, Mark, OddTaste, Taste};

/// A part of the space of a sign, in font units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// A brush, whose strokes swell and taper.
    Brush,
    /// The corner of a reed pressed into clay: wedges, and nothing round.
    Wedge,
    /// A knife on wood: no stroke runs along the grain.
    Knife,
    /// A broad pen on leaf: round shapes, and nothing that would split it.
    Reed,
}

#[derive(Clone)]
pub struct Hand {
    pub tool: Tool,
    pub name: &'static str,
    pub about: &'static str,
    /// The width of its line, in font units.
    pub pen: i32,
    /// How far strokes across rise, in percent.
    pub rise: i32,
    pub taste: Taste,
    /// How often the part for the meaning is to the left, on top, to the
    /// right and at the foot.
    pub homes: [u32; 4],
    pub odd: OddTaste,
    /// Whether parts keep something of their proportions, or are stretched to
    /// fill the space they are given.
    pub in_shape: bool,
}

// Box Cross Bars Roof Comb Gate Ring Rows Saltire Bows Tree Flag Bend
pub const HANDS: [Hand; 4] = [
    Hand {
        tool: Tool::Brush,
        name: "Brush",
        about: "ink on paper: strokes swell, taper and flick",
        pen: 50,
        rise: 5,
        taste: [10, 9, 9, 8, 6, 8, 0, 6, 6, 0, 8, 7, 7],
        homes: [10, 6, 2, 2],
        odd: [8, 7, 7, 8, 5, 6, 6, 7, 6, 7, 7, 4, 7, 2, 1],
        in_shape: false,
    },
    Hand {
        tool: Tool::Wedge,
        name: "Wedge",
        about: "a reed pressed into clay: straight, with a head to each stroke",
        pen: 46,
        rise: 0,
        taste: [10, 9, 9, 5, 9, 7, 0, 8, 7, 0, 3, 4, 3],
        homes: [6, 6, 3, 3],
        odd: [4, 4, 2, 2, 2, 4, 4, 6, 6, 2, 2, 5, 1, 9, 8],
        in_shape: false,
    },
    Hand {
        tool: Tool::Knife,
        name: "Knife",
        about: "cut in wood: nothing runs level, since that would follow the grain",
        pen: 50,
        rise: 30,
        taste: [5, 7, 6, 9, 9, 5, 5, 4, 10, 8, 8, 8, 9],
        homes: [2, 8, 2, 8],
        odd: [6, 7, 5, 4, 4, 5, 5, 6, 6, 5, 3, 5, 3, 9, 8],
        in_shape: false,
    },
    Hand {
        tool: Tool::Reed,
        name: "Reed pen",
        about: "a broad pen on palm leaf: round, thick one way and thin the other",
        pen: 50,
        rise: 0,
        taste: [2, 5, 4, 5, 3, 7, 14, 4, 5, 14, 4, 6, 5],
        homes: [6, 8, 2, 4],
        odd: [8, 7, 8, 8, 6, 6, 6, 7, 6, 9, 7, 4, 8, 1, 1],
        in_shape: false,
    },
];

/// A stroke, and the movement it came from.
pub struct Drawn {
    pub kind: Kind,
    pub stroke: Stroke,
}

impl Drawn {
    /// Its lines as strokes of their own.
    fn apart(self) -> Vec<Self> {
        if self.stroke.pieces.len() < 2 {
            return vec![self];
        }
        let mut at = self.stroke.start;
        let pieces = self.stroke.pieces.iter();
        pieces
            .map(|p| {
                let start = std::mem::replace(&mut at, p.end());
                // Wedges are pressed from the top or from the left.
                let (a, b) = if (at.y, -at.x) > (start.y, -start.x) {
                    (at, start)
                } else {
                    (start, at)
                };
                Self {
                    kind: self.kind,
                    stroke: Stroke {
                        start: a,
                        pieces: vec![Piece::Line(b)],
                    },
                }
            })
            .collect()
    }
}

impl Slot {
    /// The middle of it, no more than twice as long one way as the other.
    fn in_shape(self) -> Self {
        let (w, h) = (self.w.min(self.h * 2), self.h.min(self.w * 2));
        Self {
            x: self.x + (self.w - w) / 2,
            y: self.y + (self.h - h) / 2,
            w,
            h,
        }
    }
}

const fn pt(x: i32, y: i32) -> Point {
    Point::new(x, y)
}

impl Hand {
    /// A component drawn in a part of a sign.
    pub fn draw(&self, marks: &[Mark], slot: Slot) -> Vec<Drawn> {
        let slot = if self.in_shape { slot.in_shape() } else { slot };
        // Strokes that rise need room for it.
        let climb = (slot.w * self.rise / 100).min(slot.h / 3);
        let h = slot.h - climb;
        // In twenty-fourths of a twelfth, for the places within a shape.
        let at = |(x, y): (i32, i32)| {
            let dx = x * slot.w / 288;
            pt(
                slot.x + dx,
                slot.y + y * h / 288 + climb * dx / slot.w.max(1),
            )
        };
        let mut out = Vec::new();
        for m in marks {
            // A wedge cannot turn.
            if self.tool == Tool::Wedge && matches!(m.kind, Kind::Turn | Kind::Corner) {
                let (first, then, bend) = if m.kind == Kind::Turn {
                    (Kind::Across, Kind::Down, (m.b.0, m.a.1))
                } else {
                    (Kind::Down, Kind::Across, (m.a.0, m.b.1))
                };
                for (kind, a, b) in [(first, m.a, bend), (then, bend, m.b)] {
                    out.push(self.stroke(kind, a, b, at));
                }
            } else {
                out.push(self.stroke(m.kind, m.a, m.b, at));
            }
        }
        if self.tool == Tool::Wedge {
            // Each line is a wedge of its own.
            out = out.into_iter().flat_map(Drawn::apart).collect();
        }
        out
    }

    fn stroke(
        &self,
        kind: Kind,
        from: (i32, i32),
        to: (i32, i32),
        fine: impl Fn((i32, i32)) -> Point,
    ) -> Drawn {
        let at = |(x, y): (i32, i32)| fine((x * 24, y * 24));
        let (a, b) = (at(from), at(to));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let soft = matches!(self.tool, Tool::Brush | Tool::Reed);
        let round = self.tool == Tool::Reed;
        let line = Piece::Line;
        let mut start = a;
        let pieces = match kind {
            Kind::Across if round => vec![Piece::Curve(pt(a.x + dx / 2, a.y + dx / 12), b)],
            Kind::Down if round => vec![Piece::Curve(pt(a.x + dy / 14, a.y + dy / 2), b)],
            Kind::Across | Kind::Down => vec![line(b)],
            Kind::Hook => {
                let flick = (self.pen * 9 / 5).min(-dy / 3);
                match self.tool {
                    Tool::Brush => vec![line(b), line(pt(b.x - flick, b.y + flick * 3 / 4))],
                    Tool::Reed => vec![
                        line(pt(b.x, b.y + flick)),
                        Piece::Curve(b, pt(b.x - flick * 5 / 4, b.y + flick / 6)),
                    ],
                    _ => vec![line(b)],
                }
            }
            Kind::FallLeft if soft => {
                let c = pt(a.x + dx / 6, a.y + dy * 13 / 20);
                vec![Piece::Curve(c, b)]
            }
            Kind::FallRight if soft => {
                let c = pt(a.x + dx * 3 / 10, a.y + dy * 7 / 10);
                vec![Piece::Curve(c, b)]
            }
            Kind::FallLeft | Kind::FallRight => vec![line(b)],
            Kind::BowLeft | Kind::BowRight => {
                let (middle, foot) = ((from.1 + to.1) / 2, at((from.0, to.1)));
                let far = at((to.0, middle));
                if soft {
                    vec![Piece::Curve(at((to.0, from.1)), far), Piece::Curve(b, foot)]
                } else {
                    vec![line(far), line(foot)]
                }
            }
            Kind::Ring => {
                let (mx, my) = ((from.0 + to.0) / 2, (from.1 + to.1) / 2);
                let (top, left) = (at((mx, from.1)), at((from.0, my)));
                let (foot, right) = (at((mx, to.1)), at((to.0, my)));
                start = top;
                if soft {
                    vec![
                        Piece::Curve(a, left),
                        Piece::Curve(at((from.0, to.1)), foot),
                        Piece::Curve(b, right),
                        Piece::Curve(at((to.0, from.1)), top),
                    ]
                } else {
                    vec![line(left), line(foot), line(right), line(top)]
                }
            }
            Kind::Dot => {
                let d = self.pen / 2;
                match self.tool {
                    Tool::Reed => vec![],
                    Tool::Wedge => vec![line(pt(a.x + d, a.y - d))],
                    Tool::Brush | Tool::Knife => {
                        start = pt(a.x - d, a.y + d);
                        vec![line(pt(a.x + d, a.y - d))]
                    }
                }
            }
            Kind::Shape(shape) => {
                let path = shape.path();
                let on = |(u, v): (i32, i32)| {
                    fine((
                        from.0 * 24 + u * (to.0 - from.0),
                        from.1 * 24 + v * (to.1 - from.1),
                    ))
                };
                start = on(path.start);
                let curves = path.curves.iter();
                curves
                    .map(|&(c, end)| {
                        if soft && !shape.angular() {
                            Piece::Curve(on(c), on(end))
                        } else {
                            line(on(end))
                        }
                    })
                    .collect()
            }
            Kind::Turn | Kind::Corner => {
                let bend = if kind == Kind::Turn {
                    at((to.0, from.1))
                } else {
                    at((from.0, to.1))
                };
                if round {
                    let near = |p: Point| {
                        let span = (p.x - bend.x).abs().max((p.y - bend.y).abs()).max(1);
                        bend.towards(p, (span * 3 / 5).min(260), span)
                    };
                    vec![line(near(a)), Piece::Curve(bend, near(b)), line(b)]
                } else {
                    vec![line(bend), line(b)]
                }
            }
        };
        Drawn {
            kind,
            stroke: Stroke { start, pieces },
        }
    }

    /// What is measured: the strokes, and the heads of wedges.
    pub fn glyph(&self, drawn: &[Drawn]) -> Glyph {
        let mut strokes: Vec<Stroke> = drawn.iter().map(|d| d.stroke.clone()).collect();
        if self.tool == Tool::Wedge {
            for d in drawn.iter().filter(|d| d.kind != Kind::Dot) {
                let (a, b) = (d.stroke.start, d.stroke.end());
                let long = (b.x - a.x).abs().max((b.y - a.y).abs()).max(1);
                let half = self.pen * 3 / 5;
                let side = pt((a.y - b.y) * half / long, (b.x - a.x) * half / long);
                strokes.push(Stroke {
                    start: pt(a.x + side.x, a.y + side.y),
                    pieces: vec![Piece::Line(pt(a.x - side.x, a.y - side.y))],
                });
            }
        }
        Glyph(strokes)
    }

    /// The ink as the path of an SVG image.
    pub fn ink(&self, drawn: &[Drawn]) -> String {
        drawn.iter().map(|d| self.ink_of(d)).collect()
    }

    fn ink_of(&self, d: &Drawn) -> String {
        let pen = f64::from(self.pen);
        let runs = runs(&d.stroke);
        if self.tool == Tool::Reed {
            // The nib, held at a slant, is dragged along the path.
            let (nx, ny) = (pen * 0.52, pen * 0.36);
            let mut out = String::new();
            if d.stroke.pieces.is_empty() {
                let (x, y) = (f64::from(d.stroke.start.x), f64::from(d.stroke.start.y));
                let r = pen * 0.75;
                return shape(&[(x - r, y), (x, y - r), (x + r, y), (x, y + r)]);
            }
            for run in runs {
                for w in run.windows(2) {
                    let ((ax, ay), (bx, by)) = (w[0], w[1]);
                    out += &shape(&[
                        (ax - nx, ay - ny),
                        (ax + nx, ay + ny),
                        (bx + nx, by + ny),
                        (bx - nx, by - ny),
                    ]);
                }
            }
            return out;
        }
        if self.tool == Tool::Wedge {
            let run = &runs[0];
            let ((ax, ay), (bx, by)) = (run[0], run[run.len() - 1]);
            let long = (bx - ax).hypot(by - ay).max(1.0);
            let (ux, uy) = ((bx - ax) / long, (by - ay) / long);
            let go =
                |along: f64, side: f64| (ax + ux * along - uy * side, ay + uy * along + ux * side);
            if d.kind == Kind::Dot {
                let r = pen * 1.05;
                return shape(&[
                    (ax - r, ay),
                    (ax + r * 0.8, ay + r),
                    (ax + r * 0.35, ay),
                    (ax + r * 0.8, ay - r),
                ]);
            }
            let (head, back) = (pen * 1.05, pen * 0.35);
            return shape(&[
                go(-back, -head),
                go(-back, head),
                go(pen * 1.25, pen * 0.3),
                go(long, pen * 0.16),
                go(long, -pen * 0.16),
                go(pen * 1.25, -pen * 0.3),
            ]);
        }
        let last = runs.len() - 1;
        let mut out = String::new();
        for (k, run) in runs.iter().enumerate() {
            out += &self.swept(run, |t| pen * self.swell(d.kind, k, last, t));
        }
        out
    }

    /// How wide the line is, as a share of the pen, `t` of the way along the
    /// `k`th straight or curved run of a stroke.
    fn swell(&self, kind: Kind, k: usize, last: usize, t: f64) -> f64 {
        let between = |a: f64, b: f64, c: f64| {
            if t < 0.5 {
                a + (b - a) * t * 2.0
            } else {
                b + (c - b) * (t - 0.5) * 2.0
            }
        };
        if self.tool == Tool::Knife {
            let start = if k == 0 { t * 6.0 + 0.3 } else { 1.0 };
            let end = if k == last {
                (1.0 - t) * 6.0 + 0.3
            } else {
                1.0
            };
            return start.min(end).min(1.0);
        }
        match (kind, k) {
            (Kind::Across, _) | (Kind::Turn, 0) => between(0.85, 0.6, 0.95),
            (Kind::Hook, 1) => between(1.1, 0.6, 0.1),
            (Kind::Down | Kind::Hook | Kind::Corner, 0) => between(1.35, 1.1, 1.2),
            (Kind::Turn, _) => between(1.35, 1.15, 1.05),
            (Kind::Corner, _) => between(0.8, 0.7, 1.1),
            (Kind::FallLeft, _) => between(1.35, 1.05, 0.15),
            (Kind::FallRight, _) if t > 0.8 => 1.7 - (t - 0.8) * 7.0,
            (Kind::FallRight, _) => 0.5 + t * 1.5,
            (Kind::Dot, _) => between(0.4, 1.5, 1.4),
            (Kind::Ring, _) => between(1.15, 0.8, 1.15),
            (Kind::Shape(_), _) => between(1.25, 1.05, 0.7),
            _ => 1.0,
        }
    }

    /// The ink of a line of varying width.
    fn swept(&self, run: &[(f64, f64)], width: impl Fn(f64) -> f64) -> String {
        let n = run.len() - 1;
        let sides: Vec<_> = (0..=n)
            .map(|k| {
                let (a, b) = (run[k.saturating_sub(1)], run[(k + 1).min(n)]);
                let long = (b.0 - a.0).hypot(b.1 - a.1).max(1.0);
                let half = width(k as f64 / n as f64).max(0.0) / 2.0;
                let (sx, sy) = ((a.1 - b.1) / long * half, (b.0 - a.0) / long * half);
                let (x, y) = run[k];
                ((x + sx, y + sy), (x - sx, y - sy))
            })
            .collect();
        let quads = sides
            .windows(2)
            .map(|w| shape(&[w[0].0, w[0].1, w[1].1, w[1].0]));
        quads.collect()
    }
}

/// The straight and curved runs of a stroke between its sharp turns, as
/// points along them.
fn runs(s: &Stroke) -> Vec<Vec<(f64, f64)>> {
    let f = |p: Point| (f64::from(p.x), f64::from(p.y));
    let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut at = s.start;
    let mut curved = false;
    for p in &s.pieces {
        let curve = matches!(p, Piece::Curve(..));
        let mut run = if curve && curved {
            out.pop().unwrap_or_else(|| vec![f(at)])
        } else {
            vec![f(at)]
        };
        let steps = if curve { 9 } else { 6 };
        for k in 1..=steps {
            let t = f64::from(k) / f64::from(steps);
            let ((ax, ay), (bx, by)) = (f(at), f(p.end()));
            run.push(match *p {
                Piece::Line(_) => (ax + (bx - ax) * t, ay + (by - ay) * t),
                Piece::Curve(c, _) => {
                    let (cx, cy) = f(c);
                    let u = 1.0 - t;
                    (
                        u * u * ax + 2.0 * u * t * cx + t * t * bx,
                        u * u * ay + 2.0 * u * t * cy + t * t * by,
                    )
                }
            });
        }
        out.push(run);
        curved = curve;
        at = p.end();
    }
    if out.is_empty() {
        out.push(vec![f(at)]);
    }
    out
}

/// A filled shape, always drawn the same way round, so that where two
/// overlap neither cuts a hole in the other.
fn shape(corners: &[(f64, f64)]) -> String {
    let next = |k: usize| corners[(k + 1) % corners.len()];
    let area: f64 = corners
        .iter()
        .enumerate()
        .map(|(k, a)| a.0 * next(k).1 - next(k).0 * a.1)
        .sum();
    let point = |(x, y): &(f64, f64)| format!("{x:.0} {y:.0}");
    let points: Vec<String> = if area < 0.0 {
        corners.iter().rev().map(point).collect()
    } else {
        corners.iter().map(point).collect()
    };
    format!("M{}z", points.join("L"))
}
