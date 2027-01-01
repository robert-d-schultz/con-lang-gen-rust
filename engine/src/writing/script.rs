//! What a script is: its signs, its hand, and how it spells.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::component::Motifs;
use super::joining::Links;
use super::likeness::Look;
use super::stroke::Glyph;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::ConceptId;
use crate::phonology::orthography::Orthography;
use crate::phonology::segment::{Airstream, Phonation, Secondary, Segment, distance};
use crate::phonology::word::{Tone, Word};

/// The point of a pen, which gives strokes their contrast.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Nib {
    /// Strokes of one thickness.
    Round,
    /// A flat pen held at a slant: strokes rising to the right are thin.
    Broad,
    /// A brush, whose strokes swell and taper: heavy down the page, light
    /// across it.
    Brush,
    /// A blade that cuts into wood or stone: strokes of one thickness with
    /// pointed ends.
    Knife,
    /// The corner of a reed pressed into clay: each line a wedge.
    Wedge,
}

impl Nib {
    pub const ALL: [Self; 5] = [
        Self::Round,
        Self::Broad,
        Self::Brush,
        Self::Knife,
        Self::Wedge,
    ];

    /// Whether it makes straight strokes only.
    #[must_use]
    pub const fn is_straight(self) -> bool {
        matches!(self, Self::Knife | Self::Wedge)
    }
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
    /// Whether the letters of a word are joined to each other at the foot.
    /// Those that can be have [`Links`].
    pub cursive: bool,
    /// How many of its signs are made around an unusual shape, such as a
    /// loop or a spiral, in percent.
    pub odd: u16,
    /// How fond its first writers were of each shape.
    pub motifs: Motifs,
}

/// Which way a line of text runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    LeftToRight,
    RightToLeft,
}

impl Direction {
    #[must_use]
    pub const fn reversed(self) -> Self {
        match self {
            Self::LeftToRight => Self::RightToLeft,
            Self::RightToLeft => Self::LeftToRight,
        }
    }
}

/// What stands between two words of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Division {
    /// Nothing: the words run together.
    None,
    /// A sign, whose role is [`Role::Divider`].
    Sign,
    Space,
}

/// Where the silent sign for the kind of a word's meaning stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Before,
    After,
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
    /// out, except that a carrier stands for one that begins a word; there
    /// are marks for them, for text that must not be misread.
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

impl Feature {
    /// A sound with the feature, where that makes a sound of its sort.
    fn added(self, seg: Segment) -> Segment {
        match seg {
            Segment::Vowel(mut v) => {
                match self {
                    Self::Long => v.long = true,
                    Self::Nasal => v.nasal = true,
                    _ => {}
                }
                Segment::Vowel(v)
            }
            Segment::Consonant(mut c) => {
                match self {
                    Self::Long => c.long = true,
                    Self::Aspirated => c.phonation = Phonation::Aspirated,
                    Self::Breathy => c.phonation = Phonation::Breathy,
                    Self::Ejective => c.airstream = Airstream::Ejective,
                    Self::Labialized => c.secondary = Secondary::Labialized,
                    Self::Palatalized => c.secondary = Secondary::Palatalized,
                    Self::Nasal | Self::Tone => {}
                }
                let new = Segment::Consonant(c);
                if new.is_valid() { new } else { seg }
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
    /// A mark for a vowel other than the inherent one, or in an abjad for a
    /// short vowel.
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
        /// The sign it contains for the syllable that the word began with.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sound: Option<SignId>,
    },
    /// A silent sign that tells the kind of a word's meaning, by its
    /// semantic field.
    Determinative {
        field: String,
    },
    /// A number, and nothing else.
    Number {
        value: u32,
    },
    /// The sign between two words.
    Divider,
    /// The sign at the end of a sentence.
    SentenceEnd,
    /// The sign at the end of a whole text.
    TextEnd,
}

impl Role {
    /// Whether it divides text, and is no part of a word.
    #[must_use]
    pub const fn is_punctuation(&self) -> bool {
        matches!(self, Self::Divider | Self::SentenceEnd | Self::TextEnd)
    }

    /// Whether it is a letter of an alphabet, an abjad or an abugida.
    #[must_use]
    pub const fn is_letter(&self) -> bool {
        matches!(self, Self::Letter { .. } | Self::Carrier)
    }

    /// The most simpler signs that its sign may be put together from.
    #[must_use]
    pub const fn parts(&self) -> u32 {
        match self {
            Self::Word {
                element: Some(_), ..
            } => 3,
            _ => 1,
        }
    }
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
    /// Where it is joined to its neighbours, in a cursive hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
    /// Its shape when it was made or borrowed, if that happened on this
    /// branch and it has been redrawn since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<Glyph>,
}

impl Sign {
    /// A picture of it to compare with others of its sort: marks in one
    /// place with each other, and all the rest.
    #[must_use]
    pub fn look(&self) -> Look {
        if self.mark.is_some() {
            Look::of_mark(&self.glyph)
        } else {
            Look::of(&self.glyph)
        }
    }
}

/// Two letters drawn as one where they stand together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Ligature {
    /// In the order they are read.
    pub signs: [SignId; 2],
    /// Follows from the shapes of the two.
    pub glyph: Glyph,
    /// Where they are joined to their neighbours, in a cursive hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub links: Option<Links>,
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
    pub direction: Direction,
    /// What stands between words. The marks for the end of a sentence and of
    /// a text are in use if there are signs for them.
    pub division: Division,
    /// Where signs for the kind of meaning go, if the script has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub determinatives: Option<Placement>,
    /// Sounds written with the letters of two others.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub digraphs: BTreeMap<Segment, [Segment; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ligatures: Vec<Ligature>,
    /// The names and the order of the letters. A syllabary has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abecedary: Option<Abecedary>,
    /// How numbers are written, if not in words only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbers: Option<NumberSigns>,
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
    /// What the letter and its marks show.
    shown: Letter,
}

/// A sign with its marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cluster {
    /// The sign and then its marks, by what they stand for.
    pub roles: Vec<Role>,
    /// The sounds it shows.
    pub shown: Vec<Letter>,
}

