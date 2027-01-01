//! The geometry of the maps: the coast, soft outlines of the areas of
//! peoples, and where their dates fit.
//!
//! The coast follows the cells of the land. The area of a people does not:
//! nobody knows such boundaries to a day's walk. A line round an attested
//! language is smoothed over a few cells, and a reconstructed one has only an
//! ellipse about where it was. Areas run on under the sea and are cut off at
//! the coast. All of it is integer arithmetic.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use conlang_engine::world::land::{CELL_WIDTH, heart};
use conlang_engine::world::{CellId, Cover, Land, RegionId, World};
use serde::Serialize;

/// How wide the maps are, in millimetres.
pub const MIDDLE: u32 = 104;
pub const HALF: u32 = 64;

/// How far the grid of the land reaches from west to east, in kilometres.
/// `data/world.toml` gives it a size to suit this.
const ACROSS_KM: u32 = 1500;
/// The length of the scale bar, in kilometres.
const SCALE_KM: u32 = 300;

/// A point of the map, in map units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

impl Point {
    #[must_use]
    pub const fn of([x, y]: [u32; 2]) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub const fn between(self, other: Self) -> Self {
        Self {
            x: u32::midpoint(self.x, other.x),
            y: u32::midpoint(self.y, other.y),
        }
    }
}

/// A date or a number on a map.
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
    /// Its number in the key.
    pub number: usize,
}

impl Arrow {
    /// Where its number stands. The arrow bends to the left by 16 degrees
    /// (`map.tex`), which puts its middle off the straight line by a twelfth
    /// of its length.
    #[must_use]
    pub fn number_at(&self) -> Point {
        let [from, to] = [self.from, self.to].map(|p| [p.x, p.y].map(i64::from));
        let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
        point([
            i64::midpoint(from[0], to[0]) - dy / 12,
            i64::midpoint(from[1], to[1]) + dx / 12,
        ])
    }
}

/// The outline of an area, which may be in several pieces.
#[derive(Debug, Default)]
pub struct Outline {
    /// As a `TikZ` path.
    pub path: String,
    /// Points along each line of it.
    loops: Vec<Vec<Point>>,
}

impl Outline {
    /// Whether a point lies inside a closed line of it.
    #[must_use]
    pub fn holds(&self, at: Point) -> bool {
        let [x, y] = [at.x, at.y].map(i64::from);
        // How often a line from the point to the east crosses the outline.
        let crossed = |line: &Vec<Point>| {
            let ends = line.iter().zip(line.iter().cycle().skip(1));
            let over = ends.filter(|(a, b)| {
                let ([ax, ay], [bx, by]) = ([a.x, a.y].map(i64::from), [b.x, b.y].map(i64::from));
                let side = (bx - ax) * (y - ay) - (x - ax) * (by - ay);
                (ay > y) != (by > y) && (side > 0) == (by > ay)
            });
            over.count()
        };
        !self
            .loops
            .iter()
            .map(crossed)
            .sum::<usize>()
            .is_multiple_of(2)
    }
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
    pub middle: String,
    pub half: String,
    pub scale: Scale,
}

/// The bar that shows distances.
#[derive(Debug, Serialize)]
pub struct Scale {
    pub km: u32,
    /// Its length in map units.
    pub length: u32,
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
        middle: unit(MIDDLE),
        half: unit(HALF),
        scale: Scale {
            km: SCALE_KM,
            length: SCALE_KM * land.columns * CELL_WIDTH / ACROSS_KM,
        },
    }
}

