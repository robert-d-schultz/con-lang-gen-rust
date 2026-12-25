//! `data/world.toml`: the map, the peoples, and what contact brings.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Livelihood, Mobility, Motive, Society, Terrain};
use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::rng::Probability;

/// `[map]`: how the regions are laid out.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapData {
    pub columns: u32,
    pub rows: u32,
    pub jitter: u32,
    pub regions_min: u32,
    pub regions_max: u32,
    pub hard_border: Probability,
    pub easy_cost: u32,
    pub hard_cost: u32,
}

/// `[terrains.*]`: one kind of land.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainData {
    pub sea: u32,
    pub inland: u32,
    /// Whether its borders are hard to cross.
    pub rugged: bool,
    pub livelihoods: BTreeMap<Livelihood, u32>,
    /// Concepts whose word may name such a region, in order of preference.
    pub names: Vec<ConceptId>,
}

/// `[[eras]]`: how large societies are at a time.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EraData {
    pub name: String,
    pub from_bp: u32,
    pub sizes: BTreeMap<Society, u32>,
}

/// `[peoples]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleData {
    pub keep_livelihood: Probability,
    pub familiar: u32,
    pub largest_foragers: Society,
    pub mobility: BTreeMap<Livelihood, Mobility>,
}

impl PeopleData {
    #[must_use]
    pub fn mobility_of(&self, l: Livelihood) -> Mobility {
        self.mobility.get(&l).copied().unwrap_or(Mobility::Settled)
    }
}

/// `[[motives]]`: a reason to leave.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotiveData {
    pub motive: Motive,
    pub weight: u32,
    /// Who has it; empty for anyone.
    pub livelihoods: Vec<Livelihood>,
}

/// `[contact]`: who meets whom.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContactData {
    pub reach: u32,
    pub trader_reach: u32,
    pub chance: Probability,
    pub dominance: Probability,
    pub dominant_percent: u32,
    /// The chance, in each later epoch of a branch, of contact with one more
    /// people.
    pub later: Probability,
    /// How many peoples a language borrows from on one branch at most.
    pub most: usize,
}

/// `[outsiders]`: the peoples whose languages are not of the family.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutsiderData {
    pub min: u32,
    pub max: u32,
    /// How many regions the peoples of one family have at first.
    pub lands_min: u32,
    pub lands_max: u32,
}

/// `[settlement.*]`: what becomes of those who fight for their land, by
/// weight.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FallData {
    pub absorbed: u32,
    pub subjected: u32,
    pub fled: u32,
    pub destroyed: u32,
}

/// `[settlement]`: how land changes hands.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettlementData {
    /// Once in so many years, peoples outside the family may stir.
    pub every_years: u32,
    pub stir: Probability,
    /// The chance that those who stir come from beyond the map.
    pub beyond: Probability,
    /// How those from beyond the map live, by weight.
    pub newcomers: BTreeMap<Livelihood, u32>,
    /// How many peoples one arrival may set moving.
    pub chain: usize,
    /// The chance that a settled people holds its land against one that was
    /// pushed out of its own.
    pub holds: Probability,
    /// A settled people outside the family.
    pub settled: FallData,
    /// A people of the family whose language ends.
    pub family: FallData,
}

/// How many lands a realm takes beside its own at most, and how often.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReachData {
    pub provinces: usize,
    pub weight: u32,
}

/// `[realms]`: states that rule other peoples.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RealmData {
    pub step_years: u32,
    /// The chance per step that a people founds a realm, by the size of its
    /// society.
    pub founding: BTreeMap<Society, Probability>,
    /// How many realms there are at once at most.
    pub most: usize,
    /// No realm is founded with less than this left of its rulers' branch.
    pub shortest_years: u32,
    pub years_min: u32,
    pub years_max: u32,
    /// The chance that a realm lasts until its rulers' language splits, if
    /// that is within its longest life.
    pub lasts_to_split: Probability,
    pub reach: Vec<ReachData>,
    /// Until when a realm grows and from when it shrinks, in percent of its
    /// time, with the chances per step.
    pub rises_percent: u32,
    pub grows: Probability,
    pub wanes_percent: u32,
    pub wanes: Probability,
    /// How many times likelier a realm is to take a land where a daughter of
    /// its language is spoken later.
    pub heirs: u32,
    /// From how many lands on a realm is an empire.
    pub empire_lands: u32,
    /// The weights of the ways in which realms fall.
    pub revolt: u32,
    pub strife: u32,
    /// The chance that a people outside the family that was ruled for so
    /// many years takes over its rulers' language.
    pub assimilates: Probability,
    pub assimilation_years: u32,
    /// How long before a conquest the influence of the later rulers may
    /// begin.
    pub lead_years: u32,
    /// How much is borrowed from rulers, in percent of the usual, and the
    /// fields of which more is, in percent of that.
    pub ruled_percent: u32,
    /// After how many years of rule it is as much as that.
    pub ruled_years: u32,
    pub fields: BTreeMap<String, u32>,
}

