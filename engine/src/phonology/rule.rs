//! Phonological rewrite rules, `A > B / X _ Y`.
//!
//! One rule type serves both synchronic allophony and diachronic sound laws.
//! `A` is a natural class, a literal segment, or `Ø` (insertion); `B` is a
//! feature edit, a literal segment, or `Ø` (deletion); `X` and `Y` are
//! sequences of classes, literals, the word boundary `#` and the syllable
//! boundary `σ`. Two neighbours change places in a rule whose `A` is two
//! items and whose `B` is `2 1`.
//!
//! Notation, as it appears in `data/` catalogues and in the record:
//!
//! ```text
//! [-sonorant -voice] > [+voice] / V _ V      intervocalic voicing
//! [+nasal] > [place=@next] / _ C             nasal place assimilation
//! k > t͡ʃ / _ [+front +syllabic]              velar palatalization
//! V > Ø / _ #                                apocope
//! Ø > ə / C _ C                              epenthesis
//! C > Ø / C _ σ C                            cluster simplification
//! V r > 2 1 / C _ C                          metathesis
//! o > ɔ / ɛ … _                              vowel harmony
//! ```
//!
//! Inside brackets: `±feature` for the binary features in [`Binary`],
//! `place=…`, `manner=…`, `phonation=…`, `airstream=…`, `secondary=…`,
//! `height=…`, `backness=…`; in a class also `±stress`, which a vowel matches
//! when its syllable has any stress (or none), and `±main`, which it matches
//! when it has (or has not) the main stress; `tone=…`, a tone by name or
//! `none`, which a class finds on a vowel and an edit gives it; in an edit
//! also `raise`,
//! `lower`, `advance`, `retract`, and `attribute=@next` / `attribute=@prev`
//! to copy a feature from a neighbour (assimilation). `C` and `V` abbreviate
//! `[-syllabic]` and `[+syllabic]`.
//!
//! Changes and insertions apply simultaneously: every environment is checked
//! against the input, then all changes are made at once. Deletions apply
//! from left to right, each to what the ones before it left. So a loss that
//! would remove its own surroundings alternates, as syncope does: Old Irish
//! lost every second vowel, not every vowel in a row. A feature edit that
//! would yield a segment the engine does not model leaves that segment
//! unchanged, so application is total.
//!
//! `…` beside `_` stands for any sounds that match neither `A` nor the item
//! on its other side: of the sounds that do match, that item is the nearest.
//! Such a rule spreads. It applies to one sound after another, outwards from
//! that item, each seeing what became of those before it.
//!
//! A rule applies to a string of [`Carrier`]s: plain segments, or segments
//! that carry stress, tone and other marks through the change. Each end of
//! the string is either a word edge, which `#` matches, or open (an affix's
//! stem side), which nothing matches. `σ` matches wherever a syllable begins
//! or ends, a word edge included. A cluster between two vowels is divided
//! by the onsets the language allows (see [`Frame`]): the second syllable
//! takes the longest one.

use serde::{Deserialize, Serialize};

use super::ipa;
use super::prosody::Rhythm;
use super::segment::{
    Airstream, Articulator, Backness, Binary, Consonant, Height, Manner, Phonation, Place,
    Secondary, Segment, Sonority, Vowel,
};
use super::word::Tone;

/// One feature condition (in a class) or assignment (in an edit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeatureSpec {
    Binary(Binary, bool),
    /// `±stress`: whether the segment's syllable has main or secondary
    /// stress. Only a class can mention it; it is a property of the word,
    /// not of the segment.
    Stress(bool),
    /// `±main`: whether the segment's syllable has the main stress.
    MainStress(bool),
    /// `tone=…`: the tone of the segment's syllable. Like stress, it belongs
    /// to the word, but a rule can change it.
    Tone(Option<Tone>),
    Place(Place),
    Manner(Manner),
    Phonation(Phonation),
    Airstream(Airstream),
    Secondary(Secondary),
    Height(Height),
    Backness(Backness),
}

/// How strongly a syllable is stressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StressDegree {
    Unstressed,
    Secondary,
    Main,
}

/// What a rule can know of a segment besides the segment itself; a condition
/// on what is not known matches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// How its syllable is stressed.
    pub stress: Option<StressDegree>,
    /// Its syllable's tone, which may be known to be none.
    pub tone: Option<Option<Tone>>,
}

/// A natural class: the segments matching every spec. Empty matches all.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct NaturalClass(pub Vec<FeatureSpec>);

/// What a rule's target or environment position matches.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pattern {
    Class(NaturalClass),
    Segment(Segment),
}

/// One position of an environment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnvItem {
    /// `#`: the edge of the word.
    Boundary,
    /// `σ`: the edge of a syllable.
    Syllable,
    /// `…`: any sounds that match neither the target nor the next item
    /// outwards. It stands beside the target only.
    Distance,
    Pattern(Pattern),
}

/// Which neighbour an assimilation copies from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Prev,
    Next,
}

/// A feature a segment can copy from its neighbour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Attribute {
    Place,
    Voice,
    Round,
    Nasal,
    Backness,
    Height,
}

impl Attribute {
    const ALL: [Self; 6] = [
        Self::Place,
        Self::Voice,
        Self::Round,
        Self::Nasal,
        Self::Backness,
        Self::Height,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Place => "place",
            Self::Voice => "voice",
            Self::Round => "round",
            Self::Nasal => "nasal",
            Self::Backness => "backness",
            Self::Height => "height",
        }
    }
}

/// One edit to a segment's features.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Edit {
    Set(FeatureSpec),
    /// Vowel one height step closer.
    Raise,
    /// Vowel one height step more open.
    Lower,
    /// Vowel one step towards the front.
    Advance,
    /// Vowel one step towards the back.
    Retract,
    Copy(Attribute, Side),
}

impl Edit {
    /// Whether it changes the sound itself, and the same way everywhere.
    const fn is_plain(&self) -> bool {
        !matches!(self, Self::Copy(..) | Self::Set(FeatureSpec::Tone(_)))
    }
}

/// The left-hand side of a rule.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Target {
    /// `Ø`: insertion between segments.
    Nothing,
    Pattern(Pattern),
    /// Two neighbours, which only a metathesis rewrites.
    Pair(Pattern, Pattern),
}

impl Target {
    /// Whether any of what it matches is of a kind.
    fn has(&self, of_kind: impl Fn(&Pattern) -> bool) -> bool {
        match self {
            Self::Nothing => false,
            Self::Pattern(p) => of_kind(p),
            Self::Pair(a, b) => of_kind(a) || of_kind(b),
        }
    }
}

/// The right-hand side of a rule.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Output {
    /// `Ø`: deletion.
    Nothing,
    Edits(Vec<Edit>),
    Segment(Segment),
    /// `2 1`: the two of a [`Target::Pair`] change places.
    Swapped,
}

/// A rewrite rule `target > output / left _ right`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rule {
    pub target: Target,
    pub output: Output,
    pub left: Vec<EnvItem>,
    pub right: Vec<EnvItem>,
}

/// A rule string the engine cannot read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    #[error("rule {0:?} must look like `A > B` or `A > B / X _ Y`")]
    Shape(String),
    #[error("unknown feature {0:?}")]
    Feature(String),
    #[error("unknown value {value:?} for {attribute}")]
    Value { attribute: String, value: String },
    #[error("{0:?} is not a segment, class or boundary")]
    Item(String),
    #[error("insertion (Ø > …) needs a literal segment as output")]
    Insertion,
    #[error("two neighbours can only change places: `A B > 2 1`")]
    Pair,
    #[error("`…` stands beside `_`, with a sound beyond it, where one sound changes")]
    Distance,
    #[error("feature {0} cannot be assigned by an edit")]
    NotAssignable(String),
}

// ---------------------------------------------------------------- matching

impl FeatureSpec {
    /// Whether `seg` has this feature value. A stress condition is not a
    /// property of the segment and always matches here.
    #[must_use]
    pub fn matches(self, seg: Segment) -> bool {
        self.matches_in(seg, Marks::default())
    }

    /// Whether `seg` has this feature value, where `marks` says what is known
    /// of its syllable.
    #[must_use]
    pub fn matches_in(self, seg: Segment, marks: Marks) -> bool {
        match (self, seg) {
            (Self::Stress(v), _) => {
                let stressed = |s| s != StressDegree::Unstressed;
                marks.stress.is_none_or(|s| stressed(s) == v)
            }
            (Self::MainStress(v), _) => marks.stress.is_none_or(|s| (s == StressDegree::Main) == v),
            (Self::Tone(t), _) => marks.tone.is_none_or(|own| own == t),
            (Self::Binary(f, v), s) => s.binary(f) == v,
            (Self::Place(p), Segment::Consonant(c)) => c.place == p,
            (Self::Manner(m), Segment::Consonant(c)) => c.manner == m,
            (Self::Phonation(p), Segment::Consonant(c)) => c.phonation == p,
            (Self::Airstream(a), Segment::Consonant(c)) => c.airstream == a,
            (Self::Secondary(x), Segment::Consonant(c)) => c.secondary == x,
            (Self::Height(h), Segment::Vowel(v)) => v.height == h,
            (Self::Backness(b), Segment::Vowel(v)) => v.backness == b,
            _ => false,
        }
    }
}