impl Cluster {
    /// A sign by itself that shows no sound.
    #[must_use]
    pub fn silent(role: Role) -> Self {
        Self {
            roles: vec![role],
            shown: Vec::new(),
        }
    }
}

impl Script {
    /// The pictures of the marks in one place.
    pub(super) fn marks(&self, place: MarkPlace) -> Vec<Look> {
        let same = self.signs.iter().filter(|s| s.mark == Some(place));
        same.map(Sign::look).collect()
    }

    #[must_use]
    pub fn convention(&self, feature: Feature) -> Convention {
        let c = self.conventions.get(&feature).copied();
        c.unwrap_or(Convention::Unwritten)
    }

    /// The sound whose letter writes `seg`: `seg` without the features that
    /// are not part of the letter.
    #[must_use]
    pub fn key(&self, seg: Segment) -> Segment {
        // Few sounds have any feature, so that is asked first.
        Feature::ALL
            .into_iter()
            .filter(|&f| f.of(seg) && self.convention(f) != Convention::Letter)
            .fold(seg, |s, f| f.removed(s))
    }

    /// What the letter alone writes of a sound that is spelled by `letter`:
    /// the sound without the features of `letter` that a mark on it or its
    /// doubling shows.
    #[must_use]
    pub fn unmarked(&self, letter: Segment, sound: Segment) -> Segment {
        // An abjad has letters for its long vowels as such.
        let own =
            |f: Feature| f == Feature::Long && self.kind == ScriptKind::Abjad && letter.is_vowel();
        Feature::ALL
            .into_iter()
            .filter(|&f| f.of(letter) && !own(f))
            .filter(|&f| matches!(self.convention(f), Convention::Mark | Convention::Doubled))
            .fold(sound, |s, f| f.removed(s))
    }

    /// A sign by what it stands for.
    #[must_use]
    pub fn sign(&self, role: &Role) -> Option<&Sign> {
        self.signs.iter().find(|s| s.role == *role)
    }

    /// A sign by its id.
    #[must_use]
    pub fn sign_by_id(&self, id: SignId) -> Option<&Sign> {
        self.signs.iter().find(|s| s.id == id)
    }

    /// The sounds the script can write: those with letters, and those
    /// written with two.
    #[must_use]
    pub fn letters(&self) -> BTreeSet<Segment> {
        let mut out = self.own_letters();
        out.extend(self.digraphs.keys());
        out
    }

