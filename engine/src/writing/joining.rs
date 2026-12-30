//! How the letters of a word are tied together in a hand that joins them:
//! along the line, from the last place on one to the first on the next. A
//! letter that comes near the line on one side only is joined on that side
//! only, as in Arabic.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::stroke::{Glyph, Piece, Point, Stroke};

/// The room beside a letter's ink.
pub const BEARING: i32 = 55;

/// The places on a letter's strokes that ties to its neighbours start from,
/// as they stand on the page. Each is its x and y.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Links {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<[i32; 2]>,
}

impl Links {
    /// Where a letter can be joined, going by its shape.
    #[must_use]
    pub fn of(glyph: &Glyph) -> Self {
        /// The furthest above or below the line that a tie sets out from.
        const REACH: i32 = 260;
        let Some(b) = glyph.bounds() else {
            return Self::default();
        };
        let mut near: Vec<Point> = Vec::new();
        for s in glyph.0.iter().filter(|s| !s.pieces.is_empty()) {
            s.trace::<12>(|p| near.extend((p.y.abs() <= REACH).then_some(p)));
        }
        // One that would run under most of the letter would change it.
        let most = ((b.right - b.left) * 3 / 5).max(60);
        let best = |gap: &dyn Fn(Point) -> i32| {
            let some = near.iter().filter(|p| gap(**p) <= most);
            let best = some.min_by_key(|p| (gap(**p) + 2 * p.y.abs(), **p));
            best.map(|p| [p.x, p.y])
        };
        Self {
            left: best(&|p| p.x - b.left),
            right: best(&|p| b.right - p.x),
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }

    /// A letter with its ties, as in the middle of a word written with a pen
    /// `thickness` wide.
    #[must_use]
    pub fn tied(&self, glyph: &Glyph, thickness: i32) -> Glyph {
        let room = BEARING + thickness / 2;
        let Some(b) = glyph.bounds() else {
            return glyph.clone();
        };
        let left = self.left.map(|p| tie(p, b.left - room));
        let right = self.right.map(|p| tie(p, b.right + room));
        Glyph(glyph.0.iter().cloned().chain(left).chain(right).collect())
    }
}

/// The stroke from a place on a letter to the line at `edge`.
#[must_use]
pub fn tie([x, y]: [i32; 2], edge: i32) -> Stroke {
    let end = Point::new(edge, 0);
    let piece = if y.abs() < 20 {
        Piece::Line(end)
    } else {
        Piece::Curve(Point::new(x + (edge - x) / 4, 0), end)
    };
    Stroke {
        start: Point::new(x, y),
        pieces: vec![piece],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(path: &str) -> Links {
        Links::of(&path.parse().expect("a path"))
    }

    #[test]
    fn letters_are_joined_where_they_come_near_the_line() {
        let gate = links("M0 0L0 700L400 700L400 0");
        assert_eq!((gate.left, gate.right), (Some([0, 0]), Some([400, 0])));
        // A tie from its foot would make a box of it.
        let turn = links("M0 0L0 700L400 700");
        assert_eq!((turn.left, turn.right), (Some([0, 0]), None));
        assert!(links("M0 700L400 700").is_empty());
    }

    #[test]
    fn ties_meet_on_the_line() {
        let g: Glyph = "M0 0L0 700M400 100L200 0".parse().expect("a path");
        let tied = Links::of(&g).tied(&g, 60);
        let ends: Vec<Point> = tied.0[2..].iter().map(Stroke::end).collect();
        assert_eq!(ends, [Point::new(-85, 0), Point::new(485, 0)]);
    }
}
