//! Segments as bundles of articulatory features.
//!
//! The model follows the IPA chart's dimensions, the way most descriptive
//! grammars do, rather than SPE-style binary features. Binary features such
//! as `[±sonorant]` or `[±continuant]` are *derived* from it (see
//! [`Segment::binary`]), so rules can use the familiar notation while a
//! segment can never hold a contradictory feature combination.
//!
//! Not every combination of feature values is a pronounceable or attested
//! segment; [`Segment::is_valid`] says which ones the engine uses, and exactly
//! those have an IPA symbol (see `ipa.rs`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Place of articulation, front of the mouth to back.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Bilabial,
    Labiodental,
    Dental,
    Alveolar,
    Postalveolar,
    Retroflex,
    Palatal,
    Velar,
    /// Doubly articulated labial-velar, as in /w/ and /k͡p/.
    LabialVelar,
    Uvular,
    Pharyngeal,
    Glottal,
}

impl Place {
    /// Every place, front to back.
    pub const ALL: [Self; 12] = [
        Self::Bilabial,
        Self::Labiodental,
        Self::Dental,
        Self::Alveolar,
        Self::Postalveolar,
        Self::Retroflex,
        Self::Palatal,
        Self::Velar,
        Self::LabialVelar,
        Self::Uvular,
        Self::Pharyngeal,
        Self::Glottal,
    ];

    /// The active articulator (Halle 1995; Clements and Hume 1995).
    #[must_use]
    pub const fn articulator(self) -> Articulator {
        match self {
            Self::Bilabial | Self::Labiodental | Self::LabialVelar => Articulator::Labial,
            Self::Dental | Self::Alveolar | Self::Postalveolar | Self::Retroflex => {
                Articulator::Coronal
            }
            Self::Palatal | Self::Velar | Self::Uvular => Articulator::Dorsal,
            Self::Pharyngeal | Self::Glottal => Articulator::Guttural,
        }
    }

    /// English label, as used in chart headings.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Bilabial => "bilabial",
            Self::Labiodental => "labiodental",
            Self::Dental => "dental",
            Self::Alveolar => "alveolar",
            Self::Postalveolar => "postalveolar",
            Self::Retroflex => "retroflex",
            Self::Palatal => "palatal",
            Self::Velar => "velar",
            Self::LabialVelar => "labial-velar",
            Self::Uvular => "uvular",
            Self::Pharyngeal => "pharyngeal",
            Self::Glottal => "glottal",
        }
    }
}

/// Major articulator classes, for natural classes such as "coronals".
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Articulator {
    Labial,
    Coronal,
    Dorsal,
    /// Pharyngeal and laryngeal articulations.
    Guttural,
}

/// Manner of articulation. Laterality is a separate feature.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Manner {
    Stop,
    Affricate,
    Fricative,
    Nasal,
    Trill,
    Tap,
    Approximant,
}

impl Manner {
    /// Every manner, in chart row order.
    pub const ALL: [Self; 7] = [
        Self::Stop,
        Self::Affricate,
        Self::Fricative,
        Self::Nasal,
        Self::Trill,
        Self::Tap,
        Self::Approximant,
    ];

    /// Stops, affricates and fricatives.
    #[must_use]
    pub const fn is_obstruent(self) -> bool {
        matches!(self, Self::Stop | Self::Affricate | Self::Fricative)
    }

    /// English label, as used in chart rows.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Affricate => "affricate",
            Self::Fricative => "fricative",
            Self::Nasal => "nasal",
            Self::Trill => "trill",
            Self::Tap => "tap",
            Self::Approximant => "approximant",
        }
    }
}

/// Laryngeal setting.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Phonation {
    Voiceless,
    Voiced,
    /// Voiceless aspirated (spread glottis).
    Aspirated,
    /// Breathy voiced, "voiced aspirated" (as in Hindi /bʱ/).
    Breathy,
}

