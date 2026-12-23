//! `data/writing.toml`: literacy, the kinds of script, and the stroke
//! grammar.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::script::{Convention, Feature, Nib};
use crate::rng::Probability;

/// `[literacy]`: when languages come to be written.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Literacy {
    pub earliest_bp: u32,
    pub adoption: Probability,
    pub living: Probability,
    pub borrowing: Probability,
    /// The weight of a lender in reach; one further away has 1.
    pub near: u32,
    pub replacement: Probability,
    pub reform: Probability,
}

/// `[kinds]`: which kind of script suits a language.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinds {
    pub alphabet: u32,
    pub abjad: u32,
    pub abugida: u32,
    pub syllabary: u32,
    pub logosyllabary: u32,
    pub abjad_min_consonants: usize,
    /// Consonants per word, in tenths.
    pub abjad_min_per_word: usize,
    pub abjad_max_vowels: usize,
    pub max_syllabary: usize,
    pub simple_syllables: u32,
    pub isolating: u32,
    pub abjad_to_alphabet: Probability,
}

/// The ways a feature may be written, by weight.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConventionWeights {
    pub feature: Feature,
    #[serde(default)]
    pub letter: u32,
    #[serde(default)]
    pub mark: u32,
    #[serde(default)]
    pub doubled: u32,
    #[serde(default)]
    pub unwritten: u32,
}

impl ConventionWeights {
    #[must_use]
    pub const fn options(&self) -> [(Convention, u32); 4] {
        [
            (Convention::Letter, self.letter),
            (Convention::Mark, self.mark),
            (Convention::Doubled, self.doubled),
            (Convention::Unwritten, self.unwritten),
        ]
    }
}

/// A kind of pen, and the shapes it favours.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandData {
    pub name: String,
    pub weight: u32,
    pub nib: Nib,
    pub round: bool,
    pub thickness: [u32; 2],
    pub width: [u32; 2],
    pub slant: [u32; 2],
    pub headline: Probability,
    /// Weights of adding 0, 1, 2 and 3 strokes to a frame.
    pub attachments: [u32; 4],
}

/// Strokes through the places of a grid, each a column and a row. The flag
/// says whether the stroke closes on itself.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct GridPath(pub Vec<(Vec<(u8, u8)>, bool)>);

impl TryFrom<String> for GridPath {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        let stroke = |part: &str| -> Result<(Vec<(u8, u8)>, bool), String> {
            let part = part.trim();
            let open = part.trim_end_matches('z');
            let places = open.split_whitespace().map(|p| match p.as_bytes() {
                &[c @ b'0'..=b'2', r @ b'0'..=b'4'] => Ok((c - b'0', r - b'0')),
                _ => Err(format!("bad place {p:?} in path {s:?}")),
            });
            let places: Vec<_> = places.collect::<Result<_, _>>()?;
            if places.is_empty() {
                return Err(format!("empty stroke in path {s:?}"));
            }
            Ok((places, open.len() < part.len()))
        };
        s.split(';').map(stroke).collect::<Result<_, _>>().map(Self)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub path: GridPath,
    /// Its weight in a hand with corners, and in a round one.
    pub angular: u32,
    pub round: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkShape {
    pub path: GridPath,
}

/// `[attachments]`: weights of what may be added to a frame.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachments {
    pub branch: u32,
    pub elbow: u32,
    pub bowl: u32,
    pub bar: u32,
    pub hook: u32,
    pub ring: u32,
    pub dot: u32,
}

/// `[shapes]`: what a set of glyphs must be like.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shapes {
    pub min_distance: u32,
    pub min_mark_distance: u32,
    pub final_forms: [u32; 2],
    pub final_form_chance: Probability,
    pub simple_logograms: Probability,
}

/// `[change]`: how scripts change.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub sign: Probability,
    pub hand: Probability,
    pub drop_stroke: u32,
    pub join_strokes: u32,
    pub bend: u32,
    pub move_end: u32,
    pub lengthen: u32,
    pub shorten: u32,
    pub mirror: u32,
    pub rounded: u32,
    pub straightened: u32,
    pub slant: u32,
    pub pen: u32,
    pub headline: u32,
}

/// `data/writing.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WritingData {
    pub literacy: Literacy,
    pub kinds: Kinds,
    #[serde(rename = "convention")]
    pub conventions: Vec<ConventionWeights>,
    #[serde(rename = "hand")]
    pub hands: Vec<HandData>,
    #[serde(rename = "frame")]
    pub frames: Vec<Frame>,
    pub attachments: Attachments,
    #[serde(rename = "mark")]
    pub marks: Vec<MarkShape>,
    pub shapes: Shapes,
    pub change: Change,
}

impl WritingData {
    /// Checks that a script can always be made.
    pub fn validate(&self) -> Result<(), String> {
        if self.hands.iter().all(|h| h.weight == 0) {
            return Err("no [[hand]] has a weight".to_owned());
        }
        for h in &self.hands {
            if h.attachments.iter().all(|&w| w == 0) || h.width[0] < 100 || h.thickness[0] == 0 {
                return Err(format!("hand {:?} cannot draw", h.name));
            }
        }
        for round in [false, true] {
            let weight = |f: &Frame| if round { f.round } else { f.angular };
            if self.frames.iter().all(|f| weight(f) == 0) {
                return Err("no [[frame]] has a weight".to_owned());
            }
        }
        if self.kinds.alphabet == 0 {
            return Err("[kinds] alphabet needs a weight: it suits every language".to_owned());
        }
        // Each vowel, feature and tone may need a mark, above or below.
        if self.marks.len() < 12 {
            return Err("at least 12 [[mark]] shapes are needed".to_owned());
        }
        if let Some(m) = self
            .marks
            .iter()
            .find(|m| m.path.0.iter().flat_map(|s| &s.0).any(|p| p.1 > 2))
        {
            return Err(format!("mark {:?} leaves its grid", m.path));
        }
        let mut seen = BTreeMap::new();
        for c in &self.conventions {
            if c.options().iter().all(|o| o.1 == 0) || seen.insert(c.feature, ()).is_some() {
                return Err(format!("bad [[convention]] for {:?}", c.feature));
            }
        }
        if seen.len() != Feature::ALL.len() {
            return Err("every feature needs a [[convention]]".to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_paths_parse() {
        let g = GridPath::try_from("04 00z; 21".to_owned());
        assert_eq!(
            g,
            Ok(GridPath(vec![
                (vec![(0, 4), (0, 0)], true),
                (vec![(2, 1)], false)
            ]))
        );
        for bad in ["", "35", "0", "04;"] {
            assert!(GridPath::try_from(bad.to_owned()).is_err(), "{bad:?}");
        }
    }
}
