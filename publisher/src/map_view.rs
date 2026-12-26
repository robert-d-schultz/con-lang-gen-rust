//! The geometry of the maps: outlines of groups of cells, smoothed, and
//! where their names fit.
//!
//! Two areas that touch share the same line, since a line depends on the
//! corners of the cells alone. Areas run on a little under the sea and are
//! cut off at the coast, which is one and the same on every map.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use conlang_engine::world::land::{CELL_WIDTH, heart};
use conlang_engine::world::{CellId, Cover, Land, RegionId, World};
use serde::Serialize;

/// How wide the maps are, in millimetres.
pub const WIDE: u32 = 120;
pub const MIDDLE: u32 = 104;
pub const HALF: u32 = 64;

/// A point of the map, in map units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

impl Point {
    const fn of([x, y]: [u32; 2]) -> Self {
        Self { x, y }
    }

    const fn between(self, other: Self) -> Self {
        Self {
            x: u32::midpoint(self.x, other.x),
            y: u32::midpoint(self.y, other.y),
        }
    }
}

/// A name on a map.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Label {
    pub at: Point,
    pub text: String,
}

/// A move from one land to another.
#[derive(Debug, Serialize)]
pub struct Arrow {
    pub from: Point,
    pub to: Point,
}

/// What every map of a world has.
#[derive(Debug, Serialize)]
pub struct Ground {
    /// The corners of what the maps show.
    pub from: Point,
    pub to: Point,
    /// The outline of all land, as a `TikZ` path.
    pub coast: String,
    pub rivers: Vec<String>,
    /// Where there are mountains.
    pub peaks: Vec<Point>,
    /// Where the sea is widest.
    pub sea: Option<Point>,
    /// The size of a map unit on maps of each width.
    pub wide: String,
    pub middle: String,
    pub half: String,
}

/// Lays out the ground of a world's maps.
#[must_use]
pub fn ground(world: &World) -> Ground {
    let land = &world.land;
    let [left, low, right, high] = land.frame;
    // Micrometres, so that no fraction has to be rounded by the platform.
    let unit = |mm: u32| format!("0.{:04}mm", mm * 10_000 / (right - left));
    let dry: Vec<Option<usize>> = (land.cells())
        .map(|c| (!land.is_sea(c)).then_some(0))
        .collect();
    let peak = |c: &CellId| {
        // Every other one, or they would run into each other.
        let (col, row) = (c.0 % land.columns as usize, c.0 / land.columns as usize);
        land.cover[c.0] == Cover::Mountain && (col + row / 2).is_multiple_of(2)
    };
    let shown = |p: &Point| p.x > left && p.x < right && p.y > low && p.y < high;
    let waters: Vec<CellId> = (land.cells())
        .filter(|c| land.is_sea(*c) && shown(&Point::of(land.middle(*c))))
        .collect();
    Ground {
        from: Point { x: left, y: low },
        to: Point { x: right, y: high },
        coast: outlines(land, &dry).remove(&0).unwrap_or_default(),
        rivers: land.rivers.iter().map(|r| river(land, r)).collect(),
        peaks: (land.cells().filter(peak))
            .map(|c| Point::of(land.middle(c)))
            .filter(shown)
            .collect(),
        sea: heart(land, &waters).map(|c| Point::of(land.middle(c))),
        wide: unit(WIDE),
        middle: unit(MIDDLE),
        half: unit(HALF),
    }
}

/// A river as a line through the sides between its cells.
fn river(land: &Land, cells: &[CellId]) -> String {
    let middles: Vec<Point> = cells.iter().map(|c| Point::of(land.middle(*c))).collect();
    let mut points: Vec<Point> = middles.first().copied().into_iter().collect();
    points.extend(middles.windows(2).map(|w| w[0].between(w[1])));
    // It ends in the sea, under the coast line, or in another river.
    points.extend(middles.last());
    path(&points)
}

fn path(points: &[Point]) -> String {
    let mut out = String::new();
    for (i, p) in points.iter().enumerate() {
        let dash = if i == 0 { "" } else { "--" };
        write!(out, "{dash}({},{})", p.x, p.y).expect("a string takes all that is written");
    }
    out
}