impl Phonation {
    /// Every phonation type.
    pub const ALL: [Self; 4] = [
        Self::Voiceless,
        Self::Voiced,
        Self::Aspirated,
        Self::Breathy,
    ];

    /// Whether the vocal folds vibrate.
    #[must_use]
    pub const fn is_voiced(self) -> bool {
        matches!(self, Self::Voiced | Self::Breathy)
    }
}

/// Airstream mechanism.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Airstream {
    Pulmonic,
    /// Glottalic egressive.
    Ejective,
    /// Glottalic ingressive.
    Implosive,
}

impl Airstream {
    /// Every airstream mechanism.
    pub const ALL: [Self; 3] = [Self::Pulmonic, Self::Ejective, Self::Implosive];
}

/// Secondary articulation.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Secondary {
    None,
    Labialized,
    Palatalized,
}

impl Secondary {
    /// Every secondary articulation.
    pub const ALL: [Self; 3] = [Self::None, Self::Labialized, Self::Palatalized];
}

/// A consonant's full feature specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Consonant {
    pub place: Place,
    pub manner: Manner,
    pub lateral: bool,
    pub phonation: Phonation,
    pub airstream: Airstream,
    pub secondary: Secondary,
    /// Geminate.
    pub long: bool,
}

/// Vowel height, seven IPA levels.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Height {
    Close,
    NearClose,
    CloseMid,
    Mid,
    OpenMid,
    NearOpen,
    Open,
}

impl Height {
    /// Every height, close to open.
    pub const ALL: [Self; 7] = [
        Self::Close,
        Self::NearClose,
        Self::CloseMid,
        Self::Mid,
        Self::OpenMid,
        Self::NearOpen,
        Self::Open,
    ];

    /// 0 (close) to 6 (open).
    #[must_use]
    pub const fn rank(self) -> u8 {
        self as u8
    }

    /// The height `rank` steps from close, if there is one.
    #[must_use]
    pub fn from_rank(rank: u8) -> Option<Self> {
        Self::ALL.get(usize::from(rank)).copied()
    }

    /// English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::NearClose => "near-close",
            Self::CloseMid => "close-mid",
            Self::Mid => "mid",
            Self::OpenMid => "open-mid",
            Self::NearOpen => "near-open",
            Self::Open => "open",
        }
    }
}

/// Vowel backness.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Backness {
    Front,
    Central,
    Back,
}

impl Backness {
    /// Every backness, front to back.
    pub const ALL: [Self; 3] = [Self::Front, Self::Central, Self::Back];

    /// English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Front => "front",
            Self::Central => "central",
            Self::Back => "back",
        }
    }
}

/// A vowel's full feature specification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Vowel {
    pub height: Height,
    pub backness: Backness,
    pub rounded: bool,
    pub nasal: bool,
    pub long: bool,
}

/// One segment: a consonant or a vowel, fully specified.
///
/// Serialized as its IPA string; see `ipa.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Segment {
    Consonant(Consonant),
    Vowel(Vowel),
}

/// The binary (SPE-style) features a rule can mention. Each is derived from
/// the articulatory specification.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Binary {
    Syllabic,
    Consonantal,
    Sonorant,
    Continuant,
    DelayedRelease,
    Nasal,
    Lateral,
    /// Sibilants: alveolar, postalveolar and retroflex fricatives/affricates.
    Strident,
    Voice,
    SpreadGlottis,
    ConstrictedGlottis,
    Labial,
    Coronal,
    Dorsal,
    Round,
    High,
    Low,
    Front,
    Back,
    Long,
}

impl Binary {
    /// Every binary feature, in the order they print.
    pub const ALL: [Self; 20] = [
        Self::Syllabic,
        Self::Consonantal,
        Self::Sonorant,
        Self::Continuant,
        Self::DelayedRelease,
        Self::Nasal,
        Self::Lateral,
        Self::Strident,
        Self::Voice,
        Self::SpreadGlottis,
        Self::ConstrictedGlottis,
        Self::Labial,
        Self::Coronal,
        Self::Dorsal,
        Self::Round,
        Self::High,
        Self::Low,
        Self::Front,
        Self::Back,
        Self::Long,
    ];

