//! Hands: how a tool draws the movements of a component, and the signs one
//! hand makes.
//!
//! A sign is a few movements of the pen (`component.rs`), put together from
//! the motifs a script is fond of. The tool decides what becomes of them: a
//! wedge pressed into clay cannot turn, a knife on wood does not follow the
//! grain, a pen on leaf bends every line a little. All the signs of a script
//! go through one hand, so that they look like one script. A sign too like
//! one already made is changed a little, as writers do, or made anew.

use super::catalogue::{HandData, WritingData};
use super::component::{self, Build, Kind, Move, Sight, Taste};
use super::ink::Legible;
use super::joining::Links;
use super::likeness::Look;
use super::script::{Hand, Nib, Script, ScriptKind, Sign};
use super::stroke::{Bounds, Glyph, MARK_HEIGHT, Piece, Point, Stroke};
use crate::rng::{Probability, Stream};

/// The height of a letter.
pub const LETTER_HEIGHT: i32 = 700;
/// The side of the space of a sign in a script with signs for words, and how
/// far that goes below the line.
pub const SIDE: i32 = 900;
pub const SUNK: i32 = 100;
/// How often to try for a sign unlike all others before taking the most
/// unlike of those tried.
const ATTEMPTS: u32 = 400;
/// How often one that came out like another is changed.
const CHANGES: u32 = 3;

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
    /// Dots over it or under it, which leave room for its neighbours.
    DotOver,
    TwoOver,
    DotUnder,
}

