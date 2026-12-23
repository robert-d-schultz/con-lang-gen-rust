//! The speakers and their world: the map, who lived where, and the events
//! that parted them and brought them together, from the record's `world`.

use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::world::{
    Event, Livelihood, Motive, RegionId, Relation, Side, Society, Terrain, World,
};
use serde::Serialize;

use crate::history_view;

/// The width of the map in tenths of a millimetre.
const WIDTH: u32 = 1240;

/// A point of the map, in tenths of a millimetre.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Point {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Serialize)]
pub struct RegionView {
    pub at: Point,
    pub name: Option<String>,
    pub terrain: String,
    /// The attested languages at home there, and whether each is extinct.
    pub languages: Vec<(String, bool)>,
    /// Whether the proto-language was spoken there.
    pub homeland: bool,
}

#[derive(Debug, Serialize)]
pub struct BorderView {
    pub from: Point,
    pub to: Point,
    pub hard: bool,
}

/// Where the word "sea" goes, and how it is turned.
#[derive(Debug, Serialize)]
pub struct SeaView {
    pub at: Point,
    pub rotate: u32,
}

/// A people that left when its language split.
#[derive(Debug, Serialize)]
pub struct Leaver {
    pub name: String,
    pub region: String,
    pub terrain: String,
}

/// A people that borrowed words.
#[derive(Debug, Serialize)]
pub struct ContactView {
    pub borrower: String,
    pub lender: String,
    pub dominant: bool,
    pub words: usize,
}

/// A split and the contacts it led to.
#[derive(Debug, Serialize)]
pub struct Parting {
    pub key: String,
    pub date_bp: u32,
    pub era: String,
    pub name: String,
    pub motive: String,
    pub stayed: String,
    pub leavers: Vec<Leaver>,
    pub contacts: Vec<ContactView>,
}

/// A row of the table of peoples.
#[derive(Debug, Serialize)]
pub struct PeopleRow {
    pub name: String,
    pub region: String,
    pub terrain: String,
    pub livelihood: String,
    pub society: String,
}

#[derive(Debug, Serialize)]
pub struct WorldView {
    pub width: u32,
    pub height: u32,
    pub sea: SeaView,
    pub regions: Vec<RegionView>,
    pub borders: Vec<BorderView>,
    /// The way of each migration, border by border, as places in `regions`.
    pub routes: Vec<Vec<[usize; 2]>>,
    /// Every people, parents before daughters; the first is the
    /// proto-language's.
    pub peoples: Vec<PeopleRow>,
    pub partings: Vec<Parting>,
    pub contacts: usize,
}

const fn terrain(t: Terrain) -> &'static str {
    match t {
        Terrain::Coast => "coast",
        Terrain::Island => "island",
        Terrain::Steppe => "steppe",
        Terrain::Forest => "forest",
        Terrain::Mountain => "mountains",
        Terrain::RiverValley => "river valley",
    }
}

const fn livelihood(l: Livelihood) -> &'static str {
    match l {
        Livelihood::Forager => "foragers",
        Livelihood::Herder => "herders",
        Livelihood::Farmer => "farmers",
        Livelihood::Trader => "traders",
    }
}

const fn society(s: Society) -> &'static str {
    match s {
        Society::Band => "bands",
        Society::Tribe => "tribes",
        Society::Chiefdom => "chiefdoms",
        Society::State => "a state",
    }
}

const fn motive(m: Motive) -> &'static str {
    match m {
        Motive::Crowding => "crowding",
        Motive::Drought => "drought",
        Motive::War => "war",
        Motive::Pasture => "pasture",
        Motive::Trade => "trade",
    }
}

fn point(world: &World, x: u32, y: u32) -> Point {
    let scale = |n: u32| n * WIDTH / world.width.max(1);
    Point {
        x: scale(x),
        y: scale(y),
    }
}

fn region_point(world: &World, id: RegionId) -> Point {
    world
        .region(id)
        .map_or(Point { x: 0, y: 0 }, |r| point(world, r.x, r.y))
}