    /// The name used in rule notation, as in `[+voice]`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Syllabic => "syllabic",
            Self::Consonantal => "consonantal",
            Self::Sonorant => "sonorant",
            Self::Continuant => "continuant",
            Self::DelayedRelease => "delrel",
            Self::Nasal => "nasal",
            Self::Lateral => "lateral",
            Self::Strident => "strident",
            Self::Voice => "voice",
            Self::SpreadGlottis => "spread",
            Self::ConstrictedGlottis => "constricted",
            Self::Labial => "labial",
            Self::Coronal => "coronal",
            Self::Dorsal => "dorsal",
            Self::Round => "round",
            Self::High => "high",
            Self::Low => "low",
            Self::Front => "front",
            Self::Back => "back",
            Self::Long => "long",
        }
    }

    /// Looks up a feature by its rule-notation name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// Sonority classes, least to most sonorous (after Clements 1990 and
/// Parker 2002, collapsed to the distinctions phonotactics here relies on).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Sonority {
    Stop = 1,
    Affricate = 2,
    Fricative = 3,
    Nasal = 4,
    Liquid = 5,
    Glide = 6,
    Vowel = 7,
}

impl Sonority {
    /// The numeric level, 1 (stops) to 7 (vowels).
    #[must_use]
    pub const fn level(self) -> u8 {
        self as u8
    }
}

impl Consonant {
    /// A plain voiceless pulmonic consonant, short and with no secondary
    /// articulation; a starting point for building others.
    #[must_use]
    pub const fn plain(place: Place, manner: Manner) -> Self {
        Self {
            place,
            manner,
            lateral: false,
            phonation: if matches!(
                manner,
                Manner::Nasal | Manner::Trill | Manner::Tap | Manner::Approximant
            ) {
                Phonation::Voiced
            } else {
                Phonation::Voiceless
            },
            airstream: Airstream::Pulmonic,
            secondary: Secondary::None,
            long: false,
        }
    }

    /// The same consonant with a different phonation.
    #[must_use]
    pub const fn with_phonation(mut self, phonation: Phonation) -> Self {
        self.phonation = phonation;
        self
    }

    /// The same consonant made lateral.
    #[must_use]
    pub const fn lateral(mut self) -> Self {
        self.lateral = true;
        self
    }

    /// The same consonant with a different airstream.
    #[must_use]
    pub const fn with_airstream(mut self, airstream: Airstream) -> Self {
        self.airstream = airstream;
        self
    }

    /// The same consonant with a secondary articulation.
    #[must_use]
    pub const fn with_secondary(mut self, secondary: Secondary) -> Self {
        self.secondary = secondary;
        self
    }

    /// Glides are the non-lateral approximants at palatal, velar and
    /// labial-velar places: /j ɰ w/.
    #[must_use]
    pub const fn is_glide(self) -> bool {
        matches!(self.manner, Manner::Approximant)
            && !self.lateral
            && matches!(
                self.place,
                Place::Palatal | Place::Velar | Place::LabialVelar
            )
    }

    /// Sibilant fricatives and affricates.
    #[must_use]
    pub const fn is_sibilant(self) -> bool {
        matches!(self.manner, Manner::Fricative | Manner::Affricate)
            && !self.lateral
            && matches!(
                self.place,
                Place::Alveolar | Place::Postalveolar | Place::Retroflex
            )
    }

    /// Liquids: laterals and rhotics (trills, taps, /ɹ ɻ/).
    #[must_use]
    pub const fn is_liquid(self) -> bool {
        match self.manner {
            Manner::Trill | Manner::Tap => true,
            Manner::Approximant => self.lateral || !self.is_glide(),
            _ => false,
        }
    }
}

