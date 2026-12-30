//! The states of today: whose they are, who else lives in them, and in which
//! of them the languages of the family are spoken.

use std::collections::BTreeSet;

use conlang_engine::record::FamilyRecord;
use conlang_engine::world::{Holder, RegionId, State, World};
use serde::Serialize;

use crate::map_view::{self, Point};
use crate::settlement_view::region_name;
use crate::shared::place_meaning;
use crate::territory_view::{self, Area};

/// A people in a state that is not its own.
#[derive(Debug, Serialize)]
pub struct Minority {
    pub name: String,
    /// Whether it is of another family.
    pub outside: bool,
    /// The lands in which it lives there.
    pub lands: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct StateView {
    /// Its number on the map.
    pub number: usize,
    pub name: String,
    pub means: String,
    /// The language of the state, if it is known.
    pub language: Option<String>,
    /// `family`, `outside`, `unknown`, or `beyond` for one whose capital is
    /// not on the map.
    pub kind: &'static str,
    pub capital: String,
    pub from_bp: u32,
    /// The state that its capital's land belonged to before.
    pub before: Option<String>,
    /// How many of its lands the map shows.
    pub lands: usize,
    /// The peoples of known languages in it, without its own.
    pub minorities: Vec<Minority>,
    /// Whether there are also some whose languages are not known.
    pub others: bool,
}

/// A state on the map.
#[derive(Debug, Serialize)]
pub struct Bordered {
    pub number: usize,
    pub path: String,
    pub at: Option<Point>,
}

/// The states of today, with the languages of the family under them.
#[derive(Debug, Serialize)]
pub struct StatesMap {
    pub areas: Vec<Area>,
    pub states: Vec<Bordered>,
}

/// In which states a living language is spoken.
#[derive(Debug, Serialize)]
pub struct Citizens {
    pub key: String,
    pub name: String,
    /// The state whose language it is, and since when that is there.
    pub own: Option<String>,
    pub since_bp: u32,
    /// The others in which it is spoken.
    pub others: Vec<String>,
}

fn named(s: &State) -> String {
    s.name().unwrap_or_default().to_owned()
}

/// The lands of a state today by who lives there, the first of each people
/// deciding the order.
fn peoples<'a>(world: &'a World, s: &State) -> Vec<(&'a Holder, Vec<RegionId>)> {
    let mut out: Vec<(&Holder, Vec<RegionId>)> = Vec::new();
    for r in s.today() {
        let Some(who) = world.holder(r, 0).map(|f| &f.who) else {
            continue;
        };
        match out.iter_mut().find(|(w, _)| w.is_kin(who)) {
            Some((_, lands)) => lands.push(r),
            None => out.push((who, vec![r])),
        }
    }
    out
}

/// Every state of today, the oldest first.
#[must_use]
pub fn states(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<StateView> {
    let world = &record.world;
    let view = |(s, number): (&State, usize)| {
        let all = peoples(world, s);
        let own = |w: &Holder| s.people.as_ref().is_some_and(|p| p.is_kin(w));
        let minority = |(who, lands): &(&Holder, Vec<RegionId>)| {
            let (id, outside) = match who {
                Holder::Speakers { language } => (language, false),
                Holder::Outside { family, .. } => (family, true),
                Holder::Unknown { .. } => return None,
            };
            Some(Minority {
                name: name_of(id),
                outside,
                lands: lands.iter().map(|r| region_name(world, *r).0).collect(),
            })
        };
        let unknown = |w: &Holder| matches!(w, Holder::Unknown { .. });
        let before = s.capital.and_then(|c| {
            let had = |x: &&State| (x.lands.iter()).any(|p| p.region == c && p.to_bp == s.from_bp);
            world.states.iter().find(had)
        });
        StateView {
            number,
            name: named(s),
            means: place_meaning(record, s.named.as_ref()),
            language: s.language().map(name_of),
            kind: match &s.people {
                None => "beyond",
                Some(Holder::Speakers { .. }) => "family",
                Some(Holder::Outside { .. }) => "outside",
                Some(Holder::Unknown { .. }) => "unknown",
            },
            capital: (s.capital).map_or_else(String::new, |c| region_name(world, c).0),
            from_bp: s.from_bp,
            before: before.map(named),
            lands: s.today().count(),
            minorities: (all.iter().filter(|(w, _)| !own(w)))
                .filter_map(minority)
                .collect(),
            others: all.iter().any(|(w, _)| unknown(w) && !own(w)),
        }
    };
    world.states.iter().zip(1..).map(view).collect()
}

/// The map of the states of today.
#[must_use]
pub fn map(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> StatesMap {
    let world = &record.world;
    let regions = map_view::regions(world);
    let state = |s: &State| {
        let lands: BTreeSet<usize> = s.today().map(|r| r.0).collect();
        let cells = world.land.cells();
        let cells: Vec<_> = cells
            .filter(|c| regions[c.0].is_some_and(|r| lands.contains(&r)))
            .collect();
        (
            map_view::border(&world.land, &cells),
            map_view::middle(&world.land, &cells),
        )
    };
    let mut areas = territory_view::today(record, name_of);
    areas.retain(|a| !a.outside);
    StatesMap {
        areas,
        states: (world.states.iter().map(state).zip(1..))
            .map(|((path, at), number)| Bordered { number, path, at })
            .collect(),
    }
}

/// Where the living languages of the family are spoken today, by state.
#[must_use]
pub fn citizens(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<Citizens> {
    let world = &record.world;
    let nodes = record.root.nodes().into_iter();
    let living = nodes.filter(|n| n.children.is_empty() && n.date_bp == 0);
    let one = |id: &str| {
        let own = world.state_of(id);
        let mut others: Vec<String> = Vec::new();
        for r in world.lands(id, 0) {
            let Some(s) = world.state_over(r) else {
                continue;
            };
            if s.language() != Some(id) && !others.contains(&named(s)) {
                others.push(named(s));
            }
        }
        Citizens {
            key: id.to_owned(),
            name: name_of(id),
            own: own.map(named),
            since_bp: own.map_or(0, |s| s.from_bp),
            others,
        }
    };
    let all = living.map(|n| one(&n.id));
    all.filter(|c| c.own.is_some() || !c.others.is_empty())
        .collect()
}
