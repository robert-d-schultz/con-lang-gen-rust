//! Generating a phoneme inventory.
//!
//! Inventories grow from a near-universal core (stops at three places, /m n/,
//! a vowel system) by adding places and laryngeal series with typological
//! probabilities from `data/phonology.toml`. A series, once adopted, applies
//! at most places (symmetry; Maddieson 1984 ch. 1), with occasional gaps.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{ConditionalPlace, PhonologyData, SegmentFrequency};
use super::segment::{
    Airstream, Articulator, Consonant, Height, Manner, Phonation, Place, Secondary, Segment, Vowel,
};
use crate::rng::Stream;

/// A language's phonemes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Inventory {
    /// Consonant phonemes, in canonical (feature) order.
    pub consonants: Vec<Segment>,
    /// Vowel phonemes, in canonical order.
    pub vowels: Vec<Segment>,
}

impl Inventory {
    /// Builds an inventory from any collection of segments, sorting and
    /// deduplicating them.
    pub fn from_segments(segs: impl IntoIterator<Item = Segment>) -> Self {
        let set: BTreeSet<Segment> = segs.into_iter().collect();
        let (vowels, consonants): (Vec<Segment>, Vec<Segment>) =
            set.into_iter().partition(|s| s.is_vowel());
        Self { consonants, vowels }
    }

    /// Every phoneme.
    pub fn all(&self) -> impl Iterator<Item = Segment> + '_ {
        self.consonants.iter().chain(&self.vowels).copied()
    }

    /// Whether `seg` is a phoneme of this inventory.
    #[must_use]
    pub fn contains(&self, seg: Segment) -> bool {
        if seg.is_vowel() {
            self.vowels.binary_search(&seg).is_ok()
        } else {
            self.consonants.binary_search(&seg).is_ok()
        }
    }

    /// The distinct stop places, used to condition other choices.
    #[must_use]
    pub fn stop_places(&self) -> Vec<Place> {
        let set: BTreeSet<Place> = self
            .consonants
            .iter()
            .filter_map(|s| s.consonant())
            .filter(|c| c.manner == Manner::Stop)
            .map(|c| c.place)
            .collect();
        set.into_iter().collect()
    }
}

/// The laryngeal series a language uses on its stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Series {
    Plain,
    Voiced,
    Aspirated,
    Breathy,
    Ejective,
    Implosive,
}

impl Series {
    fn apply(self, c: Consonant) -> Consonant {
        match self {
            Self::Plain => c,
            Self::Voiced => c.with_phonation(Phonation::Voiced),
            Self::Aspirated => c.with_phonation(Phonation::Aspirated),
            Self::Breathy => c.with_phonation(Phonation::Breathy),
            Self::Ejective => c.with_airstream(Airstream::Ejective),
            Self::Implosive => c
                .with_phonation(Phonation::Voiced)
                .with_airstream(Airstream::Implosive),
        }
    }
}

fn push_valid(out: &mut BTreeSet<Segment>, c: Consonant) -> bool {
    let seg = Segment::Consonant(c);
    if seg.is_valid() {
        out.insert(seg);
        true
    } else {
        false
    }
}

/// Generates an inventory.
pub fn generate(data: &PhonologyData, rng: &mut Stream) -> Inventory {
    let mut segs = BTreeSet::new();
    let stop_places = stops(data, rng, &mut segs);
    affricates(data, rng, &stop_places, &segs.clone(), &mut segs);
    fricatives(data, rng, &stop_places, &mut segs);
    nasals(data, rng, &stop_places, &mut segs);
    sonorants(data, rng, &mut segs);
    vowels(data, rng, &mut segs);
    Inventory::from_segments(segs)
}