impl NaturalClass {
    /// `[-syllabic]`.
    #[must_use]
    pub fn consonant() -> Self {
        Self(vec![FeatureSpec::Binary(Binary::Syllabic, false)])
    }

    /// `[+syllabic]`.
    #[must_use]
    pub fn vowel() -> Self {
        Self(vec![FeatureSpec::Binary(Binary::Syllabic, true)])
    }

    /// Whether `seg` matches every spec (stress conditions aside).
    #[must_use]
    pub fn matches(&self, seg: Segment) -> bool {
        self.0.iter().all(|s| s.matches(seg))
    }

    /// Whether a segment with this stress matches every spec.
    #[must_use]
    pub fn matches_in(&self, seg: Segment, marks: Marks) -> bool {
        self.0.iter().all(|s| s.matches_in(seg, marks))
    }

    /// The class with but one of its vowels left in it.
    #[must_use]
    fn of_sound(&self, sound: Segment) -> Self {
        let mut specs = self.0.clone();
        if let Segment::Vowel(v) = sound {
            let own = [
                FeatureSpec::Height(v.height),
                FeatureSpec::Backness(v.backness),
                FeatureSpec::Binary(Binary::Round, v.rounded),
                FeatureSpec::Binary(Binary::Nasal, v.nasal),
                FeatureSpec::Binary(Binary::Long, v.long),
            ];
            specs.extend(own.into_iter().filter(|s| !self.0.contains(s)));
        }
        Self(specs)
    }

    /// Whether any spec is a stress condition.
    #[must_use]
    pub fn mentions_stress(&self) -> bool {
        self.0
            .iter()
            .any(|s| matches!(s, FeatureSpec::Stress(_) | FeatureSpec::MainStress(_)))
    }
}

impl Pattern {
    /// Whether `seg` matches (stress conditions aside).
    #[must_use]
    pub fn matches(&self, seg: Segment) -> bool {
        self.matches_in(seg, Marks::default())
    }

    /// Whether a segment with this stress matches.
    #[must_use]
    pub fn matches_in(&self, seg: Segment, marks: Marks) -> bool {
        match self {
            Self::Class(c) => c.matches_in(seg, marks),
            Self::Segment(s) => *s == seg,
        }
    }

    fn matches_unit<T: Carrier>(&self, unit: &T) -> bool {
        let marks = Marks {
            stress: unit.stress(),
            tone: unit.tone(),
        };
        self.matches_in(unit.segment(), marks)
    }

    /// Whether this is a class with a condition on tone.
    #[must_use]
    pub fn mentions_tone(&self) -> bool {
        let tone = |s: &FeatureSpec| matches!(s, FeatureSpec::Tone(_));
        matches!(self, Self::Class(c) if c.0.iter().any(tone))
    }

    /// Whether this is a class with a stress condition.
    #[must_use]
    pub fn mentions_stress(&self) -> bool {
        matches!(self, Self::Class(c) if c.mentions_stress())
    }
}

/// What lies beyond one end of the string a rule applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Edge {
    /// The edge of the word, which `#` matches.
    Word,
    /// More material the rule cannot see, such as an affix's stem: nothing
    /// matches there, not even `#`.
    Open,
}

/// What a rule needs to know about the string it applies to, besides the
/// segments: what lies beyond each end, how the language divides consonant
/// clusters between syllables, and which syllables have secondary stress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub left: Edge,
    pub right: Edge,
    /// The onsets of two or more consonants the language allows, sorted. A
    /// single consonant is always an onset.
    pub onsets: &'a [Vec<Segment>],
    /// The secondary stress of a language that has it.
    pub rhythm: Option<Rhythm>,
    /// Whether the language tells long consonants from short ones.
    pub long_consonants: bool,
}

impl<'a> Frame<'a> {
    /// A whole word of a language that allows these onset clusters.
    #[must_use]
    pub const fn word(onsets: &'a [Vec<Segment>]) -> Self {
        Self {
            left: Edge::Word,
            right: Edge::Word,
            onsets,
            rhythm: None,
            long_consonants: false,
        }
    }

    /// The same frame in a language that has long consonants, or has not.
    #[must_use]
    pub const fn with_long_consonants(self, long_consonants: bool) -> Self {
        Self {
            long_consonants,
            ..self
        }
    }

    /// The same frame in a language with this secondary stress.
    #[must_use]
    pub const fn with_rhythm(self, rhythm: Option<Rhythm>) -> Self {
        Self { rhythm, ..self }
    }
}

/// A whole word of a language with no onset clusters.
#[cfg(test)]
pub const WORD_EDGES: Frame<'static> = Frame::word(&[]);

/// How many consonants of a cluster between two vowels close the first
/// syllable, when the second takes the longest onset there is in `onsets`
/// (the Maximal Onset Principle). Rather than leave a cluster in the coda,
/// the second takes an obstruent or nasal with a liquid or glide after it,
/// which begins syllables more easily than any other cluster, even if no
/// word begins with it.
#[must_use]
pub fn coda_share(cluster: &[Segment], onsets: &[Vec<Segment>]) -> usize {
    let share = longest_onset(cluster, onsets);
    match cluster {
        [.., a, b] if share > 1 && is_easy_onset(*a, *b) => cluster.len() - 2,
        _ => share,
    }
}

/// Whether two consonants are an obstruent or nasal and a liquid or glide,
/// other than a coronal stop and a lateral, as in /tl/, which many languages
/// that have /tr/ and /kl/ are without.
#[must_use]
pub fn is_easy_onset(a: Segment, b: Segment) -> bool {
    let coronal_stop = a.consonant().is_some_and(|c| {
        c.place.articulator() == Articulator::Coronal
            && matches!(c.manner, Manner::Stop | Manner::Affricate)
    });
    let lateral = b.consonant().is_some_and(|c| c.lateral);
    !(coronal_stop && lateral)
        && a.sonority() <= Sonority::Nasal
        && matches!(b.sonority(), Sonority::Liquid | Sonority::Glide)
}

fn longest_onset(cluster: &[Segment], onsets: &[Vec<Segment>]) -> usize {
    (0..cluster.len())
        .find(|&k| {
            let onset = &cluster[k..];
            onset.len() == 1 || onsets.binary_search_by(|c| c.as_slice().cmp(onset)).is_ok()
        })
        .unwrap_or(cluster.len())
}

/// Where syllables begin or end in a string: entry `i` is the place before
/// unit `i`, and the last entry the end. Beyond an open edge nothing is
/// known, so no boundary is claimed there.
fn syllable_edges<T: Carrier>(units: &[T], frame: Frame<'_>) -> Vec<bool> {
    let segs: Vec<Segment> = units.iter().map(Carrier::segment).collect();
    let mut edges = vec![false; segs.len() + 1];
    let mut start = 0;
    let mut after_vowel = false;
    for (i, _) in segs.iter().enumerate().filter(|(_, s)| s.is_vowel()) {
        let share = coda_share(&segs[start..i], frame.onsets);
        // What an open edge's first cluster leaves over belongs to a
        // syllable out of sight; if nothing is left over, that syllable may
        // still claim part of it.
        if after_vowel || (frame.left == Edge::Open && share > 0) {
            edges[start + share] = true;
        }
        after_vowel = true;
        start = i + 1;
    }
    edges[0] = frame.left == Edge::Word;
    edges[segs.len()] = frame.right == Edge::Word;
    edges
}

/// Something a rule can rewrite: a segment, possibly with marks (stress,
/// tone, which morpheme it belongs to) that must follow it through a change.
pub trait Carrier: Copy {
    /// The segment itself.
    fn segment(&self) -> Segment;
    /// How its syllable is stressed, if known.
    fn stress(&self) -> Option<StressDegree>;
    /// The tone of its syllable, if known: `Some(None)` is known to be none.
    fn tone(&self) -> Option<Option<Tone>> {
        None
    }
    /// The same carrier with another tone, if it can bear one.
    #[must_use]
    fn with_tone(self, _: Option<Tone>) -> Self {
        self
    }
    /// The same carrier with or without secondary stress, which is worked
    /// out anew for each rule and never kept.
    #[must_use]
    fn with_secondary(self, secondary: bool) -> Self;
    /// The same carrier with its segment replaced, keeping its marks.
    #[must_use]
    fn replaced(&self, seg: Segment) -> Self;
    /// A newly inserted segment between `left` and `right`.
    fn inserted(seg: Segment, left: Option<&Self>, right: Option<&Self>) -> Self;
    /// Two neighbours in each other's places. What belongs to the place and
    /// not to the sound, such as the morpheme, stays where it was.
    #[must_use]
    fn swapped(first: Self, second: Self) -> [Self; 2] {
        [second, first]
    }
    /// Hands on what the string cannot be without, such as the word's stress,
    /// when `lost` has been deleted from it: `rest` is what is left, and `at`
    /// the place in it where `lost` stood.
    fn bequeathed(_lost: Self, _rest: &mut [Self], _at: usize) {}
}

