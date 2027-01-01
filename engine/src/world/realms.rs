//! States that came to rule other lands, and empires (docs/parts/world.md).
//!
//! A people founds a state, which takes the lands around it one by one,
//! holds them for some generations, and loses them again. This is played
//! over the finished tree and its migrations, before the rest of the land
//! changes hands, and before anybody borrows a word: whom a people is ruled
//! by decides whose words it learns.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::WorldData;
use super::society::{self, Polity, Subsistence};
use super::{Lands, People, RegionId, Span, World};
use crate::lexicon::catalogue::ConceptId;
use crate::rng::{Probability, Seed, Stream};

/// Lifetimes of realms are known roughly.
const ROUND: u32 = 10;

/// The end of a province that is still held, while the realms are played.
const OPEN: u32 = u32::MAX;

/// A land under the rule of another people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Province {
    pub region: RegionId,
    pub from_bp: u32,
    /// When it was lost; 0 if it never was.
    pub to_bp: u32,
}

/// How a realm came to its end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Downfall {
    /// It broke up together with the language of its rulers.
    Divided,
    /// Another realm took its capital.
    Conquered {
        /// The language of the conquerors, by node id.
        by: String,
    },
    /// Its provinces rose against it.
    Revolt,
    /// Its rulers fought each other.
    Strife,
    /// It is not heard of after the last texts in its rulers' language.
    Vanished,
}

/// A state that ruled lands beyond its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Realm {
    /// The language of its rulers, by node id.
    pub ruler: String,
    /// What they called it, in their own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meaning: Vec<ConceptId>,
    pub capital: RegionId,
    pub from_bp: u32,
    /// When it ended; 0 if it still stands.
    pub to_bp: u32,
    /// How it ended; `None` if it still stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downfall: Option<Downfall>,
    /// The lands it ruled beside its rulers' own, in the order they were
    /// taken. A land lost and taken again is there twice.
    pub provinces: Vec<Province>,
    /// The date at which it first had the most lands, of those at which it
    /// ruled others, and how many, its rulers' own among them.
    pub height_bp: u32,
    pub lands: u32,
    /// Whether it was large enough to be called an empire.
    pub empire: bool,
}

/// Whether a time from one date to another has a date in it, counting the
/// first and, unless it lasts to the present, not the last.
const fn within(from_bp: u32, to_bp: u32, date_bp: u32) -> bool {
    date_bp <= from_bp && (date_bp > to_bp || to_bp == 0)
}

impl Realm {
    /// Whether it stood just after the events of a date.
    #[must_use]
    pub const fn stood(&self, date_bp: u32) -> bool {
        within(self.from_bp, self.to_bp, date_bp)
    }

    /// Whether it ruled a land, not its rulers' own, just after the events
    /// of a date.
    #[must_use]
    pub fn ruled(&self, region: RegionId, date_bp: u32) -> bool {
        let mut those = self.provinces.iter().filter(|p| p.region == region);
        those.any(|p| within(p.from_bp, p.to_bp, date_bp))
    }
}

/// A realm while it is being played.
struct Live {
    realm: Realm,
    /// The branch of its rulers.
    at: usize,
    /// When it is to fall, if nothing comes before; 0 for never.
    falls_bp: u32,
    /// How many provinces it will take at most.
    reach: usize,
}

impl Live {
    fn open(&self) -> impl Iterator<Item = &Province> {
        self.realm.provinces.iter().filter(|p| p.to_bp == OPEN)
    }

    fn holds(&self, r: RegionId) -> bool {
        self.realm.capital == r || self.open().any(|p| p.region == r)
    }

    /// How much of its time has passed, in percent.
    fn age(&self, date_bp: u32) -> u32 {
        let life = (self.realm.from_bp - self.falls_bp).max(1);
        self.realm.from_bp.saturating_sub(date_bp) * 100 / life
    }

    fn lose(&mut self, date_bp: u32, r: RegionId) {
        for p in &mut self.realm.provinces {
            if p.region == r && p.to_bp == OPEN {
                p.to_bp = date_bp;
            }
        }
    }