/// The exact outline of a group of cells, as borders between states are.
#[must_use]
pub fn border(land: &Land, cells: &[CellId]) -> String {
    let mut groups = vec![None; land.cover.len()];
    for c in cells {
        groups[c.0] = Some(0);
    }
    outlines(land, &groups).remove(&0).unwrap_or_default()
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

/// How often the edge of an area is smoothed, and how far areas run on under
/// the sea, in cells.
const BLUR: usize = 3;
const SPILL: usize = 4;
/// The same for a front, which stands for a movement and not for a boundary.
const FRONT_BLUR: usize = 10;
const FRONT_SPILL: usize = 8;
/// The levels of the first front and the last, in percent. Each later one is
/// drawn a little wider, so that fronts lie side by side where one hardly
/// moved.
const FRONT_LEVELS: [u32; 2] = [58, 32];
/// What a cell counts inside an area, before its edge is smoothed.
const FULL: i64 = 1 << 12;

/// How much each cell belongs to an area: `FULL` well inside it, nothing well
/// outside, and half at its edge.
fn field(land: &Land, inside: &dyn Fn(CellId) -> bool, (blur, spill): (usize, usize)) -> Vec<i64> {
    let mut side: Vec<Option<bool>> = (land.cells())
        .map(|c| (!land.is_sea(c)).then(|| inside(c)))
        .collect();
    for _ in 0..spill {
        let before = side.clone();
        for c in land.cells().filter(|c| before[c.0].is_none()) {
            let near = land.around(c).into_iter().flatten();
            let near: Vec<bool> = near.filter_map(|n| before[n.0]).collect();
            let within = near.iter().filter(|x| **x).count();
            if !near.is_empty() {
                side[c.0] = Some(2 * within > near.len());
            }
        }
    }
    let mut out: Vec<i64> = (side.iter())
        .map(|x| if *x == Some(true) { FULL } else { 0 })
        .collect();
    for _ in 0..blur {
        let before = out.clone();
        for c in land.cells() {
            let near = land.around(c).into_iter();
            let near: i64 = near.map(|n| before[n.unwrap_or(c).0]).sum();
            out[c.0] = (2 * before[c.0] + near) / 8;
        }
    }
    // Every line closes before the grid ends, which is beyond the map.
    for c in land.cells() {
        if land.around(c).contains(&None) {
            out[c.0] = 0;
        }
    }
    out
}

/// A point while it is reckoned with.
type Place = [i64; 2];

fn place(land: &Land, c: CellId) -> Place {
    land.middle(c).map(i64::from)
}

fn point([x, y]: Place) -> Point {
    let kept = |v: i64| u32::try_from(v.max(0)).unwrap_or(u32::MAX);
    Point {
        x: kept(x),
        y: kept(y),
    }
}

/// The closed lines along which a field has the value `level`, with the
/// higher side on the left. They run through the triangles between the
/// middles of three cells that meet.
fn contours(land: &Land, field: &[i64], level: i64) -> Vec<Vec<Place>> {
    let within = |c: CellId| field[c.0] >= level;
    let key = |a: CellId, b: CellId| (a.min(b), a.max(b));
    let mut next: BTreeMap<(CellId, CellId), (CellId, CellId)> = BTreeMap::new();
    for c in land.cells() {
        let around = land.around(c);
        for k in 0..2 {
            let (Some(a), Some(b)) = (around[k], around[k + 1]) else {
                continue;
            };
            let sides = [(c, a), (a, b), (b, c)];
            let leaving = sides.iter().find(|(x, y)| within(*x) && !within(*y));
            let entering = sides.iter().find(|(x, y)| !within(*x) && within(*y));
            if let (Some(l), Some(e)) = (leaving, entering) {
                next.insert(key(l.0, l.1), key(e.0, e.1));
            }
        }
    }
    let cross = |(a, b): (CellId, CellId)| {
        let (p, q) = (place(land, a), place(land, b));
        let (from, to) = (field[a.0], field[b.0]);
        [0, 1].map(|i| p[i] + (q[i] - p[i]) * (level - from) / (to - from))
    };
    let mut out = Vec::new();
    while let Some((start, mut to)) = next.pop_first() {
        let mut points = vec![cross(start)];
        while let Some(on) = next.remove(&to) {
            points.push(cross(to));
            to = on;
        }
        out.push(points);
    }
    out
}

/// Rounds off a closed line.
fn rounded(line: &[Place]) -> Vec<Place> {
    let n = line.len();
    let mut out = line.to_vec();
    for _ in 0..3 {
        let before = out.clone();
        for (i, p) in out.iter_mut().enumerate() {
            let (a, b, c) = (before[(i + n - 1) % n], before[i], before[(i + 1) % n]);
            *p = [0, 1].map(|k| (a[k] + 2 * b[k] + c[k]) / 4);
        }
    }
    // Every other point is enough, with the corners cut.
    let kept: Vec<Place> = out.into_iter().step_by(2).collect();
    let ends = kept.iter().zip(kept.iter().cycle().skip(1));
    let cut = |a: &Place, b: &Place, part: i64| [0, 1].map(|k| a[k] + (b[k] - a[k]) * part / 4);
    ends.flat_map(|(a, b)| [cut(a, b, 1), cut(a, b, 3)])
        .collect()
}

/// The soft outline of the cells that `inside` is true of. `level` says how
/// wide it is drawn, in percent: at 50 the areas of two neighbours touch, and
/// at less they overlap.
#[must_use]
pub fn soft(land: &Land, inside: &dyn Fn(CellId) -> bool, level: u32) -> Outline {
    let field = field(land, inside, (BLUR, SPILL));
    let level = FULL * i64::from(level) / 100;
    let mut loops: Vec<Vec<Point>> = contours(land, &field, level)
        .into_iter()
        // Smaller ones are specks.
        .filter(|l| l.len() > 7)
        .map(|l| rounded(&l).into_iter().map(point).collect())
        .collect();
    if loops.is_empty() {
        // An area too small for a line of its own.
        let cells: Vec<CellId> = land
            .cells()
            .filter(|c| !land.is_sea(*c) && inside(*c))
            .collect();
        return ellipses(land, &cells);
    }
    loops.sort_by_key(|l| std::cmp::Reverse(l.len()));
    outline(loops)
}

/// The outline made of closed lines.
fn outline(loops: Vec<Vec<Point>>) -> Outline {
    let paths = loops.iter().map(|l| path(l) + "--cycle");
    Outline {
        path: paths.collect::<Vec<_>>().join(" "),
        loops,
    }
}

/// The fronts of something that spread: `reached` has where it had come by
/// each date, every one within the next. A front is made of closed lines, all
/// of it, and no two fronts meet or cross. Gaps that it left behind are not
/// shown.
#[must_use]
pub fn fronts(land: &Land, reached: &[BTreeSet<CellId>]) -> Vec<Outline> {
    let [first, last] = FRONT_LEVELS.map(i64::from);
    let steps = i64::try_from(reached.len()).unwrap_or(1) - 1;
    let one = |(k, cells): (i64, &BTreeSet<CellId>)| {
        let field = field(land, &|c| cells.contains(&c), (FRONT_BLUR, FRONT_SPILL));
        let level = FULL * (first - (first - last) * k / steps.max(1)) / 100;
        let loops = (contours(land, &field, level).iter())
            // The inside is on the left, so a gap is gone round clockwise.
            .filter(|l| l.len() > 7 && turns_left(l))
            .map(|l| rounded(l).into_iter().map(point).collect())
            .collect();
        outline(loops)
    };
    (0..).zip(reached).map(one).collect()
}

/// Whether a closed line runs counterclockwise.
fn turns_left(line: &[Place]) -> bool {
    let ends = line.iter().zip(line.iter().cycle().skip(1));
    ends.map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<i64>() > 0
}

/// The cosines of a quarter turn in steps of 15 degrees, in thousandths.
const COSINES: [i64; 7] = [1000, 966, 866, 707, 500, 259, 0];

/// The cosine and sine of so many steps of 15 degrees.
fn turn(steps: usize) -> (i64, i64) {
    let cosine = |k: usize| match k % 24 {
        k @ 0..=6 => COSINES[k],
        k @ 7..=12 => -COSINES[12 - k],
        k @ 13..=18 => -COSINES[k - 12],
        k => COSINES[24 - k],
    };
    (cosine(steps), cosine(steps + 18))
}

/// The groups of cells that hang together, the largest first.
fn pieces(land: &Land, cells: &[CellId]) -> Vec<Vec<CellId>> {
    let mut left: BTreeSet<CellId> = cells.iter().copied().collect();
    let mut out: Vec<Vec<CellId>> = Vec::new();
    while let Some(start) = left.pop_first() {
        let mut piece = vec![start];
        let mut at = 0;
        while let Some(&c) = piece.get(at) {
            at += 1;
            let near = land.around(c).into_iter().flatten();
            piece.extend(near.filter(|n| left.remove(n)));
        }
        out.push(piece);
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.len()));
    out
}

