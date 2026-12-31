//! Which lands the peoples of the family held (docs/parts/world.md).
//!
//! A people starts from its home, takes lands next to its own, and may lose
//! them again. When its language splits, most daughters are spoken in lands
//! that it held already, and the others by those who moved away. This is
//! played before the states and the rest of the settlement, which follow it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::{MotiveData, WorldData};
use super::society::{self, Setting, suits};
use super::{Event, Migration, Motive, Parted, People, RegionId, Span, World, WorldEvent};
use crate::rng::{Seed, Stream};
use crate::tree::Shape;

/// A land in the hands of a people of the family for some time.
#[derive(Clone, Debug)]
pub(super) struct Stretch {
    pub language: String,
    pub region: RegionId,
    pub from_bp: u32,
    /// When it lost the land or its language ended; 0 if it holds it still.
    pub to_bp: u32,
    /// The land that it was taken from, if it was taken by a people that
    /// spread.
    pub taken_from: Option<RegionId>,
    /// Whether it lost the land before its language ended.
    pub lost: bool,
}

/// The lands of the family over time.
#[derive(Debug, Default)]
pub(super) struct Lands(pub Vec<Stretch>);

impl Lands {
    /// The lands a people held just after the events of a date.
    pub fn of(&self, language: &str, date_bp: u32) -> BTreeSet<RegionId> {
        let held = self.0.iter().filter(|s| {
            s.language == language
                && s.from_bp >= date_bp
                && (s.to_bp < date_bp || (s.to_bp == 0 && !s.lost))
        });
        held.map(|s| s.region).collect()
    }
}

struct Play<'a> {
    data: &'a WorldData,
    world: &'a mut World,
    all: &'a [Span<'a>],
    /// The people of each branch that has begun.
    placed: BTreeMap<usize, People>,
    /// The lands of the peoples of the time, their home first.
    held: BTreeMap<usize, Vec<RegionId>>,
    out: Vec<Stretch>,
}

