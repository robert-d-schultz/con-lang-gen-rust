//! What a script is: its signs, its hand, and how it spells.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::stroke::{Glyph, Raster};
use crate::lexicon::catalogue::ConceptId;
use crate::phonology::orthography::Orthography;
use crate::phonology::segment::{Airstream, Phonation, Secondary, Segment};
use crate::phonology::word::{Tone, Word};

/// The point of a pen, which gives strokes their contrast.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Nib {
    /// Strokes of one thickness.
    Round,
    /// A flat pen held at a slant: strokes rising to the right are thin.
    Broad,
    /// A brush or an upright pen: thick downstrokes, thin crosswise ones.
    Brush,
}

/// How a script is drawn as a whole. Lengths are in font units, 1,000 to
/// the em.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Hand {
    /// The kind of hand its shapes come from, as named in the data.
    pub name: String,
    pub nib: Nib,
    pub thickness: u16,
    /// The width of a typical letter.
    pub width: u16,
    /// Sideways shift per 1,000 units of height.
    pub slant: u16,
    /// Whether corners are rounded off.
    pub round: bool,
    /// Whether a line along the top joins the letters of a word.
    pub headline: bool,
}

/// What the phonetic signs of a script stand for.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ScriptKind {
    /// A letter for every consonant and vowel.
    Alphabet,
    /// Letters for consonants, and for long vowels. Short vowels are left
    /// out, except that a carrier stands for one that begins a word.
    Abjad,
    /// Letters for consonants with a vowel of their own, which a mark
    /// replaces with another or silences.
    Abugida,
    /// A sign for each syllable of a consonant and a vowel.
    Syllabary,
}

/// Something that adds to a plain sound, and may be written apart from it.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    Long,
    Nasal,
    Aspirated,
    Breathy,
    Ejective,
    Labialized,
    Palatalized,
    Tone,
}

impl Feature {
    pub const ALL: [Self; 8] = [
        Self::Long,
        Self::Nasal,
        Self::Aspirated,
        Self::Breathy,
        Self::Ejective,
        Self::Labialized,
        Self::Palatalized,
        Self::Tone,
    ];

    /// Whether a segment has it.
    #[must_use]
    pub fn of(self, seg: Segment) -> bool {
        match seg {
            Segment::Vowel(v) => match self {
                Self::Long => v.long,
                Self::Nasal => v.nasal,
                _ => false,
            },
            Segment::Consonant(c) => match self {
                Self::Long => c.long,
                Self::Aspirated => c.phonation == Phonation::Aspirated,
                Self::Breathy => c.phonation == Phonation::Breathy,
                Self::Ejective => c.airstream == Airstream::Ejective,
                Self::Labialized => c.secondary == Secondary::Labialized,
                Self::Palatalized => c.secondary == Secondary::Palatalized,
                Self::Nasal | Self::Tone => false,
            },
        }
    }

    /// The segment without it.
    #[must_use]
    pub fn removed(self, seg: Segment) -> Segment {
        if !self.of(seg) {
            return seg;
        }
        match seg {
            Segment::Vowel(mut v) => {
                match self {
                    Self::Long => v.long = false,
                    _ => v.nasal = false,
                }
                Segment::Vowel(v)
            }
            Segment::Consonant(mut c) => {
                match self {
                    Self::Long => c.long = false,
                    Self::Aspirated => c.phonation = Phonation::Voiceless,
                    Self::Breathy => c.phonation = Phonation::Voiced,
                    Self::Ejective => c.airstream = Airstream::Pulmonic,
                    _ => c.secondary = Secondary::None,
                }
                Segment::Consonant(c)
            }
        }
    }
}

/// How a feature is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Convention {
    /// Sounds with it have letters of their own.
    Letter,
    /// A mark on the letter of the plain sound.
    Mark,
    /// The letter of the plain sound twice.
    Doubled,
    /// Not at all.
    Unwritten,
}

/// A sign's identity. A sign keeps it when its script is inherited or
/// borrowed, so signs with one id in two scripts have one origin.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct SignId(pub u32);

/// What a sign stands for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Role {
    /// A consonant, with its inherent vowel in an abugida, or a vowel.
    Letter {
        sound: Segment,
    },
    Syllable {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        consonant: Option<Segment>,
        vowel: Segment,
    },
    /// The letter that carries a vowel no consonant precedes.
    Carrier,
    /// A mark for a vowel other than the inherent one.
    VowelMark {
        vowel: Segment,
    },
    /// The mark that silences the inherent vowel.
    Mute,
    /// A mark for a feature of the sound.
    FeatureMark {
        feature: Feature,
    },
    ToneMark {
        tone: Tone,
    },
    /// A word, by the concept it was made for.
    Word {
        concept: ConceptId,
        /// The semantic field whose shared element it contains.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        element: Option<String>,
    },
}