/// An ellipse about where a group of cells lies: as long and as wide as they
/// are spread.
fn ellipse(land: &Land, cells: &[CellId]) -> Option<(String, Vec<Point>)> {
    let count = i64::try_from(cells.len()).ok().filter(|n| *n > 0)?;
    let places: Vec<Place> = cells.iter().map(|c| place(land, *c)).collect();
    let mean = [0, 1].map(|k| places.iter().map(|p| p[k]).sum::<i64>() / count);
    // How far they are spread in one direction, on average, squared.
    let spread = |steps: usize| {
        let (cos, sin) = turn(steps);
        let off = |p: &Place| ((p[0] - mean[0]) * cos + (p[1] - mean[1]) * sin) / 1000;
        places.iter().map(|p| off(p) * off(p)).sum::<i64>() / count
    };
    let steps = (0..12).max_by_key(|k| (spread(*k), std::cmp::Reverse(*k)))?;
    // Of an ellipse filled evenly, the spread is half the radius.
    let radius = |spread: i64| (2 * spread.max(0).isqrt() * 21 / 20).max(150);
    let (long, short) = (radius(spread(steps)), radius(spread(steps + 6)));
    let around = (0..24).map(|k| {
        let ((c, s), (cos, sin)) = (turn(k), turn(steps));
        let (along, across) = (long * c / 1000, short * s / 1000);
        point([
            mean[0] + (along * cos - across * sin) / 1000,
            mean[1] + (along * sin + across * cos) / 1000,
        ])
    });
    let path = format!(
        "({},{}) ellipse [x radius={long}, y radius={short}, rotate={}]",
        mean[0],
        mean[1],
        steps * 15
    );
    Some((path, around.collect()))
}

