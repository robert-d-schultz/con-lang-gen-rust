//! The geometry of the maps: a grid of squares, one for each region, with
//! the sea along one side and arrows over the borders.

use conlang_engine::world::{CELL, Side, World};
use serde::Serialize;

/// The width and height of a region on the map, in tenths of a millimetre.
pub const SIDE: u32 = 236;
/// How wide the strip of sea is.
const SEA: u32 = 70;
/// How far an arrow reaches into the regions on either side of a border.
const REACH: u32 = 26;
/// How far arrows keep from the middle of a border between regions side by
/// side, above or below the text, and between one region and the next below.
/// There and back again are on opposite sides.
const ASIDE_LEVEL: u32 = 92;
const ASIDE_UPRIGHT: u32 = 40;

/// A point of the map, in tenths of a millimetre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

/// A line on the map: a border that is hard to cross, or an arrow over one.
#[derive(Debug, Serialize)]
pub struct LineView {
    pub from: Point,
    pub to: Point,
}

/// The strip of sea along one side, and how the word "sea" is turned.
#[derive(Debug, Serialize)]
pub struct SeaView {
    pub from: Point,
    pub to: Point,
    pub at: Point,
    pub rotate: u32,
}

/// Where the regions begin: past the sea, if that is at the left or below.
pub const fn origin(sea: Side) -> Point {
    Point {
        x: if matches!(sea, Side::West) { SEA } else { 0 },
        y: if matches!(sea, Side::South) { SEA } else { 0 },
    }
}

/// The edge that two neighbouring cells share.
pub fn edge(o: Point, a: (u32, u32), b: (u32, u32)) -> LineView {
    let (col, row) = (a.0.max(b.0), a.1.max(b.1));
    let from = Point {
        x: o.x + col * SIDE,
        y: o.y + row * SIDE,
    };
    let to = if a.1 == b.1 {
        Point {
            y: from.y + SIDE,
            ..from
        }
    } else {
        Point {
            x: from.x + SIDE,
            ..from
        }
    };
    LineView { from, to }
}

/// A short arrow over the edge from cell `a` to its neighbour `b`.
pub fn crossing(o: Point, a: (u32, u32), b: (u32, u32)) -> LineView {
    let e = edge(o, a, b);
    let forward = (a.0, a.1) < (b.0, b.1);
    let mid = Point {
        x: u32::midpoint(e.from.x, e.to.x),
        y: u32::midpoint(e.from.y, e.to.y),
    };
    let (low, high) = if a.1 == b.1 {
        let y = if forward {
            mid.y + ASIDE_LEVEL
        } else {
            mid.y - ASIDE_LEVEL
        };
        let at = |x| Point { x, y };
        (at(mid.x - REACH), at(mid.x + REACH))
    } else {
        let x = if forward {
            mid.x - ASIDE_UPRIGHT
        } else {
            mid.x + ASIDE_UPRIGHT
        };
        let at = |y| Point { x, y };
        (at(mid.y - REACH), at(mid.y + REACH))
    };
    let (from, to) = if forward { (low, high) } else { (high, low) };
    LineView { from, to }
}

/// The strip of sea along its side of a map of land `width` by `height`.
pub fn sea(side: Side, width: u32, height: u32) -> SeaView {
    let (x, y, w, h) = match side {
        Side::North => (0, height, width, SEA),
        Side::South => (0, 0, width, SEA),
        Side::East => (width, 0, SEA, height),
        Side::West => (0, 0, SEA, height),
    };
    SeaView {
        from: Point { x, y },
        to: Point { x: x + w, y: y + h },
        at: Point {
            x: x + w / 2,
            y: y + h / 2,
        },
        rotate: if w < h { 90 } else { 0 },
    }
}

/// The frame that every map of a world has: the sea, the grid, and the
/// borders that are hard to cross.
#[derive(Debug, Serialize)]
pub struct Ground {
    pub sea: SeaView,
    /// The corners of the whole grid, whose empty cells are hatched.
    pub land: [Point; 2],
    pub hard_borders: Vec<LineView>,
}

/// Lays out the ground of a world's maps.
#[must_use]
pub fn ground(world: &World) -> Ground {
    let start = origin(world.sea);
    let across = |n: u32| n / CELL * SIDE;
    let (width, height) = (across(world.width), across(world.height));
    let hard = world.borders.iter().filter(|b| b.hard);
    Ground {
        land: [
            start,
            Point {
                x: start.x + width,
                y: start.y + height,
            },
        ],
        sea: sea(world.sea, width, height),
        hard_borders: hard
            .map(|b| edge(start, world.cell(b.between[0]), world.cell(b.between[1])))
            .collect(),
    }
}

/// A region's square.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Square {
    /// Its corners at the bottom left and top right, and its middle.
    pub from: Point,
    pub to: Point,
    pub at: Point,
}

/// The square of a cell of the grid.
#[must_use]
pub fn square(o: Point, (col, row): (u32, u32)) -> Square {
    let (x, y) = (o.x + col * SIDE, o.y + row * SIDE);
    let corner = |d: u32| Point { x: x + d, y: y + d };
    Square {
        from: corner(0),
        to: corner(SIDE),
        at: corner(SIDE / 2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: Point = Point { x: 0, y: 0 };

    #[test]
    fn neighbours_share_an_edge_whichever_comes_first() {
        for (a, b) in [((0, 0), (1, 0)), ((2, 1), (2, 2))] {
            let (e, f) = (edge(O, a, b), edge(O, b, a));
            assert_eq!((e.from, e.to), (f.from, f.to));
        }
        let e = edge(O, (0, 0), (1, 0));
        assert_eq!((e.from.x, e.to.x), (SIDE, SIDE), "an upright edge");
    }

    #[test]
    fn arrows_point_the_way_and_there_and_back_do_not_meet() {
        let east = crossing(O, (0, 0), (1, 0));
        let west = crossing(O, (1, 0), (0, 0));
        assert!(east.from.x < SIDE && east.to.x > SIDE);
        assert!(west.from.x > SIDE && west.to.x < SIDE);
        assert_ne!(east.from.y, west.from.y);
        let north = crossing(O, (0, 0), (0, 1));
        let south = crossing(O, (0, 1), (0, 0));
        assert!(north.from.y < north.to.y && south.from.y > south.to.y);
        assert_ne!(north.from.x, south.from.x);
    }
}
