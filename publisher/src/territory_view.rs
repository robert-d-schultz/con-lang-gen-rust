//! Maps of who lived where: the spread of the family from date to date, the
//! area of one language, and the lands of a state.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::world::{CellId, Event, Holder, Realm, RegionId, World};
use serde::Serialize;

use crate::map_view::{self, Arrow, HALF, Label, MIDDLE};
use crate::settlement_view::region_name;

/// How many maps show the spread of the family.
const FRAMES: u32 = 6;

/// The area of a people on a map.
#[derive(Debug, Serialize)]
pub struct Area {
    pub path: String,
    /// `family` or `outside`.
    pub kind: &'static str,
    /// The branch of the family it is of, by number.
    pub branch: usize,
}

/// One map of the series.
#[derive(Debug, Serialize)]
pub struct Frame {
    /// The date shown; 0 is the present.
    pub date_bp: u32,
    /// Whether it shows the time before anybody had parted.
    pub first: bool,
    pub areas: Vec<Area>,
    pub family: Vec<Label>,
    pub outside: Vec<Label>,
    /// The outline of the family's lands on the map before.
    pub before: Option<String>,
    /// The moves away from their people since the map before.
    pub moves: Vec<Arrow>,
}

/// The area of one language.
#[derive(Debug, Serialize)]
pub struct Range {
    pub key: String,
    /// Its area at its date, and that of the rest of the family then.
    pub now: String,
    pub others: Option<String>,
    /// The outline of its area when its branch began.
    pub first: String,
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
    /// Those of its rulers' people, and those of others that it ruled.
    pub own: String,
    pub ruled: String,
    pub labels: Vec<Label>,
}

/// Numbers the cells by the group that `of` puts them in, and gives the
/// cells of each group.
fn cells_by<K: Ord>(owners: &[Option<K>]) -> BTreeMap<&K, Vec<CellId>> {
    let mut out: BTreeMap<&K, Vec<CellId>> = BTreeMap::new();
    for (i, k) in owners.iter().enumerate() {
        if let Some(k) = k {
            out.entry(k).or_default().push(CellId(i));
        }
    }
    out
}

/// The outline of the cells that `inside` is true of. The rest of the land is
/// a group too, so that the line runs to the coast.
fn outline(world: &World, inside: impl Fn(CellId) -> bool) -> String {
    let land = &world.land;
    let groups: Vec<Option<usize>> = (land.cells())
        .map(|c| (!land.is_sea(c)).then(|| usize::from(inside(c))))
        .collect();
    let mut areas = map_view::areas(land, &groups);
    areas.remove(&1).unwrap_or_default()
}

fn is_family(who: Option<&Holder>) -> bool {
    matches!(who, Some(Holder::Speakers { .. }))
}

/// The number of the branch of the family that a language is of.
fn branch(record: &FamilyRecord, language: &str) -> usize {
    let mut branches = record.root.children.iter();
    let place = branches.position(|c| c.find(language).is_some());
    place.unwrap_or(0)
}