/// Where a reconstructed language was spoken, as far as that can be said: an
/// ellipse for each large piece of its area.
#[must_use]
pub fn ellipses(land: &Land, cells: &[CellId]) -> Outline {
    let large = |p: &Vec<CellId>| p.len() * 5 >= cells.len();
    let all = pieces(land, cells).into_iter().filter(large);
    let (paths, loops): (Vec<String>, _) = all.filter_map(|p| ellipse(land, &p)).unzip();
    Outline {
        path: paths.join(" "),
        loops,
    }
}

/// How much room a date takes up on a map, in millimetres each way from its
/// middle.
const DATE_ROOM: [u32; 2] = [7, 2];

/// The places above, below and beside an area that is too small to have its
/// date on its line; none if it is not.
fn beside(loops: &[Vec<Point>], half: u32, up: u32) -> Vec<Point> {
    let all = || loops.iter().flatten().copied();
    let across = || all().map(|p| p.x);
    let (Some(west), Some(east)) = (across().min(), across().max()) else {
        return Vec::new();
    };
    if east - west > 6 * half {
        return Vec::new();
    }
    let gap = up / 2;
    let top = all().max_by_key(|p| p.y).map(|p| Point {
        y: p.y + up + gap,
        ..p
    });
    let bottom = all().min_by_key(|p| p.y).map(|p| Point {
        y: p.y.saturating_sub(up + gap),
        ..p
    });
    let left = all().min_by_key(|p| p.x).map(|p| Point {
        x: p.x.saturating_sub(half + gap),
        ..p
    });
    let right = all().max_by_key(|p| p.x).map(|p| Point {
        x: p.x + half + gap,
        ..p
    });
    [top, bottom, right, left].into_iter().flatten().collect()
}