impl Vowel {
    /// A short oral vowel.
    #[must_use]
    pub const fn new(height: Height, backness: Backness, rounded: bool) -> Self {
        Self {
            height,
            backness,
            rounded,
            nasal: false,
            long: false,
        }
    }

    /// The same vowel, short and oral: its quality alone.
    #[must_use]
    pub const fn quality(self) -> Self {
        Self::new(self.height, self.backness, self.rounded)
    }
}

impl Segment {
    /// Whether this segment is a vowel.
    #[must_use]
    pub const fn is_vowel(self) -> bool {
        matches!(self, Self::Vowel(_))
    }

    /// The consonant, if this is one.
    #[must_use]
    pub const fn consonant(self) -> Option<Consonant> {
        match self {
            Self::Consonant(c) => Some(c),
            Self::Vowel(_) => None,
        }
    }

    /// The vowel, if this is one.
    #[must_use]
    pub const fn vowel(self) -> Option<Vowel> {
        match self {
            Self::Vowel(v) => Some(v),
            Self::Consonant(_) => None,
        }
    }

    /// The segment's sonority class.
    #[must_use]
    pub const fn sonority(self) -> Sonority {
        match self {
            Self::Vowel(_) => Sonority::Vowel,
            Self::Consonant(c) => match c.manner {
                Manner::Stop => Sonority::Stop,
                Manner::Affricate => Sonority::Affricate,
                Manner::Fricative => Sonority::Fricative,
                Manner::Nasal => Sonority::Nasal,
                Manner::Trill | Manner::Tap => Sonority::Liquid,
                Manner::Approximant => {
                    if c.is_glide() {
                        Sonority::Glide
                    } else {
                        Sonority::Liquid
                    }
                }
            },
        }
    }

    /// The value of a binary feature for this segment.
    #[must_use]
    pub fn binary(self, feature: Binary) -> bool {
        match self {
            Self::Consonant(c) => consonant_binary(c, feature),
            Self::Vowel(v) => vowel_binary(v, feature),
        }
    }

    /// A number of its own for each segment, for tables by segment. It is not
    /// for the record: another version may number them otherwise.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::Consonant(c) => {
                let code = c.place as u16;
                let code = code << 3 | c.manner as u16;
                let code = code << 1 | c.lateral as u16;
                let code = code << 2 | c.phonation as u16;
                let code = code << 2 | c.airstream as u16;
                let code = code << 2 | c.secondary as u16;
                code << 1 | c.long as u16
            }
            Self::Vowel(v) => {
                let code = v.height as u16;
                let code = code << 2 | v.backness as u16;
                let code = code << 1 | v.rounded as u16;
                let code = code << 1 | v.nasal as u16;
                1 << 15 | code << 1 | v.long as u16
            }
        }
    }

    /// Whether the engine uses this combination of features. Exactly the
    /// valid segments have an IPA symbol.
    #[must_use]
    pub fn is_valid(self) -> bool {
        match self {
            Self::Vowel(v) => crate::phonology::ipa::vowel_base(v).is_some(),
            Self::Consonant(c) => consonant_is_valid(c),
        }
    }
}

