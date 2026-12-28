//! Gives pen strokes their width: from the centre lines in the record to
//! filled outlines.
//!
//! The nib of a pen is an ellipse, and a stroke is everything the nib passes
//! over. The centre lines are taken to a space where the nib is a unit
//! circle, given an outline there, and brought back. A brush, a knife and a
//! wedge leave lines whose width changes along the way: that depends on
//! where a line runs, and on whether the tool is lifted at its end. Every stretch and every joint gets a
//! contour of its own, all wound the same way, so they may overlap freely:
//! what is inside any of them is ink.
//!
//! Only `+ - * /` and `sqrt` are used, which IEEE 754 defines to the last
//! bit, and the results are rounded to whole units. So the outlines are the
//! same on every platform.

use conlang_engine::writing::stroke::{Piece, Point, Stroke};
use conlang_engine::writing::{Glyph, Hand, Nib};

/// Curves are cut into this many stretches, each short enough for its
/// offset to be another curve of the same kind.
const CUTS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vec2 {
    x: f64,
    y: f64,
}

impl Vec2 {
    const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }

    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }

    fn times(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k)
    }

    fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y
    }

    /// The unit vector to its left, or `None` for one with no direction.
    fn normal(self) -> Option<Self> {
        let length = self.dot(self).sqrt();
        (length > 1e-9).then(|| Self::new(-self.y / length, self.x / length))
    }
}

/// A point of an outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub x: i16,
    pub y: i16,
    /// Whether the outline passes through it. If not, it is the control
    /// point of a quadratic curve.
    pub on: bool,
}

/// A closed outline, clockwise.
pub type Contour = Vec<Node>;

/// A nib of some size, on a hand of some slant.
pub struct Pen {
    nib: Nib,
    /// The nib's longer axis, as a unit vector; the other is to its left.
    axis: Vec2,
    /// Half the nib's extent along its axis and across it.
    along: f64,
    across: f64,
    /// Sideways shift per unit of height.
    slant: f64,
}

impl Pen {
    #[must_use]
    pub fn new(hand: &Hand) -> Self {
        Self::sized(hand, hand.thickness)
    }

    /// The finer pen that adds marks to the letters.
    #[must_use]
    pub fn for_marks(hand: &Hand) -> Self {
        Self::sized(hand, hand.mark_pen())
    }

    fn sized(hand: &Hand, thickness: u16) -> Self {
        let radius = f64::from(thickness) / 2.0;
        // Three, four and five make a right angle, so that this is exact.
        let slanted = Vec2::new(0.8, 0.6);
        let (axis, along, across) = match hand.nib {
            Nib::Round | Nib::Brush | Nib::Knife | Nib::Wedge => (Vec2::new(1.0, 0.0), 1.0, 1.0),
            Nib::Broad => (slanted, 1.3, 0.4),
        };
        Self {
            nib: hand.nib,
            axis,
            along: along * radius,
            across: across * radius,
            slant: f64::from(hand.slant) / 1000.0,
        }
    }

    /// Sideways shift at a height.
    #[must_use]
    pub fn shift(&self, y: i32) -> i32 {
        round(self.slant * f64::from(y))
    }

    /// How far above and below its path the pen leaves ink.
    #[must_use]
    pub fn rise(&self) -> i32 {
        let (a, b) = (self.axis.y * self.along, self.axis.x * self.across);
        round((a * a + b * b).sqrt())
    }

    /// Into the space where the nib is a unit circle.
    fn enter(&self, p: Point) -> Vec2 {
        let p = Vec2::new(f64::from(p.x) + self.slant * f64::from(p.y), f64::from(p.y));
        let left = Vec2::new(-self.axis.y, self.axis.x);
        Vec2::new(p.dot(self.axis) / self.along, p.dot(left) / self.across)
    }

    /// And back out to the page.
    fn leave(&self, p: Vec2, on: bool) -> Node {
        let left = Vec2::new(-self.axis.y, self.axis.x);
        let p = self
            .axis
            .times(p.x * self.along)
            .add(left.times(p.y * self.across));
        Node {
            x: narrow(round(p.x)),
            y: narrow(round(p.y)),
            on,
        }
    }