/// Lets each group run on under the sea by two cells, to be cut off at the
/// coast.
fn spill(land: &Land, groups: &[Option<usize>]) -> Vec<Option<usize>> {
    let mut out = groups.to_vec();
    for _ in 0..2 {
        let before = out.clone();
        for c in land.cells().filter(|c| before[c.0].is_none()) {
            let mut near: BTreeMap<usize, usize> = BTreeMap::new();
            for g in land
                .around(c)
                .into_iter()
                .flatten()
                .filter_map(|n| before[n.0])
            {
                *near.entry(g).or_default() += 1;
            }
            let most = near.into_iter().max_by_key(|(g, n)| (*n, usize::MAX - g));
            out[c.0] = most.map(|(g, _)| g);
        }
    }
    out
}

/// The outline of every group of cells, as a `TikZ` path of closed lines.
/// Cells of no group are left out.
fn outlines(land: &Land, groups: &[Option<usize>]) -> BTreeMap<usize, String> {
    // The groups that meet at each corner, to tell where three do.
    let mut meet: Vec<BTreeSet<Option<usize>>> = vec![BTreeSet::new(); land.corners.len()];
    // For each group, the next corner after each along its outline, with the
    // cell on the left.
    let mut next: BTreeMap<usize, BTreeMap<usize, usize>> = BTreeMap::new();
    for c in land.cells() {
        let corners = land.corners_of(c);
        for k in corners {
            meet[k].insert(groups[c.0]);
        }
        let Some(group) = groups[c.0] else { continue };
        for (k, n) in land.around(c).into_iter().enumerate() {
            if n.and_then(|n| groups[n.0]) != Some(group) {
                let line = next.entry(group).or_default();
                line.insert(corners[k], corners[(k + 1) % 6]);
            }
        }
    }
    let mut out = BTreeMap::new();
    for (group, mut line) in next {
        let mut all = String::new();
        while let Some((start, mut to)) = line.pop_first() {
            let mut from = start;
            let mut points = Vec::new();
            loop {
                let [a, b] = [from, to].map(|k| Point::of(land.corners[k]));
                points.push(a.between(b));
                if meet[to].len() > 2 {
                    points.push(b);
                }
                let Some(on) = line.remove(&to) else { break };
                (from, to) = (to, on);
            }
            write!(all, "{}--cycle ", path(&points)).expect("a string takes all that is written");
        }
        out.insert(group, all.trim_end().to_owned());
    }
    out
}

/// The outlines of groups of land cells, by their numbers.
#[must_use]
pub fn areas(land: &Land, groups: &[Option<usize>]) -> BTreeMap<usize, String> {
    outlines(land, &spill(land, groups))
}

/// The region that each cell belongs to.
#[must_use]
pub fn regions(world: &World) -> Vec<Option<usize>> {
    let mut out = vec![None; world.land.cover.len()];
    for (i, r) in world.regions.iter().enumerate() {
        for c in &r.cells {
            out[c.0] = Some(i);
        }
    }
    out
}

/// The middle of a region.
#[must_use]
pub fn seat(world: &World, r: RegionId) -> Option<Point> {
    let seat = world.region(r)?.seat;
    Some(Point::of(world.land.middle(seat)))
}

/// How many letters a name takes up; marks above and below take no room.
fn letters(text: &str) -> u32 {
    let marks = |c: &char| matches!(c, '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}');
    u32::try_from(text.chars().filter(|c| !marks(c)).count()).unwrap_or(0)
}