impl Play<'_> {
    fn holder(&self, r: RegionId) -> Option<usize> {
        let mut all = self.held.iter();
        all.find(|(_, lands)| lands.contains(&r)).map(|(k, _)| *k)
    }

    fn take(&mut self, k: usize, region: RegionId, from_bp: u32, taken_from: Option<RegionId>) {
        self.held.entry(k).or_default().push(region);
        self.out.push(Stretch {
            language: self.all[k].shape.id.clone(),
            region,
            from_bp,
            to_bp: 0,
            taken_from,
            lost: false,
        });
    }

    /// Ends a people's hold on a land, or on all of them with its language.
    fn leave(&mut self, k: usize, region: Option<RegionId>, date_bp: u32) {
        let id = &self.all[k].shape.id;
        let open = |s: &&mut Stretch| {
            s.language == *id && s.to_bp == 0 && !s.lost && region.is_none_or(|r| r == s.region)
        };
        for s in self.out.iter_mut().filter(open) {
            s.to_bp = date_bp;
            s.lost = region.is_some();
        }
        match region {
            Some(r) => {
                if let Some(lands) = self.held.get_mut(&k) {
                    lands.retain(|x| *x != r);
                }
            }
            None => {
                self.held.remove(&k);
            }
        }
    }

    /// Whether no people of the family may take a land: somebody's home, or
    /// what a known people of another family keeps.
    fn is_barred(&self, r: RegionId) -> bool {
        self.held.values().any(|l| l.first() == Some(&r))
            || self.world.outsiders.iter().any(|p| p.home == r)
    }

    /// The lands that a people could spread to, each with the one it would
    /// come from and how likely it is to be the next.
    fn reach(&self, k: usize) -> Vec<(RegionId, RegionId, u32)> {
        let own = self.held.get(&k).map_or(&[][..], |l| l);
        let subsistence = self.placed[&k].society.subsistence;
        let mut out: Vec<(RegionId, RegionId, u32)> = Vec::new();
        for b in &self.world.borders {
            for [from, to] in [b.between, [b.between[1], b.between[0]]] {
                if !own.contains(&from) || own.contains(&to) || self.is_barred(to) {
                    continue;
                }
                let kin = if self.holder(to).is_some() {
                    self.data.expansion.from_kin_percent
                } else {
                    100
                };
                let suited = 1 + suits(self.data, self.world.regions[to.0].terrain, subsistence);
                let weight = suited * kin / if b.hard { 4 } else { 1 };
                match out.iter_mut().find(|x| x.1 == to) {
                    Some(x) if x.2 >= weight => {}
                    Some(x) => *x = (from, to, weight),
                    None => out.push((from, to, weight)),
                }
            }
        }
        out
    }

    fn spread(&mut self, k: usize, date_bp: u32, rng: &mut Stream) {
        let reach = self.reach(k);
        let Some(&(from, to, _)) = rng.choose_weighted(&reach, |x| x.2) else {
            return;
        };
        if let Some(kin) = self.holder(to) {
            self.leave(kin, Some(to), date_bp);
        }
        self.take(k, to, date_bp, Some(from));
    }

    /// One step in which peoples may gain and lose lands: none do any more
    /// once all land is under states.
    fn step(&mut self, seed: Seed, date_bp: u32) {
        if date_bp <= self.data.states.from_bp {
            return;
        }
        let x = &self.data.expansion;
        let peoples: Vec<usize> = self.held.keys().copied().collect();
        for k in peoples {
            let shape = self.all[k].shape;
            // Nothing happens so shortly before a language ends or splits.
            if shape.date_bp + x.step_years > date_bp {
                continue;
            }
            let mut rng =
                Stream::derive(seed, "world/expansion", &format!("{}/{date_bp}", shape.id));
            let polity = self.placed[&k].society.polity;
            let count = self.held[&k].len();
            let grows = x.chance.get(&polity).is_some_and(|p| rng.chance(*p));
            let loses = rng.chance(x.loses);
            if grows && count < x.most.get(&polity).copied().unwrap_or(1) {
                self.spread(k, date_bp, &mut rng);
            } else if loses && count > 1 {
                let lost = self.held[&k][1 + rng.index(count - 1)];
                self.leave(k, Some(lost), date_bp);
            }
        }
    }

    /// Parts a people whose language splits.
    fn split(&mut self, at: usize, rng: &mut Stream) {
        let (data, shape) = (self.data, self.all[at].shape);
        let date_bp = shape.date_bp;
        let (Some(before), Some(lands)) =
            (self.placed.get(&at).cloned(), self.held.get(&at).cloned())
        else {
            return;
        };
        self.leave(at, None, date_bp);
        let daughters: Vec<usize> = (0..self.all.len())
            .filter(|&k| self.all[k].parent == Some(at))
            .collect();
        let trades = before.society.trades(data);
        let fits = |m: &MotiveData| {
            let lives =
                m.subsistence.is_empty() || m.subsistence.contains(&before.society.subsistence);
            lives && (trades || !m.traders)
        };
        let motive = rng
            .choose_weighted(&data.motives, |m| if fits(m) { m.weight } else { 0 })
            .map_or(Motive::Crowding, |m| m.motive);
        let stayed = daughters[rng.index(daughters.len())];
        let ways = self.world.ways(data, before.home);
        let mut left: Vec<RegionId> = lands.iter().copied().skip(1).collect();
        let (mut migrations, mut parted, mut homes) = (Vec::new(), Vec::new(), Vec::new());
        for &k in &daughters {
            let language = self.all[k].shape.id.clone();
            let mut home = before.home;
            if k != stayed {
                if !left.is_empty() && rng.chance(data.expansion.stays) {
                    home = left.remove(rng.index(left.len()));
                    parted.push(Parted {
                        language: language.clone(),
                        home,
                    });
                } else if let Some(path) = self.way_out(&lands, &homes, &ways, &before, rng) {
                    home = path[path.len() - 1];
                    migrations.push(Migration {
                        language: language.clone(),
                        path,
                    });
                }
            }
            homes.push(home);
            let terrain = self.world.regions[home.0].terrain;
            let setting = Setting {
                terrain,
                date_bp,
                before: Some(before.society),
                stays: lands.contains(&home),
            };
            let people = People {
                language,
                home,
                society: society::draw(data, setting, rng),
            };
            self.placed.insert(k, people);
        }
        for (&k, &home) in daughters.iter().zip(&homes) {
            if let Some(kin) = self.holder(home) {
                self.leave(kin, Some(home), date_bp);
            }
            self.take(k, home, date_bp, None);
        }
        // The other lands go to the nearest of those who did not move away.
        let near: Vec<(usize, RegionId)> = (daughters.iter().copied().zip(homes))
            .filter(|(_, h)| lands.contains(h))
            .collect();
        for r in left {
            let ways = self.world.ways(data, r);
            let heir = near
                .iter()
                .min_by_key(|(k, h)| (ways.get(h).map(|w| w.0), *k));
            if let Some(&(k, _)) = heir {
                self.take(k, r, date_bp, None);
            }
        }
        if migrations.is_empty() && !parted.is_empty() {
            self.tell(
                date_bp,
                shape,
                Motive::Distance,
                (stayed, migrations, parted),
            );
        } else {
            self.tell(date_bp, shape, motive, (stayed, migrations, parted));
        }
    }

    fn tell(
        &mut self,
        date_bp: u32,
        shape: &Shape,
        motive: Motive,
        (stayed, migrations, parted): (usize, Vec<Migration>, Vec<Parted>),
    ) {
        self.world.events.push(WorldEvent {
            date_bp,
            event: Event::Split {
                language: shape.id.clone(),
                motive,
                stayed: self.all[stayed].shape.id.clone(),
                migrations,
                parted,
            },
        });
    }

    /// The way that some of a people take to a new home, near and suitable
    /// lands being the likelier.
    fn way_out(
        &self,
        lands: &[RegionId],
        homes: &[RegionId],
        ways: &BTreeMap<RegionId, (u32, RegionId)>,
        before: &People,
        rng: &mut Stream,
    ) -> Option<Vec<RegionId>> {
        let free: Vec<(RegionId, u32)> = (ways.iter())
            .filter(|(r, _)| !lands.contains(r) && !homes.contains(r) && !self.is_barred(**r))
            .map(|(r, (cost, _))| (*r, *cost))
            .collect();
        let weight = |&(r, cost): &(RegionId, u32)| {
            let near = 3600 / (cost * cost).max(1);
            let suited = 1 + suits(
                self.data,
                self.world.regions[r.0].terrain,
                before.society.subsistence,
            );
            let kin = if self.holder(r).is_some() { 1 } else { 5 };
            near * suited * kin
        };
        let &(home, _) = rng.choose_weighted(&free, weight)?;
        let mut path = vec![home];
        let mut here = home;
        while let Some(&(_, via)) = ways.get(&here).filter(|(_, via)| *via != here) {
            path.push(via);
            here = via;
        }
        path.reverse();
        Some(path)
    }
}

