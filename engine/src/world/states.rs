//! The states of the last centuries (DESIGN.md "The modern states, as
//! built").
//!
//! Before that, realms come and go and most land is under none (`realms`).
//! Then states divide the land among them until none of it is left: some are
//! the state of one people, others rule several, and some have their capital
//! beyond the map. A people may have no state of its own, or live on both
//! sides of a border. Many a young state was part of an older one before.
//!
//! This is worked out from who lives where today, once the settlement of the
//! land is known. It moves no people.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{StateData, WorldData};
use super::{Holder, Province, RegionId, World, draw_society};
use crate::lexicon::catalogue::ConceptId;
use crate::rng::{Seed, Stream};

/// The dates of states are given to the decade.
const ROUND: u32 = 10;

/// A state of today.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct State {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meaning: Vec<ConceptId>,
    /// The language the name is from, by node id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_in: Option<String>,
    /// The people whose language is that of the state; `None` if they live
    /// beyond the map, as its capital does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub people: Option<Holder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capital: Option<RegionId>,
    pub from_bp: u32,
    /// The ruler of the realm that it has been from the start, if it is
    /// older than the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub realm: Option<String>,
    /// The lands it had and has, its capital's among them.
    pub lands: Vec<Province>,
}

impl State {
    /// Its lands today.
    pub fn today(&self) -> impl Iterator<Item = RegionId> {
        self.lands.iter().filter(|p| p.to_bp == 0).map(|p| p.region)
    }

    /// The language of its government, by node id, if anything is known of
    /// it.
    #[must_use]
    pub fn language(&self) -> Option<&str> {
        match self.people.as_ref()? {
            Holder::Speakers { language } => Some(language),
            Holder::Outside { family, .. } => Some(family),
            Holder::Unknown { .. } => None,
        }
    }
}

/// A state while the land is divided.
struct Seat {
    state: State,
    /// Whether it was there before the younger ones.
    old: bool,
    today: BTreeSet<RegionId>,
}

/// A people of today: whether it is in one place for long enough to have a
/// capital there, and since when.
struct Nation<'a> {
    who: &'a Holder,
    /// Its main land and since when it has it.
    centre: RegionId,
    since_bp: u32,
    lands: Vec<RegionId>,
}

struct Play<'a> {
    data: &'a WorldData,
    d: &'a StateData,
    world: &'a World,
    /// Who lives in each region today.
    holders: Vec<&'a Holder>,
    /// Until when each region was under the last realm; before that no state
    /// could have it.
    free_bp: Vec<u32>,
    seats: Vec<Seat>,
}

/// The nearest decade before a date, and never none.
const fn decade(date_bp: u32) -> u32 {
    let d = date_bp / ROUND * ROUND;
    if d == 0 { ROUND } else { d }
}

