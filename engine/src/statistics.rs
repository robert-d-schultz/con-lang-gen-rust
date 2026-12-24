//! What the lexicon shows of the phonemes: how often each occurs, where it
//! stands, and which words tell it from its neighbours.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lexicon::{LexemeId, Lexicon};
use crate::phonology::inventory::Inventory;
use crate::phonology::segment::{Airstream, Consonant, Phonation, Secondary, Segment, Vowel};
use crate::phonology::word::{Tone, Word};

/// How often a phoneme occurs in the citation forms of the lexicon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PhonemeCount {
    pub phoneme: Segment,
    pub count: u32,
    /// How many words begin with it.
    pub initial: u32,
    /// How many words end in it.
    pub last: u32,
}

/// The kind of difference that a pair of sounds shows.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Contrast {
    Voicing,
    Aspiration,
    /// Ejective or implosive against plain.
    Glottalization,
    /// Labialized or palatalized against plain.
    SecondaryArticulation,
    ConsonantLength,
    /// Neighbouring places of articulation, all else being equal.
    Place,
    /// Two liquids, such as /l/ and /r/.
    Liquids,
    /// Neighbouring heights, all else being equal.
    VowelHeight,
    /// Front against back, rounded against unrounded, at one height.
    VowelBackness,
    VowelLength,
    Nasality,
    Tone,
    Stress,
}

impl Contrast {
    /// English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Voicing => "voicing",
            Self::Aspiration => "aspiration",
            Self::Glottalization => "glottalization",
            Self::SecondaryArticulation => "secondary articulation",
            Self::ConsonantLength => "consonant length",
            Self::Place => "place",
            Self::Liquids => "liquids",
            Self::VowelHeight => "vowel height",
            Self::VowelBackness => "vowel backness or rounding",
            Self::VowelLength => "vowel length",
            Self::Nasality => "nasality",
            Self::Tone => "tone",
            Self::Stress => "stress",
        }
    }
}

/// Two words that show a contrast.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MinimalPair {
    pub contrast: Contrast,
    /// The two sounds, unless the contrast is of tone or stress.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sounds: Option<[Segment; 2]>,
    /// The two tones, for a contrast of tone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tones: Option<[Tone; 2]>,
    pub words: [LexemeId; 2],
    /// Whether the words differ in nothing else. In a near-minimal pair the
    /// two sounds have the same neighbours, and the two tones are on the
    /// same syllable, but the words differ elsewhere too.
    pub exact: bool,
}

/// What the lexicon shows of the phonemes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Statistics {
    /// How many phonemes the citation forms hold in all.
    pub total: u32,
    /// Every phoneme of the inventory, in its order. One that occurs only in
    /// affixes counts 0.
    pub phonemes: Vec<PhonemeCount>,
    /// For each two neighbouring phonemes or tones, and for stress where it
    /// is not predictable, the pair of words that shows the contrast best,
    /// if any does.
    pub pairs: Vec<MinimalPair>,
}

/// What the only difference between two consonants is, if they have one.
fn consonant_contrast(a: Consonant, b: Consonant) -> Option<Contrast> {
    if (Consonant { long: b.long, ..a }) == b {
        return Some(Contrast::ConsonantLength);
    }
    if a.long || b.long {
        return None;
    }
    if (Consonant {
        phonation: b.phonation,
        ..a
    }) == b
    {
        return match (a.phonation, b.phonation) {
            (Phonation::Voiceless, Phonation::Voiced)
            | (Phonation::Voiced, Phonation::Voiceless) => Some(Contrast::Voicing),
            (Phonation::Voiceless, Phonation::Aspirated)
            | (Phonation::Aspirated, Phonation::Voiceless)
            | (Phonation::Voiced, Phonation::Breathy)
            | (Phonation::Breathy, Phonation::Voiced) => Some(Contrast::Aspiration),
            _ => None,
        };
    }
    if (Consonant {
        airstream: b.airstream,
        ..a
    }) == b
    {
        return Some(Contrast::Glottalization);
    }
    if (Consonant {
        secondary: b.secondary,
        ..a
    }) == b
    {
        let plain = [a.secondary, b.secondary].contains(&Secondary::None);
        return plain.then_some(Contrast::SecondaryArticulation);
    }
    if a.is_liquid() && b.is_liquid() {
        return Some(Contrast::Liquids);
    }
    let plain = a.airstream == Airstream::Pulmonic && a.secondary == Secondary::None;
    (plain
        && Consonant {
            place: b.place,
            ..a
        } == b)
        .then_some(Contrast::Place)
}

