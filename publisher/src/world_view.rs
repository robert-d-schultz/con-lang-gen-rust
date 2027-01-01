//! The speakers and their world: the map, who lived where, and the events
//! that parted them and brought them together, from the record's `world`.

use conlang_engine::record::FamilyRecord;
use conlang_engine::world::{People, Region, RegionId, Side};
use conlang_engine::writing::ScriptOrigin;
use serde::Serialize;

use crate::contact_view::{self, AreaView, ContactView};
use crate::culture_view::{self, CultureView};
use crate::index_view::sort_key;
use crate::inference_view::{self, FirstTexts};
use crate::map_view::{self, Ground};
use crate::realm_view::{self, RealmView};
use crate::settlement_view::{self, Citing, Story, Turnover, region_name};
use crate::shared::{meaning, place_meaning};
use crate::society_view::SocietyView;
use crate::state_view::{self, Citizens, StateView, StatesMap};
use crate::territory_view::{self, Advance, Frame, Numbered, Range};
use crate::writing_view;

/// Where a land lies on the map, as "in the northeast".
const fn side(s: Side) -> &'static str {
    match s {
        Side::Centre => "centre",
        Side::North => "north",
        Side::NorthEast => "northeast",
        Side::East => "east",
        Side::SouthEast => "southeast",
        Side::South => "south",
        Side::SouthWest => "southwest",
        Side::West => "west",
        Side::NorthWest => "northwest",
    }
}

/// A people of another family that wrote.
#[derive(Debug, Serialize)]
pub struct Literate {
    pub name: String,
    pub since_bp: u32,
    /// Whether a language of the family has a script of the same descent.
    pub taught: bool,
}

/// A row of the table of peoples.
#[derive(Debug, Serialize)]
pub struct PeopleRow {
    pub name: String,
    pub region: String,
    /// What the region's name means.
    pub region_means: String,
    pub terrain: String,
    /// Which side of the map it is on.
    pub side: &'static str,
    pub society: SocietyView,
    /// Whether they founded a state later that ruled others.
    pub state: bool,
}

/// A land in the list of those that the book names.
#[derive(Debug, Serialize)]
pub struct LandRow {
    pub name: String,
    pub means: String,
    pub terrain: String,
    pub side: &'static str,
    /// The lands that touch it, and those across a water.
    pub beside: Vec<String>,
    pub over_sea: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct WorldView {
    pub ground: Ground,
    /// Where each land lies and what its name means, by name. Who had it when
    /// is not said: nobody could know.
    pub lands: Vec<LandRow>,
    /// When the proto-language split.
    pub first_bp: u32,
    pub culture: Option<CultureView>,
    /// The first people's lands, its home first.
    pub homelands: Vec<String>,
    /// Every people, parents before daughters; the first is the
    /// proto-language's.
    pub peoples: Vec<PeopleRow>,
    /// The first texts of the area. What was before them is inferred.
    pub first_texts: Option<FirstTexts>,
    /// How land changed hands, in order of time.
    pub stories: Vec<Story>,
    /// What those changes came to, if there were any.
    pub turnover: Option<Turnover>,
    /// The states that ruled other peoples, in the order they were founded.
    pub realms: Vec<RealmView>,
    /// The states of today, the oldest first, with a map and with the living
    /// languages by where they are spoken.
    pub states: Vec<StateView>,
    pub states_map: StatesMap,
    pub citizens: Vec<Citizens>,
    /// How far the family had come by which date.
    pub advance: Advance,
    /// The maps of the languages, the earliest first.
    pub frames: Vec<Frame>,
    pub contacts: Vec<ContactView>,
    /// The peoples of other families.
    pub outsiders: Vec<PeopleRow>,
    /// Those of them that wrote, by when they began to.
    pub literate: Vec<Literate>,
    /// A feature that contact spread.
    pub area: Option<AreaView>,
    pub area_map: Vec<Numbered>,
    /// The area of each language below the proto-language.
    pub ranges: Vec<Range>,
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

fn lands(record: &FamilyRecord) -> Vec<LandRow> {
    let world = &record.world;
    let row = |(i, r): (usize, &Region)| {
        let id = RegionId(i);
        let next = |by_sea: bool| -> Vec<String> {
            let borders = world.borders.iter().filter(|b| b.by_sea == by_sea);
            let others = borders.filter_map(|b| match b.between {
                [a, b] if a == id => Some(b),
                [a, b] if b == id => Some(a),
                _ => None,
            });
            let mut names: Vec<String> = others.map(|o| region_name(world, o).0).collect();
            names.retain(|n| !n.is_empty());
            names.sort_by_cached_key(|n| sort_key(n));
            names
        };
        let (name, terrain) = region_name(world, id);
        Some(LandRow {
            name,
            means: place_meaning(record, Some(r.named.as_ref()?)),
            terrain,
            side: side(world.side(&r.cells)),
            beside: next(false),
            over_sea: next(true),
        })
    };
    let mut out: Vec<LandRow> = world.regions.iter().enumerate().filter_map(row).collect();
    out.sort_by_cached_key(|l| sort_key(&l.name));
    out
}

/// Builds the view. `name_of` gives a language's printed name by node id.
#[must_use]
pub fn build(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> WorldView {
    let world = &record.world;
    let area = contact_view::area(record, name_of);
    // The first people's lands, before its language split.
    let mut homelands: Vec<RegionId> = Vec::new();
    for h in world.holdings.iter().take(world.regions.len()) {
        if h.folk.who.speaks(&record.root.id) {
            homelands.push(h.region);
        }
    }
    let home = world.peoples.first().map(|p| p.home);
    homelands.sort_by_key(|r| (Some(*r) != home, *r));
    let rows = |peoples: &[People]| -> Vec<PeopleRow> {
        let row = |p: &People| {
            let (region, terrain) = region_name(world, p.home);
            let named = world.region(p.home);
            PeopleRow {
                name: name_of(&p.language),
                region,
                region_means: place_meaning(record, named.and_then(|r| r.named.as_ref())),
                terrain,
                side: named.map_or("", |r| side(world.side(&r.cells))),
                society: SocietyView::of(p.society),
                state: world.realm_of(&p.language).is_some(),
            }
        };
        peoples.iter().map(row).collect()
    };
    WorldView {
        ground: map_view::ground(world),
        lands: lands(record),
        first_bp: record.root.date_bp,
        culture: culture_view::build(record, name_of),
        homelands: (homelands.iter())
            .map(|r| region_name(world, *r).0)
            .collect(),
        peoples: rows(&world.peoples),
        first_texts: inference_view::first_texts(record, name_of),
        stories: settlement_view::stories(
            record,
            Citing {
                name_of,
                meaning_of: &|r| {
                    let named = world.region(r)?.named.as_ref()?;
                    Some(meaning(record, &named.meaning))
                },
            },
        ),
        turnover: settlement_view::turnover(record, name_of),
        realms: realm_view::realms(record, name_of),
        states: state_view::states(record, name_of),
        states_map: state_view::map(record, name_of),
        citizens: state_view::citizens(record, name_of),
        advance: territory_view::advance(record, name_of),
        frames: territory_view::frames(record, name_of),
        contacts: contact_view::contacts(record, name_of),
        outsiders: rows(&world.outsiders),
        literate: literate(record),
        area_map: (area.as_ref()).map_or_else(Vec::new, |a| {
            territory_view::spread(record, &a.ids, name_of)
        }),
        area,
        ranges: (record.root.nodes().into_iter())
            .filter_map(|n| territory_view::range(record, n))
            .collect(),
    }
}