/// Where a mark sits on its letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkPlace {
    Above,
    Below,
}

/// One sign of a script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sign {
    pub id: SignId,
    /// Its code point, in a private-use block of the script's own.
    pub char: char,
    pub role: Role,
    /// For a mark, where it sits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<MarkPlace>,
    pub transliteration: String,
    pub glyph: Glyph,
    /// Its shape at the end of a word, if it has another there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_form: Option<Glyph>,
    /// Its shape when it was made or borrowed, if that happened on this
    /// branch and it has been redrawn since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<Glyph>,
}

impl Sign {
    /// A picture of it to compare with others of its sort: marks in one
    /// place with each other, and all the rest.
    #[must_use]
    pub fn raster(&self) -> Raster {
        if self.mark.is_some() {
            self.glyph.mark_raster()
        } else {
            self.glyph.raster()
        }
    }
}

/// A script as one language writes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Script {
    pub kind: ScriptKind,
    /// Whether words that have a sign of their own are written with it.
    pub logograms: bool,
    pub hand: Hand,
    /// How each feature is written that the script has had to deal with.
    pub conventions: BTreeMap<Feature, Convention>,
    /// The vowel a consonant sign has by itself in an abugida, or that a
    /// syllabary uses to write a consonant alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherent: Option<Segment>,
    pub signs: Vec<Sign>,
}

/// A sound as it is spelled, with the tone of its syllable on a vowel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letter {
    pub seg: Segment,
    pub tone: Option<Tone>,
}

impl Letter {
    /// The sounds of a word.
    #[must_use]
    pub fn of_word(word: &Word) -> Vec<Self> {
        let syllables = word.syllables.iter();
        syllables
            .flat_map(|s| {
                s.segments().map(|seg| Self {
                    seg,
                    tone: s.tone.filter(|_| seg.is_vowel()),
                })
            })
            .collect()
    }
}

/// One sound on its way to the page.
struct Item {
    /// The sound itself.
    seg: Segment,
    /// The sound its letter stands for.
    key: Segment,
    marks: Vec<Role>,
}

impl Script {
    #[must_use]
    pub fn convention(&self, feature: Feature) -> Convention {
        let c = self.conventions.get(&feature).copied();
        c.unwrap_or(Convention::Unwritten)
    }

    /// The sound whose letter writes `seg`: `seg` without the features that
    /// are not part of the letter.
    #[must_use]
    pub fn key(&self, seg: Segment) -> Segment {
        Feature::ALL
            .into_iter()
            .filter(|&f| self.convention(f) != Convention::Letter)
            .fold(seg, |s, f| f.removed(s))
    }

    /// A sign by what it stands for.
    #[must_use]
    pub fn sign(&self, role: &Role) -> Option<&Sign> {
        self.signs.iter().find(|s| s.role == *role)
    }

    /// The sounds that have letters, or rows and columns of syllables.
    #[must_use]
    pub fn letters(&self) -> BTreeSet<Segment> {
        let mut out: BTreeSet<Segment> = self.inherent.into_iter().collect();
        for s in &self.signs {
            match s.role {
                Role::Letter { sound } => {
                    out.insert(sound);
                }
                Role::VowelMark { vowel } => {
                    out.insert(vowel);
                }
                Role::Syllable { consonant, vowel } => {
                    out.extend(consonant);
                    out.insert(vowel);
                }
                _ => {}
            }
        }
        out
    }

    /// Whether every sound is written, so that `letters` can be asked about
    /// it. An abjad has no letters for short vowels.
    #[must_use]
    pub fn needs_letter(&self, seg: Segment) -> bool {
        self.kind != ScriptKind::Abjad || seg.vowel().is_none_or(|v| v.long)
    }

    /// The sounds with their marks, doubled where that is how length is
    /// written.
    fn items(&self, letters: &[Letter]) -> Vec<Item> {
        let mut out = Vec::with_capacity(letters.len());
        for l in letters {
            let key = self.key(l.seg);
            let marked = |f: Feature| f.of(l.seg) && self.convention(f) == Convention::Mark;
            let marks = Feature::ALL.into_iter().filter(|&f| marked(f));
            let marks = marks.map(|feature| Role::FeatureMark { feature });
            let tone = l
                .tone
                .filter(|_| self.convention(Feature::Tone) == Convention::Mark);
            let marks: Vec<Role> = marks
                .chain(tone.map(|tone| Role::ToneMark { tone }))
                .collect();
            let twice = Feature::Long.of(l.seg)
                && self.convention(Feature::Long) == Convention::Doubled
                && !(self.kind == ScriptKind::Abjad && l.seg.is_vowel());
            let seg = l.seg;
            let plain = Item {
                seg,
                key,
                marks: Vec::new(),
            };
            let full = Item { seg, key, marks };
            // The marks go on the first vowel, or the last consonant.
            if twice && l.seg.is_vowel() {
                out.extend([full, plain]);
            } else if twice {
                out.extend([plain, full]);
            } else {
                out.push(full);
            }
        }
        out
    }