impl Carrier for Segment {
    fn segment(&self) -> Segment {
        *self
    }
    fn stress(&self) -> Option<StressDegree> {
        None
    }
    fn with_secondary(self, _: bool) -> Self {
        self
    }
    fn replaced(&self, seg: Segment) -> Self {
        seg
    }
    fn inserted(seg: Segment, _: Option<&Self>, _: Option<&Self>) -> Self {
        seg
    }
}

/// Marks the vowels with secondary stress, if any has the main stress.
fn mark_secondary<T: Carrier>(units: &[T], rhythm: Rhythm) -> Vec<T> {
    let vowels: Vec<usize> = (0..units.len())
        .filter(|&i| units[i].segment().is_vowel())
        .collect();
    let mut out = units.to_vec();
    let main = |&i: &usize| units[i].stress() == Some(StressDegree::Main);
    if let Some(main) = vowels.iter().position(main) {
        for s in rhythm.syllables(vowels.len(), main) {
            let i = vowels[s];
            out[i] = out[i].with_secondary(true);
        }
    }
    out
}

/// Matches `items` leftwards, ending just before index `end` (exclusive).
/// `syllables` is [`syllable_edges`] of `units`.
fn match_left<T: Carrier>(
    items: &[EnvItem],
    units: &[T],
    end: usize,
    edge: Edge,
    syllables: &[bool],
) -> bool {
    let mut pos = end; // number of segments still available to the left
    for item in items.iter().rev() {
        match item {
            EnvItem::Boundary => {
                if pos != 0 || edge == Edge::Open {
                    return false;
                }
            }
            // It is bridged before the other items are matched.
            EnvItem::Distance => return false,
            EnvItem::Syllable => {
                if !syllables.get(pos).is_some_and(|e| *e) {
                    return false;
                }
            }
            EnvItem::Pattern(p) => {
                if pos == 0 || !p.matches_unit(&units[pos - 1]) {
                    return false;
                }
                pos -= 1;
            }
        }
    }
    true
}

/// Matches `items` rightwards, starting at index `start`. `syllables` is
/// [`syllable_edges`] of `units`.
fn match_right<T: Carrier>(
    items: &[EnvItem],
    units: &[T],
    start: usize,
    edge: Edge,
    syllables: &[bool],
) -> bool {
    let mut pos = start;
    for item in items {
        match item {
            EnvItem::Boundary => {
                if pos != units.len() || edge == Edge::Open {
                    return false;
                }
            }
            // It is bridged before the other items are matched.
            EnvItem::Distance => return false,
            EnvItem::Syllable => {
                if !syllables.get(pos).is_some_and(|e| *e) {
                    return false;
                }
            }
            EnvItem::Pattern(p) => {
                if pos >= units.len() || !p.matches_unit(&units[pos]) {
                    return false;
                }
                pos += 1;
            }
        }
    }
    true
}

// ---------------------------------------------------------------- editing

fn valid(seg: Segment) -> Option<Segment> {
    seg.is_valid().then_some(seg)
}

/// Assigns one feature value, or `None` if the result is not a segment the
/// engine models.
#[must_use]
pub fn assign(seg: Segment, spec: FeatureSpec) -> Option<Segment> {
    match seg {
        Segment::Vowel(v) => assign_vowel(v, spec).and_then(|v| valid(Segment::Vowel(v))),
        Segment::Consonant(c) => {
            assign_consonant(c, spec).and_then(|c| valid(Segment::Consonant(c)))
        }
    }
}

fn assign_vowel(mut v: Vowel, spec: FeatureSpec) -> Option<Vowel> {
    use FeatureSpec as F;
    match spec {
        F::Height(h) => v.height = h,
        F::Backness(b) => v.backness = b,
        F::Binary(Binary::Round | Binary::Labial, r) => v.rounded = r,
        F::Binary(Binary::Nasal, n) => v.nasal = n,
        F::Binary(Binary::Long, l) => v.long = l,
        F::Binary(Binary::High, true) => v.height = Height::Close,
        F::Binary(Binary::High, false) => {
            if v.height <= Height::NearClose {
                v.height = Height::CloseMid;
            }
        }
        F::Binary(Binary::Low, true) => v.height = Height::Open,
        F::Binary(Binary::Low, false) => {
            if v.height >= Height::NearOpen {
                v.height = Height::OpenMid;
            }
        }
        F::Stress(_) | F::MainStress(_) | F::Tone(_) => return None,
        F::Binary(Binary::Front, true) => v.backness = Backness::Front,
        F::Binary(Binary::Front, false) => {
            if v.backness == Backness::Front {
                v.backness = Backness::Central;
            }
        }
        F::Binary(Binary::Back, true) => v.backness = Backness::Back,
        F::Binary(Binary::Back, false) => {
            if v.backness == Backness::Back {
                v.backness = Backness::Central;
            }
        }
        _ => return None,
    }
    Some(v)
}

fn assign_consonant(mut c: Consonant, spec: FeatureSpec) -> Option<Consonant> {
    use FeatureSpec as F;
    use Manner as M;
    use Phonation as P;
    match spec {
        F::Place(p) => c.place = p,
        F::Manner(m) => {
            c.manner = m;
            if !m.is_obstruent() {
                c.phonation = P::Voiced;
                c.airstream = Airstream::Pulmonic;
            }
            if c.lateral && matches!(m, M::Stop | M::Nasal | M::Trill) {
                c.lateral = false;
            }
        }
        F::Phonation(p) => c.phonation = p,
        F::Airstream(a) => c.airstream = a,
        F::Secondary(s) => c.secondary = s,
        F::Binary(f, value) => assign_consonant_binary(&mut c, f, value)?,
        F::Height(_) | F::Backness(_) | F::Stress(_) | F::MainStress(_) | F::Tone(_) => {
            return None;
        }
    }
    Some(c)
}

fn assign_consonant_binary(c: &mut Consonant, f: Binary, value: bool) -> Option<()> {
    use Manner as M;
    use Phonation as P;
    match (f, value) {
        (Binary::Voice, true) => {
            if c.airstream == Airstream::Ejective {
                return None;
            }
            c.phonation = match c.phonation {
                P::Voiceless | P::Voiced => P::Voiced,
                P::Aspirated | P::Breathy => P::Breathy,
            };
        }
        (Binary::Voice, false) => {
            if c.airstream == Airstream::Implosive || !c.manner.is_obstruent() {
                return None;
            }
            c.phonation = match c.phonation {
                P::Voiceless | P::Voiced => P::Voiceless,
                P::Aspirated | P::Breathy => P::Aspirated,
            };
        }
        (Binary::SpreadGlottis, true) => {
            c.phonation = if c.phonation.is_voiced() {
                P::Breathy
            } else {
                P::Aspirated
            };
        }
        (Binary::SpreadGlottis, false) => {
            c.phonation = if c.phonation.is_voiced() {
                P::Voiced
            } else {
                P::Voiceless
            };
        }
        (Binary::ConstrictedGlottis, true) => {
            c.airstream = if c.phonation.is_voiced() {
                Airstream::Implosive
            } else {
                Airstream::Ejective
            };
        }
        (Binary::ConstrictedGlottis, false) => c.airstream = Airstream::Pulmonic,
        // Spirantizing a coronal stop gives the non-sibilant /θ ð/ (Spanish
        // [naða], Hebrew begadkefat); sibilants come from assibilation, which
        // is [+delrel]. Affricates keep their place: /t͡s/ > /s/.
        (Binary::Continuant, true) => match c.manner {
            M::Stop => {
                c.manner = M::Fricative;
                if matches!(c.place, Place::Alveolar | Place::Dental) {
                    c.place = Place::Dental;
                }
            }
            M::Affricate => c.manner = M::Fricative,
            _ => return None,
        },
        // Stopping of /θ ð/ gives plain /t d/, the usual merger.
        (Binary::Continuant, false) => match c.manner {
            M::Fricative | M::Affricate => {
                if c.manner == M::Fricative && c.place == Place::Dental {
                    c.place = Place::Alveolar;
                }
                c.manner = M::Stop;
            }
            _ => return None,
        },
        (Binary::DelayedRelease, true) => match c.manner {
            M::Stop | M::Fricative => c.manner = M::Affricate,
            _ => return None,
        },
        (Binary::DelayedRelease, false) => match c.manner {
            M::Affricate => c.manner = M::Stop,
            _ => return None,
        },
        (Binary::Sonorant, true) => match c.manner {
            M::Fricative => {
                c.manner = M::Approximant;
                c.phonation = P::Voiced;
            }
            _ => return None,
        },
        (Binary::Sonorant, false) => match c.manner {
            M::Approximant => c.manner = M::Fricative,
            M::Nasal => c.manner = M::Stop,
            _ => return None,
        },
        (Binary::Nasal, true) => match c.manner {
            M::Stop | M::Affricate | M::Fricative => {
                c.manner = M::Nasal;
                c.phonation = P::Voiced;
                c.airstream = Airstream::Pulmonic;
                c.lateral = false;
            }
            _ => return None,
        },
        (Binary::Nasal, false) => match c.manner {
            M::Nasal => c.manner = M::Stop,
            _ => return None,
        },
        (Binary::Lateral, l) => c.lateral = l,
        (Binary::Labial, true) => {
            if c.place.articulator() != super::segment::Articulator::Labial {
                c.place = Place::Bilabial;
            }
        }
        (Binary::Coronal, true) => {
            if c.place.articulator() != super::segment::Articulator::Coronal {
                c.place = Place::Alveolar;
            }
        }
        (Binary::Dorsal, true) => {
            if c.place.articulator() != super::segment::Articulator::Dorsal {
                c.place = Place::Velar;
            }
        }
        (Binary::Round, true) => c.secondary = Secondary::Labialized,
        (Binary::Round, false) => {
            if c.secondary == Secondary::Labialized {
                c.secondary = Secondary::None;
            }
        }
        (Binary::High, true) => c.secondary = Secondary::Palatalized,
        (Binary::High, false) => {
            if c.secondary == Secondary::Palatalized {
                c.secondary = Secondary::None;
            }
        }
        (Binary::Front, true) => match c.place {
            Place::Velar => c.place = Place::Palatal,
            _ => return None,
        },
        (Binary::Back, true) => match c.place {
            Place::Palatal => c.place = Place::Velar,
            Place::Velar => c.place = Place::Uvular,
            _ => return None,
        },
        (Binary::Long, l) => c.long = l,
        _ => return None,
    }
    Some(())
}

