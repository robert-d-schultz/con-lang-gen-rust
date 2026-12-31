//! How the land changed hands: a story for each migration and what it set
//! off.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::record::FamilyRecord;
use conlang_engine::world::{
    Event, Fate, Folk, Holder, Motive, RegionId, Settlement, Society, Terrain, World,
};
use serde::Serialize;

use crate::inference_view::{Evidence, evidence, first_texts};
use crate::society_view::{livelihood, way_of_life};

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
    /// How many sound laws each branch has to itself, if it has any.
    pub laws: Vec<(String, usize)>,
    /// Those who moved away, and those who parted in the lands they had.
    pub leavers: Vec<Leaver>,
    pub parted: Vec<Leaver>,
    /// The old home of the people, where the first of them stayed.
    pub home: String,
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
    /// Whether they were a people of the family.
    pub kin: bool,
    /// Their language, if it is of the family and these were the last of its
    /// speakers.
    pub ended: Option<String>,
    /// Whether they had towns.
    pub towns: bool,
    /// The kind of `Fate`, and the land it names.
    pub fate: &'static str,
    pub to: String,
    /// What it is inferred from, if it was before the first texts.
    pub evidence: Vec<Evidence>,
    /// The lands that changed hands in turn, each taken by those who had lost
    /// the one before.
    pub onward: Vec<Arrival>,
}

/// What happened at one time and place.
#[derive(Debug, Serialize)]
pub struct Story {
    pub date_bp: u32,
    pub raid: Option<RaidView>,
    pub parting: Option<Parting>,
    /// The lands taken. After a parting they were taken by those who left;
    /// otherwise the first by whoever stirred.
    pub arrivals: Vec<Arrival>,
    /// Whether no people of the family had a part in it.
    pub aside: bool,
    /// Whether it was before the first texts, so that it is only inferred.
    pub inferred: bool,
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
    /// How often peoples of the family were those who took land: `always`,
    /// `mostly`, `often`, `seldom` or `never`.
    pub by_family: &'static str,
    /// The fates of settled losers and of mobile ones, the commonest first.
    pub settled: Vec<FateCount>,
    pub mobile: Vec<FateCount>,
    pub livelihoods: Vec<LivelihoodChange>,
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

const fn motive(m: Motive) -> &'static str {
    match m {
        Motive::Crowding => "crowding",
        Motive::Drought => "drought",
        Motive::War => "war",
        Motive::Pasture => "pasture",
        Motive::Trade => "trade",
        Motive::Partition => "partition",
        Motive::Distance => "distance",
    }
}

/// The name of the era that a date falls in.
#[must_use]
pub fn era_at(world: &World, date_bp: u32) -> String {
    let mut latest_first = world.eras.iter().rev();
    let era = latest_first.find(|x| x.from_bp >= date_bp);
    era.map(|x| x.name.clone()).unwrap_or_default()
}

/// The name of a region, and what kind of land it is.
#[must_use]
pub fn region_name(world: &World, id: RegionId) -> (String, String) {
    world.region(id).map_or_else(Default::default, |r| {
        let name = r.name().unwrap_or_default().to_owned();
        (name, terrain(r.terrain).to_owned())
    })
}

const fn has_towns(s: Society) -> bool {
    matches!(s.settlement, Settlement::Towns)
}

/// Those who lived in a region, as "the herders of X".
fn people_of(
    world: &World,
    folk: &Folk,
    home: RegionId,
    name_of: &dyn Fn(&str) -> String,
) -> String {
    let (land, lived) = (
        region_name(world, home).0,
        livelihood(folk.society.subsistence),
    );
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
            && livelihood(old.society.subsistence) != livelihood(h.folk.society.subsistence)
            && !matches!(old.who, Holder::Speakers { .. })
            && seen.insert((&old.who, h.from_bp))
        {
            out.push(LivelihoodChange {
                who: people_of(world, old, h.region, name_of),
                now: livelihood(h.folk.society.subsistence),
                date_bp: h.from_bp,
            });
        }
    }
    out
}

/// How many of some events were of a kind, in a word: the count would lend
/// them a precision that no scholar could reach.
const fn how_often(n: usize, of: usize) -> &'static str {
    if n == 0 {
        "never"
    } else if n == of {
        "always"
    } else if n * 2 > of {
        "mostly"
    } else if n * 4 > of {
        "often"
    } else {
        "seldom"
    }
}

/// Sums up how land changed hands since the first texts, if any did.
#[must_use]
pub fn turnover(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Option<Turnover> {
    let world = &record.world;
    let texts_bp = first_texts(record, name_of)?.date_bp;
    let takings: Vec<(u32, &Folk, &Folk, Fate)> = (world.events.iter())
        .filter(|e| e.date_bp <= texts_bp)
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
            .filter(move |(_, _, from, _)| from.society.settlement.moves() != settled);
        count_fates(those.map(|(.., fate)| fate_of(*fate).0))
    };
    Some(Turnover {
        from_bp: takings.iter().map(|t| t.0).max()?,
        to_bp: takings.iter().map(|t| t.0).min()?,
        by_family: how_often(
            (takings.iter())
                .filter(|(_, by, ..)| matches!(by.who, Holder::Speakers { .. }))
                .count(),
            takings.len(),
        ),
        settled: fates(true),
        mobile: fates(false),
        livelihoods: livelihood_changes(world, name_of)
            .into_iter()
            .filter(|c| c.date_bp <= texts_bp)
            .collect(),
    })
}

