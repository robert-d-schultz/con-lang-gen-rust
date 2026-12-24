//! The world: a small map, a people for every language, and the events that
//! part them and bring them together (DESIGN.md "World seed", "M7 as
//! built").
//!
//! The world is laid over the family tree once the tree is drawn. At each
//! split one daughter's people stays where the parent's was, and the others
//! move to free land nearby. A people then has neighbours, and may borrow
//! words from one of them at the start of its branch. Its lender's branch
//! always began earlier, so there is an order in which every lender's
//! language is known before it is borrowed from.

pub mod catalogue;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lexicon::catalogue::ConceptId;
use crate::rng::{Seed, Stream};
use crate::tree::Shape;
use catalogue::WorldData;

/// The width and height of a cell of the map, in map units.
pub const CELL: u32 = 200;

/// A kind of land.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Terrain {
    Coast,
    Island,
    Steppe,
    Forest,
    Mountain,
    RiverValley,
}

impl Terrain {
    pub const ALL: [Self; 6] = [
        Self::Coast,
        Self::Island,
        Self::Steppe,
        Self::Forest,
        Self::Mountain,
        Self::RiverValley,
    ];
}

/// How a people lives.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Livelihood {
    Forager,
    Herder,
    Farmer,
    Trader,
}

impl Livelihood {
    pub const ALL: [Self; 4] = [Self::Forager, Self::Herder, Self::Farmer, Self::Trader];
}

/// How large a society a people forms, smallest first.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Society {
    Band,
    Tribe,
    Chiefdom,
    State,
}

/// Why part of a people left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Motive {
    Crowding,
    Drought,
    War,
    Pasture,
    Trade,
}

/// A side of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    North,
    East,
    South,
    West,
}

/// A region, by its place in `World::regions`.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct RegionId(pub usize);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Region {
    /// What the first people to live there called it; `None` for a region
    /// where nobody of the family ever lived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub terrain: Terrain,
    /// Its place on the map, in units from the south-western corner.
    pub x: u32,
    pub y: u32,
}

/// Two regions that touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Border {
    pub between: [RegionId; 2],
    /// Whether it is hard to cross.
    pub hard: bool,
}

/// The speakers of one language, from the start of its branch to its date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct People {
    /// The language's node id.
    pub language: String,
    pub home: RegionId,
    pub livelihood: Livelihood,
    pub society: Society,
}

/// A people's move to a new land.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Migration {
    /// The node id of the language those who left came to speak.
    pub language: String,
    /// The regions of the way, from the old home to the new.
    pub path: Vec<RegionId>,
}

/// What two peoples in contact were to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// Neighbours on equal terms.
    Neighbours,
    /// The lender was the dominant people.
    Dominance,
}

/// Something that happened in the world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// A people parted, and its language with it.
    Split {
        /// The language that split, by node id.
        language: String,
        motive: Motive,
        /// The daughter whose people stayed.
        stayed: String,
        migrations: Vec<Migration>,
    },
    /// One people began to borrow words from another.
    Contact {
        borrower: String,
        lender: String,
        relation: Relation,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorldEvent {
    pub date_bp: u32,
    pub event: Event,
}

/// A named stretch of time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Era {
    pub name: String,
    /// When it began; it lasted until the next.
    pub from_bp: u32,
}

/// The world of a family.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct World {
    /// The size of the map, in units.
    pub width: u32,
    pub height: u32,
    /// The side the sea is on.
    pub sea: Side,
    pub regions: Vec<Region>,
    pub borders: Vec<Border>,
    /// One for each language, parents before daughters.
    pub peoples: Vec<People>,
    /// In order of date.
    pub events: Vec<WorldEvent>,
    /// The eras the family lived through, the oldest first.
    pub eras: Vec<Era>,
}

impl World {
    /// The people that speaks a language.
    #[must_use]
    pub fn people(&self, language: &str) -> Option<&People> {
        self.peoples.iter().find(|p| p.language == language)
    }

    #[must_use]
    pub fn region(&self, id: RegionId) -> Option<&Region> {
        self.regions.get(id.0)
    }

    /// Who a language borrowed words from.
    #[must_use]
    pub fn lender(&self, language: &str) -> Option<(&str, Relation)> {
        self.events.iter().find_map(|e| match &e.event {
            Event::Contact {
                borrower,
                lender,
                relation,
            } if borrower == language => Some((lender.as_str(), *relation)),
            _ => None,
        })
    }