fn step_vowel(seg: Segment, edit: Edit) -> Option<Segment> {
    let mut v = seg.vowel()?;
    match edit {
        Edit::Raise | Edit::Lower => {
            // Move to the nearest height in that direction that has a vowel
            // with this backness and rounding, preferring the peripheral
            // heights: /e/ raises to /i/, not to lax /ɪ/, as in raising
            // chains. Near-close and near-open are used only when nothing
            // else exists (so /ɛ/ lowers to /æ/).
            let rank = v.height.rank();
            let ranks: Vec<u8> = if edit == Edit::Raise {
                (0..rank).rev().collect()
            } else {
                (rank + 1..=Height::Open.rank()).collect()
            };
            let candidates: Vec<Vowel> = ranks
                .into_iter()
                .filter_map(Height::from_rank)
                .map(|height| Vowel { height, ..v })
                .filter(|c| Segment::Vowel(*c).is_valid())
                .collect();
            let peripheral = candidates
                .iter()
                .find(|c| !matches!(c.height, Height::NearClose | Height::NearOpen));
            return peripheral
                .or_else(|| candidates.first())
                .map(|c| Segment::Vowel(*c));
        }
        Edit::Advance => {
            v.backness = match v.backness {
                Backness::Back => Backness::Central,
                Backness::Central | Backness::Front => Backness::Front,
            };
        }
        Edit::Retract => {
            v.backness = match v.backness {
                Backness::Front => Backness::Central,
                Backness::Central | Backness::Back => Backness::Back,
            };
        }
        _ => return None,
    }
    valid(Segment::Vowel(v))
}

fn copy_attribute(seg: Segment, attribute: Attribute, from: Segment) -> Option<Segment> {
    use FeatureSpec as F;
    let spec = match (attribute, from) {
        // A nasal before f or v is a labial like them, and written m: ɱ is
        // hardly ever a sound that speakers tell from it (Ladefoged and
        // Maddieson 1996, ch. 2).
        (Attribute::Place, Segment::Consonant(n))
            if n.place == Place::Labiodental && seg.binary(Binary::Nasal) =>
        {
            F::Place(Place::Bilabial)
        }
        (Attribute::Place, Segment::Consonant(n)) => F::Place(n.place),
        (Attribute::Voice, n) => F::Binary(Binary::Voice, n.binary(Binary::Voice)),
        (Attribute::Round, n) => F::Binary(Binary::Round, n.binary(Binary::Round)),
        (Attribute::Nasal, n) => F::Binary(Binary::Nasal, n.binary(Binary::Nasal)),
        (Attribute::Backness, Segment::Vowel(n)) => F::Backness(n.backness),
        (Attribute::Height, Segment::Vowel(n)) => F::Height(n.height),
        _ => return None,
    };
    if spec.matches(seg) {
        return Some(seg);
    }
    assign(seg, spec)
}

/// Applies a sequence of edits; `None` if any edit fails.
fn apply_edits(
    seg: Segment,
    edits: &[Edit],
    prev: Option<Segment>,
    next: Option<Segment>,
) -> Option<Segment> {
    let mut out = seg;
    for &edit in edits {
        out = match edit {
            Edit::Set(spec) => {
                if spec.matches(out) {
                    out
                } else {
                    assign(out, spec)?
                }
            }
            Edit::Raise | Edit::Lower | Edit::Advance | Edit::Retract => step_vowel(out, edit)?,
            Edit::Copy(attribute, side) => {
                let neighbour = match side {
                    Side::Prev => prev,
                    Side::Next => next,
                }?;
                copy_attribute(out, attribute, neighbour)?
            }
        };
    }
    Some(out)
}

// ---------------------------------------------------------------- applying

impl Rule {
    /// Whether the environment mentions the syllable boundary `σ`.
    #[must_use]
    pub fn mentions_syllables(&self) -> bool {
        self.left
            .iter()
            .chain(&self.right)
            .any(|e| *e == EnvItem::Syllable)
    }

    /// The syllable edges of `units`, if the rule asks for them.
    fn syllables<T: Carrier>(&self, units: &[T], frame: Frame<'_>) -> Vec<bool> {
        if self.mentions_syllables() {
            syllable_edges(units, frame)
        } else {
            Vec::new()
        }
    }

    /// Whether the environment fits around `units[start..end]`.
    fn fits<T: Carrier>(
        &self,
        units: &[T],
        (start, end): (usize, usize),
        frame: Frame<'_>,
        syllables: &[bool],
    ) -> bool {
        // Across a distance, the nearest sound that the rule speaks of has to
        // be the one it asks for.
        let met = |item: Option<&EnvItem>, unit: &T| {
            let asked = matches!(item, Some(EnvItem::Pattern(p)) if p.matches_unit(unit));
            asked || matches!(&self.target, Target::Pattern(p) if p.matches_unit(unit))
        };
        let (left, start) = match self.left.split_last() {
            Some((EnvItem::Distance, rest)) => {
                let near = units[..start].iter().rposition(|u| met(rest.last(), u));
                (rest, near.map_or(0, |i| i + 1))
            }
            _ => (self.left.as_slice(), start),
        };
        let (right, end) = match self.right.split_first() {
            Some((EnvItem::Distance, rest)) => {
                let near = units[end..].iter().position(|u| met(rest.first(), u));
                (rest, near.map_or(units.len(), |i| end + i))
            }
            _ => (self.right.as_slice(), end),
        };
        match_left(left, units, start, frame.left, syllables)
            && match_right(right, units, end, frame.right, syllables)
    }

    /// Whether the rule acts at a distance to the left, or to the right.
    fn spreads(&self) -> (bool, bool) {
        let far = |e: Option<&EnvItem>| e == Some(&EnvItem::Distance);
        (far(self.left.last()), far(self.right.first()))
    }

    /// Applies a rule that spreads: from left to right if its source is to
    /// the left, else from right to left.
    fn spread<T: Carrier>(
        &self,
        pattern: &Pattern,
        units: &[T],
        frame: Frame<'_>,
    ) -> Option<Vec<T>> {
        let syllables = self.syllables(units, frame);
        let mut out = units.to_vec();
        let mut any = false;
        for step in 0..units.len() {
            let i = match self.spreads() {
                (true, _) => step,
                _ => units.len() - 1 - step,
            };
            if pattern.matches_unit(&out[i]) && self.fits(&out, (i, i + 1), frame, &syllables) {
                out[i] = self.rewritten(&out, i);
                any = true;
            }
        }
        any.then_some(out)
    }

    /// Deletes what matches `pattern`, from left to right, each deletion
    /// seeing what the ones before it left.
    fn delete<T: Carrier>(
        &self,
        pattern: &Pattern,
        units: &[T],
        frame: Frame<'_>,
    ) -> Option<Vec<T>> {
        let first = units.iter().position(|u| pattern.matches_unit(u))?;
        let mut syllables = self.syllables(units, frame);
        let first = (first..units.len()).find(|&i| {
            pattern.matches_unit(&units[i]) && self.fits(units, (i, i + 1), frame, &syllables)
        })?;
        let mut out = units.to_vec();
        let lost = out.remove(first);
        T::bequeathed(lost, &mut out, first);
        syllables = self.syllables(&out, frame);
        let mut i = first;
        while i < out.len() {
            if pattern.matches_unit(&out[i]) && self.fits(&out, (i, i + 1), frame, &syllables) {
                let lost = out.remove(i);
                T::bequeathed(lost, &mut out, i);
                syllables = self.syllables(&out, frame);
            } else {
                i += 1;
            }
        }
        Some(out)
    }

    /// Applies the rule to a string of carriers in `frame`: a deletion from
    /// left to right, anything else simultaneously. Secondary stress is that
    /// of the string as it was before the rule.
    #[must_use]
    pub fn apply_in<T: Carrier>(&self, units: &[T], frame: Frame<'_>) -> Vec<T> {
        self.applied(units, frame).unwrap_or_else(|| units.to_vec())
    }

