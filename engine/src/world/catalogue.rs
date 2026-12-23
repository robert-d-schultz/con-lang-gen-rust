//! `data/world.toml`: the map, the peoples, and what contact brings.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Livelihood, Motive, Society, Terrain};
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
        let s = &self.specialties;
        let mut named = self
            .terrains
            .values()
            .flat_map(|t| &t.names)
            .chain(s.livelihoods.values().flatten())
            .chain(s.terrains.values().flatten());
        if let Some(c) = named.find(|c| lexicon.concept(c).is_none()) {
            return Err(format!("unknown concept {c}"));
        }
        let known = |f: &String| lexicon.concepts.iter().any(|c| c.field == *f);
        if let Some(f) = self.loans.keys().find(|f| !known(f)) {
            return Err(format!("[loans] names an unknown field {f:?}"));
        }
        Ok(())
    }
}
