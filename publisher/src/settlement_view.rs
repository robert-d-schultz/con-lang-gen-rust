//! How the land changed hands: a story for each migration and what it set
//! off, and a series of maps of who lived where.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::world::{
    Event, Fate, Folk, Holder, Livelihood, Mobility, Motive, RegionId, Society, Terrain, World,
};
use serde::Serialize;

use crate::map_view::{self, LineView, Point, Square};

/// The most maps in the series, the first of them of the time before any
/// migration.
const MAX_FRAMES: usize = 6;

/// A people that left when its language split.
#[derive(Debug, Serialize)]
pub struct Leaver {
    pub name: String,
    pub region: String,
    pub terrain: &'static str,
}

/// A split of a language.
#[derive(Debug, Serialize)]
pub struct Parting {
    pub key: String,
    pub era: String,
    pub name: String,
    pub motive: &'static str,
    /// The state that its speakers had ruled, if they parted as it fell.
    pub realm: Option<String>,
    pub stayed: String,
    pub leavers: Vec<Leaver>,
}

/// An attack that took no land.
#[derive(Debug, Serialize)]
pub struct RaidView {
    /// Who attacked, as "the herders of X".
    pub by: String,
    /// The people attacked, and where.
    pub on: String,
    pub region: String,
    /// Whether the attacked had towns.
    pub towns: bool,
}

/// A land that changed hands.
#[derive(Debug, Serialize)]
pub struct Arrival {
    pub region: String,
    /// Who came, as "the herders of X", or how they lived if they came from
    /// beyond the map.
    pub by: String,
    pub from_beyond: bool,
    /// The language of the family that the newcomers spoke, if they did, and
    /// what the name that they gave the land means.
    pub settlers: Option<String>,
    pub named: Option<String>,
    /// Whose land it was, as "semi-nomadic herders".
    pub loser: String,
    /// The language of the family that they spoke, if they did: the last of
    /// its speakers.
    pub ended: Option<String>,
    /// Whether they had towns.
    pub towns: bool,
    /// The kind of `Fate`, and the land it names.
    pub fate: &'static str,
    pub to: String,
}

/// What happened at one time and place.
#[derive(Debug, Serialize)]
pub struct Story {
    pub date_bp: u32,
    pub raid: Option<RaidView>,
    pub parting: Option<Parting>,
    /// The lands taken. After a parting they were taken by those who left;
    /// otherwise the first by whoever stirred. Whoever moved on took the
    /// next.
    pub arrivals: Vec<Arrival>,
    /// Whether no people of the family had a part in it.
    pub aside: bool,
}

/// How the languages and the names of the lands are cited.
#[derive(Clone, Copy)]
pub struct Citing<'a> {
    /// A language's printed name, by node id.
    pub name_of: &'a dyn Fn(&str) -> String,
    /// What a region's name means.
    pub meaning_of: &'a dyn Fn(RegionId) -> Option<String>,
}

/// How many of the peoples who lost their land met with one kind of `Fate`.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct FateCount {
    pub fate: &'static str,
    pub count: usize,
}

/// A people outside the family that took up another livelihood.
#[derive(Debug, Serialize)]
pub struct LivelihoodChange {
    /// As "the herders of X".
    pub who: String,
    pub now: &'static str,
    pub date_bp: u32,
}

/// What the changes of hands came to over the whole time.
#[derive(Debug, Serialize)]
pub struct Turnover {
    pub from_bp: u32,
    pub to_bp: u32,
    pub takings: usize,
    /// How many of them were by peoples of the family.
    pub by_family: usize,
    /// The fates of settled losers and of mobile ones, the commonest first.
    pub settled: Vec<FateCount>,
    pub mobile: Vec<FateCount>,
    pub livelihoods: Vec<LivelihoodChange>,
}

/// A region on a map of the series.
#[derive(Debug, Serialize)]
pub struct Plot {
    pub square: Square,
    pub region: String,
    pub people: String,
    /// `family`, `outside` or `unknown`.
    pub kind: &'static str,
    /// Whether there was fighting in the time of the map.
    pub fought: bool,
}