    fn close(&mut self, date_bp: u32, downfall: Option<Downfall>) {
        for p in &mut self.realm.provinces {
            if p.to_bp == OPEN {
                p.to_bp = date_bp;
            }
        }
        self.realm.to_bp = date_bp;
        self.realm.downfall = downfall;
    }
}

/// The game, as it stands at a date.
struct Play<'a> {
    data: &'a WorldData,
    world: &'a World,
    all: &'a [Span<'a>],
    /// The lands of the peoples of the family.
    lands: &'a Lands,
    live: Vec<Live>,
    over: Vec<Realm>,
    /// The languages whose speakers have had a realm.
    had: BTreeSet<String>,
}

impl Play<'_> {
    /// Ends a realm. One that never ruled another's land is forgotten.
    fn finish(&mut self, i: usize, date_bp: u32, downfall: Option<Downfall>) {
        let mut l = self.live.remove(i);
        l.close(date_bp, downfall);
        if !l.realm.provinces.is_empty() {
            self.over.push(l.realm);
        }
    }

    /// The date a people's branch ends: 0 if it lives on, or is not of the
    /// family.
    fn end_of(&self, at: usize) -> u32 {
        self.all.get(at).map_or(0, |s| s.shape.date_bp)
    }

    /// What has come to an end since the last step.
    fn ends(&mut self, date_bp: u32, rng: &mut Stream) {
        let mut i = 0;
        while i < self.live.len() {
            let l = &self.live[i];
            let branch = self.end_of(l.at);
            let falls = l.falls_bp;
            if falls.max(branch) < date_bp || falls.max(branch) == 0 {
                i += 1;
                continue;
            }
            let downfall = if branch >= falls {
                let split = self.all.get(l.at);
                if split.is_some_and(|s| !s.shape.children.is_empty()) {
                    Downfall::Divided
                } else {
                    Downfall::Vanished
                }
            } else {
                let d = &self.data.realms;
                match rng.weighted_index(&[d.revolt, d.strife]) {
                    Some(1) => Downfall::Strife,
                    _ => Downfall::Revolt,
                }
            };
            self.finish(i, falls.max(branch), Some(downfall));
        }
    }

    /// Peoples of the family that came to a province since the last step are
    /// nobody's subjects. Those whose language split where they lived still
    /// are.
    fn settlers(&mut self, date_bp: u32, before_bp: u32) {
        let new = (self.lands.0.iter()).filter(|s| s.from_bp >= date_bp && s.from_bp < before_bp);
        for s in new {
            let span = self.all.iter().find(|x| x.shape.id == s.language);
            let parent = span.and_then(|x| x.parent).map(|k| &self.all[k].shape.id);
            let stayed = self.lands.0.iter().any(|x| {
                Some(&x.language) == parent && x.region == s.region && x.to_bp == s.from_bp
            });
            if !stayed {
                for l in &mut self.live {
                    l.lose(s.from_bp, s.region);
                }
            }
        }
    }

    /// The peoples that could found a realm now, each with its branch and
    /// its chance.
    fn founders(&self, date_bp: u32) -> Vec<(usize, &People, Probability)> {
        let d = &self.data.realms;
        let taken = |p: &People| {
            self.had.contains(&p.language) || self.live.iter().any(|l| l.holds(p.home))
        };
        let family = self.all.iter().zip(&self.world.peoples).enumerate();
        // The first people is known from no more than its words.
        let family = family.filter(|(_, (s, _))| {
            s.start_bp.is_some_and(|b| b > date_bp)
                && s.shape.date_bp.saturating_add(d.shortest_years) <= date_bp
        });
        let chance = |s: Polity| d.founding.get(&s).copied().unwrap_or(Probability::NEVER);
        let family = family.map(|(k, (_, p))| (k, p, chance(p.society.polity)));
        // The others are described as the family first knew them; how they
        // were ruled later is a matter of the era.
        let outside = society::era(self.data, date_bp).map_or(Probability::NEVER, |e| {
            let all = e.polities.values().sum::<u32>().max(1);
            let each = e.polities.iter().map(|(p, w)| chance(*p).ppm() * w);
            Probability::from_ppm(each.sum::<u32>() / all)
        });
        let outside = self
            .world
            .outsiders
            .iter()
            .map(|p| (usize::MAX, p, outside));
        family
            .chain(outside)
            .filter(|(_, p, _)| p.society.subsistence != Subsistence::Foraging && !taken(p))
            .collect()
    }

    fn found(&mut self, date_bp: u32, rng: &mut Stream) {
        let d = &self.data.realms;
        let mut new = Vec::new();
        for (at, p, chance) in self.founders(date_bp) {
            if !rng.chance(chance) || self.live.len() + new.len() >= d.most {
                continue;
            }
            let years = rng.range_inclusive(d.years_min, d.years_max) / ROUND * ROUND;
            let split = self.all.get(at).filter(|s| !s.shape.children.is_empty());
            let split = split.map(|s| s.shape.date_bp);
            let split = split.filter(|s| date_bp - s <= d.years_max);
            let falls_bp = split
                .filter(|_| rng.chance(d.lasts_to_split))
                .unwrap_or(date_bp.saturating_sub(years));
            let reach = rng.choose_weighted(&d.reach, |r| r.weight);
            new.push(Live {
                realm: Realm {
                    ruler: p.language.clone(),
                    name: None,
                    meaning: Vec::new(),
                    capital: p.home,
                    from_bp: date_bp,
                    to_bp: 0,
                    downfall: None,
                    provinces: Vec::new(),
                    height_bp: date_bp,
                    lands: 1,
                    empire: false,
                },
                at,
                falls_bp,
                reach: reach.map_or(0, |r| r.provinces),
            });
        }
        self.had.extend(new.iter().map(|l| l.realm.ruler.clone()));
        self.live.extend(new);
    }

    /// The lands next to a realm, and how likely each is to be the next it
    /// takes. Where its rulers' descendants would live one day, they had
    /// often ruled before.
    fn frontier(&self, i: usize, date_bp: u32) -> Vec<(RegionId, u32)> {
        let l = &self.live[i];
        let d = &self.data.realms;
        let all = (0..self.world.regions.len()).map(RegionId);
        let peoples = self.lands.of(&l.realm.ruler, date_bp);
        let own = all.clone();
        let own: Vec<RegionId> = own.filter(|r| l.holds(*r) || peoples.contains(r)).collect();
        let daughters = self.all.iter().zip(&self.world.peoples);
        let heirs: BTreeSet<RegionId> = daughters
            .filter(|(s, _)| s.parent == Some(l.at))
            .map(|(_, p)| p.home)
            .collect();
        let weight = |r: RegionId| {
            let ways = self.world.borders.iter().filter(|b| match b.between {
                [a, b] => (a == r && own.contains(&b)) || (b == r && own.contains(&a)),
            });
            let easiest = ways.map(|b| if b.hard { 1 } else { 3 }).max().unwrap_or(0);
            let ruled = (self.live.iter().enumerate()).any(|(j, x)| j != i && x.holds(r));
            let factor = if heirs.contains(&r) { d.heirs } else { 1 };
            easiest * factor * if ruled { 1 } else { 3 }
        };
        all.filter(|r| !own.contains(r))
            .map(|r| (r, weight(r)))
            .collect()
    }

    /// Realms grow while they are young and shrink when they are old.
    fn change(&mut self, date_bp: u32, rng: &mut Stream) {
        let d = &self.data.realms;
        let mut i = 0;
        while i < self.live.len() {
            let l = &self.live[i];
            let (age, held) = (l.age(date_bp), l.open().count());
            let safe = self.end_of(l.at) + ROUND <= date_bp;
            if age < d.rises_percent && held < l.reach && safe && rng.chance(d.grows) {
                let frontier = self.frontier(i, date_bp);
                if let Some(&(r, _)) = rng.choose_weighted(&frontier, |(_, w)| *w) {
                    i = self.annex(date_bp, i, r);
                }
            } else if age >= d.wanes_percent && held > 0 && l.falls_bp > 0 && rng.chance(d.wanes) {
                // The farthest is lost first.
                let ways = self.world.ways(self.data, l.realm.capital);
                let far = l.open().map(|p| p.region);
                let far = far.max_by_key(|r| (ways.get(r).map(|w| w.0), Reverse(*r)));
                if let Some(r) = far {
                    self.live[i].lose(date_bp, r);
                }
            }
            i += 1;
        }
    }

    /// Gives a realm a land, and says where the realm is in the list then: if
    /// the land was another's capital, that realm is over.
    fn annex(&mut self, date_bp: u32, mut i: usize, r: RegionId) -> usize {
        let by = self.live[i].realm.ruler.clone();
        if let Some(j) = self.live.iter().position(|l| l.realm.capital == r) {
            // One founded or enlarged at this very step is left alone.
            let other = &self.live[j].realm;
            if other.from_bp == date_bp || other.provinces.iter().any(|p| p.from_bp == date_bp) {
                return i;
            }
            self.finish(j, date_bp, Some(Downfall::Conquered { by }));
            i -= usize::from(j < i);
        }
        for l in &mut self.live {
            // One that took it at this very step keeps it.
            if (l.realm.provinces.iter()).any(|p| p.region == r && p.from_bp == date_bp) {
                return i;
            }
            l.lose(date_bp, r);
        }
        self.live[i].realm.provinces.push(Province {
            region: r,
            from_bp: date_bp,
            to_bp: OPEN,
        });
        i
    }
}

