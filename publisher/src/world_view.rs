//! The speakers and their world: the map, who lived where, and the events
//! that parted them and brought them together, from the record's `world`.

use conlang_engine::record::FamilyRecord;
use conlang_engine::world::{People, Region, RegionId, Society};
use conlang_engine::writing::ScriptOrigin;
use serde::Serialize;

use crate::contact_view::{self, AreaView, ContactView};
use crate::map_view::{self, Ground, Square};
use crate::realm_view::{self, RealmView};
use crate::settlement_view::{
    self, Citing, Frame, Story, Turnover, region_name, terrain, way_of_life,
};
use crate::shared::meaning;
use crate::writing_view;

const fn society(s: Society) -> &'static str {
    match s {
        Society::Band => "bands",
        Society::Tribe => "tribes",
        Society::Chiefdom => "chiefdoms",
        Society::State => "a state",
    }
}

#[derive(Debug, Serialize)]
pub struct RegionView {
    pub square: Square,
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
    pub livelihood: String,
    pub society: String,
}

#[derive(Debug, Serialize)]
pub struct WorldView {
    pub ground: Ground,
    pub regions: Vec<RegionView>,
    /// Every people, parents before daughters; the first is the
    /// proto-language's.
    pub peoples: Vec<PeopleRow>,
    /// How land changed hands, in order of time.
    pub stories: Vec<Story>,
    /// What those changes came to, if there were any.
    pub turnover: Option<Turnover>,
    /// The states that ruled other peoples, in the order they were founded.
    pub realms: Vec<RealmView>,
    /// The maps of who lived where, the earliest first.
    pub frames: Vec<Frame>,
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

/// Builds the view. `name_of` gives a language's printed name by node id.
#[must_use]
pub fn build(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> WorldView {
    let world = &record.world;
    let start = map_view::origin(world.sea);
    let area = contact_view::area(record, name_of);
    let region = |(i, r): (usize, &Region)| {
        let at_home = || world.peoples.iter().filter(move |p| p.home == RegionId(i));
        RegionView {
            square: map_view::square(start, world.cell(RegionId(i))),
            name: r.name.clone(),
            terrain: terrain(r.terrain).to_owned(),
            languages: at_home()
                .filter_map(|p| record.root.find(&p.language))
                .filter(|n| n.children.is_empty())
                .map(|n| (name_of(&n.id), n.date_bp > 0))
                .collect(),
            areal: (area.as_ref()).is_some_and(|a| at_home().any(|p| a.ids.contains(&p.language))),
            outsiders: (world.outsiders.iter())
                .find(|p| p.home == RegionId(i))
                .map(|p| name_of(&p.language)),
            homeland: world.peoples.first().is_some_and(|p| p.home.0 == i),
        }
    };
    let regions = world.regions.iter().enumerate().map(region).collect();
    let rows = |peoples: &[People]| -> Vec<PeopleRow> {
        let row = |p: &People| {
            let (region, terrain) = region_name(world, p.home);
            let named = world.region(p.home);
            PeopleRow {
                name: name_of(&p.language),
                region,
                region_means: named.map_or_else(String::new, |r| meaning(record, &r.meaning)),
                terrain,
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
        regions,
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
        frames: settlement_view::frames(world, name_of),
        contacts: contact_view::contacts(record, name_of),
        outsiders: rows(&world.outsiders),
        literate: literate(record),
        area,
    }
}
