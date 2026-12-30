//! How a people lives: what it eats, where it dwells, how it is ruled, how it
//! reckons descent, and what some of it does besides. The traits are chosen
//! after those of Murdock's *Ethnographic Atlas* (1967). Before the industrial
//! age nearly everybody grew food or herded, so that trade and crafts are
//! never what a people lives by, only a pursuit of a few.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Terrain;
use super::catalogue::{EraData, PursuitData, WorldData};
use crate::rng::Stream;

/// What feeds most of a people.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Subsistence {
    /// Hunting, gathering and fishing.
    Foraging,
    Herding,
    /// Fields that are cleared by fire and left again after a few harvests.
    ShiftingFields,
    /// Permanent fields that depend on the rain, with some animals.
    MixedFarming,
    /// Fields that are watered or manured to bear every year.
    IntensiveFarming,
}

impl Subsistence {
    pub const ALL: [Self; 5] = [
        Self::Foraging,
        Self::Herding,
        Self::ShiftingFields,
        Self::MixedFarming,
        Self::IntensiveFarming,
    ];

    #[must_use]
    pub const fn farms(self) -> bool {
        !matches!(self, Self::Foraging | Self::Herding)
    }
}

/// Where most of a people dwells.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Settlement {
    /// In camps that move all year round.
    Camps,
    /// In a village for a part of the year and in camps for the rest.
    Seasonal,
    Homesteads,
    Villages,
    /// In villages about towns.
    Towns,
}

impl Settlement {
    pub const ALL: [Self; 5] = [
        Self::Camps,
        Self::Seasonal,
        Self::Homesteads,
        Self::Villages,
        Self::Towns,
    ];

    /// Whether the people moves about, and so gives way to newcomers where
    /// others fight.
    #[must_use]
    pub const fn moves(self) -> bool {
        matches!(self, Self::Camps | Self::Seasonal)
    }
}

/// The largest units in which a people decides its affairs.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Polity {
    Bands,
    /// Each village governs itself.
    Villages,
    /// Kin groups that ally and feud, without rulers.
    Clans,
    /// Tribes with a common council or war leader.
    Confederacy,
    Chiefdoms,
    CityStates,
    Kingdom,
}

impl Polity {
    pub const ALL: [Self; 7] = [
        Self::Bands,
        Self::Villages,
        Self::Clans,
        Self::Confederacy,
        Self::Chiefdoms,
        Self::CityStates,
        Self::Kingdom,
    ];

    /// How many people it can bring together, in four steps from 0.
    #[must_use]
    pub const fn scale(self) -> u32 {
        match self {
            Self::Bands => 0,
            Self::Villages | Self::Clans => 1,
            Self::Confederacy | Self::Chiefdoms => 2,
            Self::CityStates | Self::Kingdom => 3,
        }
    }
}

/// Through whom a people reckons kin.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Descent {
    Patrilineal,
    Matrilineal,
    Bilateral,
}

/// What some of a people do besides, and are known for among their neighbours.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Pursuit {
    Fishing,
    Seafaring,
    Caravans,
    Metalwork,
    Salt,
    Weaving,
    HorseBreeding,
    Woodworking,
    Beekeeping,
}

/// How a people lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Society {
    pub subsistence: Subsistence,
    pub settlement: Settlement,
    pub polity: Polity,
    pub descent: Descent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pursuit: Option<Pursuit>,
}

impl Society {
    /// What is in the data about its pursuit.
    #[must_use]
    pub fn pursuit_data(self, data: &WorldData) -> Option<&PursuitData> {
        data.pursuits.get(&self.pursuit?)
    }

    /// Whether some of its people travel to trade.
    #[must_use]
    pub fn trades(self, data: &WorldData) -> bool {
        self.pursuit_data(data).is_some_and(|p| p.trades)
    }
}

/// What a people's society is drawn from.
#[derive(Clone, Copy)]
pub(super) struct Setting {
    pub terrain: Terrain,
    pub date_bp: u32,
    /// How its forebears lived.
    pub before: Option<Society>,
    /// Whether it lives where they did.
    pub stays: bool,
}

impl Setting {
    pub const fn new(terrain: Terrain, date_bp: u32) -> Self {
        Self {
            terrain,
            date_bp,
            before: None,
            stays: false,
        }
    }
}