impl Addition {
    /// Those that do for letters that are joined to each other.
    pub const JOINED: [Self; 4] = [Self::DotOver, Self::TwoOver, Self::DotUnder, Self::Bar];
    pub const ALL: [Self; 9] = [
        Self::Tick,
        Self::Dot,
        Self::Underline,
        Self::Bar,
        Self::TwoDots,
        Self::Tail,
        Self::DotOver,
        Self::TwoOver,
        Self::DotUnder,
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
        let centre = i32::midpoint(b.left, b.right);
        let away = thickness * 6 / 5 + 50;
        let half = away * 3 / 5;
        let extra = match self {
            Self::DotOver => vec![Stroke::dot(p(centre, b.top + away))],
            Self::TwoOver => vec![
                Stroke::dot(p(centre - half, b.top + away)),
                Stroke::dot(p(centre + half, b.top + away)),
            ],
            Self::DotUnder => vec![Stroke::dot(p(centre, b.bottom - away))],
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

/// A part of the space of a sign, in font units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Slot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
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

/// Each line of a stroke as a stroke of its own, pressed from the top or
/// from the left.
fn apart(s: Stroke) -> Vec<Stroke> {
    let mut at = s.start;
    if s.pieces.is_empty() {
        return vec![s];
    }
    let pieces = s.pieces.iter();
    pieces
        .map(|p| {
            let start = std::mem::replace(&mut at, p.end());
            let (a, b) = if (at.y, -at.x) > (start.y, -start.x) {
                (at, start)
            } else {
                (start, at)
            };
            Stroke {
                start: a,
                pieces: vec![Piece::Line(b)],
            }
        })
        .collect()
}

impl Hand {
    /// The width of the pen that adds marks to letters, which is finer.
    #[must_use]
    pub const fn mark_pen(&self) -> u16 {
        self.thickness * 3 / 4
    }

    /// What is seen of a glyph beside its strokes: the heads of wedges.
    #[must_use]
    pub fn inked(&self, glyph: &Glyph) -> Glyph {
        let mut out = glyph.clone();
        if self.nib == Nib::Wedge {
            for s in glyph.0.iter().filter(|s| !s.pieces.is_empty()) {
                let (a, b) = (s.start, s.pieces[0].end());
                let long = (b.x - a.x).abs().max((b.y - a.y).abs()).max(1);
                let half = i32::from(self.thickness) * 3 / 5;
                let (x, y) = ((a.y - b.y) * half / long, (b.x - a.x) * half / long);
                out.0.push(Stroke {
                    start: Point::new(a.x + x, a.y + y),
                    pieces: vec![Piece::Line(Point::new(a.x - x, a.y - y))],
                });
            }
        }
        out
    }

    /// Whether a glyph is clear in this hand, joined to others if letters
    /// are.
    #[must_use]
    pub fn clear(&self, legible: &Legible, glyph: &Glyph) -> bool {
        let pen = i32::from(self.thickness);
        legible.clear(&self.inked(glyph), pen)
            && (!self.cursive || legible.clear(&Links::of(glyph).tied(glyph, pen), pen))
    }
}

impl Hand {
    /// Whether a sign of a script is clear in this hand.
    #[must_use]
    pub fn reads(&self, legible: &Legible, sign: &Sign) -> bool {
        if sign.mark.is_some() {
            let pen = i32::from(self.mark_pen());
            return legible.clear_mark(&self.inked(&sign.glyph), pen);
        }
        let pen = i32::from(self.thickness);
        let legible = legible.of_parts(sign.role.parts());
        legible.clear(&self.inked(&sign.glyph), pen)
    }

    /// Whether a sign may be drawn in another shape: it stays clear, if it
    /// was, and does not come apart.
    #[must_use]
    pub fn keeps(&self, legible: &Legible, sign: &Sign, after: &Glyph) -> bool {
        let pen = if sign.mark.is_some() {
            self.mark_pen()
        } else {
            self.thickness
        };
        let pen = i32::from(pen);
        let (before, after) = (self.inked(&sign.glyph), self.inked(after));
        let legible = legible.of_parts(sign.role.parts());
        legible.keeps((&before, pen), (&after, pen))
    }
}

/// The signs that a new one must be unlike.
#[derive(Default)]
pub struct Taken {
    /// Each by itself, and joined to others if letters are.
    looks: Vec<(Look, Option<Look>)>,
    /// What those made in the same go were made of.
    made: Vec<Vec<Move>>,
    /// Those of them that are simple enough to compare.
    sights: Vec<Sight>,
}

impl Taken {
    /// The signs of a script but its marks.
    #[must_use]
    pub fn of(script: &Script) -> Self {
        let mut out = Self::default();
        for s in script.signs.iter().filter(|s| s.mark.is_none()) {
            out.add(&script.hand, &s.glyph);
        }
        out
    }

    fn pair(hand: &Hand, glyph: &Glyph) -> (Look, Option<Look>) {
        let tied = || Links::of(glyph).tied(glyph, i32::from(hand.thickness));
        (
            Look::of(glyph),
            hand.cursive.then(tied).map(|g| Look::of(&g)),
        )
    }

    pub fn add(&mut self, hand: &Hand, glyph: &Glyph) {
        self.looks.push(Self::pair(hand, glyph));
    }

    /// The components of the signs made since it was empty, in order.
    pub(super) fn made(&self) -> &[Vec<Move>] {
        &self.made
    }

    /// Whether a glyph is at least so unlike every sign.
    #[must_use]
    pub fn is_apart(&self, hand: &Hand, glyph: &Glyph, least: u32) -> bool {
        let (bare, tied) = Self::pair(hand, glyph);
        self.looks.iter().all(|(b, t)| {
            let far = |a: &Look, b: &Look| a.distance_to(b, least) >= least;
            far(b, &bare) && t.as_ref().zip(tied.as_ref()).is_none_or(|(a, b)| far(a, b))
        })
    }

    /// How unlike the sign most like it a glyph is.
    #[must_use]
    pub fn apart(&self, hand: &Hand, glyph: &Glyph) -> u32 {
        let (bare, tied) = Self::pair(hand, glyph);
        self.looks.iter().fold(u32::MAX, |least, (b, t)| {
            let least = least.min(b.distance_to(&bare, least));
            let tied = t.as_ref().zip(tied.as_ref());
            tied.map_or(least, |(a, b)| least.min(a.distance_to(b, least)))
        })
    }
}

/// What the signs of a script are like as wholes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Letters(Build),
    /// There are more of these, so that they have more strokes.
    Syllables,
    /// Square, to hold many strokes.
    Squares,
}

/// Draws signs in one hand.
pub struct Artist<'a> {
    pub(super) data: &'a WritingData,
    pub(super) style: &'a HandData,
    pub(super) hand: &'a Hand,
    form: Form,
}

/// A try at a sign: what it is made of, and drawn.
type Try = (Vec<Move>, Glyph);

impl<'a> Artist<'a> {
    #[must_use]
    pub fn new(data: &'a WritingData, script: &'a Script) -> Self {
        let hand = &script.hand;
        let style = data.hands.iter().find(|h| h.name == hand.name);
        Self {
            data,
            // The data has at least one hand; a record's names come from it.
            style: style.unwrap_or(&data.hands[0]),
            hand,
            form: match script.kind {
                _ if script.logograms => Form::Squares,
                ScriptKind::Syllabary => Form::Syllables,
                _ if hand.cursive => Form::Letters(Build::Varied),
                _ => Form::Letters(Build::Even),
            },
        }
    }