impl Play<'_> {
    fn taken(&self, r: RegionId) -> bool {
        self.seats.iter().any(|s| s.today.contains(&r))
    }

    fn regions(&self) -> impl Iterator<Item = RegionId> + use<> {
        (0..self.world.regions.len()).map(RegionId)
    }

    /// The realms that still stand are states of today.
    fn realms(&mut self) {
        for realm in self.world.realms.iter().filter(|r| r.to_bp == 0) {
            let ruled = |r: RegionId| {
                realm
                    .provinces
                    .iter()
                    .find(|p| p.region == r && p.to_bp == 0)
            };
            let mut lands = Vec::new();
            for r in self.regions() {
                let own =
                    self.holders[r.0].speaks(&realm.ruler) && self.world.realm_over(r, 0).is_none();
                if let Some(p) = ruled(r) {
                    lands.push(*p);
                } else if r == realm.capital || own {
                    lands.push(Province {
                        region: r,
                        from_bp: self.since(r).min(realm.from_bp),
                        to_bp: 0,
                    });
                }
            }
            self.seats.push(Seat {
                today: lands.iter().map(|p| p.region).collect(),
                state: State {
                    name: None,
                    meaning: Vec::new(),
                    named_in: None,
                    people: Some(self.holders[realm.capital.0].clone()),
                    capital: Some(realm.capital),
                    from_bp: realm.from_bp,
                    realm: Some(realm.ruler.clone()),
                    lands,
                },
                old: true,
            });
        }
    }

    /// Since when the people of a region has it.
    fn since(&self, r: RegionId) -> u32 {
        let here = self.world.holdings.iter().rev().filter(|h| h.region == r);
        let own = here.take_while(|h| h.folk.who == *self.holders[r.0]);
        own.map(|h| h.from_bp).last().unwrap_or(0)
    }

    /// The peoples of today, in order.
    fn nations(&self) -> Vec<Nation<'_>> {
        let mut lands: BTreeMap<&Holder, Vec<RegionId>> = BTreeMap::new();
        for r in self.regions() {
            lands.entry(self.holders[r.0]).or_default().push(r);
        }
        let one = |(who, lands): (&'_ Holder, Vec<RegionId>)| {
            let home = match who {
                Holder::Speakers { language } => self.world.people(language).map(|p| p.home),
                _ => None,
            };
            let home = home.filter(|h| lands.contains(h));
            let oldest = lands
                .iter()
                .copied()
                .max_by_key(|r| (self.since(*r), Reverse(*r)));
            let centre = home.or(oldest)?;
            Some((centre, lands))
        };
        let mut out = Vec::new();
        for (who, lands) in lands {
            if let Some((centre, lands)) = one((who, lands)) {
                out.push(Nation {
                    who,
                    centre,
                    since_bp: self.since(centre),
                    lands,
                });
            }
        }
        out
    }

    /// States of single peoples, each with those of its people's lands that
    /// did not end up on the other side of a border.
    fn national(&mut self, rng: &mut Stream) {
        let mut new = Vec::new();
        for n in self.nations() {
            // Known peoples are described as they were when their languages
            // arose, and societies have grown since.
            let folk = self.world.holder(n.centre, 0);
            let society = folk.map(|f| {
                let now = draw_society(self.data, self.d.from_bp, f.livelihood, rng);
                match f.who {
                    Holder::Unknown { .. } => f.society,
                    _ => f.society.max(now),
                }
            });
            let chance = society.and_then(|s| self.d.sovereign.get(&s).copied());
            let wins = rng.chance(chance.unwrap_or_default());
            let old = !rng.chance(self.d.young);
            let years = if old {
                rng.range_inclusive(self.d.old_min, self.d.from_bp)
            } else {
                rng.range_inclusive(self.d.young_min, self.d.young_max)
            };
            let astray: Vec<bool> = n.lands.iter().map(|_| rng.chance(self.d.astray)).collect();
            if !wins || self.taken(n.centre) {
                continue;
            }
            let from_bp = years.min(n.since_bp).min(self.free_bp[n.centre.0]);
            let lands = n.lands.iter().zip(astray);
            let lands =
                lands.filter(|(r, astray)| **r == n.centre || !(*astray || self.taken(**r)));
            new.push(Seat {
                today: lands.map(|(r, _)| *r).collect(),
                state: State {
                    name: None,
                    meaning: Vec::new(),
                    named_in: None,
                    people: Some(n.who.clone()),
                    capital: Some(n.centre),
                    from_bp: decade(from_bp),
                    realm: None,
                    lands: Vec::new(),
                },
                old,
            });
        }
        self.seats.extend(new);
    }

    /// Powers whose capital is beyond the map, each by its first land on it.
    fn beyond(&mut self, rng: &mut Stream) {
        let wanted = rng.choose_weighted(&self.d.beyond, |b| b.weight);
        let wanted = wanted.map_or(0, |b| b.powers);
        for k in 0.. {
            let mut rim: Vec<RegionId> = self.regions().collect();
            rim.retain(|r| self.world.reaches_beyond(*r) && !self.taken(*r));
            // Two of them come from different sides, if they can.
            let powers = |s: &&Seat| s.state.people.is_none();
            let near: BTreeSet<RegionId> = (self.seats.iter().filter(powers))
                .flat_map(|s| &s.today)
                .flat_map(|r| self.world.neighbours(*r))
                .collect();
            if rim.iter().any(|r| !near.contains(r)) {
                rim.retain(|r| !near.contains(r));
            }
            // Somebody must have the land.
            if k >= wanted && !self.seats.is_empty() {
                return;
            }
            let all: Vec<RegionId> = self.regions().filter(|r| !self.taken(*r)).collect();
            let Some(&first) = rng.choose(&rim).or_else(|| rng.choose(&all)) else {
                return;
            };
            let from_bp = rng.range_inclusive(self.d.old_min, self.d.from_bp);
            self.seats.push(Seat {
                state: State {
                    name: None,
                    meaning: Vec::new(),
                    named_in: None,
                    people: None,
                    capital: None,
                    from_bp: decade(from_bp.min(self.free_bp[first.0])),
                    realm: None,
                    lands: Vec::new(),
                },
                old: true,
                today: BTreeSet::from([first]),
            });
        }
    }

    /// How easy it is to come to a land from those a state has; 0 if it is
    /// not next to any.
    fn way(&self, seat: &Seat, r: RegionId) -> u32 {
        let ways = self.world.borders.iter().filter(|b| match b.between {
            [a, b] => (a == r && seat.today.contains(&b)) || (b == r && seat.today.contains(&a)),
        });
        ways.map(|b| if b.hard { 1 } else { 3 }).max().unwrap_or(0)
    }

    /// The states take what land is left, one after the other.
    fn divide(&mut self, rng: &mut Stream) {
        loop {
            let mut open: Vec<(usize, RegionId, u32)> = Vec::new();
            for r in self.regions().filter(|r| !self.taken(*r)) {
                for (i, s) in self.seats.iter().enumerate() {
                    let own = s.state.people.as_ref() == Some(self.holders[r.0]);
                    let pull = if s.state.people.is_none() {
                        self.d.beyond_pull
                    } else if own {
                        1
                    } else {
                        2
                    };
                    // Large ones grow no faster than small ones.
                    let size = u32::try_from(s.today.len()).unwrap_or(1).max(1);
                    let weight = self.way(s, r) * pull * 12 / size;
                    if self.way(s, r) > 0 {
                        open.push((i, r, weight.max(1)));
                    }
                }
            }
            let Some(&(i, r, _)) = rng.choose_weighted(&open, |(.., w)| *w) else {
                return;
            };
            self.seats[i].today.insert(r);
        }
    }

    /// Since when each state has its lands, and who had those of the young
    /// ones before them.
    fn date(&mut self, rng: &mut Stream) {
        let mut earlier: Vec<Vec<Province>> = vec![Vec::new(); self.seats.len()];
        for i in 0..self.seats.len() {
            let s = &self.seats[i];
            // The older state that a young one was part of.
            let whole: Vec<(usize, u32)> = (self.seats.iter().enumerate())
                .filter(|(_, o)| o.old && !s.old && o.state.from_bp > s.state.from_bp + 2 * ROUND)
                .map(|(j, o)| {
                    (
                        j,
                        s.today.iter().map(|r| self.way(o, *r)).max().unwrap_or(0),
                    )
                })
                .collect();
            let before = rng.choose_weighted(&whole, |(_, w)| *w).map(|(j, _)| *j);
            // A state that has been a realm has some already.
            let from = s.state.from_bp.min(self.d.from_bp);
            let mut lands = s.state.lands.clone();
            for &r in &s.today {
                if lands.iter().any(|p| p.region == r) {
                    continue;
                }
                let free = self.free_bp[r.0];
                let own = s.state.people.as_ref() == Some(self.holders[r.0]);
                let later = rng.range_inclusive(from / 2, from);
                let date = if own || !s.old { from } else { decade(later) };
                let date = decade(date.min(free));
                lands.push(Province {
                    region: r,
                    from_bp: date,
                    to_bp: 0,
                });
                if let Some(j) = before {
                    let oldest = self.seats[j].state.from_bp.min(free);
                    if oldest > date + ROUND {
                        let taken = decade(rng.range_inclusive(date + ROUND, oldest));
                        if taken > date {
                            earlier[j].push(Province {
                                region: r,
                                from_bp: taken,
                                to_bp: date,
                            });
                        }
                    }
                }
            }
            self.seats[i].state.lands = lands;
        }
        for (s, more) in self.seats.iter_mut().zip(earlier) {
            s.state.lands.extend(more);
            s.state
                .lands
                .sort_by_key(|p| (Reverse(p.from_bp), p.region));
        }
    }
}