/// One map of the series.
#[derive(Debug, Serialize)]
pub struct Frame {
    /// The dates of the first and last migration on it.
    pub from_bp: u32,
    pub to_bp: u32,
    /// Whether it shows the time before any of them, or the state of today.
    pub first: bool,
    pub last: bool,
    pub plots: Vec<Plot>,
    /// Arrows over the borders that peoples of the family crossed, and over
    /// those that others did.
    pub family: Vec<LineView>,
    pub others: Vec<LineView>,
}

/// Those whom the speakers of a language found in their land, or beside it.
#[derive(Debug, Serialize)]
pub struct Strangers {
    /// As "semi-nomadic herders".
    pub who: String,
    pub region: String,
    /// The name of their language family, if it is known.
    pub family: Option<String>,
    /// `under` them, `before` them, or `beside` them.
    pub place: &'static str,
}

pub const fn terrain(t: Terrain) -> &'static str {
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

const fn motive(m: Motive) -> &'static str {
    match m {
        Motive::Crowding => "crowding",
        Motive::Drought => "drought",
        Motive::War => "war",
        Motive::Pasture => "pasture",
        Motive::Trade => "trade",
        Motive::Partition => "partition",
    }
}

/// The name of the era that a date falls in.
#[must_use]
pub fn era_at(world: &World, date_bp: u32) -> String {
    let mut latest_first = world.eras.iter().rev();
    let era = latest_first.find(|x| x.from_bp >= date_bp);
    era.map(|x| x.name.clone()).unwrap_or_default()
}

/// How a people lives: "semi-nomadic herders".
#[must_use]
pub fn way_of_life(l: Livelihood, m: Mobility) -> String {
    let l = livelihood(l);
    match m {
        Mobility::Nomadic => format!("nomadic {l}"),
        Mobility::SemiNomadic => format!("semi-nomadic {l}"),
        Mobility::Settled => l.to_owned(),
    }
}

/// The name of a region, and what kind of land it is.
#[must_use]
pub fn region_name(world: &World, id: RegionId) -> (String, String) {
    world.region(id).map_or_else(Default::default, |r| {
        let name = r.name.clone().unwrap_or_default();
        (name, terrain(r.terrain).to_owned())
    })
}

const fn has_towns(s: Society) -> bool {
    matches!(s, Society::Chiefdom | Society::State)
}

/// Those who lived in a region, as "the herders of X".
fn people_of(
    world: &World,
    folk: &Folk,
    home: RegionId,
    name_of: &dyn Fn(&str) -> String,
) -> String {
    let (land, lived) = (region_name(world, home).0, livelihood(folk.livelihood));
    match &folk.who {
        Holder::Speakers { language } => format!("the {} people", name_of(language)),
        Holder::Outside { family, .. } => format!("the {} {lived} of {land}", name_of(family)),
        Holder::Unknown { .. } => format!("the {lived} of {land}"),
    }
}

/// The kind of a fate, and the land it names.
const fn fate_of(fate: Fate) -> (&'static str, Option<RegionId>) {
    match fate {
        Fate::MovedOn { to } => ("moved_on", Some(to)),
        Fate::Withdrew { to } => ("withdrew", Some(to)),
        Fate::Left => ("left", None),
        Fate::Broken { at } => ("broken", Some(at)),
        Fate::Scattered => ("scattered", None),
        Fate::Absorbed => ("absorbed", None),
        Fate::Subjected => ("subjected", None),
        Fate::Fled { to } => ("fled", Some(to)),
        Fate::Destroyed => ("destroyed", None),
        Fate::Assimilated => ("assimilated", None),
    }
}

/// Counts each kind of fate, the commonest first.
fn count_fates(fates: impl Iterator<Item = &'static str>) -> Vec<FateCount> {
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for fate in fates {
        *counts.entry(fate).or_default() += 1;
    }
    let mut out: Vec<FateCount> = (counts.into_iter())
        .map(|(fate, count)| FateCount { fate, count })
        .collect();
    // The sort is stable, so that ties stay in order of name.
    out.sort_by_key(|c| std::cmp::Reverse(c.count));
    out
}

