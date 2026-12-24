//! The speakers and their world: the map, who lived where, and the events
//! that parted them and brought them together, from the record's `world`.

use std::collections::BTreeSet;

use conlang_engine::record::FamilyRecord;
use conlang_engine::world::{
    CELL, Event, Livelihood, Motive, People, RegionId, Side, Society, Terrain, World,
};
use conlang_engine::writing::ScriptOrigin;
use serde::Serialize;

use crate::contact_view::{self, AreaView, ContactView};
use crate::shared::meaning;
use crate::writing_view;

/// The width and height of a region on the map, in tenths of a millimetre.
const SIDE: u32 = 236;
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

#[derive(Debug, Serialize)]
pub struct RegionView {
    /// Its corners at the bottom left and top right, and its middle.
    pub from: Point,
    pub to: Point,
    pub at: Point,
    pub name: Option<String>,
    pub terrain: String,
    /// The attested languages at home there, and whether each is extinct.
    pub languages: Vec<(String, bool)>,
    /// Whether the proto-language was spoken there.
    pub homeland: bool,
    /// Whether an attested language there has the feature that spread.
    pub areal: bool,
    /// The people of another family that lives there.
    pub outsiders: Option<String>,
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

/// A people of another family that wrote.
#[derive(Debug, Serialize)]
pub struct Literate {
    pub name: String,
    pub since_bp: u32,
    /// Whether a language of the family has a script of the same descent.
    pub taught: bool,
}

/// A people that left when its language split.
#[derive(Debug, Serialize)]
pub struct Leaver {
    pub name: String,
    pub region: String,
    pub terrain: String,
}

/// A split of a language.
#[derive(Debug, Serialize)]
pub struct Parting {
    pub key: String,
    pub date_bp: u32,
    pub era: String,
    pub name: String,
    pub motive: String,
    pub stayed: String,
    pub leavers: Vec<Leaver>,
}

/// A row of the table of peoples.
#[derive(Debug, Serialize)]
pub struct PeopleRow {
    pub name: String,
    pub region: String,
    /// What the region's name means.
    pub region_means: String,
    pub terrain: String,
    pub livelihood: String,
    pub society: String,
}

#[derive(Debug, Serialize)]
pub struct WorldView {
    pub sea: SeaView,
    /// The corners of the whole grid, whose empty cells are hatched.
    pub land: [Point; 2],
    pub regions: Vec<RegionView>,
    pub hard_borders: Vec<LineView>,
    /// An arrow over each border that a migration crossed, one for each
    /// direction, however many went that way.
    pub crossings: Vec<LineView>,
    /// Every people, parents before daughters; the first is the
    /// proto-language's.
    pub peoples: Vec<PeopleRow>,
    pub partings: Vec<Parting>,
    pub contacts: Vec<ContactView>,
    /// The peoples of other families.
    pub outsiders: Vec<PeopleRow>,
    /// Those of them that wrote, by when they began to.
    pub literate: Vec<Literate>,
    /// A feature that contact spread.
    pub area: Option<AreaView>,
}

fn literate(record: &FamilyRecord) -> Vec<Literate> {
    let known: Vec<&str> = (writing_view::neighbours(record).iter())
        .map(|(l, _)| l.id.as_str())
        .collect();
    let writers = record.outsiders.iter().filter_map(|l| {
        let (ScriptOrigin::Invented { date_bp } | ScriptOrigin::Borrowed { date_bp, .. }) =
            &l.writing.as_ref()?.origin
        else {
            return None;
        };
        Some(Literate {
            name: l.name.clone(),
            since_bp: *date_bp,
            taught: known.contains(&l.id.as_str()),
        })
    });
    let mut out: Vec<Literate> = writers.collect();
    out.sort_by_key(|l| std::cmp::Reverse(l.since_bp));
    out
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

/// The column and row of a region's cell, from the bottom left.
fn cell(world: &World, id: RegionId) -> (u32, u32) {
    world
        .region(id)
        .map_or((0, 0), |r| (r.x / CELL, r.y / CELL))
}

/// Where the regions begin: past the sea, if that is at the left or below.
const fn origin(sea: Side) -> Point {
    Point {
        x: if matches!(sea, Side::West) { SEA } else { 0 },
        y: if matches!(sea, Side::South) { SEA } else { 0 },
    }
}

/// The edge that two neighbouring cells share.
fn edge(o: Point, a: (u32, u32), b: (u32, u32)) -> LineView {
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
fn crossing(o: Point, a: (u32, u32), b: (u32, u32)) -> LineView {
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
fn sea(side: Side, width: u32, height: u32) -> SeaView {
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

fn region_name(world: &World, id: RegionId) -> (String, String) {
    world.region(id).map_or_else(Default::default, |r| {
        let name = r.name.clone().unwrap_or_default();
        (name, terrain(r.terrain).to_owned())
    })
}

/// The name of the era that a date falls in.
#[must_use]
pub fn era_at(world: &World, date_bp: u32) -> String {
    let mut latest_first = world.eras.iter().rev();
    let era = latest_first.find(|x| x.from_bp >= date_bp);
    era.map(|x| x.name.clone()).unwrap_or_default()
}

/// Builds the view. `name_of` gives a language's printed name by node id.
#[must_use]
pub fn build(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> WorldView {
    let world = &record.world;
    let start = origin(world.sea);
    let area = contact_view::area(record, name_of);
    let regions = world
        .regions
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let here = world.peoples.iter().filter(|p| p.home == RegionId(i));
            let (col, row) = cell(world, RegionId(i));
            let from = Point {
                x: start.x + col * SIDE,
                y: start.y + row * SIDE,
            };
            RegionView {
                from,
                to: Point {
                    x: from.x + SIDE,
                    y: from.y + SIDE,
                },
                at: Point {
                    x: from.x + SIDE / 2,
                    y: from.y + SIDE / 2,
                },
                name: r.name.clone(),
                terrain: terrain(r.terrain).to_owned(),
                languages: here
                    .filter_map(|p| record.root.find(&p.language))
                    .filter(|n| n.children.is_empty())
                    .map(|n| (name_of(&n.id), n.date_bp > 0))
                    .collect(),
                areal: area.as_ref().is_some_and(|a| {
                    let mut here = world.peoples.iter().filter(|p| p.home == RegionId(i));
                    here.any(|p| a.ids.contains(&p.language))
                }),
                outsiders: (world.outsiders.iter())
                    .find(|p| p.home == RegionId(i))
                    .map(|p| name_of(&p.language)),
                homeland: world.peoples.first().is_some_and(|p| p.home.0 == i),
            }
        })
        .collect();
    let mut partings: Vec<Parting> = Vec::new();
    let mut hops = BTreeSet::new();
    for e in &world.events {
        match &e.event {
            Event::Split {
                language,
                motive: why,
                stayed,
                migrations,
            } => {
                hops.extend(migrations.iter().flat_map(|m| {
                    let way = m.path.windows(2);
                    way.map(|hop| (cell(world, hop[0]), cell(world, hop[1])))
                }));
                partings.push(Parting {
                    key: language.clone(),
                    date_bp: e.date_bp,
                    era: era_at(world, e.date_bp),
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
                });
            }
            Event::Contact { .. } => {}
        }
    }
    let rows = |peoples: &[People]| -> Vec<PeopleRow> {
        let row = |p: &People| {
            let (region, terrain) = region_name(world, p.home);
            let named = world.region(p.home);
            PeopleRow {
                name: name_of(&p.language),
                region,
                region_means: named.map_or_else(String::new, |r| meaning(record, &r.meaning)),
                terrain,
                livelihood: livelihood(p.livelihood).to_owned(),
                society: society(p.society).to_owned(),
            }
        };
        peoples.iter().map(row).collect()
    };
    let across = |n: u32| n / CELL * SIDE;
    WorldView {
        land: [
            start,
            Point {
                x: start.x + across(world.width),
                y: start.y + across(world.height),
            },
        ],
        sea: sea(world.sea, across(world.width), across(world.height)),
        regions,
        hard_borders: world
            .borders
            .iter()
            .filter(|b| b.hard)
            .map(|b| edge(start, cell(world, b.between[0]), cell(world, b.between[1])))
            .collect(),
        crossings: hops.iter().map(|&(a, b)| crossing(start, a, b)).collect(),
        peoples: rows(&world.peoples),
        partings,
        contacts: contact_view::contacts(record, name_of),
        outsiders: rows(&world.outsiders),
        literate: literate(record),
        area,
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