fn arrival(world: &World, date_bp: u32, event: &Event, cite: Citing<'_>) -> Option<Arrival> {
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
    let lived = way_of_life(from.society);
    let (loser, ended) = match &from.who {
        Holder::Speakers { language } => {
            let name = name_of(language);
            if world.lands(language, date_bp).is_empty() {
                (format!("the {name} people"), Some(name))
            } else {
                (format!("a group of {name} speakers"), None)
            }
        }
        Holder::Outside { family, .. } => (format!("{} {lived}", name_of(family)), None),
        Holder::Unknown { .. } => (lived, None),
    };
    Some(Arrival {
        region: region_name(world, *region).0,
        by: came_from.map_or_else(
            || way_of_life(by.society),
            |home| people_of(world, by, home, name_of),
        ),
        from_beyond: came_from.is_none(),
        named: match &by.who {
            Holder::Speakers { language } => (world.region(*region))
                .filter(|r| r.named.as_ref().is_some_and(|n| n.named_in == *language))
                .and_then(|_| (cite.meaning_of)(*region)),
            _ => None,
        },
        settlers: match &by.who {
            Holder::Speakers { language } => Some(name_of(language)),
            _ => None,
        },
        loser,
        kin: matches!(from.who, Holder::Speakers { .. }),
        ended,
        towns: has_towns(from.society),
        fate,
        to: to.map(|t| region_name(world, t).0).unwrap_or_default(),
        evidence: Vec::new(),
        onward: Vec::new(),
    })
}

/// Puts each taking by those who had just lost their own land under the one
/// that set them moving.
fn linked(arrivals: Vec<Arrival>) -> Vec<Arrival> {
    let mut out: Vec<Arrival> = Vec::new();
    for a in arrivals {
        let mover = out.last_mut().filter(|first| {
            let last = first.onward.last().unwrap_or(first);
            last.fate == "moved_on" && last.to == a.region && a.settlers.is_none()
        });
        match mover {
            Some(first) => first.onward.push(a),
            None => out.push(a),
        }
    }
    out
}

/// Tells the events in order, those that belong together as one story. Of
/// the time before the first texts only what can be inferred is told, so that
/// attacks that took no land are left out.
#[must_use]
pub fn stories(record: &FamilyRecord, cite: Citing<'_>) -> Vec<Story> {
    let (world, name_of) = (&record.world, cite.name_of);
    let texts_bp = first_texts(record, name_of).map_or(0, |t| t.date_bp);
    let laws: BTreeMap<&str, usize> = (record.root.nodes().into_iter())
        .filter_map(|n| Some((n.id.as_str(), n.history.as_ref()?.sound_changes.len())))
        .collect();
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
            inferred: e.date_bp > texts_bp,
        };
        match &e.event {
            Event::Contact { .. } => {}
            Event::Raid { .. } if new.inferred => {}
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
                parted,
            } => {
                let leaver = |(language, home): (&str, RegionId)| {
                    let land = world.region(home);
                    Leaver {
                        name: name_of(language),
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
                    laws: (std::iter::once(stayed))
                        .chain(migrations.iter().map(|m| &m.language))
                        .chain(parted.iter().map(|p| &p.language))
                        .filter_map(|l| Some((name_of(l), *laws.get(l.as_str())?)))
                        .filter(|(_, count)| *count > 0)
                        .collect(),
                    leavers: (migrations.iter())
                        .filter_map(|m| Some((m.language.as_str(), *m.path.last()?)))
                        .map(leaver)
                        .collect(),
                    parted: (parted.iter())
                        .map(|p| leaver((&p.language, p.home)))
                        .collect(),
                    home: (world.people(language))
                        .map(|p| region_name(world, p.home).0)
                        .unwrap_or_default(),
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
                let Some(mut told) = arrival(world, e.date_bp, &e.event, cite) else {
                    continue;
                };
                if new.inferred {
                    told.evidence = evidence(record, &e.event, cite);
                    // Nobody could know of a language that ended then.
                    told.ended = None;
                    if told.evidence.is_empty() {
                        continue;
                    }
                }
                let goes_on = leavers.contains(&by.who) || moving.contains(&&by.who);
                // What was written of is not told with what is inferred.
                let parted = out.last().is_some_and(|s| s.inferred != new.inferred);
                if !goes_on || parted {
                    out.push(new);
                }
                if !goes_on {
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
    // A people that lost two lands at one date ended with the second.
    let mut ended = BTreeSet::new();
    for a in out
        .iter_mut()
        .rev()
        .flat_map(|s| s.arrivals.iter_mut().rev())
    {
        a.ended = a.ended.take().filter(|name| ended.insert(name.clone()));
    }
    for s in &mut out {
        let mut lands = s.arrivals.iter();
        let foreign = lands.all(|a| a.settlers.is_none() && !a.kin);
        s.aside = foreign && s.parting.is_none() && s.raid.is_none();
        if !s.inferred {
            s.arrivals = linked(std::mem::take(&mut s.arrivals));
        }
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
        who: way_of_life(folk.society),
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
    use super::{FateCount, count_fates};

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