/// Stops; returns the oral stop places.
fn stops(data: &PhonologyData, rng: &mut Stream, out: &mut BTreeSet<Segment>) -> Vec<Place> {
    let d = &data.stops;
    let mut places = vec![Place::Bilabial, Place::Alveolar, Place::Velar];
    for extra in &d.extra_places {
        if rng.chance(extra.p) {
            places.push(extra.place);
        }
    }
    places.sort();

    let mut series = vec![Series::Plain];
    let voiced = rng.chance(d.voiced);
    let aspirated = rng.chance(d.aspirated);
    if voiced {
        series.push(Series::Voiced);
    }
    if aspirated {
        series.push(Series::Aspirated);
    }
    if voiced && aspirated && rng.chance(d.breathy_given_voiced_and_aspirated) {
        series.push(Series::Breathy);
    }
    if rng.chance(d.ejective) {
        series.push(Series::Ejective);
    }
    if rng.chance(d.implosive) {
        series.push(Series::Implosive);
    }
    let missing_p = rng.chance(d.missing_p);
    let missing_g = voiced && rng.chance(d.missing_g_given_voiced);

    for &s in &series {
        for &place in &places {
            if s == Series::Implosive && !d.implosive_places.contains(&place) {
                continue;
            }
            // The plain series is the backbone of the system: no random gaps.
            if s != Series::Plain && rng.chance(d.series_gap) {
                continue;
            }
            if s == Series::Plain && place == Place::Bilabial && missing_p {
                continue;
            }
            if s == Series::Voiced && place == Place::Velar && missing_g {
                continue;
            }
            push_valid(out, s.apply(Consonant::plain(place, Manner::Stop)));
        }
    }
    if rng.chance(d.glottal_stop) {
        push_valid(out, Consonant::plain(Place::Glottal, Manner::Stop));
    }

    if rng.chance(d.labialized_dorsals) {
        let existing: Vec<Consonant> = out
            .iter()
            .filter_map(|s| s.consonant())
            .filter(|c| c.place.articulator() == Articulator::Dorsal && c.place != Place::Palatal)
            .filter(|c| matches!(c.phonation, Phonation::Voiceless | Phonation::Voiced))
            .collect();
        for c in existing {
            push_valid(out, c.with_secondary(Secondary::Labialized));
        }
    }
    if rng.chance(d.palatalized_series) {
        let existing: Vec<Consonant> = out
            .iter()
            .filter_map(|s| s.consonant())
            .filter(|c| {
                matches!(
                    c.place.articulator(),
                    Articulator::Labial | Articulator::Coronal
                ) && c.airstream == Airstream::Pulmonic
                    && matches!(c.phonation, Phonation::Voiceless | Phonation::Voiced)
            })
            .collect();
        for c in existing {
            push_valid(out, c.with_secondary(Secondary::Palatalized));
        }
    }
    places
}

/// The laryngeal variants (beyond plain voiceless) present on the stops.
fn stop_series(segs: &BTreeSet<Segment>) -> BTreeSet<Series> {
    segs.iter()
        .filter_map(|s| s.consonant())
        .filter(|c| c.manner == Manner::Stop)
        .map(|c| match (c.airstream, c.phonation) {
            (Airstream::Ejective, _) => Series::Ejective,
            (Airstream::Implosive, _) => Series::Implosive,
            (_, Phonation::Voiced) => Series::Voiced,
            (_, Phonation::Aspirated) => Series::Aspirated,
            (_, Phonation::Breathy) => Series::Breathy,
            (_, Phonation::Voiceless) => Series::Plain,
        })
        .collect()
}

fn affricates(
    data: &PhonologyData,
    rng: &mut Stream,
    stop_places: &[Place],
    stops: &BTreeSet<Segment>,
    out: &mut BTreeSet<Segment>,
) {
    let d = &data.affricates;
    let series = stop_series(stops);
    for item in &d.items {
        if !rng.chance(item.probability(stop_places)) {
            continue;
        }
        let mut base = Consonant::plain(item.place, Manner::Affricate);
        base.lateral = item.lateral;
        push_valid(out, base);
        let follows = [
            (Series::Voiced, d.voiced_given_voiced_stops),
            (Series::Aspirated, d.aspirated_given_aspirated_stops),
            (Series::Ejective, d.ejective_given_ejective_stops),
        ];
        for (s, p) in follows {
            if series.contains(&s) && rng.chance(p) {
                push_valid(out, s.apply(base));
            }
        }
    }
}