    /// The sounds that have letters, or rows and columns of syllables. The
    /// marks of an abjad are no part of its spelling, and do not count.
    #[must_use]
    pub fn own_letters(&self) -> BTreeSet<Segment> {
        let mut out: BTreeSet<Segment> = self.inherent.into_iter().collect();
        for s in &self.signs {
            match s.role {
                Role::Letter { sound } => {
                    out.insert(sound);
                }
                Role::VowelMark { vowel } if self.kind != ScriptKind::Abjad => {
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
            let shown = self.shown(l);
            let bare = |seg| Letter { seg, tone: None };
            // A letter written twice shows a short sound each time.
            let short = |x: Letter| Letter {
                seg: if twice {
                    Feature::Long.removed(x.seg)
                } else {
                    x.seg
                },
                ..x
            };
            if let (Some(&[a, b]), [x, y]) = (self.digraphs.get(&key), shown.as_slice()) {
                let (x, y) = (*x, *y);
                let part = |seg, marks, shown| Item {
                    seg,
                    key: seg,
                    marks,
                    shown,
                };
                if twice {
                    out.push(part(a, Vec::new(), bare(a)));
                }
                // The marks go where they would on a sound written twice.
                let (on_a, on_b) = if l.seg.is_vowel() {
                    (marks, Vec::new())
                } else {
                    (Vec::new(), marks)
                };
                out.extend([part(a, on_a, short(x)), part(b, on_b, y)]);
                continue;
            }
            let seg = l.seg;
            let plain = Item {
                seg,
                key,
                marks: Vec::new(),
                shown: bare(key),
            };
            let shown = short(shown.first().copied().unwrap_or(bare(key)));
            let full = Item {
                seg,
                key,
                marks,
                shown,
            };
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
        let clusters = self.clusters(letters).into_iter();
        clusters.flat_map(|c| c.roles).collect()
    }

    /// The signs that spell some sounds, each with its marks and what it
    /// shows.
    #[must_use]
    pub fn clusters(&self, letters: &[Letter]) -> Vec<Cluster> {
        self.clusters_with(letters, false)
    }

    /// Some sounds spelled with everything the script can show: an abjad's
    /// marks for short vowels too. `None` if there is nothing to add.
    #[must_use]
    pub fn pointed(&self, letters: &[Letter]) -> Option<String> {
        if self.kind != ScriptKind::Abjad {
            return None;
        }
        let full = self.text(&self.clusters_with(letters, true));
        (full != self.spell(letters)).then_some(full)
    }

    /// The mark an abjad has for a short vowel, or for the likest.
    fn vowel_mark(&self, vowel: Segment) -> Option<Role> {
        let marks = self.signs.iter().filter_map(|s| match s.role {
            Role::VowelMark { vowel } => Some(vowel),
            _ => None,
        });
        let likest = marks.min_by_key(|&v| (distance(v, vowel), v));
        likest.map(|vowel| Role::VowelMark { vowel })
    }

    fn clusters_with(&self, letters: &[Letter], pointed: bool) -> Vec<Cluster> {
        let items = self.items(letters);
        let mut out = Vec::new();
        // Signs without a place on the page are left out: the tones that go
        // unmarked.
        let put = |out: &mut Vec<Cluster>, base: Role, marks: Vec<Role>, shown: Vec<Letter>| {
            let mut marks: Vec<(bool, Role)> = marks
                .into_iter()
                .filter_map(|m| {
                    let above = self.sign(&m)?.mark == Some(MarkPlace::Above);
                    Some((above, m))
                })
                .collect();
            // Those below come first, so that each pile of marks is whole.
            marks.sort_by_key(|m| m.0);
            let marks = marks.into_iter().map(|m| m.1);
            out.push(Cluster {
                roles: std::iter::once(base).chain(marks).collect(),
                shown,
            });
        };
        let mut rest = items.into_iter().peekable();
        let mut first = true;
        // Whether the last sign is a consonant that has no vowel yet.
        let mut open = false;
        while let Some(item) = rest.next() {
            let vowel_next =
                rest.next_if(|i| !item.key.is_vowel() && self.joins() && i.key.is_vowel());
            let with_vowel = vowel_next.as_ref().map(|v| v.shown);
            let shown: Vec<Letter> = std::iter::once(item.shown).chain(with_vowel).collect();
            match self.kind {
                ScriptKind::Alphabet => put(
                    &mut out,
                    Role::Letter { sound: item.key },
                    item.marks,
                    vec![item.shown],
                ),
                ScriptKind::Abjad => {
                    let mark = (pointed && !self.needs_letter(item.seg))
                        .then_some(item.key)
                        .and_then(|v| self.vowel_mark(v));
                    if self.needs_letter(item.seg) {
                        open = !item.key.is_vowel();
                        put(
                            &mut out,
                            Role::Letter { sound: item.key },
                            item.marks,
                            vec![item.shown],
                        );
                    } else if let (Some(mark), true) = (&mark, open) {
                        // On the consonant before it, with what that has.
                        if let Some(mut last) = out.pop() {
                            let base = last.roles.remove(0);
                            last.roles.push(mark.clone());
                            put(&mut out, base, last.roles, last.shown);
                        }
                        open = false;
                    } else if first || mark.is_some() {
                        let marks = mark.into_iter().collect();
                        put(&mut out, Role::Carrier, marks, Vec::new());
                        open = false;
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
                    put(&mut out, base, marks, shown);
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
                        put(&mut out, Role::Syllable { consonant, vowel }, marks, shown);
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

    /// What a sign with its marks shows, romanized.
    #[must_use]
    pub fn reading(&self, cluster: &Cluster, romanization: &Orthography) -> String {
        if cluster.shown.is_empty() {
            let sign = cluster.roles.first().and_then(|r| self.sign(r));
            return sign.map_or_else(String::new, |s| s.transliteration.clone());
        }
        let shown = cluster.shown.iter();
        shown
            .map(|l| romanization.spell_with_tone(l.seg, l.tone))
            .collect()
    }

    /// Spells some sounds, as text in the script.
    #[must_use]
    pub fn spell(&self, letters: &[Letter]) -> String {
        self.text(&self.clusters(letters))
    }

    /// Some signs as text in the script.
    #[must_use]
    pub fn text(&self, clusters: &[Cluster]) -> String {
        let roles = clusters.iter().flat_map(|c| &c.roles);
        roles.filter_map(|r| self.sign(r)).map(|s| s.char).collect()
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

    /// The silent sign for the kind of a word: the determinative of its
    /// field, unless the word is written with a sign (`own`) that shows its
    /// field already.
    #[must_use]
    pub fn determinative(&self, field: &str, own: Option<&Sign>) -> Option<&Sign> {
        self.determinatives?;
        let shown = own
            .is_some_and(|s| matches!(&s.role, Role::Word { element: Some(e), .. } if e == field));
        let of_field =
            |s: &&Sign| matches!(&s.role, Role::Determinative { field: f } if f == field);
        self.signs.iter().find(of_field).filter(|_| !shown)
    }

    /// Some words of one sentence as a line of text, each with what stands
    /// after it. `ends` says whether the last word ends its sentence, and
    /// `closes` whether that sentence ends its text.
    #[must_use]
    pub fn punctuate(&self, words: &[String], ends: bool, closes: bool) -> Vec<String> {
        let char_of = |role: &Role| self.sign(role).map(|s| s.char);
        let between = match self.division {
            Division::None => None,
            Division::Sign => char_of(&Role::Divider),
            Division::Space => Some(' '),
        };
        let stop = char_of(&Role::TextEnd)
            .filter(|_| closes)
            .or_else(|| char_of(&Role::SentenceEnd));
        let last = words.len().saturating_sub(1);
        words
            .iter()
            .enumerate()
            .map(|(k, w)| {
                let after = if k < last || !ends {
                    between
                } else {
                    // A sentence without a mark ends as a word does.
                    stop.or(between)
                };
                w.chars().chain(after).collect()
            })
            .collect()
    }

    /// Text in the order its signs stand on the page from left to right,
    /// each with its marks.
    #[must_use]
    pub fn as_set(&self, text: &str) -> String {
        if self.direction == Direction::LeftToRight {
            return text.to_owned();
        }
        let is_mark = |c: char| self.signs.iter().any(|s| s.char == c && s.mark.is_some());
        let mut piles: Vec<String> = Vec::new();
        for c in text.chars() {
            match piles.last_mut() {
                Some(pile) if is_mark(c) => pile.push(c),
                _ => piles.push(c.to_string()),
            }
        }
        piles.reverse();
        piles.concat()
    }

    /// What the script shows of a sound: without what goes unwritten, and as
    /// two sounds where two letters write it.
    #[must_use]
    pub fn shown(&self, l: &Letter) -> Vec<Letter> {
        let tone = l
            .tone
            .filter(|_| self.convention(Feature::Tone) == Convention::Mark);
        let Some(&[mut a, mut b]) = self.digraphs.get(&self.key(l.seg)) else {
            let unwritten = Feature::ALL
                .into_iter()
                .filter(|&f| f.of(l.seg) && self.convention(f) == Convention::Unwritten);
            let seg = unwritten.fold(l.seg, |s, f| f.removed(s));
            return vec![Letter { seg, tone }];
        };
        for f in Feature::ALL {
            let how = self.convention(f);
            if !f.of(l.seg) || !matches!(how, Convention::Mark | Convention::Doubled) {
                continue;
            }
            if l.seg.is_vowel() || how == Convention::Doubled {
                a = f.added(a);
            } else {
                b = f.added(b);
            }
        }
        vec![Letter { seg: a, tone }, Letter { seg: b, tone: None }]
    }

    /// What the script shows of some sounds, in the family's romanization.
    #[must_use]
    pub fn transliterate(&self, letters: &[Letter], romanization: &Orthography) -> String {
        let mut out = String::new();
        for (k, l) in letters.iter().enumerate() {
            if !self.needs_letter(l.seg) {
                if k == 0 {
                    out.push('ʾ');
                }
                continue;
            }
            for x in self.shown(l) {
                out.push_str(&romanization.spell_with_tone(x.seg, x.tone));
            }
        }
        out
    }
}

/// What the letters are called by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Naming {
    /// Words that began with their sounds when they were named.
    Words,
    /// The sounds themselves, with a vowel after a consonant.
    Sounds,
}

/// A letter in the order of recital.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NamedLetter {
    pub sign: SignId,
    /// Its name as it is said in the language.
    pub name: Word,
    /// The word of the lexicon that the name is, if it still is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lexeme: Option<LexemeId>,
    /// What the word meant to those who first used it as a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meaning: Option<ConceptId>,
}

/// The letters in the order they are learned and recited in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Abecedary {
    pub naming: Naming,
    pub letters: Vec<NamedLetter>,
}

/// How the signs of a number add up to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NumberSystem {
    /// Signs of its own for a few numbers, repeated as often as needed.
    Additive,
    /// The letters in their order.
    Alphabetic,
    /// Digits that count by their place, with one for nothing.
    Place,
}

/// The signs a script writes numbers with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NumberSigns {
    pub system: NumberSystem,
    /// What it counts by: ten or twenty.
    pub base: u32,
    /// The sign of each number that has one. Some are letters, or signs for
    /// words.
    pub signs: BTreeMap<u32, SignId>,
}

/// The most places of a number written by place that are looked at.
const PLACES: u32 = 6;

impl NumberSigns {
    /// The highest number it is used for.
    #[must_use]
    pub fn limit(&self) -> u32 {
        let top = self.signs.keys().next_back().copied().unwrap_or(0);
        match self.system {
            NumberSystem::Place => self.base.saturating_pow(PLACES) - 1,
            // The highest power of the base with a sign, or a multiple of
            // it, repeated until the next would need a new one.
            NumberSystem::Additive | NumberSystem::Alphabetic => {
                let mut power = 1;
                while power <= top {
                    power *= self.base;
                }
                power - 1
            }
        }
    }

    /// The signs of a number, the largest part first; `None` for nothing and
    /// beyond the limit.
    #[must_use]
    pub fn write(&self, n: u32) -> Option<Vec<SignId>> {
        if !(1..=self.limit()).contains(&n) {
            return None;
        }
        let mut out = Vec::new();
        let mut rest = n;
        if self.system == NumberSystem::Place {
            while rest > 0 {
                out.push(*self.signs.get(&(rest % self.base))?);
                rest /= self.base;
            }
            out.reverse();
        } else {
            for (&value, &sign) in self.signs.iter().rev() {
                while value > 0 && rest >= value {
                    out.push(sign);
                    rest -= value;
                }
            }
        }
        Some(out)
    }

    /// The number that some signs write.
    #[must_use]
    pub fn read(&self, signs: &[SignId]) -> Option<u32> {
        let value = |id: &SignId| self.signs.iter().find(|s| s.1 == id).map(|s| *s.0);
        signs.iter().try_fold(0u32, |sum, id| {
            let sum = match self.system {
                NumberSystem::Place => sum.checked_mul(self.base)?,
                NumberSystem::Additive | NumberSystem::Alphabetic => sum,
            };
            sum.checked_add(value(id)?)
        })
    }
}