fn region_name(world: &World, id: RegionId) -> (String, String) {
    world.region(id).map_or_else(Default::default, |r| {
        let name = r.name.clone().unwrap_or_default();
        (name, terrain(r.terrain).to_owned())
    })
}

fn find<'a>(node: &'a LanguageNode, id: &str) -> Option<&'a LanguageNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, id))
}

/// Builds the view. `name_of` gives a language's printed name by node id.
#[must_use]
pub fn build(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> WorldView {
    let world = &record.world;
    let corner = point(world, world.width, world.height);
    let regions = world
        .regions
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let here = world.peoples.iter().filter(|p| p.home == RegionId(i));
            RegionView {
                at: point(world, r.x, r.y),
                name: r.name.clone(),
                terrain: terrain(r.terrain).to_owned(),
                languages: here
                    .filter_map(|p| find(&record.root, &p.language))
                    .filter(|n| n.children.is_empty())
                    .map(|n| (name_of(&n.id), n.date_bp > 0))
                    .collect(),
                homeland: world.peoples.first().is_some_and(|p| p.home.0 == i),
            }
        })
        .collect();
    let mut partings: Vec<Parting> = Vec::new();
    let mut routes = Vec::new();
    let mut contacts = 0;
    for e in &world.events {
        match &e.event {
            Event::Split {
                language,
                motive: why,
                stayed,
                migrations,
            } => {
                routes.extend(migrations.iter().map(|m| {
                    let way = m.path.windows(2);
                    way.map(|hop| [hop[0].0, hop[1].0]).collect::<Vec<_>>()
                }));
                partings.push(Parting {
                    key: language.clone(),
                    date_bp: e.date_bp,
                    era: world
                        .eras
                        .iter()
                        .rev()
                        .find(|x| x.from_bp >= e.date_bp)
                        .map(|x| x.name.clone())
                        .unwrap_or_default(),
                    name: name_of(language),
                    motive: motive(*why).to_owned(),
                    stayed: name_of(stayed),
                    leavers: migrations
                        .iter()
                        .map(|m| {
                            let home = m.path.last().copied().unwrap_or(RegionId(0));
                            let (region, terrain) = region_name(world, home);
                            Leaver {
                                name: name_of(&m.language),
                                region,
                                terrain,
                            }
                        })
                        .collect(),
                    contacts: Vec::new(),
                });
            }
            Event::Contact {
                borrower,
                lender,
                relation,
            } => {
                contacts += 1;
                let node = find(&record.root, borrower);
                let history = node.and_then(|n| n.history.as_ref());
                let words = history.map_or(0, history_view::loan_count);
                // The contact followed the split its borrower came from.
                let from = |p: &&mut Parting| {
                    find(&record.root, &p.key)
                        .is_some_and(|n| n.children.iter().any(|c| c.id == *borrower))
                };
                if let Some(p) = partings.iter_mut().find(from) {
                    p.contacts.push(ContactView {
                        borrower: name_of(borrower),
                        lender: name_of(lender),
                        dominant: *relation == Relation::Dominance,
                        words,
                    });
                }
            }
        }
    }
    let (x, y) = (corner.x / 2, corner.y / 2);
    let sea = match world.sea {
        Side::North => (x, corner.y, 0),
        Side::East => (corner.x, y, 90),
        Side::South => (x, 0, 0),
        Side::West => (0, y, 90),
    };
    WorldView {
        width: corner.x,
        height: corner.y,
        sea: SeaView {
            at: Point { x: sea.0, y: sea.1 },
            rotate: sea.2,
        },
        regions,
        borders: world
            .borders
            .iter()
            .map(|b| BorderView {
                from: region_point(world, b.between[0]),
                to: region_point(world, b.between[1]),
                hard: b.hard,
            })
            .collect(),
        routes,
        peoples: world
            .peoples
            .iter()
            .map(|p| {
                let (region, terrain) = region_name(world, p.home);
                PeopleRow {
                    name: name_of(&p.language),
                    region,
                    terrain,
                    livelihood: livelihood(p.livelihood).to_owned(),
                    society: society(p.society).to_owned(),
                }
            })
            .collect(),
        partings,
        contacts,
    }
}