fn fricatives(
    data: &PhonologyData,
    rng: &mut Stream,
    stop_places: &[Place],
    out: &mut BTreeSet<Segment>,
) {
    let d = &data.fricatives;
    let voiced_stops = out
        .iter()
        .filter_map(|s| s.consonant())
        .any(|c| c.manner == Manner::Stop && c.phonation == Phonation::Voiced);
    let voicing = rng.chance(if voiced_stops {
        d.voiced_given_voiced_stops
    } else {
        d.voiced_otherwise
    });
    for item in &d.items {
        if !rng.chance(item.probability(stop_places)) {
            continue;
        }
        let mut c = Consonant::plain(item.place, Manner::Fricative);
        c.lateral = item.lateral;
        push_valid(out, c);
        // /h/ rarely has a voiced partner; others mostly do in a voicing language.
        if voicing && item.place != Place::Glottal && rng.chance(d.voiced_partner) {
            push_valid(out, c.with_phonation(Phonation::Voiced));
        }
    }
}

fn conditional(rng: &mut Stream, items: &[ConditionalPlace], stop_places: &[Place]) -> Vec<Place> {
    items
        .iter()
        .filter(|item| rng.chance(item.probability(stop_places)))
        .map(|item| item.place)
        .collect()
}

fn nasals(
    data: &PhonologyData,
    rng: &mut Stream,
    stop_places: &[Place],
    out: &mut BTreeSet<Segment>,
) {
    let mut places = vec![Place::Bilabial, Place::Alveolar];
    places.extend(conditional(rng, &data.nasals.items, stop_places));
    for place in places {
        push_valid(out, Consonant::plain(place, Manner::Nasal));
    }
}

fn sonorants(data: &PhonologyData, rng: &mut Stream, out: &mut BTreeSet<Segment>) {
    if let Some(system) = rng.choose_weighted(&data.liquids.systems, |s| s.weight) {
        out.extend(system.segments.iter().copied().filter(|s| s.is_valid()));
    }
    if rng.chance(data.glides.palatal) {
        push_valid(out, Consonant::plain(Place::Palatal, Manner::Approximant));
    }
    if rng.chance(data.glides.labial_velar) {
        push_valid(
            out,
            Consonant::plain(Place::LabialVelar, Manner::Approximant),
        );
    }
}

fn vowels(data: &PhonologyData, rng: &mut Stream, out: &mut BTreeSet<Segment>) {
    let d = &data.vowels;
    let Some(system) = rng.choose_weighted(&d.systems, |s| s.weight) else {
        return;
    };
    let qualities: Vec<Vowel> = system.segments.iter().filter_map(|s| s.vowel()).collect();
    out.extend(qualities.iter().map(|&v| Segment::Vowel(v)));
    if rng.chance(d.long) {
        for &v in &qualities {
            out.insert(Segment::Vowel(Vowel { long: true, ..v }));
        }
    }
    if rng.chance(d.nasal) {
        for &v in &qualities {
            let mid = matches!(v.height, Height::CloseMid | Height::Mid | Height::OpenMid);
            let gap = if mid { d.nasal_gap_mid } else { d.nasal_gap };
            if !rng.chance(gap) {
                out.insert(Segment::Vowel(Vowel { nasal: true, ..v }));
            }
        }
    }
}

/// Gives a language long partners for some of its consonants, if it is one
/// that has geminates.
#[must_use]
pub fn geminates(data: &PhonologyData, inventory: &Inventory, rng: &mut Stream) -> Inventory {
    let d = &data.geminates;
    let mut segs: Vec<Segment> = inventory.all().collect();
    if rng.chance(d.p) {
        for c in inventory.consonants.iter().filter_map(|s| s.consonant()) {
            let plain = c.airstream == Airstream::Pulmonic
                && c.secondary == Secondary::None
                && matches!(c.phonation, Phonation::Voiceless | Phonation::Voiced)
                && c.place.articulator() != Articulator::Guttural
                && !c.is_glide();
            let p = d.manner.get(&c.manner).copied();
            let long = plain
                && p.is_some_and(|p| rng.chance(p))
                && (!(c.manner.is_obstruent() && c.phonation == Phonation::Voiced)
                    || rng.chance(d.voiced_obstruent));
            let long_one = Segment::Consonant(Consonant { long: true, ..c });
            if long && long_one.is_valid() {
                segs.push(long_one);
            }
        }
    }
    Inventory::from_segments(segs)
}