/// Finds how large each realm of a world was at its height, once it is known
/// who held which land: its rulers' people may have settled more of it
/// between two conquests.
pub(super) fn measure(data: &WorldData, world: &mut World) {
    let size = |r: &Realm, date_bp: u32| {
        let rulers = world.holder(r.capital, date_bp).map(|f| &f.who);
        let own = |x: RegionId| world.holder(x, date_bp).map(|f| &f.who) == rulers;
        let all = (0..world.regions.len()).map(RegionId);
        let count = all.filter(|x| r.ruled(*x, date_bp) || own(*x)).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    };
    let height = |r: &Realm| {
        let taken = r.provinces.iter().map(|p| p.from_bp);
        let settled = world.holdings.iter().map(|h| h.from_bp);
        let dates: BTreeSet<u32> = taken.chain(settled).filter(|d| r.stood(*d)).collect();
        let rules = |d: &u32| r.provinces.iter().any(|p| r.ruled(p.region, *d));
        let dates = dates.into_iter().filter(rules);
        dates.map(|d| (size(r, d), d)).max()
    };
    let heights: Vec<Option<(u32, u32)>> = world.realms.iter().map(height).collect();
    for (r, height) in world.realms.iter_mut().zip(heights) {
        if let Some((lands, date_bp)) = height {
            (r.lands, r.height_bp) = (lands, date_bp);
        }
        r.empire = r.lands >= data.realms.empire_lands;
    }
}

