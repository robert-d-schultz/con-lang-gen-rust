//! `data/world.toml`: the map, the peoples, and what contact brings.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::society::{Descent, Polity, Pursuit, Settlement, Subsistence};
use super::{Motive, SiteKind, Terrain};
use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::rng::Probability;

/// `[map]`: how the land is made and divided into regions.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapData {
    pub columns: u32,
    pub rows: u32,
    /// How much of the map is sea, in percent, and the chance of a second
    /// side with sea.
    pub sea_min: u32,
    pub sea_max: u32,
    pub second_sea: Probability,
    /// The fewest cells of an island, of a lake, and of an island that is a
    /// region of its own.
    pub smallest_island: usize,
    pub smallest_lake: usize,
    pub island_region: usize,
    /// How many islands lie off the coast at most, and how large they are.
    pub islands_max: u32,
    pub island_min: u32,
    pub island_max: u32,
    pub ranges_min: u32,
    pub ranges_max: u32,
    pub range_length_min: u32,
    pub range_length_max: u32,
    pub range_turns: Probability,
    pub range_bends: Probability,
    pub range_width: Probability,
    /// From how many cells the water of a river comes, and that of a large
    /// one.
    pub river: u32,
    pub large_river: u32,
    pub wide_valley: Probability,
    pub shortest_river: usize,
    /// How much of the open land is forest, in percent.
    pub forest: u32,
    pub regions_min: u32,
    pub regions_max: u32,
    pub foothills: u32,
    /// How large a share of its cells makes a region one of a kind, in
    /// percent.
    pub mountain_share: usize,
    pub coast_share: usize,
    pub valley_share: usize,
    /// How many cells of mountains in its own country make a people know
    /// them.
    pub mountains_known: usize,
    pub hard_border: Probability,
    pub easy_cost: u32,
    pub hard_cost: u32,
}

impl MapData {
    /// Whether the numbers of `[map]` make a map.
    fn is_usable(&self) -> bool {
        let ordered = [
            (self.regions_min, self.regions_max),
            (self.sea_min, self.sea_max),
            (self.ranges_min, self.ranges_max),
            (self.island_min, self.island_max),
            (self.range_length_min, self.range_length_max),
        ];
        self.columns >= 12
        && self.rows >= 12
        && self.regions_min >= 2
        // A region needs some rooself.
        && self.regions_max * 20 <= self.columns.saturating_mul(self.rows)
        && ordered.iter().all(|(a, b)| a <= b)
        && self.sea_max <= 70
        && self.forest <= 100
        && self.easy_cost > 0
        && self.hard_cost >= self.easy_cost
        && self.wide_valley != Probability::NEVER
    }
}

/// `[terrains.*]`: one kind of land.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainData {
    pub subsistence: BTreeMap<Subsistence, u32>,
    /// Concepts whose word may name such a region, in order of preference.
    pub names: Vec<ConceptId>,
}

/// `[[eras]]`: how people live at a time.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EraData {
    pub name: String,
    pub from_bp: u32,
    /// How common foraging still is, in percent of what the land allows.
    pub foraging_percent: u32,
    pub polities: BTreeMap<Polity, u32>,
}

/// `[peoples]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleData {
    pub keep_subsistence: Probability,
    pub familiar: u32,
    pub familiar_polity: u32,
    pub keep_descent: Probability,
    /// The chance that some of a people have a pursuit of their own.
    pub pursues: Probability,
    /// The chance that a farming people has towns, by its polity.
    pub towns: BTreeMap<Polity, Probability>,
}

/// `[subsistence.*]`: what goes with a way to live off the land.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubsistenceData {
    /// Factors on how common each polity is in an era.
    pub polities: BTreeMap<Polity, u32>,
    pub settlement: BTreeMap<Settlement, u32>,
    pub descent: BTreeMap<Descent, u32>,
    /// What such people know best.
    pub words: Vec<ConceptId>,
}

/// `[pursuits.*]`: what some of a people do besides.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PursuitData {
    pub weight: u32,
    pub terrains: Vec<Terrain>,
    pub subsistence: Vec<Subsistence>,
    /// Whether it takes them far from home.
    #[serde(default)]
    pub trades: bool,
    /// What such people know best.
    pub words: Vec<ConceptId>,
}

