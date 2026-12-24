//! Who held which land, and how it changed hands (DESIGN.md "All land is
//! settled, as built").
//!
//! Every region has a people from the first date to the present. Most are
//! not of the family, and of most nothing is known but how they lived. A
//! people of the family that moves takes land that was somebody's. Peoples
//! on the move give way, and may push others before them; settled peoples
//! fight for their fields. Now and then peoples outside the family set each
//! other moving too, and fall on the family's lands.
//!
//! This is played over the finished tree and its migrations and changes
//! neither: the languages do not depend on it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::{FallData, WorldData};
use super::{
    Event, Fate, Folk, Holder, Holding, Mobility, Motive, People, RegionId, Span, World,
    WorldEvent, draw_livelihood, draw_society,
};
use crate::rng::{Seed, Stream};

/// The dates of peoples outside the family are known roughly.
const ROUND: u32 = 10;

/// Something that is to happen at a date. At one date they come in this
/// order: a language that dies when others arrive may die of them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Moment {
    /// A new era, which changes how peoples live.
    Era,
    /// A stir among the peoples outside the family, by number.
    Stir(u32),
    /// The split at this place in the list of splits.
    Split(usize),
    /// The end of a language that left no daughters.
    End(String),
}

/// The land as it is at one date, and how it came to be so.
struct Board<'a> {
    data: &'a WorldData,
    world: &'a World,
    held: Vec<Folk>,
    holdings: Vec<Holding>,
    events: Vec<WorldEvent>,
    /// The regions that a people of another family never loses, so that the
    /// family can meet it at any date.
    cores: BTreeSet<RegionId>,
    /// How many unnamed peoples there have been.
    unknown: u32,
}

