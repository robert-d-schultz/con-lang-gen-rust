//! What a glyph looks like once the pen has a width: whether its loops stay
//! open and its strokes apart, or it runs together into a scribble.
//!
//! The strokes are swept with a round pen on a fine grid of bits, and the
//! white between them is measured. The publisher's nibs are not all round,
//! but near enough for this. Everything is integer arithmetic, since the
//! answer decides which glyphs a script gets.

use serde::Deserialize;

use super::stroke::Glyph;

/// The side of a cell, in font units.
const CELL: i32 = 10;
const ROWS: usize = 150;
/// What the lowest row and the first column stand for: room for the pen on
/// every side of a glyph.
const FLOOR: i32 = -400;
const MARGIN: i32 = 150;

/// A set of cells, a row to a number.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Bitmap([u128; ROWS]);

/// How far a disc reaches sideways, in cells, on its middle row and on each
/// row above it.
fn disc(radius: i32) -> Vec<u32> {
    let reach = |dy: i32| {
        let rest = radius * radius - dy * dy * CELL * CELL;
        let units = u32::try_from(rest).ok()?.isqrt();
        Some((units + CELL.unsigned_abs() / 2) / CELL.unsigned_abs())
    };
    (0..).map_while(reach).collect()
}

/// A row with every cell drawn out by `reach` to both sides.
fn widened(mut row: u128, reach: u32) -> u128 {
    let mut done = 0;
    // What is drawn out already is drawn out again, so that this takes few
    // steps.
    while done < reach && row != u128::MAX {
        let by = (2 * done + 1).min(reach - done);
        row |= row << by | row >> by;
        done += by;
    }
    row
}

/// The cells of `free` that hang together with one of `row`, which is part of
/// it.
fn spread(mut row: u128, mut free: u128) -> u128 {
    let mut left = free;
    // Each step goes twice as far as all before it. `free` and `left` are
    // the cells with nothing but free ones for so far beside them.
    let mut by = 1;
    let mut to_left = row;
    while by < u128::BITS {
        row |= free & (row >> by);
        free &= free >> by;
        to_left |= left & (to_left << by);
        left &= left << by;
        by *= 2;
    }
    row | to_left
}

impl Bitmap {
    const EMPTY: Self = Self([0; ROWS]);

    fn zip(&self, other: &Self, f: impl Fn(u128, u128) -> u128) -> Self {
        Self(std::array::from_fn(|k| f(self.0[k], other.0[k])))
    }

    fn not(&self) -> Self {
        Self(self.0.map(|r| !r))
    }

    /// The cells of this set that are not in the other.
    fn without(&self, other: &Self) -> Self {
        self.zip(other, |a, b| a & !b)
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(|&r| r == 0)
    }

    fn count(&self) -> u32 {
        self.0.iter().map(|r| r.count_ones()).sum()
    }

    /// Everything a disc covers with its centre in the set.
    fn dilated(&self, disc: &[u32]) -> Self {
        let mut out = Self::EMPTY;
        for (dy, &reach) in disc.iter().enumerate() {
            for (k, &row) in self.0.iter().enumerate() {
                if row == 0 {
                    continue;
                }
                let wide = widened(row, reach);
                if let Some(r) = out.0.get_mut(k + dy) {
                    *r |= wide;
                }
                if let Some(r) = k.checked_sub(dy).and_then(|k| out.0.get_mut(k)) {
                    *r |= wide;
                }
            }
        }
        out
    }

    /// The places where a disc fits inside the set.
    fn eroded(&self, disc: &[u32]) -> Self {
        self.not().dilated(disc).not()
    }

