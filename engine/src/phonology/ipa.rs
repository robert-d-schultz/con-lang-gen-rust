//! IPA rendering and parsing of segments.
//!
//! Rendering is injective over valid segments, so the record can store
//! segments (and whole words) as IPA strings and read them back exactly.
//! Symbol order within a segment is fixed: base letter(s), then one of
//! `ʷ ʲ`, then one of `ʼ ʰ ʱ`, then `ː` for length. Vowels: base, then the
//! nasal tilde, then `ː`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::segment::{
    Airstream, Articulator, Backness, Consonant, Height, Manner, Phonation, Place, Secondary,
    Segment, Vowel,
};

// Affricates and doubly articulated stops use the tie bar U+0361 and dental
// stops the bridge U+032A, both written inline in the tables below.
const NASAL_TILDE: char = '\u{0303}';
const LONG: char = 'ː';

/// The base letter(s) for a pulmonic consonant, voiceless or voiced.
#[must_use]
pub fn consonant_base(
    place: Place,
    manner: Manner,
    lateral: bool,
    voiced: bool,
) -> Option<&'static str> {
    use Manner as M;
    use Place as P;
    let pair: (&str, &str) = match (manner, lateral, place) {
        (M::Stop, false, P::Bilabial) => ("p", "b"),
        (M::Stop, false, P::Dental) => ("t̪", "d̪"),
        (M::Stop, false, P::Alveolar) => ("t", "d"),
        (M::Stop, false, P::Retroflex) => ("ʈ", "ɖ"),
        (M::Stop, false, P::Palatal) => ("c", "ɟ"),
        (M::Stop, false, P::Velar) => ("k", "ɡ"),
        (M::Stop, false, P::LabialVelar) => ("k͡p", "ɡ͡b"),
        (M::Stop, false, P::Uvular) => ("q", "ɢ"),
        (M::Stop, false, P::Glottal) => ("ʔ", ""),
        (M::Affricate, false, P::Labiodental) => ("p͡f", "b͡v"),
        (M::Affricate, false, P::Dental) => ("t̪͡θ", "d̪͡ð"),
        (M::Affricate, false, P::Alveolar) => ("t͡s", "d͡z"),
        (M::Affricate, false, P::Postalveolar) => ("t͡ʃ", "d͡ʒ"),
        (M::Affricate, false, P::Retroflex) => ("ʈ͡ʂ", "ɖ͡ʐ"),
        (M::Affricate, false, P::Palatal) => ("c͡ç", "ɟ͡ʝ"),
        (M::Affricate, false, P::Velar) => ("k͡x", "ɡ͡ɣ"),
        (M::Affricate, false, P::Uvular) => ("q͡χ", "ɢ͡ʁ"),
        (M::Affricate, true, P::Alveolar) => ("t͡ɬ", "d͡ɮ"),
        (M::Fricative, false, P::Bilabial) => ("ɸ", "β"),
        (M::Fricative, false, P::Labiodental) => ("f", "v"),
        (M::Fricative, false, P::Dental) => ("θ", "ð"),
        (M::Fricative, false, P::Alveolar) => ("s", "z"),
        (M::Fricative, false, P::Postalveolar) => ("ʃ", "ʒ"),
        (M::Fricative, false, P::Retroflex) => ("ʂ", "ʐ"),
        (M::Fricative, false, P::Palatal) => ("ç", "ʝ"),
        (M::Fricative, false, P::Velar) => ("x", "ɣ"),
        (M::Fricative, false, P::LabialVelar) => ("ʍ", ""),
        (M::Fricative, false, P::Uvular) => ("χ", "ʁ"),
        (M::Fricative, false, P::Pharyngeal) => ("ħ", "ʕ"),
        (M::Fricative, false, P::Glottal) => ("h", "ɦ"),
        (M::Fricative, true, P::Alveolar) => ("ɬ", "ɮ"),
        (M::Nasal, false, P::Bilabial) => ("", "m"),
        (M::Nasal, false, P::Labiodental) => ("", "ɱ"),
        (M::Nasal, false, P::Dental) => ("", "n̪"),
        (M::Nasal, false, P::Alveolar) => ("", "n"),
        (M::Nasal, false, P::Retroflex) => ("", "ɳ"),
        (M::Nasal, false, P::Palatal) => ("", "ɲ"),
        (M::Nasal, false, P::Velar) => ("", "ŋ"),
        (M::Nasal, false, P::LabialVelar) => ("", "ŋ͡m"),
        (M::Nasal, false, P::Uvular) => ("", "ɴ"),
        (M::Trill, false, P::Bilabial) => ("", "ʙ"),
        (M::Trill, false, P::Alveolar) => ("", "r"),
        (M::Trill, false, P::Uvular) => ("", "ʀ"),
        (M::Tap, false, P::Alveolar) => ("", "ɾ"),
        (M::Tap, false, P::Retroflex) => ("", "ɽ"),
        (M::Tap, true, P::Alveolar) => ("", "ɺ"),
        (M::Approximant, false, P::Labiodental) => ("", "ʋ"),
        (M::Approximant, false, P::Alveolar) => ("", "ɹ"),
        (M::Approximant, false, P::Retroflex) => ("", "ɻ"),
        (M::Approximant, false, P::Palatal) => ("", "j"),
        (M::Approximant, false, P::Velar) => ("", "ɰ"),
        (M::Approximant, false, P::LabialVelar) => ("", "w"),
        (M::Approximant, true, P::Alveolar) => ("", "l"),
        (M::Approximant, true, P::Retroflex) => ("", "ɭ"),
        (M::Approximant, true, P::Palatal) => ("", "ʎ"),
        (M::Approximant, true, P::Velar) => ("", "ʟ"),
        _ => return None,
    };
    let s = if voiced { pair.1 } else { pair.0 };
    (!s.is_empty()).then_some(s)
}

