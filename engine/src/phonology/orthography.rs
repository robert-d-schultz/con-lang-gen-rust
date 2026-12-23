//! Romanization: a practical Latin orthography for each language.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::inventory::Inventory;
use super::segment::{Airstream, Consonant, Phonation, Secondary, Segment, Vowel};
use super::word::{Tone, Word};
use crate::rng::Stream;

/// How long vowels are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LongMark {
    Double,
    Macron,
    Colon,
}

/// How nasal vowels are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NasalMark {
    Tilde,
    Ogonek,
    N,
}

/// Whether tone is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToneMarks {
    Accents,
    None,
}

/// One set of alternative spellings.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub ipa: String,
    pub options: Vec<String>,
}

/// `data/romanization.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RomanizationData {
    pub default: BTreeMap<String, String>,
    pub variants: Vec<Variant>,
    pub long_vowel: Vec<LongMark>,
    pub nasal_vowel: Vec<NasalMark>,
    pub aspirated: Vec<String>,
    pub breathy: Vec<String>,
    pub ejective: Vec<String>,
    pub labialized: Vec<String>,
    pub palatalized: Vec<String>,
    pub long_consonant: Vec<LongMark>,
    pub tone: Vec<ToneMarks>,
}

/// A language's romanization: the spelling of each phoneme, and the tone
/// convention.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Orthography {
    /// Phoneme (IPA) to spelling.
    pub spellings: BTreeMap<Segment, String>,
    pub tone_marks: ToneMarks,
}

/// The base letter of a segment: its IPA without length, aspiration,
/// ejective or secondary marks.
pub(crate) fn base(seg: Segment) -> Segment {
    match seg {
        Segment::Vowel(v) => Segment::Vowel(Vowel::new(v.height, v.backness, v.rounded)),
        Segment::Consonant(c) => Segment::Consonant(Consonant {
            phonation: if c.phonation.is_voiced() {
                Phonation::Voiced
            } else {
                Phonation::Voiceless
            },
            airstream: if c.airstream == Airstream::Implosive {
                Airstream::Implosive
            } else {
                Airstream::Pulmonic
            },
            secondary: Secondary::None,
            long: false,
            ..c
        }),
    }
}

fn pick<T: Clone>(rng: &mut Stream, options: &[T], fallback: T) -> T {
    rng.choose(options).cloned().unwrap_or(fallback)
}