/// Divides the land of a world among the states of today, the oldest first.
/// A world whose history ends before their time has none.
pub(super) fn play(seed: Seed, data: &WorldData, world: &World) -> Vec<State> {
    let d = &data.states;
    let regions = || (0..world.regions.len()).map(RegionId);
    let holders: Vec<&Holder> = (regions())
        .filter_map(|r| world.holder(r, 0).map(|f| &f.who))
        .collect();
    if holders.len() != world.regions.len() {
        return Vec::new();
    }
    let free = |r: RegionId| {
        let capitals = world.realms.iter().filter(|x| x.capital == r);
        let provinces = world.realms.iter().flat_map(|x| &x.provinces);
        let provinces = provinces.filter(|p| p.region == r).map(|p| p.to_bp);
        let last = capitals.map(|x| x.to_bp).chain(provinces).min();
        last.unwrap_or(d.from_bp).min(d.from_bp)
    };
    let mut play = Play {
        data,
        d,
        world,
        holders,
        free_bp: regions().map(free).collect(),
        seats: Vec::new(),
    };
    let mut rng = Stream::new(seed, "world/states");
    play.realms();
    play.national(&mut rng);
    play.beyond(&mut rng);
    play.divide(&mut rng);
    play.date(&mut rng);
    let mut out: Vec<State> = play.seats.into_iter().map(|s| s.state).collect();
    out.sort_by_key(|s| (Reverse(s.from_bp), s.capital));
    out
}
