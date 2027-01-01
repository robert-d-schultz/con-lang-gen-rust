//! The world: the land, a people for every language, and the events that
//! part them and bring them together (docs/parts/world.md).
//!
//! The world is laid over the family tree once the tree is drawn. `land`
//! makes a coast with mountains and rivers and divides it into regions.
//! `expansion` gives the peoples of the family their homes and the lands
//! they spread to, and parts them where a language splits. Some peoples
//! found states and rule others (`realms`), and in the last centuries all
//! land comes under one (`states`). All land is somebody's at all
//! times: `settlement` tells whose, and what became of them, and
//! `boundaries` where one people's territory ended and the next began. A
//! people has neighbours, and may borrow words from them, as its branch
//! begins or later on it, and more from its rulers. There is an order in
//! which every lender's language is known before it is borrowed from.

pub mod boundaries;
pub mod catalogue;
pub mod culture;
mod expansion;
pub mod land;
mod realms;
mod settlement;
pub mod society;
mod states;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lexicon::catalogue::ConceptId;
use crate::rng::{Probability, Seed, Stream};
use crate::tree::Shape;
pub use boundaries::Territory;
use catalogue::WorldData;
pub use culture::Culture;
use expansion::Lands;
pub use land::{CellId, Cover, Land};
pub use realms::{Downfall, Province, Realm};
use society::Setting;
pub use society::{Descent, Polity, Pursuit, Settlement, Society, Subsistence};
pub use states::State;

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

/// Where on the map something lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Centre,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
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
    /// The realm they ruled broke up.
    Partition,
    /// Nobody left: they had spread so far that the speech of one land grew
    /// away from that of another.
    Distance,
}

/// What was found at a site.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    Settlement,
    Camp,
    Cemetery,
    Hoard,
}

/// A region, by its place in `World::regions`.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct RegionId(pub usize);

/// What a place is called, and by whom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PlaceName {
    pub name: String,
    /// What it means: a word for the place, or one for what it is like and
    /// one for the place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meaning: Vec<ConceptId>,
    /// The language the name is from, by node id.
    pub named_in: String,
}

/// A stretch of land that one people can settle. Its name is what the first
/// people of the family to live there called it, or where none did, the
/// nearest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Region {
    #[serde(flatten)]
    pub named: Option<PlaceName>,
    pub terrain: Terrain,
    /// The cell in the middle of it, which stands for the whole in deciding
    /// who holds it.
    pub seat: CellId,
    pub cells: Vec<CellId>,
}

impl Region {
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.named.as_ref().map(|n| n.name.as_str())
    }
}

/// Two regions that touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Border {
    pub between: [RegionId; 2],
    /// Whether it is hard to cross.
    pub hard: bool,
    /// Whether there is only a way by sea.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_sea: bool,
}

/// The speakers of one language, from the start of its branch to its date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct People {
    /// The language's node id.
    pub language: String,
    pub home: RegionId,
    pub society: Society,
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
    /// Whether these are the speakers of a language, or of one of another
    /// family by its id.
    #[must_use]
    pub fn speaks(&self, id: &str) -> bool {
        match self {
            Self::Speakers { language } => language == id,
            Self::Outside { family, .. } => family == id,
            Self::Unknown { .. } => false,
        }
    }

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
    pub society: Society,
}

impl Folk {
    /// A people of the family.
    fn of(p: &People) -> Self {
        Self {
            who: Holder::Speakers {
                language: p.language.clone(),
            },
            society: p.society,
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
    /// It lived on, and took over the language of the realm that ruled it.
    Assimilated,
}

/// A people's move to a new land.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Migration {
    /// The node id of the language those who left came to speak.
    pub language: String,
    /// The regions of the way, from the old home to the new.
    pub path: Vec<RegionId>,
}

/// Part of a people whose language became another in a land they held
/// already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Parted {
    /// The node id of the language they came to speak.
    pub language: String,
    pub home: RegionId,
}

/// What two peoples in contact were to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// Neighbours on equal terms.
    Neighbours,
    /// The lender was the dominant people.
    Dominance,
    /// The lender's realm ruled the borrowers.
    Rule,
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
        /// The daughter spoken in the old home.
        stayed: String,
        /// Those of the people who moved to new lands.
        migrations: Vec<Migration>,
        /// Those who stayed in other lands of the people.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        parted: Vec<Parted>,
    },
    /// One people began to borrow words from another.
    Contact {
        borrower: String,
        lender: String,
        relation: Relation,
        /// When the lender's state came to rule the borrowers, under `Rule`.
        /// Its influence may have begun earlier.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        conquest_bp: Option<u32>,
    },
    /// A land changed hands.
    Taking {
        region: RegionId,
        by: Folk,
        /// The land they came from; `None` if it is beyond the map. It is
        /// next to the one taken, unless that was ruled from there.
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
    /// When the lender's state came to rule the borrowers, if it did.
    pub conquest_bp: Option<u32>,
}

