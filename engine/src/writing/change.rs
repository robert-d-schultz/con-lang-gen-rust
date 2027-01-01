//! How scripts change as they are handed down: signs are redrawn one at a
//! time, and now and then the whole hand changes. Everything here is a
//! function of the signs and what was drawn, so the log of a branch can be
//! run again.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{Change as Rates, HandData};
use super::hand::LETTER_HEIGHT;
use super::ink::Legible;
use super::likeness::Look;
use super::script::Naming;
use super::script::NumberSystem;
use super::script::{
    Direction, Division, Hand, Nib, Placement, Role, Script, ScriptKind, Sign, SignId,
};
use super::stroke::{Glyph, Piece, Point, Stroke};
use crate::phonology::segment::Segment;
use crate::rng::Stream;

/// How far an end of a stroke moves when it is moved or drawn out.
const STEP: i32 = 110;

/// How one sign came to be redrawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Redrawing {
    /// Its smallest stroke was left out.
    DropStroke,
    /// Two strokes that met became one movement of the pen.
    JoinStrokes,
    /// A stroke with corners was rounded off, or a curve got corners.
    Bend,
    /// An end of a stroke moved.
    MoveEnd,
    /// A stroke was drawn out above or below the line.
    Lengthen,
    /// A stroke was cut short.
    Shorten,
    /// It was turned round.
    Mirror,
}

/// A change of the whole hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HandChange {
    /// Corners became curves, as when carving gives way to ink.
    Rounded,
    /// Curves became corners, as when letters are cut in stone or wood.
    Straightened,
    Slant {
        to: u16,
    },
    Pen {
        nib: Nib,
        thickness: u16,
    },
    Headline {
        on: bool,
    },
    /// The letters of a word came to be joined, or to stand apart.
    Cursive {
        on: bool,
    },
}

/// One thing that happened to a script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Hand {
        how: HandChange,
        /// Signs left as they were, since the change would have made them
        /// like another, or hard to read.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        spared: Vec<SignId>,
    },
    Redrawn {
        sign: SignId,
        how: Redrawing,
        before: Glyph,
        after: Glyph,
    },
    /// Signs were made for a sound that had none, from those of another
    /// where `model` is given.
    NewLetter {
        sound: Segment,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<Segment>,
        signs: Vec<SignId>,
    },
    /// A sound that had no letter came to be written with those of two
    /// others.
    Digraph {
        sound: Segment,
        letters: [Segment; 2],
    },
    /// Two letters came to be drawn as one where they stand together, or
    /// ceased to be.
    Ligature { signs: [SignId; 2], used: bool },
    /// The signs of a sound the language lacked were given to another.
    Reassigned {
        from: Segment,
        to: Segment,
        signs: Vec<SignId>,
    },
    /// The signs of a sound went out of use.
    Dropped { sound: Segment },
    /// A sound is no longer written with two letters, which serve on by
    /// themselves.
    PairDropped {
        sound: Segment,
        letters: [Segment; 2],
    },
    /// A mark for a feature or a tone went out of use.
    MarkDropped { mark: Role },
    /// Words came to be spelled as they were then said.
    Reform,
    /// The lines came to run the other way, and the signs were turned round
    /// with them.
    Turned {
        to: Direction,
        /// Signs left as they were, since they would have become like
        /// another.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        spared: Vec<SignId>,
    },
    /// Words came to be divided in another way. `sign` is the divider, if
    /// one was made.
    Division {
        from: Division,
        to: Division,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sign: Option<SignId>,
    },
    /// A mark for the end of a sentence or a text came into use, or went out
    /// of it.
    Stop {
        role: Role,
        sign: SignId,
        used: bool,
    },
    /// The letters came to be called by other names.
    Named { to: Naming },
    /// Signs for the kind of meaning came into use, or, without a place for
    /// them, went out of it.
    Determinatives {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placement: Option<Placement>,
        signs: Vec<SignId>,
    },
    /// Numbers came to be written in another way, or, without a system, in
    /// words only.
    Numbers {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        system: Option<NumberSystem>,
        /// The language it was learned from.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        /// The signs made or taken over for it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        signs: Vec<SignId>,
    },
}

impl Change {
    /// Signs for numbers went out of use.
    pub(super) const fn no_numbers() -> Self {
        Self::Numbers {
            system: None,
            from: None,
            signs: Vec::new(),
        }
    }
}

/// A change of a script, with its date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ScriptChange {
    pub date_bp: u32,
    pub change: Change,
}

fn drop_stroke(g: &Glyph) -> Option<Glyph> {
    if g.0.len() < 2 {
        return None;
    }
    let (k, _) = g.0.iter().enumerate().min_by_key(|(_, s)| s.length())?;
    let mut strokes = g.0.clone();
    strokes.remove(k);
    Some(Glyph(strokes))
}