/// How often a phoneme is used in building words: the product of its
/// feature factors from `data/phonology.toml` `[segment_frequency]`.
#[must_use]
pub fn frequency_weight(f: &SegmentFrequency, seg: Segment) -> u32 {
    let pct = |w: u32, p: u32| w.saturating_mul(p) / 100;
    let w = match seg {
        Segment::Vowel(v) => {
            let mut w = f.height.get(&v.height).copied().unwrap_or(10);
            if v.backness == super::segment::Backness::Front && v.rounded {
                w = pct(w, f.front_rounded);
            }
            if v.long {
                w = pct(w, f.long_vowel);
            }
            if v.nasal {
                w = pct(w, f.nasal_vowel);
            }
            w
        }
        Segment::Consonant(c) => {
            let mut w = f.manner.get(&c.manner).copied().unwrap_or(10);
            w = pct(
                w,
                f.articulator
                    .get(&c.place.articulator())
                    .copied()
                    .unwrap_or(100),
            );
            if matches!(
                c.place,
                Place::Uvular | Place::Retroflex | Place::LabialVelar
            ) {
                w = pct(w, f.rare_place);
            }
            if c.phonation != Phonation::Voiceless && c.manner.is_obstruent() {
                w = pct(w, f.voiced_obstruent);
            }
            if c.airstream != Airstream::Pulmonic {
                w = pct(w, f.non_pulmonic);
            }
            if c.secondary != Secondary::None {
                w = pct(w, f.secondary);
            }
            if c.long {
                w = pct(w, f.geminate);
            }
            w
        }
    };
    w.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    /// Generates inventories for many seeds and reports their sizes. The
    /// bounds are loose sanity limits; the target means are reported, not
    /// asserted (DESIGN.md: "Linguistic sanity checks ... reported, not failed").
    #[test]
    fn inventory_sizes_are_typologically_plausible() {
        let cat = Catalogue::load_default().expect("data loads");
        let n = 400u64;
        let mut consonants = Vec::new();
        let mut vowels = Vec::new();
        for seed in 0..n {
            let mut rng = Stream::new(Seed(seed), "phonology/inventory");
            let inv = generate(&cat.phonology, &mut rng);
            assert!(
                inv.consonants.len() >= 8,
                "seed {seed}: {:?}",
                inv.consonants
            );
            assert!(inv.consonants.len() <= 60, "seed {seed}");
            assert!(inv.vowels.len() >= 3, "seed {seed}");
            assert!(inv.all().all(Segment::is_valid));
            consonants.push(inv.consonants.len());
            vowels.push(
                inv.vowels
                    .iter()
                    .filter(|v| v.vowel().is_some_and(|v| !v.long && !v.nasal))
                    .count(),
            );
        }
        consonants.sort_unstable();
        vowels.sort_unstable();
        let median_c = consonants[consonants.len() / 2];
        let median_v = vowels[vowels.len() / 2];
        let within = consonants
            .iter()
            .filter(|&&c| (15..=30).contains(&c))
            .count();
        println!(
            "consonants: median {median_c}, {within}/{n} in 15..=30; vowel qualities: median {median_v}"
        );
        // WALS 1A: the average category is 19-25 consonants.
        assert!(
            (16..=26).contains(&median_c),
            "median consonant count {median_c}"
        );
        assert!(
            (5..=6).contains(&median_v),
            "median vowel quality count {median_v}"
        );
    }

    #[test]
    fn same_seed_same_inventory() {
        let cat = Catalogue::load_default().expect("data loads");
        let a = generate(&cat.phonology, &mut Stream::new(Seed(9), "x"));
        let b = generate(&cat.phonology, &mut Stream::new(Seed(9), "x"));
        assert_eq!(a, b);
    }
}