impl Board<'_> {
    fn stranger(&mut self) -> Holder {
        self.unknown += 1;
        Holder::Unknown {
            people: self.unknown,
        }
    }

    fn place(&mut self, date_bp: u32, region: RegionId, folk: Folk) {
        self.held[region.0] = folk.clone();
        self.holdings.push(Holding {
            region,
            from_bp: date_bp,
            folk,
        });
    }

    fn tell(&mut self, date_bp: u32, event: Event) {
        self.events.push(WorldEvent { date_bp, event });
    }

    fn holder(&self, region: RegionId) -> &Holder {
        &self.held[region.0].who
    }

    fn is_familys(&self, region: RegionId) -> bool {
        matches!(self.holder(region), Holder::Speakers { .. })
    }

    /// Whether a people from outside the family could take a region.
    fn is_open(&self, region: RegionId) -> bool {
        !self.is_familys(region) && !self.cores.contains(&region)
    }

    /// Where a people that is always ready to move goes when it is pushed.
    fn give_way(
        &self,
        region: RegionId,
        folk: &Folk,
        touched: &BTreeSet<RegionId>,
        rng: &mut Stream,
    ) -> Fate {
        let around = self.world.neighbours(region);
        let kin = |r: &&RegionId| !touched.contains(r) && self.holder(**r).is_kin(&folk.who);
        if let Some(&to) = around.iter().find(kin) {
            return Fate::Withdrew { to };
        }
        let mut ways: Vec<(Option<RegionId>, u32)> = Vec::new();
        if touched.len() <= self.data.settlement.chain {
            let open = around.iter().filter(|r| !touched.contains(r));
            for &r in open.filter(|r| self.is_open(**r)) {
                let settled = self.held[r.0].mobility == Mobility::Settled;
                // Those who are on the move themselves are the easier to push.
                ways.push((Some(r), if settled { 1 } else { 3 }));
            }
        }
        if self.world.beyond(region).is_some() {
            ways.push((None, 1));
        }
        match rng.choose_weighted(&ways, |(_, w)| *w) {
            None => Fate::Scattered,
            Some((None, _)) => Fate::Left,
            Some(&(Some(to), _)) => {
                let settled = self.held[to.0].mobility == Mobility::Settled;
                if settled && rng.chance(self.data.settlement.holds) {
                    Fate::Broken { at: to }
                } else {
                    Fate::MovedOn { to }
                }
            }
        }
    }

    /// What becomes of a people that stands and fights.
    fn fall(
        &self,
        odds: &FallData,
        region: RegionId,
        touched: &BTreeSet<RegionId>,
        rng: &mut Stream,
    ) -> Fate {
        let mut refuge = self.world.neighbours(region);
        refuge.retain(|r| !touched.contains(r));
        let refuge = rng.choose(&refuge).copied();
        let fled = refuge.map_or(0, |_| odds.fled);
        let weights = [odds.absorbed, odds.subjected, odds.destroyed, fled];
        match (rng.weighted_index(&weights), refuge) {
            (Some(0), _) => Fate::Absorbed,
            (Some(2), _) => Fate::Destroyed,
            (Some(3), Some(to)) => Fate::Fled { to },
            _ => Fate::Subjected,
        }
    }

    /// A people comes into a region, and whoever was there gives way or
    /// falls; those who give way may come into the next.
    fn arrive(
        &mut self,
        date_bp: u32,
        mut region: RegionId,
        mut by: Folk,
        mut came_from: Option<RegionId>,
        rng: &mut Stream,
    ) {
        let mut touched: BTreeSet<RegionId> = came_from.into_iter().chain([region]).collect();
        loop {
            let loser = self.held[region.0].clone();
            let odds = &self.data.settlement;
            let fate = match (&loser.who, loser.mobility) {
                (Holder::Speakers { .. }, _) => self.fall(&odds.family, region, &touched, rng),
                (_, Mobility::Settled) => self.fall(&odds.settled, region, &touched, rng),
                _ => self.give_way(region, &loser, &touched, rng),
            };
            let taking = Event::Taking {
                region,
                by: by.clone(),
                came_from,
                from: loser.clone(),
                fate,
            };
            self.tell(date_bp, taking);
            self.place(date_bp, region, by);
            let Fate::MovedOn { to } = fate else { break };
            (by, came_from, region) = (loser, Some(region), to);
            touched.insert(to);
        }
    }

    /// A people of the family parts: those who stayed keep its land, and
    /// those who left take theirs.
    fn split(&mut self, seed: Seed, date_bp: u32, event: &Event, peoples: &[People]) {
        let Event::Split {
            language,
            motive,
            stayed,
            migrations,
        } = event
        else {
            return;
        };
        let folk = |id: &str| peoples.iter().find(|p| p.language == id).map(Folk::of);
        let old = Holder::Speakers {
            language: language.clone(),
        };
        let lands: Vec<RegionId> = self.lands(&old);
        if *motive == Motive::War {
            let mut rng = Stream::derive(seed, "world/settlement/war", language);
            let foes = (lands.iter())
                .flat_map(|&on| self.world.neighbours(on).into_iter().map(move |r| (r, on)));
            let foes: Vec<(RegionId, RegionId)> =
                foes.filter(|(r, _)| !self.is_familys(*r)).collect();
            if let Some(&(from, region)) = rng.choose(&foes) {
                self.raid(date_bp, from, region);
            }
        }
        self.tell(date_bp, event.clone());
        if let Some(heirs) = folk(stayed) {
            for r in lands {
                self.place(date_bp, r, heirs.clone());
            }
        }
        for m in migrations {
            let mut rng = Stream::derive(seed, "world/settlement/arrival", &m.language);
            if let (Some(by), [.., from, to]) = (folk(&m.language), m.path.as_slice()) {
                self.arrive(date_bp, *to, by, Some(*from), &mut rng);
            }
        }
    }

    fn lands(&self, who: &Holder) -> Vec<RegionId> {
        let all = (0..self.held.len()).map(RegionId);
        all.filter(|r| self.holder(*r) == who).collect()
    }

    /// An attack that takes no land.
    fn raid(&mut self, date_bp: u32, from: RegionId, region: RegionId) {
        let raid = Event::Raid {
            by: self.held[from.0].clone(),
            from,
            region,
            on: self.held[region.0].clone(),
        };
        self.tell(date_bp, raid);
    }

    /// Peoples outside the family stir: one comes from beyond the map, or one
    /// falls on its neighbour.
    fn stir(&mut self, date_bp: u32, rng: &mut Stream) {
        let all = (0..self.held.len()).map(RegionId);
        if rng.chance(self.data.settlement.beyond) {
            let mut rim: Vec<RegionId> = all.collect();
            rim.retain(|r| self.is_open(*r) && self.world.beyond(*r).is_some());
            let Some(&region) = rng.choose(&rim) else {
                return;
            };
            let by = self.newcomers(date_bp, rng);
            self.arrive(date_bp, region, by, None, rng);
            return;
        }
        let pairs = all.flat_map(|a| self.world.neighbours(a).into_iter().map(move |b| (a, b)));
        let pairs: Vec<(RegionId, RegionId)> = pairs
            .filter(|(a, b)| {
                !self.is_familys(*a)
                    && !self.cores.contains(b)
                    && !self.holder(*a).is_kin(self.holder(*b))
            })
            .collect();
        let strength = |(a, _): &(RegionId, RegionId)| 1 + self.held[a.0].society as u32;
        let Some(&(a, b)) = rng.choose_weighted(&pairs, strength) else {
            return;
        };
        if self.is_familys(b) {
            self.raid(date_bp, a, b);
        } else {
            let by = self.held[a.0].clone();
            self.arrive(date_bp, b, by, Some(a), rng);
        }
    }

    /// A people from beyond the map.
    fn newcomers(&mut self, date_bp: u32, rng: &mut Stream) -> Folk {
        let odds: Vec<_> = self.data.settlement.newcomers.iter().collect();
        let livelihood = rng.choose_weighted(&odds, |(_, w)| **w).map(|(l, _)| **l);
        let livelihood = livelihood.unwrap_or(super::Livelihood::Herder);
        Folk {
            who: self.stranger(),
            livelihood,
            society: draw_society(self.data, date_bp, livelihood, rng),
            mobility: self.data.peoples.mobility_of(livelihood),
        }
    }

    /// The land of a language that nobody speaks any more goes to a
    /// neighbour. `later` has the lands that peoples of the family are yet to
    /// come to, which none of its other peoples takes before.
    fn end(&mut self, date_bp: u32, language: &str, later: &BTreeSet<RegionId>, rng: &mut Stream) {
        let gone = Holder::Speakers {
            language: language.to_owned(),
        };
        for region in self.lands(&gone) {
            let mut heirs = self.world.neighbours(region);
            heirs.retain(|r| {
                *self.holder(*r) != gone && !(self.is_familys(*r) && later.contains(&region))
            });
            let strength = |r: &RegionId| 1 + self.held[r.0].society as u32;
            match rng.choose_weighted(&heirs, strength).copied() {
                Some(from) => {
                    let by = self.held[from.0].clone();
                    self.arrive(date_bp, region, by, Some(from), rng);
                }
                None => {
                    let by = self.newcomers(date_bp, rng);
                    self.arrive(date_bp, region, by, None, rng);
                }
            }
        }
    }

    /// Peoples outside the family live otherwise in a new era. Those whom the
    /// family knows best stay as they are described.
    fn new_era(&mut self, date_bp: u32, rng: &mut Stream) {
        let mut changed: BTreeMap<Holder, Folk> = BTreeMap::new();
        for r in (0..self.held.len()).map(RegionId) {
            let old = self.held[r.0].clone();
            let core = (self.cores.iter()).any(|c| *self.holder(*c) == old.who);
            if core || self.is_familys(r) {
                continue;
            }
            let new = changed.entry(old.who.clone()).or_insert_with(|| {
                let livelihood = if rng.chance(self.data.peoples.keep_livelihood) {
                    old.livelihood
                } else {
                    let land = self.world.regions[r.0].terrain;
                    draw_livelihood(self.data, land, Some(old.livelihood), rng)
                };
                Folk {
                    who: old.who.clone(),
                    livelihood,
                    society: draw_society(self.data, date_bp, livelihood, rng),
                    mobility: self.data.peoples.mobility_of(livelihood),
                }
            });
            if *new != old {
                let new = new.clone();
                self.place(date_bp, r, new);
            }
        }
    }
}

