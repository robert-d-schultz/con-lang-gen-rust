//! The typed contents of `data/phonology.toml`. See that file for what each
//! value means and where it comes from.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::segment::{Articulator, Height, Manner, Place, Segment};
use crate::rng::Probability;

/// Everything in `data/phonology.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhonologyData {
    pub stops: StopData,
    pub affricates: AffricateData,
    pub fricatives: FricativeData,
    pub nasals: NasalData,
    pub liquids: LiquidData,
    pub glides: GlideData,
    pub geminates: GeminateData,
    pub vowels: VowelData,
    pub harmony: HarmonyData,
    pub vowel_space: VowelSpaceData,
    pub syllables: SyllableData,
    pub prosody: ProsodyData,
    pub words: WordData,
    pub segment_frequency: SegmentFrequency,
}

/// How roots are shaped.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WordData {
    pub syllables_simple: [u32; 4],
    pub syllables_moderate: [u32; 4],
    pub syllables_complex: [u32; 4],
    pub frequency_bias: [[u32; 4]; 5],
    pub initial_vowel: Probability,
    pub medial_hiatus: Probability,
    pub complex_onset: Probability,
    pub coda: Probability,
    pub complex_coda: Probability,
    pub homophone_retries: u32,
}

/// Feature factors for how often a phoneme is used in words.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentFrequency {
    pub manner: BTreeMap<Manner, u32>,
    pub articulator: BTreeMap<Articulator, u32>,
    pub rare_place: u32,
    pub voiced_obstruent: u32,
    pub non_pulmonic: u32,
    pub secondary: u32,
    pub height: BTreeMap<Height, u32>,
    pub front_rounded: u32,
    pub long_vowel: u32,
    pub geminate: u32,
    pub nasal_vowel: u32,
}

/// A place with its probability of being used.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceChance {
    pub place: Place,
    pub p: Probability,
}

/// A segment type at a place, whose probability can depend on the stops.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionalPlace {
    pub place: Place,
    #[serde(default)]
    pub lateral: bool,
    pub p: Probability,
    /// If the stops include this place, use `p_when` instead of `p`.
    #[serde(default)]
    pub when_stop: Option<Place>,
    #[serde(default)]
    pub p_when: Option<Probability>,
}