/// What the only difference between two vowels is, if they have one.
fn vowel_contrast(a: Vowel, b: Vowel) -> Option<Contrast> {
    if (Vowel { long: b.long, ..a }) == b {
        return Some(Contrast::VowelLength);
    }
    if (Vowel {
        nasal: b.nasal,
        ..a
    }) == b
    {
        return Some(Contrast::Nasality);
    }
    if a.long || a.nasal || b.long || b.nasal {
        return None;
    }
    if (a.backness, a.rounded) == (b.backness, b.rounded) {
        return Some(Contrast::VowelHeight);
    }
    (a.height == b.height).then_some(Contrast::VowelBackness)
}

/// The contrasts between neighbours in the inventory: of three places or
/// heights that differ in nothing else, the first and last are not compared.
fn contrasts(inventory: &Inventory) -> Vec<(Contrast, Segment, Segment)> {
    let all: Vec<Segment> = inventory.all().collect();
    let contrast = |a: Segment, b: Segment| match (a, b) {
        (Segment::Consonant(a), Segment::Consonant(b)) => consonant_contrast(a, b),
        (Segment::Vowel(a), Segment::Vowel(b)) => vowel_contrast(a, b),
        _ => None,
    };
    let mut out = Vec::new();
    for (i, &a) in all.iter().enumerate() {
        for (j, &b) in all.iter().enumerate().skip(i + 1) {
            let Some(kind) = contrast(a, b) else {
                continue;
            };
            let scale = matches!(
                kind,
                Contrast::Place | Contrast::VowelHeight | Contrast::VowelBackness
            );
            let between =
                |&c: &Segment| contrast(a, c) == Some(kind) && contrast(c, b) == Some(kind);
            if !(scale && all[i + 1..j].iter().any(between)) {
                out.push((kind, a, b));
            }
        }
    }
    out.sort_by_key(|(kind, ..)| *kind);
    out
}

/// A word taken apart for comparison.
struct Shown {
    id: LexemeId,
    segments: Vec<Segment>,
    /// The length of each syllable's onset and coda.
    shape: Vec<(usize, usize)>,
    tones: Vec<Option<Tone>>,
    stress: Option<usize>,
}

impl Shown {
    fn new(id: LexemeId, word: &Word) -> Self {
        Self {
            id,
            segments: word.segments(),
            shape: word
                .syllables
                .iter()
                .map(|s| (s.onset.len(), s.coda.len()))
                .collect(),
            tones: word.syllables.iter().map(|s| s.tone).collect(),
            stress: word.stress,
        }
    }

    /// The segments before and after place `i`; `None` at a word's edge.
    fn neighbours(&self, i: usize) -> (Option<Segment>, Option<Segment>) {
        let before = i.checked_sub(1).and_then(|j| self.segments.get(j));
        (before.copied(), self.segments.get(i + 1).copied())
    }

    /// How much two words differ around places that are compared, counting
    /// outwards from them.
    fn unlikeness(&self, i: usize, other: &Self, j: usize) -> usize {
        let (a, b) = (&self.segments, &other.segments);
        let side = |x: &mut dyn Iterator<Item = &Segment>,
                    y: &mut dyn Iterator<Item = &Segment>| {
            let mut n = 0;
            loop {
                match (x.next(), y.next()) {
                    (None, None) => return n,
                    (x, y) => n += usize::from(x != y),
                }
            }
        };
        side(&mut a[..i].iter().rev(), &mut b[..j].iter().rev())
            + side(&mut a[i + 1..].iter(), &mut b[j + 1..].iter())
            + usize::from(self.stress != other.stress)
            + usize::from(self.tones != other.tones)
    }
}

/// The only place where two lists of one length differ.
fn only_difference<T: PartialEq>(a: &[T], b: &[T]) -> Option<usize> {
    if a.len() != b.len() {
        return None;
    }
    let mut places = (0..a.len()).filter(|&i| a[i] != b[i]);
    let first = places.next()?;
    places.next().is_none().then_some(first)
}

/// The words closest to a minimal pair for two sounds, where the sounds
/// have the same neighbours.
fn near_pair(words: &[Shown], a: Segment, b: Segment) -> Option<[LexemeId; 2]> {
    let places = |s: Segment| {
        words.iter().flat_map(move |w| {
            let here = w.segments.iter().enumerate().filter(move |(_, x)| **x == s);
            here.map(move |(i, _)| (w, i))
        })
    };
    let mut around: BTreeMap<_, Vec<(&Shown, usize)>> = BTreeMap::new();
    for (w, i) in places(b) {
        around.entry(w.neighbours(i)).or_default().push((w, i));
    }
    let mut best: Option<(usize, [LexemeId; 2])> = None;
    for (w, i) in places(a) {
        for (x, j) in around.get(&w.neighbours(i)).into_iter().flatten() {
            let score = w.unlikeness(i, x, *j);
            if w.id != x.id && best.is_none_or(|(s, _)| score < s) {
                best = Some((score, [w.id, x.id]));
            }
        }
    }
    best.map(|(_, words)| words)
}