/// Settles every region at the first date: the family's first people in its
/// homeland, the other families around their own, and unknown peoples in the
/// rest.
fn first_peoples<'a>(
    seed: Seed,
    data: &'a WorldData,
    world: &'a World,
    start_bp: u32,
) -> Board<'a> {
    let mut rng = Stream::new(seed, "world/settlement/start");
    let mut first: BTreeMap<RegionId, Folk> = BTreeMap::new();
    if let Some(p) = world.peoples.first() {
        first.insert(p.home, Folk::of(p));
    }
    let core = |p: &People| {
        let who = Holder::Outside {
            family: p.language.clone(),
            people: 1,
        };
        (p.home, Folk { who, ..Folk::of(p) })
    };
    first.extend(world.outsiders.iter().map(core));
    let cores = world.outsiders.iter().map(|p| p.home).collect();
    let folk = |who: Holder, r: RegionId, rng: &mut Stream| {
        let livelihood = draw_livelihood(data, world.regions[r.0].terrain, None, rng);
        Folk {
            who,
            livelihood,
            society: draw_society(data, start_bp, livelihood, rng),
            mobility: data.peoples.mobility_of(livelihood),
        }
    };
    for p in &world.outsiders {
        let n = rng.range_inclusive(data.outsiders.lands_min, data.outsiders.lands_max);
        let mut own = vec![p.home];
        for people in 2..=n {
            let around = own.iter().flat_map(|r| world.neighbours(*r));
            let free: BTreeSet<RegionId> = around.filter(|r| !first.contains_key(r)).collect();
            let free: Vec<RegionId> = free.into_iter().collect();
            let Some(&r) = rng.choose(&free) else { break };
            let who = Holder::Outside {
                family: p.language.clone(),
                people,
            };
            first.insert(r, folk(who, r, &mut rng));
            own.push(r);
        }
    }
    let mut unknown = 0;
    for r in (0..world.regions.len()).map(RegionId) {
        first.entry(r).or_insert_with(|| {
            unknown += 1;
            folk(Holder::Unknown { people: unknown }, r, &mut rng)
        });
    }
    let holding = |(region, folk): (&RegionId, &Folk)| Holding {
        region: *region,
        from_bp: start_bp,
        folk: folk.clone(),
    };
    Board {
        data,
        world,
        holdings: first.iter().map(holding).collect(),
        held: first.into_values().collect(),
        events: Vec::new(),
        cores,
        unknown,
    }
}

