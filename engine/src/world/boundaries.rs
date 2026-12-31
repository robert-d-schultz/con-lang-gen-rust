//! Where the boundaries of the peoples ran, cell by cell (docs/parts/world.md).
//!
//! `settlement` says who holds the seat of each region. The rest of a region
//! is anybody's: peoples press on each other all the time, and their
//! boundaries come to rest in the mountains, where one kind of country meets
//! another, or halfway between two that are equally strong. This changes no
//! holdings, and a language depends on it only for the things of the land
//! that its speakers know.

use std::cmp::Reverse;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::WorldData;
use super::land::{CellId, Cover, effort, is_shore};
use super::society::suits;
use super::{Folk, Holder, Land, RegionId, Terrain, World};
use crate::rng::{Seed, Stream};

/// Cells that came to a people at a date, and are its own until they come to
/// another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Territory {
    pub from_bp: u32,
    pub who: Holder,
    pub cells: Vec<CellId>,
}

/// A crossing by sea costs as much as this many steps of ten.
const BY_SEA: u32 = 40;

/// What a people brings to its boundaries at a time.
struct Power<'a> {
    folk: &'a Folk,
    /// How strong it is just then, in percent.
    vigour: u32,
    /// How far every cell is from the nearest of its seats.
    far: Vec<u32>,
}

struct Play<'a> {
    seed: Seed,
    data: &'a WorldData,
    world: &'a World,
    /// The land cells next to each, those over a strait among them.
    beside: Vec<Vec<CellId>>,
    /// How far every cell is from the seat of each region.
    far: Vec<Vec<u32>>,
    /// The region whose people always has a cell, if there is one.
    core: Vec<Option<RegionId>>,
    region_of: Vec<Option<RegionId>>,
    /// The kind of land that each cell is, for those who would live there.
    country: Vec<Terrain>,
    /// Every people so far, by number.
    peoples: Vec<Holder>,
    /// Who holds the seat of each region, by the number of the people.
    seats: Vec<usize>,
    /// The place of the holding that says so.
    holdings: Vec<usize>,
    /// Who has each cell; `None` for the sea.
    owner: Vec<Option<usize>>,
}