/// Generates a romanization for an inventory; `tones_present` says whether
/// the language has lexical tone to write.
pub fn generate(
    data: &RomanizationData,
    inventory: &Inventory,
    tones_present: bool,
    rng: &mut Stream,
) -> Orthography {
    let mut letters: BTreeMap<String, String> = data.default.clone();
    for v in &data.variants {
        if let Some(o) = rng.choose(&v.options) {
            letters.insert(v.ipa.clone(), o.clone());
        }
    }
    let mut long_vowel = pick(rng, &data.long_vowel, LongMark::Double);
    let mut nasal_vowel = pick(rng, &data.nasal_vowel, NasalMark::Tilde);
    let aspirated = pick(rng, &data.aspirated, "h".to_owned());
    let breathy = pick(rng, &data.breathy, "h".to_owned());
    let ejective = pick(rng, &data.ejective, "'".to_owned());
    let labialized = pick(rng, &data.labialized, "w".to_owned());
    let palatalized = pick(rng, &data.palatalized, "y".to_owned());
    let long_consonant = pick(rng, &data.long_consonant, LongMark::Double);
    let tonal = tones_present;
    let tone_marks = if tonal {
        pick(rng, &data.tone, ToneMarks::Accents)
    } else {
        ToneMarks::None
    };
    // Where tone is written with accents, vowels must be plain letters so
    // the accents do not stack: as in Africanist orthographies (Akan, Ewe),
    // write the IPA letter (ɛ ɔ ə), double long vowels, and write nasality
    // with a following n.
    let plain_vowels = tone_marks == ToneMarks::Accents;
    if plain_vowels {
        long_vowel = LongMark::Double;
        nasal_vowel = NasalMark::N;
    }

    let mut spellings = BTreeMap::new();
    for seg in inventory.all() {
        let b = base(seg).to_string();
        let mut letter = letters.get(&b).cloned().unwrap_or_else(|| b.clone());
        if plain_vowels && seg.is_vowel() && !letter.is_ascii() {
            letter = b;
        }
        let spelled = match seg {
            Segment::Vowel(v) => {
                let mut s = letter.clone();
                if v.nasal {
                    match nasal_vowel {
                        NasalMark::Tilde => s.push('\u{0303}'),
                        NasalMark::Ogonek => s.push('\u{0328}'),
                        NasalMark::N => {}
                    }
                }
                if v.long {
                    match long_vowel {
                        LongMark::Double => s = format!("{s}{s}"),
                        LongMark::Macron => s.push('\u{0304}'),
                        LongMark::Colon => s.push(':'),
                    }
                }
                if v.nasal && nasal_vowel == NasalMark::N {
                    s.push('n');
                }
                s
            }
            Segment::Consonant(c) => {
                let mut s = if c.long && long_consonant == LongMark::Double {
                    // One letter is doubled, as in Italian cch, Hungarian ssz.
                    let first: String = letter.chars().take(1).collect();
                    format!("{first}{letter}")
                } else {
                    letter
                };
                match (c.airstream, c.phonation) {
                    (Airstream::Ejective, _) => s.push_str(&ejective),
                    (_, Phonation::Aspirated) => s.push_str(&aspirated),
                    (_, Phonation::Breathy) => s.push_str(&breathy),
                    _ => {}
                }
                match c.secondary {
                    Secondary::None => {}
                    Secondary::Labialized => s.push_str(&labialized),
                    Secondary::Palatalized => s.push_str(&palatalized),
                }
                s
            }
        };
        spellings.insert(seg, spelled);
    }
    Orthography {
        spellings,
        tone_marks,
    }
}

impl Orthography {
    /// Spells one segment (falling back to its IPA).
    #[must_use]
    pub fn spell_segment(&self, seg: Segment) -> String {
        self.spellings
            .get(&seg)
            .cloned()
            .unwrap_or_else(|| seg.to_string())
    }

    /// Spells one segment, with the accent for its tone where tone is written.
    #[must_use]
    pub fn spell_with_tone(&self, seg: Segment, tone: Option<Tone>) -> String {
        let mark = match (self.tone_marks, tone) {
            (ToneMarks::Accents, Some(Tone::High)) => Some('\u{0301}'),
            (ToneMarks::Accents, Some(Tone::Low)) => Some('\u{0300}'),
            (ToneMarks::Accents, Some(Tone::Rising)) => Some('\u{030C}'),
            (ToneMarks::Accents, Some(Tone::Falling)) => Some('\u{0302}'),
            _ => None,
        };
        let spelled = self.spell_segment(seg);
        let mut chars = spelled.chars();
        // The accent goes on the first letter.
        chars.next().into_iter().chain(mark).chain(chars).collect()
    }

    /// Spells a word.
    #[must_use]
    pub fn spell(&self, word: &Word) -> String {
        let mut out = String::new();
        for syl in &word.syllables {
            for &s in &syl.onset {
                out.push_str(&self.spell_segment(s));
            }
            out.push_str(&self.spell_with_tone(syl.nucleus, syl.tone));
            for &s in &syl.coda {
                out.push_str(&self.spell_segment(s));
            }
        }
        out
    }

    /// Spells a word with its first letter capitalized, as a name.
    #[must_use]
    pub fn spell_name(&self, word: &Word) -> String {
        let s = self.spell(word);
        let mut chars = s.chars().filter(|c| c.is_alphabetic() || !c.is_ascii());
        match chars.next() {
            Some(first) => first.to_uppercase().chain(chars).collect(),
            None => s,
        }
    }
}