/// The implosive letter at a place, if the IPA has one.
fn implosive_base(place: Place) -> Option<&'static str> {
    match place {
        Place::Bilabial => Some("ɓ"),
        Place::Alveolar => Some("ɗ"),
        Place::Palatal => Some("ʄ"),
        Place::Velar => Some("ɠ"),
        Place::Uvular => Some("ʛ"),
        _ => None,
    }
}

/// The base letter for a vowel quality (ignoring nasality and length).
#[must_use]
pub fn vowel_base(v: Vowel) -> Option<&'static str> {
    use Backness as B;
    use Height as H;
    let s = match (v.height, v.backness, v.rounded) {
        (H::Close, B::Front, false) => "i",
        (H::Close, B::Front, true) => "y",
        (H::Close, B::Central, false) => "ɨ",
        (H::Close, B::Central, true) => "ʉ",
        (H::Close, B::Back, false) => "ɯ",
        (H::Close, B::Back, true) => "u",
        (H::NearClose, B::Front, false) => "ɪ",
        (H::NearClose, B::Front, true) => "ʏ",
        (H::NearClose, B::Back, true) => "ʊ",
        (H::CloseMid, B::Front, false) => "e",
        (H::CloseMid, B::Front, true) => "ø",
        (H::CloseMid, B::Central, false) => "ɘ",
        (H::CloseMid, B::Central, true) => "ɵ",
        (H::CloseMid, B::Back, false) => "ɤ",
        (H::CloseMid, B::Back, true) => "o",
        (H::Mid, B::Central, false) => "ə",
        (H::OpenMid, B::Front, false) => "ɛ",
        (H::OpenMid, B::Front, true) => "œ",
        (H::OpenMid, B::Central, false) => "ɜ",
        (H::OpenMid, B::Central, true) => "ɞ",
        (H::OpenMid, B::Back, false) => "ʌ",
        (H::OpenMid, B::Back, true) => "ɔ",
        (H::NearOpen, B::Front, false) => "æ",
        (H::NearOpen, B::Central, false) => "ɐ",
        // `a` is the open *central* vowel here, as in most grammars; the
        // strict-IPA open front unrounded vowel is not modelled (use æ).
        (H::Open, B::Central, false) => "a",
        (H::Open, B::Front, true) => "ɶ",
        (H::Open, B::Back, false) => "ɑ",
        (H::Open, B::Back, true) => "ɒ",
        _ => return None,
    };
    Some(s)
}

/// The IPA for a segment, or `None` if the IPA has no way to write it with
/// the symbols used here. Validity constraints beyond spelling are checked
/// by `Segment::is_valid`, which calls this.
#[must_use]
pub fn render(seg: Segment) -> Option<String> {
    match seg {
        Segment::Vowel(v) => {
            let mut s = String::from(vowel_base(v)?);
            if v.nasal {
                s.push(NASAL_TILDE);
            }
            if v.long {
                s.push(LONG);
            }
            Some(s)
        }
        Segment::Consonant(c) => {
            let base = if c.airstream == Airstream::Implosive {
                implosive_base(c.place)?
            } else {
                consonant_base(c.place, c.manner, c.lateral, c.phonation.is_voiced())?
            };
            let mut s = String::from(base);
            match c.secondary {
                Secondary::None => {}
                Secondary::Labialized => s.push('ʷ'),
                Secondary::Palatalized => s.push('ʲ'),
            }
            match (c.airstream, c.phonation) {
                (Airstream::Ejective, _) => s.push('ʼ'),
                (_, Phonation::Aspirated) => s.push('ʰ'),
                (_, Phonation::Breathy) => s.push('ʱ'),
                _ => {}
            }
            if c.long {
                s.push(LONG);
            }
            Some(s)
        }
    }
}