impl Play<'_> {
    fn number(&mut self, who: &Holder) -> usize {
        let known = self.peoples.iter().position(|p| p == who);
        known.unwrap_or_else(|| {
            self.peoples.push(who.clone());
            self.peoples.len() - 1
        })
    }

    fn lands(&self, people: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.seats.len()).filter(move |r| self.seats[*r] == people)
    }

    /// Hands over the lands that change hands at one date: the cells that the
    /// losers had in them, and if a people is left with no land, all it had.
    fn hand_over(&mut self, changes: &[usize]) {
        let mut heirs: BTreeMap<usize, Vec<CellId>> = BTreeMap::new();
        for &at in changes {
            let h = &self.world.holdings[at];
            let (region, new) = (h.region, self.number(&h.folk.who));
            let old = std::mem::replace(&mut self.seats[region.0], new);
            self.holdings[region.0] = at;
            if old == new {
                continue;
            }
            for &c in &self.world.regions[region.0].cells {
                if self.owner[c.0] == Some(old) || self.core[c.0] == Some(region) {
                    self.owner[c.0] = Some(new);
                    heirs.entry(old).or_default().push(c);
                }
            }
        }
        for (old, cells) in heirs {
            if self.lands(old).next().is_some() {
                continue;
            }
            let mut open: VecDeque<CellId> = cells.into();
            while let Some(c) = open.pop_front() {
                for &n in &self.beside[c.0] {
                    if self.owner[n.0] == Some(old) {
                        self.owner[n.0] = self.owner[c.0];
                        open.push_back(n);
                    }
                }
            }
        }
        self.join_up();
    }

    /// Gives the cells that are cut off from every seat of their people to
    /// those around them.
    fn join_up(&mut self) {
        let mut joined = vec![false; self.owner.len()];
        let mut open: Vec<CellId> = Vec::new();
        for r in &self.world.regions {
            joined[r.seat.0] = true;
            open.push(r.seat);
        }
        while let Some(c) = open.pop() {
            for &n in &self.beside[c.0] {
                if !joined[n.0] && self.owner[n.0] == self.owner[c.0] {
                    joined[n.0] = true;
                    open.push(n);
                }
            }
        }
        loop {
            let mut found = Vec::new();
            for c in self.world.land.cells() {
                if joined[c.0] || self.owner[c.0].is_none() {
                    continue;
                }
                let mut near: BTreeMap<usize, usize> = BTreeMap::new();
                for n in self.beside[c.0].iter().filter(|n| joined[n.0]) {
                    if let Some(p) = self.owner[n.0] {
                        *near.entry(p).or_default() += 1;
                    }
                }
                let most = near.into_iter().max_by_key(|(p, n)| (*n, Reverse(*p)));
                found.extend(most.map(|(p, _)| (c, p)));
            }
            if found.is_empty() {
                break;
            }
            for (c, p) in found {
                self.owner[c.0] = Some(p);
                joined[c.0] = true;
            }
        }
    }

    /// How strong a people is at a time, in percent.
    fn vigour(&self, people: usize, date_bp: u32) -> u32 {
        let b = &self.data.boundaries;
        let place = format!("{people}/{}", date_bp / b.vigour_years);
        let mut rng = Stream::derive(self.seed, "world/boundaries/vigour", &place);
        rng.range_inclusive(b.vigour_min, b.vigour_max)
    }

    /// The peoples that hold land at a time, by number.
    fn powers(&self, date_bp: u32) -> BTreeMap<usize, Power<'_>> {
        let mut out: BTreeMap<usize, Power<'_>> = BTreeMap::new();
        for (r, &people) in self.seats.iter().enumerate() {
            let far = &self.far[r];
            match out.entry(people) {
                Entry::Vacant(e) => {
                    e.insert(Power {
                        folk: &self.world.holdings[self.holdings[r]].folk,
                        vigour: self.vigour(people, date_bp),
                        far: far.clone(),
                    });
                }
                Entry::Occupied(mut e) => {
                    for (near, f) in e.get_mut().far.iter_mut().zip(far) {
                        *near = (*near).min(*f);
                    }
                }
            }
        }
        out
    }

    /// How good a claim a people has to a cell.
    fn claim(&self, people: usize, c: CellId, power: &Power<'_>) -> u64 {
        let own = (self.beside[c.0].iter().chain([&c]))
            .filter(|n| self.owner[n.0] == Some(people))
            .count();
        let suited = 6 + suits(self.data, self.country[c.0], power.folk.society.subsistence);
        let strength = 4 + u64::from(power.folk.society.polity.scale());
        let strength = strength * u64::from(suited) * u64::from(power.vigour);
        // Every cell about it that is a people's own is worth something,
        // which keeps boundaries short.
        strength * (2 + own as u64) * 1000 / u64::from(30 + power.far[c.0])
    }

    /// Looks at every cell on a boundary once, all as things stand at the
    /// start.
    fn press(&mut self, date_bp: u32, rng: &mut Stream) {
        let b = &self.data.boundaries;
        let powers = self.powers(date_bp);
        let mut yielded = Vec::new();
        for c in self.world.land.cells() {
            let Some(own) = self.owner[c.0].filter(|_| self.core[c.0].is_none()) else {
                continue;
            };
            let rivals = self.beside[c.0].iter().filter_map(|n| self.owner[n.0]);
            let rivals: BTreeSet<usize> = rivals.filter(|p| *p != own).collect();
            let claim = |p: usize| powers.get(&p).map_or(0, |x| self.claim(p, c, x));
            let best = rivals.into_iter().map(|p| (claim(p), Reverse(p))).max();
            let Some((theirs, Reverse(p))) = best else {
                continue;
            };
            if theirs * 100 > claim(own) * b.advantage_percent && rng.chance(b.yields) {
                yielded.push((c, p));
            }
        }
        for (c, p) in yielded {
            self.owner[c.0] = Some(p);
        }
        self.join_up();
    }

    /// Adds what has changed since `before` to the record.
    fn note(&self, date_bp: u32, before: &mut Vec<Option<usize>>, out: &mut Vec<Territory>) {
        let mut gained: BTreeMap<usize, Vec<CellId>> = BTreeMap::new();
        for c in self.world.land.cells() {
            if let Some(p) = self.owner[c.0].filter(|p| before[c.0] != Some(*p)) {
                gained.entry(p).or_default().push(c);
            }
        }
        out.extend(gained.into_iter().map(|(p, cells)| Territory {
            from_bp: date_bp,
            who: self.peoples[p].clone(),
            cells,
        }));
        before.clone_from(&self.owner);
    }
}

fn country(land: &Land, c: CellId) -> Terrain {
    match land.cover[c.0] {
        Cover::Mountain => Terrain::Mountain,
        Cover::Valley => Terrain::RiverValley,
        _ if is_shore(land, c) => Terrain::Coast,
        Cover::Forest => Terrain::Forest,
        Cover::Grass | Cover::Sea => Terrain::Steppe,
    }
}