    fn close(&self, points: &[(Vec2, bool)], out: &mut Vec<Contour>) {
        let mut contour: Contour = Vec::with_capacity(points.len());
        for &(p, on) in points {
            let node = self.leave(p, on);
            if contour.last() != Some(&node) {
                contour.push(node);
            }
        }
        if contour.len() > 1 && contour.first() == contour.last() {
            contour.pop();
        }
        let area = area(&contour);
        if contour.len() < 3 || area == 0 {
            return;
        }
        if area > 0 {
            contour.reverse();
        }
        // An outline starts on a point it passes through.
        if let Some(k) = contour.iter().position(|n| n.on) {
            contour.rotate_left(k);
        }
        out.push(contour);
    }

    /// The nib set down at `at`.
    fn spot(&self, at: Vec2, size: f64, out: &mut Vec<Contour>) {
        // The tangent of an eighth of a turn's half: 22.5 degrees.
        let t = std::f64::consts::SQRT_2 - 1.0;
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let quarter = [
            (Vec2::new(1.0, 0.0), true),
            (Vec2::new(1.0, t), false),
            (Vec2::new(s, s), true),
            (Vec2::new(t, 1.0), false),
        ];
        let mut points = Vec::with_capacity(16);
        let mut turn: fn(Vec2) -> Vec2 = |p| p;
        for k in 0..4 {
            points.extend(
                quarter
                    .iter()
                    .map(|&(p, on)| (at.add(turn(p).times(size)), on)),
            );
            turn = match k {
                0 => |p| Vec2::new(-p.y, p.x),
                1 => |p| Vec2::new(-p.x, -p.y),
                _ => |p| Vec2::new(p.y, -p.x),
            };
        }
        self.close(&points, out);
    }

    fn line(&self, a: Vec2, b: Vec2, out: &mut Vec<Contour>) {
        let Some(n) = b.sub(a).normal() else {
            return;
        };
        let corners = [a.add(n), b.add(n), b.sub(n), a.sub(n)];
        self.close(&corners.map(|p| (p, true)), out);
    }

    fn curve(&self, a: Vec2, c: Vec2, b: Vec2, out: &mut Vec<Contour>) {
        let mut parts = Vec::with_capacity(CUTS);
        let mut rest = (a, c, b);
        for k in 0..CUTS {
            let t = 1.0 / (CUTS - k) as f64;
            let towards = |p: Vec2, q: Vec2| p.add(q.sub(p).times(t));
            let (p, q) = (towards(rest.0, rest.1), towards(rest.1, rest.2));
            let m = towards(p, q);
            parts.push((rest.0, p, m));
            rest = (m, q, rest.2);
        }
        for (k, &(a, c, b)) in parts.iter().enumerate() {
            let chord = b.sub(a);
            let Some(n0) = c.sub(a).normal().or_else(|| chord.normal()) else {
                continue;
            };
            let Some(n1) = b.sub(c).normal().or_else(|| chord.normal()) else {
                continue;
            };
            let bend = 1.0 + n0.dot(n1);
            if bend < 0.2 {
                // It turns back on itself: straight there and back will do.
                self.line(a, c, out);
                self.line(c, b, out);
                self.spot(c, 1.0, out);
                self.spot(b, 1.0, out);
                continue;
            }
            // Where the tangents of the offset curve meet.
            let n = n0.add(n1).times(1.0 / bend);
            let side = |sign: f64| {
                let (p, q, r) = (n0.times(sign), n.times(sign), n1.times(sign));
                (a.add(p), c.add(q), b.add(r))
            };
            let (left, right) = (side(1.0), side(-1.0));
            // In a bend tighter than the nib, the inner side runs backwards.
            // The outer half then does, with the nib set down at each cut.
            let backwards = |s: (Vec2, Vec2, Vec2)| s.2.sub(s.0).dot(chord) <= 0.0;
            let centre = (a, c, b);
            let (l, r) = match (backwards(left), backwards(right)) {
                (true, _) => (centre, right),
                (_, true) => (left, centre),
                _ => (left, right),
            };
            self.close(
                &[
                    (l.0, true),
                    (l.1, false),
                    (l.2, true),
                    (r.2, true),
                    (r.1, false),
                    (r.0, true),
                ],
                out,
            );
            if k + 1 < parts.len() && (backwards(left) || backwards(right)) {
                self.spot(b, 1.0, out);
            }
        }
    }