/// The peoples outside the family that took up another livelihood in the
/// land they held, each change once however many lands they held.
fn livelihood_changes(world: &World, name_of: &dyn Fn(&str) -> String) -> Vec<LivelihoodChange> {
    let mut held: BTreeMap<usize, &Folk> = BTreeMap::new();
    let mut seen: BTreeSet<(&Holder, u32)> = BTreeSet::new();
    let mut out = Vec::new();
    for h in &world.holdings {
        let Some(old) = held.insert(h.region.0, &h.folk) else {
            continue;
        };
        if old.who == h.folk.who
            && old.livelihood != h.folk.livelihood
            && !matches!(old.who, Holder::Speakers { .. })
            && seen.insert((&old.who, h.from_bp))
        {
            out.push(LivelihoodChange {
                who: people_of(world, old, h.region, name_of),
                now: livelihood(h.folk.livelihood),
                date_bp: h.from_bp,
            });
        }
    }
    out
}

/// Sums up how land changed hands, if any did.
#[must_use]
pub fn turnover(world: &World, name_of: &dyn Fn(&str) -> String) -> Option<Turnover> {
    let takings: Vec<(u32, &Folk, &Folk, Fate)> = (world.events.iter())
        .filter_map(|e| match &e.event {
            // Who gave up a language under foreign rule lost no land.
            Event::Taking { by, from, fate, .. } if *fate != Fate::Assimilated => {
                Some((e.date_bp, by, from, *fate))
            }
            _ => None,
        })
        .collect();
    let fates = |settled: bool| {
        let those = (takings.iter())
            .filter(move |(_, _, from, _)| (from.mobility == Mobility::Settled) == settled);
        count_fates(those.map(|(.., fate)| fate_of(*fate).0))
    };
    Some(Turnover {
        from_bp: takings.iter().map(|t| t.0).max()?,
        to_bp: takings.iter().map(|t| t.0).min()?,
        takings: takings.len(),
        by_family: (takings.iter())
            .filter(|(_, by, ..)| matches!(by.who, Holder::Speakers { .. }))
            .count(),
        settled: fates(true),
        mobile: fates(false),
        livelihoods: livelihood_changes(world, name_of),
    })
}

fn arrival(world: &World, event: &Event, cite: Citing<'_>) -> Option<Arrival> {
    let name_of = cite.name_of;
    let Event::Taking {
        region,
        by,
        came_from,
        from,
        fate,
    } = event
    else {
        return None;
    };
    let (fate, to) = fate_of(*fate);
    let lived = way_of_life(from.livelihood, from.mobility);
    let (loser, ended) = match &from.who {
        Holder::Speakers { language } => {
            let name = name_of(language);
            (format!("the {name} people"), Some(name))
        }
        Holder::Outside { family, .. } => (format!("{} {lived}", name_of(family)), None),
        Holder::Unknown { .. } => (lived, None),
    };
    Some(Arrival {
        region: region_name(world, *region).0,
        by: came_from.map_or_else(
            || way_of_life(by.livelihood, by.mobility),
            |home| people_of(world, by, home, name_of),
        ),
        from_beyond: came_from.is_none(),
        named: match &by.who {
            Holder::Speakers { language } => (world.region(*region))
                .filter(|r| r.named_in.as_ref() == Some(language))
                .and_then(|_| (cite.meaning_of)(*region)),
            _ => None,
        },
        settlers: match &by.who {
            Holder::Speakers { language } => Some(name_of(language)),
            _ => None,
        },
        loser,
        ended,
        towns: has_towns(from.society),
        fate,
        to: to.map(|t| region_name(world, t).0).unwrap_or_default(),
    })
}