/// A time in which the state of one people ruled the home of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule<'a> {
    /// The language of the rulers, by node id.
    pub ruler: &'a str,
    pub name: Option<&'a str>,
    pub empire: bool,
    /// Whether it is a state of the last centuries, not a realm.
    pub modern: bool,
    pub from_bp: u32,
    /// 0 if it lasts.
    pub to_bp: u32,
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
    pub land: Land,
    pub regions: Vec<Region>,
    pub borders: Vec<Border>,
    /// One for each language, parents before daughters.
    pub peoples: Vec<People>,
    /// Who held which land from when, in order of date: every region has a
    /// holder from the first date on.
    pub holdings: Vec<Holding>,
    /// The cells that each people gained, in order of date. The first entries
    /// are of the year before the first date, when nobody had parted yet.
    pub territories: Vec<Territory>,
    /// The peoples of other families that the family met, each in the part of
    /// its land that it held all along.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outsiders: Vec<People>,
    /// The states that ruled other peoples, in the order they were founded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub realms: Vec<Realm>,
    /// The states that all land belongs to today, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<State>,
    /// In order of date.
    pub events: Vec<WorldEvent>,
    /// The eras the family lived through, the oldest first.
    pub eras: Vec<Era>,
    /// The archaeological culture that the first people is put down to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub culture: Option<Culture>,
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

    /// The realm that a region is a province of just after the events of a
    /// date.
    #[must_use]
    pub fn realm_over(&self, id: RegionId, date_bp: u32) -> Option<&Realm> {
        self.realms.iter().find(|r| r.ruled(id, date_bp))
    }

    /// The realm that the speakers of a language founded, if they did.
    #[must_use]
    pub fn realm_of(&self, language: &str) -> Option<&Realm> {
        self.realms.iter().find(|r| r.ruler == language)
    }

    /// The state that the people of a language has today, if it has one.
    #[must_use]
    pub fn state_of(&self, language: &str) -> Option<&State> {
        (self.states.iter()).find(|s| s.language() == Some(language))
    }

    /// The state that a land belongs to today.
    #[must_use]
    pub fn state_over(&self, id: RegionId) -> Option<&State> {
        (self.states.iter()).find(|s| s.today().any(|r| r == id))
    }

    /// The times in which others whose language is known ruled the speakers
    /// of a language, whose branch lasted from one date to another.
    #[must_use]
    pub fn rules_over(&self, language: &str, (start, end): (u32, u32)) -> Vec<Rule<'_>> {
        let Some(home) = self.people(language).map(|p| p.home) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for r in self.realms.iter().filter(|r| r.ruler != language) {
            for p in r.provinces.iter().filter(|p| p.region == home) {
                out.push(Rule {
                    ruler: &r.ruler,
                    name: r.name.as_deref(),
                    empire: r.empire,
                    modern: false,
                    from_bp: p.from_bp.min(start),
                    to_bp: p.to_bp.max(end),
                });
            }
        }
        // One that goes on from a realm has been counted.
        for s in self.states.iter().filter(|s| s.realm.is_none()) {
            let Some(ruler) = s.language().filter(|l| *l != language) else {
                continue;
            };
            for p in s.lands.iter().filter(|p| p.region == home) {
                out.push(Rule {
                    ruler,
                    name: s.name(),
                    empire: false,
                    modern: true,
                    from_bp: p.from_bp.min(start),
                    to_bp: p.to_bp.max(end),
                });
            }
        }
        out.retain(|r| r.from_bp > r.to_bp);
        out.sort_by_key(|r| Reverse(r.from_bp));
        out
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

    /// Whether a region's land goes on beyond the map: a way in and out.
    #[must_use]
    pub fn reaches_beyond(&self, id: RegionId) -> bool {
        (self.region(id)).is_some_and(|r| self.land.reaches_edge(&r.cells))
    }

    /// Where on the map a group of cells lies: in the middle quarter of it
    /// each way, or to a side of that.
    #[must_use]
    pub fn side(&self, cells: &[CellId]) -> Side {
        let [left, low, right, high] = self.land.frame;
        let count = u32::try_from(cells.len()).unwrap_or(u32::MAX).max(1);
        let place = |axis: usize, from: u32, to: u32| {
            let middles = cells.iter().map(|c| self.land.middle(*c)[axis]);
            let mean = middles.sum::<u32>() / count;
            let (eighth, middle) = ((to - from) / 8, u32::midpoint(from, to));
            if mean > middle + eighth {
                1
            } else if mean + eighth < middle {
                -1
            } else {
                0
            }
        };
        match (place(0, left, right), place(1, low, high)) {
            (0, 1) => Side::North,
            (1, 1) => Side::NorthEast,
            (1, 0) => Side::East,
            (1, -1) => Side::SouthEast,
            (0, -1) => Side::South,
            (-1, -1) => Side::SouthWest,
            (-1, 0) => Side::West,
            (-1, 1) => Side::NorthWest,
            _ => Side::Centre,
        }
    }

    /// Who had each cell of the land just after the events of a date; `None`
    /// for the sea.
    #[must_use]
    pub fn owners(&self, date_bp: u32) -> Vec<Option<&Holder>> {
        let mut out = vec![None; self.land.cover.len()];
        for t in self.territories.iter().filter(|t| t.from_bp >= date_bp) {
            for c in &t.cells {
                out[c.0] = Some(&t.who);
            }
        }
        out
    }

    /// The regions that the speakers of a language, or the peoples of another
    /// family, held just after the events of a date.
    #[must_use]
    pub fn lands(&self, language: &str, date_bp: u32) -> Vec<RegionId> {
        let all = (0..self.regions.len()).map(RegionId);
        all.filter(|r| (self.holder(*r, date_bp)).is_some_and(|f| f.who.speaks(language)))
            .collect()
    }

    /// Every region that they ever held, in the order they came to it.
    #[must_use]
    pub fn lands_ever(&self, language: &str) -> Vec<RegionId> {
        let mut out = Vec::new();
        for h in &self.holdings {
            if h.folk.who.speaks(language) && !out.contains(&h.region) {
                out.push(h.region);
            }
        }
        out
    }

    /// Whom a language borrowed words from on its branch, in order.
    #[must_use]
    pub fn meetings(&self, language: &str) -> Vec<Meeting<'_>> {
        let met = self.events.iter().filter_map(|e| match &e.event {
            Event::Contact {
                borrower,
                lender,
                relation,
                conquest_bp,
            } if borrower == language => Some(Meeting {
                date_bp: e.date_bp,
                lender,
                relation: *relation,
                conquest_bp: *conquest_bp,
            }),
            _ => None,
        });
        met.collect()
    }

    /// The things of the land that a people does not know, since they are
    /// found neither in its own country at any time nor in the regions next
    /// to it. Its own it knows cell by cell, the others by their kind.
    #[must_use]
    pub fn unknown(&self, data: &WorldData, language: &str) -> BTreeSet<ConceptId> {
        let lands = self.lands_ever(language);
        if lands.is_empty() {
            return BTreeSet::new();
        }
        let held = lands.iter().filter_map(|r| self.region(*r));
        let own: BTreeSet<CellId> = (self.territories.iter())
            .filter(|t| t.who.speaks(language))
            .flat_map(|t| &t.cells)
            .chain(held.flat_map(|r| &r.cells))
            .copied()
            .collect();
        let mut near = self.land.sights(&own, data.map.mountains_known);
        near.extend(
            (lands.iter())
                .flat_map(|r| self.neighbours(*r).into_iter().chain([*r]))
                .filter_map(|r| Some(self.region(r)?.terrain)),
        );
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

    /// Whether two peoples ever had lands near enough to have dealings.
    #[must_use]
    pub fn in_reach(&self, data: &WorldData, a: &str, b: &str) -> bool {
        let lands = (self.lands_ever(a), self.lands_ever(b));
        self.distance(data, (a, b), &lands).is_some()
    }

    /// How far apart the lands of two peoples lie, if they are in reach of
    /// each other.
    fn distance(
        &self,
        data: &WorldData,
        (a, b): (&str, &str),
        lands: &(Vec<RegionId>, Vec<RegionId>),
    ) -> Option<u32> {
        let (a, b) = (self.people(a)?, self.people(b)?);
        let trades = [a, b].iter().any(|p| p.society.trades(data));
        let reach = if trades {
            data.contact.trader_reach
        } else {
            data.contact.reach
        };
        let ways = lands.0.iter().map(|r| self.ways(data, *r));
        let costs = ways.filter_map(|w| {
            let there = lands.1.iter().filter_map(|r| w.get(r));
            there.map(|(cost, _)| *cost).min()
        });
        costs.min().filter(|cost| *cost <= reach)
    }

    /// The concepts a people knows best, by how it lives and its land.
    #[must_use]
    pub fn specialties(&self, data: &WorldData, language: &str) -> BTreeSet<ConceptId> {
        let Some(p) = self.people(language) else {
            return BTreeSet::new();
        };
        let land = self.region(p.home).map(|r| r.terrain);
        let by_land = land.and_then(|t| data.specialties.terrains.get(&t));
        let by_living = data.subsistence.get(&p.society.subsistence);
        let by_living = by_living.map(|s| &s.words);
        let by_pursuit = p.society.pursuit_data(data).map(|p| &p.words);
        by_land
            .into_iter()
            .chain(by_living)
            .chain(by_pursuit)
            .flatten()
            .cloned()
            .collect()
    }
}