    fn stroke(&self, s: &Stroke, out: &mut Vec<Contour>) {
        let mut at = self.enter(s.start);
        if s.pieces.is_empty() {
            // A dot is a little heavier than the line.
            self.spot(at, 1.35, out);
            return;
        }
        self.spot(at, 1.0, out);
        for (k, p) in s.pieces.iter().enumerate() {
            let end = self.enter(p.end());
            match *p {
                Piece::Line(_) => self.line(at, end, out),
                Piece::Curve(c, _) => self.curve(at, self.enter(c), end, out),
            }
            // A closed stroke ends where the nib was first set down.
            if k + 1 < s.pieces.len() || !s.closed() {
                self.spot(end, 1.0, out);
            }
            at = end;
        }
    }

    /// The ink of a glyph.
    #[must_use]
    pub fn draw(&self, glyph: &Glyph) -> Vec<Contour> {
        let mut out = Vec::new();
        for s in &glyph.0 {
            match self.nib {
                Nib::Round | Nib::Broad => self.stroke(s, &mut out),
                Nib::Wedge => self.wedges(s, &mut out),
                Nib::Brush | Nib::Knife => self.swelling(s, &mut out),
            }
        }
        out
    }

    /// The ink of a line that ties two letters together, which runs on from
    /// one to the other and so has no ends.
    #[must_use]
    pub fn tie(&self, s: &Stroke) -> Vec<Contour> {
        let mut out = Vec::new();
        if self.nib == Nib::Brush {
            for run in self.runs(s) {
                self.swept(&run, |_| 0.7, &mut out);
            }
        } else {
            self.stroke(s, &mut out);
        }
        out
    }

    /// Each line of a stroke as a wedge: a broad head and a thin tail.
    fn wedges(&self, s: &Stroke, out: &mut Vec<Contour>) {
        let mut a = self.enter(s.start);
        if s.pieces.is_empty() {
            let corners = [(-2.1, 0.0), (1.7, 2.1), (0.7, 0.0), (1.7, -2.1)];
            let corners = corners.map(|(x, y)| (a.add(Vec2::new(x, y)), true));
            self.close(&corners, out);
            return;
        }
        for p in &s.pieces {
            let b = self.enter(p.end());
            if let Some(side) = b.sub(a).normal() {
                let on = Vec2::new(side.y, -side.x);
                let long = b.sub(a).dot(on);
                let at = |x: f64, y: f64| (a.add(on.times(x)).add(side.times(y)), true);
                let neck = f64::min(2.5, long / 2.0);
                let corners = [
                    at(-0.7, -2.1),
                    at(-0.7, 2.1),
                    at(neck, 1.0),
                    at(long, 0.7),
                    at(long, -0.7),
                    at(neck, -1.0),
                ];
                self.close(&corners, out);
            }
            a = b;
        }
    }

    /// The stretches of a stroke between its sharp turns, as points along
    /// them.
    fn runs(&self, s: &Stroke) -> Vec<Vec<Vec2>> {
        /// How many lines stand for a curve, and for a line whose width
        /// changes.
        const CURVE: usize = 8;
        const LINE: usize = 5;
        let mut out: Vec<Vec<Vec2>> = Vec::new();
        let mut at = self.enter(s.start);
        let mut curved = false;
        for p in &s.pieces {
            let (is_curve, end) = (matches!(p, Piece::Curve(..)), self.enter(p.end()));
            let mut run = match out.pop() {
                Some(run) if is_curve && curved => run,
                last => {
                    out.extend(last);
                    vec![at]
                }
            };
            let steps = if is_curve { CURVE } else { LINE };
            for k in 1..=steps {
                let t = k as f64 / steps as f64;
                let to = |a: Vec2, b: Vec2| a.add(b.sub(a).times(t));
                run.push(match *p {
                    Piece::Line(_) => to(at, end),
                    Piece::Curve(c, _) => {
                        let c = self.enter(c);
                        to(to(at, c), to(c, end))
                    }
                });
            }
            out.push(run);
            curved = is_curve;
            at = end;
        }
        out
    }