/// Finds a place for the name of each area: inside it as far as it fits, near
/// its middle, and clear of the names before it. `width` is that of the map
/// in millimetres.
#[must_use]
pub fn labels(land: &Land, names: Vec<(Vec<CellId>, String)>, width: u32) -> Vec<Label> {
    let [left, low, right, high] = land.frame;
    // A letter is up to 1.8 mm wide and a line 3 mm high.
    let mm = (right - left) / width;
    let (half_letter, half_line) = (mm * 9 / 10, mm * 3 / 2);
    let mut names = names;
    // The smallest areas have the least choice.
    names.sort_by_key(|(cells, _)| cells.len());
    let mut boxes: Vec<(Point, u32)> = Vec::new();
    let mut out = Vec::new();
    for (cells, text) in names {
        let half = letters(&text) * half_letter + mm / 2;
        let inside: BTreeSet<CellId> = cells.iter().copied().collect();
        let shown = |c: &&CellId| {
            let [x, y] = land.middle(**c);
            x > left && x < right && y > low && y < high
        };
        // At the edge of the map a name is moved in until all of it shows.
        let within = |at: u32, from: u32, to: u32, room: u32| at.min(to - room).max(from + room);
        let at = |c: &CellId| {
            let [x, y] = land.middle(*c);
            Point {
                x: within(x, left, right, half.min((right - left) / 2)),
                y: within(y, low, high, half_line * 2),
            }
        };
        let clear = |p: &Point| {
            boxes.iter().all(|(q, other)| {
                p.x.abs_diff(q.x) > half + other || p.y.abs_diff(q.y) > 2 * half_line
            })
        };
        // How many cells on either side of a cell the name would cover.
        let reach = usize::try_from(half / CELL_WIDTH).unwrap_or(0);
        let covered = |c: CellId| {
            let own = |x: usize| usize::from(inside.contains(&CellId(x)));
            (0..=reach)
                .map(|d| own(c.0 + d) + c.0.checked_sub(d).map_or(0, own))
                .sum::<usize>()
        };
        let Some(middle) = heart(land, &cells) else {
            continue;
        };
        let good = cells.iter().filter(shown).filter(|c| clear(&at(c)));
        let best = good.max_by_key(|c| (covered(**c), usize::MAX - land.apart(**c, middle)));
        let visible = cells.iter().filter(shown);
        let near = || visible.min_by_key(|c| land.apart(**c, middle));
        if let Some(c) = best.or_else(near) {
            boxes.push((at(c), half));
            out.push(Label { at: at(c), text });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet of grass, 12 cells by 12.
    fn sheet() -> Land {
        let (columns, rows) = (12, 12);
        let corner = |k: u32, i: u32| {
            [
                i * 50,
                k * 87 + if (i + k).is_multiple_of(2) { 29 } else { 0 },
            ]
        };
        Land {
            columns,
            rows,
            frame: [100, 87, 1100, 957],
            cover: vec![Cover::Grass; 144],
            corners: (0..=rows)
                .flat_map(|k| (0..2 * columns + 2).map(move |i| corner(k, i)))
                .collect(),
            rivers: Vec::new(),
        }
    }

    fn points(path: &str) -> BTreeSet<&str> {
        let ends = |c| matches!(c, '(' | ')');
        path.split(ends).filter(|p| p.contains(',')).collect()
    }

    #[test]
    fn neighbours_share_their_boundary() {
        let land = sheet();
        let groups: Vec<Option<usize>> = land
            .cells()
            .map(|c| Some(usize::from(c.0 % 12 > 5)))
            .collect();
        let lines = areas(&land, &groups);
        let shared = points(&lines[&0]).intersection(&points(&lines[&1])).count();
        // Two sides to a row, but for the ends.
        assert!(shared >= 22, "{shared}");
        assert_eq!(lines[&0].matches("cycle").count(), 1);
    }

    #[test]
    fn a_hole_is_a_line_of_its_own() {
        let land = sheet();
        let groups: Vec<Option<usize>> =
            land.cells().map(|c| Some(usize::from(c.0 == 66))).collect();
        let lines = areas(&land, &groups);
        assert_eq!(lines[&0].matches("cycle").count(), 2);
        assert_eq!(points(&lines[&1]).len(), 6);
    }

    #[test]
    fn names_at_the_edge_are_moved_in() {
        let land = sheet();
        let edge: Vec<CellId> = land.cells().filter(|c| c.0 % 12 < 2).collect();
        let placed = labels(&land, vec![(edge, "Abcdefgh".to_owned())], 50);
        // Eight letters of 1.8 mm, at 20 map units to a millimetre.
        assert!(placed[0].at.x >= 100 + 144, "{:?}", placed[0]);
    }

    #[test]
    fn names_keep_clear_of_each_other() {
        let land = sheet();
        let half = |low: bool| {
            land.cells()
                .filter(|c| (c.0 < 72) == low)
                .collect::<Vec<_>>()
        };
        let names = vec![
            (half(true), "Aa".to_owned()),
            (half(false), "Bé\u{301}".to_owned()),
        ];
        let placed = labels(&land, names, 50);
        assert_eq!(placed.len(), 2);
        assert!(placed[0].at.y.abs_diff(placed[1].at.y) > 60);
    }
}