/// Plays who held which land from the first date to the present. Returns the
/// holdings, and the events of the world with what the splits led to.
pub(super) fn play(
    seed: Seed,
    data: &WorldData,
    world: &World,
    all: &[Span<'_>],
) -> (Vec<Holding>, Vec<WorldEvent>) {
    let Some(start_bp) = all.first().map(|s| s.shape.date_bp) else {
        return (Vec::new(), Vec::new());
    };
    let mut board = first_peoples(seed, data, world, start_bp);

    let mut moments: Vec<(Reverse<u32>, Moment)> = Vec::new();
    let eras = data.eras.iter().map(|e| e.from_bp);
    moments.extend(
        eras.filter(|d| *d < start_bp)
            .map(|d| (Reverse(d), Moment::Era)),
    );
    let every = data.settlement.every_years;
    for k in 1..start_bp.div_ceil(every) {
        let mut rng = Stream::derive(seed, "world/settlement/stir", &k.to_string());
        if rng.chance(data.settlement.stir) {
            let date = start_bp - k * every + rng.range_inclusive(0, every / 2);
            moments.push((Reverse(date / ROUND * ROUND), Moment::Stir(k)));
        }
    }
    let splits = world.events.iter().enumerate();
    moments.extend(splits.map(|(i, e)| (Reverse(e.date_bp), Moment::Split(i))));
    let ends = all.iter().map(|s| s.shape);
    let ends = ends.filter(|s| s.children.is_empty() && s.date_bp > 0);
    moments.extend(ends.map(|s| (Reverse(s.date_bp), Moment::End(s.id.clone()))));
    moments.sort();

    for (Reverse(date), moment) in moments {
        match moment {
            Moment::Era => {
                let mut rng = Stream::derive(seed, "world/settlement/era", &date.to_string());
                board.new_era(date, &mut rng);
            }
            Moment::Stir(k) => {
                let mut rng = Stream::derive(seed, "world/settlement/stir/what", &k.to_string());
                board.stir(date, &mut rng);
            }
            Moment::Split(i) => board.split(seed, date, &world.events[i].event, &world.peoples),
            Moment::End(id) => {
                let homes = all.iter().zip(&world.peoples);
                let later = homes.filter(|(s, _)| s.start_bp.is_some_and(|b| b < date));
                let later = later.map(|(_, p)| p.home).collect();
                let mut rng = Stream::derive(seed, "world/settlement/end", &id);
                board.end(date, &id, &later, &mut rng);
            }
        }
    }
    (board.holdings, board.events)
}