fn join_strokes(g: &Glyph, round: bool) -> Option<Glyph> {
    let open = |s: &Stroke| !s.pieces.is_empty() && !s.closed();
    for i in 0..g.0.len() {
        for j in 0..g.0.len() {
            let (a, b) = (&g.0[i], &g.0[j]);
            if i == j || !open(a) || !open(b) {
                continue;
            }
            // Turn either stroke so that the first ends where the second
            // begins.
            let turned = [
                (a.clone(), b.clone()),
                (a.reversed(), b.clone()),
                (a.clone(), b.reversed()),
            ];
            let Some((mut one, two)) = turned.into_iter().find(|(x, y)| x.end() == y.start) else {
                continue;
            };
            one.pieces.extend(two.pieces);
            if round {
                one = one.rounded();
            }
            let mut strokes = g.0.clone();
            strokes[i.min(j)] = one;
            strokes.remove(i.max(j));
            return Some(Glyph(strokes));
        }
    }
    None
}

/// The glyph with stroke `k` replaced.
fn with(g: &Glyph, k: usize, s: Stroke) -> Glyph {
    let mut strokes = g.0.clone();
    strokes[k] = s;
    Glyph(strokes)
}

/// A stroke with its last end elsewhere.
fn ending(s: &Stroke, to: Point) -> Stroke {
    let mut s = s.clone();
    if let Some(last) = s.pieces.last_mut() {
        *last = match *last {
            Piece::Line(_) => Piece::Line(to),
            Piece::Curve(c, _) => Piece::Curve(c, to),
        };
    }
    s
}

/// Where a stroke was before its last piece.
fn before_end(s: &Stroke) -> Point {
    let n = s.pieces.len();
    n.checked_sub(2)
        .and_then(|k| s.pieces.get(k))
        .map_or(s.start, |p| p.end())
}

/// Redraws a glyph in one way. `None` if that way does not apply to it.
fn redraw(how: Redrawing, g: &Glyph, round: bool, rng: &mut Stream) -> Option<Glyph> {
    match how {
        Redrawing::DropStroke => return drop_stroke(g),
        Redrawing::JoinStrokes => return join_strokes(g, round),
        Redrawing::Mirror => return Some(mirrored(g)),
        _ => {}
    }
    let k = rng.index(g.0.len());
    let s = g.0.get(k)?;
    if s.pieces.is_empty() {
        return None;
    }
    if how == Redrawing::Bend {
        let rounded = s.rounded();
        let bent = if rounded == *s {
            s.straightened()
        } else {
            rounded
        };
        return Some(with(g, k, bent));
    }
    if s.closed() {
        return None;
    }
    // Either end may be the one that changes.
    let s = if rng.index(2) == 0 {
        s.clone()
    } else {
        s.reversed()
    };
    let end = s.end();
    let to = match how {
        Redrawing::MoveEnd => {
            let steps = [(STEP, 0), (-STEP, 0), (0, STEP), (0, -STEP)];
            let (dx, dy) = *rng.choose(&steps)?;
            Point::new(end.x + dx, end.y + dy)
        }
        Redrawing::Lengthen => match end.y {
            0 => Point::new(end.x, -STEP * 2),
            LETTER_HEIGHT => Point::new(end.x, LETTER_HEIGHT + STEP),
            _ => return None,
        },
        _ => end.towards(before_end(&s), 1, 2),
    };
    // The limits keep lines of text apart.
    if !(-2 * STEP..=LETTER_HEIGHT + STEP).contains(&to.y) || to == before_end(&s) {
        return None;
    }
    Some(with(g, k, ending(&s, to)).settled())
}

/// How much a hand saves on strokes, in percent of one that lifts its tool
/// after each.
const fn fluency(rates: &Rates, hand: &Hand) -> u32 {
    if hand.nib.is_straight() {
        100
    } else if hand.cursive {
        rates.fluent_cursive
    } else {
        rates.fluent_ink
    }
}

/// Draws a way to redraw a glyph, and the result. `others` are the signs it
/// must stay unlike.
pub fn redrawn(
    rates: &Rates,
    g: &Glyph,
    others: &[&Look],
    least: u32,
    hand: &Hand,
    rng: &mut Stream,
) -> Option<(Redrawing, Glyph)> {
    let speed = fluency(rates, hand);
    let ways = [
        (Redrawing::DropStroke, rates.drop_stroke * speed / 100),
        (Redrawing::JoinStrokes, rates.join_strokes * speed / 100),
        (Redrawing::Bend, rates.bend),
        (Redrawing::MoveEnd, rates.move_end),
        (Redrawing::Lengthen, rates.lengthen),
        (Redrawing::Shorten, rates.shorten),
        (Redrawing::Mirror, rates.mirror),
    ];
    let &(how, _) = rng.choose_weighted(&ways, |w| w.1)?;
    let after = redraw(how, g, hand.round, rng)?;
    let look = Look::of(&after);
    let distinct = others.iter().all(|o| o.distance_to(&look, least) >= least);
    let shows = !look.passes_for(&Look::of(g));
    (shows && distinct).then_some((how, after))
}