/// How well a subsistence suits a region.
pub(super) fn suits(data: &WorldData, terrain: Terrain, s: Subsistence) -> u32 {
    let land = data.terrains.get(&terrain);
    land.and_then(|t| t.subsistence.get(&s).copied())
        .unwrap_or(0)
}

/// The era that a date falls in.
pub(super) fn era(data: &WorldData, date_bp: u32) -> Option<&EraData> {
    let mut latest_first = data.eras.iter().rev();
    let era = latest_first.find(|e| e.from_bp >= date_bp);
    era.or(data.eras.first())
}

/// Draws one of the keys of `weights`, that of the forebears the likelier.
fn pick<T: Copy + Ord>(
    weights: impl Iterator<Item = (T, u32)>,
    (before, familiar): (Option<T>, u32),
    rng: &mut Stream,
) -> Option<T> {
    let weigh = |(x, w): (T, u32)| (x, if before == Some(x) { w * familiar } else { w });
    let all: Vec<(T, u32)> = weights.map(weigh).collect();
    rng.choose_weighted(&all, |(_, w)| *w).map(|(x, _)| *x)
}

fn each<T: Copy>(weights: &BTreeMap<T, u32>) -> impl Iterator<Item = (T, u32)> {
    weights.iter().map(|(x, w)| (*x, *w))
}

/// Draws the units in which people of a subsistence decide their affairs.
pub(super) fn draw_polity(
    data: &WorldData,
    date_bp: u32,
    (subsistence, before): (Subsistence, Option<Polity>),
    rng: &mut Stream,
) -> Polity {
    let of = data.subsistence.get(&subsistence);
    let at = era(data, date_bp);
    let weight = |p: Polity| {
        let common = at.and_then(|e| e.polities.get(&p)).copied().unwrap_or(0);
        let fits = of.and_then(|s| s.polities.get(&p)).copied().unwrap_or(0);
        common * fits
    };
    let all = Polity::ALL.into_iter().map(|p| (p, weight(p)));
    let familiar = data.peoples.familiar_polity;
    pick(all, (before, familiar), rng).unwrap_or(Polity::Villages)
}

/// How newcomers from beyond the map live, of whom no more is known at first
/// than what feeds them.
pub(super) fn newcomers(
    data: &WorldData,
    date_bp: u32,
    subsistence: Subsistence,
    rng: &mut Stream,
) -> Society {
    // Where they came from is not known, so neither is what else they did.
    let at = Setting::new(Terrain::Steppe, date_bp);
    Society {
        pursuit: None,
        ..with(data, at, subsistence, rng)
    }
}

/// Draws how a people lives.
pub(super) fn draw(data: &WorldData, at: Setting, rng: &mut Stream) -> Society {
    let d = &data.peoples;
    let kept = at.before.map(|b| b.subsistence);
    let kept_here = kept.filter(|_| at.stays && rng.chance(d.keep_subsistence));
    let subsistence = kept_here.unwrap_or_else(|| {
        let foraging = era(data, at.date_bp).map_or(100, |e| e.foraging_percent);
        // Nobody goes back to living by the hunt alone.
        let foraging = match kept {
            Some(k) if k != Subsistence::Foraging => 0,
            _ => foraging,
        };
        let all = Subsistence::ALL.into_iter().map(|s| {
            let rare = if s == Subsistence::Foraging {
                foraging
            } else {
                100
            };
            (s, suits(data, at.terrain, s) * rare)
        });
        pick(all, (kept, d.familiar), rng)
            .or(kept)
            .unwrap_or(Subsistence::MixedFarming)
    });
    with(data, at, subsistence, rng)
}