/// Finds a place on each line for its date: on land, clear of the dates
/// before it and of the points in `taken`, and as far as can be from the other
/// lines. The date of a small area stands beside it. If the map shows a line
/// in several pieces, as where the sea cuts it, every long one has the date.
/// `width` is that of the map in millimetres.
#[must_use]
pub fn dates(land: &Land, lines: &[(&Outline, String)], taken: &[Point], width: u32) -> Vec<Label> {
    let [left, low, right, high] = land.frame;
    let [half, up] = DATE_ROOM.map(|mm| mm * (right - left) / width);
    let dry = |p: &Point| {
        let off = |c: &CellId| {
            let [x, y] = land.middle(*c).map(u64::from);
            u64::from(p.x).abs_diff(x).pow(2) + u64::from(p.y).abs_diff(y).pow(2)
        };
        land.cells()
            .min_by_key(off)
            .is_some_and(|c| !land.is_sea(c))
    };
    let shown =
        |p: &Point| p.x > left + half && p.x + half < right && p.y > low + up && p.y + up < high;
    let mut out: Vec<Label> = Vec::new();
    for (i, (line, text)) in lines.iter().enumerate() {
        let others = (lines.iter().enumerate()).filter(|(j, _)| *j != i);
        let others: Vec<Point> = others
            .flat_map(|(_, (l, _))| l.loops.iter().flatten().copied())
            .collect();
        let room = |p: &Point| {
            let off = |q: &Point| p.x.abs_diff(q.x).max(3 * p.y.abs_diff(q.y));
            // More than this is as good.
            others
                .iter()
                .map(off)
                .min()
                .unwrap_or(u32::MAX)
                .min(3 * half)
        };
        let small = beside(&line.loops, half, up);
        let pieces: Vec<Vec<Point>> = if small.is_empty() {
            let seen = |p: &Point| shown(p) && dry(p);
            let mut all: Vec<Vec<Point>> = (line.loops.iter())
                .flat_map(|l| stretches(l, &seen))
                .collect();
            all.sort_by_key(|s| std::cmp::Reverse(length(s)));
            let long = all.iter().filter(|s| length(s) > 5 * half).count();
            all.truncate(long.max(1));
            all
        } else {
            vec![small.into_iter().filter(shown).collect()]
        };
        for piece in pieces {
            let mut marks: Vec<Point> = out.iter().map(|l| l.at).collect();
            marks.extend(taken);
            let clear = |p: &Point| {
                (marks.iter()).all(|q| p.x.abs_diff(q.x) > 2 * half || p.y.abs_diff(q.y) > 2 * up)
            };
            let good = piece.into_iter().filter(clear);
            if let Some(at) = good.max_by_key(|p| (room(p), std::cmp::Reverse(*p))) {
                out.push(Label {
                    at,
                    text: text.clone(),
                });
            }
        }
    }
    out
}