    /// What it costs to go from one region to every other, and the region
    /// each is reached from.
    fn ways(&self, data: &WorldData, from: RegionId) -> BTreeMap<RegionId, (u32, RegionId)> {
        let mut found = BTreeMap::new();
        let mut open = BTreeSet::from([(0, from, from)]);
        while let Some((cost, at, via)) = open.pop_first() {
            if found.contains_key(&at) {
                continue;
            }
            found.insert(at, (cost, via));
            for b in &self.borders {
                let [x, y] = b.between;
                let next = if x == at {
                    y
                } else if y == at {
                    x
                } else {
                    continue;
                };
                let step = if b.hard {
                    data.map.hard_cost
                } else {
                    data.map.easy_cost
                };
                open.insert((cost + step, next, at));
            }
        }
        found
    }

    /// Whether two peoples live near enough to have dealings.
    #[must_use]
    pub fn in_reach(&self, data: &WorldData, a: &str, b: &str) -> bool {
        self.distance(data, a, b).is_some()
    }

    /// How far apart two peoples live, if they are in reach of each other.
    fn distance(&self, data: &WorldData, a: &str, b: &str) -> Option<u32> {
        let (a, b) = (self.people(a)?, self.people(b)?);
        let trades = [a, b].iter().any(|p| p.livelihood == Livelihood::Trader);
        let reach = if trades {
            data.contact.trader_reach
        } else {
            data.contact.reach
        };
        let &(cost, _) = self.ways(data, a.home).get(&b.home)?;
        (cost <= reach).then_some(cost)
    }

    /// The concepts a people knows best, by its livelihood and its land.
    #[must_use]
    pub fn specialties(&self, data: &WorldData, language: &str) -> BTreeSet<ConceptId> {
        let Some(p) = self.people(language) else {
            return BTreeSet::new();
        };
        let land = self.region(p.home).map(|r| r.terrain);
        let by_land = land.and_then(|t| data.specialties.terrains.get(&t));
        let by_living = data.specialties.livelihoods.get(&p.livelihood);
        by_land
            .into_iter()
            .chain(by_living)
            .flatten()
            .cloned()
            .collect()
    }
}

/// Draws the regions and their borders.
fn draw_map(data: &WorldData, rng: &mut Stream) -> World {
    let m = &data.map;
    let sea = *rng
        .choose(&[Side::North, Side::East, Side::South, Side::West])
        .unwrap_or(&Side::West);
    let on_sea = |(c, r): (u32, u32)| match sea {
        Side::North => r + 1 == m.rows,
        Side::East => c + 1 == m.columns,
        Side::South => r == 0,
        Side::West => c == 0,
    };
    let all = (0..m.rows).flat_map(|r| (0..m.columns).map(move |c| (c, r)));
    let touch = |a: (u32, u32), b: (u32, u32)| a.0.abs_diff(b.0) + a.1.abs_diff(b.1) == 1;
    // The land grows cell by cell from the sea, so it is in one piece.
    let shore: Vec<(u32, u32)> = all.clone().filter(|&c| on_sea(c)).collect();
    let mut cells: BTreeSet<(u32, u32)> = rng.choose(&shore).copied().into_iter().collect();
    let n = rng.range_inclusive(m.regions_min, m.regions_max);
    for _ in 1..n {
        let free: Vec<(u32, u32)> = all
            .clone()
            .filter(|c| !cells.contains(c) && cells.iter().any(|d| touch(*c, *d)))
            .collect();
        cells.extend(rng.choose(&free));
    }
    let cells: Vec<(u32, u32)> = cells.into_iter().collect();
    let regions: Vec<Region> = cells
        .iter()
        .map(|&cell| {
            let terrain = rng
                .choose_weighted(&Terrain::ALL, |t| {
                    data.terrains
                        .get(t)
                        .map_or(0, |d| if on_sea(cell) { d.sea } else { d.inland })
                })
                .copied()
                .unwrap_or(Terrain::Forest);
            let mut place =
                |at: u32| at * CELL + CELL / 2 - m.jitter + rng.range_inclusive(0, 2 * m.jitter);
            Region {
                name: None,
                terrain,
                x: place(cell.0),
                y: place(cell.1),
            }
        })
        .collect();
    let rugged = |i: usize| {
        data.terrains
            .get(&regions[i].terrain)
            .is_some_and(|t| t.rugged)
    };
    let mut borders = Vec::new();
    for a in 0..cells.len() {
        for b in a + 1..cells.len() {
            if touch(cells[a], cells[b]) {
                borders.push(Border {
                    between: [RegionId(a), RegionId(b)],
                    hard: rng.chance(m.hard_border) || rugged(a) || rugged(b),
                });
            }
        }
    }
    World {
        width: m.columns * CELL,
        height: m.rows * CELL,
        sea,
        regions,
        borders,
        peoples: Vec::new(),
        events: Vec::new(),
        eras: Vec::new(),
    }
}