    /// What [`Self::apply_in`] makes of the string, or `None` if the rule
    /// fits nowhere in it, as is so of most words and most rules: nothing is
    /// copied to find that out. A rule may fit and still change nothing, as
    /// when its edit gives no sound that the engine models.
    #[must_use]
    pub fn applied<T: Carrier>(&self, units: &[T], frame: Frame<'_>) -> Option<Vec<T>> {
        match frame.rhythm.filter(|_| self.mentions_stress()) {
            None => self.rewrite(units, frame),
            Some(rhythm) => {
                let out = self.rewrite(&mark_secondary(units, rhythm), frame)?;
                Some(out.into_iter().map(|u| u.with_secondary(false)).collect())
            }
        }
    }

    fn rewrite<T: Carrier>(&self, units: &[T], frame: Frame<'_>) -> Option<Vec<T>> {
        match &self.target {
            Target::Nothing => {
                let Output::Segment(insert) = self.output else {
                    return None;
                };
                let syllables = self.syllables(units, frame);
                let fits = |gap: usize| self.fits(units, (gap, gap), frame, &syllables);
                let first = (0..=units.len()).find(|&gap| fits(gap))?;
                let mut out = Vec::with_capacity(units.len() + 1);
                out.extend_from_slice(&units[..first]);
                for gap in first..=units.len() {
                    if gap == first || fits(gap) {
                        let left = gap.checked_sub(1).and_then(|j| units.get(j));
                        out.push(T::inserted(insert, left, units.get(gap)));
                    }
                    if let Some(&u) = units.get(gap) {
                        out.push(u);
                    }
                }
                Some(out)
            }
            Target::Pair(first, second) => {
                let pair = |i: usize| match units.get(i + 1) {
                    Some(next) => first.matches_unit(&units[i]) && second.matches_unit(next),
                    None => false,
                };
                let start = (0..units.len()).find(|&i| pair(i))?;
                let syllables = self.syllables(units, frame);
                let fits = |i: usize| pair(i) && self.fits(units, (i, i + 2), frame, &syllables);
                let mut i = (start..units.len()).find(|&i| fits(i))?;
                let mut out = Vec::with_capacity(units.len());
                out.extend_from_slice(&units[..i]);
                while i < units.len() {
                    if fits(i) {
                        out.extend(T::swapped(units[i], units[i + 1]));
                        i += 2;
                    } else {
                        out.push(units[i]);
                        i += 1;
                    }
                }
                Some(out)
            }
            Target::Pattern(pattern) if self.output == Output::Nothing => {
                self.delete(pattern, units, frame)
            }
            Target::Pattern(pattern) if self.spreads() != (false, false) => {
                self.spread(pattern, units, frame)
            }
            Target::Pattern(pattern) => {
                let start = units.iter().position(|u| pattern.matches_unit(u))?;
                let syllables = self.syllables(units, frame);
                let fits = |i: usize| {
                    pattern.matches_unit(&units[i])
                        && self.fits(units, (i, i + 1), frame, &syllables)
                };
                let first = (start..units.len()).find(|&i| fits(i))?;
                let mut out = Vec::with_capacity(units.len());
                out.extend_from_slice(&units[..first]);
                for i in first..units.len() {
                    out.push(if i == first || fits(i) {
                        self.rewritten(units, i)
                    } else {
                        units[i]
                    });
                }
                Some(out)
            }
        }
    }

    /// The unit at `i` as the rule leaves it where it fits.
    fn rewritten<T: Carrier>(&self, units: &[T], i: usize) -> T {
        let unit = units[i];
        match &self.output {
            // Deletions are handled apart, and only a pair can change places.
            Output::Nothing | Output::Swapped => unit,
            Output::Segment(s) => unit.replaced(*s),
            Output::Edits(edits) => {
                let prev = i
                    .checked_sub(1)
                    .and_then(|j| units.get(j))
                    .map(Carrier::segment);
                let next = units.get(i + 1).map(Carrier::segment);
                let new = apply_edits(unit.segment(), edits, prev, next);
                let mut given = edits.iter().filter_map(|e| match e {
                    Edit::Set(FeatureSpec::Tone(t)) => Some(*t),
                    _ => None,
                });
                match (new, given.next()) {
                    (None, _) => unit,
                    (Some(new), None) => unit.replaced(new),
                    (Some(new), Some(t)) => unit.replaced(new).with_tone(t),
                }
            }
        }
    }

    /// Whether the rule gives or takes tones.
    #[must_use]
    pub fn sets_tone(&self) -> bool {
        let tone = |e: &Edit| matches!(e, Edit::Set(FeatureSpec::Tone(_)));
        matches!(&self.output, Output::Edits(edits) if edits.iter().any(tone))
    }

    /// Whether the rule has to do with tone, as a condition or a result.
    #[must_use]
    pub fn mentions_tone(&self) -> bool {
        let around = |e: &EnvItem| matches!(e, EnvItem::Pattern(p) if p.mentions_tone());
        self.target.has(Pattern::mentions_tone)
            || self.sets_tone()
            || self.left.iter().chain(&self.right).any(around)
    }

    /// Whether the rule asks for anything but the sound it changes.
    #[must_use]
    pub fn is_conditioned(&self) -> bool {
        let around = !self.left.is_empty() || !self.right.is_empty();
        around || self.mentions_stress() || self.target.has(Pattern::mentions_tone)
    }

    /// The rule as it bears on one sound alone, which it calls by its name;
    /// `None` if it leaves that sound as it is.
    #[must_use]
    pub fn for_sound(&self, sound: Segment) -> Option<Self> {
        let Target::Pattern(pattern) = &self.target else {
            return None;
        };
        if !pattern.matches(sound) {
            return None;
        }
        let target = match pattern {
            // A name says nothing of stress and tone.
            Pattern::Class(c) if pattern.mentions_stress() || pattern.mentions_tone() => {
                Pattern::Class(c.of_sound(sound))
            }
            _ => Pattern::Segment(sound),
        };
        let output = match (&self.output, self.context_free_effect(sound)) {
            (Output::Edits(edits), Some(Some(to))) if edits.iter().all(Edit::is_plain) => {
                Output::Segment(to)
            }
            (output, _) => output.clone(),
        };
        Some(Self {
            target: Target::Pattern(target),
            output,
            ..self.clone()
        })
    }

    /// Whether the target or environment mentions stress.
    #[must_use]
    pub fn mentions_stress(&self) -> bool {
        self.target.has(Pattern::mentions_stress)
            || self
                .left
                .iter()
                .chain(&self.right)
                .any(|e| matches!(e, EnvItem::Pattern(p) if p.mentions_stress()))
    }

    /// What the rule would turn `seg` into in some environment, ignoring the
    /// environment (and ignoring assimilations, which need a neighbour).
    /// `None` if the rule never changes `seg`.
    #[must_use]
    pub fn context_free_effect(&self, seg: Segment) -> Option<Option<Segment>> {
        let Target::Pattern(pattern) = &self.target else {
            return None;
        };
        if !pattern.matches(seg) {
            return None;
        }
        match &self.output {
            Output::Swapped => None,
            Output::Nothing => Some(None),
            Output::Segment(s) => (*s != seg).then_some(Some(*s)),
            Output::Edits(edits) => {
                let plain: Vec<Edit> = edits
                    .iter()
                    .copied()
                    .filter(|e| !matches!(e, Edit::Copy(..)))
                    .collect();
                let out = apply_edits(seg, &plain, None, None)?;
                (out != seg).then_some(Some(out))
            }
        }
    }
}

// ---------------------------------------------------------------- notation

const NULL_SIGNS: [&str; 2] = ["Ø", "∅"];
/// The output of a metathesis: the second item, then the first.
const SWAPPED: &str = "2 1";
/// Any sounds between the target and the next item.
const DISTANCE: &str = "…";

fn enum_name<T: Serialize>(value: T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn parse_enum<T: for<'de> Deserialize<'de>>(attribute: &str, value: &str) -> Result<T, RuleError> {
    serde_json::from_value(serde_json::Value::String(value.to_owned())).map_err(|_| {
        RuleError::Value {
            attribute: attribute.to_owned(),
            value: value.to_owned(),
        }
    })
}

impl std::fmt::Display for FeatureSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::Binary(b, v) => write!(f, "{}{}", if v { '+' } else { '-' }, b.name()),
            Self::Stress(v) => write!(f, "{}stress", if v { '+' } else { '-' }),
            Self::MainStress(v) => write!(f, "{}main", if v { '+' } else { '-' }),
            Self::Tone(t) => write!(f, "tone={}", t.map_or("none", Tone::label)),
            Self::Place(x) => write!(f, "place={}", enum_name(x)),
            Self::Manner(x) => write!(f, "manner={}", enum_name(x)),
            Self::Phonation(x) => write!(f, "phonation={}", enum_name(x)),
            Self::Airstream(x) => write!(f, "airstream={}", enum_name(x)),
            Self::Secondary(x) => write!(f, "secondary={}", enum_name(x)),
            Self::Height(x) => write!(f, "height={}", enum_name(x)),
            Self::Backness(x) => write!(f, "backness={}", enum_name(x)),
        }
    }
}