/// How far every cell is from one.
fn distances(world: &World, beside: &[Vec<CellId>], from: CellId) -> Vec<u32> {
    let land = &world.land;
    let mut out = vec![u32::MAX / 2; beside.len()];
    let mut open = BTreeSet::from([(0, from)]);
    out[from.0] = 0;
    while let Some((far, c)) = open.pop_first() {
        if out[c.0] < far {
            continue;
        }
        for &n in &beside[c.0] {
            let touch = land.apart(c, n) == 1;
            let next = far + if touch { effort(land, c, n) } else { BY_SEA };
            if next < out[n.0] {
                out[n.0] = next;
                open.insert((next, n));
            }
        }
    }
    out
}

/// Plays how the boundaries moved from the first date to the present. The
/// holdings must be known.
pub(super) fn play(seed: Seed, data: &WorldData, world: &World) -> Vec<Territory> {
    let land = &world.land;
    let mut beside: Vec<Vec<CellId>> = land
        .cells()
        .map(|c| {
            if land.is_sea(c) {
                Vec::new()
            } else {
                land.beside(c).collect()
            }
        })
        .collect();
    for (a, b) in land.crossings() {
        beside[a.0].push(b);
        beside[b.0].push(a);
    }
    let Some(start_bp) = world.holdings.first().map(|h| h.from_bp) else {
        return Vec::new();
    };
    let mut region_of = vec![None; beside.len()];
    let mut core = vec![None; beside.len()];
    for (i, r) in world.regions.iter().enumerate() {
        for &c in &r.cells {
            region_of[c.0] = Some(RegionId(i));
        }
        // What can be reached from the seat within the region.
        let mut open = vec![r.seat];
        let mut rng = Stream::derive(seed, "world/boundaries/core", &i.to_string());
        for step in 0..=data.boundaries.core {
            for c in std::mem::take(&mut open) {
                // The outermost ring has gaps, or it would show as a hexagon.
                let gap = step > 1 && rng.chance(data.boundaries.core_gaps);
                if core[c.0].is_none() && !gap {
                    core[c.0] = Some(RegionId(i));
                    if step < data.boundaries.core {
                        let near = land.beside(c);
                        open.extend(near.filter(|n| region_of[n.0] == Some(RegionId(i))));
                    }
                }
            }
        }
    }
    let far = (world.regions.iter())
        .map(|r| distances(world, &beside, r.seat))
        .collect();
    let mut play = Play {
        seed,
        data,
        world,
        far,
        core,
        region_of,
        country: land.cells().map(|c| country(land, c)).collect(),
        peoples: Vec::new(),
        seats: vec![usize::MAX; world.regions.len()],
        holdings: vec![0; world.regions.len()],
        owner: vec![None; beside.len()],
        beside,
    };
    // At first every people has its regions as they are. There is one holding
    // for each of these; a split at the first date comes after them.
    let mut next = world.regions.len();
    for (at, h) in world.holdings.iter().take(next).enumerate() {
        play.seats[h.region.0] = play.number(&h.folk.who);
        play.holdings[h.region.0] = at;
    }
    for c in land.cells() {
        play.owner[c.0] = play.region_of[c.0].map(|r| play.seats[r.0]);
    }
    let mut rng = Stream::new(seed, "world/boundaries");
    for _ in 0..data.boundaries.settle {
        play.press(start_bp, &mut rng);
    }
    let mut out = Vec::new();
    let mut before = vec![None; play.owner.len()];
    // The first people may part at the first date, so what was before that
    // is told apart from what came of it by a year.
    play.note(start_bp + 1, &mut before, &mut out);
    let step = data.boundaries.step_years;
    let mut date = start_bp;
    loop {
        // What happened since the last step, date by date.
        while let Some(when) = (world.holdings.get(next))
            .map(|h| h.from_bp)
            .filter(|w| *w >= date)
        {
            let same = world.holdings[next..].iter();
            let count = same.take_while(|h| h.from_bp == when).count();
            let changes: Vec<usize> = (next..next + count).collect();
            play.hand_over(&changes);
            next += count;
            play.note(when, &mut before, &mut out);
        }
        for _ in 0..data.boundaries.passes {
            play.press(date, &mut rng);
        }
        play.note(date, &mut before, &mut out);
        if date == 0 {
            break;
        }
        date = (date - 1) / step * step;
    }
    out
}