impl ConditionalPlace {
    /// The probability that applies, given the stop places present.
    #[must_use]
    pub fn probability(&self, stop_places: &[Place]) -> Probability {
        match (self.when_stop, self.p_when) {
            (Some(place), Some(p)) if stop_places.contains(&place) => p,
            _ => self.p,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopData {
    pub extra_places: Vec<PlaceChance>,
    pub glottal_stop: Probability,
    pub voiced: Probability,
    pub aspirated: Probability,
    pub breathy_given_voiced_and_aspirated: Probability,
    pub ejective: Probability,
    pub implosive: Probability,
    pub implosive_places: Vec<Place>,
    pub series_gap: Probability,
    pub missing_p: Probability,
    pub missing_g_given_voiced: Probability,
    pub labialized_dorsals: Probability,
    pub palatalized_series: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AffricateData {
    pub items: Vec<ConditionalPlace>,
    pub voiced_given_voiced_stops: Probability,
    pub aspirated_given_aspirated_stops: Probability,
    pub ejective_given_ejective_stops: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FricativeData {
    pub items: Vec<ConditionalPlace>,
    pub voiced_given_voiced_stops: Probability,
    pub voiced_otherwise: Probability,
    pub voiced_partner: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NasalData {
    pub items: Vec<ConditionalPlace>,
}

/// A weighted list of segments, such as one liquid system.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SegmentSystem {
    pub segments: Vec<Segment>,
    pub weight: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiquidData {
    pub systems: Vec<SegmentSystem>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlideData {
    pub palatal: Probability,
    pub labial_velar: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeminateData {
    pub p: Probability,
    pub manner: BTreeMap<Manner, Probability>,
    pub voiced_obstruent: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VowelData {
    pub systems: Vec<SegmentSystem>,
    pub long: Probability,
    pub nasal: Probability,
    pub nasal_gap: Probability,
    pub nasal_gap_mid: Probability,
}

/// One weighted option of an enum-valued choice.
#[derive(Clone, Debug, Deserialize)]
pub struct Weighted<T> {
    #[serde(
        alias = "kind",
        alias = "system",
        alias = "rule",
        alias = "rise",
        alias = "from"
    )]
    pub value: T,
    pub weight: u32,
}

/// Syllable complexity class (WALS 12A).
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Complexity {
    /// (C)V.
    Simple,
    /// (C)(C)V(C), with a liquid or glide as second onset consonant.
    Moderate,
    /// Larger onsets and codas.
    Complex,
}

/// Which consonants may close a syllable.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum CodaClass {
    Any,
    Sonorants,
    Nasals,
    ObstruentsAndNasals,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyllableData {
    pub complexity: Vec<Weighted<Complexity>>,
    pub onset_required: Probability,
    pub codas: Vec<Weighted<CodaClass>>,
    pub min_onset_rise: Vec<Weighted<u8>>,
    pub s_clusters_given_complex: Probability,
    pub onset_cluster_share: Probability,
    pub coda_cluster_share: Probability,
    pub hiatus: Probability,
    pub epenthetic: Vec<Segment>,
}

/// A tone system type.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ToneSystem {
    None,
    /// High and low.
    TwoLevel,
    /// High, mid and low.
    ThreeLevel,
    /// Three levels plus rising and falling contours.
    /// At least one contour tone.
    Contour,
}

/// Where stress falls.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum StressRule {
    Initial,
    Second,
    Penultimate,
    Final,
    Antepenultimate,
    /// Latin-type: the penult if heavy, else the antepenult (Hayes 1995).
    WeightSensitive,
    /// Not predictable: marked in each word.
    Lexical,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProsodyData {
    pub tone: Vec<Weighted<ToneSystem>>,
    pub stress: Vec<Weighted<StressRule>>,
    pub stressless_if_tonal: Probability,
    pub rhythm: RhythmData,
}

/// Where the count of alternate syllables begins.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RhythmOrigin {
    /// The main stress, both ways.
    Main,
    /// The first syllable.
    Start,
    /// The last syllable, or the last but one where the last never counts.
    End,
}

/// How often secondary stress occurs, and how it changes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RhythmData {
    pub p: Probability,
    pub from: Vec<Weighted<RhythmOrigin>>,
    pub spares_final: Probability,
    pub min_words: usize,
    pub arises: Probability,
    pub lost: Probability,
    pub shifts: Probability,
}

/// Draws one value from a weighted list.
pub fn pick<T: Copy>(rng: &mut crate::rng::Stream, options: &[Weighted<T>]) -> Option<T> {
    rng.choose_weighted(options, |o| o.weight).map(|o| o.value)
}

/// How vowel means are placed on the chart and turned into formants.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VowelSpaceData {
    pub chart_width: i64,
    pub chart_slant: i64,
    pub chart_height: i64,
    pub f1_close: i64,
    pub f1_open: i64,
    pub f2_front_close: i64,
    pub f2_front_open: i64,
    pub f2_back_close: i64,
    pub f2_back_open: i64,
    pub f2_rounding: i64,
    pub dispersion_strength: i64,
    pub dispersion_anchor: i64,
    pub dispersion_rounding_distance: i64,
    pub dispersion_steps: u32,
    pub jitter: u32,
    pub f1_spread: i64,
    pub f2_spread: i64,
    pub spread_jitter: u32,
}

/// What the two vowels of a pair differ in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HarmonyFeature {
    /// Front against back.
    Backness,
    /// Unrounded against rounded.
    Rounding,
    /// Advanced against retracted tongue root.
    TongueRoot,
}

/// One of the two sets of vowels.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    First,
    Second,
}

impl Side {
    /// The other set.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// A harmony system in the catalogue.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonySystem {
    pub feature: HarmonyFeature,
    /// Short oral vowels; long and nasal ones go with them.
    pub pairs: Vec<[Segment; 2]>,
    #[serde(default)]
    pub forbids: Vec<Segment>,
    pub default: Side,
    pub weight: u32,
}

/// How often harmony occurs, and which kinds there are.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonyData {
    pub p: Probability,
    pub systems: Vec<HarmonySystem>,
}
