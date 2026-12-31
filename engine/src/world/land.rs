//! The shape of the land: coasts, mountains and rivers on a fine grid, and
//! the regions it falls into (docs/parts/world.md).
//!
//! The grid is one of hexagons whose corners are moved about a little, so
//! that any line along the sides of cells looks drawn by hand. All of it is
//! integer arithmetic: the same seed gives the same map on every platform.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{MapData, WorldData};
use super::{Border, Region, RegionId, Terrain};
use crate::rng::Stream;

/// The distance between the middles of two cells side by side, and between
/// two rows, in map units.
pub const CELL_WIDTH: u32 = 100;
const ROW_HEIGHT: u32 = 87;
/// How far the upper corners of a side lie above the lower ones.
const RISE: u32 = 29;
/// How far a corner may be moved each way.
const JITTER: u32 = 14;

/// A cell of the grid, by its place in `Land::cover`.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct CellId(pub usize);

/// What covers a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    Sea,
    Grass,
    Forest,
    Mountain,
    /// The plain of a large river.
    Valley,
}

/// The land and the sea.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Land {
    pub columns: u32,
    pub rows: u32,
    /// The part of the grid that maps show, as the coordinates of its left,
    /// lower, right and upper edges. The land goes on beyond it.
    pub frame: [u32; 4],
    /// Row by row from the south, and in a row from the west. Odd rows lie
    /// half a cell further east.
    pub cover: Vec<Cover>,
    /// The corners of the cells, along each line between two rows from the
    /// south, `2 * columns + 2` to a line.
    pub corners: Vec<[u32; 2]>,
    /// The large rivers, each from its source to the sea or to the cell where
    /// it meets another.
    pub rivers: Vec<Vec<CellId>>,
}

impl Land {
    pub fn cells(&self) -> impl Iterator<Item = CellId> + use<> {
        (0..self.cover.len()).map(CellId)
    }

    #[must_use]
    pub fn is_sea(&self, c: CellId) -> bool {
        self.cover.get(c.0).is_none_or(|x| *x == Cover::Sea)
    }

    fn place(&self, c: CellId) -> (usize, usize) {
        let columns = self.columns as usize;
        (c.0 % columns, c.0 / columns)
    }

    /// The cells on the six sides of one, against the clock from the east;
    /// `None` where the grid ends.
    #[must_use]
    pub fn around(&self, c: CellId) -> [Option<CellId>; 6] {
        around((self.columns as usize, self.rows as usize), c.0).map(|x| x.map(CellId))
    }

