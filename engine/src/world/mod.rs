//! The world: a small map, a people for every language, and the events that
//! part them and bring them together (DESIGN.md "World seed", "M7 as
//! built").
//!
//! The world is laid over the family tree once the tree is drawn. At each
//! split one daughter's people stays where the parent's was, and the others
//! move to land nearby that no other people of the family has. All of it is
//! somebody's already: `settlement` tells whose, and what became of them.
//! Peoples of other families have land that this one never takes. A people then has neighbours, and may borrow words
//! from them, as its branch begins or later on it. A lender's branch always
//! began earlier, or was drawn to come first of those that began at once, so
//! there is an order in which every lender's language is known before it is
//! borrowed from.

pub mod catalogue;
mod settlement;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lexicon::catalogue::ConceptId;
use crate::rng::{Probability, Seed, Stream};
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

/// How a people is tied to its land.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Mobility {
    Nomadic,
    SemiNomadic,
    Settled,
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
    /// What the first people of the family to live there called it, or where
    /// none did, the nearest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What that means: a word for the land, or one for what it is like and
    /// one for the land.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meaning: Vec<ConceptId>,
    /// The language the name is from, by node id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_in: Option<String>,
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
    pub mobility: Mobility,
}

/// Who holds a land.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Holder {
    /// The speakers of a language of the family, by node id.
    Speakers { language: String },
    /// One of the peoples of another family, whose id is that of the
    /// language it is known by.
    Outside { family: String, people: u32 },
    /// A people of whose language nothing is known.
    Unknown { people: u32 },
}

impl Holder {
    /// Whether two peoples are one, or of one other family.
    #[must_use]
    pub fn is_kin(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Outside { family: a, .. }, Self::Outside { family: b, .. }) => a == b,
            _ => self == other,
        }
    }
}

/// A people of any descent, as it lived at some time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Folk {
    pub who: Holder,
    pub livelihood: Livelihood,
    pub society: Society,
    pub mobility: Mobility,
}

impl Folk {
    /// A people of the family.
    fn of(p: &People) -> Self {
        Self {
            who: Holder::Speakers {
                language: p.language.clone(),
            },
            livelihood: p.livelihood,
            society: p.society,
            mobility: p.mobility,
        }
    }
}

/// A region in the hands of one people, until the next holding of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Holding {
    pub region: RegionId,
    pub from_bp: u32,
    pub folk: Folk,
}

/// What became of a people whose land was taken. Peoples on the move give
/// way; settled ones fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Fate {
    /// It took the next land, whose people come next in the events.
    MovedOn { to: RegionId },
    /// It fell back on land of its own or of its kin.
    Withdrew { to: RegionId },
    /// It went beyond the map.
    Left,
    /// It tried to take the next land and was beaten.
    Broken { at: RegionId },
    /// It broke up among its neighbours.
    Scattered,
    /// It became one with those who came, without much of a war.
    Absorbed,
    /// It was conquered and lived on as subjects.
    Subjected,
    /// It was conquered, and the survivors fled.
    Fled { to: RegionId },
    /// It was destroyed.
    Destroyed,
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
    /// A land changed hands.
    Taking {
        region: RegionId,
        by: Folk,
        /// The land they came from; `None` if it is beyond the map.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        came_from: Option<RegionId>,
        /// Whose land it was.
        from: Folk,
        fate: Fate,
    },
    /// An attack on a people of the family that took no land.
    Raid {
        by: Folk,
        from: RegionId,
        region: RegionId,
        on: Folk,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorldEvent {
    pub date_bp: u32,
    pub event: Event,
}

/// A contact, as the people who borrowed see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meeting<'a> {
    pub date_bp: u32,
    pub lender: &'a str,
    pub relation: Relation,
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
    /// Who held which land from when, in order of date: every region has a
    /// holder from the first date on.
    pub holdings: Vec<Holding>,
    /// The peoples of other families that the family met, each in the part of
    /// its land that it held all along.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outsiders: Vec<People>,
    /// In order of date.
    pub events: Vec<WorldEvent>,
    /// The eras the family lived through, the oldest first.
    pub eras: Vec<Era>,
}

