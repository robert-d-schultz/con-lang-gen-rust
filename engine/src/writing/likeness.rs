//! Whether two signs look alike, going by where their strokes run and which
//! way.
//!
//! In a sign of many strokes nearly every place is near a stroke, so that any
//! two would seem alike if only places were compared; a stroke here only
//! matches one that runs the same way.

use super::stroke::{Glyph, MARK_HEIGHT, Point};

const CELL: i32 = 50;
const ROWS: usize = 26;
/// The bottom of the lowest row, and the left of the first column.
const FLOOR: i32 = -300;
const MARGIN: i32 = -50;
/// Directions told apart, and dots, which have none.
const WAYS: usize = 8;
const LAYERS: usize = WAYS + 1;

type Layer = [u32; ROWS];

/// A coarse picture of a glyph, moved to the left edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    cells: [Layer; LAYERS],
    /// Where a stroke of another sign is taken for one of this.
    near: [Layer; LAYERS],
}

/// Which eighth of a half turn a movement runs in.
fn way(dx: i32, dy: i32) -> usize {
    // The tangents, in thousandths, half-way between one and the next.
    const BOUNDS: [i32; 4] = [199, 668, 1497, 5027];
    let steep = |bound: &&i32| dy.abs() * 1000 > **bound * dx.abs();
    let k = BOUNDS.iter().take_while(steep).count();
    if (dx < 0) == (dy < 0) {
        k
    } else {
        (WAYS - k) % WAYS
    }
}

impl Look {
    #[must_use]
    pub fn of(glyph: &Glyph) -> Self {
        let left = glyph.bounds().map_or(0, |b| b.left);
        let mut cells = [[0; ROWS]; LAYERS];
        for s in &glyph.0 {
            // The points behind, since two next to each other are too close
            // to tell the direction from.
            let mut behind = [s.start; 4];
            s.trace::<40>(|p| {
                let layer = if s.pieces.is_empty() {
                    Some(WAYS)
                } else {
                    let a = behind[0];
                    (a != p).then(|| way(p.x - a.x, p.y - a.y))
                };
                behind.rotate_left(1);
                behind[3] = p;
                if let Some(layer) = layer {
                    let row = ((p.y - FLOOR) / CELL).max(0);
                    let row = usize::try_from(row).unwrap_or(0).min(ROWS - 1);
                    let column = ((p.x - left - MARGIN) / CELL).clamp(0, 31);
                    cells[layer][row] |= 1 << column;
                }
            });
        }
        let near = std::array::from_fn(|w| {
            let mut all = cells[w];
            if w < WAYS {
                for next in [(w + 1) % WAYS, (w + WAYS - 1) % WAYS] {
                    all.iter_mut().zip(cells[next]).for_each(|(a, b)| *a |= b);
                }
            }
            let wide = all.map(|r| r | r << 1 | r >> 1);
            std::array::from_fn(|k| {
                let below = if k > 0 { wide[k - 1] } else { 0 };
                wide[k] | below | wide.get(k + 1).copied().unwrap_or(0)
            })
        });
        Self { cells, near }
    }

    /// That of a mark, which is too small for the cells of a letter: three
    /// times as large, and lifted onto the line if it hangs below.
    #[must_use]
    pub fn of_mark(glyph: &Glyph) -> Self {
        const SCALE: i32 = 3;
        let hangs = glyph.bounds().is_some_and(|b| b.bottom < 0);
        let lift = if hangs { MARK_HEIGHT } else { 0 };
        Self::of(&glyph.map(|p| Point::new(p.x * SCALE, (p.y + lift) * SCALE)))
    }

    /// How many cells of stroke in either sign have none that matches in the
    /// other. A dot is small, but noticed: its cells count twice.
    #[must_use]
    pub fn distance(&self, other: &Self) -> u32 {
        self.distance_to(other, u32::MAX)
    }

    /// The distance if it is less than `enough`, or else any number that is
    /// not: it stops counting when it has that many.
    #[must_use]
    pub fn distance_to(&self, other: &Self, enough: u32) -> u32 {
        let mut sum = 0;
        for w in 0..LAYERS {
            let each = if w == WAYS { 2 } else { 1 };
            for k in 0..ROWS {
                sum += each
                    * ((self.cells[w][k] & !other.near[w][k]).count_ones()
                        + (other.cells[w][k] & !self.near[w][k]).count_ones());
            }
            if sum >= enough {
                break;
            }
        }
        sum
    }

    /// Whether a reader who sees both would call them the same drawing.
    #[must_use]
    pub fn passes_for(&self, other: &Self) -> bool {
        self.distance(other) <= 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(path: &str) -> Look {
        Look::of(&path.parse().expect("a path"))
    }

    #[test]
    fn strokes_match_those_that_run_the_same_way() {
        let cross = look("M0 350L500 350M250 700L250 0");
        assert_eq!(cross.distance(&cross), 0);
        // Drawn from the other ends, and a little to the side.
        assert_eq!(cross.distance(&look("M500 350L0 350M260 0L260 700")), 0);
        let saltire = look("M0 700L500 0M500 700L0 0");
        assert!(cross.distance(&saltire) > 30);
        for enough in 0..80 {
            let (all, some) = (
                cross.distance(&saltire),
                cross.distance_to(&saltire, enough),
            );
            assert!(some == all || (enough..all).contains(&some), "{enough}");
        }
        let dotted = look("M0 350L500 350M250 700L250 0M450 650");
        assert!(cross.distance(&dotted) > 0);
    }
}
