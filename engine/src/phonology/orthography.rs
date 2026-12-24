//! Romanization: one scheme of Latin letters for a whole family, and what
//! each language uses of it.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::inventory::Inventory;
use super::ipa::ALL_SEGMENTS;
use super::segment::{Airstream, Consonant, Phonation, Secondary, Segment, Vowel};
use super::word::{Tone, Word};
use crate::rng::Stream;

/// Joins the letters of an affricate or a doubly articulated stop.
const TIE: char = '\u{0361}';
/// Tells a sound from the others when all its letters are taken. The data
/// uses this tilde below for nothing else.
const LAST_RESORT: char = '\u{0330}';

/// Whether tone is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ToneMarks {
    Accents,
    /// The language has no tones.
    #[default]
    None,
}

/// One set of alternative spellings.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub ipa: Segment,
    pub options: Vec<String>,
}

/// The marks a family's scheme can draw from.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkOptions {
    pub long_vowel: Vec<String>,
    pub nasal_vowel: Vec<String>,
    /// For nasal vowels in a family with tones.
    pub nasal_with_tone: String,
    pub aspirated: Vec<String>,
    pub breathy: Vec<String>,
    pub ejective: Vec<String>,
    pub labialized: Vec<String>,
    pub palatalized: Vec<String>,
}

impl MarkOptions {
    fn draw(&self, tones: bool, rng: &mut Stream) -> Marks {
        let mut pick = |options: &[String]| rng.choose(options).cloned().unwrap_or_default();
        let mut marks = Marks {
            long_vowel: pick(&self.long_vowel),
            nasal_vowel: pick(&self.nasal_vowel),
            aspirated: pick(&self.aspirated),
            breathy: pick(&self.breathy),
            ejective: pick(&self.ejective),
            labialized: pick(&self.labialized),
            palatalized: pick(&self.palatalized),
        };
        if tones {
            marks.nasal_vowel.clone_from(&self.nasal_with_tone);
        }
        marks
    }
}

/// What an old and faulty romanization is made from.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarlierData {
    pub styles: Vec<BTreeMap<Segment, String>>,
    pub marks: MarkOptions,
    pub letters: BTreeMap<Segment, String>,
}

/// `data/romanization.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RomanizationData {
    pub styles: Vec<BTreeMap<Segment, String>>,
    pub variants: Vec<Variant>,
    pub marks: MarkOptions,
    /// Sounds that get their letters before all others.
    pub plain: BTreeMap<Segment, String>,
    /// The letters every other sound can have, best first.
    pub letters: BTreeMap<Segment, Vec<String>>,
    pub earlier: EarlierData,
}

/// What is added to a letter for each feature it does not show itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Marks {
    pub long_vowel: String,
    pub nasal_vowel: String,
    pub aspirated: String,
    pub breathy: String,
    pub ejective: String,
    pub labialized: String,
    pub palatalized: String,
}

/// A romanization. That of a family can write every sound there is, each in
/// a way of its own; an earlier one writes many alike.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Romanization {
    /// The letter of each sound without length, nasality, aspiration, or
    /// ejective or secondary articulation, which `marks` add.
    pub letters: BTreeMap<Segment, String>,
    pub marks: Marks,
}

/// What a language uses of its family's romanization.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Orthography {
    /// Phoneme (IPA) to spelling.
    pub spellings: BTreeMap<Segment, String>,
    pub tone_marks: ToneMarks,
}