/// Draws the land and its regions.
fn draw_map(data: &WorldData, rng: &mut Stream) -> World {
    let land = land::draw_land(&data.map, rng);
    let (regions, borders) = land::draw_regions(data, &land, rng);
    World {
        land,
        regions,
        borders,
        peoples: Vec::new(),
        holdings: Vec::new(),
        territories: Vec::new(),
        outsiders: Vec::new(),
        realms: Vec::new(),
        states: Vec::new(),
        events: Vec::new(),
        eras: Vec::new(),
        culture: None,
    }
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

/// Settles peoples of other families in lands that nobody of this one ever
/// takes, those near its homeland the likeliest.
fn settle_outsiders(
    data: &WorldData,
    world: &mut World,
    homeland: RegionId,
    date_bp: u32,
    rng: &mut Stream,
) {
    let ways = world.ways(data, homeland);
    let n = rng.range_inclusive(data.outsiders.min, data.outsiders.max);
    for k in 1..=n {
        let taken: BTreeSet<RegionId> = (world.outsiders.iter().map(|p| p.home))
            .chain([homeland])
            .collect();
        let free: Vec<(RegionId, u32)> = (ways.iter())
            .filter(|(r, _)| !taken.contains(r))
            .map(|(r, (cost, _))| (*r, 60 / (cost * cost).max(1)))
            .collect();
        let Some(&(home, _)) = rng.choose_weighted(&free, |(_, w)| *w) else {
            return;
        };
        let terrain = world.regions[home.0].terrain;
        world.outsiders.push(People {
            language: format!("x{k}"),
            home,
            society: society::draw(data, Setting::new(terrain, date_bp), rng),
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
    let own = world.lands(borrower, date_bp);
    let near = |id: &str| {
        let lands = (own.clone(), world.lands(id, date_bp));
        world.distance(data, (borrower, id), &lands)
    };
    let met: Vec<(&People, u32)> = family
        .chain(outside)
        .filter(|id| !known(id))
        .filter_map(|id| Some((world.people(id)?, near(id)?)))
        .filter(|(_, near)| *near > 0)
        .collect();
    if met.is_empty() || !rng.chance(chance) {
        return None;
    }
    // Large and near peoples have the most to give.
    let &(lender, _) =
        rng.choose_weighted(&met, |(p, near)| 12 * (1 + p.society.polity.scale()) / near)?;
    let dominant = lender.society.polity.scale() > me.society.polity.scale()
        && rng.chance(data.contact.dominance);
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
            conquest_bp: None,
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
    (at, places): (usize, &[usize]),
    epoch_years: u32,
    ruled: Vec<WorldEvent>,
) -> Vec<WorldEvent> {
    let Some(start) = all[at].start_bp else {
        return Vec::new();
    };
    let id = &all[at].shape.id;
    let years = start.saturating_sub(all[at].shape.date_bp);
    let first = |k: usize| places[k] < places[at];
    let mut out = ruled;
    for epoch in 0..years.div_ceil(epoch_years.max(1)) {
        if out.len() >= data.contact.most {
            break;
        }
        // One people at a time.
        let date_bp = start - epoch * epoch_years;
        if out.iter().any(|e| e.date_bp == date_bp) {
            continue;
        }
        let (name, chance) = if epoch == 0 {
            (format!("world/contact/{id}"), data.contact.chance)
        } else {
            (format!("world/contact/{id}/{epoch}"), data.contact.later)
        };
        let mut rng = Stream::new(seed, &name);
        let when = (date_bp, chance);
        out.extend(meet(data, world, all, at, when, (&first, &out), &mut rng));
    }
    out
}

/// The contacts of the family's peoples with those who ruled them, by
/// branch, if the language was still spoken. Each is dated to the first
/// influence: the start of an epoch, up to `lead_years` before the conquest.
fn meet_rulers(
    data: &WorldData,
    world: &World,
    all: &[Span<'_>],
    epoch_years: u32,
) -> Vec<Vec<WorldEvent>> {
    let mut out: Vec<Vec<WorldEvent>> = vec![Vec::new(); all.len()];
    for (s, met) in all.iter().zip(&mut out) {
        let (id, end) = (&s.shape.id, s.shape.date_bp);
        let Some(start) = s.start_bp else { continue };
        for rule in world.rules_over(id, (start, end)) {
            let epochs = 0..(start - end).div_ceil(epoch_years.max(1));
            let mut dates = epochs.map(|e| start - e * epoch_years);
            let date = dates.find(|d| *d <= rule.from_bp + data.realms.lead_years);
            let Some(date_bp) = date.filter(|d| *d > rule.to_bp) else {
                continue;
            };
            let ruler = all.iter().find(|x| x.shape.id == rule.ruler);
            let spoken = ruler.is_none_or(|x| {
                x.start_bp.is_some_and(|b| b > date_bp) && x.shape.date_bp <= date_bp
            });
            let known = |e: &WorldEvent| {
                e.date_bp == date_bp
                    || matches!(&e.event, Event::Contact { lender, .. } if *lender == rule.ruler)
            };
            if spoken && !met.iter().any(known) {
                met.push(WorldEvent {
                    date_bp,
                    event: Event::Contact {
                        borrower: id.clone(),
                        lender: rule.ruler.to_owned(),
                        relation: Relation::Rule,
                        conquest_bp: Some(rule.from_bp),
                    },
                });
            }
        }
    }
    out
}

/// The place of each branch in the order in which the languages can be
/// known: after its parent and after its rulers, and otherwise the older
/// first, and of two that begin at once the one drawn to. A contact with
/// rulers whose own language cannot be known before is left out.
fn know_order(seed: Seed, all: &[Span<'_>], ruled: &mut [Vec<WorldEvent>]) -> Vec<usize> {
    let mut before: Vec<BTreeSet<usize>> =
        all.iter().map(|s| s.parent.into_iter().collect()).collect();
    for (k, met) in ruled.iter_mut().enumerate() {
        met.retain(|e| {
            let Event::Contact { lender, .. } = &e.event else {
                return false;
            };
            let Some(l) = all.iter().position(|s| s.shape.id == *lender) else {
                return true;
            };
            // Whether the lender waits for the borrower.
            let (mut open, mut seen) = (vec![l], BTreeSet::new());
            while let Some(x) = open.pop() {
                if seen.insert(x) {
                    open.extend(&before[x]);
                }
            }
            let fits = !seen.contains(&k);
            if fits {
                before[k].insert(l);
            }
            fits
        });
    }
    let key = |k: usize| {
        let mut rng = Stream::derive(seed, "world/contact/order", &all[k].shape.id);
        let start = all[k].start_bp.unwrap_or(u32::MAX);
        (Reverse(start), rng.range_inclusive(0, u32::MAX - 1), k)
    };
    let mut waiting: BTreeSet<_> = (0..all.len()).map(key).collect();
    let mut places = vec![0; all.len()];
    let mut done = BTreeSet::new();
    while let Some(next) = (waiting.iter().copied()).find(|(.., k)| before[*k].is_subset(&done)) {
        waiting.remove(&next);
        places[next.2] = done.len();
        done.insert(next.2);
    }
    debug_assert!(waiting.is_empty(), "a language waits for itself");
    places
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
    // One in the middle of the map, so that there is room on all sides: as
    // few as can be of it and its neighbours run on beyond the map.
    let cut = |r: &RegionId| {
        let near = world.neighbours(*r).into_iter().chain([*r]);
        near.filter(|n| world.reaches_beyond(*n)).count()
    };
    let mut central: Vec<RegionId> = (0..world.regions.len()).map(RegionId).collect();
    let fewest = central.iter().map(cut).min();
    central.retain(|r| Some(cut(r)) == fewest);
    let home = rng.choose(&central).copied().unwrap_or(RegionId(0));
    let terrain = world.regions[home.0].terrain;
    let first = People {
        language: shape.id.clone(),
        home,
        society: society::draw(data, Setting::new(terrain, shape.date_bp), &mut rng),
    };
    let mut rng = Stream::new(seed, "world/outsiders");
    settle_outsiders(data, &mut world, home, shape.date_bp, &mut rng);
    let lands = expansion::play(seed, data, &mut world, &all, first);
    world.realms = realms::play(seed, data, &world, &all, &lands);
    for e in &mut world.events {
        if let Event::Split {
            language, motive, ..
        } = &mut e.event
        {
            let realm = world.realms.iter().find(|r| r.ruler == *language);
            if realm.is_some_and(|r| r.downfall == Some(Downfall::Divided)) {
                *motive = Motive::Partition;
            }
        }
    }
    (world.holdings, world.events) = settlement::play(seed, data, &world, &all, &lands);
    realms::measure(data, &mut world);
    world.territories = boundaries::play(seed, data, &world);
    world.states = states::play(seed, data, &world);

    // Which of two branches comes first, for one to borrow from the other.
    let mut ruled = meet_rulers(data, &world, &all, epoch_years);
    let places = know_order(seed, &all, &mut ruled);
    let contacts: Vec<WorldEvent> = (ruled.into_iter().enumerate())
        .flat_map(|(at, met)| meet_all(seed, data, &world, &all, (at, &places), epoch_years, met))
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
    world.culture = culture::draw(seed, data, &world, shape.date_bp);
    world
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;
    use crate::data::Catalogue;
    use crate::threads::side_by_side;
    use crate::tree;

    /// The first `n` worlds, which the tests share.
    fn worlds(n: usize) -> &'static [(Shape, World)] {
        static ALL: LazyLock<Vec<(Shape, World)>> = LazyLock::new(|| {
            let cat = Catalogue::load_default().expect("data loads");
            let years = cat.sound_changes.timing.epoch_years;
            let one = |s| {
                let shape = tree::draw(&cat.family.tree, &mut Stream::new(Seed(s), "tree"));
                let world = draw(Seed(s), &cat.world, &shape, years);
                (shape, world)
            };
            side_by_side(&(0..500).collect::<Vec<u64>>(), |s| one(*s))
        });
        &ALL[..n]
    }

    #[test]
    fn all_land_can_be_reached_and_is_on_the_sea() {
        let cat = Catalogue::load_default().expect("data loads");
        for (seed, (_, w)) in worlds(300).iter().enumerate() {
            let reached = w.ways(&cat.world, RegionId(0));
            assert_eq!(reached.len(), w.regions.len(), "seed {seed}");
            let mut cells: Vec<CellId> = w.regions.iter().flat_map(|r| r.cells.clone()).collect();
            cells.sort_unstable();
            let dry: Vec<CellId> = w.land.cells().filter(|c| !w.land.is_sea(*c)).collect();
            assert_eq!(cells, dry, "seed {seed}: every cell of land in one region");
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
                    parted,
                    ..
                } = &e.event
                else {
                    continue;
                };
                let home = |id: &str| w.people(id).expect("a people").home;
                assert_eq!(home(language), home(stayed), "seed {seed}");
                for p in parted {
                    assert_eq!(p.home, home(&p.language), "seed {seed}");
                }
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
            // Languages can be known in an order that has lenders first.
            let mut known: BTreeSet<&str> = w.outsiders.iter().map(|p| &*p.language).collect();
            for _ in &all {
                let ready = all.iter().filter(|s| {
                    let id = &s.shape.id;
                    let parent = s.parent.is_none_or(|p| known.contains(&*all[p].shape.id));
                    parent && w.meetings(id).iter().all(|m| known.contains(m.lender))
                });
                let ready: Vec<&str> = ready.map(|s| &*s.shape.id).collect();
                known.extend(ready);
            }
            assert_eq!(known.len(), all.len() + w.outsiders.len(), "seed {seed}");
            for e in &w.events {
                if let Event::Contact {
                    borrower,
                    lender,
                    relation,
                    conquest_bp,
                } = &e.event
                {
                    contacts += 1;
                    let rules = |d: &u32| {
                        let b = find(borrower);
                        let times = (b.start_bp.expect("not the first"), b.shape.date_bp);
                        let all = w.rules_over(borrower, times);
                        all.iter().any(|r| r.ruler == *lender && r.from_bp == *d)
                    };
                    let conquered = conquest_bp.as_ref().is_some_and(rules);
                    assert_eq!(*relation == Relation::Rule, conquered, "seed {seed}");
                    assert_eq!(conquered, conquest_bp.is_some(), "seed {seed}");
                    let b = find(borrower);
                    assert!(b.start_bp >= Some(e.date_bp), "seed {seed}");
                    assert!(b.shape.date_bp < e.date_bp, "seed {seed}");
                    if w.is_outside(lender) {
                        outside += 1;
                        continue;
                    }
                    assert!(find(lender).start_bp > Some(e.date_bp), "seed {seed}");
                    assert!(find(lender).shape.date_bp <= e.date_bp, "seed {seed}");
                }
            }
        }
        // Most families have contact in them.
        assert!(contacts > 300, "{contacts} contacts in 300 families");
        assert!(outside > 100, "{outside} contacts with other families");
    }

    /// A people whose country has a shore of the open sea or a range of
    /// mountains on the maps knows them.
    #[test]
    fn peoples_know_what_their_maps_show() {
        let cat = Catalogue::load_default().expect("data loads");
        let (mut on_sea, mut in_mountains, mut without) = (0, 0, 0);
        for (seed, (_, w)) in worlds(100).iter().enumerate() {
            let mut sea = w.land.cells().filter(|c| w.land.is_sea(*c)).collect();
            let edge = |c: &CellId| w.land.around(*c).contains(&None);
            let mut open: Vec<CellId> = w.land.cells().filter(edge).collect();
            open.retain(|c| BTreeSet::contains(&sea, c));
            let mut wide = BTreeSet::new();
            while let Some(c) = open.pop() {
                if sea.remove(&c) {
                    wide.insert(c);
                    open.extend(w.land.around(c).into_iter().flatten());
                }
            }
            for p in &w.peoples {
                let unknown = w.unknown(&cat.world, &p.language);
                let knows = |c: &str| !unknown.contains(&ConceptId(c.to_owned()));
                without += usize::from(!knows("sea"));
                let own = w.territories.iter().filter(|t| t.who.speaks(&p.language));
                for t in own {
                    let shore = |c: &&CellId| {
                        let mut around = w.land.around(**c).into_iter().flatten();
                        around.any(|n| wide.contains(&n))
                    };
                    let high = |c: &&CellId| w.land.cover[c.0] == Cover::Mountain;
                    if t.cells.iter().any(|c| shore(&c)) {
                        on_sea += 1;
                        assert!(knows("sea"), "seed {seed}: {}", p.language);
                    }
                    if t.cells.iter().filter(high).count() >= cat.world.map.mountains_known {
                        in_mountains += 1;
                        assert!(knows("mountain"), "seed {seed}: {}", p.language);
                    }
                }
            }
        }
        assert!(on_sea > 500 && in_mountains > 500);
        assert!(without > 100, "{without} peoples know no sea");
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
                let s = p.society;
                assert!(s.subsistence != Subsistence::Foraging || s.polity.scale() <= 1);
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

    /// Every cell of the land is somebody's at every date; whoever holds a
    /// region has its seat; and nobody has land without holding a region.
    #[test]
    fn every_cell_has_an_owner() {
        let (mut own, mut all) = (0, 0);
        for (seed, (shape, w)) in worlds(100).iter().enumerate() {
            for date in (0..=shape.date_bp).step_by(370) {
                let owners = w.owners(date);
                let holds = |i: usize| w.holder(RegionId(i), date).map(|f| &f.who);
                let holders: Vec<&Holder> = (0..w.regions.len()).filter_map(holds).collect();
                for c in w.land.cells() {
                    let owner = owners[c.0];
                    assert_eq!(
                        owner.is_none(),
                        w.land.is_sea(c),
                        "seed {seed} {date}: {c:?}"
                    );
                    assert!(
                        owner.is_none_or(|o| holders.contains(&o)),
                        "seed {seed} {date}"
                    );
                }
                for (i, r) in w.regions.iter().enumerate() {
                    assert_eq!(owners[r.seat.0], holds(i), "seed {seed} {date}");
                    all += r.cells.len();
                    own += (r.cells.iter()).filter(|c| owners[c.0] == holds(i)).count();
                }
            }
        }
        // Boundaries follow the regions for the most part, but not always.
        let share = own * 100 / all;
        assert!((65..=95).contains(&share), "{share}% with the region");
    }

    /// The sites of the first people's culture lie on land, apart from each
    /// other and mostly in the homeland, and it was there before the split.
    #[test]
    fn the_first_people_left_sites() {
        let (mut own, mut all, mut many) = (0, 0, 0);
        for (seed, (shape, w)) in worlds(300).iter().enumerate() {
            let c = w.culture.as_ref().expect("a culture");
            assert!(
                c.from_bp > shape.date_bp && c.to_bp < c.from_bp,
                "seed {seed}"
            );
            many += usize::from(c.sites.len() >= 10);
            assert!(c.sites.len() >= 4, "seed {seed}: {}", c.sites.len());
            let owners = w.owners(shape.date_bp + 1);
            for (i, s) in c.sites.iter().enumerate() {
                assert!(!w.land.is_sea(s.cell), "seed {seed}");
                let clear = |t: &culture::Site| w.land.apart(s.cell, t.cell) > 1;
                assert!(c.sites[..i].iter().all(clear), "seed {seed}");
                all += 1;
                own += usize::from(owners[s.cell.0].is_some_and(|o| o.speaks(&shape.id)));
            }
        }
        let share = own * 100 / all;
        assert!((75..=95).contains(&share), "{share}% in the homeland");
        // Small homelands have fewer.
        assert!(many >= 270, "{many} of 300 have ten sites or more");
    }

    /// Peoples of the family spread, lose land again, and part both where
    /// they are and by moving away.
    #[test]
    fn peoples_spread_and_shrink() {
        let (mut wide, mut peoples, mut shrunk, mut parted, mut moved) = (0, 0, 0, 0, 0);
        let mut islands = 0;
        for (shape, w) in worlds(300) {
            let mut all = Vec::new();
            spans(shape, None, &mut all);
            for (s, p) in all.iter().zip(&w.peoples) {
                let last = if s.shape.date_bp == 0 {
                    0
                } else {
                    s.shape.date_bp + 1
                };
                let (ever, end) = (w.lands_ever(&p.language), w.lands(&p.language, last));
                peoples += 1;
                wide += usize::from(ever.len() > 1);
                shrunk += usize::from(s.parent.is_some() && end.len() < ever.len());
            }
            for e in &w.events {
                if let Event::Split {
                    parted: p,
                    migrations: m,
                    motive,
                    ..
                } = &e.event
                {
                    parted += p.len();
                    moved += m.len();
                    assert!(*motive != Motive::Distance || (m.is_empty() && !p.is_empty()));
                }
            }
            let island = |r: &&Region| r.terrain == Terrain::Island;
            islands += usize::from(w.regions.iter().any(|r| island(&r)));
        }
        assert!(wide * 2 > peoples, "{wide} of {peoples} spread");
        assert!(shrunk * 20 > peoples, "{shrunk} of {peoples} shrank");
        assert!(
            parted > 300 && moved > 300,
            "{parted} parted, {moved} moved"
        );
        assert!(islands > 60, "{islands} of 300 have islands");
    }

    /// A land has one ruler at a time, no capital is ruled from elsewhere, and
    /// a province is held within its realm's time.
    #[test]
    fn realms_rule_the_lands_of_others() {
        let cat = Catalogue::load_default().expect("data loads");
        let empire = cat.world.realms.empire_lands;
        let (mut empires, mut with, mut ruled, mut parted) = (0, 0, 0, 0);
        for (seed, (shape, w)) in worlds(300).iter().enumerate() {
            let mut all = Vec::new();
            spans(shape, None, &mut all);
            with += usize::from(!w.realms.is_empty());
            for (i, r) in w.realms.iter().enumerate() {
                let at = format!("seed {seed} {}", r.ruler);
                empires += usize::from(r.empire);
                parted += usize::from(r.downfall == Some(Downfall::Divided));
                assert_eq!(r.downfall.is_none(), r.to_bp == 0, "{at}");
                let p = w.people(&r.ruler).expect("a people");
                assert_eq!(p.home, r.capital, "{at}");
                assert_ne!(p.society.subsistence, Subsistence::Foraging, "{at}");
                if let Some(s) = all.iter().find(|s| s.shape.id == r.ruler) {
                    assert!(s.start_bp.expect("not the first") > r.from_bp, "{at}");
                    assert!(s.shape.date_bp <= r.to_bp, "{at}");
                }
                assert!(!r.provinces.is_empty(), "{at}");
                let had = |date: u32| {
                    let who = |x: usize| w.holder(RegionId(x), date).map(|f| &f.who);
                    let all = 0..w.regions.len();
                    let own = |x: &usize| who(*x) == who(r.capital.0);
                    all.filter(|x| own(x) || r.ruled(RegionId(*x), date))
                        .count()
                };
                assert_eq!(had(r.height_bp), r.lands as usize, "{at}");
                let rules = |d: u32| r.provinces.iter().any(|p| r.ruled(p.region, d));
                for d in (r.to_bp..=r.from_bp).filter(|d| r.stood(*d) && rules(*d)) {
                    let more = had(d) > r.lands as usize;
                    assert!(!more, "{at}: more lands about {d} BP");
                    let sooner = d > r.height_bp && had(d) == r.lands as usize;
                    assert!(!sooner, "{at}: as many already about {d} BP");
                }
                assert_eq!(r.empire, r.lands >= empire, "{at}");
                for p in &r.provinces {
                    assert!(p.from_bp > p.to_bp, "{at}: {p:?}");
                    assert!(p.from_bp <= r.from_bp && p.to_bp >= r.to_bp, "{at}: {p:?}");
                    for (j, q) in w.realms.iter().enumerate() {
                        let both = |a: u32, b: u32| p.from_bp.min(a) > p.to_bp.max(b);
                        let own = q.capital == p.region;
                        assert!(!own || !both(q.from_bp, q.to_bp), "{at}: {p:?}");
                        for x in q.provinces.iter().filter(|x| x.region == p.region) {
                            let same = i == j && x == p;
                            assert!(same || !both(x.from_bp, x.to_bp), "{at}: {p:?}");
                        }
                    }
                }
            }
            for s in &all {
                let met = w.meetings(&s.shape.id);
                ruled += met.iter().filter(|m| m.relation == Relation::Rule).count();
            }
        }
        assert!((150..=270).contains(&with), "{with} of 300 with realms");
        assert!(empires > 80, "{empires} empires");
        assert!(ruled > 100, "{ruled} languages learned from their rulers");
        assert!(parted > 30, "{parted} realms broke up with their language");
    }

    /// Today every land is in one state. Some states are of one people and
    /// some of several; some peoples have none; and no land was under two
    /// rulers at a time.
    #[test]
    fn states_divide_the_land_of_today() {
        let cat = Catalogue::load_default().expect("data loads");
        let modern = cat.world.states.from_bp;
        let (mut single, mut mixed, mut beyond, mut young) = (0, 0, 0, 0);
        let (mut living, mut sovereign, mut split) = (0, 0, 0);
        for (seed, (shape, w)) in worlds(300).iter().enumerate() {
            for r in (0..w.regions.len()).map(RegionId) {
                let of = w.states.iter().flat_map(State::today);
                assert_eq!(of.filter(|x| *x == r).count(), 1, "seed {seed}: {r:?}");
                let mut times: Vec<(u32, u32)> = (w.states.iter())
                    .filter(|s| s.realm.is_none())
                    .flat_map(|s| &s.lands)
                    .chain(w.realms.iter().flat_map(|x| &x.provinces))
                    .filter(|p| p.region == r)
                    .map(|p| (p.from_bp, p.to_bp))
                    .collect();
                times.sort_unstable_by_key(|t| Reverse(*t));
                let apart = |t: &[(u32, u32)]| t[0].1 >= t[1].0;
                assert!(times.windows(2).all(apart), "seed {seed}: {r:?} {times:?}");
            }
            assert!(w.states.is_sorted_by_key(|s| Reverse(s.from_bp)));
            assert!(w.realms.iter().all(|r| r.from_bp > modern), "seed {seed}");
            for s in &w.states {
                assert_eq!(s.people.is_none(), s.capital.is_none(), "seed {seed}");
                assert!(s.realm.is_some() || s.from_bp <= modern, "seed {seed}");
                for p in &s.lands {
                    assert!(p.from_bp > p.to_bp && p.from_bp <= s.from_bp, "seed {seed}");
                }
                let peoples: BTreeSet<&Holder> = (s.today())
                    .filter_map(|r| w.holder(r, 0).map(|f| &f.who))
                    .collect();
                if let (Some(own), Some(capital)) = (&s.people, s.capital) {
                    let there = w.holder(capital, 0).map(|f| &f.who);
                    assert_eq!(there, Some(own), "seed {seed}");
                    single += usize::from(peoples.len() == 1);
                    mixed += usize::from(peoples.len() > 1);
                } else {
                    beyond += 1;
                }
                young += usize::from(s.from_bp <= cat.world.states.young_max);
            }
            let mut all = Vec::new();
            spans(shape, None, &mut all);
            for l in all.iter().filter(|s| s.shape.date_bp == 0) {
                let id = &l.shape.id;
                living += 1;
                sovereign += usize::from(w.state_of(id).is_some());
                let of = w.lands(id, 0).into_iter();
                let of: BTreeSet<_> = of.filter_map(|r| Some(w.state_over(r)?.from_bp)).collect();
                split += usize::from(of.len() > 1);
            }
        }
        assert!(single > 200 && mixed > 600, "{single} {mixed}");
        assert!((200..=600).contains(&beyond), "{beyond} from beyond");
        assert!(young > 300, "{young} young ones");
        let share = sovereign * 100 / living;
        assert!((35..=75).contains(&share), "{share}% have a state");
        assert!(split * 8 > living, "{split} of {living} live in several");
        eprintln!(
            "{single} {mixed} {beyond} {young} {sovereign}/{living} {split} {}",
            worlds(300)
                .iter()
                .map(|(_, w)| w.states.len())
                .sum::<usize>()
        );
    }

    /// Whoever moves takes somebody's land; peoples on the move give way and
    /// settled ones fight; and one who moved on is the next to take land.
    #[test]
    fn land_is_taken_from_somebody() {
        let (mut chains, mut fights, mut raids, mut takings) = (0, 0, 0, 0);
        let mut converts = 0;
        let cat = Catalogue::load_default().expect("data loads");
        let modern = cat.world.states.from_bp;
        for (seed, (shape, w)) in worlds(300).iter().enumerate() {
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
                // Once all land is under states, it changes hands only as its
                // speakers give up their language.
                let ends = |x: &&Shape| x.date_bp == e.date_bp;
                assert!(
                    e.date_bp > modern
                        || *fate == Fate::Assimilated
                        || (*fate == Fate::Absorbed && shape.nodes().iter().any(ends)),
                    "seed {seed}: conquest about {} BP",
                    e.date_bp
                );
                if *fate == Fate::Assimilated {
                    let realm = w.realm_over(*region, e.date_bp + 1);
                    assert_eq!(realm.map(|r| r.capital), *came_from, "seed {seed}");
                    converts += 1;
                    continue;
                }
                if let Some(c) = came_from {
                    assert!(w.neighbours(*c).contains(region), "seed {seed}");
                }
                let family = matches!(from.who, Holder::Speakers { .. });
                let fought = matches!(
                    fate,
                    Fate::Absorbed | Fate::Subjected | Fate::Fled { .. } | Fate::Destroyed
                );
                let settled = family || !from.society.settlement.moves();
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
        assert!(converts > 50, "{converts} took over their rulers' language");
        assert!(takings > 3000, "{takings} takings");
        assert!(
            chains > 300 && fights > 600 && raids > 100,
            "{chains} {fights} {raids}"
        );
    }
}
