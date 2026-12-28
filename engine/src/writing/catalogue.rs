//! `data/writing.toml`: literacy, the kinds of script, and the stroke
//! grammar.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::ink::Legible;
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
    /// The chance that a people of another family writes, and the dates
    /// between which it began to.
    pub outsiders: Probability,
    pub outsiders_bp: [u32; 2],
    /// The chance that a borrowed word keeps the lender's spelling, where
    /// the two scripts allow it.
    pub foreign_spelling: Probability,
    /// The chances that a people comes to write when it rules others and
    /// when others rule it.
    pub rulers: Probability,
    pub subjects: Probability,
    /// The weight of a lender that rules or ruled the borrowers.
    pub ruling_script: u32,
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
    pub strap: u32,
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
    /// The greatest length of the strokes of a sign, in font units.
    pub longest: i32,
    pub legible: Legible,
}

/// `[digraphs]`: writing a new sound with two letters.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Digraphs {
    /// The chance that a sound that needs a new letter gets a pair instead.
    pub chance: Probability,
    /// The chance that a pair gives way to a letter when the script is
    /// fitted anew.
    pub replaced: Probability,
    /// In how many words the two may meet with their own values.
    pub most_meetings: usize,
}

/// `[ligatures]`: letters drawn as one.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ligatures {
    /// The chance that a new alphabet or abjad has some, and how many.
    pub chance: Probability,
    pub count: [u32; 2],
    /// In how many words of the lexicon the two must meet.
    pub least_meetings: u32,
    /// The chances, per 500 years, that one more comes into use, and that
    /// one is given up.
    pub gained: Probability,
    pub lost: Probability,
}

/// `[names]`: what the letters are called, and their order.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Names {
    /// The chance that the letters of a new alphabet or abjad are called by
    /// their sounds; those of an abugida always are.
    pub by_sound: Probability,
    /// The chance that borrowers give up names that are words.
    pub dropped_by_borrowers: Probability,
    /// The chance that a new script is recited in an order by sounds.
    pub in_order: Probability,
    pub abugida_in_order: Probability,
}

/// An object that bears an inscription.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Support {
    /// As it stands in a sentence: "a stone slab".
    pub name: String,
    pub weight: u32,
}

/// `[inscriptions]`: what is left of the texts of extinct languages.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inscriptions {
    pub sentences: [u32; 2],
    pub signs_per_line: [u32; 2],
    /// How many gaps there are, and how many signs each takes.
    pub gaps: [u32; 2],
    pub gap_signs: [u32; 2],
    /// The chance that a corner is broken off, and how many signs that takes
    /// of its outermost line.
    pub corner: Probability,
    pub corner_signs: [u32; 2],
    /// The most that may be lost, in percent of the signs.
    pub most_lost_percent: usize,
    #[serde(rename = "support")]
    pub supports: Vec<Support>,
}

/// `[direction]`: which way lines run.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Directions {
    /// The chance that a new script runs from right to left, and that a new
    /// abjad does.
    pub right_to_left: Probability,
    pub abjad_right_to_left: Probability,
    /// The chance that borrowers turn a script round.
    pub turned_when_borrowed: Probability,
    /// The same, per 500 years.
    pub turned: Probability,
}

/// Weights of the ways to divide words.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Divisions {
    pub none: u32,
    pub sign: u32,
    pub space: u32,
}

/// `[punctuation]`: what divides a text.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Punctuation {
    /// In a new script, and when an older way is given up.
    pub division: Divisions,
    pub new_division: Divisions,
    /// The chance, per 500 years, that it is.
    pub division_changes: Probability,
    /// The chances that a new script has a mark for the end of a sentence,
    /// and of a text.
    pub sentence: Probability,
    pub text: Probability,
    /// The chances, per 500 years, that either comes into use or is lost.
    pub stop_gained: Probability,
    pub stop_lost: Probability,
}

/// `[determinatives]`: silent signs for the kind of meaning, in scripts with
/// signs for words.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Determinatives {
    /// The chance that a new script has them, and that they stand before
    /// their word.
    pub chance: Probability,
    pub before: Probability,
    /// The chances, per 500 years, that they come into use or are given up.
    pub gained: Probability,
    pub lost: Probability,
    /// The semantic fields that may have one, and how many do.
    pub fields: Vec<String>,
    pub count: [u32; 2],
}

/// `[numbers]`: signs for numbers.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Numbers {
    /// The chance that a new script has them.
    pub chance: Probability,
    /// The chance that they are its letters, if it has enough.
    pub alphabetic: Probability,
    /// The chances that an additive system has signs for five, fifty and so
    /// on, and that it takes signs from the words for the numbers.
    pub fives: Probability,
    pub from_words: Probability,
    pub kept_by_borrowers: Probability,
    /// The chance, per 500 years, that a script without any gets them.
    pub gained: Probability,
    /// The chances, per 500 years, that digits that count by their place are
    /// learned from a neighbour who has them, and that they are invented,
    /// from some date on.
    pub place_learned: Probability,
    pub place_invented: Probability,
    pub place_since_bp: u32,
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
    #[serde(rename = "point")]
    pub points: Vec<MarkShape>,
    pub digraphs: Digraphs,
    pub ligatures: Ligatures,
    pub names: Names,
    pub inscriptions: Inscriptions,
    pub direction: Directions,
    pub punctuation: Punctuation,
    pub determinatives: Determinatives,
    pub numbers: Numbers,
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
        let [from, to] = self.literacy.outsiders_bp;
        if from == 0 || from > to {
            return Err("[literacy] outsiders_bp must be a span of the past".to_owned());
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
        let l = &self.shapes.legible;
        if !(10..=200).contains(&l.opening) || !(0..=100).contains(&l.opening_share) {
            return Err("[shapes.legible] the opening is out of range".to_owned());
        }
        // A divider and two stops, all different.
        if self.points.len() < 3 {
            return Err("at least 3 [[point]] shapes are needed".to_owned());
        }
        let i = &self.inscriptions;
        if i.supports.iter().all(|s| s.weight == 0) || i.gaps[0] == 0 || i.gap_signs[0] == 0 {
            return Err("[inscriptions] needs a support, and gaps".to_owned());
        }
        let p = &self.punctuation;
        for d in [p.division, p.new_division] {
            if d.none + d.sign + d.space == 0 {
                return Err("[punctuation] a division has no weight".to_owned());
            }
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