/// `[[motives]]`: a reason to leave.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotiveData {
    pub motive: Motive,
    pub weight: u32,
    /// Who has it; empty for anyone.
    #[serde(default)]
    pub subsistence: Vec<Subsistence>,
    /// Whether only those have it some of whom travel to trade.
    #[serde(default)]
    pub traders: bool,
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

/// `[expansion]`: how the peoples of the family spread.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExpansionData {
    pub step_years: u32,
    /// How many lands the first people has at first.
    pub first_min: u32,
    pub first_max: u32,
    /// The chance per step that a people takes one more land, and the most
    /// lands it holds, by its polity.
    pub chance: BTreeMap<Polity, Probability>,
    pub most: BTreeMap<Polity, usize>,
    pub from_kin_percent: u32,
    /// The chance per step that it loses one, if it has more than its home.
    pub loses: Probability,
    /// The chance that a daughter language stays in its parent's lands, if
    /// there is one left for it.
    pub stays: Probability,
}

/// `[boundaries]`: how the boundaries of the peoples shift.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryData {
    pub step_years: u32,
    pub passes: u32,
    pub yields: Probability,
    pub advantage_percent: u64,
    /// The bounds of a people's strength, in percent, and how long it keeps
    /// one.
    pub vigour_min: u32,
    pub vigour_max: u32,
    pub vigour_years: u32,
    /// How far from a region's seat its cells never go to anybody else.
    pub core: usize,
    /// The chance that one of those farthest from the seat may.
    pub core_gaps: Probability,
    /// How many passes come before the first date.
    pub settle: u32,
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
    pub newcomers: BTreeMap<Subsistence, u32>,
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
    /// The chance per step that a people founds a realm, by its
    /// polity.
    pub founding: BTreeMap<Polity, Probability>,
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

/// How many powers from beyond the map have land on it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeyondData {
    pub powers: usize,
    pub weight: u32,
}

/// `[states]`: how the land is divided today.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateData {
    /// When the time of the modern states began.
    pub from_bp: u32,
    /// The chance that a people has a state of its own today, by the size of
    /// its society.
    pub sovereign: BTreeMap<Polity, Probability>,
    /// The chance that such a state is a young one.
    pub young: Probability,
    /// Between which dates the young ones came to be, and since when the
    /// old ones are there at least.
    pub young_min: u32,
    pub young_max: u32,
    pub old_min: u32,
    /// The chance that a land of a people with a state is not in that state.
    pub astray: Probability,
    pub beyond: Vec<BeyondData>,
    /// How strongly the powers beyond the map draw land to them, where a
    /// state of another people has 2 and one of the land's own people 1.
    pub beyond_pull: u32,
}

impl StateData {
    fn validate(&self) -> bool {
        0 < self.young_min
            && self.young_min <= self.young_max
            && self.young_max < self.old_min
            && self.old_min <= self.from_bp
            && self.beyond_pull > 0
            && self.beyond.iter().any(|b| b.weight > 0)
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
    pub terrains: BTreeMap<Terrain, Vec<ConceptId>>,
}

/// What an archaeological culture is named after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CultureName {
    /// The site where it was described first.
    Site,
    /// Where it is on the map, and its finds.
    Place,
    Finds,
}

/// `[[culture.traits]]`: finds by which a culture is known.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraitData {
    /// As it stands in a name: "Incised Ware".
    pub name: String,
    /// As it stands in a sentence: "pottery with incised bands".
    pub finds: String,
    /// Who left such things; empty for anyone.
    pub subsistence: Vec<Subsistence>,
    /// What the finds are, by the concepts a language has words for.
    pub things: Vec<ConceptId>,
}

/// `[culture]`: the archaeological culture of the first people.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CultureData {
    pub sites_min: u32,
    pub sites_max: u32,
    /// The chance that a site lies outside the homeland, and how many cells
    /// away from it at most.
    pub beyond: Probability,
    pub beyond_steps: usize,
    /// How many cells one site is from the next at least.
    pub apart: usize,
    /// How long before the first split it began, and how long after it it
    /// ended at most.
    pub before_min: u32,
    pub before_max: u32,
    pub after_max: u32,
    pub names: BTreeMap<CultureName, u32>,
    pub nouns: Vec<String>,
    /// Concepts whose word may name a site.
    pub site_names: Vec<ConceptId>,
    /// What is found, by where a people dwells.
    pub sites: BTreeMap<Settlement, BTreeMap<SiteKind, u32>>,
    pub traits: Vec<TraitData>,
}

