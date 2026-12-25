//! The states that ruled other peoples: when, whom, and what came of it for
//! the languages of the ruled.

use std::collections::BTreeSet;

use conlang_engine::history::Successor;
use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::world::{Downfall, Event, Fate, Holder, Realm, RegionId};
use conlang_engine::writing::ScriptOrigin;
use serde::Serialize;

use crate::map_view;
use crate::settlement_view::{Plot, plot, region_name};
use crate::shared::meaning;

/// The most states that get a map.
const MAX_MAPS: usize = 4;
/// The fields that rulers have the words for, and the most words given of
/// them.
const RULERS_FIELDS: [&str; 4] = ["society", "law and custom", "war", "belief"];
const MAX_WORDS: usize = 6;

/// The words that the speakers of a language took over from their rulers.
#[derive(Debug, Serialize)]
pub struct Learned {
    pub words: usize,
    /// What some of those mean that have to do with government, war and
    /// belief.
    pub official: Vec<String>,
    /// How many of those there are.
    pub officials: usize,
}

/// A language of the family whose speakers a state ruled.
#[derive(Debug, Serialize)]
pub struct Subject {
    pub name: String,
    pub from_bp: u32,
    pub to_bp: u32,
    pub learned: Learned,
    /// Whether its script was taken from the rulers in that time.
    pub script: bool,
}

/// A people that gave up its language for that of its rulers.
#[derive(Debug, Serialize)]
pub struct Convert {
    pub region: String,
    pub date_bp: u32,
    /// The language, if it was one of the family.
    pub language: Option<String>,
    /// The other family their language was of, if that is known.
    pub family: Option<String>,
}

/// A map of a state at its greatest.
#[derive(Debug, Serialize)]
pub struct Extent {
    pub plots: Vec<Plot>,
    /// `capital`, `province` or `other` for each plot.
    pub ranks: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct RealmView {
    pub name: String,
    pub means: String,
    /// The name of its rulers' language.
    pub ruler: String,
    /// Whether that is of another family.
    pub outside: bool,
    pub empire: bool,
    pub capital: String,
    pub from_bp: u32,
    /// 0 if it still stands.
    pub to_bp: u32,
    /// The kind of `Downfall`, or `stands`.
    pub downfall: &'static str,
    /// The rulers' language of whoever conquered it.
    pub conqueror: Option<String>,
    pub height_bp: u32,
    /// The lands it ruled then, without its rulers' own.
    pub provinces: Vec<String>,
    pub subjects: Vec<Subject>,
    pub converts: Vec<Convert>,
    /// Its map, for the largest.
    pub extent: Option<Extent>,
}

/// What a chapter tells of a state that its speakers founded.
#[derive(Debug, Serialize)]
pub struct OwnRealm {
    pub name: String,
    pub empire: bool,
    pub from_bp: u32,
    pub to_bp: u32,
    /// How many lands it had at its greatest, its own among them.
    pub lands: u32,
    /// Whether it broke up as the language split.
    pub divided: bool,
}

/// What a chapter tells of a state that ruled its speakers.
#[derive(Debug, Serialize)]
pub struct Rule {
    pub name: String,
    pub empire: bool,
    pub ruler: String,
    pub from_bp: u32,
    pub to_bp: u32,
    pub learned: Learned,
}

/// The states in the history of one language.
#[derive(Debug, Serialize)]
pub struct Rules {
    pub own: Option<OwnRealm>,
    pub others: Vec<Rule>,
}

fn learned(record: &FamilyRecord, node: &LanguageNode, ruler: &str) -> Learned {
    let changes = node.history.iter().flat_map(|h| &h.lexical_changes);
    let from_them: Vec<_> = changes
        .filter(|c| matches!(&c.successor, Successor::Loan { from, .. } if from == ruler))
        .collect();
    let infos = from_them
        .iter()
        .filter_map(|c| record.concepts.get(&c.concept));
    let official = infos.filter(|i| RULERS_FIELDS.contains(&i.field.as_str()));
    let official: Vec<String> = official.map(|i| i.gloss.clone()).collect();
    Learned {
        words: from_them.len(),
        officials: official.len(),
        official: official.into_iter().take(MAX_WORDS).collect(),
    }
}

/// When a language's branch lasted, from its start to its date.
fn branch(node: &LanguageNode) -> Option<(u32, u32)> {
    Some((node.history.as_ref()?.start_bp, node.date_bp))
}

/// The states that a language's speakers founded or were ruled by.
#[must_use]
pub fn rules(
    record: &FamilyRecord,
    node: &LanguageNode,
    name_of: &dyn Fn(&str) -> String,
) -> Rules {
    let world = &record.world;
    let own = world.realm_of(&node.id).map(|r| OwnRealm {
        name: r.name.clone().unwrap_or_default(),
        empire: r.empire,
        from_bp: r.from_bp,
        to_bp: r.to_bp,
        lands: r.lands,
        divided: r.downfall == Some(Downfall::Divided),
    });
    let mut others: Vec<(&str, Rule)> = Vec::new();
    let times = branch(node).map(|b| world.rules_over(&node.id, b));
    for (r, from_bp, to_bp) in times.into_iter().flatten() {
        // Lands lost and taken again make one time of rule here.
        if let Some((_, rule)) = others.iter_mut().find(|(ruler, _)| *ruler == r.ruler) {
            rule.to_bp = to_bp;
            continue;
        }
        let rule = Rule {
            name: r.name.clone().unwrap_or_default(),
            empire: r.empire,
            ruler: name_of(&r.ruler),
            from_bp,
            to_bp,
            learned: learned(record, node, &r.ruler),
        };
        others.push((&r.ruler, rule));
    }
    Rules {
        own,
        others: others.into_iter().map(|(_, r)| r).collect(),
    }
}

fn subjects(
    record: &FamilyRecord,
    realm: &Realm,
    name_of: &dyn Fn(&str) -> String,
) -> Vec<Subject> {
    let mut out = Vec::new();
    for node in record.root.nodes() {
        let Some(times) = branch(node) else { continue };
        let ruled = record.world.rules_over(&node.id, times);
        let mut ruled = ruled.iter().filter(|(r, ..)| r.ruler == realm.ruler);
        let Some(&(_, from_bp, first_to)) = ruled.next() else {
            continue;
        };
        let to_bp = ruled.map(|r| r.2).fold(first_to, u32::min);
        let origin = node.language.writing.as_ref().map(|w| &w.origin);
        let script = matches!(origin, Some(ScriptOrigin::Borrowed { from, date_bp })
            if *from == realm.ruler && (to_bp..=from_bp).contains(date_bp));
        out.push(Subject {
            name: name_of(&node.id),
            from_bp,
            to_bp,
            learned: learned(record, node, &realm.ruler),
            script,
        });
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.from_bp));
    out
}