fn consonant_binary(c: Consonant, feature: Binary) -> bool {
    let art = c.place.articulator();
    match feature {
        Binary::Syllabic | Binary::Low | Binary::Front => {
            // Palatalized consonants count as [+front] secondary-wise only in
            // rules about vowels; consonants are [-front] here.
            false
        }
        Binary::Consonantal => !(c.is_glide() || art == Articulator::Guttural),
        Binary::Sonorant => !c.manner.is_obstruent(),
        Binary::Continuant => matches!(
            c.manner,
            Manner::Fricative | Manner::Trill | Manner::Approximant | Manner::Tap
        ),
        Binary::DelayedRelease => c.manner == Manner::Affricate,
        Binary::Nasal => c.manner == Manner::Nasal,
        Binary::Lateral => c.lateral,
        Binary::Strident => {
            c.is_sibilant() || c.place == Place::Labiodental && c.manner.is_obstruent()
        }
        Binary::Voice => c.phonation.is_voiced(),
        Binary::SpreadGlottis => {
            matches!(c.phonation, Phonation::Aspirated | Phonation::Breathy)
                || (c.place == Place::Glottal && c.manner == Manner::Fricative)
        }
        Binary::ConstrictedGlottis => {
            c.airstream != Airstream::Pulmonic
                || (c.place == Place::Glottal && c.manner == Manner::Stop)
        }
        Binary::Labial => art == Articulator::Labial || c.secondary == Secondary::Labialized,
        Binary::Coronal => art == Articulator::Coronal,
        Binary::Dorsal => art == Articulator::Dorsal || c.place == Place::LabialVelar,
        Binary::Round => c.secondary == Secondary::Labialized || c.place == Place::LabialVelar,
        Binary::High => {
            matches!(c.place, Place::Palatal | Place::Velar | Place::LabialVelar)
                || c.secondary == Secondary::Palatalized
        }
        Binary::Back => matches!(c.place, Place::Velar | Place::Uvular | Place::LabialVelar),
        Binary::Long => c.long,
    }
}

fn vowel_binary(v: Vowel, feature: Binary) -> bool {
    match feature {
        Binary::Syllabic | Binary::Sonorant | Binary::Continuant | Binary::Voice => true,
        Binary::Consonantal
        | Binary::DelayedRelease
        | Binary::Lateral
        | Binary::Strident
        | Binary::SpreadGlottis
        | Binary::ConstrictedGlottis
        | Binary::Coronal => false,
        Binary::Nasal => v.nasal,
        Binary::Labial | Binary::Round => v.rounded,
        Binary::Dorsal => true,
        Binary::High => v.height <= Height::NearClose,
        Binary::Low => v.height >= Height::NearOpen,
        Binary::Front => v.backness == Backness::Front,
        Binary::Back => v.backness == Backness::Back,
        Binary::Long => v.long,
    }
}

fn consonant_is_valid(c: Consonant) -> bool {
    let sonorant = !c.manner.is_obstruent();
    // Sonorants are modally voiced and pulmonic.
    if sonorant && (c.phonation != Phonation::Voiced || c.airstream != Airstream::Pulmonic) {
        return false;
    }
    match c.airstream {
        Airstream::Pulmonic => {}
        // Ejectives: voiceless stops, affricates and fricatives, no glottals.
        Airstream::Ejective => {
            if c.phonation != Phonation::Voiceless || c.place.articulator() == Articulator::Guttural
            {
                return false;
            }
        }
        // Implosives: voiced stops at the places the IPA has letters for.
        Airstream::Implosive => {
            if c.manner != Manner::Stop
                || c.phonation != Phonation::Voiced
                || c.lateral
                || !matches!(
                    c.place,
                    Place::Bilabial
                        | Place::Alveolar
                        | Place::Palatal
                        | Place::Velar
                        | Place::Uvular
                )
            {
                return false;
            }
        }
    }
    // Aspiration and breathy voice only on stops and affricates.
    if matches!(c.phonation, Phonation::Aspirated | Phonation::Breathy)
        && !matches!(c.manner, Manner::Stop | Manner::Affricate)
    {
        return false;
    }
    // Secondary articulation only where it is a distinct, attested series:
    // not on glottals, glides, or segments already at that place.
    match c.secondary {
        Secondary::None => {}
        Secondary::Labialized => {
            if c.place.articulator() == Articulator::Labial
                || c.place == Place::Glottal
                || c.is_glide()
            {
                return false;
            }
        }
        Secondary::Palatalized => {
            if matches!(c.place, Place::Palatal | Place::Glottal | Place::Pharyngeal)
                || c.is_glide()
            {
                return false;
            }
        }
    }
    // No laryngeal contrasts on the laryngeals themselves.
    if c.place.articulator() == Articulator::Guttural
        && (c.phonation != Phonation::Voiceless && c.phonation != Phonation::Voiced)
    {
        return false;
    }
    crate::phonology::ipa::render(Segment::Consonant(c)).is_some()
}