    /// The land cells next to one.
    pub fn beside(&self, c: CellId) -> impl Iterator<Item = CellId> + '_ {
        let all = self.around(c).into_iter().flatten();
        all.filter(|x| !self.is_sea(*x))
    }

    /// The places in `corners` of a cell's six corners. The side towards the
    /// cell at place `k` of `around` runs from corner `k` to the next.
    #[must_use]
    pub fn corners_of(&self, c: CellId) -> [usize; 6] {
        let (col, row) = self.place(c);
        let line = 2 * self.columns as usize + 2;
        let west = 2 * col + row % 2;
        let (low, high) = (row * line + west, (row + 1) * line + west);
        [low + 2, high + 2, high + 1, high, low, low + 1]
    }

    /// The middle of a cell.
    #[must_use]
    pub fn middle(&self, c: CellId) -> [u32; 2] {
        let corners = self.corners_of(c).map(|k| self.corners[k]);
        [0, 1].map(|axis| corners.iter().map(|p| p[axis]).sum::<u32>() / 6)
    }

    /// Whether the map shows a cell, and well inside its frame.
    #[must_use]
    pub fn shows(&self, c: CellId) -> bool {
        let [left, low, right, high] = self.frame;
        let [x, y] = self.middle(c);
        x > left + 100 && x + 100 < right && y > low + 100 && y + 100 < high
    }

    /// How many steps it is from one cell to another as the crow flies.
    #[must_use]
    pub fn apart(&self, a: CellId, b: CellId) -> usize {
        let ((c, r), (d, s)) = (self.place(a), self.place(b));
        let rows = r.abs_diff(s);
        // In half cells; every row crossed is worth one of them.
        let across = (2 * c + r % 2).abs_diff(2 * d + s % 2);
        rows + across.saturating_sub(rows) / 2
    }

    fn at_edge(&self, c: CellId) -> bool {
        self.around(c).iter().any(Option::is_none)
    }

    /// Whether the land of these cells goes on beyond the map.
    pub(super) fn reaches_edge(&self, cells: &[CellId]) -> bool {
        cells.iter().any(|c| self.at_edge(*c))
    }

    /// The water that is not a lake: what goes on beyond the grid.
    fn open_sea(&self) -> BTreeSet<CellId> {
        let waters = self.connected(Self::is_sea);
        let open = waters.into_iter().filter(|w| self.reaches_edge(w));
        open.flatten().collect()
    }

    /// The kinds of land that the maps show in a group of cells, however
    /// little of it is of that kind: the coast of the open sea, and mountains
    /// of so many cells.
    pub(super) fn sights(&self, cells: &BTreeSet<CellId>, mountains: usize) -> BTreeSet<Terrain> {
        let sea = self.open_sea();
        let on_sea = |c: &CellId| self.around(*c).iter().flatten().any(|n| sea.contains(n));
        let high = |c: &&CellId| self.cover[c.0] == Cover::Mountain;
        let coast = cells.iter().any(on_sea).then_some(Terrain::Coast);
        let range = cells.iter().filter(high).count() >= mountains;
        coast
            .into_iter()
            .chain(range.then_some(Terrain::Mountain))
            .collect()
    }

    /// The pieces of land, the largest first, each with its cells in order.
    #[must_use]
    pub fn pieces(&self) -> Vec<Vec<CellId>> {
        self.connected(|l, c| !l.is_sea(c))
    }

    /// The connected groups of the cells that `of` is true of.
    fn connected(&self, of: impl Fn(&Self, CellId) -> bool) -> Vec<Vec<CellId>> {
        let mut seen = vec![false; self.cover.len()];
        let mut out = Vec::new();
        for start in self.cells() {
            if seen[start.0] || !of(self, start) {
                continue;
            }
            seen[start.0] = true;
            let mut piece = vec![start];
            let mut at = 0;
            while let Some(&c) = piece.get(at) {
                at += 1;
                for n in self.around(c).into_iter().flatten() {
                    if !seen[n.0] && of(self, n) {
                        seen[n.0] = true;
                        piece.push(n);
                    }
                }
            }
            piece.sort_unstable();
            out.push(piece);
        }
        out.sort_by_key(|p| (Reverse(p.len()), p[0]));
        out
    }

    /// The shortest crossings that join every island to the rest: from a cell
    /// of the island to one of the land joined already.
    pub(super) fn crossings(&self) -> Vec<(CellId, CellId)> {
        // The nearest cells of two pieces are both on the shore.
        let mut pieces = self.pieces();
        for p in &mut pieces {
            p.retain(|c| is_shore(self, *c));
        }
        let mut pieces = pieces.into_iter().filter(|p| !p.is_empty());
        let mut joined = pieces.next().unwrap_or_default();
        let mut left: Vec<Vec<CellId>> = pieces.collect();
        let mut out = Vec::new();
        while !left.is_empty() {
            let nearest = (left.iter().enumerate())
                .flat_map(|(i, p)| p.iter().map(move |a| (i, *a)))
                .flat_map(|(i, a)| joined.iter().map(move |b| (self.apart(a, *b), a, *b, i)))
                .min();
            let Some((_, a, b, i)) = nearest else { break };
            out.push((a, b));
            joined.extend(left.remove(i));
        }
        out
    }
}

fn around((columns, rows): (usize, usize), c: usize) -> [Option<usize>; 6] {
    let (col, row) = (c % columns, c / columns);
    let odd = row % 2;
    // The columns to the east and west in the rows above and below.
    let (east, west) = (Some(col + odd), (col + odd).checked_sub(1));
    let (up, down) = (Some(row + 1), row.checked_sub(1));
    let sides = [
        (Some(col + 1), Some(row)),
        (east, up),
        (west, up),
        (col.checked_sub(1), Some(row)),
        (west, down),
        (east, down),
    ];
    sides.map(|(c, r)| {
        let (c, r) = (c?, r?);
        (c < columns && r < rows).then_some(r * columns + c)
    })
}