    /// The signs that spell some sounds, by what they stand for.
    #[must_use]
    pub fn roles(&self, letters: &[Letter]) -> Vec<Role> {
        let items = self.items(letters);
        let mut out = Vec::new();
        // Signs without a place on the page are left out: the tones that go
        // unmarked.
        let put = |out: &mut Vec<Role>, base: Role, marks: Vec<Role>| {
            out.push(base);
            let mut marks: Vec<(bool, Role)> = marks
                .into_iter()
                .filter_map(|m| {
                    let above = self.sign(&m)?.mark == Some(MarkPlace::Above);
                    Some((above, m))
                })
                .collect();
            // Those below come first, so that each pile of marks is whole.
            marks.sort_by_key(|m| m.0);
            out.extend(marks.into_iter().map(|m| m.1));
        };
        let mut rest = items.into_iter().peekable();
        let mut first = true;
        while let Some(item) = rest.next() {
            let vowel_next =
                rest.next_if(|i| !item.key.is_vowel() && self.joins() && i.key.is_vowel());
            match self.kind {
                ScriptKind::Alphabet => put(&mut out, Role::Letter { sound: item.key }, item.marks),
                ScriptKind::Abjad => {
                    if self.needs_letter(item.seg) {
                        put(&mut out, Role::Letter { sound: item.key }, item.marks);
                    } else if first {
                        put(&mut out, Role::Carrier, Vec::new());
                    }
                }
                ScriptKind::Abugida => {
                    let is_vowel = item.key.is_vowel();
                    let mut marks = item.marks;
                    let vowel = if is_vowel {
                        Some(item.key)
                    } else {
                        vowel_next.as_ref().map(|v| v.key)
                    };
                    match vowel {
                        Some(v) if Some(v) != self.inherent => {
                            marks.push(Role::VowelMark { vowel: v });
                        }
                        Some(_) => {}
                        None => marks.push(Role::Mute),
                    }
                    marks.extend(vowel_next.into_iter().flat_map(|v| v.marks));
                    let base = if is_vowel {
                        Role::Carrier
                    } else {
                        Role::Letter { sound: item.key }
                    };
                    put(&mut out, base, marks);
                }
                ScriptKind::Syllabary => {
                    let mut marks = item.marks;
                    let (consonant, vowel) = if item.key.is_vowel() {
                        (None, Some(item.key))
                    } else if let Some(v) = vowel_next {
                        marks.extend(v.marks);
                        (Some(item.key), Some(v.key))
                    } else {
                        marks.push(Role::Mute);
                        (Some(item.key), self.inherent)
                    };
                    if let Some(vowel) = vowel {
                        put(&mut out, Role::Syllable { consonant, vowel }, marks);
                    }
                }
            }
            first = false;
        }
        out
    }

    /// Whether a consonant and the vowel after it are written as one.
    const fn joins(&self) -> bool {
        matches!(self.kind, ScriptKind::Abugida | ScriptKind::Syllabary)
    }

    /// Spells some sounds, as text in the script.
    #[must_use]
    pub fn spell(&self, letters: &[Letter]) -> String {
        self.roles(letters)
            .iter()
            .filter_map(|r| self.sign(r))
            .map(|s| s.char)
            .collect()
    }

    /// The sign for a word that expresses `concepts`, if it has one.
    #[must_use]
    pub fn word_sign(&self, concepts: &[ConceptId]) -> Option<&Sign> {
        if !self.logograms {
            return None;
        }
        self.signs
            .iter()
            .find(|s| matches!(&s.role, Role::Word { concept, .. } if concepts.contains(concept)))
    }

    /// What the script shows of some sounds, in the family's romanization.
    #[must_use]
    pub fn transliterate(&self, letters: &[Letter], romanization: &Orthography) -> String {
        let mut out = String::new();
        for (k, l) in letters.iter().enumerate() {
            let unwritten = |f: &Feature| self.convention(*f) == Convention::Unwritten;
            if !self.needs_letter(l.seg) {
                if k == 0 {
                    out.push('ʾ');
                }
                continue;
            }
            let unwritten = Feature::ALL.into_iter().filter(unwritten);
            let seg = unwritten.fold(l.seg, |s, f| f.removed(s));
            let tone = l
                .tone
                .filter(|_| self.convention(Feature::Tone) == Convention::Mark);
            out.push_str(&romanization.spell_with_tone(seg, tone));
        }
        out
    }
}