impl World {
    /// The people that speaks a language.
    #[must_use]
    pub fn people(&self, language: &str) -> Option<&People> {
        let mut all = self.peoples.iter().chain(&self.outsiders);
        all.find(|p| p.language == language)
    }

    /// Whether a language is one of another family.
    #[must_use]
    pub fn is_outside(&self, language: &str) -> bool {
        self.outsiders.iter().any(|p| p.language == language)
    }

    #[must_use]
    pub fn region(&self, id: RegionId) -> Option<&Region> {
        self.regions.get(id.0)
    }

    /// Who holds a region just after the events of a date.
    #[must_use]
    pub fn holder(&self, id: RegionId, date_bp: u32) -> Option<&Folk> {
        let mut latest_first = self.holdings.iter().rev();
        let h = latest_first.find(|h| h.region == id && h.from_bp >= date_bp)?;
        Some(&h.folk)
    }

    /// The regions that border on one.
    #[must_use]
    pub fn neighbours(&self, id: RegionId) -> Vec<RegionId> {
        let beside = self.borders.iter().filter_map(|b| match b.between {
            [a, b] if a == id => Some(b),
            [a, b] if b == id => Some(a),
            _ => None,
        });
        beside.collect()
    }

    /// The column and row of a region on the grid, from the bottom left.
    #[must_use]
    pub fn cell(&self, id: RegionId) -> (u32, u32) {
        self.region(id).map_or((0, 0), |r| (r.x / CELL, r.y / CELL))
    }

    /// The cell next to a region whose land is not on the map, if there is
    /// one: the way in and out.
    #[must_use]
    pub fn beyond(&self, id: RegionId) -> Option<(u32, u32)> {
        let (c, r) = self.cell(id);
        let (columns, rows) = (self.width / CELL, self.height / CELL);
        let known: BTreeSet<(u32, u32)> = (0..self.regions.len())
            .map(|i| self.cell(RegionId(i)))
            .collect();
        let around = [
            (c.checked_sub(1), Some(r)),
            (Some(c), r.checked_add(1)),
            (c.checked_add(1), Some(r)),
            (Some(c), r.checked_sub(1)),
        ];
        let mut cells = around.into_iter().filter_map(|(c, r)| Some((c?, r?)));
        cells.find(|x| x.0 < columns && x.1 < rows && !known.contains(x))
    }

