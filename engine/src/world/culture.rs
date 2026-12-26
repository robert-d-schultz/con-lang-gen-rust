//! The archaeological culture that the first people is put down to
//! (DESIGN.md "Maps of peoples, as built").
//!
//! Nobody wrote down where the proto-language was spoken. What there is to
//! see are sites with the same kinds of finds, spread over the homeland and
//! somewhat beyond it. The culture is drawn over the finished world, and
//! nothing else depends on it.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{CultureData, CultureName, WorldData};
use super::land::{CellId, Cover, is_shore};
use super::{Side, World};
use crate::lexicon::catalogue::ConceptId;
use crate::rng::{Seed, Stream};

/// What was found at a site.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    Settlement,
    Camp,
    Cemetery,
    Hoard,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Site {
    pub cell: CellId,
    pub kind: SiteKind,
}

/// The site that a culture is named after, as those who live there now call
/// it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TypeSite {
    pub name: String,
    pub meaning: Vec<ConceptId>,
    /// The language the name is from, by node id.
    pub named_in: String,
}

/// An archaeological culture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Culture {
    /// Such as "Southwestern Incised Ware Tradition".
    pub name: String,
    /// The kind of finds that defines it.
    pub finds: String,
    /// The things among the finds that languages have words for.
    pub things: Vec<ConceptId>,
    pub from_bp: u32,
    pub to_bp: u32,
    /// The first is the one that was described first.
    pub sites: Vec<Site>,
    /// Whether it is to be named after its first site, which needs a language
    /// spoken there.
    #[serde(skip)]
    pub(crate) by_site: bool,
    /// Set if the culture has its name from its first site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_site: Option<TypeSite>,
}

const fn direction(side: Side) -> &'static str {
    match side {
        Side::Centre => "Central",
        Side::North => "Northern",
        Side::NorthEast => "Northeastern",
        Side::East => "Eastern",
        Side::SouthEast => "Southeastern",
        Side::South => "Southern",
        Side::SouthWest => "Southwestern",
        Side::West => "Western",
        Side::NorthWest => "Northwestern",
    }
}

/// How likely a site is in a cell: people live by the water, and what lies in
/// the mountains is seldom found.
fn likely(world: &World, c: CellId) -> u32 {
    let by_cover = match world.land.cover[c.0] {
        Cover::Sea => return 0,
        Cover::Mountain => 1,
        Cover::Forest => 3,
        Cover::Grass => 5,
        Cover::Valley => 10,
    };
    by_cover + if is_shore(&world.land, c) { 3 } else { 0 }
}

fn draw_sites(
    data: &CultureData,
    world: &World,
    home: &[CellId],
    kinds: &[(SiteKind, u32)],
    rng: &mut Stream,
) -> Vec<Site> {
    let land = &world.land;
    let inside: BTreeSet<CellId> = home.iter().copied().collect();
    let [left, low, right, high] = land.frame;
    let shown = |c: &CellId| {
        let [x, y] = land.middle(*c);
        x > left + 100 && x + 100 < right && y > low + 100 && y + 100 < high
    };
    let near = |c: &CellId| home.iter().any(|h| land.apart(*c, *h) <= data.beyond_steps);
    let (own, beyond): (Vec<CellId>, Vec<CellId>) = land
        .cells()
        .filter(|c| !land.is_sea(*c) && shown(c) && near(c))
        .partition(|c| inside.contains(c));
    let mut out: Vec<Site> = Vec::new();
    for _ in 0..rng.range_inclusive(data.sites_min, data.sites_max) {
        // The first site is in the homeland itself.
        let from = if !out.is_empty() && rng.chance(data.beyond) {
            &beyond
        } else {
            &own
        };
        // A small homeland has no room for all of them.
        let clear = |c: &CellId| out.iter().all(|s| land.apart(s.cell, *c) >= data.apart);
        let free: Vec<CellId> = from.iter().copied().filter(clear).collect();
        let cell = rng.choose_weighted(&free, |c| likely(world, *c)).copied();
        let kind = rng.choose_weighted(kinds, |(_, w)| *w).map(|(k, _)| *k);
        if let (Some(cell), Some(kind)) = (cell, kind) {
            out.push(Site { cell, kind });
        }
    }
    out
}

/// Draws the culture of the first people, whose language split at `split_bp`.
pub(super) fn draw(seed: Seed, data: &WorldData, world: &World, split_bp: u32) -> Option<Culture> {
    let first = world.peoples.first()?;
    let mut rng = Stream::new(seed, "world/culture");
    let d = &data.culture;
    let owners = world.owners(split_bp + 1);
    let speaks = |c: &CellId| owners[c.0].is_some_and(|o| o.speaks(&first.language));
    let home: Vec<CellId> = world.land.cells().filter(speaks).collect();
    let fits = d.traits.iter().filter(|t| {
        // An empty list is anyone.
        t.livelihoods.is_empty() || t.livelihoods.contains(&first.livelihood)
    });
    let fits: Vec<_> = fits.collect();
    let of = *rng.choose(&fits)?;
    let noun = rng.choose(&d.nouns)?;
    let kinds: Vec<(SiteKind, u32)> = (d.sites.get(&first.mobility)?.iter())
        .map(|(k, w)| (*k, *w))
        .collect();
    let sites = draw_sites(d, world, &home, &kinds, &mut rng);
    let names: Vec<(CultureName, u32)> = d.names.iter().map(|(n, w)| (*n, *w)).collect();
    let naming = rng
        .choose_weighted(&names, |(_, w)| *w)
        .map_or(CultureName::Finds, |(n, _)| *n);
    let name = match naming {
        CultureName::Finds => format!("{} culture", of.name),
        CultureName::Place | CultureName::Site => {
            format!("{} {} {noun}", direction(world.side(&home)), of.name)
        }
    };
    let years = |rng: &mut Stream, lo: u32, hi: u32| rng.range_inclusive(lo / 50, hi / 50) * 50;
    let split = split_bp.next_multiple_of(50);
    let from_bp = split + years(&mut rng, d.before_min, d.before_max);
    let to_bp = split.saturating_sub(years(&mut rng, 0, d.after_max));
    Some(Culture {
        name,
        finds: of.finds.clone(),
        things: of.things.clone(),
        from_bp,
        to_bp,
        sites,
        by_site: naming == CultureName::Site,
        type_site: None,
    })
}