fn frame(
    record: &FamilyRecord,
    (date_bp, before): (u32, Option<u32>),
    name_of: &dyn Fn(&str) -> String,
) -> Frame {
    let world = &record.world;
    let land = &world.land;
    let owners = world.owners(date_bp);
    // The peoples of one other family are one here, and those of whom nothing
    // is known are no area at all.
    let known: Vec<Option<(&'static str, &str)>> = (owners.iter())
        .map(|o| match o {
            Some(Holder::Speakers { language }) => Some(("family", language.as_str())),
            Some(Holder::Outside { family, .. }) => Some(("outside", family.as_str())),
            _ => None,
        })
        .collect();
    let groups = cells_by(&known);
    let numbers: BTreeMap<_, _> = groups.keys().zip(1..).map(|(k, i)| (**k, i)).collect();
    let numbered: Vec<Option<usize>> = (land.cells().zip(&known))
        .map(|(c, k)| (!land.is_sea(c)).then(|| k.map_or(0, |k| numbers[&k])))
        .collect();
    let mut paths = map_view::areas(land, &numbered);
    let areas = numbers.iter().filter_map(|((kind, id), i)| {
        Some(Area {
            path: paths.remove(i)?,
            kind,
            branch: if *kind == "family" {
                branch(record, id)
            } else {
                0
            },
        })
    });
    let areas = areas.collect();
    // The names of other families give way to those of this one.
    let names = groups
        .into_iter()
        .map(|((_, id), cells)| (cells, name_of(id)))
        .collect();
    let all = map_view::labels(land, names, MIDDLE);
    let outsiders: BTreeSet<String> = (world.outsiders.iter())
        .map(|p| name_of(&p.language))
        .collect();
    let (outside, family) = (all.into_iter()).partition(|l| outsiders.contains(&l.text));
    let since = |date: u32| before.is_some_and(|b| date < b && date >= date_bp);
    let moves = world.events.iter().filter(|e| since(e.date_bp));
    let moves = moves.flat_map(|e| match &e.event {
        Event::Split { migrations, .. } => migrations.as_slice(),
        _ => &[],
    });
    Frame {
        date_bp,
        first: before.is_none(),
        areas,
        family,
        outside,
        before: before.map(|b| {
            let then = world.owners(b);
            outline(world, |c| is_family(then[c.0]))
        }),
        moves: moves
            .filter_map(|m| {
                Some(Arrow {
                    from: map_view::seat(world, *m.path.first()?)?,
                    to: map_view::seat(world, *m.path.last()?)?,
                })
            })
            .collect(),
    }
}

/// The maps of the spread of the family: before the first split, and then at
/// even intervals to the present.
#[must_use]
pub fn frames(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<Frame> {
    let start = record.root.date_bp;
    let mut out = Vec::new();
    let mut before = None;
    for k in (0..FRAMES).rev() {
        // Nobody had parted in the year before the first split.
        let date = if k == FRAMES - 1 {
            start + 1
        } else {
            (start * k / (FRAMES - 1)).next_multiple_of(50)
        };
        out.push(frame(record, (date, before), name_of));
        before = Some(date);
    }
    out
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
    let owned = |date: u32| {
        let owners = world.owners(date).into_iter();
        let own = |o: Option<&Holder>| o.is_some_and(|o| o.speaks(&node.id));
        owners.map(|o| (own(o), is_family(o))).collect::<Vec<_>>()
    };
    let (first, now) = (owned(start_bp), owned(end_bp));
    let named = |lands: Vec<&RegionId>| lands.iter().map(|r| region_name(world, **r).0).collect();
    let home = world.lands(&node.id, start_bp);
    let (ever, last) = (world.lands_ever(&node.id), world.lands(&node.id, end_bp));
    let others = outline(world, |c| now[c.0].1 && !now[c.0].0);
    Some(Range {
        key: node.id.clone(),
        now: outline(world, |c| now[c.0].0),
        others: Some(others).filter(|o| !o.is_empty()),
        first: outline(world, |c| first[c.0].0),
        start_bp,
        gained: named(ever.iter().filter(|r| !home.contains(r)).collect()),
        lost: named(ever.iter().filter(|r| !last.contains(r)).collect()),
        home: named(home.iter().collect()),
    })
}

/// The lands of a state at its greatest.
#[must_use]
pub fn extent(record: &FamilyRecord, realm: &Realm, name_of: &dyn Fn(&str) -> String) -> Extent {
    let world = &record.world;
    let date = realm.height_bp;
    let owners = world.owners(date);
    let regions = map_view::regions(world);
    let own = |c: CellId| {
        let home = regions[c.0] == Some(realm.capital.0);
        home || owners[c.0].is_some_and(|o| o.speaks(&realm.ruler))
    };
    let province = |c: CellId| regions[c.0].is_some_and(|r| realm.ruled(RegionId(r), date));
    let heartland = world.land.cells().filter(|c| own(*c)).collect();
    let names = vec![(heartland, name_of(&realm.ruler))];
    Extent {
        own: outline(world, own),
        ruled: outline(world, |c| own(c) || province(c)),
        labels: map_view::labels(&world.land, names, HALF),
    }
}

/// The areas of the attested languages: of the living ones today, and where
/// none of those is spoken, of the others at their date. Each comes with its
/// node id.
#[must_use]
pub fn attested(record: &FamilyRecord) -> Vec<Option<String>> {
    let world = &record.world;
    let mut out: Vec<Option<String>> = vec![None; world.land.cover.len()];
    let mut leaves: Vec<&LanguageNode> = record.root.nodes();
    leaves.retain(|n| n.children.is_empty());
    leaves.sort_by_key(|n| n.date_bp);
    for n in leaves {
        let date = if n.date_bp == 0 { 0 } else { n.date_bp + 1 };
        for (cell, owner) in out.iter_mut().zip(world.owners(date)) {
            if cell.is_none() && owner.is_some_and(|o| o.speaks(&n.id)) {
                *cell = Some(n.id.clone());
            }
        }
    }
    out
}

/// A map of the attested languages.
#[derive(Debug, Serialize)]
pub struct Spread {
    /// The areas of those with the feature shown and of those without it.
    pub with: Vec<String>,
    pub without: Vec<String>,
    pub labels: Vec<Label>,
}

/// The attested languages with a feature and without it.
#[must_use]
pub fn spread(
    record: &FamilyRecord,
    has: &BTreeSet<String>,
    name_of: &dyn Fn(&str) -> String,
) -> Spread {
    let land = &record.world.land;
    let areas = attested(record);
    let groups = cells_by(&areas);
    let numbers: BTreeMap<&String, usize> = groups.keys().copied().zip(1..).collect();
    let numbered: Vec<Option<usize>> = (land.cells().zip(&areas))
        .map(|(c, a)| (!land.is_sea(c)).then(|| a.as_ref().map_or(0, |a| numbers[a])))
        .collect();
    let mut paths = map_view::areas(land, &numbered);
    let mut out = Spread {
        with: Vec::new(),
        without: Vec::new(),
        labels: Vec::new(),
    };
    for (id, i) in numbers {
        let side = if has.contains(id) {
            &mut out.with
        } else {
            &mut out.without
        };
        side.extend(paths.remove(&i));
    }
    let names = groups.into_iter().map(|(id, cells)| {
        let dead = record.root.find(id).is_some_and(|n| n.date_bp > 0);
        (cells, name_of(id) + if dead { " †" } else { "" })
    });
    out.labels = map_view::labels(land, names.collect(), MIDDLE);
    out
}