    pub(super) fn pen(&self) -> i32 {
        i32::from(self.hand.thickness)
    }

    /// From the middle of one stroke to that of the next, with white between
    /// them that can be seen.
    fn between(&self, pen: i32) -> i32 {
        pen + self.data.shapes.legible.opening(pen)
    }

    /// Whether a glyph is clear in this hand.
    #[must_use]
    pub fn clear(&self, glyph: &Glyph) -> bool {
        self.hand.clear(&self.data.shapes.legible, glyph)
    }

    /// Some movements drawn in a part of a sign.
    #[must_use]
    pub fn draw(&self, moves: &[Move], slot: Slot) -> Glyph {
        // Round shapes are not stretched to fill a space.
        let slot = if self.form == Form::Squares && self.hand.odd >= 50 {
            slot.in_shape()
        } else {
            slot
        };
        // Strokes that rise need room for it.
        let rise = i32::from(self.style.rise);
        let climb = (slot.w * rise / 100).min(slot.h / 3);
        let h = slot.h - climb;
        // In twenty-fourths of a twelfth, for the places within a shape.
        let at = |(x, y): (i32, i32)| {
            let dx = x * slot.w / 288;
            Point::new(
                slot.x + dx,
                slot.y + y * h / 288 + climb * dx / slot.w.max(1),
            )
        };
        let strokes = moves.iter().map(|m| self.stroke(*m, at));
        Glyph(if self.hand.nib == Nib::Wedge {
            strokes.flat_map(apart).collect()
        } else {
            strokes.collect()
        })
    }