/// Gives every people of the family its home and its other lands over time,
/// and tells of the splits. The first people is placed already.
pub(super) fn play(
    seed: Seed,
    data: &WorldData,
    world: &mut World,
    all: &[Span<'_>],
    first: People,
) -> Lands {
    let start_bp = all[0].shape.date_bp;
    let mut play = Play {
        data,
        world,
        all,
        placed: BTreeMap::from([(0, first.clone())]),
        held: BTreeMap::new(),
        out: Vec::new(),
    };
    play.take(0, first.home, start_bp, None);
    let mut rng = Stream::new(seed, "world/expansion/first");
    for _ in 1..rng.range_inclusive(data.expansion.first_min, data.expansion.first_max) {
        let reach = play.reach(0);
        if let Some(&(_, to, _)) = rng.choose_weighted(&reach, |x| x.2) {
            play.take(0, to, start_bp, None);
        }
    }
    // The dates at which languages end, the earliest first. Of those of one
    // date, the ones that leave no daughters come first.
    let mut ends: Vec<usize> = (0..all.len())
        .filter(|&k| all[k].shape.date_bp > 0)
        .collect();
    ends.sort_by_key(|&k| {
        let s = all[k].shape;
        (Reverse(s.date_bp), !s.children.is_empty(), k)
    });
    let step = data.expansion.step_years;
    let mut date = start_bp.saturating_sub(1) / step * step;
    for at in ends {
        let shape = all[at].shape;
        while date > shape.date_bp {
            play.step(seed, date);
            date -= step;
        }
        if shape.children.is_empty() {
            play.leave(at, None, shape.date_bp);
        } else {
            let mut rng = Stream::new(seed, &format!("world/split/{}", shape.id));
            play.split(at, &mut rng);
        }
    }
    while date > 0 {
        play.step(seed, date);
        date = date.saturating_sub(step);
    }
    let (placed, out) = (play.placed, play.out);
    world.peoples = placed.into_values().collect();
    Lands(out)
}
