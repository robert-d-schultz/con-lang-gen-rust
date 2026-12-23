//! Syllables and phonological words.
//!
//! A word is serialized as one IPA string: syllables separated by `.`, the
//! stressed syllable preceded by `ˈ` (one with secondary stress, in a surface
//! form, by `ˌ`), and a syllable's tone written after it
//! in Chao tone letters, as in `ˈka˥.tu˩`.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::ipa::{self, IpaError};
use super::segment::{Segment, is_geminate};

/// A syllable tone. Level tones and the two simple contours cover most
/// tonal systems at the level of detail a grammar sketch needs.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    High,
    Mid,
    Low,
    Rising,
    Falling,
}

impl Tone {
    /// Every tone.
    pub const ALL: [Self; 5] = [
        Self::High,
        Self::Mid,
        Self::Low,
        Self::Rising,
        Self::Falling,
    ];

    /// Chao tone letters.
    #[must_use]
    pub const fn chao(self) -> &'static str {
        match self {
            Self::High => "˥",
            Self::Mid => "˧",
            Self::Low => "˩",
            Self::Rising => "˩˥",
            Self::Falling => "˥˩",
        }
    }

    /// The tone written by these Chao letters.
    #[must_use]
    pub fn from_chao(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.chao() == s)
    }

    /// English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Mid => "mid",
            Self::Low => "low",
            Self::Rising => "rising",
            Self::Falling => "falling",
        }
    }
}

const TONE_LETTERS: [char; 5] = ['˥', '˦', '˧', '˨', '˩'];
const STRESS: char = 'ˈ';
const SECONDARY: char = 'ˌ';

/// One syllable: an optional onset, one vowel as nucleus, an optional coda.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Syllable {
    pub onset: Vec<Segment>,
    pub nucleus: Segment,
    pub coda: Vec<Segment>,
    pub tone: Option<Tone>,
}

impl Syllable {
    /// The syllable's segments in order.
    pub fn segments(&self) -> impl Iterator<Item = Segment> + '_ {
        self.onset
            .iter()
            .copied()
            .chain(std::iter::once(self.nucleus))
            .chain(self.coda.iter().copied())
    }

    /// A syllable is heavy if it has a long vowel or a coda (the usual
    /// definition for weight-sensitive stress; Hayes 1995).
    #[must_use]
    pub fn is_heavy(&self) -> bool {
        !self.coda.is_empty() || self.nucleus.vowel().is_some_and(|v| v.long)
    }
}

/// A phonological word.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Word {
    pub syllables: Vec<Syllable>,
    /// Index of the stressed syllable, if the language has stress.
    pub stress: Option<usize>,
    /// The syllables with secondary stress, in order. It is predictable, so
    /// only surface forms have it.
    pub secondary: Vec<usize>,
}

impl Word {
    /// All segments, in order.
    pub fn segments(&self) -> Vec<Segment> {
        self.syllables.iter().flat_map(Syllable::segments).collect()
    }

    /// Number of syllables.
    #[must_use]
    pub fn len(&self) -> usize {
        self.syllables.len()
    }

    /// Whether a syllable counts as heavy: it does by its own shape, or
    /// because a geminate begins the next one, whose first half closes it.
    #[must_use]
    pub fn is_heavy(&self, syllable: usize) -> bool {
        let next = self.syllables.get(syllable + 1);
        self.syllables.get(syllable).is_some_and(Syllable::is_heavy)
            || next.is_some_and(|s| s.onset.first().is_some_and(|c| is_geminate(*c)))
    }

    /// Whether the word has no syllables (never true of a well-formed word).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.syllables.is_empty()
    }

    /// The bare phonemic string, without syllable dots, stress or tone.
    #[must_use]
    pub fn phonemes(&self) -> String {
        ipa::render_segments(&self.segments())
    }
}

impl std::fmt::Display for Word {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, syl) in self.syllables.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            if self.stress == Some(i) {
                write!(f, "{STRESS}")?;
            } else if self.secondary.contains(&i) {
                write!(f, "{SECONDARY}")?;
            }
            for seg in syl.segments() {
                write!(f, "{seg}")?;
            }
            if let Some(t) = syl.tone {
                f.write_str(t.chao())?;
            }
        }
        Ok(())
    }
}

