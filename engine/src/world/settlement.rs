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
//! What a realm rules nobody takes from it but peoples of the family that
//! come to live there; and its subjects may take over its rulers' language.
//!
//! This is played over the finished tree, the lands of the family and the
//! realms, and changes none of them. Whom a people can borrow from depends on
//! it, since that is decided by who held which land.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::{FallData, WorldData};
use super::expansion::Lands;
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
    /// A people takes over the language of its rulers: the place of the realm
    /// and that of the province in their lists.
    Assimilation(usize, usize),
    /// A people of the family takes one more land, or loses one: the place of
    /// it in the list of its lands.
    Gain(usize),
    Loss(usize),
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
    /// The people of the family whose language is ending just now.
    ending: Option<Holder>,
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
    fn is_open(&self, region: RegionId, date_bp: u32) -> bool {
        self.is_open_to_change(region) && self.world.realm_over(region, date_bp).is_none()
    }

    /// Whether the people of a region may give up its language.
    fn is_open_to_change(&self, region: RegionId) -> bool {
        !self.is_familys(region) && !self.cores.contains(&region)
    }

    /// Where a people that is always ready to move goes when it is pushed.
    fn give_way(
        &self,
        region: RegionId,
        (folk, date_bp): (&Folk, u32),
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
            for &r in open.filter(|r| self.is_open(**r, date_bp)) {
                let settled = self.held[r.0].mobility == Mobility::Settled;
                // Those who are on the move themselves are the easier to push.
                ways.push((Some(r), if settled { 1 } else { 3 }));
            }
        }
        if self.world.reaches_beyond(region) {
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
                (who, _) if self.ending.as_ref() == Some(who) => {
                    self.fall(&odds.family, region, &touched, rng)
                }
                (Holder::Speakers { .. }, _) | (_, Mobility::Settled) => {
                    self.fall(&odds.settled, region, &touched, rng)
                }
                _ => self.give_way(region, (&loser, date_bp), &touched, rng),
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

    /// A people of the family parts: those who stayed divide its lands, and
    /// those who left take theirs.
    fn split(&mut self, seed: Seed, date_bp: u32, event: &Event, lands: &Lands) {
        let Event::Split {
            language,
            motive,
            stayed,
            migrations,
            parted,
        } = event
        else {
            return;
        };
        let world = self.world;
        let folk = |id: &str| {
            world
                .peoples
                .iter()
                .find(|p| p.language == id)
                .map(Folk::of)
        };
        let old = Holder::Speakers {
            language: language.clone(),
        };
        let held: Vec<RegionId> = self.lands(&old);
        if *motive == Motive::War {
            let mut rng = Stream::derive(seed, "world/settlement/war", language);
            let foes = (held.iter())
                .flat_map(|&on| self.world.neighbours(on).into_iter().map(move |r| (r, on)));
            let foes: Vec<(RegionId, RegionId)> =
                foes.filter(|(r, _)| !self.is_familys(*r)).collect();
            if let Some(&(from, region)) = rng.choose(&foes) {
                self.raid(date_bp, from, region);
            }
        }
        self.tell(date_bp, event.clone());
        let heirs: Vec<(&str, BTreeSet<RegionId>)> = [stayed]
            .into_iter()
            .chain(parted.iter().map(|p| &p.language))
            .map(|id| (id.as_str(), lands.of(id, date_bp)))
            .collect();
        for r in held {
            // Land that came to them by another way goes to the nearest.
            let ways = world.ways(self.data, r);
            let far = |own: &BTreeSet<RegionId>| {
                let ways = own.iter().filter_map(|h| ways.get(h));
                ways.map(|w| w.0).min().unwrap_or(u32::MAX)
            };
            let heir = heirs.iter().min_by_key(|(_, own)| far(own));
            if let Some(folk) = heir.and_then(|(id, _)| folk(id)) {
                self.place(date_bp, r, folk);
            }
        }
        for m in migrations {
            let mut rng = Stream::derive(seed, "world/settlement/arrival", &m.language);
            if let (Some(by), [.., from, to]) = (folk(&m.language), m.path.as_slice()) {
                self.arrive(date_bp, *to, by, Some(*from), &mut rng);
            }
        }
    }

    /// A people of the family takes the land next to one of its own, unless it
    /// came to it by another way before.
    fn gain(
        &mut self,
        date_bp: u32,
        language: &str,
        (from, to): (RegionId, RegionId),
        rng: &mut Stream,
    ) {
        let people = self.world.peoples.iter().find(|p| p.language == language);
        let Some(by) = people.map(Folk::of) else {
            return;
        };
        if *self.holder(to) != by.who {
            self.arrive(date_bp, to, by, Some(from), rng);
        }
    }

    /// A people of the family loses a land that is not its home to a
    /// neighbour or to newcomers. One that a state rules is safe.
    fn loss(&mut self, date_bp: u32, language: &str, region: RegionId, rng: &mut Stream) {
        if !self.holder(region).speaks(language) || self.world.realm_over(region, date_bp).is_some()
        {
            return;
        }
        let mut foes = self.world.neighbours(region);
        foes.retain(|r| !self.is_familys(*r));
        let strength = |r: &RegionId| 1 + self.held[r.0].society as u32;
        if let Some(&from) = rng.choose_weighted(&foes, strength) {
            let by = self.held[from.0].clone();
            self.arrive(date_bp, region, by, Some(from), rng);
        } else if self.world.reaches_beyond(region) {
            let by = self.newcomers(date_bp, rng);
            self.arrive(date_bp, region, by, None, rng);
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
            rim.retain(|r| self.is_open(*r, date_bp) && self.world.reaches_beyond(*r));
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
                    && (self.is_familys(*b) || self.is_open(*b, date_bp))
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
        self.ending = Some(gone.clone());
        for region in self.lands(&gone) {
            // Whoever ruled them last may be why they gave it up. The rule
            // may end with the language, so what counts is just before.
            let realm = self.world.realm_over(region, date_bp + 1);
            if let Some(ruler) = realm.map(|r| r.capital)
                && *self.holder(ruler) != gone
                && self.assimilate(date_bp, region, ruler, later)
            {
                continue;
            }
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
        self.ending = None;
    }

    /// The people of a province takes over the language of the realm's
    /// capital, and counts as one with its rulers from then on. Says whether
    /// it could.
    fn assimilate(
        &mut self,
        date_bp: u32,
        region: RegionId,
        capital: RegionId,
        later: &BTreeSet<RegionId>,
    ) -> bool {
        if self.is_familys(capital) && later.contains(&region) {
            return false;
        }
        let (by, from) = (self.held[capital.0].clone(), self.held[region.0].clone());
        if by.who.is_kin(&from.who) {
            return false;
        }
        let taking = Event::Taking {
            region,
            by: by.clone(),
            came_from: Some(capital),
            from,
            fate: Fate::Assimilated,
        };
        self.tell(date_bp, taking);
        self.place(date_bp, region, by);
        true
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
    lands: &Lands,
    start_bp: u32,
) -> Board<'a> {
    let mut rng = Stream::new(seed, "world/settlement/start");
    let mut first: BTreeMap<RegionId, Folk> = BTreeMap::new();
    if let Some(p) = world.peoples.first() {
        // The language may split at the first date, which ends these at once.
        let own = |s: &&super::expansion::Stretch| s.language == p.language;
        let own = lands.0.iter().filter(own).filter(|s| s.from_bp == start_bp);
        first.extend(own.map(|s| (s.region, Folk::of(p))));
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
        ending: None,
    }
}

/// Plays who held which land from the first date to the present. Returns the
/// holdings, and the events of the world with what the splits led to.
pub(super) fn play(
    seed: Seed,
    data: &WorldData,
    world: &World,
    all: &[Span<'_>],
    lands: &Lands,
) -> (Vec<Holding>, Vec<WorldEvent>) {
    let Some(start_bp) = all.first().map(|s| s.shape.date_bp) else {
        return (Vec::new(), Vec::new());
    };
    let mut board = first_peoples(seed, data, world, lands, start_bp);

    let mut moments: Vec<(Reverse<u32>, Moment)> = Vec::new();
    let eras = data.eras.iter().map(|e| e.from_bp);
    moments.extend(
        eras.filter(|d| *d < start_bp)
            .map(|d| (Reverse(d), Moment::Era)),
    );
    let every = data.settlement.every_years;
    for k in 1..start_bp.div_ceil(every) {
        let mut rng = Stream::derive(seed, "world/settlement/stir", &k.to_string());
        let stirs = rng.chance(data.settlement.stir);
        let date = start_bp - k * every + rng.range_inclusive(0, every / 2);
        // Later on, states see to it that everybody stays.
        if stirs && date > data.states.from_bp {
            moments.push((Reverse(date / ROUND * ROUND), Moment::Stir(k)));
        }
    }
    let splits = world.events.iter().enumerate();
    moments.extend(splits.map(|(i, e)| (Reverse(e.date_bp), Moment::Split(i))));
    let ends = all.iter().map(|s| s.shape);
    let ends = ends.filter(|s| s.children.is_empty() && s.date_bp > 0);
    moments.extend(ends.map(|s| (Reverse(s.date_bp), Moment::End(s.id.clone()))));
    for (i, realm) in world.realms.iter().enumerate() {
        for (k, p) in realm.provinces.iter().enumerate() {
            let place = format!("{}/{k}", realm.ruler);
            let mut rng = Stream::derive(seed, "world/settlement/assimilation", &place);
            let years = p.from_bp - p.to_bp;
            if years >= data.realms.assimilation_years && rng.chance(data.realms.assimilates) {
                let date = (p.from_bp - years * 2 / 3).div_ceil(ROUND) * ROUND;
                moments.push((Reverse(date), Moment::Assimilation(i, k)));
            }
        }
    }
    for (i, s) in lands.0.iter().enumerate() {
        if s.taken_from.is_some() {
            moments.push((Reverse(s.from_bp), Moment::Gain(i)));
        }
        // Lost to relatives, it is told as their gain.
        let taken = |x: &super::expansion::Stretch| x.region == s.region && x.from_bp == s.to_bp;
        let early = s.to_bp > data.states.from_bp;
        if s.lost && early && !lands.0.iter().any(taken) {
            moments.push((Reverse(s.to_bp), Moment::Loss(i)));
        }
    }
    moments.sort();

    let homes_after = |date: u32| -> BTreeSet<RegionId> {
        let homes = all.iter().zip(&world.peoples);
        let later = homes.filter(|(s, _)| s.start_bp.is_some_and(|b| b < date));
        later.map(|(_, p)| p.home).collect()
    };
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
            Moment::Split(i) => board.split(seed, date, &world.events[i].event, lands),
            Moment::End(id) => {
                let later = homes_after(date);
                let mut rng = Stream::derive(seed, "world/settlement/end", &id);
                board.end(date, &id, &later, &mut rng);
            }
            Moment::Gain(i) => {
                let s = &lands.0[i];
                let place = format!("{}/{date}", s.language);
                let mut rng = Stream::derive(seed, "world/settlement/gain", &place);
                if let Some(from) = s.taken_from {
                    board.gain(date, &s.language, (from, s.region), &mut rng);
                }
            }
            Moment::Loss(i) => {
                let s = &lands.0[i];
                let place = format!("{}/{date}", s.language);
                let mut rng = Stream::derive(seed, "world/settlement/loss", &place);
                board.loss(date, &s.language, s.region, &mut rng);
            }
            Moment::Assimilation(i, k) => {
                let realm = &world.realms[i];
                let region = realm.provinces[k].region;
                // A people of the family keeps its language while its branch
                // lasts, and the other known families keep one land.
                if board.is_open_to_change(region) {
                    board.assimilate(date, region, realm.capital, &homes_after(date));
                }
            }
        }
    }
    (board.holdings, board.events)
}