/// The base letter of a segment: its IPA without length, aspiration,
/// ejective or secondary marks.
#[must_use]
pub fn base(seg: Segment) -> Segment {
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

/// Every sound that needs a letter.
fn bases() -> BTreeSet<Segment> {
    ALL_SEGMENTS.iter().copied().map(base).collect()
}

impl Romanization {
    /// Draws a scheme for the languages of `family`. The languages of
    /// `neighbours` are written in it too, but have less say. `tones` tells
    /// whether any of them has tones.
    pub fn draw(
        data: &RomanizationData,
        family: &[Inventory],
        neighbours: &[Inventory],
        tones: bool,
        rng: &mut Stream,
    ) -> Self {
        let mut first: BTreeMap<Segment, String> =
            rng.choose(&data.styles).cloned().unwrap_or_default();
        for v in &data.variants {
            if let Some(o) = rng.choose(&v.options) {
                first.insert(v.ipa, o.clone());
            }
        }
        let marks = data.marks.draw(tones, rng);

        let used = |languages: &[Inventory]| -> Vec<BTreeSet<Segment>> {
            let of = |i: &Inventory| i.all().map(base).collect();
            languages.iter().map(of).collect()
        };
        let (family, neighbours) = (used(family), used(neighbours));
        let count = |languages: &[BTreeSet<Segment>], s: Segment| {
            languages.iter().filter(|l| l.contains(&s)).count()
        };
        let mut order: Vec<Segment> = bases().into_iter().collect();
        // Sounds that nobody has come last, plain or not.
        order.sort_by_cached_key(|&s| {
            let (own, others) = (count(&family, s), count(&neighbours, s));
            let plain = data.plain.contains_key(&s);
            (own + others == 0, !plain, Reverse(own), Reverse(others), s)
        });
        let mut taken: BTreeSet<String> = BTreeSet::new();
        let mut letters = BTreeMap::new();
        for s in order {
            let wanted = (first.get(&s).into_iter())
                .chain(data.plain.get(&s))
                .chain(data.letters.get(&s).into_iter().flatten());
            let free = wanted.into_iter().find(|l| !taken.contains(*l)).cloned();
            let letter = free.unwrap_or_else(|| {
                let mut l = s.to_string();
                while taken.contains(&l) {
                    l.push(LAST_RESORT);
                }
                l
            });
            taken.insert(letter.clone());
            letters.insert(s, letter);
        }
        Self { letters, marks }
    }

    /// Draws an old romanization, with the faults of its kind.
    pub fn draw_earlier(data: &EarlierData, rng: &mut Stream) -> Self {
        let mut letters = data.letters.clone();
        letters.extend(rng.choose(&data.styles).cloned().unwrap_or_default());
        let marks = data.marks.draw(false, rng);
        Self { letters, marks }
    }

    /// Writes one sound.
    #[must_use]
    pub fn spell(&self, seg: Segment) -> String {
        let b = base(seg);
        let mut s = (self.letters.get(&b).cloned()).unwrap_or_else(|| b.to_string());
        let marks = &self.marks;
        match seg {
            Segment::Vowel(v) => {
                if v.nasal {
                    s.push_str(&marks.nasal_vowel);
                }
                if v.long {
                    s.push_str(&marks.long_vowel);
                }
            }
            Segment::Consonant(c) => {
                if c.long {
                    // Of tied letters only the first is doubled.
                    let doubled = s.split(TIE).next().unwrap_or_default().to_owned();
                    s.insert_str(0, &doubled);
                }
                match (c.airstream, c.phonation) {
                    (Airstream::Ejective, _) => s.push_str(&marks.ejective),
                    (_, Phonation::Aspirated) => s.push_str(&marks.aspirated),
                    (_, Phonation::Breathy) => s.push_str(&marks.breathy),
                    _ => {}
                }
                match c.secondary {
                    Secondary::None => {}
                    Secondary::Labialized => s.push_str(&marks.labialized),
                    Secondary::Palatalized => s.push_str(&marks.palatalized),
                }
            }
        }
        s
    }

    /// What a language with these sounds uses of the scheme.
    pub fn orthography(
        &self,
        sounds: impl IntoIterator<Item = Segment>,
        tonal: bool,
    ) -> Orthography {
        Orthography {
            spellings: sounds.into_iter().map(|s| (s, self.spell(s))).collect(),
            tone_marks: if tonal {
                ToneMarks::Accents
            } else {
                ToneMarks::None
            },
        }
    }
}

impl Tone {
    /// The accent that writes the tone; the mid tone has none.
    #[must_use]
    pub const fn accent(self) -> Option<char> {
        match self {
            Self::High => Some('\u{0301}'),
            Self::Mid => None,
            Self::Low => Some('\u{0300}'),
            Self::Rising => Some('\u{030C}'),
            Self::Falling => Some('\u{0302}'),
        }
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
        let mut spelled = self.spell_segment(seg);
        if self.tone_marks == ToneMarks::Accents {
            // A vowel is one letter, so the accent stands over its marks.
            spelled.extend(tone.and_then(Tone::accent));
        }
        spelled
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

    /// Spells a word as a name: with a capital for its first letter that has
    /// one.
    #[must_use]
    pub fn spell_name(&self, word: &Word) -> String {
        let s = self.spell(word);
        let has_capital = |c: char| !c.to_uppercase().eq([c]);
        match s.char_indices().find(|&(_, c)| has_capital(c)) {
            Some((i, c)) => {
                let rest = &s[i + c.len_utf8()..];
                s[..i]
                    .chars()
                    .chain(c.to_uppercase())
                    .chain(rest.chars())
                    .collect()
            }
            None => s,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::phonology::ipa::parse_segments;
    use crate::rng::Seed;

    fn data() -> RomanizationData {
        let cat = Catalogue::load_default().expect("data loads");
        cat.romanization
    }

    fn sounds(ipa: &str) -> Inventory {
        Inventory::from_segments(parse_segments(ipa).expect("IPA"))
    }

    fn draw(family: &[Inventory], seed: u64) -> Romanization {
        let mut rng = Stream::new(Seed(seed), "test");
        Romanization::draw(&data(), family, &[], false, &mut rng)
    }

    #[test]
    fn every_sound_has_letters_in_the_data() {
        let d = data();
        for s in bases() {
            let (plain, other) = (d.plain.contains_key(&s), d.letters.contains_key(&s));
            assert!(plain != other, "{s}");
            assert!(d.earlier.letters.contains_key(&s), "{s}");
        }
        let written = d.letters.values().flatten().chain(d.plain.values());
        assert!(written.into_iter().all(|l| !l.contains(LAST_RESORT)));
    }

    /// Whatever the family, no two sounds are written alike.
    #[test]
    fn no_two_sounds_share_a_spelling() {
        let families = ["", "ptkaiu", "t̪d̪ʃt͡ʃd͡ʒjɲŋʔɛɔɪʊəɘɤ", "χʁɢɴɳɦɸβœʏʉɵɾɹʀ"];
        for ipa in families {
            for seed in 0..40 {
                let r = draw(&[sounds(ipa)], seed);
                let mut seen: BTreeMap<String, Segment> = BTreeMap::new();
                for &s in ALL_SEGMENTS.iter() {
                    if let Some(other) = seen.insert(r.spell(s), s) {
                        panic!(
                            "{ipa:?} seed {seed}: /{s}/ and /{other}/ are {}",
                            r.spell(s)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn letters_go_to_the_sounds_that_need_them_most() {
        // Nothing else wants the plain letter.
        let r = draw(&[sounds("tɛa")], 1);
        assert_eq!(r.spell(sounds("ɛ").vowels[0]), "e");
        // /e/ has it, in however few languages.
        let (many, one) = (sounds("tɛa"), sounds("tea"));
        let r = draw(&[many.clone(), many, one], 1);
        assert_eq!(r.spell(sounds("ɛ").vowels[0]), "ẹ");
        // Of two sounds, that of more languages gets the diacritic and the
        // other the letter of its own.
        let (many, one) = (sounds("təa"), sounds("tɘa"));
        let r = draw(&[many.clone(), many, one], 1);
        assert_eq!(r.spell(sounds("ə").vowels[0]), "ë");
    }

    #[test]
    fn marks_and_tones_are_added_in_order() {
        let word: Word = "ʃʷːãː˥".parse().expect("a word");
        let all: BTreeSet<Segment> = word.segments().into_iter().collect();
        let mut r = draw(&[Inventory::from_segments(all.iter().copied())], 1);
        r.letters.insert(base(word.segments()[0]), "š".to_owned());
        r.marks.nasal_vowel = "\u{0328}".to_owned();
        let o = r.orthography(all, true);
        assert_eq!(o.spell(&word), "ššʷa\u{0328}\u{0304}\u{0301}");
        assert_eq!(o.spell_name(&word), "Ššʷa\u{0328}\u{0304}\u{0301}");
    }
}