/// Draws the rest of how a people lives, given what feeds it.
fn with(data: &WorldData, at: Setting, subsistence: Subsistence, rng: &mut Stream) -> Society {
    let d = &data.peoples;
    let of = data.subsistence.get(&subsistence);
    let before = at.before.map(|b| b.polity);
    let polity = draw_polity(data, at.date_bp, (subsistence, before), rng);
    let towns = d.towns.get(&polity).copied().unwrap_or_default();
    let settlement = if subsistence.farms() && rng.chance(towns) {
        Settlement::Towns
    } else {
        let before = at.before.map(|b| b.settlement);
        let own = of.and_then(|s| pick(each(&s.settlement), (before, d.familiar), rng));
        own.unwrap_or(Settlement::Villages)
    };
    // A clan is made up of those who are kin in one line.
    let lines = |x: &(Descent, u32)| polity != Polity::Clans || x.0 != Descent::Bilateral;
    let kept = at.before.map(|b| b.descent).filter(|x| lines(&(*x, 1)));
    let descent = kept.filter(|_| rng.chance(d.keep_descent)).or_else(|| {
        let all = each(&of?.descent).filter(lines);
        pick(all, (None, 1), rng)
    });
    let pursuits = data
        .pursuits
        .iter()
        .filter(|(_, p)| p.terrains.contains(&at.terrain) && p.subsistence.contains(&subsistence));
    let before = at.before.and_then(|b| b.pursuit);
    let pursuit = pick(
        pursuits.map(|(x, p)| (*x, p.weight)),
        (before, d.familiar),
        rng,
    );
    Society {
        subsistence,
        settlement,
        polity,
        descent: descent.unwrap_or(Descent::Patrilineal),
        pursuit: pursuit.filter(|_| rng.chance(d.pursues)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    /// Societies of every land at a date, with their land.
    fn many(date_bp: u32) -> Vec<(Terrain, Society)> {
        let cat = Catalogue::load_default().expect("data loads");
        let mut rng = Stream::new(Seed(1), "test");
        let mut out = Vec::new();
        for _ in 0..2000 {
            for land in Terrain::ALL {
                let s = draw(&cat.world, Setting::new(land, date_bp), &mut rng);
                out.push((land, s));
            }
        }
        out
    }

    fn percent(all: &[(Terrain, Society)], is: impl Fn(Society) -> bool) -> usize {
        all.iter().filter(|(_, s)| is(*s)).count() * 100 / all.len()
    }

    /// Nearly everybody farms or herds, and ever fewer do neither.
    #[test]
    fn foragers_are_rare() {
        let forage = |s: Society| s.subsistence == Subsistence::Foraging;
        let (early, late) = (percent(&many(4000), forage), percent(&many(1000), forage));
        assert!((2..=9).contains(&early), "{early}% at first");
        assert!(late < early && late <= 4, "{late}% later");
    }

    #[test]
    fn traits_fit_each_other() {
        for date in [4000, 2500, 1200, 500] {
            for (land, s) in many(date) {
                let clans = s.polity == Polity::Clans;
                assert!(!clans || s.descent != Descent::Bilateral, "{s:?}");
                assert!(
                    s.settlement != Settlement::Towns || s.subsistence.farms(),
                    "{s:?}"
                );
                assert!(s.polity != Polity::CityStates || s.settlement == Settlement::Towns);
                assert!(s.subsistence.farms() == !s.settlement.moves(), "{s:?}");
                let at_sea = s.pursuit == Some(Pursuit::Seafaring);
                assert!(!at_sea || matches!(land, Terrain::Coast | Terrain::Island));
            }
        }
    }

    /// Every way to be ruled, to reckon descent and to earn something besides
    /// comes up, and none crowds out the others.
    #[test]
    fn every_trait_comes_up() {
        let all = many(2500);
        for p in Polity::ALL {
            let n = percent(&all, |s| s.polity == p);
            assert!((1..=40).contains(&n) || p == Polity::Bands, "{p:?}: {n}%");
        }
        let matrilineal = percent(&all, |s| s.descent == Descent::Matrilineal);
        assert!((8..=25).contains(&matrilineal), "{matrilineal}%");
        let pursue = percent(&all, |s| s.pursuit.is_some());
        assert!((40..=70).contains(&pursue), "{pursue}%");
    }

    /// Those who stay mostly live on as before, and those who farm or herd
    /// never go back to foraging.
    #[test]
    fn ways_of_life_last() {
        let cat = Catalogue::load_default().expect("data loads");
        let mut rng = Stream::new(Seed(2), "test");
        let (mut same, mut all) = (0, 0);
        for (land, s) in many(2500).into_iter().take(3000) {
            let at = Setting {
                before: Some(s),
                stays: true,
                ..Setting::new(land, 2000)
            };
            let now = draw(&cat.world, at, &mut rng);
            let forages = |s: Society| s.subsistence == Subsistence::Foraging;
            assert!(!forages(now) || forages(s), "{s:?} became {now:?}");
            same += usize::from(now.subsistence == s.subsistence);
            all += 1;
        }
        assert!(same * 100 >= all * 88, "{same} of {all}");
    }
}