/// Tells the events in order, those that belong together as one story.
#[must_use]
pub fn stories(world: &World, cite: Citing<'_>) -> Vec<Story> {
    let name_of = cite.name_of;
    let mut out: Vec<Story> = Vec::new();
    // Who may take land next in the story that is being told.
    let mut moving: Vec<&Holder> = Vec::new();
    let mut leavers: Vec<Holder> = Vec::new();
    for e in &world.events {
        let new = Story {
            date_bp: e.date_bp,
            raid: None,
            parting: None,
            arrivals: Vec::new(),
            aside: false,
        };
        match &e.event {
            Event::Contact { .. } => {}
            Event::Raid {
                by,
                from,
                region,
                on,
            } => {
                let Holder::Speakers { language } = &on.who else {
                    continue;
                };
                out.push(Story {
                    raid: Some(RaidView {
                        by: people_of(world, by, *from, name_of),
                        on: name_of(language),
                        region: region_name(world, *region).0,
                        towns: has_towns(on.society),
                    }),
                    ..new
                });
                (moving, leavers) = (Vec::new(), Vec::new());
            }
            Event::Split {
                language,
                motive: why,
                stayed,
                migrations,
            } => {
                let leaver = |m: &conlang_engine::world::Migration| {
                    let home = m.path.last().copied().unwrap_or(RegionId(0));
                    let land = world.region(home);
                    Leaver {
                        name: name_of(&m.language),
                        region: region_name(world, home).0,
                        terrain: land.map_or("", |r| terrain(r.terrain)),
                    }
                };
                let parting = Parting {
                    key: language.clone(),
                    era: era_at(world, e.date_bp),
                    name: name_of(language),
                    motive: motive(*why),
                    realm: (world.realm_of(language))
                        .filter(|_| *why == Motive::Partition)
                        .and_then(|r| r.name.clone()),
                    stayed: name_of(stayed),
                    leavers: migrations.iter().map(leaver).collect(),
                };
                // The attack that made them leave, if one did.
                let raided = |s: &&mut Story| {
                    let on = s.raid.as_ref().map(|r| &r.on);
                    s.date_bp == e.date_bp && s.parting.is_none() && on == Some(&parting.name)
                };
                match out.last_mut().filter(raided) {
                    Some(story) => story.parting = Some(parting),
                    None => out.push(Story {
                        parting: Some(parting),
                        ..new
                    }),
                }
                moving = Vec::new();
                let who = migrations.iter().map(|m| Holder::Speakers {
                    language: m.language.clone(),
                });
                leavers = who.collect();
            }
            // That is told of the states.
            Event::Taking {
                fate: Fate::Assimilated,
                ..
            } => {}
            Event::Taking { by, from, fate, .. } => {
                let Some(told) = arrival(world, &e.event, cite) else {
                    continue;
                };
                if !leavers.contains(&by.who) && !moving.contains(&&by.who) {
                    out.push(new);
                    leavers.clear();
                }
                if let Some(story) = out.last_mut() {
                    story.arrivals.push(told);
                }
                moving = match fate {
                    Fate::MovedOn { .. } => vec![&from.who],
                    _ => Vec::new(),
                };
            }
        }
    }
    for s in &mut out {
        let mut lands = s.arrivals.iter();
        let foreign = lands.all(|a| a.settlers.is_none() && a.ended.is_none());
        s.aside = foreign && s.parting.is_none() && s.raid.is_none();
    }
    out
}

/// Puts the dates of the migrations in at most `most` groups, joining those
/// that are nearest in time. The dates run from the earliest.
fn periods(dates: &[u32], most: usize) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = dates.iter().map(|&d| (d, d)).collect();
    out.dedup();
    while out.len() > most.max(1) {
        // The shortest span that two neighbours would make together, so that
        // no one map has to show too long a time.
        let spans = out.windows(2).map(|w| w[0].0 - w[1].1).enumerate();
        let Some((i, _)) = spans.min_by_key(|(_, span)| *span) else {
            break;
        };
        out[i].1 = out[i + 1].1;
        out.remove(i + 1);
    }
    out
}

