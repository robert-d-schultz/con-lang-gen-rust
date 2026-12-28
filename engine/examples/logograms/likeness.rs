//! Whether two signs look alike, going by where their strokes run and which
//! way.
//!
//! The engine compares letters by the cells their strokes pass through. In a
//! sign of many strokes nearly every cell is near a stroke, so that any two
//! would seem alike; a stroke here only matches one that runs the same way.

use conlang_engine::writing::stroke::{Piece, Point, Stroke};

use crate::component::Kind;
use crate::hand::Drawn;

const CELL: i32 = 50;
const ROWS: usize = 22;
/// What the lowest row and the first column stand for.
const FLOOR: i32 = -100;
/// Directions told apart, and dots, which have none.
const WAYS: usize = 8;
const LAYERS: usize = WAYS + 1;

type Layer = [u32; ROWS];

#[derive(Clone)]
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

/// Calls `see` on points along a stroke.
fn trace(s: &Stroke, mut see: impl FnMut(Point)) {
    const STEPS: i32 = 40;
    see(s.start);
    let mut at = s.start;
    for p in &s.pieces {
        for k in 1..=STEPS {
            see(match *p {
                Piece::Line(b) => at.towards(b, k, STEPS),
                Piece::Curve(c, b) => {
                    let (p, q) = (at.towards(c, k, STEPS), c.towards(b, k, STEPS));
                    p.towards(q, k, STEPS)
                }
            });
        }
        at = p.end();
    }
}

impl Look {
    pub fn of(drawn: &[Drawn]) -> Self {
        let mut cells = [[0; ROWS]; LAYERS];
        for d in drawn {
            // The points behind, since two next to each other are too close
            // to tell the direction from.
            let mut behind: Vec<Point> = Vec::new();
            trace(&d.stroke, |p| {
                let from = behind.len().saturating_sub(4);
                let layer = if d.kind == Kind::Dot {
                    Some(WAYS)
                } else {
                    let a = behind.get(from);
                    a.map(|a| way(p.x - a.x, p.y - a.y))
                };
                behind.push(p);
                if let Some(layer) = layer {
                    let row = ((p.y - FLOOR) / CELL).max(0);
                    let row = usize::try_from(row).unwrap_or(0).min(ROWS - 1);
                    let column = ((p.x - FLOOR) / CELL).clamp(0, 31);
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

    /// How many cells of stroke in either sign have none that matches in the
    /// other. A dot is small, but noticed: its cells count twice.
    pub fn distance(&self, other: &Self) -> u32 {
        let mut sum = 0;
        for w in 0..LAYERS {
            let each = if w == WAYS { 2 } else { 1 };
            for k in 0..ROWS {
                sum += each
                    * ((self.cells[w][k] & !other.near[w][k]).count_ones()
                        + (other.cells[w][k] & !self.near[w][k]).count_ones());
            }
        }
        sum
    }
}