/// Those who took over the language of a state's rulers while it stood.
fn converts(
    record: &FamilyRecord,
    realm: &Realm,
    name_of: &dyn Fn(&str) -> String,
) -> Vec<Convert> {
    let world = &record.world;
    let events = world.events.iter().filter_map(|e| match &e.event {
        Event::Taking {
            region,
            came_from: Some(from),
            from: folk,
            fate: Fate::Assimilated,
            ..
        } if *from == realm.capital && e.date_bp < realm.from_bp && e.date_bp >= realm.to_bp => {
            Some(Convert {
                region: region_name(world, *region).0,
                date_bp: e.date_bp,
                language: match &folk.who {
                    Holder::Speakers { language } => Some(name_of(language)),
                    _ => None,
                },
                family: match &folk.who {
                    Holder::Outside { family, .. } => Some(name_of(family)),
                    _ => None,
                },
            })
        }
        _ => None,
    });
    events.collect()
}

fn extent(record: &FamilyRecord, realm: &Realm, name_of: &dyn Fn(&str) -> String) -> Extent {
    let world = &record.world;
    let start = map_view::origin(world.sea);
    let all = || (0..world.regions.len()).map(RegionId);
    let date = realm.height_bp;
    Extent {
        plots: all()
            .map(|r| plot(world, start, r, world.holder(r, date), false, name_of))
            .collect(),
        ranks: all()
            .map(|r| {
                if r == realm.capital {
                    "capital"
                } else if realm.ruled(r, date) {
                    "province"
                } else {
                    "other"
                }
            })
            .collect(),
    }
}

/// Every state that ruled others, in the order they were founded.
#[must_use]
pub fn realms(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<RealmView> {
    let world = &record.world;
    // The largest get maps, and of those the earliest first.
    let mut by_size: Vec<usize> = (0..world.realms.len()).collect();
    by_size.sort_by_key(|&i| std::cmp::Reverse(world.realms[i].lands));
    let mapped: BTreeSet<usize> = by_size.into_iter().take(MAX_MAPS).collect();
    let view = |(i, r): (usize, &Realm)| {
        let held = (r.provinces.iter()).filter(|p| r.ruled(p.region, r.height_bp));
        let held: BTreeSet<RegionId> = held.map(|p| p.region).collect();
        RealmView {
            name: r.name.clone().unwrap_or_default(),
            means: meaning(record, &r.meaning),
            ruler: name_of(&r.ruler),
            outside: world.is_outside(&r.ruler),
            empire: r.empire,
            capital: region_name(world, r.capital).0,
            from_bp: r.from_bp,
            to_bp: r.to_bp,
            downfall: match &r.downfall {
                None => "stands",
                Some(Downfall::Divided) => "divided",
                Some(Downfall::Conquered { .. }) => "conquered",
                Some(Downfall::Revolt) => "revolt",
                Some(Downfall::Strife) => "strife",
                Some(Downfall::Vanished) => "vanished",
            },
            conqueror: match &r.downfall {
                Some(Downfall::Conquered { by }) => Some(name_of(by)),
                _ => None,
            },
            height_bp: r.height_bp,
            provinces: held.iter().map(|x| region_name(world, *x).0).collect(),
            subjects: subjects(record, r, name_of),
            converts: converts(record, r, name_of),
            extent: mapped.contains(&i).then(|| extent(record, r, name_of)),
        }
    };
    world.realms.iter().enumerate().map(view).collect()
}