/// Smooth random heights between 0 and 1000, with hills about `size` half
/// cells apart.
fn noise((columns, rows): (usize, usize), size: usize, rng: &mut Stream) -> Vec<u32> {
    let (across, up) = ((2 * columns + 1) / size + 2, 2 * rows / size + 2);
    let hills: Vec<u32> = (0..across * up)
        .map(|_| rng.range_inclusive(0, 1000))
        .collect();
    let step = u32::try_from(size).unwrap_or(1);
    let height = |c: usize| {
        let (x, y) = (2 * (c % columns) + (c / columns) % 2, 2 * (c / columns));
        let (i, j) = (x / size, y / size);
        let part = |v: usize| u32::try_from(v % size).unwrap_or(0);
        let between = |a: u32, b: u32, part: u32| (a * (step - part) + b * part) / step;
        let row = |j: usize| between(hills[j * across + i], hills[j * across + i + 1], part(x));
        between(row(j), row(j + 1), part(y))
    };
    (0..columns * rows).map(height).collect()
}

/// The value that `percent` of the values lie below.
fn quantile(values: impl Iterator<Item = u32>, percent: u32) -> u32 {
    let mut all: Vec<u32> = values.collect();
    all.sort_unstable();
    let at = all.len() * percent as usize / 100;
    all.get(at).copied().unwrap_or(u32::MAX)
}

/// The land while it is being made.
struct Making<'a> {
    data: &'a MapData,
    land: Land,
    height: Vec<u32>,
}