/// The borders that peoples crossed in a period, each with the direction and
/// whether one of them was of the family; and where there was fighting.
fn moves(world: &World, (from_bp, to_bp): (u32, u32)) -> (Crossings, Vec<RegionId>) {
    let mut hops: Crossings = BTreeMap::new();
    let mut fought = Vec::new();
    let mut cross = |a: Option<(u32, u32)>, b: Option<(u32, u32)>, family: bool| {
        if let (Some(a), Some(b)) = (a, b) {
            *hops.entry((a, b)).or_default() |= family;
        }
    };
    let cell = |r: RegionId| Some(world.cell(r));
    let within = |date: u32| (to_bp..=from_bp).contains(&date);
    for e in world.events.iter().filter(|e| within(e.date_bp)) {
        match &e.event {
            Event::Contact { .. } => {}
            Event::Raid { region, .. } => fought.push(*region),
            Event::Split { migrations, .. } => {
                for hop in migrations.iter().flat_map(|m| m.path.windows(2)) {
                    cross(cell(hop[0]), cell(hop[1]), true);
                }
            }
            Event::Taking {
                fate: Fate::Assimilated,
                ..
            } => {}
            Event::Taking {
                region,
                by,
                came_from,
                fate,
                ..
            } => {
                let family = matches!(by.who, Holder::Speakers { .. });
                let start = came_from.map_or_else(|| world.beyond(*region), cell);
                cross(start, cell(*region), family);
                match *fate {
                    Fate::Withdrew { to } => cross(cell(*region), cell(to), false),
                    Fate::Left => cross(cell(*region), world.beyond(*region), false),
                    Fate::Broken { at } => {
                        cross(cell(*region), cell(at), false);
                        fought.push(at);
                    }
                    Fate::Fled { to } => {
                        cross(cell(*region), cell(to), false);
                        fought.push(*region);
                    }
                    Fate::Subjected | Fate::Destroyed => fought.push(*region),
                    Fate::MovedOn { .. } | Fate::Scattered | Fate::Absorbed | Fate::Assimilated => {
                    }
                }
            }
        }
    }
    (hops, fought)
}

/// Borders by the cells on either side, in the direction of the crossing.
type Crossings = BTreeMap<((u32, u32), (u32, u32)), bool>;

/// A region on a map with those who live there.
#[must_use]
pub fn plot(
    world: &World,
    start: Point,
    region: RegionId,
    folk: Option<&Folk>,
    fought: bool,
    name_of: &dyn Fn(&str) -> String,
) -> Plot {
    let (kind, people) = match folk.map(|f| (&f.who, f)) {
        Some((Holder::Speakers { language }, _)) => ("family", name_of(language)),
        Some((Holder::Outside { family, .. }, _)) => ("outside", name_of(family)),
        Some((Holder::Unknown { .. }, f)) => ("unknown", livelihood(f.livelihood).to_owned()),
        None => ("unknown", String::new()),
    };
    Plot {
        square: map_view::square(start, world.cell(region)),
        region: region_name(world, region).0,
        people,
        kind,
        fought,
    }
}