/// The words closest to a minimal pair for two tones, which stand on the
/// same syllable at the same place.
fn near_tones(words: &[(LexemeId, &Word)], a: Tone, b: Tone) -> Option<[LexemeId; 2]> {
    let mut best: Option<(usize, [LexemeId; 2])> = None;
    for (id, w) in words {
        for (other, x) in words {
            if id == other || w.len() != x.len() {
                continue;
            }
            let found = w.syllables.iter().zip(&x.syllables).any(|(s, t)| {
                (s.tone, t.tone) == (Some(a), Some(b)) && s.segments().eq(t.segments())
            });
            let score = w
                .syllables
                .iter()
                .zip(&x.syllables)
                .filter(|(s, t)| s != t)
                .count();
            if found && best.is_none_or(|(n, _)| score < n) {
                best = Some((score, [*id, *other]));
            }
        }
    }
    best.map(|(_, words)| words)
}

/// Every exact minimal pair of the lexicon, the first for each contrast.
#[derive(Default)]
struct Exact {
    sounds: BTreeMap<(Segment, Segment), [LexemeId; 2]>,
    tones: BTreeMap<(Tone, Tone), [LexemeId; 2]>,
    stress: Option<[LexemeId; 2]>,
}

fn exact_pairs(words: &[Shown]) -> Exact {
    let mut out = Exact::default();
    let mut groups: BTreeMap<&[(usize, usize)], Vec<&Shown>> = BTreeMap::new();
    for w in words {
        groups.entry(&w.shape).or_default().push(w);
    }
    for group in groups.values() {
        for (i, a) in group.iter().enumerate() {
            for b in &group[i + 1..] {
                let same_sounds = a.segments == b.segments;
                match (same_sounds, a.tones == b.tones, a.stress == b.stress) {
                    (false, true, true) => {
                        if let Some(at) = only_difference(&a.segments, &b.segments) {
                            let (x, y) = (a.segments[at], b.segments[at]);
                            let (key, ids) = ordered((x, a.id), (y, b.id));
                            out.sounds.entry(key).or_insert(ids);
                        }
                    }
                    (true, false, true) => {
                        if let Some(at) = only_difference(&a.tones, &b.tones)
                            && let (Some(x), Some(y)) = (a.tones[at], b.tones[at])
                        {
                            let (key, ids) = ordered((x, a.id), (y, b.id));
                            out.tones.entry(key).or_insert(ids);
                        }
                    }
                    (true, true, false) => {
                        out.stress.get_or_insert([a.id, b.id]);
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

fn ordered<T: Ord>(a: (T, LexemeId), b: (T, LexemeId)) -> ((T, T), [LexemeId; 2]) {
    if a.0 <= b.0 {
        ((a.0, b.0), [a.1, b.1])
    } else {
        ((b.0, a.0), [b.1, a.1])
    }
}

/// Counts the phonemes of a lexicon and finds its minimal pairs.
#[must_use]
pub fn count(inventory: &Inventory, tones: &[Tone], lexicon: &Lexicon) -> Statistics {
    let words: Vec<Shown> = lexicon
        .lexemes
        .iter()
        .map(|l| Shown::new(l.id, &l.form))
        .collect();
    let mut counts: BTreeMap<Segment, PhonemeCount> = inventory
        .all()
        .map(|phoneme| {
            let none = PhonemeCount {
                phoneme,
                count: 0,
                initial: 0,
                last: 0,
            };
            (phoneme, none)
        })
        .collect();
    for w in &words {
        for (i, s) in w.segments.iter().enumerate() {
            if let Some(c) = counts.get_mut(s) {
                c.count += 1;
                c.initial += u32::from(i == 0);
                c.last += u32::from(i + 1 == w.segments.len());
            }
        }
    }
    let exact = exact_pairs(&words);
    let mut pairs = Vec::new();
    for (contrast, a, b) in contrasts(inventory) {
        let (key, _) = ordered((a, LexemeId(0)), (b, LexemeId(0)));
        let found = exact.sounds.get(&key).copied();
        if let Some(words) = found.or_else(|| near_pair(&words, key.0, key.1)) {
            pairs.push(MinimalPair {
                contrast,
                sounds: Some([key.0, key.1]),
                tones: None,
                words,
                exact: found.is_some(),
            });
        }
    }
    let forms: Vec<(LexemeId, &Word)> = lexicon.lexemes.iter().map(|l| (l.id, &l.form)).collect();
    for (i, &a) in tones.iter().enumerate() {
        for &b in &tones[i + 1..] {
            let (key, _) = ordered((a, LexemeId(0)), (b, LexemeId(0)));
            let found = exact.tones.get(&key).copied();
            if let Some(words) = found.or_else(|| near_tones(&forms, key.0, key.1)) {
                pairs.push(MinimalPair {
                    contrast: Contrast::Tone,
                    sounds: None,
                    tones: Some([key.0, key.1]),
                    words,
                    exact: found.is_some(),
                });
            }
        }
    }
    if let Some(words) = exact.stress {
        pairs.push(MinimalPair {
            contrast: Contrast::Stress,
            sounds: None,
            tones: None,
            words,
            exact: true,
        });
    }
    let phonemes: Vec<PhonemeCount> = inventory
        .all()
        .filter_map(|s| counts.get(&s).copied())
        .collect();
    Statistics {
        total: phonemes.iter().map(|c| c.count).sum(),
        phonemes,
        pairs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::catalogue::PartOfSpeech;
    use crate::lexicon::{Lexeme, Origin};

    fn lexicon(words: &[&str]) -> Lexicon {
        Lexicon {
            lexemes: (0..)
                .zip(words)
                .map(|(i, w)| Lexeme {
                    id: LexemeId(i),
                    concepts: Vec::new(),
                    pos: PartOfSpeech::Noun,
                    form: w.parse().expect("word parses"),
                    origin: Origin::ProtoRoot,
                    built: None,
                    gender: None,
                    class: None,
                })
                .collect(),
            colour_stage: "V".to_owned(),
            kinship: std::collections::BTreeMap::new(),
        }
    }

    fn pairs(words: &[&str], tones: &[Tone]) -> Vec<(Contrast, String, String, bool)> {
        let lexicon = lexicon(words);
        let all = lexicon.lexemes.iter().flat_map(|l| l.form.segments());
        let inventory = Inventory::from_segments(all);
        let word = |id: LexemeId| lexicon.get(id).expect("known").form.to_string();
        count(&inventory, tones, &lexicon)
            .pairs
            .iter()
            .map(|p| (p.contrast, word(p.words[0]), word(p.words[1]), p.exact))
            .collect()
    }

    #[test]
    fn a_minimal_pair_is_preferred_to_a_near_one() {
        let got = pairs(&["ˈpa.ta", "ˈba.ti", "ˈba.ta"], &[]);
        assert!(got.contains(&(Contrast::Voicing, "ˈpa.ta".into(), "ˈba.ta".into(), true)));
        // /p/ and /t/ never stand between the same sounds.
        assert!(got.iter().all(|(c, ..)| *c != Contrast::Place));
        let got = pairs(&["ˈpa.ta", "ˈba.ti"], &[]);
        assert!(got.contains(&(Contrast::Voicing, "ˈpa.ta".into(), "ˈba.ti".into(), false)));
        // Nothing alike around p and b.
        let got = pairs(&["ˈpa.ta", "ˈti.bi"], &[]);
        assert!(got.iter().all(|(c, ..)| *c != Contrast::Voicing), "{got:?}");
    }

    #[test]
    fn tone_and_stress_have_pairs_of_their_own() {
        let two = [Tone::High, Tone::Low];
        let got = pairs(&["ma˥.ta˩", "ma˥.ta˥"], &two);
        assert_eq!(
            got,
            [(Contrast::Tone, "ma˥.ta˥".into(), "ma˥.ta˩".into(), true)]
        );
        let got = pairs(&["ˈma.ta", "ma.ˈta"], &[]);
        assert!(got.contains(&(Contrast::Stress, "ˈma.ta".into(), "ma.ˈta".into(), true)));
    }

    #[test]
    fn only_neighbours_on_a_scale_are_compared() {
        let all = "pa.ta.ka.pi.pe.pɛ";
        let kinds: Vec<(String, String)> = {
            let l = lexicon(&[all]);
            let inv = Inventory::from_segments(l.lexemes[0].form.segments());
            contrasts(&inv)
                .iter()
                .map(|(_, a, b)| (a.to_string(), b.to_string()))
                .collect()
        };
        let has = |a: &str, b: &str| {
            kinds.contains(&(a.into(), b.into())) || kinds.contains(&(b.into(), a.into()))
        };
        assert!(
            has("p", "t") && has("t", "k") && !has("p", "k"),
            "{kinds:?}"
        );
        assert!(
            has("i", "e") && has("e", "ɛ") && !has("i", "ɛ"),
            "{kinds:?}"
        );
    }

    #[test]
    fn places_in_the_word_are_counted() {
        let l = lexicon(&["ˈkat", "ˈta.ka"]);
        let inv = Inventory::from_segments(l.lexemes.iter().flat_map(|l| l.form.segments()));
        let s = count(&inv, &[], &l);
        assert_eq!(s.total, 7);
        let t = s.phonemes.iter().find(|c| c.phoneme.to_string() == "t");
        let t = t.expect("counted");
        assert_eq!((t.count, t.initial, t.last), (2, 1, 1));
    }
}