    /// The parts of `self` that hang together with a cell of `seed`.
    fn reached(&self, seed: &Self) -> Self {
        let mut at = seed.zip(self, |a, b| match a & b {
            0 => 0,
            row => spread(row, b),
        });
        // Nothing is reached beyond the rows next to these.
        let Some(mut first) = at.0.iter().position(|&r| r != 0) else {
            return at;
        };
        let mut last = at.0.iter().rposition(|&r| r != 0).unwrap_or(first);
        // Takes in what the row before or after reaches, and says whether
        // that was anything. What was there has spread along its row already.
        let mut take = |k: usize, from: usize| {
            let row = at.0[k] | at.0[from] & self.0[k];
            let more = row != at.0[k];
            if more {
                at.0[k] = spread(row, self.0[k]);
            }
            more
        };
        loop {
            let mut more = false;
            // Up and down again, so that few rounds are needed.
            let mut k = first + 1;
            while k < ROWS {
                let new = take(k, k - 1);
                more |= new;
                if k > last {
                    if !new {
                        break;
                    }
                    last = k;
                }
                k += 1;
            }
            let mut k = last;
            while k > 0 {
                k -= 1;
                let new = take(k, k + 1);
                more |= new;
                if k < first {
                    if !new {
                        break;
                    }
                    first = k;
                }
            }
            if !more {
                return at;
            }
        }
    }

    /// How many parts there are that hang together, and the size of the
    /// largest.
    fn parts(&self) -> (u32, u32) {
        let mut rest = *self;
        let (mut count, mut most) = (0, 0);
        while let Some(k) = rest.0.iter().position(|&r| r != 0) {
            let mut seed = Self::EMPTY;
            seed.0[k] = 1 << rest.0[k].trailing_zeros();
            let part = rest.reached(&seed);
            count += 1;
            most = most.max(part.count());
            rest = rest.without(&part);
        }
        (count, most)
    }
}

/// How badly the strokes of a glyph run together under a pen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clutter {
    /// Cells of loops too small to see into.
    pub filled: u32,
    /// Cells of the largest gap between strokes that is too narrow to see,
    /// such as that beside a stroke drawn close along another. Any sharp
    /// corner has a little of it.
    pub pinched: u32,
    /// Cells at the heart of ink much thicker than the pen.
    pub blotted: u32,
    /// Pieces of ink that do not touch.
    pub parts: u32,
}

/// `[shapes.legible]`: how clear a glyph must be. The areas are in cells of
/// ten units to a side.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Legible {
    /// The narrowest white that can be seen, in font units, and as a
    /// percentage of the thickness of the pen. The greater of the two counts.
    pub opening: i32,
    pub opening_share: i32,
    /// The most there may be of each kind of clutter. That of `pinched` is a
    /// percentage of a square as wide as the opening.
    pub filled: u32,
    pub pinched: u32,
    pub blotted: u32,
    /// The percentage of `pinched` that a mark may have.
    pub mark: u32,
}

impl Legible {
    /// The narrowest white that can be seen between strokes of a pen.
    #[must_use]
    pub fn opening(&self, thickness: i32) -> i32 {
        self.opening.max(thickness * self.opening_share / 100)
    }

    /// The same for a sign put together from so many parts: each may have the
    /// small blots that it might have alone.
    #[must_use]
    pub fn of_parts(&self, parts: u32) -> Self {
        Self {
            filled: self.filled * parts,
            blotted: self.blotted * parts,
            ..self.clone()
        }
    }

    fn passes(&self, c: Clutter, thickness: i32) -> bool {
        let opening = self.opening(thickness).unsigned_abs() / CELL.unsigned_abs();
        c.filled <= self.filled
            && c.pinched * 100 <= self.pinched * opening * opening
            && c.blotted <= self.blotted
    }

    /// Whether a glyph drawn with a pen is clear.
    #[must_use]
    pub fn clear(&self, glyph: &Glyph, thickness: i32) -> bool {
        self.passes(
            clutter(glyph, thickness, self.opening(thickness)),
            thickness,
        )
    }

    /// Whether a mark is clear. It is small, so a gap that would be a detail
    /// of a letter is much of it.
    #[must_use]
    pub fn clear_mark(&self, glyph: &Glyph, thickness: i32) -> bool {
        let strict = Self {
            pinched: self.pinched * self.mark / 100,
            ..self.clone()
        };
        strict.clear(glyph, thickness)
    }

    /// Whether a glyph may be drawn as `after`: it stays clear, if it was,
    /// and does not come apart.
    #[must_use]
    pub fn keeps(&self, before: (&Glyph, i32), after: (&Glyph, i32)) -> bool {
        let look = |(g, t): (&Glyph, i32)| {
            let c = clutter(g, t, self.opening(t));
            (self.passes(c, t), c.parts)
        };
        let (was, now) = (look(before), look(after));
        (now.0 || !was.0) && now.1 <= was.1
    }
}