impl Making<'_> {
    /// Raises the land out of the sea, which lies along one side of the map or
    /// two.
    fn raise(&mut self, rng: &mut Stream) {
        let (columns, rows) = (self.data.columns as usize, self.data.rows as usize);
        let layers = [(26, 4), (13, 5), (5, 2)].map(|(s, w)| (noise((columns, rows), s, rng), w));
        let first = rng.index(4);
        let second = rng
            .chance(self.data.second_sea)
            .then(|| (first + 1 + 2 * rng.index(2)) % 4);
        let slope = |c: usize| {
            let (col, row) = (c % columns, c / columns);
            // How far it is from a side, in thousandths of the way across.
            let from = |side: usize| match side {
                0 => (rows - 1 - row) * 1000 / rows,
                1 => (columns - 1 - col) * 1000 / columns,
                2 => row * 1000 / rows,
                _ => col * 1000 / columns,
            };
            let near = second.map_or(from(first), |s| from(first).min(from(s)));
            // It slopes down only near the sea.
            u32::try_from((near * 2).min(1000) * 6 / 10).unwrap_or(0)
        };
        self.height = (0..columns * rows)
            .map(|c| layers.iter().map(|(l, w)| l[c] * w).sum::<u32>() / 11 + slope(c))
            .collect();
        let share = rng.range_inclusive(self.data.sea_min, self.data.sea_max);
        let level = quantile(self.height.iter().copied(), share);
        for (cover, h) in self.land.cover.iter_mut().zip(&self.height) {
            *cover = if *h < level { Cover::Sea } else { Cover::Grass };
        }
        // Specks of land sink, and small ponds dry up.
        let small = self.data.smallest_island;
        let pieces = self.land.pieces();
        for p in pieces.iter().skip(1).filter(|p| p.len() < small) {
            for c in p {
                self.land.cover[c.0] = Cover::Sea;
            }
        }
        let waters = self.land.connected(Land::is_sea);
        for w in waters.iter().skip(1) {
            if w.len() < self.data.smallest_lake && !self.land.reaches_edge(w) {
                for c in w {
                    self.land.cover[c.0] = Cover::Grass;
                }
            }
        }
    }

    /// Islands off the coast, near enough to be reached.
    fn strew(&mut self, rng: &mut Stream) {
        for _ in 0..rng.range_inclusive(0, self.data.islands_max) {
            let land = &self.land;
            let dry: Vec<CellId> = land.cells().filter(|c| !land.is_sea(*c)).collect();
            let off = |c: CellId| dry.iter().map(|d| land.apart(c, *d)).min().unwrap_or(0);
            let far: Vec<usize> = land.cells().map(off).collect();
            let fits = |c: &CellId| (4..=8).contains(&far[c.0]) && !land.at_edge(*c);
            let places: Vec<CellId> = land.cells().filter(fits).collect();
            let Some(&start) = rng.choose(&places) else {
                return;
            };
            let size = rng.range_inclusive(self.data.island_min, self.data.island_max);
            let mut island = BTreeSet::from([start]);
            for _ in 1..size {
                // There is water on all sides of it.
                let beside = (island.iter()).flat_map(|c| self.land.around(*c));
                let beside: BTreeSet<CellId> = (beside.flatten())
                    .filter(|c| !island.contains(c) && far[c.0] > 1)
                    .collect();
                let beside: Vec<CellId> = beside.into_iter().collect();
                island.extend(rng.choose(&beside));
            }
            for c in island {
                self.land.cover[c.0] = Cover::Grass;
            }
        }
    }

    /// Ranges of mountains: long lines that seldom turn, wider in places.
    fn fold(&mut self, rng: &mut Stream) {
        let d = self.data;
        let main = self.land.pieces().into_iter().next().unwrap_or_default();
        for _ in 0..rng.range_inclusive(d.ranges_min, d.ranges_max) {
            let Some(&start) = rng.choose(&main) else {
                return;
            };
            let heading = rng.index(6);
            let length = rng.range_inclusive(d.range_length_min, d.range_length_max);
            // It runs both ways from where it starts.
            for heading in [heading, heading + 3] {
                let (mut at, mut heading) = (start, heading);
                for _ in 0..length / 2 {
                    self.land.cover[at.0] = Cover::Mountain;
                    for side in self.land.around(at).into_iter().flatten() {
                        if !self.land.is_sea(side) && rng.chance(d.range_width) {
                            self.land.cover[side.0] = Cover::Mountain;
                        }
                    }
                    let turn = if rng.chance(d.range_turns) {
                        1 + 4 * rng.index(2)
                    } else {
                        0
                    };
                    // The turn is of one step only: the range keeps its line.
                    let next = self.land.around(at)[(heading + turn) % 6];
                    let Some(next) = next.filter(|n| !self.land.is_sea(*n)) else {
                        break;
                    };
                    if turn != 0 && rng.chance(d.range_bends) {
                        heading += turn;
                    }
                    at = next;
                }
            }
        }
        for (h, cover) in self.height.iter_mut().zip(&self.land.cover) {
            if *cover == Cover::Mountain {
                *h += 1500;
            }
        }
    }

    /// Where the water of every cell runs to, with the cells in an order in
    /// which each comes after the one it runs to. Hollows fill up and run
    /// over at their lowest edge.
    fn drain(&self, rng: &mut Stream) -> (Vec<CellId>, Vec<Option<CellId>>) {
        let mut open = BTreeSet::new();
        // Small bumps keep rivers from running straight over the plains.
        let height: Vec<u32> = (self.height.iter())
            .map(|h| h + rng.range_inclusive(0, 250))
            .collect();
        let mut to: Vec<Option<CellId>> = vec![None; self.height.len()];
        let mut seen = vec![false; self.height.len()];
        for c in self.land.cells().filter(|c| !self.land.is_sea(*c)) {
            let shore = self.land.around(c).into_iter().flatten();
            to[c.0] = shore.into_iter().find(|n| self.land.is_sea(*n));
            // Water leaves the map only where it must.
            let out = self.land.at_edge(c).then_some(3000);
            if let Some(more) = to[c.0].map(|_| 0).or(out) {
                seen[c.0] = true;
                open.insert((height[c.0] + more, height[c.0], c));
            }
        }
        let mut order = Vec::new();
        while let Some((level, _, c)) = open.pop_first() {
            order.push(c);
            for n in self.land.beside(c) {
                if !seen[n.0] {
                    seen[n.0] = true;
                    to[n.0] = Some(c);
                    open.insert((height[n.0].max(level), height[n.0], n));
                }
            }
        }
        (order, to)
    }

    /// Rivers, where enough water comes together, and the plains along the
    /// largest.
    fn water(&mut self, rng: &mut Stream) {
        let d = self.data;
        let (order, to) = self.drain(rng);
        let mut flow = vec![0_u32; self.height.len()];
        for c in order.iter().rev() {
            // Mountains get more rain.
            flow[c.0] += if self.land.cover[c.0] == Cover::Mountain {
                3
            } else {
                1
            };
            if let Some(n) = to[c.0] {
                flow[n.0] += flow[c.0];
            }
        }
        let is_river = |c: CellId| !self.land.is_sea(c) && flow[c.0] >= d.river;
        let fed: BTreeSet<CellId> = (self.land.cells().filter(|c| is_river(*c)))
            .filter_map(|c| to[c.0])
            .collect();
        let mut sources: Vec<CellId> = self.land.cells().filter(|c| is_river(*c)).collect();
        sources.retain(|c| !fed.contains(c));
        // The river with the most cells keeps its line where two meet.
        let course = |c: CellId| std::iter::successors(Some(c), |x| to[x.0]);
        sources.sort_by_key(|c| (Reverse(course(*c).count()), *c));
        let mut wet = BTreeSet::new();
        let mut rivers = Vec::new();
        for s in sources {
            let mut line = Vec::new();
            for c in course(s) {
                line.push(c);
                if self.land.is_sea(c) || !wet.insert(c) {
                    break;
                }
            }
            if line.len() >= d.shortest_river {
                rivers.push(line);
            }
        }
        let large = |c: &CellId| flow[c.0] >= d.large_river && !self.land.is_sea(*c);
        let banks: Vec<CellId> = (rivers.iter().flatten().copied().filter(large))
            .flat_map(|c| self.land.beside(c).chain([c]).collect::<Vec<_>>())
            .collect();
        for c in banks {
            if self.land.cover[c.0] != Cover::Mountain && rng.chance(d.wide_valley) {
                self.land.cover[c.0] = Cover::Valley;
            }
        }
        self.land.rivers = rivers;
    }

    /// Forests, where it is wet enough: more of them near the sea.
    fn plant(&mut self, rng: &mut Stream) {
        let size = (self.data.columns as usize, self.data.rows as usize);
        let mut rain = noise(size, 9, rng);
        let mut far: Vec<Option<u32>> = vec![None; rain.len()];
        let mut open: VecDeque<CellId> = VecDeque::new();
        for c in self.land.cells().filter(|c| self.land.is_sea(*c)) {
            far[c.0] = Some(0);
            open.push_back(c);
        }
        while let Some(c) = open.pop_front() {
            for n in self.land.around(c).into_iter().flatten() {
                if far[n.0].is_none() {
                    far[n.0] = far[c.0].map(|d| d + 1);
                    open.push_back(n);
                }
            }
        }
        for (r, f) in rain.iter_mut().zip(&far) {
            *r += 60 * 8_u32.saturating_sub(f.unwrap_or(8));
        }
        let bare = |c: &CellId| self.land.cover[c.0] == Cover::Grass;
        let grass: Vec<CellId> = self.land.cells().filter(bare).collect();
        let dry = quantile(grass.iter().map(|c| rain[c.0]), 100 - self.data.forest);
        for c in grass {
            if rain[c.0] >= dry {
                self.land.cover[c.0] = Cover::Forest;
            }
        }
    }
}