    /// The stroke of a movement. `fine` finds a place given in
    /// twenty-fourths of a twelfth of the space.
    fn stroke(&self, m: Move, fine: impl Fn((i32, i32)) -> Point) -> Stroke {
        let (from, to) = (m.a, m.b);
        let at = |(x, y): (i32, i32)| fine((x * 24, y * 24));
        let (a, b) = (at(from), at(to));
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        // A brush bends its slanting strokes, but not those down and across.
        let round = self.hand.round;
        let soft = round || self.hand.nib == Nib::Brush;
        let pt = Point::new;
        let line = Piece::Line;
        let mut start = a;
        let pieces = match m.kind {
            Kind::Across if round => vec![Piece::Curve(pt(a.x + dx / 2, a.y + dx / 12), b)],
            Kind::Down if round => vec![Piece::Curve(pt(a.x + dy / 14, a.y + dy / 2), b)],
            Kind::Across | Kind::Down => vec![line(b)],
            Kind::Hook => {
                let flick = (self.pen() * 9 / 5).min(-dy / 3);
                if round {
                    vec![
                        line(pt(b.x, b.y + flick)),
                        Piece::Curve(b, pt(b.x - flick * 5 / 4, b.y + flick / 6)),
                    ]
                } else if soft {
                    vec![line(b), line(pt(b.x - flick, b.y + flick * 3 / 4))]
                } else {
                    vec![line(b)]
                }
            }
            Kind::FallLeft if soft => {
                vec![Piece::Curve(pt(a.x + dx / 6, a.y + dy * 13 / 20), b)]
            }
            Kind::FallRight if soft => {
                vec![Piece::Curve(pt(a.x + dx * 3 / 10, a.y + dy * 7 / 10), b)]
            }
            Kind::FallLeft | Kind::FallRight => vec![line(b)],
            Kind::BowLeft | Kind::BowRight => {
                let middle = i32::midpoint(from.1, to.1);
                let (far, foot) = (at((to.0, middle)), at((from.0, to.1)));
                if soft {
                    vec![Piece::Curve(at((to.0, from.1)), far), Piece::Curve(b, foot)]
                } else {
                    vec![line(far), line(foot)]
                }
            }
            Kind::Ring => {
                let half = |a: i32, b: i32| (a + b) * 12;
                let (mx, my) = (half(from.0, to.0), half(from.1, to.1));
                let (top, left) = (fine((mx, from.1 * 24)), fine((from.0 * 24, my)));
                let (foot, right) = (fine((mx, to.1 * 24)), fine((to.0 * 24, my)));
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
            Kind::Dot => vec![],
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
                let bend = if m.kind == Kind::Turn {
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
        Stroke { start, pieces }
    }

    fn taste(&self) -> Taste<'_> {
        Taste {
            motifs: &self.hand.motifs,
            odd: Probability::percent(u32::from(self.hand.odd)),
        }
    }

    const fn build(&self) -> Build {
        match self.form {
            Form::Letters(b) => b,
            _ => Build::Even,
        }
    }

    /// The whole space of a sign.
    pub(super) const fn full(&self) -> Slot {
        match self.form {
            Form::Squares => Slot {
                x: 0,
                y: -SUNK,
                w: SIDE,
                h: SIDE,
            },
            _ => Slot {
                x: 0,
                y: 0,
                w: self.hand.width as i32,
                h: LETTER_HEIGHT,
            },
        }
    }

    /// What a sign may be made of.
    fn grow(&self, rng: &mut Stream) -> Vec<Move> {
        let long = match self.form {
            Form::Letters(_) => false,
            Form::Syllables => rng.index(2) == 0,
            Form::Squares => true,
        };
        if long {
            component::grow(&self.taste(), rng)
        } else {
            component::letter(&self.taste(), self.build(), rng)
        }
    }

    /// How many movements a sign may have; `attempt` counts those tried, as
    /// simple signs are used up.
    const fn strokes(&self, attempt: u32) -> std::ops::RangeInclusive<usize> {
        let more = (attempt / 100) as usize;
        match self.form {
            Form::Letters(_) => 1..=4 + more,
            Form::Syllables => 1..=5 + more,
            Form::Squares => 2..=component::MOST,
        }
    }

    /// Makes signs until one is clear and unlike all in `taken`, to which it
    /// is added. Failing that, takes one that is only unlike them, or else
    /// the most unlike of those it made.
    #[must_use]
    pub fn sign(&self, taken: &mut Taken, rng: &mut Stream) -> Glyph {
        let least = self.data.shapes.min_distance;
        let (mut unclear, mut best): (Option<Try>, Option<(u32, Try)>) = (None, None);
        let mut found = None;
        'tries: for attempt in 0..ATTEMPTS {
            let mut moves = self.grow(rng);
            let mut slot = self.full();
            if self.form != Form::Squares {
                slot.w =
                    slot.w * rng.choose(&[70, 85, 100, 100, 115]).copied().unwrap_or(100) / 100;
            }
            for change in 0..=CHANGES {
                if change > 0 {
                    moves =
                        component::altered(&moves, self.build(), &self.data.shapes.altered, rng);
                }
                if !self.strokes(attempt).contains(&component::strokes(&moves)) {
                    continue 'tries;
                }
                let glyph = self.draw(&moves, slot).settled();
                let apart = taken.apart(self.hand, &glyph);
                let sight = Sight::of(&moves);
                let near = |s: &Sight| s.is_like(&sight, self.data.shapes.min_moves);
                let unlike = apart >= least && !taken.sights.iter().any(near);
                if unlike && self.clear(&glyph) {
                    found = Some((moves, glyph));
                    break 'tries;
                }
                if apart >= least {
                    unclear.get_or_insert_with(|| (moves.clone(), glyph));
                } else if best.as_ref().is_none_or(|(b, _)| apart > *b) {
                    best = Some((apart, (moves.clone(), glyph)));
                }
            }
        }
        let (moves, glyph) = found
            .or(unclear)
            .or(best.map(|(_, t)| t))
            .unwrap_or_default();
        taken.add(self.hand, &glyph);
        if component::strokes(&moves) <= component::MOST {
            taken.sights.push(Sight::of(&moves));
        }
        taken.made.push(moves);
        glyph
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
        let gap = self.between(self.pen()).max(150);
        let count = |n: u32| 0..i32::try_from(n).unwrap_or(0);
        let foot = if fives > 0 { LETTER_HEIGHT - 250 } else { 0 };
        let one = |k: i32| {
            if lying {
                let y = LETTER_HEIGHT / 2 - k * gap;
                [Point::new(0, y), Point::new(i32::from(self.hand.width), y)]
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

    /// Makes small signs until one is clear and unlike all others, or else
    /// takes the most unlike.
    fn small(
        &self,
        apart: impl Fn(&Glyph) -> u32,
        clear: impl Fn(&Glyph) -> bool,
        mut draw: impl FnMut() -> Glyph,
    ) -> Glyph {
        let mut best: Option<((bool, u32), Glyph)> = None;
        for _ in 0..ATTEMPTS {
            let glyph = draw();
            let (far, clear) = (apart(&glyph).min(self.least()), clear(&glyph));
            // One unlike the others is wanted more than a clear one.
            let rank = (far > 0 && clear, far);
            if clear && far == self.least() {
                return glyph;
            }
            if best.as_ref().is_none_or(|(b, _)| rank > *b) {
                best = Some((rank, glyph));
            }
        }
        best.map(|b| b.1).unwrap_or_default()
    }

    /// A sign that divides text, such as a dot or a bar.
    #[must_use]
    pub fn point(&self, taken: &Taken, rng: &mut Stream) -> Glyph {
        let slot = Slot {
            x: 0,
            y: 0,
            w: 3 * self.between(self.pen()).max(100),
            h: LETTER_HEIGHT,
        };
        self.small(
            |g| taken.apart(self.hand, g),
            |g| self.clear(g),
            || self.draw(&component::point(rng), slot).settled(),
        )
    }

    /// A mark to set above or below letters, unlike those in `taken`. It is
    /// drawn around the place where it is attached.
    #[must_use]
    pub fn mark(&self, above: bool, taken: &[Look], rng: &mut Stream) -> Glyph {
        let pen = i32::from(self.hand.mark_pen());
        let (w, h) = (150.max(pen + 90), MARK_HEIGHT.max(pen + 70));
        let slot = Slot {
            x: -w / 2,
            y: if above { 0 } else { -h },
            w,
            h,
        };
        let apart = |g: &Glyph| {
            let look = Look::of_mark(g);
            let each = taken.iter().map(|t| t.distance(&look));
            each.min().unwrap_or(u32::MAX)
        };
        let clear = |g: &Glyph| {
            self.data
                .shapes
                .legible
                .clear_mark(&self.hand.inked(g), pen)
        };
        self.small(apart, clear, || self.draw(&component::mark(rng), slot))
    }
}