impl Segment {
    /// Whether the engine uses this combination of features. Exactly the
    /// valid segments have an IPA symbol.
    #[must_use]
    pub fn is_valid(self) -> bool {
        match self {
            Self::Vowel(v) => vowel_base(v).is_some(),
            Self::Consonant(c) => consonant_is_valid(c),
        }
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
    render(Segment::Consonant(c)).is_some()
}

/// Every valid segment, enumerated over the whole feature space.
pub static ALL_SEGMENTS: LazyLock<Vec<Segment>> = LazyLock::new(|| {
    let mut out = Vec::new();
    for place in Place::ALL {
        for manner in Manner::ALL {
            for lateral in [false, true] {
                for phonation in Phonation::ALL {
                    for airstream in Airstream::ALL {
                        for secondary in Secondary::ALL {
                            for long in [false, true] {
                                let seg = Segment::Consonant(Consonant {
                                    place,
                                    manner,
                                    lateral,
                                    phonation,
                                    airstream,
                                    secondary,
                                    long,
                                });
                                if seg.is_valid() {
                                    out.push(seg);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for height in Height::ALL {
        for backness in Backness::ALL {
            for rounded in [false, true] {
                for nasal in [false, true] {
                    for long in [false, true] {
                        let seg = Segment::Vowel(Vowel {
                            height,
                            backness,
                            rounded,
                            nasal,
                            long,
                        });
                        if seg.is_valid() {
                            out.push(seg);
                        }
                    }
                }
            }
        }
    }
    out
});

/// IPA string to segment, for every valid segment.
static BY_SYMBOL: LazyLock<BTreeMap<String, Segment>> = LazyLock::new(|| {
    ALL_SEGMENTS
        .iter()
        .filter_map(|&seg| render(seg).map(|s| (s, seg)))
        .collect()
});

/// The longest symbol, in chars, so tokenizing can bound its lookahead.
static MAX_SYMBOL_CHARS: LazyLock<usize> = LazyLock::new(|| {
    BY_SYMBOL
        .keys()
        .map(|k| k.chars().count())
        .max()
        .unwrap_or(1)
});

/// An IPA string the engine cannot read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IpaError {
    #[error("unknown IPA symbol at {position} in {input:?}")]
    UnknownSymbol { input: String, position: usize },
}

/// Decomposes the precomposed nasal vowels (ã ẽ ĩ õ ũ ỹ) that keyboards
/// produce into base letter + combining tilde, the canonical form.
fn decompose(s: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let base = match c {
            '\u{00E3}' => Some('a'),
            '\u{1EBD}' => Some('e'),
            '\u{0129}' => Some('i'),
            '\u{00F5}' => Some('o'),
            '\u{0169}' => Some('u'),
            '\u{1EF9}' => Some('y'),
            _ => None,
        };
        match base {
            Some(b) => out.extend([b, NASAL_TILDE]),
            None => out.push(c),
        }
    }
    out
}

/// Parses exactly one segment.
pub fn parse_segment(s: &str) -> Result<Segment, IpaError> {
    let s: String = decompose(s).into_iter().collect();
    BY_SYMBOL
        .get(&s)
        .copied()
        .ok_or_else(|| IpaError::UnknownSymbol {
            input: s.clone(),
            position: 0,
        })
}

/// Splits an IPA string into segments, longest match first.
pub fn parse_segments(s: &str) -> Result<Vec<Segment>, IpaError> {
    let chars = decompose(s);
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let max = (*MAX_SYMBOL_CHARS).min(chars.len() - i);
        let found = (1..=max).rev().find_map(|len| {
            let candidate: String = chars[i..i + len].iter().collect();
            BY_SYMBOL.get(&candidate).map(|&seg| (seg, len))
        });
        match found {
            Some((seg, len)) => {
                out.push(seg);
                i += len;
            }
            None => {
                return Err(IpaError::UnknownSymbol {
                    input: s.to_owned(),
                    position: i,
                });
            }
        }
    }
    Ok(out)
}

/// Renders a sequence of segments.
#[must_use]
pub fn render_segments(segs: &[Segment]) -> String {
    segs.iter().map(ToString::to_string).collect()
}

impl std::fmt::Display for Segment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match render(*self) {
            Some(s) => f.write_str(&s),
            // Only reachable for invalid segments, which the engine never builds.
            None => f.write_str("\u{FFFD}"),
        }
    }
}

impl Serialize for Segment {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Segment {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        parse_segment(&s).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Segment {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Segment".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "One segment in IPA: base letter(s), then ʷ or ʲ, then one of ʼ ʰ ʱ, then ː (consonants); base, then a combining tilde, then ː (vowels)."
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_valid_segment_has_a_unique_symbol() {
        let mut seen = BTreeSet::new();
        for &seg in ALL_SEGMENTS.iter() {
            let s = render(seg).expect("valid segments render");
            assert!(seen.insert(s.clone()), "duplicate symbol {s} for {seg:?}");
        }
        assert!(ALL_SEGMENTS.len() > 300, "feature space looks too small");
    }

    #[test]
    fn every_symbol_round_trips() {
        for &seg in ALL_SEGMENTS.iter() {
            let s = seg.to_string();
            assert_eq!(parse_segment(&s), Ok(seg), "{s}");
            assert_eq!(parse_segments(&s), Ok(vec![seg]), "{s} tokenizes as one");
        }
    }

    #[test]
    fn tokenizes_words_greedily() {
        let segs = parse_segments("t͡ʃaːkʷʰe").unwrap();
        let rendered: Vec<String> = segs.iter().map(ToString::to_string).collect();
        // Note the canonical order: aspiration before labialization.
        assert_eq!(rendered, ["t͡ʃ", "aː", "kʷʰ", "e"]);
        assert!(parse_segments("tX").is_err());
    }
}