/// The maps of who lived where: before the first migration, and after those
/// of each period.
#[must_use]
pub fn frames(world: &World, name_of: &dyn Fn(&str) -> String) -> Vec<Frame> {
    let start = map_view::origin(world.sea);
    let moved = |e: &&conlang_engine::world::WorldEvent| match &e.event {
        Event::Split { .. } => true,
        Event::Taking { fate, .. } => *fate != Fate::Assimilated,
        _ => false,
    };
    let dates: Vec<u32> = (world.events.iter().filter(moved))
        .map(|e| e.date_bp)
        .collect();
    let plot = |i: usize, folk: Option<&Folk>, fought: bool| {
        plot(world, start, RegionId(i), folk, fought, name_of)
    };
    let regions = 0..world.regions.len();
    let at_first = |i: usize| {
        let mut all = world.holdings.iter();
        all.find(|h| h.region == RegionId(i)).map(|h| &h.folk)
    };
    let before = dates.first().copied().unwrap_or(0);
    let mut out = vec![Frame {
        from_bp: before,
        to_bp: before,
        first: true,
        last: dates.is_empty(),
        plots: (regions.clone())
            .map(|i| plot(i, at_first(i), false))
            .collect(),
        family: Vec::new(),
        others: Vec::new(),
    }];
    let periods = periods(&dates, MAX_FRAMES - 1);
    let count = periods.len();
    for (k, (from_bp, to_bp)) in periods.into_iter().enumerate() {
        let (hops, fought) = moves(world, (from_bp, to_bp));
        let arrows = |family: bool| {
            let those = hops.iter().filter(move |(_, f)| **f == family);
            those
                .map(|(&(a, b), _)| map_view::crossing(start, a, b))
                .collect()
        };
        let last = k + 1 == count;
        let date = if last { 0 } else { to_bp };
        out.push(Frame {
            from_bp,
            to_bp,
            first: false,
            last,
            plots: (regions.clone())
                .map(|i| {
                    let r = RegionId(i);
                    plot(i, world.holder(r, date), fought.contains(&r))
                })
                .collect(),
            family: arrows(true),
            others: arrows(false),
        });
    }
    out
}

/// Whose words the speakers of a language may have learned that nobody has
/// recorded: those who had their land before them, or else a neighbour of
/// whose language nothing is known.
#[must_use]
pub fn strangers(
    world: &World,
    language: &str,
    start_bp: u32,
    name_of: &dyn Fn(&str) -> String,
) -> Option<Strangers> {
    let describe = |folk: &Folk, region: RegionId, place: &'static str| Strangers {
        who: way_of_life(folk.livelihood, folk.mobility),
        region: region_name(world, region).0,
        family: match &folk.who {
            Holder::Outside { family, .. } => Some(name_of(family)),
            _ => None,
        },
        place,
    };
    let of_family = |h: &Holder| matches!(h, Holder::Speakers { .. });
    let own = |h: &Holder| matches!(h, Holder::Speakers { language: l } if l == language);
    let found = world.events.iter().find_map(|e| match &e.event {
        Event::Taking {
            region,
            by,
            from,
            fate,
            ..
        } if own(&by.who) && !of_family(&from.who) && *fate != Fate::Assimilated => {
            let stayed = matches!(fate, Fate::Absorbed | Fate::Subjected);
            Some(describe(
                from,
                *region,
                if stayed { "under" } else { "before" },
            ))
        }
        _ => None,
    });
    found.or_else(|| {
        let home = world.people(language)?.home;
        let around = world.neighbours(home).into_iter();
        let mut around = around.filter_map(|r| Some((r, world.holder(r, start_bp)?)));
        let (r, folk) = around.find(|(_, f)| matches!(f.who, Holder::Unknown { .. }))?;
        Some(describe(folk, r, "beside"))
    })
}

#[cfg(test)]
mod tests {
    use super::{FateCount, count_fates, periods};

    #[test]
    fn periods_cover_every_date_in_order() {
        let dates = [4300, 4300, 3980, 3620, 3230, 2400, 2000, 1930, 1570, 860];
        let p = periods(&dates, 5);
        assert_eq!(p.len(), 5);
        assert!(p.windows(2).all(|w| w[0].1 > w[1].0));
        for d in dates {
            assert_eq!(p.iter().filter(|(a, b)| (*b..=*a).contains(&d)).count(), 1);
        }
        assert_eq!(periods(&[900], 5), [(900, 900)]);
        assert!(periods(&[], 5).is_empty());
    }

    #[test]
    fn fates_are_counted_the_commonest_first() {
        let fates = ["withdrew", "left", "fled", "left"];
        let counted = |fate, count| FateCount { fate, count };
        assert_eq!(
            count_fates(fates.into_iter()),
            [
                counted("left", 2),
                counted("fled", 1),
                counted("withdrew", 1)
            ]
        );
        assert!(count_fates(std::iter::empty()).is_empty());
    }
}