fn parse_spec(token: &str) -> Result<FeatureSpec, RuleError> {
    if let Some(name) = token.strip_prefix('+').or_else(|| token.strip_prefix('-')) {
        let value = token.starts_with('+');
        if name == "stress" {
            return Ok(FeatureSpec::Stress(value));
        }
        if name == "main" {
            return Ok(FeatureSpec::MainStress(value));
        }
        let feature =
            Binary::from_name(name).ok_or_else(|| RuleError::Feature(token.to_owned()))?;
        return Ok(FeatureSpec::Binary(feature, value));
    }
    let Some((attribute, value)) = token.split_once('=') else {
        return Err(RuleError::Feature(token.to_owned()));
    };
    Ok(match attribute {
        "tone" if value == "none" => FeatureSpec::Tone(None),
        "tone" => FeatureSpec::Tone(Some(parse_enum(attribute, value)?)),
        "place" => FeatureSpec::Place(parse_enum(attribute, value)?),
        "manner" => FeatureSpec::Manner(parse_enum(attribute, value)?),
        "phonation" => FeatureSpec::Phonation(parse_enum(attribute, value)?),
        "airstream" => FeatureSpec::Airstream(parse_enum(attribute, value)?),
        "secondary" => FeatureSpec::Secondary(parse_enum(attribute, value)?),
        "height" => FeatureSpec::Height(parse_enum(attribute, value)?),
        "backness" => FeatureSpec::Backness(parse_enum(attribute, value)?),
        _ => return Err(RuleError::Feature(token.to_owned())),
    })
}

impl std::fmt::Display for NaturalClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if *self == Self::consonant() {
            return f.write_str("C");
        }
        if *self == Self::vowel() {
            return f.write_str("V");
        }
        f.write_str("[")?;
        for (i, spec) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{spec}")?;
        }
        f.write_str("]")
    }
}

impl std::fmt::Display for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Class(c) => write!(f, "{c}"),
            Self::Segment(s) => write!(f, "{s}"),
        }
    }
}

impl std::fmt::Display for EnvItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Boundary => f.write_str("#"),
            Self::Syllable => f.write_str("σ"),
            Self::Distance => f.write_str(DISTANCE),
            Self::Pattern(p) => write!(f, "{p}"),
        }
    }
}

impl std::fmt::Display for Edit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Set(spec) => write!(f, "{spec}"),
            Self::Raise => f.write_str("raise"),
            Self::Lower => f.write_str("lower"),
            Self::Advance => f.write_str("advance"),
            Self::Retract => f.write_str("retract"),
            Self::Copy(a, side) => write!(
                f,
                "{}=@{}",
                a.name(),
                match side {
                    Side::Prev => "prev",
                    Side::Next => "next",
                }
            ),
        }
    }
}

impl std::fmt::Display for Rule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.target {
            Target::Nothing => f.write_str("Ø")?,
            Target::Pattern(p) => write!(f, "{p}")?,
            Target::Pair(a, b) => write!(f, "{a} {b}")?,
        }
        f.write_str(" > ")?;
        match &self.output {
            Output::Nothing => f.write_str("Ø")?,
            Output::Segment(s) => write!(f, "{s}")?,
            Output::Swapped => f.write_str(SWAPPED)?,
            Output::Edits(edits) => {
                f.write_str("[")?;
                for (i, e) in edits.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    write!(f, "{e}")?;
                }
                f.write_str("]")?;
            }
        }
        if self.left.is_empty() && self.right.is_empty() {
            return Ok(());
        }
        f.write_str(" /")?;
        for item in &self.left {
            write!(f, " {item}")?;
        }
        f.write_str(" _")?;
        for item in &self.right {
            write!(f, " {item}")?;
        }
        Ok(())
    }
}

/// Splits on whitespace, keeping bracketed groups whole.
fn tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0u32;
    for c in s.chars() {
        match c {
            '[' => {
                depth += 1;
                current.push(c);
            }
            ']' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn bracket_body(token: &str) -> Option<&str> {
    token.strip_prefix('[')?.strip_suffix(']')
}

fn parse_pattern(token: &str) -> Result<Pattern, RuleError> {
    match token {
        "C" => return Ok(Pattern::Class(NaturalClass::consonant())),
        "V" => return Ok(Pattern::Class(NaturalClass::vowel())),
        _ => {}
    }
    if let Some(body) = bracket_body(token) {
        let specs = body
            .split_whitespace()
            .map(parse_spec)
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Pattern::Class(NaturalClass(specs)));
    }
    ipa::parse_segment(token)
        .map(Pattern::Segment)
        .map_err(|_| RuleError::Item(token.to_owned()))
}

fn parse_env(tokens: &[String]) -> Result<Vec<EnvItem>, RuleError> {
    tokens
        .iter()
        .map(|t| match t.as_str() {
            "#" => Ok(EnvItem::Boundary),
            "σ" => Ok(EnvItem::Syllable),
            DISTANCE => Ok(EnvItem::Distance),
            _ => parse_pattern(t).map(EnvItem::Pattern),
        })
        .collect()
}

fn parse_edit(token: &str) -> Result<Edit, RuleError> {
    match token {
        "raise" => return Ok(Edit::Raise),
        "lower" => return Ok(Edit::Lower),
        "advance" => return Ok(Edit::Advance),
        "retract" => return Ok(Edit::Retract),
        _ => {}
    }
    if let Some((name, side)) = token.split_once("=@") {
        let attribute = Attribute::ALL
            .into_iter()
            .find(|a| a.name() == name)
            .ok_or_else(|| RuleError::Feature(token.to_owned()))?;
        let side = match side {
            "prev" => Side::Prev,
            "next" => Side::Next,
            _ => return Err(RuleError::Feature(token.to_owned())),
        };
        return Ok(Edit::Copy(attribute, side));
    }
    let spec = parse_spec(token)?;
    match spec {
        FeatureSpec::Binary(b @ (Binary::Syllabic | Binary::Consonantal | Binary::Strident), _) => {
            Err(RuleError::NotAssignable(b.name().to_owned()))
        }
        FeatureSpec::Stress(_) | FeatureSpec::MainStress(_) => {
            Err(RuleError::NotAssignable("stress".to_owned()))
        }
        _ => Ok(Edit::Set(spec)),
    }
}

impl std::str::FromStr for Rule {
    type Err = RuleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (change, env) = match s.split_once(" / ") {
            Some((c, e)) => (c, Some(e)),
            None => (s, None),
        };
        let (lhs, rhs) = change
            .split_once('>')
            .ok_or_else(|| RuleError::Shape(s.to_owned()))?;
        let (lhs, rhs) = (lhs.trim(), rhs.trim());

        let target = if NULL_SIGNS.contains(&lhs) {
            Target::Nothing
        } else {
            match tokens(lhs).as_slice() {
                [first, second] => Target::Pair(parse_pattern(first)?, parse_pattern(second)?),
                _ => Target::Pattern(parse_pattern(lhs)?),
            }
        };
        let output = if NULL_SIGNS.contains(&rhs) {
            Output::Nothing
        } else if rhs == SWAPPED {
            Output::Swapped
        } else if let Some(body) = bracket_body(rhs) {
            Output::Edits(
                body.split_whitespace()
                    .map(parse_edit)
                    .collect::<Result<Vec<_>, _>>()?,
            )
        } else {
            Output::Segment(ipa::parse_segment(rhs).map_err(|_| RuleError::Item(rhs.to_owned()))?)
        };
        if target == Target::Nothing && !matches!(output, Output::Segment(_)) {
            return Err(RuleError::Insertion);
        }
        if matches!(target, Target::Pair(..)) != (output == Output::Swapped) {
            return Err(RuleError::Pair);
        }

        let (left, right) = match env {
            None => (Vec::new(), Vec::new()),
            Some(env) => {
                let toks = tokens(env);
                let mut parts = toks.split(|t| t == "_");
                let (Some(l), Some(r), None) = (parts.next(), parts.next(), parts.next()) else {
                    return Err(RuleError::Shape(s.to_owned()));
                };
                (parse_env(l)?, parse_env(r)?)
            }
        };
        // A distance lies between a changing sound and another sound.
        let far = |items: &[EnvItem]| items.contains(&EnvItem::Distance);
        let bridged = |next: Option<&EnvItem>, rest: &[EnvItem]| {
            matches!(next, Some(EnvItem::Pattern(_))) && !far(rest)
        };
        let well_placed = |items: &[EnvItem]| match items {
            [EnvItem::Distance, rest @ ..] => bridged(rest.first(), rest),
            _ => !far(items),
        };
        let outwards: Vec<EnvItem> = left.iter().rev().cloned().collect();
        let apart = far(&left) || far(&right);
        if !well_placed(&outwards)
            || !well_placed(&right)
            || (apart && (!matches!(target, Target::Pattern(_)) || output == Output::Nothing))
        {
            return Err(RuleError::Distance);
        }
        Ok(Self {
            target,
            output,
            left,
            right,
        })
    }
}