/// The stretches of a closed line whose points are all seen.
fn stretches(line: &[Point], seen: &dyn Fn(&Point) -> bool) -> Vec<Vec<Point>> {
    // From a point that is not, so that no stretch is cut in two.
    let start = line.iter().position(|p| !seen(p)).unwrap_or(0);
    let round = line[start..].iter().chain(&line[..start]);
    let mut out = vec![Vec::new()];
    for p in round {
        if seen(p) {
            out.last_mut().expect("starts with one").push(*p);
        } else if out.last().is_some_and(|s| !s.is_empty()) {
            out.push(Vec::new());
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// About how long a line is.
fn length(line: &[Point]) -> u32 {
    let steps = line.windows(2);
    steps
        .map(|w| w[0].x.abs_diff(w[1].x).max(w[0].y.abs_diff(w[1].y)))
        .sum()
}

/// The middle of the largest piece of an area, as far as the map shows it.
#[must_use]
pub fn middle(land: &Land, cells: &[CellId]) -> Option<Point> {
    let cells: Vec<CellId> = (cells.iter().copied()).filter(|c| land.shows(*c)).collect();
    let largest = pieces(land, &cells).into_iter().next()?;
    Some(Point::of(land.middle(heart(land, &largest)?)))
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

    fn west(c: CellId) -> bool {
        c.0 % 12 < 6
    }

    #[test]
    fn neighbours_meet_at_a_soft_line() {
        let land = sheet();
        let line = soft(&land, &west, 50);
        assert_eq!(line.path.matches("cycle").count(), 1);
        // The boundary is a straight one in the middle of the sheet.
        let on = |p: &&Point| p.x.abs_diff(600) < 90 && (300..800).contains(&p.y);
        let along = line.loops[0].iter().filter(on).count();
        assert!(along >= 6, "{along} points along the boundary");
        assert!(line.loops[0].iter().all(|p| p.x < 700));
    }

    #[test]
    fn a_lower_level_draws_a_wider_line() {
        let land = sheet();
        let reach = |level| {
            let line = soft(&land, &west, level);
            line.loops[0].iter().map(|p| p.x).max()
        };
        assert!(reach(30) > reach(50) && reach(50) > reach(70));
    }

    #[test]
    fn a_hole_is_a_line_of_its_own() {
        let land = sheet();
        let hole = |c: CellId| (4..8).contains(&(c.0 % 12)) && (4..8).contains(&(c.0 / 12));
        let line = soft(&land, &|c| !hole(c), 50);
        assert_eq!(line.path.matches("cycle").count(), 2);
    }

    #[test]
    fn nothing_is_too_small_to_be_drawn() {
        let land = sheet();
        let line = soft(&land, &|c| c.0 == 66, 50);
        assert!(line.path.contains("ellipse"), "{}", line.path);
    }

    #[test]
    fn an_ellipse_lies_along_its_cells() {
        let land = sheet();
        let row: Vec<CellId> = (62..70).map(CellId).collect();
        let line = ellipses(&land, &row);
        assert!(line.path.ends_with("rotate=0]"), "{}", line.path);
        let far = [CellId(0), CellId(1), CellId(142), CellId(143)];
        assert_eq!(ellipses(&land, &far).loops.len(), 2);
        assert!(ellipses(&land, &[]).path.is_empty());
    }

    /// The side of an edge that a point is on tells whether it is inside.
    #[test]
    fn an_outline_holds_what_is_inside_it() {
        let square = [[100, 100], [300, 100], [300, 300], [100, 300]].map(Point::of);
        let mut line = Outline {
            path: String::new(),
            loops: vec![square.to_vec()],
        };
        for _ in 0..2 {
            assert!(line.holds(Point { x: 200, y: 200 }));
            for (x, y) in [(50, 200), (350, 200), (200, 50), (200, 350)] {
                assert!(!line.holds(Point { x, y }), "{x} {y}");
            }
            line.loops[0].reverse();
        }
    }

    #[test]
    fn a_quarter_turn_goes_from_east_to_north() {
        assert_eq!(turn(0), (1000, 0));
        assert_eq!(turn(6), (0, 1000));
        assert_eq!(turn(12), (-1000, 0));
        assert_eq!(turn(2), (866, 500));
    }

    /// Every front is whole, and lies within the next with room between
    /// them, also where nothing was gained.
    #[test]
    fn fronts_lie_within_each_other() {
        let land = sheet();
        let reached = [4, 4, 7].map(|k| {
            let cells = land.cells().filter(|c| c.0 % 12 < k && c.0 < 96);
            cells.collect::<BTreeSet<_>>()
        });
        let all = fronts(&land, &reached);
        assert_eq!(all.len(), 3);
        for w in all.windows(2) {
            assert_eq!(w[0].path.matches("cycle").count(), 1);
            assert!(w[0].loops.iter().flatten().all(|p| w[1].holds(*p)));
        }
    }

    #[test]
    fn a_front_has_no_gaps() {
        let land = sheet();
        let ring = |c: &CellId| !((4..8).contains(&(c.0 % 12)) && (4..8).contains(&(c.0 / 12)));
        let all = fronts(&land, &[land.cells().filter(ring).collect()]);
        assert_eq!(all[0].path.matches("cycle").count(), 1);
    }

    /// A line that is cut in two on the map has its date on both parts.
    #[test]
    fn stretches_are_what_is_seen_of_a_line() {
        let line: Vec<Point> = (0..10).map(|x| Point { x, y: 0 }).collect();
        let seen = |p: &Point| ![2, 6].contains(&p.x);
        let parts = stretches(&line, &seen);
        let sizes: Vec<usize> = parts.iter().map(Vec::len).collect();
        assert_eq!(sizes, [3, 5]);
        assert_eq!(stretches(&line, &|_| true), std::slice::from_ref(&line));
        assert!(stretches(&line, &|_| false).is_empty());
    }

    #[test]
    fn dates_keep_clear_of_each_other() {
        let land = sheet();
        let lines = [30, 50].map(|level| soft(&land, &west, level));
        let lines = [(&lines[0], "a".to_owned()), (&lines[1], "b".to_owned())];
        let placed = dates(&land, &lines, &[], 104);
        assert_eq!(placed.len(), 2);
        let [a, b] = [placed[0].at, placed[1].at];
        assert!(a.x.abs_diff(b.x) > 100 || a.y.abs_diff(b.y) > 30);
    }
}