/// Draws the land.
pub(super) fn draw_land(data: &MapData, rng: &mut Stream) -> Land {
    let (columns, rows) = (data.columns, data.rows);
    let line = 2 * columns + 2;
    let mut corners = Vec::new();
    for k in 0..=rows {
        for i in 0..line {
            let raised = if (i + k) % 2 == 0 { RISE } else { 0 };
            corners.push([
                i * CELL_WIDTH / 2 + rng.range_inclusive(0, 2 * JITTER),
                k * ROW_HEIGHT + raised + rng.range_inclusive(0, 2 * JITTER),
            ]);
        }
    }
    let mut making = Making {
        data,
        land: Land {
            columns,
            rows,
            frame: [
                CELL_WIDTH,
                ROW_HEIGHT,
                (columns - 1) * CELL_WIDTH,
                (rows - 1) * ROW_HEIGHT,
            ],
            cover: vec![Cover::Sea; (columns * rows) as usize],
            corners,
            rivers: Vec::new(),
        },
        height: Vec::new(),
    };
    making.raise(rng);
    making.strew(rng);
    making.fold(rng);
    making.water(rng);
    making.plant(rng);
    making.land
}

/// How hard it is to go over the land from one cell to the next.
pub(super) fn effort(land: &Land, a: CellId, b: CellId) -> u32 {
    let cost = |c: CellId| match land.cover[c.0] {
        Cover::Sea => 40,
        Cover::Mountain => 30,
        Cover::Forest => 13,
        Cover::Grass | Cover::Valley => 10,
    };
    u32::midpoint(cost(a), cost(b))
}