impl RealmData {
    fn validate(&self) -> bool {
        self.step_years >= 10
            && self.years_min >= 2 * self.step_years
            && self.years_min <= self.years_max
            && self.reach.iter().any(|r| r.weight > 0)
            && self.reach.iter().all(|r| r.provinces > 0)
            && self.rises_percent <= self.wanes_percent
            && self.heirs > 0
            && self.ruled_years > 0
            && self.revolt + self.strife > 0
    }
}

/// `[spread]`: what neighbours take over from each other beside words.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpreadData {
    /// How many times likelier a sound law is that a neighbour has had
    /// lately.
    pub law_factor: u32,
    /// How long after a neighbour's law it still counts as recent.
    pub law_years: u32,
    /// How many times likelier a setting of the syntax is to arise that a
    /// neighbour has.
    pub setting_factor: u32,
}

/// `[pace]`: how fast inflection is simplified, in percent of the usual.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaceData {
    pub isolated: u32,
    pub dominated: u32,
    /// Where the people rules an empire.
    pub ruling: u32,
}

/// `[[lands]]`: things that only those know who live near them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandData {
    pub concepts: Vec<ConceptId>,
    pub terrains: Vec<Terrain>,
}

/// `[new_lands]`: what a move does to such words.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewLandData {
    /// The chance that a word for a new thing is borrowed, if there is
    /// someone to borrow it from.
    pub borrowed: Probability,
    /// The chance per millennium that the word for a thing left behind is
    /// forgotten.
    pub forgotten_per_millennium: Probability,
}

/// `[specialties]`: what a people has the words for.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialtyData {
    pub factor: u32,
    pub livelihoods: BTreeMap<Livelihood, Vec<ConceptId>>,
    pub terrains: BTreeMap<Terrain, Vec<ConceptId>>,
}

/// `data/world.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldData {
    pub map: MapData,
    pub terrains: BTreeMap<Terrain, TerrainData>,
    /// The oldest first.
    pub eras: Vec<EraData>,
    pub peoples: PeopleData,
    pub motives: Vec<MotiveData>,
    pub contact: ContactData,
    pub outsiders: OutsiderData,
    pub settlement: SettlementData,
    pub realms: RealmData,
    pub spread: SpreadData,
    pub pace: PaceData,
    pub lands: Vec<LandData>,
    pub new_lands: NewLandData,
    /// The chance that a word is borrowed, by semantic field.
    pub loans: BTreeMap<String, Probability>,
    pub specialties: SpecialtyData,
}

impl WorldData {
    /// Checks the numbers are usable and that the concepts and fields named
    /// exist.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let m = &self.map;
        if m.regions_min < 2
            || m.regions_min > m.regions_max
            || m.regions_max > m.columns.saturating_mul(m.rows)
            || m.jitter >= super::CELL / 2
            || m.easy_cost == 0
            || m.hard_cost < m.easy_cost
        {
            return Err("bad [map] numbers".to_owned());
        }
        if let Some(t) = Terrain::ALL.iter().find(|t| !self.terrains.contains_key(t)) {
            return Err(format!("[terrains] has no {t:?}"));
        }
        if self.terrains.values().all(|t| t.sea == 0)
            || self.terrains.values().all(|t| t.inland == 0)
        {
            return Err("[terrains] needs land both on and off the sea".to_owned());
        }
        if self.eras.is_empty() || !self.eras.is_sorted_by(|a, b| a.from_bp > b.from_bp) {
            return Err("[[eras]] must run from the oldest to the latest".to_owned());
        }
        if !self
            .motives
            .iter()
            .any(|m| m.weight > 0 && m.livelihoods.is_empty())
        {
            return Err("[[motives]] needs one that anyone may have".to_owned());
        }
        if let Some(l) = (Livelihood::ALL.iter()).find(|l| !self.peoples.mobility.contains_key(l)) {
            return Err(format!("[peoples.mobility] has no {l:?}"));
        }
        let s = &self.settlement;
        let falls = [&s.settled, &s.family].map(|f| f.absorbed + f.subjected + f.destroyed);
        if s.every_years < 10 || falls.contains(&0) || s.newcomers.values().all(|w| *w == 0) {
            return Err("bad [settlement] numbers".to_owned());
        }
        if self.outsiders.min > self.outsiders.max
            || self.outsiders.lands_min == 0
            || self.outsiders.lands_min > self.outsiders.lands_max
            || self.spread.law_factor == 0
            || self.spread.setting_factor == 0
        {
            return Err("bad [outsiders] or [spread] numbers".to_owned());
        }
        if !self.realms.validate() {
            return Err("bad [realms] numbers".to_owned());
        }
        let s = &self.specialties;
        let mut named = self
            .terrains
            .values()
            .flat_map(|t| &t.names)
            .chain(s.livelihoods.values().flatten())
            .chain(s.terrains.values().flatten())
            .chain(self.lands.iter().flat_map(|l| &l.concepts));
        if let Some(c) = named.find(|c| lexicon.concept(c).is_none()) {
            return Err(format!("unknown concept {c}"));
        }
        let known = |f: &String| lexicon.concepts.iter().any(|c| c.field == *f);
        let named = self.loans.keys().chain(self.realms.fields.keys());
        if let Some(f) = named.into_iter().find(|f| !known(f)) {
            return Err(format!(
                "[loans] or [realms.fields] names an unknown field {f:?}"
            ));
        }
        Ok(())
    }
}