/// A word string the engine cannot read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WordError {
    #[error(transparent)]
    Ipa(#[from] IpaError),
    #[error("syllable {syllable:?} needs exactly one vowel")]
    Nucleus { syllable: String },
    #[error("unknown tone letters {0:?}")]
    Tone(String),
    #[error("more than one stressed syllable in {0:?}")]
    DoubleStress(String),
    #[error("empty word")]
    Empty,
}

impl std::str::FromStr for Word {
    type Err = WordError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Err(WordError::Empty);
        }
        let mut syllables = Vec::new();
        let mut stress = None;
        let mut secondary = Vec::new();
        for (i, part) in s.split('.').enumerate() {
            let part = match part.strip_prefix(STRESS) {
                Some(rest) => {
                    if stress.replace(i).is_some() {
                        return Err(WordError::DoubleStress(s.to_owned()));
                    }
                    rest
                }
                None => match part.strip_prefix(SECONDARY) {
                    Some(rest) => {
                        secondary.push(i);
                        rest
                    }
                    None => part,
                },
            };
            let body = part.trim_end_matches(TONE_LETTERS);
            let tone_str = &part[body.len()..];
            let tone = if tone_str.is_empty() {
                None
            } else {
                Some(
                    Tone::from_chao(tone_str)
                        .ok_or_else(|| WordError::Tone(tone_str.to_owned()))?,
                )
            };
            let segs = ipa::parse_segments(body)?;
            let vowels: Vec<usize> = segs
                .iter()
                .enumerate()
                .filter_map(|(j, seg)| seg.is_vowel().then_some(j))
                .collect();
            let [v] = vowels[..] else {
                return Err(WordError::Nucleus {
                    syllable: part.to_owned(),
                });
            };
            syllables.push(Syllable {
                onset: segs[..v].to_vec(),
                nucleus: segs[v],
                coda: segs[v + 1..].to_vec(),
                tone,
            });
        }
        Ok(Self {
            syllables,
            stress,
            secondary,
        })
    }
}

impl Serialize for Word {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Word {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Word {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Word".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A phonological word in IPA: syllables separated by '.', the stressed syllable prefixed with 'ˈ' and one with secondary stress with 'ˌ', each syllable's tone (if any) in Chao tone letters after it."
        })
    }
}

/// A flat string of segments with no syllable structure, such as an affix.
/// Serialized as IPA; the empty string is a zero morph.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Morph(pub Vec<Segment>);

impl std::fmt::Display for Morph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&ipa::render_segments(&self.0))
    }
}

impl std::str::FromStr for Morph {
    type Err = IpaError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        ipa::parse_segments(s).map(Self)
    }
}

impl Serialize for Morph {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Morph {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for Morph {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Morph".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A string of segments in IPA with no syllable marks; empty for a zero morph."
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_round_trip() {
        for s in [
            "ˈka.tu",
            "a",
            "ˈstran.kʰʷe",
            "ma˥.ˈma˩",
            "ˈŋaː˩˥",
            "ɓi.ˈʔu\u{303}.t͡ɬa",
        ] {
            let w: Word = s.parse().unwrap_or_else(|e| panic!("{s}: {e}"));
            assert_eq!(w.to_string(), s);
        }
    }

    #[test]
    fn syllable_structure_is_recovered() {
        let w: Word = "ˈstran.ke".parse().unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(w.stress, Some(0));
        assert_eq!(ipa::render_segments(&w.syllables[0].onset), "str");
        assert_eq!(ipa::render_segments(&w.syllables[0].coda), "n");
        assert!(w.syllables[0].is_heavy());
        assert!(!w.syllables[1].is_heavy());
        assert_eq!(w.phonemes(), "stranke");
    }

    proptest::proptest! {
        /// Concatenated IPA tokenizes back into the same segments, so flat
        /// segment strings (morphs, clusters) can be stored as text.
        #[test]
        fn segment_strings_round_trip(ix in proptest::collection::vec(0usize..10_000, 0..8)) {
            let all = &*ipa::ALL_SEGMENTS;
            let m = Morph(ix.iter().map(|i| all[i % all.len()]).collect());
            proptest::prop_assert_eq!(m.to_string().parse::<Morph>(), Ok(m));
        }
    }

    #[test]
    fn malformed_words_are_rejected() {
        assert!("".parse::<Word>().is_err());
        assert!("kt".parse::<Word>().is_err());
        assert!("ˈka.ˈtu".parse::<Word>().is_err());
        assert!("kau".parse::<Word>().is_err(), "two nuclei in one syllable");
        assert!("ka˥˥˥".parse::<Word>().is_err());
    }
}