const LIVELIHOODS: [Livelihood; 4] = [
    Livelihood::Forager,
    Livelihood::Herder,
    Livelihood::Farmer,
    Livelihood::Trader,
];
const SOCIETIES: [Society; 4] = [
    Society::Band,
    Society::Tribe,
    Society::Chiefdom,
    Society::State,
];

/// How well a livelihood suits a region.
fn suits(data: &WorldData, terrain: Terrain, l: Livelihood) -> u32 {
    let land = data.terrains.get(&terrain);
    land.and_then(|t| t.livelihoods.get(&l).copied())
        .unwrap_or(0)
}

/// How a people lives in a region, given how its forebears lived.
fn draw_livelihood(
    data: &WorldData,
    terrain: Terrain,
    before: Option<Livelihood>,
    rng: &mut Stream,
) -> Livelihood {
    let weight = |l: &Livelihood| {
        let familiar = if before == Some(*l) {
            data.peoples.familiar
        } else {
            1
        };
        suits(data, terrain, *l) * familiar
    };
    rng.choose_weighted(&LIVELIHOODS, weight)
        .copied()
        .or(before)
        .unwrap_or(Livelihood::Farmer)
}

fn draw_society(data: &WorldData, date_bp: u32, l: Livelihood, rng: &mut Stream) -> Society {
    let era = data.eras.iter().rev().find(|e| e.from_bp >= date_bp);
    let era = era.or(data.eras.first());
    let weight = |s: &Society| {
        if l == Livelihood::Forager && *s > data.peoples.largest_foragers {
            return 0;
        }
        era.and_then(|e| e.sizes.get(s).copied()).unwrap_or(0)
    };
    rng.choose_weighted(&SOCIETIES, weight)
        .copied()
        .unwrap_or(Society::Band)
}

/// A branch of the tree, as the world sees it.
struct Span<'a> {
    shape: &'a Shape,
    parent: Option<usize>,
    /// When it began; `None` for the root.
    start_bp: Option<u32>,
}

fn spans<'a>(shape: &'a Shape, parent: Option<(usize, u32)>, out: &mut Vec<Span<'a>>) {
    let at = out.len();
    out.push(Span {
        shape,
        parent: parent.map(|(p, _)| p),
        start_bp: parent.map(|(_, date)| date),
    });
    for c in &shape.children {
        spans(c, Some((at, shape.date_bp)), out);
    }
}