/// Plays the rise and fall of the realms of a world. Returns them in the
/// order they were founded. `measure` tells later how large they were.
pub(super) fn play(
    seed: Seed,
    data: &WorldData,
    world: &World,
    all: &[Span<'_>],
    lands: &Lands,
) -> Vec<Realm> {
    let Some(start_bp) = all.first().map(|s| s.shape.date_bp) else {
        return Vec::new();
    };
    let mut play = Play {
        data,
        world,
        all,
        lands,
        live: Vec::new(),
        over: Vec::new(),
        had: BTreeSet::new(),
    };
    let mut rng = Stream::new(seed, "world/realms");
    let step = data.realms.step_years;
    let mut before = start_bp;
    for date in (0..start_bp.div_ceil(step)).rev().map(|k| k * step) {
        play.ends(date, &mut rng);
        play.settlers(date, before);
        if date > 0 {
            // Later ones are states of today, or were part of them (`states`).
            if date > data.states.from_bp {
                play.found(date, &mut rng);
            }
            play.change(date, &mut rng);
        }
        before = date;
    }
    while !play.live.is_empty() {
        play.finish(0, 0, None);
    }
    let mut out = play.over;
    out.sort_by(|a, b| (Reverse(a.from_bp), &a.ruler).cmp(&(Reverse(b.from_bp), &b.ruler)));
    out
}