    /// A line along some points, `half` as wide to each side at each part of
    /// the way.
    fn swept(&self, run: &[Vec2], half: impl Fn(f64) -> f64, out: &mut Vec<Contour>) {
        let last = run.len() - 1;
        let sides: Vec<(Vec2, Vec2)> = (0..=last)
            .map(|k| {
                let (a, b) = (run[k.saturating_sub(1)], run[(k + 1).min(last)]);
                let side = b.sub(a).normal().unwrap_or(Vec2::new(0.0, 0.0));
                let side = side.times(half(k as f64 / last as f64));
                (run[k].add(side), run[k].sub(side))
            })
            .collect();
        for w in sides.windows(2) {
            let corners = [w[0].0, w[1].0, w[1].1, w[0].1];
            self.close(&corners.map(|p| (p, true)), out);
        }
        for (at, t) in [(run[0], 0.0), (run[last], 1.0)] {
            let size = half(t);
            if size > 0.3 {
                self.spot(at, size, out);
            }
        }
    }

    /// The line of a brush, which swells and tapers, or of a knife, which
    /// comes to a point where it is lifted.
    fn swelling(&self, s: &Stroke, out: &mut Vec<Contour>) {
        if s.pieces.is_empty() {
            self.spot(self.enter(s.start), 1.35, out);
            return;
        }
        let runs = self.runs(s);
        let last = runs.len() - 1;
        for (k, run) in runs.iter().enumerate() {
            let (starts, ends) = (k == 0 && !s.closed(), k == last && !s.closed());
            if self.nib == Nib::Knife {
                let taper = |t: f64, lifted: bool| if lifted { t * 6.0 + 0.3 } else { 1.0 };
                let half = |t| taper(t, starts).min(taper(1.0 - t, ends)).min(1.0);
                self.swept(run, half, out);
            } else {
                let how = Swell::of(run, k > 0, ends);
                self.swept(run, |t| how.at(t), out);
            }
        }
    }
}

/// How the width of a line drawn with a brush changes from its start over
/// its middle to its end, as a share of the usual width.
struct Swell {
    widths: [f64; 3],
    /// Whether it is drawn as seen, or was recorded from its other end.
    turned: bool,
}

impl Swell {
    /// `on` says whether the brush was down before this stretch, and `ends`
    /// whether it is lifted after it.
    fn of(run: &[Vec2], on: bool, ends: bool) -> Self {
        let (a, b) = (run[0], run[run.len() - 1]);
        let turned = b.y > a.y + 1.0;
        let (dx, dy) = if turned {
            (a.x - b.x, b.y - a.y)
        } else {
            (b.x - a.x, a.y - b.y)
        };
        let chord = b.sub(a);
        let long = chord.dot(chord);
        let off = |p: &Vec2| {
            let d = p.sub(a);
            (d.x * chord.y - d.y * chord.x).abs()
        };
        let bowed = run.iter().any(|p| off(p) * 4.0 > long);
        // The least that the brush leaves where it is lifted.
        let tip = if ends { 0.15 } else { 0.8 };
        let widths = if bowed {
            [1.15, 0.95, if ends { 0.6 } else { 1.0 }]
        } else if on && ends && turned && long < 40.0 {
            // A flick at the foot of a stroke.
            return Self {
                widths: [1.1, 0.6, 0.1],
                turned: false,
            };
        } else if dy * 3.0 <= dx.abs() {
            [0.85, 0.6, 0.95]
        } else if dx.abs() * 5.0 <= dy {
            [1.35, 1.1, 1.2]
        } else if dx < 0.0 {
            [1.35, 1.05, tip]
        } else {
            [0.5, 1.2, if ends { 1.6 } else { 1.2 }]
        };
        Self { widths, turned }
    }