/// Moves the daughters of a split language to their lands.
fn split(
    data: &WorldData,
    world: &mut World,
    all: &[Span<'_>],
    at: usize,
    placed: &mut BTreeMap<usize, People>,
    rng: &mut Stream,
) {
    let shape = all[at].shape;
    let date_bp = shape.date_bp;
    let Some(before) = placed.get(&at).cloned() else {
        return;
    };
    let daughters: Vec<usize> = (0..all.len())
        .filter(|&k| all[k].parent == Some(at))
        .collect();
    let motive = rng
        .choose_weighted(&data.motives, |m| {
            let fits = m.livelihoods.is_empty() || m.livelihoods.contains(&before.livelihood);
            if fits { m.weight } else { 0 }
        })
        .map_or(Motive::Crowding, |m| m.motive);
    let stayed = daughters[rng.index(daughters.len())];
    let ways = world.ways(data, before.home);
    let mut migrations = Vec::new();
    for &k in &daughters {
        let language = all[k].shape.id.clone();
        let mut home = before.home;
        if k != stayed {
            // Land where nobody lives after the split. A people that
            // parts on the same date still leaves some of its own behind.
            let taken: BTreeSet<RegionId> = placed
                .iter()
                .filter(|(j, _)| {
                    let s = all[**j].shape;
                    s.date_bp < date_bp || (s.date_bp == date_bp && !s.children.is_empty())
                })
                .map(|(_, p)| p.home)
                .chain([before.home])
                .collect();
            let free: Vec<(RegionId, u32)> = ways
                .iter()
                .filter(|(r, _)| !taken.contains(r))
                .map(|(r, (cost, _))| (*r, *cost))
                .collect();
            let weight = |&(r, cost): &(RegionId, u32)| {
                let near = 3600 / (cost * cost).max(1);
                near * (1 + suits(data, world.regions[r.0].terrain, before.livelihood))
            };
            if let Some(&(r, _)) = rng.choose_weighted(&free, weight) {
                home = r;
                let mut path = vec![r];
                let mut here = r;
                while let Some(&(_, via)) = ways.get(&here).filter(|(_, via)| *via != here) {
                    path.push(via);
                    here = via;
                }
                path.reverse();
                migrations.push(Migration {
                    language: language.clone(),
                    path,
                });
            }
        }
        let terrain = world.regions[home.0].terrain;
        let settled = home == before.home && rng.chance(data.peoples.keep_livelihood);
        let livelihood = if settled {
            before.livelihood
        } else {
            draw_livelihood(data, terrain, Some(before.livelihood), rng)
        };
        let people = People {
            language,
            home,
            livelihood,
            society: draw_society(data, date_bp, livelihood, rng),
        };
        placed.insert(k, people);
    }
    world.events.push(WorldEvent {
        date_bp,
        event: Event::Split {
            language: shape.id.clone(),
            motive,
            stayed: all[stayed].shape.id.clone(),
            migrations,
        },
    });
}

/// Draws whom a people borrows from when its branch begins, if anyone.
fn meet(
    data: &WorldData,
    world: &World,
    all: &[Span<'_>],
    at: usize,
    rng: &mut Stream,
) -> Option<WorldEvent> {
    let date_bp = all[at].start_bp?;
    let borrower = &all[at].shape.id;
    let me = world.people(borrower)?;
    let met: Vec<(&People, u32)> = all
        .iter()
        .enumerate()
        // Peoples of a branch that had begun already and had not ended.
        // The sisters' has only now begun; the parent's is over.
        .filter(|(k, s)| {
            s.start_bp.is_some_and(|b| b > date_bp)
                && s.shape.date_bp <= date_bp
                && all[at].parent != Some(*k)
        })
        .filter_map(|(_, s)| {
            let near = world.distance(data, borrower, &s.shape.id)?;
            Some((world.people(&s.shape.id)?, near))
        })
        .filter(|(_, near)| *near > 0)
        .collect();
    if met.is_empty() || !rng.chance(data.contact.chance) {
        return None;
    }
    // Large and near peoples have the most to give.
    let &(lender, _) = rng.choose_weighted(&met, |(p, near)| 12 * (1 + p.society as u32) / near)?;
    let dominant = lender.society > me.society && rng.chance(data.contact.dominance);
    Some(WorldEvent {
        date_bp,
        event: Event::Contact {
            borrower: borrower.clone(),
            lender: lender.language.clone(),
            relation: if dominant {
                Relation::Dominance
            } else {
                Relation::Neighbours
            },
        },
    })
}

/// Draws the world of a family whose tree is `shape`.
#[must_use]
pub fn draw(seed: Seed, data: &WorldData, shape: &Shape) -> World {
    let mut world = draw_map(data, &mut Stream::new(seed, "world/map"));
    let mut all = Vec::new();
    spans(shape, None, &mut all);

    // The proto-language's homeland.
    let mut rng = Stream::new(seed, "world/homeland");
    let home = RegionId(rng.index(world.regions.len()));
    let livelihood = draw_livelihood(data, world.regions[home.0].terrain, None, &mut rng);
    let first = People {
        language: shape.id.clone(),
        home,
        livelihood,
        society: draw_society(data, shape.date_bp, livelihood, &mut rng),
    };
    let mut placed = BTreeMap::from([(0, first)]);

    // The splits, the earliest first, so that every people alive at the time
    // has its land.
    let mut order: Vec<usize> = (0..all.len())
        .filter(|&k| !all[k].shape.children.is_empty())
        .collect();
    order.sort_by_key(|&k| (Reverse(all[k].shape.date_bp), k));
    for at in order {
        let mut rng = Stream::new(seed, &format!("world/split/{}", all[at].shape.id));
        split(data, &mut world, &all, at, &mut placed, &mut rng);
    }
    world.peoples = placed.into_values().collect();

    let contacts: Vec<WorldEvent> = (0..all.len())
        .filter_map(|at| {
            let mut rng = Stream::new(seed, &format!("world/contact/{}", all[at].shape.id));
            meet(data, &world, &all, at, &mut rng)
        })
        .collect();
    world.events.extend(contacts);
    // At one date the splits stay before the contacts they led to.
    world.events.sort_by_key(|e| Reverse(e.date_bp));

    let until = |i: usize| data.eras.get(i + 1).map_or(0, |e| e.from_bp);
    world.eras = data
        .eras
        .iter()
        .enumerate()
        .filter(|(i, _)| until(*i) < shape.date_bp)
        .map(|(_, e)| Era {
            name: e.name.clone(),
            from_bp: e.from_bp.min(shape.date_bp),
        })
        .collect();
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::tree;

    fn worlds(n: u64) -> Vec<(Shape, World)> {
        let cat = Catalogue::load_default().expect("data loads");
        (0..n)
            .map(|s| {
                let shape = tree::draw(&cat.family.tree, &mut Stream::new(Seed(s), "tree"));
                let world = draw(Seed(s), &cat.world, &shape);
                (shape, world)
            })
            .collect()
    }

    #[test]
    fn the_land_is_in_one_piece_and_on_the_sea() {
        let cat = Catalogue::load_default().expect("data loads");
        for (seed, (_, w)) in worlds(300).iter().enumerate() {
            let reached = w.ways(&cat.world, RegionId(0));
            assert_eq!(reached.len(), w.regions.len(), "seed {seed}");
            let wet = |r: &Region| matches!(r.terrain, Terrain::Coast | Terrain::Island);
            assert!(w.regions.iter().any(wet), "seed {seed}");
        }
    }

    /// Every language has a people, and no two peoples share a land at one
    /// time.
    #[test]
    fn peoples_have_lands_of_their_own() {
        for (seed, (shape, w)) in worlds(500).iter().enumerate() {
            let mut all = Vec::new();
            spans(shape, None, &mut all);
            assert_eq!(all.len(), w.peoples.len(), "seed {seed}");
            for (i, a) in all.iter().enumerate() {
                for (j, b) in all.iter().enumerate().skip(i + 1) {
                    let start = |s: &Span<'_>| s.start_bp.unwrap_or(u32::MAX);
                    let overlap = start(a) > b.shape.date_bp && start(b) > a.shape.date_bp;
                    assert!(
                        !overlap || w.peoples[i].home != w.peoples[j].home,
                        "seed {seed}: {} and {}",
                        a.shape.id,
                        b.shape.id
                    );
                }
            }
        }
    }

    #[test]
    fn migrations_follow_borders_from_home_to_home() {
        for (seed, (_, w)) in worlds(300).iter().enumerate() {
            for e in &w.events {
                let Event::Split {
                    language,
                    stayed,
                    migrations,
                    ..
                } = &e.event
                else {
                    continue;
                };
                let home = |id: &str| w.people(id).expect("a people").home;
                assert_eq!(home(language), home(stayed), "seed {seed}");
                for m in migrations {
                    assert_eq!(m.path.first(), Some(&home(language)), "seed {seed}");
                    assert_eq!(m.path.last(), Some(&home(&m.language)), "seed {seed}");
                    for step in m.path.windows(2) {
                        let there = |b: &Border| {
                            b.between == [step[0], step[1]] || b.between == [step[1], step[0]]
                        };
                        assert!(w.borders.iter().any(there), "seed {seed}");
                    }
                }
            }
        }
    }

    /// A lender's branch had begun before its borrower's and was not over,
    /// so the languages can be grown in an order that knows every lender.
    #[test]
    fn lenders_are_older_and_still_there() {
        let mut contacts = 0;
        for (seed, (shape, w)) in worlds(300).iter().enumerate() {
            let mut all = Vec::new();
            spans(shape, None, &mut all);
            let find = |id: &str| all.iter().find(|s| s.shape.id == id).expect("a node");
            for e in &w.events {
                if let Event::Contact {
                    borrower, lender, ..
                } = &e.event
                {
                    contacts += 1;
                    assert_eq!(find(borrower).start_bp, Some(e.date_bp), "seed {seed}");
                    assert!(find(lender).start_bp > Some(e.date_bp), "seed {seed}");
                    assert!(find(lender).shape.date_bp <= e.date_bp, "seed {seed}");
                }
            }
        }
        // Most families have contact in them.
        assert!(contacts > 300, "{contacts} contacts in 300 families");
    }

    #[test]
    fn foragers_form_no_states() {
        for (_, w) in worlds(300) {
            for p in &w.peoples {
                assert!(p.livelihood != Livelihood::Forager || p.society <= Society::Tribe);
            }
        }
    }
}