/// Whether a segment is a long consonant.
#[must_use]
pub fn is_geminate(seg: Segment) -> bool {
    seg.consonant().is_some_and(|c| c.long)
}

/// How unlike two sounds are, for giving one the other's letter or putting
/// it in the other's place in a loanword. Vowels and consonants are further apart than any two of either.
#[must_use]
pub fn distance(a: Segment, b: Segment) -> u32 {
    match (a, b) {
        (Segment::Vowel(a), Segment::Vowel(b)) => {
            u32::from(a.height.rank().abs_diff(b.height.rank()))
                + 2 * (a.backness as u32).abs_diff(b.backness as u32)
                + u32::from(a.rounded != b.rounded)
                + u32::from(a.long != b.long)
                + u32::from(a.nasal != b.nasal)
        }
        (Segment::Consonant(a), Segment::Consonant(b)) => {
            let at = |p: Place| Place::ALL.iter().position(|x| *x == p).unwrap_or(0);
            let place = u32::try_from(at(a.place).abs_diff(at(b.place))).unwrap_or(0);
            place.min(4)
                + 3 * u32::from(a.manner != b.manner)
                + 2 * u32::from(a.lateral != b.lateral)
                + u32::from(a.phonation != b.phonation)
                + u32::from(a.airstream != b.airstream)
                + u32::from(a.secondary != b.secondary)
                + u32::from(a.long != b.long)
        }
        _ => 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_segment_has_a_code_of_its_own() {
        let all = &crate::phonology::ipa::ALL_SEGMENTS;
        let codes: std::collections::BTreeSet<u16> = all.iter().map(|s| s.code()).collect();
        assert_eq!(codes.len(), all.len());
    }

    #[test]
    fn derived_features_of_familiar_segments() {
        let t = Segment::Consonant(Consonant::plain(Place::Alveolar, Manner::Stop));
        let s = Segment::Consonant(Consonant::plain(Place::Alveolar, Manner::Fricative));
        let w = Segment::Consonant(Consonant::plain(Place::LabialVelar, Manner::Approximant));
        let l =
            Segment::Consonant(Consonant::plain(Place::Alveolar, Manner::Approximant).lateral());
        let i = Segment::Vowel(Vowel::new(Height::Close, Backness::Front, false));
        assert!(!t.binary(Binary::Continuant) && !t.binary(Binary::Voice));
        assert!(s.binary(Binary::Strident) && s.binary(Binary::Continuant));
        assert!(!w.binary(Binary::Consonantal) && w.binary(Binary::Round));
        assert_eq!(w.sonority(), Sonority::Glide);
        assert_eq!(l.sonority(), Sonority::Liquid);
        assert!(i.binary(Binary::High) && i.binary(Binary::Front) && i.binary(Binary::Syllabic));
    }

    #[test]
    fn validity_rules_out_impossible_combinations() {
        let n = Consonant::plain(Place::Alveolar, Manner::Nasal);
        assert!(Segment::Consonant(n).is_valid());
        assert!(!Segment::Consonant(n.with_phonation(Phonation::Voiceless)).is_valid());
        let k = Consonant::plain(Place::Velar, Manner::Stop);
        assert!(Segment::Consonant(k.with_airstream(Airstream::Ejective)).is_valid());
        assert!(
            !Segment::Consonant(
                k.with_airstream(Airstream::Ejective)
                    .with_phonation(Phonation::Voiced)
            )
            .is_valid()
        );
        let f = Consonant::plain(Place::Labiodental, Manner::Fricative);
        assert!(!Segment::Consonant(f.with_phonation(Phonation::Aspirated)).is_valid());
        // No postalveolar stop symbol in the IPA.
        assert!(
            !Segment::Consonant(Consonant::plain(Place::Postalveolar, Manner::Stop)).is_valid()
        );
    }
}