    fn at(&self, t: f64) -> f64 {
        let t = if self.turned { 1.0 - t } else { t };
        let [a, b, c] = self.widths;
        if t < 0.5 {
            a + (b - a) * t * 2.0
        } else {
            b + (c - b) * (t - 0.5) * 2.0
        }
    }
}

fn round(x: f64) -> i32 {
    x.round() as i32
}

/// A coordinate as fonts store it. No glyph comes near the limits.
fn narrow(x: i32) -> i16 {
    x.clamp(-16_000, 16_000) as i16
}

/// Twice the area inside a contour, positive if it runs counterclockwise.
/// The control points count as corners, which is near enough to tell the
/// direction.
#[must_use]
pub fn area(contour: &[Node]) -> i64 {
    let next = contour.iter().cycle().skip(1);
    contour
        .iter()
        .zip(next)
        .map(|(a, b)| i64::from(a.x) * i64::from(b.y) - i64::from(b.x) * i64::from(a.y))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hand(nib: Nib, slant: u16) -> Hand {
        Hand {
            name: "test".to_owned(),
            nib,
            thickness: 80,
            width: 500,
            slant,
            round: true,
            headline: false,
            cursive: false,
            odd: 0,
            motifs: std::collections::BTreeMap::new(),
        }
    }

    fn draw(nib: Nib, slant: u16, path: &str) -> Vec<Contour> {
        Pen::new(&hand(nib, slant)).draw(&path.parse().expect("a path"))
    }

    fn extent(contours: &[Contour]) -> (i16, i16, i16, i16) {
        let all = || contours.iter().flatten();
        let x = |n: &Node| n.x;
        let y = |n: &Node| n.y;
        (
            all().map(x).min().expect("ink"),
            all().map(x).max().expect("ink"),
            all().map(y).min().expect("ink"),
            all().map(y).max().expect("ink"),
        )
    }

    #[test]
    fn a_line_is_as_thick_as_the_pen() {
        let ink = draw(Nib::Round, 0, "M0 0L0 700");
        assert_eq!(extent(&ink), (-40, 40, -40, 740));
    }

    #[test]
    fn a_brush_is_thick_downwards_and_thin_across() {
        let (l, r, ..) = extent(&draw(Nib::Brush, 0, "M0 0L0 700"));
        let (.., b, t) = extent(&draw(Nib::Brush, 0, "M0 0L700 0"));
        assert!(r - l > 100 && t - b < 80, "{} {}", r - l, t - b);
    }

    #[test]
    fn a_wedge_has_a_head_and_a_tail() {
        let ink = draw(Nib::Wedge, 0, "M0 700L0 0");
        let wide = |at: i16| {
            let near = ink.iter().flatten().filter(|n| (n.y - at).abs() < 40);
            near.map(|n| n.x).max().expect("ink")
        };
        assert!(wide(700) > 2 * wide(0) && wide(0) > 0, "{ink:?}");
    }

    #[test]
    fn a_slanted_hand_leans_right() {
        let upright = extent(&draw(Nib::Round, 0, "M0 0L0 700"));
        let leaning = extent(&draw(Nib::Round, 200, "M0 0L0 700"));
        assert_eq!(leaning.1, upright.1 + 140);
    }

    #[test]
    fn a_dot_is_heavier_than_the_line() {
        assert_eq!(extent(&draw(Nib::Round, 0, "M0 0")), (-54, 54, -54, 54));
    }

    /// All contours run clockwise, so that none cuts a hole in another.
    #[test]
    fn contours_run_one_way() {
        let paths = [
            "M0 700L300 0L600 700",
            "M0 350Q0 700 250 700Q500 700 500 350Q500 0 250 0Q0 0 0 350",
            "M0 0Q20 60 40 0",
            "M0 0Q300 0 10 0",
        ];
        for nib in [Nib::Round, Nib::Broad, Nib::Brush, Nib::Knife, Nib::Wedge] {
            for path in paths {
                for c in draw(nib, 150, path) {
                    assert!(area(&c) < 0, "{nib:?} {path}: {c:?}");
                    assert!(c.first().is_some_and(|n| n.on));
                }
            }
        }
    }
}
