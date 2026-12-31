//! Maps of who lived where: how far the family had come by which date, its
//! languages at some dates, the area of one language, and the lands of a
//! state.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::world::{CellId, Event, Holder, Realm, RegionId, World};
use serde::Serialize;

use crate::dates;
use crate::map_view::{self, Arrow, HALF, Label, MIDDLE, Outline, Point};
use crate::settlement_view::region_name;

/// How many maps show the languages of the family.
const FRAMES: u32 = 4;
/// Into how many steps the spread of the family is divided.
const STEPS: u32 = 4;
/// How many cells round the homeland the first front goes at least.
const ROOM: usize = 2;
/// How many hatchings there are for the languages of the family, and for
/// other families (`pamphlet.tex`).
const HATCHES: usize = 10;
const OUTSIDE_HATCHES: usize = 3;
/// How wide areas are drawn that lie side by side, in percent: with a little
/// room between them.
const APART: u32 = 53;
/// How much a language's area must have changed for the older one to be
/// shown, in percent of both together.
const CHANGED: usize = 15;

/// The area of a language or family on a map, with what stands for it in the
/// key.
#[derive(Debug, Serialize)]
pub struct Area {
    pub path: String,
    /// The hatching: `family 1` and so on, or `outside 1`.
    pub style: String,
    pub name: String,
    /// Whether it is another family.
    pub outside: bool,
}

/// The languages at one date.
#[derive(Debug, Serialize)]
pub struct Frame {
    /// The date shown; 0 is the present.
    pub date_bp: u32,
    pub areas: Vec<Area>,
}

/// A move to a new land, in the key of the map.
#[derive(Debug, Serialize)]
pub struct Move {
    pub number: usize,
    pub name: String,
    pub date_bp: u32,
}

/// How far the languages of the family had come by a date.
#[derive(Debug, Serialize)]
pub struct Front {
    pub path: String,
    pub date_bp: u32,
    /// The shade of what lies within it: 1 for the latest.
    pub shade: usize,
}

/// How far the family had come by which date.
#[derive(Debug, Serialize)]
pub struct Advance {
    /// Where the proto-language was spoken.
    pub homeland: String,
    /// The front of the family at each date, the latest first, as each lies
    /// within the one after it.
    pub fronts: Vec<Front>,
    /// The dates of the homeland and of the limits.
    pub dates: Vec<Label>,
    pub arrows: Vec<Arrow>,
    pub moves: Vec<Move>,
}

/// The area of one language.
#[derive(Debug, Serialize)]
pub struct Range {
    pub key: String,
    /// Its area at its date.
    pub now: String,
    /// Its area when its branch began, unless it was much the same, and the
    /// date on it.
    pub first: Option<String>,
    pub dates: Vec<Label>,
    pub start_bp: u32,
    /// The lands it was spoken in at first, those it spread to later, and
    /// those of all of these where it was no longer spoken in the end.
    pub home: Vec<String>,
    pub gained: Vec<String>,
    pub lost: Vec<String>,
}

/// The lands of a state at its greatest.
#[derive(Debug, Serialize)]
pub struct Extent {
    /// Those of its rulers' people, and with them those of others that it
    /// ruled.
    pub own: String,
    pub all: String,
}

/// The cells that each has.
fn cells_by<K: Ord>(owners: impl Iterator<Item = Option<K>>) -> BTreeMap<K, Vec<CellId>> {
    let mut out: BTreeMap<K, Vec<CellId>> = BTreeMap::new();
    for (i, k) in owners.enumerate() {
        if let Some(k) = k {
            out.entry(k).or_default().push(CellId(i));
        }
    }
    out
}

fn is_family(who: Option<&Holder>) -> bool {
    matches!(who, Some(Holder::Speakers { .. }))
}

/// The outline of the cells of a language: a soft line if it is attested, an
/// ellipse if it is only reconstructed.
fn area_of(record: &FamilyRecord, language: &str, cells: &[CellId], level: u32) -> Outline {
    let land = &record.world.land;
    let attested = (record.root.find(language)).is_none_or(|n| n.children.is_empty());
    if attested {
        let own: BTreeSet<CellId> = cells.iter().copied().collect();
        map_view::soft(land, &|c| own.contains(&c), level)
    } else {
        map_view::ellipses(land, cells)
    }
}

/// The hatching of each language, by number: a daughter spoken where its
/// parent was has its parent's, and no two languages of one time share one
/// unless there are too many.
fn hatches(record: &FamilyRecord) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::from([(record.root.id.clone(), 0)]);
    let mut used = 1;
    // Parents before daughters.
    for node in record.root.nodes() {
        let stayed = record.world.events.iter().find_map(|e| match &e.event {
            Event::Split {
                language, stayed, ..
            } if *language == node.id => Some(stayed),
            _ => None,
        });
        let own = out.get(&node.id).copied().unwrap_or_default();
        for c in &node.children {
            let hatch = if Some(&c.id) == stayed {
                own
            } else {
                used += 1;
                used - 1
            };
            out.insert(c.id.clone(), hatch);
        }
    }
    out
}

