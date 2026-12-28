//! The speakers and their world: the map, who lived where, and the events
//! that parted them and brought them together, from the record's `world`.

use std::collections::BTreeSet;

use conlang_engine::record::FamilyRecord;
use conlang_engine::world::{People, RegionId, Side, Society};
use conlang_engine::writing::ScriptOrigin;
use serde::Serialize;

use crate::contact_view::{self, AreaView, ContactView};
use crate::culture_view::{self, CultureView};
use crate::map_view::{self, Ground};
use crate::realm_view::{self, RealmView};
use crate::settlement_view::{self, Citing, Story, Turnover, region_name, way_of_life};
use crate::shared::meaning;
use crate::state_view::{self, Citizens, StateView, StatesMap};
use crate::territory_view::{self, Advance, Frame, Numbered, Range};
use crate::writing_view;

const fn society(s: Society) -> &'static str {
    match s {
        Society::Band => "bands",
        Society::Tribe => "tribes",
        Society::Chiefdom => "chiefdoms",
        Society::State => "a state",
    }
}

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
    pub livelihood: String,
    pub society: String,
    /// The most lands it held at one time.
    pub lands: usize,
}

#[derive(Debug, Serialize)]
pub struct WorldView {
    pub ground: Ground,
    /// When the proto-language split.
    pub first_bp: u32,
    pub culture: Option<CultureView>,
    /// The first people's lands, its home first.
    pub homelands: Vec<String>,
    /// Every people, parents before daughters; the first is the
    /// proto-language's.
    pub peoples: Vec<PeopleRow>,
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
    // How many lands a people held at the most, at any of the dates at which
    // one changed hands.
    let dates: BTreeSet<u32> = world.holdings.iter().map(|h| h.from_bp).collect();
    let most = |language: &str| {
        let held = dates.iter().map(|d| world.lands(language, *d).len());
        let at_first = if language == record.root.id {
            homelands.len()
        } else {
            0
        };
        held.max().unwrap_or(0).max(at_first)
    };
    let rows = |peoples: &[People]| -> Vec<PeopleRow> {
        let row = |p: &People| {
            let (region, terrain) = region_name(world, p.home);
            let named = world.region(p.home);
            PeopleRow {
                name: name_of(&p.language),
                region,
                region_means: named.map_or_else(String::new, |r| meaning(record, &r.meaning)),
                terrain,
                side: named.map_or("", |r| side(world.side(&r.cells))),
                lands: most(&p.language),
                livelihood: way_of_life(p.livelihood, p.mobility),
                society: match world.realm_of(&p.language) {
                    Some(_) if p.society != Society::State => {
                        format!("{}, later a state", society(p.society))
                    }
                    _ => society(p.society).to_owned(),
                },
            }
        };
        peoples.iter().map(row).collect()
    };
    WorldView {
        ground: map_view::ground(world),
        first_bp: record.root.date_bp,
        culture: culture_view::build(record, name_of),
        homelands: (homelands.iter())
            .map(|r| region_name(world, *r).0)
            .collect(),
        peoples: rows(&world.peoples),
        stories: settlement_view::stories(
            world,
            Citing {
                name_of,
                meaning_of: &|r| {
                    let named = world.region(r).filter(|r| !r.meaning.is_empty())?;
                    Some(meaning(record, &named.meaning))
                },
            },
        ),
        turnover: settlement_view::turnover(world, name_of),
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