/// Draws a new pen for a script, among those that `able` accepts.
fn new_pen(
    hands: &[HandData],
    script: &Script,
    able: impl Fn(&HandData) -> bool,
    rng: &mut Stream,
) -> Option<HandChange> {
    let pen = rng.choose_weighted(hands, |h| if able(h) { h.weight } else { 0 })?;
    let [lo, hi] = if script.logograms {
        pen.fine
    } else {
        pen.thickness
    };
    Some(HandChange::Pen {
        nib: pen.nib,
        thickness: u16::try_from(rng.range_inclusive(lo, hi)).unwrap_or(script.hand.thickness),
    })
}

/// Draws the pen or brush with which a script comes to be written that was
/// cut or pressed till then.
pub fn taken_to_ink(hands: &[HandData], script: &Script, rng: &mut Stream) -> Option<HandChange> {
    new_pen(hands, script, |h| !h.nib.is_straight(), rng)
}

/// Draws a change of the whole hand that would change it. Once `inked`, no
/// script takes up a knife.
pub fn hand_change(
    rates: &Rates,
    hands: &[HandData],
    script: &Script,
    inked: bool,
    rng: &mut Stream,
) -> Option<HandChange> {
    let hand = &script.hand;
    let when = |yes: bool, weight: u32| if yes { weight } else { 0 };
    let straight = hand.nib.is_straight();
    // Joining tells words apart only where something else does not have to.
    let joins = matches!(script.kind, ScriptKind::Alphabet | ScriptKind::Abjad)
        && script.division != Division::None
        && !straight
        && !hand.headline;
    let ways = [
        when(!hand.round && !straight, rates.rounded),
        when(hand.round, rates.straightened),
        rates.slant,
        rates.pen,
        when(!hand.cursive && !script.logograms, rates.headline),
        when(hand.cursive || joins, rates.cursive),
    ];
    let change = match rng.weighted_index(&ways)? {
        0 => HandChange::Rounded,
        1 => HandChange::Straightened,
        2 => HandChange::Slant {
            to: u16::try_from(rng.range_inclusive(0, 4) * 45).unwrap_or(0),
        },
        3 => {
            // Clay is not gone back to, and a knife cuts no curves.
            let able = |h: &HandData| {
                let cuts = !(inked || hand.round || hand.cursive);
                h.nib != Nib::Wedge && (cuts || !h.nib.is_straight())
            };
            new_pen(hands, script, able, rng)?
        }
        4 => HandChange::Headline { on: !hand.headline },
        _ => HandChange::Cursive { on: !hand.cursive },
    };
    let mut after = hand.clone();
    turn(&mut after, change);
    (after != *hand).then_some(change)
}

/// Changes what is recorded of a hand.
fn turn(hand: &mut Hand, how: HandChange) {
    match how {
        HandChange::Rounded => hand.round = true,
        HandChange::Straightened => hand.round = false,
        HandChange::Slant { to } => hand.slant = to,
        HandChange::Pen { nib, thickness } => (hand.nib, hand.thickness) = (nib, thickness),
        HandChange::Headline { on } => hand.headline = on,
        HandChange::Cursive { on } => hand.cursive = on,
    }
}

/// What a change of the hand makes of a glyph.
#[must_use]
pub fn restyled(how: HandChange, g: &Glyph) -> Glyph {
    match how {
        HandChange::Rounded => g.rounded(),
        HandChange::Straightened => g.straightened(),
        _ => g.clone(),
    }
}

/// Changes every sign by `redraw`, sparing those that would become too like
/// another, and those `keeps` rejects, given the sign and its new shape.
/// Returns the spared ones.
fn change_all(
    signs: &mut [Sign],
    redraw: impl Fn(&Sign) -> Glyph,
    keeps: impl Fn(&Sign, &Glyph) -> bool,
) -> Vec<SignId> {
    let mut looks: Vec<Look> = signs.iter().map(Sign::look).collect();
    let mut spared = Vec::new();
    for k in 0..signs.len() {
        let after = redraw(&signs[k]);
        if after == signs[k].glyph {
            continue;
        }
        let look = if signs[k].mark.is_some() {
            Look::of_mark(&after)
        } else {
            Look::of(&after)
        };
        let clash = looks
            .iter()
            .enumerate()
            .any(|(j, l)| j != k && signs[j].mark == signs[k].mark && l.distance_to(&look, 2) < 2);
        if clash || !keeps(&signs[k], &after) {
            spared.push(signs[k].id);
        } else {
            signs[k].glyph = after;
            looks[k] = look;
        }
    }
    spared
}