impl std::str::FromStr for Pattern {
    type Err = RuleError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        parse_pattern(s.trim())
    }
}

written_as_text!(Pattern);

written_as_text!(
    Rule,
    "A rewrite rule in the notation `A > B / X _ Y`; see engine/src/phonology/rule.rs."
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phonology::ipa::{ALL_SEGMENTS, parse_segments, render_segments};
    use proptest::prelude::*;

    fn run(rule: &str, word: &str) -> String {
        let rule: Rule = rule.parse().unwrap_or_else(|e| panic!("{rule}: {e}"));
        render_segments(&rule.apply_in(&parse_segments(word).unwrap(), WORD_EDGES))
    }

    #[test]
    fn classic_rules_do_what_they_say() {
        // Intervocalic voicing.
        assert_eq!(
            run("[-sonorant -voice] > [+voice] / V _ V", "katapa"),
            "kadaba"
        );
        // Final devoicing.
        assert_eq!(run("[-sonorant] > [-voice] / _ #", "rad"), "rat");
        // Velar palatalization.
        assert_eq!(run("k > t͡ʃ / _ [+front +syllabic]", "kika"), "t͡ʃika");
        // Spirantization of voiced stops between vowels (as in Spanish).
        assert_eq!(
            run(
                "[-sonorant -continuant +voice] > [+continuant] / V _ V",
                "abada"
            ),
            "aβaða"
        );
        // Nasal place assimilation.
        assert_eq!(run("[+nasal] > [place=@next] / _ C", "anka"), "aŋka");
        assert_eq!(run("[+nasal] > [place=@next] / _ C", "anfa"), "amfa");
        // Apocope.
        assert_eq!(run("V > Ø / _ #", "kata"), "kat");
        // Epenthesis.
        assert_eq!(run("Ø > ə / C _ C", "kta"), "kəta");
        // Prothesis before s-clusters (as in Spanish escuela).
        assert_eq!(run("Ø > e / # _ s C", "skola"), "eskola");
        // Raising.
        assert_eq!(run("[+syllabic +long] > [raise]", "ɛːka"), "eːka");
    }

    #[test]
    fn stress_conditions_see_the_syllable() {
        use crate::history::form::{segments, units_of};
        let rule: Rule = "[+syllabic -stress] > Ø / C _ #".parse().expect("parses");
        let units = units_of(&"ˈka.ta".parse().expect("word"), 0);
        let out = rule.apply_in(&units, WORD_EDGES);
        assert_eq!(render_segments(&segments(&out)), "kat");
        // Final stress protects the vowel.
        let units = units_of(&"ka.ˈta".parse().expect("word"), 0);
        assert_eq!(rule.apply_in(&units, WORD_EDGES), units);
        // Plain segments carry no stress, so the condition is ignored.
        assert_eq!(run("[+syllabic -stress] > Ø / C _ #", "kata"), "kat");
        assert!("a > [+stress]".parse::<Rule>().is_err());
        assert_eq!(
            "[+syllabic -stress] > Ø / C _ #"
                .parse::<Rule>()
                .expect("parses")
                .to_string(),
            "[+syllabic -stress] > Ø / C _ #"
        );
    }

    #[test]
    fn nothing_matches_at_an_open_edge() {
        let segs = parse_segments("ta").expect("parses");
        let final_v: Rule = "V > Ø / C _ #".parse().expect("parses");
        let initial: Rule = "t > d / # _".parse().expect("parses");
        // A suffix: its right edge ends the word, its left edge is the stem.
        let suffix = Frame {
            left: Edge::Open,
            ..WORD_EDGES
        };
        assert_eq!(render_segments(&final_v.apply_in(&segs, suffix)), "t");
        assert_eq!(render_segments(&initial.apply_in(&segs, suffix)), "ta");
        // A prefix: the other way round.
        let prefix = Frame {
            right: Edge::Open,
            ..WORD_EDGES
        };
        assert_eq!(render_segments(&final_v.apply_in(&segs, prefix)), "ta");
        assert_eq!(render_segments(&initial.apply_in(&segs, prefix)), "da");
        // Nor can an environment look into the open side.
        let before_v: Rule = "t > d / _ V".parse().expect("parses");
        let t = parse_segments("t").expect("parses");
        assert_eq!(render_segments(&before_v.apply_in(&t, prefix)), "t");
    }

    #[test]
    fn simultaneous_application_does_not_feed_itself() {
        // Every vowel raises once, even though the output of one raising
        // would match the target again.
        assert_eq!(run("V > [raise]", "aɛeɪ"), "ɜeii");
    }

    #[test]
    fn rules_give_tones_and_ask_for_them() {
        use crate::history::form::{segments, units_of};
        let apply = |rules: &[&str], word: &str| {
            let mut units = units_of(&word.parse().expect("word parses"), 0);
            for r in rules {
                let rule: Rule = r.parse().expect("rule parses");
                assert_eq!(rule.to_string(), *r);
                assert!(rule.mentions_tone());
                units = rule.apply_in(&units, WORD_EDGES);
            }
            let tones: Vec<_> = crate::history::form::tones(&units);
            let tones: Vec<&str> = tones.iter().map(|t| t.map_or("-", Tone::label)).collect();
            format!(
                "{} {}",
                ipa::render_segments(&segments(&units)),
                tones.join(" ")
            )
        };
        let falling = "V > [tone=falling] / _ s";
        let rest = "[+syllabic tone=none] > [tone=high]";
        assert_eq!(apply(&[falling], "ta.kas"), "takas - falling");
        assert_eq!(apply(&[falling, rest], "ta.kas"), "takas high falling");
        assert_eq!(apply(&[falling, "V > [tone=none]"], "tas"), "tas -");
        let raise = "[+syllabic tone=low] > [tone=high raise]";
        assert_eq!(apply(&[raise], "te˩.te˥"), "tite high high");
    }

    #[test]
    fn neighbours_change_places() {
        assert_eq!(run("V r > 2 1 / C _ C", "ɡord"), "ɡrod");
        assert_eq!(run("V r > 2 1 / C _ C", "ord"), "ord");
        // A pair is used up: its second item begins no pair of its own.
        assert_eq!(run("C C > 2 1", "ptk"), "tpk");
        for bad in ["V r > a", "V > 2 1", "V r C > 2 1", "V r > Ø"] {
            assert!(bad.parse::<Rule>().is_err(), "{bad}");
        }
    }

    #[test]
    fn a_rule_can_be_narrowed_to_one_sound() {
        let of = |rule: &str, sound: &str| {
            let rule: Rule = rule.parse().expect("parses");
            let sound = crate::phonology::ipa::parse_segment(sound).expect("parses");
            rule.for_sound(sound).map(|r| r.to_string())
        };
        let assibilation = "[place=alveolar manner=stop] > [+delrel] / _ i";
        assert_eq!(of(assibilation, "t").as_deref(), Some("t > t͡s / _ i"));
        assert_eq!(of(assibilation, "k"), None);
        let nasals = "[+nasal -syllabic] > [place=@next] / _ [-sonorant]";
        assert_eq!(
            of(nasals, "n").as_deref(),
            Some("n > [place=@next] / _ [-sonorant]")
        );
        let stressed = "[+syllabic +main -long] > [+long] / _ C V";
        assert_eq!(
            of(stressed, "a").as_deref(),
            Some("[+syllabic +main -long height=open backness=central -round -nasal] > aː / _ C V")
        );
    }

    #[test]
    fn a_pair_can_ask_for_stress_and_tone() {
        let rule = |s: &str| s.parse::<Rule>().expect("parses");
        let plain = rule("V r > 2 1");
        assert!(!plain.is_conditioned() && !plain.mentions_tone());
        for tonal in [
            "[+syllabic tone=high] r > 2 1",
            "r [+syllabic tone=none] > 2 1",
        ] {
            assert!(rule(tonal).mentions_tone() && rule(tonal).is_conditioned());
        }
        let stressed = rule("r [+syllabic -stress] > 2 1");
        assert!(stressed.is_conditioned() && !stressed.mentions_tone());
    }

    #[test]
    fn deletions_apply_from_left_to_right() {
        let syncope = "V > Ø / V C _ C V";
        assert_eq!(run(syncope, "kalidu"), "kaldu");
        // The loss of the second vowel saves the third; the fourth goes.
        assert_eq!(run(syncope, "minanoloɲi"), "minnolɲi");
    }

    #[test]
    fn syllable_boundaries_follow_the_languages_onsets() {
        let show = |rule: &str, word: &str, onsets: &[&str]| {
            let mut onsets: Vec<Vec<Segment>> =
                onsets.iter().map(|o| parse_segments(o).unwrap()).collect();
            onsets.sort();
            let rule: Rule = rule.parse().unwrap();
            let segs = parse_segments(word).unwrap();
            render_segments(&rule.apply_in(&segs, Frame::word(&onsets)))
        };
        let simplify = "C > Ø / C _ σ C";
        // Where /ks/ is an onset, /ŋks/ is ŋ.ks and nothing closes the
        // syllable after ŋ; where it is not, ŋk.s loses its k.
        assert_eq!(show(simplify, "soŋksi", &["ks"]), "soŋksi");
        assert_eq!(show(simplify, "soŋksi", &[]), "soŋsi");
        // Stop and liquid go together even if no word begins with them.
        assert_eq!(show(simplify, "soŋkli", &[]), "soŋkli");
        // As in English castle, handsome.
        assert_eq!(show(simplify, "kastla", &["st"]), "kasla");
        // σ matches the edges of the word too.
        assert_eq!(show("s > h / _ σ", "sasta", &[]), "sahta");
        assert_eq!(show("s > h / _ σ", "tas", &[]), "tah");
        assert_eq!(show("s > h / _ σ", "sasta", &["st"]), "sasta");
    }

    #[test]
    fn no_syllable_boundary_is_claimed_at_an_open_edge() {
        let rule: Rule = "s > h / _ σ".parse().unwrap();
        let apply = |s: &str, left, right| {
            let frame = Frame {
                left,
                right,
                ..WORD_EDGES
            };
            render_segments(&rule.apply_in(&parse_segments(s).unwrap(), frame))
        };
        // The suffix -sta follows some stem: its s closes that syllable.
        assert_eq!(apply("sta", Edge::Open, Edge::Word), "hta");
        // The prefix tas- may give its s to the stem.
        assert_eq!(apply("tas", Edge::Word, Edge::Open), "tas");
        assert_eq!(apply("tas", Edge::Word, Edge::Word), "tah");
    }

    #[test]
    fn impossible_edits_leave_segments_unchanged() {
        // There is no voiceless nasal in the model.
        assert_eq!(run("C > [-voice]", "nata"), "nata");
    }

    #[test]
    fn notation_round_trips() {
        for s in [
            "[-sonorant -voice] > [+voice] / V _ V",
            "k > t͡ʃ / _ [+front +syllabic]",
            "V > Ø / _ #",
            "C > Ø / C _ σ C",
            "Ø > e / # _ s C",
            "[+nasal] > [place=@next] / _ C",
            "[place=velar manner=stop] > [+high]",
            "a > o",
            "o > ɔ / ɛ … _",
            "[+syllabic +back] > [+round] / _ … u",
        ] {
            let rule: Rule = s.parse().unwrap_or_else(|e| panic!("{s}: {e}"));
            assert_eq!(rule.to_string(), s);
        }
        assert!("a > ".parse::<Rule>().is_err());
        assert!("Ø > [+voice]".parse::<Rule>().is_err());
        assert!("[+bogus] > a".parse::<Rule>().is_err());
        assert!("a > [+syllabic]".parse::<Rule>().is_err());
    }

    fn arb_word() -> impl Strategy<Value = Vec<Segment>> {
        let n = ALL_SEGMENTS.len();
        prop::collection::vec(0..n, 0..8)
            .prop_map(|ix| ix.into_iter().map(|i| ALL_SEGMENTS[i]).collect())
    }

    const PROPERTY_RULES: [&str; 9] = [
        "[-sonorant -voice] > [+voice] / V _ V",
        "[+nasal] > [place=@next] / _ C",
        "V > Ø / _ #",
        "Ø > ə / C _ C",
        "[+syllabic] > [raise]",
        "[-sonorant] > [-voice] / _ #",
        "V > Ø / V C _ C V",
        "C > Ø / C _ σ C",
        "V C > 2 1 / C _ C",
    ];

    proptest! {
        /// Rules are total: they never panic, and every output segment is
        /// one the engine models.
        #[test]
        fn rules_are_total_and_valid(word in arb_word(), r in 0..PROPERTY_RULES.len()) {
            let rule: Rule = PROPERTY_RULES[r].parse().unwrap();
            let out = rule.apply_in(&word, WORD_EDGES);
            prop_assert!(out.iter().all(|s| s.is_valid()));
            prop_assert_eq!(rule.apply_in(&word, WORD_EDGES), out, "deterministic");
        }

        /// Feature-changing rules whose output cannot match their own target
        /// again change nothing on a second pass.
        #[test]
        fn non_feeding_rules_are_idempotent(word in arb_word()) {
            let rule: Rule = "[-sonorant] > [-voice] / _ #".parse().unwrap();
            let once = rule.apply_in(&word, WORD_EDGES);
            prop_assert_eq!(rule.apply_in(&once, WORD_EDGES), once.clone());
            // Before obstruents only: nasals before nasals can feed each
            // other (/ɴɴp/ > /ɴmp/ > /mmp/), which the design exempts.
            let rule: Rule = "[+nasal] > [place=@next] / _ [-sonorant]".parse().unwrap();
            let once = rule.apply_in(&word, WORD_EDGES);
            prop_assert_eq!(rule.apply_in(&once, WORD_EDGES), once);
        }

        /// Harmony makes every mid vowel go with the first, and then finds
        /// nothing left to do.
        #[test]
        fn a_spreading_rule_reaches_the_end_of_the_word(
            syllables in prop::collection::vec(0..6_usize, 1..8),
        ) {
            let all = ["te", "ko", "pɛ", "ɔ", "mi", "sa"];
            let word: String = syllables.iter().map(|&i| all[i]).collect();
            let word = parse_segments(&word).unwrap();
            let rules: Vec<Rule> = [
                "[+syllabic height=close_mid] > [height=open_mid] / [+syllabic height=open_mid] … _",
                "[+syllabic height=open_mid] > [height=close_mid] / [+syllabic height=close_mid] … _",
            ]
            .iter()
            .map(|r| r.parse().unwrap())
            .collect();
            let apply = |w: &[Segment]| {
                rules.iter().fold(w.to_vec(), |w, r| r.apply_in(&w, WORD_EDGES))
            };
            let out = apply(&word);
            let heights = |w: &[Segment]| -> Vec<Height> {
                let vowels = w.iter().filter_map(|s| s.vowel()).map(|v| v.height);
                vowels.filter(|h| matches!(h, Height::CloseMid | Height::OpenMid)).collect()
            };
            let (before, after) = (heights(&word), heights(&out));
            prop_assert_eq!(before.len(), after.len());
            prop_assert!(after.iter().all(|h| *h == before[0]));
            prop_assert_eq!(apply(&out), out);
        }

        /// Syncope never takes two vowels in a row: between two lost vowels
        /// one stays, so it makes no cluster longer than two.
        #[test]
        fn syncope_alternates(syllables in prop::collection::vec(0..4_usize, 2..9)) {
            let rule: Rule = "V > Ø / V C _ C V".parse().unwrap();
            let cv: String = syllables.iter().map(|&i| ["ta", "ki", "mu", "se"][i]).collect();
            let out = rule.apply_in(&parse_segments(&cv).unwrap(), WORD_EDGES);
            let longest = out.split(|s| s.is_vowel()).map(<[Segment]>::len).max();
            prop_assert!(longest <= Some(2), "{} > {}", cv, render_segments(&out));
            // And it takes all it can: nothing is left for a second pass.
            prop_assert_eq!(rule.apply_in(&out, WORD_EDGES), out);
        }
    }

    #[test]
    fn a_distance_is_bridged_up_to_the_nearest_sound_in_question() {
        let apply = |rule: &str, word: &str| {
            let rule: Rule = rule.parse().expect("rule parses");
            render_segments(&rule.apply_in(&parse_segments(word).unwrap(), WORD_EDGES))
        };
        assert_eq!(apply("o > ɔ / ɛ … _", "pɛtikoto"), "pɛtikɔtɔ");
        assert_eq!(apply("o > ɔ / ɛ … _", "potɛ"), "potɛ");
        assert_eq!(apply("o > ɔ / _ … ɛ", "potitɛ"), "pɔtitɛ");
        for wrong in [
            "o > ɔ / … _",
            "o > ɔ / ɛ … C _",
            "o > ɔ / # … _",
            "o > Ø / ɛ … _",
            "Ø > ə / ɛ … _",
        ] {
            assert!(wrong.parse::<Rule>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn rules_tell_three_degrees_of_stress_apart() {
        use crate::history::form::{Unit, segments, units_of};
        use crate::phonology::catalogue::RhythmOrigin;
        let word = "ˈka.ta.pa.ta".parse().expect("word parses");
        let units: Vec<Unit> = units_of(&word, 0);
        let rhythm = Rhythm {
            from: RhythmOrigin::Main,
            spares_final: false,
        };
        let apply = |rule: &str, rhythm| {
            let rule: Rule = rule.parse().expect("rule parses");
            assert_eq!(rule.to_string().parse::<Rule>().expect("round trip"), rule);
            let out = rule.apply_in(&units, WORD_EDGES.with_rhythm(rhythm));
            assert!(out.iter().all(|u| !u.secondary));
            ipa::render_segments(&segments(&out))
        };
        assert_eq!(apply("[+syllabic -stress] > ə", Some(rhythm)), "katəpatə");
        assert_eq!(apply("[+syllabic -main] > ə", Some(rhythm)), "katəpətə");
        assert_eq!(apply("[+syllabic +stress] > ə", Some(rhythm)), "kətapəta");
        assert_eq!(apply("[+syllabic -stress] > ə", None), "katəpətə");
    }
}