    /// Whom a language borrowed words from on its branch, in order.
    #[must_use]
    pub fn meetings(&self, language: &str) -> Vec<Meeting<'_>> {
        let met = self.events.iter().filter_map(|e| match &e.event {
            Event::Contact {
                borrower,
                lender,
                relation,
            } if borrower == language => Some(Meeting {
                date_bp: e.date_bp,
                lender,
                relation: *relation,
            }),
            _ => None,
        });
        met.collect()
    }

    /// The things of the land that a people does not know, since they are
    /// found neither where it lives nor next to it.
    #[must_use]
    pub fn unknown(&self, data: &WorldData, language: &str) -> BTreeSet<ConceptId> {
        let Some(home) = self.people(language).map(|p| p.home) else {
            return BTreeSet::new();
        };
        let near: BTreeSet<Terrain> = (self.neighbours(home).into_iter())
            .chain([home])
            .filter_map(|r| Some(self.region(r)?.terrain))
            .collect();
        let absent = (data.lands.iter()).filter(|l| !l.terrains.iter().any(|t| near.contains(t)));
        absent.flat_map(|l| l.concepts.iter().cloned()).collect()
    }

    /// What it costs to go from one region to every other, and the region
    /// each is reached from.
    pub(crate) fn ways(
        &self,
        data: &WorldData,
        from: RegionId,
    ) -> BTreeMap<RegionId, (u32, RegionId)> {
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
                meaning: Vec::new(),
                named_in: None,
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
        holdings: Vec::new(),
        outsiders: Vec::new(),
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
            mobility: data.peoples.mobility_of(livelihood),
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

/// Settles peoples of other families in land where nobody of this one ever
/// lives, the nearest the likeliest.
fn settle_outsiders(data: &WorldData, world: &mut World, date_bp: u32, rng: &mut Stream) {
    let n = rng.range_inclusive(data.outsiders.min, data.outsiders.max);
    for k in 1..=n {
        let taken: BTreeSet<RegionId> = (world.peoples.iter().chain(&world.outsiders))
            .map(|p| p.home)
            .collect();
        let beside = |r: RegionId| {
            let mut borders = world.borders.iter().map(|b| b.between);
            let inside = |x: RegionId| world.peoples.iter().any(|p| p.home == x);
            borders.any(|[a, b]| (a == r && inside(b)) || (b == r && inside(a)))
        };
        let free: Vec<(RegionId, u32)> = (0..world.regions.len())
            .map(RegionId)
            .filter(|r| !taken.contains(r))
            .map(|r| (r, if beside(r) { 4 } else { 1 }))
            .collect();
        let Some(&(home, _)) = rng.choose_weighted(&free, |(_, w)| *w) else {
            return;
        };
        let livelihood = draw_livelihood(data, world.regions[home.0].terrain, None, rng);
        world.outsiders.push(People {
            language: format!("x{k}"),
            home,
            livelihood,
            society: draw_society(data, date_bp, livelihood, rng),
            mobility: data.peoples.mobility_of(livelihood),
        });
    }
}

/// Draws whom a people borrows from at a date on its branch, if anyone.
/// `first` holds the languages whose branches come before its own.
fn meet(
    data: &WorldData,
    world: &World,
    all: &[Span<'_>],
    at: usize,
    (date_bp, chance): (u32, Probability),
    (first, before): (&dyn Fn(usize) -> bool, &[WorldEvent]),
    rng: &mut Stream,
) -> Option<WorldEvent> {
    let borrower = &all[at].shape.id;
    let me = world.people(borrower)?;
    let known = |id: &str| {
        before
            .iter()
            .any(|e| matches!(&e.event, Event::Contact { lender, .. } if lender == id))
    };
    let family = all
        .iter()
        .enumerate()
        // Peoples of a branch that had begun already and had not ended.
        // The parent's is over.
        .filter(|(k, s)| {
            s.start_bp.is_some_and(|b| b > date_bp)
                && s.shape.date_bp <= date_bp
                && all[at].parent != Some(*k)
                && first(*k)
        })
        .map(|(_, s)| s.shape.id.as_str());
    let outside = world.outsiders.iter().map(|p| p.language.as_str());
    let met: Vec<(&People, u32)> = family
        .chain(outside)
        .filter(|id| !known(id))
        .filter_map(|id| Some((world.people(id)?, world.distance(data, borrower, id)?)))
        .filter(|(_, near)| *near > 0)
        .collect();
    if met.is_empty() || !rng.chance(chance) {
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

/// The contacts of a branch: as it begins, and at the start of any later
/// epoch.
fn meet_all(
    seed: Seed,
    data: &WorldData,
    world: &World,
    all: &[Span<'_>],
    (at, places): (usize, &[(Reverse<u32>, u32)]),
    epoch_years: u32,
) -> Vec<WorldEvent> {
    let Some(start) = all[at].start_bp else {
        return Vec::new();
    };
    let id = &all[at].shape.id;
    let years = start.saturating_sub(all[at].shape.date_bp);
    let first = |k: usize| places[k] < places[at];
    let mut out: Vec<WorldEvent> = Vec::new();
    for epoch in 0..years.div_ceil(epoch_years.max(1)) {
        if out.len() >= data.contact.most {
            break;
        }
        let (name, chance) = if epoch == 0 {
            (format!("world/contact/{id}"), data.contact.chance)
        } else {
            (format!("world/contact/{id}/{epoch}"), data.contact.later)
        };
        let mut rng = Stream::new(seed, &name);
        let when = (start - epoch * epoch_years, chance);
        out.extend(meet(data, world, all, at, when, (&first, &out), &mut rng));
    }
    out
}

/// Draws the world of a family whose tree is `shape`, and whose history runs
/// in epochs of `epoch_years`.
#[must_use]
pub fn draw(seed: Seed, data: &WorldData, shape: &Shape, epoch_years: u32) -> World {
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
        mobility: data.peoples.mobility_of(livelihood),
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

    let mut rng = Stream::new(seed, "world/outsiders");
    settle_outsiders(data, &mut world, shape.date_bp, &mut rng);
    (world.holdings, world.events) = settlement::play(seed, data, &world, &all);

    // Which of two branches comes first, for one to borrow from the other:
    // the older, and of two that begin at once the one drawn to.
    let places: Vec<(Reverse<u32>, u32)> = all
        .iter()
        .map(|s| {
            let mut rng = Stream::derive(seed, "world/contact/order", &s.shape.id);
            let start = s.start_bp.unwrap_or(u32::MAX);
            (Reverse(start), rng.range_inclusive(0, u32::MAX - 1))
        })
        .collect();
    let contacts: Vec<WorldEvent> = (0..all.len())
        .flat_map(|at| meet_all(seed, data, &world, &all, (at, &places), epoch_years))
        .collect();
    world.events.extend(contacts);
    // At one date the splits stay before the contacts they led to, and what
    // came of a split or a taking right after it.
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
                let years = cat.sound_changes.timing.epoch_years;
                let world = draw(Seed(s), &cat.world, &shape, years);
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
        let (mut contacts, mut outside) = (0, 0);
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
                    let b = find(borrower);
                    assert!(b.start_bp >= Some(e.date_bp), "seed {seed}");
                    assert!(b.shape.date_bp < e.date_bp, "seed {seed}");
                    if w.is_outside(lender) {
                        outside += 1;
                        continue;
                    }
                    assert!(find(lender).start_bp >= b.start_bp, "seed {seed}");
                    assert!(find(lender).start_bp > Some(e.date_bp), "seed {seed}");
                    assert!(find(lender).shape.date_bp <= e.date_bp, "seed {seed}");
                }
            }
        }
        // Most families have contact in them.
        assert!(contacts > 300, "{contacts} contacts in 300 families");
        assert!(outside > 100, "{outside} contacts with other families");
    }

    /// Peoples of other families have land that no people of this one ever
    /// had, and nearly every family has one.
    #[test]
    fn outsiders_live_apart() {
        let mut with = 0;
        for (seed, (_, w)) in worlds(300).iter().enumerate() {
            with += usize::from(!w.outsiders.is_empty());
            let homes: BTreeSet<RegionId> = w.peoples.iter().map(|p| p.home).collect();
            assert!(
                w.outsiders.iter().all(|p| !homes.contains(&p.home)),
                "seed {seed}"
            );
        }
        assert!(with > 270, "{with} of 300 families have neighbours");
    }

    #[test]
    fn foragers_form_no_states() {
        for (_, w) in worlds(300) {
            for p in &w.peoples {
                assert!(p.livelihood != Livelihood::Forager || p.society <= Society::Tribe);
            }
        }
    }

    /// Every region has a holder at every date, and a people of the family
    /// holds its home from the start of its branch to its end.
    #[test]
    fn all_land_is_settled_at_all_times() {
        for (seed, (shape, w)) in worlds(300).iter().enumerate() {
            let regions = || (0..w.regions.len()).map(RegionId);
            assert!(w.holdings.is_sorted_by_key(|h| Reverse(h.from_bp)));
            for r in regions() {
                assert!(w.holder(r, shape.date_bp).is_some(), "seed {seed}: {r:?}");
            }
            let mut all = Vec::new();
            spans(shape, None, &mut all);
            for (s, p) in all.iter().zip(&w.peoples) {
                let start = s.start_bp.unwrap_or(shape.date_bp);
                let holds = |r: RegionId, date: u32| {
                    let folk = w.holder(r, date).expect("a holder");
                    matches!(&folk.who, Holder::Speakers { language } if *language == p.language)
                };
                let last = if s.shape.date_bp == 0 {
                    0
                } else {
                    s.shape.date_bp + 1
                };
                // A branch may be as short as a year on paper.
                if last <= start && s.parent.is_some() {
                    assert!(holds(p.home, start) && holds(p.home, last), "seed {seed}");
                }
                if s.shape.date_bp > 0 {
                    let left = regions().filter(|r| holds(*r, s.shape.date_bp)).count();
                    assert_eq!(left, 0, "seed {seed}: {} is over", p.language);
                }
            }
            for p in &w.outsiders {
                for h in w.holdings.iter().filter(|h| h.region == p.home) {
                    let own = matches!(&h.folk.who, Holder::Outside { family, .. } if *family == p.language);
                    assert!(own, "seed {seed}: {} lost its land", p.language);
                }
            }
        }
    }

    /// Whoever moves takes somebody's land; peoples on the move give way and
    /// settled ones fight; and one who moved on is the next to take land.
    #[test]
    fn land_is_taken_from_somebody() {
        let (mut chains, mut fights, mut raids, mut takings) = (0, 0, 0, 0);
        for (seed, (_, w)) in worlds(300).iter().enumerate() {
            for (i, e) in w.events.iter().enumerate() {
                let (region, by, came_from, from, fate) = match &e.event {
                    Event::Taking {
                        region,
                        by,
                        came_from,
                        from,
                        fate,
                    } => (region, by, came_from, from, fate),
                    Event::Raid {
                        by,
                        from,
                        region,
                        on,
                    } => {
                        raids += 1;
                        assert!(!matches!(by.who, Holder::Speakers { .. }), "seed {seed}");
                        assert!(matches!(on.who, Holder::Speakers { .. }), "seed {seed}");
                        assert!(w.neighbours(*from).contains(region), "seed {seed}");
                        continue;
                    }
                    Event::Split { migrations, .. } => {
                        for m in migrations {
                            let took = w.events.iter().any(|x| {
                                matches!(&x.event, Event::Taking { by, region, .. }
                                    if x.date_bp == e.date_bp
                                        && Some(region) == m.path.last()
                                        && by.who == Holder::Speakers { language: m.language.clone() })
                            });
                            assert!(took, "seed {seed}: {} took no land", m.language);
                        }
                        continue;
                    }
                    Event::Contact { .. } => continue,
                };
                takings += 1;
                assert_ne!(by.who, from.who, "seed {seed}");
                if let Some(c) = came_from {
                    assert!(w.neighbours(*c).contains(region), "seed {seed}");
                }
                let family = matches!(from.who, Holder::Speakers { .. });
                let fought = matches!(
                    fate,
                    Fate::Absorbed | Fate::Subjected | Fate::Fled { .. } | Fate::Destroyed
                );
                let settled = family || from.mobility == Mobility::Settled;
                assert_eq!(fought, settled, "seed {seed}: {from:?} {fate:?}");
                fights += usize::from(fought);
                if let Fate::MovedOn { to } = fate {
                    chains += 1;
                    let Event::Taking {
                        region: next, by, ..
                    } = &w.events[i + 1].event
                    else {
                        panic!("seed {seed}: nobody moved on")
                    };
                    assert_eq!((next, &by.who), (to, &from.who), "seed {seed}");
                }
            }
        }
        assert!(takings > 3000, "{takings} takings");
        assert!(
            chains > 300 && fights > 600 && raids > 100,
            "{chains} {fights} {raids}"
        );
    }
}