/// Changes the hand and every sign it draws, sparing those that would
/// become too like another or hard to read. Returns the spared ones.
pub fn change_hand(
    hand: &mut Hand,
    signs: &mut [Sign],
    how: HandChange,
    legible: &Legible,
) -> Vec<SignId> {
    turn(hand, how);
    let keeps = |s: &Sign, after: &Glyph| hand.keeps(legible, s, after);
    change_all(signs, |s| restyled(how, &s.glyph), keeps)
}

/// A change of the hand as the signs allow it: a new pen is no thicker than
/// they can bear without running together. `None` if nothing is left of it.
#[must_use]
pub fn fitting(
    how: HandChange,
    hand: &Hand,
    signs: &[Sign],
    legible: &Legible,
) -> Option<HandChange> {
    /// How much finer a pen is tried next.
    const FINER: usize = 6;
    let HandChange::Pen { nib, thickness } = how else {
        return Some(how);
    };
    let with = |nib, thickness| Hand {
        nib,
        thickness,
        ..hand.clone()
    };
    let clear: Vec<&Sign> = signs.iter().filter(|s| hand.reads(legible, s)).collect();
    let bears = |t: u16| {
        let hand = with(nib, t);
        clear.iter().all(|s| hand.reads(legible, s))
    };
    let thickness = (hand.thickness + 1..=thickness)
        .rev()
        .step_by(FINER)
        .find(|&t| bears(t))
        .unwrap_or(thickness.min(hand.thickness));
    ((nib, thickness) != (hand.nib, hand.thickness)).then_some(HandChange::Pen { nib, thickness })
}

/// A sign's shape turned round.
#[must_use]
pub fn mirrored(g: &Glyph) -> Glyph {
    g.map(|p| Point::new(-p.x, p.y)).settled()
}

/// Turns every sign round but the marks, as when lines come to run the
/// other way. Returns those spared.
pub fn turn_round(signs: &mut [Sign]) -> Vec<SignId> {
    let turned = |s: &Sign| {
        if s.mark.is_some() {
            s.glyph.clone()
        } else {
            mirrored(&s.glyph)
        }
    };
    // A sign is as clear turned round.
    change_all(signs, turned, |_, _| true)
}

/// Two letters drawn as one, the first before the second in the direction of
/// the line: close together, with white between them, and joined where they
/// come nearest.
#[must_use]
pub fn joined(first: &Glyph, second: &Glyph, direction: Direction, thickness: u16) -> Glyph {
    /// The white between the two.
    const GAP: i32 = 60;
    let gap = GAP + i32::from(thickness);
    let (left, right) = match direction {
        Direction::LeftToRight => (first, second),
        Direction::RightToLeft => (second, first),
    };
    let left = left.settled();
    let edge = left.bounds().map_or(0, |b| b.right);
    let right = right.settled().map(|p| Point::new(p.x + edge + gap, p.y));
    // The places the strokes pass through, not the corners of their curves.
    let places = |g: &Glyph| -> Vec<Point> {
        let of = |s: &Stroke| -> Vec<Point> {
            let ends = s.pieces.iter().map(|p| p.end());
            std::iter::once(s.start).chain(ends).collect()
        };
        g.0.iter().flat_map(of).collect()
    };
    let (from, to) = (places(&left), places(&right));
    let pairs = from
        .iter()
        .flat_map(|p| to.iter().map(move |q| (*p, *q)))
        .min_by_key(|(p, q)| (3 * (q.x - p.x) + (q.y - p.y).abs(), *p, *q));
    let bar = pairs.map(|(p, q)| Stroke::through(&[p, q], false, 0));
    Glyph(left.0.into_iter().chain(right.0).chain(bar).collect())
}

/// The form of a letter at the end of a word: its last downstroke swept
/// below the line, back under the word.
#[must_use]
pub fn final_form(g: &Glyph, round: bool, direction: Direction) -> Glyph {
    if direction == Direction::RightToLeft {
        let turned = |g: &Glyph| g.map(|p| Point::new(-p.x, p.y));
        return turned(&final_form(&turned(g), round, Direction::LeftToRight));
    }
    let from = g.foot().unwrap_or(Point::new(0, 0));
    let sweep = [
        from,
        Point::new(from.x, from.y.min(0) - 190),
        Point::new(from.x - 210, from.y.min(0) - 190),
    ];
    let sweep = Stroke::through(&sweep, false, LETTER_HEIGHT);
    let sweep = if round { sweep.rounded() } else { sweep };
    Glyph(g.0.iter().cloned().chain([sweep]).collect())
}