impl CultureData {
    fn validate(&self) -> bool {
        let kinds = |m: &Settlement| {
            self.sites
                .get(m)
                .is_some_and(|k| k.values().any(|w| *w > 0))
        };
        self.sites_min >= 3
            && self.sites_min <= self.sites_max
            && self.before_min <= self.before_max
            && self.names.values().any(|w| *w > 0)
            && !self.nouns.is_empty()
            && Settlement::ALL.iter().all(kinds)
            && Subsistence::ALL.iter().all(|l| {
                let mut all = self.traits.iter();
                all.any(|t| t.subsistence.is_empty() || t.subsistence.contains(l))
            })
    }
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
    pub subsistence: BTreeMap<Subsistence, SubsistenceData>,
    pub pursuits: BTreeMap<Pursuit, PursuitData>,
    pub motives: Vec<MotiveData>,
    pub contact: ContactData,
    pub outsiders: OutsiderData,
    pub expansion: ExpansionData,
    pub boundaries: BoundaryData,
    pub settlement: SettlementData,
    pub realms: RealmData,
    pub states: StateData,
    pub spread: SpreadData,
    pub pace: PaceData,
    pub lands: Vec<LandData>,
    pub new_lands: NewLandData,
    /// The chance that a word is borrowed, by semantic field.
    pub loans: BTreeMap<String, Probability>,
    pub specialties: SpecialtyData,
    pub culture: CultureData,
}

impl WorldData {
    /// Checks the numbers are usable and that the concepts and fields named
    /// exist.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        if !self.map.is_usable() {
            return Err("bad [map] numbers".to_owned());
        }
        if let Some(t) = Terrain::ALL.iter().find(|t| !self.terrains.contains_key(t)) {
            return Err(format!("[terrains] has no {t:?}"));
        }
        if self.eras.is_empty() || !self.eras.is_sorted_by(|a, b| a.from_bp > b.from_bp) {
            return Err("[[eras]] must run from the oldest to the latest".to_owned());
        }
        if !self
            .motives
            .iter()
            .any(|m| m.weight > 0 && m.subsistence.is_empty() && !m.traders)
        {
            return Err("[[motives]] needs one that anyone may have".to_owned());
        }
        for way in Subsistence::ALL {
            let Some(d) = self.subsistence.get(&way) else {
                return Err(format!("[subsistence] has no {way:?}"));
            };
            let polity = |e: &EraData| {
                let common = |p: &Polity| e.polities.get(p).copied().unwrap_or(0);
                d.polities.iter().any(|(p, w)| w * common(p) > 0)
            };
            let line = |(x, w): (&Descent, &u32)| *x != Descent::Bilateral && *w > 0;
            if !self.eras.iter().all(polity)
                || d.settlement.values().all(|w| *w == 0)
                || !d.descent.iter().any(line)
            {
                return Err(format!("[subsistence] leaves {way:?} no way to live"));
            }
        }
        let (x, b) = (&self.expansion, &self.boundaries);
        if x.step_years == 0
            || x.first_min == 0
            || x.first_min > x.first_max
            || b.step_years < 10
            || b.vigour_min == 0
            || b.vigour_min > b.vigour_max
            || b.vigour_years == 0
            || b.advantage_percent < 100
        {
            return Err("bad [expansion] or [boundaries] numbers".to_owned());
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
        if !self.states.validate() {
            return Err("bad [states] numbers".to_owned());
        }
        if !self.culture.validate() {
            return Err("bad [culture] numbers".to_owned());
        }
        let s = &self.specialties;
        let mut named = self
            .terrains
            .values()
            .flat_map(|t| &t.names)
            .chain(self.subsistence.values().flat_map(|s| &s.words))
            .chain(self.pursuits.values().flat_map(|p| &p.words))
            .chain(s.terrains.values().flatten())
            .chain(self.lands.iter().flat_map(|l| &l.concepts))
            .chain(&self.culture.site_names)
            .chain(self.culture.traits.iter().flat_map(|t| &t.things));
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