fn frame(
    record: &FamilyRecord,
    date_bp: u32,
    hatches: &BTreeMap<String, usize>,
    name_of: &dyn Fn(&str) -> String,
) -> Frame {
    let world = &record.world;
    // The peoples of one other family are one here, and those of whom nothing
    // is known are no area at all.
    let owners = world.owners(date_bp).into_iter().map(|o| match o {
        Some(Holder::Speakers { language }) => Some((false, language.as_str())),
        Some(Holder::Outside { family, .. }) => Some((true, family.as_str())),
        _ => None,
    });
    let areas = cells_by(owners).into_iter().map(|((outside, id), cells)| {
        let style = if outside {
            let place = world.outsiders.iter().position(|p| p.language == id);
            format!("outside {}", place.unwrap_or(0) % OUTSIDE_HATCHES + 1)
        } else {
            let hatch = hatches.get(id).copied().unwrap_or(0);
            format!("family {}", hatch % HATCHES + 1)
        };
        Area {
            path: area_of(record, id, &cells, APART).path,
            style,
            name: name_of(id),
            outside,
        }
    });
    Frame {
        date_bp,
        areas: areas.filter(|a| !a.path.is_empty()).collect(),
    }
}

/// The languages of today.
#[must_use]
pub fn today(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<Area> {
    frame(record, 0, &hatches(record), name_of).areas
}

/// The languages of the family at even intervals from the first split to the
/// present.
#[must_use]
pub fn frames(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<Frame> {
    let start = record.root.date_bp;
    let hatches = hatches(record);
    let dates = (0..FRAMES).rev();
    dates
        .map(|k| (start * k / FRAMES).next_multiple_of(50))
        .map(|date| frame(record, date, &hatches, name_of))
        .collect()
}

/// The cells where the proto-language was spoken before it split.
#[must_use]
pub fn homeland(record: &FamilyRecord) -> Vec<CellId> {
    let owners = record.world.owners(record.root.date_bp + 1).into_iter();
    let speaks = |o: Option<&Holder>| o.is_some_and(|o| o.speaks(&record.root.id));
    (owners.enumerate())
        .filter(|(_, o)| speaks(*o))
        .map(|(i, _)| CellId(i))
        .collect()
}

/// A date as it stands on a map.
fn dated(date_bp: u32) -> String {
    match date_bp {
        0 => "today".to_owned(),
        d => dates::year(d),
    }
}

/// How far the family had come by which date. Lands count from when its
/// languages first came there, also those that it lost again, so that every
/// front lies within the next.
#[must_use]
pub fn advance(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Advance {
    let world = &record.world;
    let land = &world.land;
    let start = record.root.date_bp;
    let home = homeland(record);
    let homeland = map_view::ellipses(land, &home);
    let reached = |date: u32| -> BTreeSet<CellId> {
        let held = world.territories.iter();
        held.filter(|t| t.from_bp >= date && is_family(Some(&t.who)))
            .flat_map(|t| t.cells.iter().copied())
            .collect()
    };
    let within = |c: &CellId| homeland.holds(Point::of(land.middle(*c)));
    let core: Vec<CellId> = land.cells().filter(within).collect();
    let near: BTreeSet<CellId> = (land.cells())
        .filter(|c| core.iter().any(|h| land.apart(*c, *h) <= ROOM))
        .collect();
    let mut before = near.len();
    let mut dated_sets: Vec<(u32, BTreeSet<CellId>)> = Vec::new();
    for k in (0..STEPS).rev() {
        let date = (start * k / STEPS).next_multiple_of(50);
        let mut cells = reached(date);
        cells.extend(&near);
        // A front that hardly moved is not worth a line; the last tells how
        // far the family came in the end.
        if cells.len() * 100 < before * 112 && date > 0 {
            continue;
        }
        before = cells.len();
        dated_sets.push((date, cells));
    }
    let (dates_bp, sets): (Vec<u32>, Vec<_>) = dated_sets.into_iter().unzip();
    let outlines = map_view::fronts(land, &sets);
    let lines: Vec<(&Outline, String)> = std::iter::once((&homeland, dated(start)))
        .chain(outlines.iter().zip(&dates_bp).map(|(l, d)| (l, dated(*d))))
        .collect();
    let fronts = (outlines.iter().zip(&dates_bp).rev().zip(1..)).map(|((l, d), shade)| Front {
        path: l.path.clone(),
        date_bp: *d,
        shade,
    });
    let fronts: Vec<Front> = fronts.filter(|f| !f.path.is_empty()).collect();
    let (mut arrows, mut moves) = (Vec::new(), Vec::new());
    for e in &world.events {
        let Event::Split { migrations, .. } = &e.event else {
            continue;
        };
        for m in migrations {
            let seat = |r: Option<&RegionId>| map_view::seat(world, *r?);
            if let (Some(from), Some(to)) = (seat(m.path.first()), seat(m.path.last())) {
                let number = moves.len() + 1;
                arrows.push(Arrow { from, to, number });
                moves.push(Move {
                    number,
                    name: name_of(&m.language),
                    date_bp: e.date_bp,
                });
            }
        }
    }
    // Dates keep clear of the arrows and their numbers.
    let taken: Vec<Point> = (arrows.iter())
        .flat_map(|a: &Arrow| [a.number_at(), a.to])
        .collect();
    let dates = map_view::dates(land, &lines, &taken, MIDDLE);
    Advance {
        homeland: homeland.path.clone(),
        fronts,
        dates,
        arrows,
        moves,
    }
}

/// The area of a language below the proto-language, from the start of its
/// branch to its date.
#[must_use]
pub fn range(record: &FamilyRecord, node: &LanguageNode) -> Option<Range> {
    let world = &record.world;
    let start_bp = node.history.as_ref()?.start_bp;
    // Its speakers have daughters of their own from its date on.
    let end_bp = if node.date_bp == 0 {
        0
    } else {
        node.date_bp + 1
    };
    let owned = |date: u32| -> BTreeSet<CellId> {
        let owners = world.owners(date).into_iter();
        let own = |o: Option<&Holder>| o.is_some_and(|o| o.speaks(&node.id));
        let all = owners.enumerate().filter(|(_, o)| own(*o));
        all.map(|(i, _)| CellId(i)).collect()
    };
    let (first, now) = (owned(start_bp), owned(end_bp));
    let outline = |cells: &BTreeSet<CellId>| {
        let cells: Vec<CellId> = cells.iter().copied().collect();
        area_of(record, &node.id, &cells, 50)
    };
    let changed = first.symmetric_difference(&now).count() * 100;
    let older = (changed > first.union(&now).count() * CHANGED).then(|| outline(&first));
    let line: Vec<(&Outline, String)> = older.iter().map(|o| (o, dated(start_bp))).collect();
    let named = |lands: Vec<&RegionId>| lands.iter().map(|r| region_name(world, **r).0).collect();
    let home = world.lands(&node.id, start_bp);
    let (ever, last) = (world.lands_ever(&node.id), world.lands(&node.id, end_bp));
    Some(Range {
        key: node.id.clone(),
        now: outline(&now).path,
        dates: map_view::dates(&world.land, &line, &[], HALF),
        first: older.map(|o| o.path),
        start_bp,
        gained: named(ever.iter().filter(|r| !home.contains(r)).collect()),
        lost: named(ever.iter().filter(|r| !last.contains(r)).collect()),
        home: named(home.iter().collect()),
    })
}

/// The lands of a state at its greatest.
#[must_use]
pub fn extent(world: &World, realm: &Realm) -> Extent {
    let land = &world.land;
    let date = realm.height_bp;
    let owners = world.owners(date);
    let regions = map_view::regions(world);
    let own = |c: CellId| {
        let home = regions[c.0] == Some(realm.capital.0);
        home || owners[c.0].is_some_and(|o| o.speaks(&realm.ruler))
    };
    let province = |c: CellId| regions[c.0].is_some_and(|r| realm.ruled(RegionId(r), date));
    Extent {
        own: map_view::soft(land, &own, APART).path,
        all: map_view::soft(land, &|c| own(c) || province(c), 45).path,
    }
}

/// The areas of the attested languages: of the living ones today, and where
/// none of those is spoken, of the others at their date. Each comes with its
/// node id.
fn attested(record: &FamilyRecord) -> Vec<Option<&str>> {
    let world = &record.world;
    let mut out: Vec<Option<&str>> = vec![None; world.land.cover.len()];
    let mut leaves: Vec<&LanguageNode> = record.root.nodes();
    leaves.retain(|n| n.children.is_empty());
    leaves.sort_by_key(|n| n.date_bp);
    for n in leaves {
        let date = if n.date_bp == 0 { 0 } else { n.date_bp + 1 };
        for (cell, owner) in out.iter_mut().zip(world.owners(date)) {
            if cell.is_none() && owner.is_some_and(|o| o.speaks(&n.id)) {
                *cell = Some(&n.id);
            }
        }
    }
    out
}

/// A language on the map of a feature.
#[derive(Debug, Serialize)]
pub struct Numbered {
    pub number: usize,
    pub name: String,
    pub path: String,
    /// Where its number stands.
    pub at: Option<Point>,
    /// Whether it has the feature.
    pub has: bool,
}

/// The attested languages with a feature and without it.
#[must_use]
pub fn spread(
    record: &FamilyRecord,
    has: &BTreeSet<String>,
    name_of: &dyn Fn(&str) -> String,
) -> Vec<Numbered> {
    let areas = cells_by(attested(record).into_iter());
    let numbered = areas.into_iter().zip(1..);
    let one = |((id, cells), number): ((&str, Vec<CellId>), usize)| {
        let dead = record.root.find(id).is_some_and(|n| n.date_bp > 0);
        Numbered {
            number,
            name: name_of(id) + if dead { " †" } else { "" },
            path: area_of(record, id, &cells, APART).path,
            at: map_view::middle(&record.world.land, &cells),
            has: has.contains(id),
        }
    };
    numbered.map(one).collect()
}