/// Gives every cell of the land to the nearest of the seats, as `cost` has
/// it, or to none if it cannot be reached by land.
fn divide(
    land: &Land,
    seats: &[CellId],
    cost: impl Fn(CellId, CellId) -> u32,
) -> Vec<Option<usize>> {
    let mut out = vec![None; land.cover.len()];
    let mut open: BTreeSet<(u32, usize, CellId)> = (seats.iter().enumerate())
        .map(|(i, c)| (0, i, *c))
        .collect();
    while let Some((far, i, c)) = open.pop_first() {
        if out[c.0].is_some() {
            continue;
        }
        out[c.0] = Some(i);
        for n in land.beside(c).filter(|n| out[n.0].is_none()) {
            open.insert((far + cost(c, n), i, n));
        }
    }
    out
}

/// The cell deepest inside a group of cells, and of those as deep the one
/// nearest its middle.
#[must_use]
pub fn heart(land: &Land, cells: &[CellId]) -> Option<CellId> {
    let inside: BTreeSet<CellId> = cells.iter().copied().collect();
    let mut depth: BTreeMap<CellId, u32> = BTreeMap::new();
    let mut open = VecDeque::new();
    for &c in &inside {
        let own = |n: &Option<CellId>| n.is_none_or(|n| inside.contains(&n));
        if !land.around(c).iter().all(own) {
            depth.insert(c, 0);
            open.push_back(c);
        }
    }
    while let Some(c) = open.pop_front() {
        for n in land.around(c).into_iter().flatten() {
            if inside.contains(&n) && !depth.contains_key(&n) {
                depth.insert(n, depth[&c] + 1);
                open.push_back(n);
            }
        }
    }
    let count = u32::try_from(inside.len()).ok()?;
    let sum = |axis: usize| inside.iter().map(|c| land.middle(*c)[axis]).sum::<u32>();
    let mean = [sum(0).checked_div(count)?, sum(1).checked_div(count)?];
    let off = |c: CellId| {
        let p = land.middle(c);
        let [dx, dy] = [0, 1].map(|axis| u64::from(p[axis].abs_diff(mean[axis])));
        dx * dx + dy * dy
    };
    (inside.iter().copied()).min_by_key(|c| (Reverse(depth.get(c).copied()), off(*c), *c))
}

/// The seats that the regions grow from: one on each large island, and the
/// rest far from each other.
fn seats(data: &MapData, land: &Land, rng: &mut Stream) -> Vec<CellId> {
    let count = rng.range_inclusive(data.regions_min, data.regions_max) as usize;
    let pieces = land.pieces();
    let large = pieces.iter().skip(1);
    let large = large.filter(|p| p.len() >= data.island_region);
    let mut out: Vec<CellId> = (large.take(count / 4))
        .filter_map(|p| heart(land, p))
        .collect();
    let main = pieces.first().map_or(&[][..], |p| p);
    while out.len() < count {
        let tries: Vec<CellId> = (0..12).filter_map(|_| rng.choose(main).copied()).collect();
        let lonely = |c: &CellId| out.iter().map(|o| land.apart(*c, *o)).min();
        let Some(best) = tries.into_iter().max_by_key(|c| (lonely(c), *c)) else {
            break;
        };
        if out.contains(&best) {
            break;
        }
        out.push(best);
    }
    out
}

/// What kind of land a region is, by what most tells it apart.
fn terrain(data: &MapData, land: &Land, cells: &[CellId], main: &BTreeSet<CellId>) -> Terrain {
    let of = |cover: Cover| cells.iter().filter(|c| land.cover[c.0] == cover).count();
    let share = |n: usize| n * 100 / cells.len().max(1);
    if cells.iter().all(|c| !main.contains(c)) {
        Terrain::Island
    } else if share(of(Cover::Mountain)) >= data.mountain_share {
        Terrain::Mountain
    } else if share(on_shore(land, cells)) >= data.coast_share {
        Terrain::Coast
    } else if share(of(Cover::Valley)) >= data.valley_share {
        Terrain::RiverValley
    } else if of(Cover::Forest) >= of(Cover::Grass) {
        Terrain::Forest
    } else {
        Terrain::Steppe
    }
}

pub(super) fn is_shore(land: &Land, c: CellId) -> bool {
    let mut around = land.around(c).into_iter().flatten();
    around.any(|n| land.is_sea(n))
}

fn on_shore(land: &Land, cells: &[CellId]) -> usize {
    cells.iter().filter(|c| is_shore(land, **c)).count()
}