/// Measures a glyph drawn with a pen `thickness` wide, where white narrower
/// than `opening` is as good as none.
#[must_use]
pub fn clutter(glyph: &Glyph, thickness: i32, opening: i32) -> Clutter {
    let left = glyph.bounds().map_or(0, |b| b.left);
    let (mut path, mut dots) = (Bitmap::EMPTY, Bitmap::EMPTY);
    for s in &glyph.0 {
        let path = if s.pieces.is_empty() {
            &mut dots
        } else {
            &mut path
        };
        s.trace::<72>(|p| {
            let column = ((p.x - left + MARGIN) / CELL).clamp(0, 127);
            let row = ((p.y - FLOOR) / CELL).max(0);
            let row = usize::try_from(row).unwrap_or(0).min(ROWS - 1);
            path.0[row] |= 1 << column;
        });
    }
    // A dot is a little heavier than the line.
    let dots = dots.dilated(&disc(thickness * 27 / 40));
    let lines = path.dilated(&disc(thickness / 2));
    let ink = lines.zip(&dots, |a, b| a | b);
    let gap = disc(opening / 2);
    let white = ink.not();
    let mut corner = Bitmap::EMPTY;
    corner.0[ROWS - 1] = 1;
    let inside = white.without(&white.reached(&corner));
    let filled = if inside.is_empty() {
        0
    } else {
        let open = inside.reached(&inside.eroded(&gap));
        inside.without(&open).count()
    };
    let closed = ink.dilated(&gap).eroded(&gap);
    Clutter {
        filled,
        pinched: closed.without(&ink).parts().1,
        blotted: ink.eroded(&disc(thickness * 4 / 5)).count(),
        parts: ink.parts().0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Catalogue;

    fn clear(path: &str, thickness: i32) -> bool {
        let data = Catalogue::load_default().expect("data loads").writing;
        let glyph = path.parse().expect("a path");
        data.shapes.legible.clear(&glyph, thickness)
    }

    #[test]
    fn plain_letters_are_clear() {
        for path in [
            "M0 700L0 0",
            "M0 700L200 0L400 700",
            "M0 700L400 0M400 700L0 0",
            "M0 0L0 700L400 700L400 0L0 0",
        ] {
            for thickness in [60, 90, 120] {
                assert!(clear(path, thickness), "{path} {thickness}");
            }
        }
    }

    #[test]
    fn a_ring_is_clear_only_to_a_pen_that_leaves_it_open() {
        let ring = "M0 0L150 0L150 150L0 150L0 0";
        assert!(clear(ring, 60));
        assert!(!clear(ring, 110) && !clear(ring, 170));
    }

    #[test]
    fn strokes_side_by_side_need_white_between_them() {
        assert!(clear("M0 700L0 0M200 700L200 0", 100));
        assert!(!clear("M0 700L0 0M130 700L130 0", 100));
        // Run together altogether.
        assert!(!clear("M0 700L0 0M70 700L70 0", 100));
    }

    #[test]
    fn rows_are_drawn_out_evenly() {
        for reach in 0..12 {
            let expected = (0..=2 * reach).fold(0u128, |w, by| w | 1 << (60 - reach + by));
            assert_eq!(widened(1 << 60, reach), expected, "{reach}");
        }
    }

    proptest::proptest! {
        #[test]
        fn cells_spread_over_the_free_ones_beside_them(free: u128, some: u128) {
            let row = free & some;
            let mut slow = row;
            loop {
                let wider = (slow | slow << 1 | slow >> 1) & free;
                if wider == slow {
                    break;
                }
                slow = wider;
            }
            proptest::prop_assert_eq!(spread(row, free), slow);
        }
    }

    #[test]
    fn parts_are_counted() {
        let parts = |path: &str| clutter(&path.parse().expect("a path"), 80, 50).parts;
        assert_eq!(parts("M0 700L0 0M0 350L300 350"), 1);
        assert_eq!(parts("M0 700L0 0M200 350L300 350M500 0"), 3);
    }
}