/// The borders between regions: by land where their cells touch, hard where
/// most of that is in the mountains or a chance obstacle is in the way; and
/// by sea where there is no other way.
fn borders(data: &MapData, land: &Land, regions: &[Region], rng: &mut Stream) -> Vec<Border> {
    let mut of: Vec<Option<usize>> = vec![None; land.cover.len()];
    for (i, r) in regions.iter().enumerate() {
        for c in &r.cells {
            of[c.0] = Some(i);
        }
    }
    let mut sides: BTreeMap<(usize, usize), (u32, u32)> = BTreeMap::new();
    let high = |c: CellId| land.cover[c.0] == Cover::Mountain;
    for c in land.cells() {
        for n in land.beside(c) {
            if let (Some(a), Some(b)) = (of[c.0], of[n.0])
                && a < b
            {
                let (all, hard) = sides.entry((a, b)).or_default();
                *all += 1;
                *hard += u32::from(high(c) || high(n));
            }
        }
    }
    let mut out: Vec<Border> = (sides.into_iter())
        .map(|((a, b), (all, hard))| Border {
            between: [RegionId(a), RegionId(b)],
            hard: 2 * hard > all || rng.chance(data.hard_border),
            by_sea: false,
        })
        .collect();
    for (a, b) in land.crossings() {
        if let (Some(a), Some(b)) = (of[a.0], of[b.0])
            && a != b
        {
            let between = [RegionId(a.min(b)), RegionId(a.max(b))];
            if !out.iter().any(|x| x.between == between) {
                out.push(Border {
                    between,
                    hard: true,
                    by_sea: true,
                });
            }
        }
    }
    out
}

/// Divides the land into regions with borders in natural places.
pub(super) fn draw_regions(
    data: &WorldData,
    land: &Land,
    rng: &mut Stream,
) -> (Vec<Region>, Vec<Border>) {
    let m = &data.map;
    // Going into the mountains or out of them is what divides lands.
    let rough: Vec<u32> = land.cells().map(|_| rng.range_inclusive(0, 6)).collect();
    let cost = |a: CellId, b: CellId| {
        let high = |c: CellId| land.cover[c.0] == Cover::Mountain;
        10 + rough[b.0] + if high(a) == high(b) { 0 } else { m.foothills }
    };
    let mut seats = seats(m, land, rng);
    let mut of = divide(land, &seats, cost);
    let gather = |of: &[Option<usize>], n: usize| {
        let mut cells = vec![Vec::new(); n];
        for c in land.cells() {
            if let Some(i) = of[c.0] {
                cells[i].push(c);
            }
        }
        cells
    };
    // Moving the seats to the middle of their lands makes them more alike in
    // size.
    for _ in 0..2 {
        let cells = gather(&of, seats.len());
        for (s, cells) in seats.iter_mut().zip(&cells) {
            *s = heart(land, cells).unwrap_or(*s);
        }
        of = divide(land, &seats, cost);
    }
    // Small islands belong to the nearest shore.
    let settled: Vec<CellId> = land.cells().filter(|c| of[c.0].is_some()).collect();
    for piece in land.pieces() {
        if of[piece[0].0].is_none() {
            let ways = piece
                .iter()
                .flat_map(|a| settled.iter().map(move |b| (a, b)));
            let near = ways.min_by_key(|(a, b)| (land.apart(**a, **b), **b));
            let owner = near.and_then(|(_, b)| of[b.0]);
            for c in &piece {
                of[c.0] = owner;
            }
        }
    }
    let main: BTreeSet<CellId> = (land.pieces().into_iter().next())
        .unwrap_or_default()
        .into_iter()
        .collect();
    let mut regions: Vec<Region> = (gather(&of, seats.len()).into_iter().zip(&seats))
        .map(|(cells, &seat)| Region {
            named: None,
            terrain: terrain(m, land, &cells, &main),
            seat,
            cells,
        })
        .collect();
    let wet = |r: &Region| matches!(r.terrain, Terrain::Coast | Terrain::Island);
    if !regions.iter().any(wet)
        && let Some(r) = (regions.iter_mut()).max_by_key(|r| on_shore(land, &r.cells))
    {
        r.terrain = Terrain::Coast;
    }
    let borders = borders(m, land, &regions, rng);
    (regions, borders)
}
