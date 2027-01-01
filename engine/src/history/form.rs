//! Forms in the middle of a change: strings of segments that carry their
//! syllable's stress and tone, and the morpheme they belong to, through
//! every sound law, and the syllabification of such strings.

use std::collections::BTreeSet;

use crate::phonology::catalogue::StressRule;
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::Prosody;
use crate::phonology::rule::{Carrier, Edge, Frame, Rule, StressDegree, coda_share, is_easy_onset};
use crate::phonology::segment::{Segment, is_like_consonant};
use crate::phonology::word::{Syllable, Tone, Word};

/// The morpheme index of a segment that belongs to no traced morpheme.
pub const NO_MORPH: u16 = u16::MAX;

/// One segment and its marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unit {
    pub seg: Segment,
    /// The nucleus of a stressed syllable. Stress stays on its vowel through
    /// every change, and goes to the nearest vowel left if that one is lost.
    pub stressed: bool,
    /// Secondary stress, set only while a rule that asks for it applies.
    pub secondary: bool,
    /// The tone of the syllable this vowel is the nucleus of.
    pub tone: Option<Tone>,
    /// Which morpheme of the word the segment belongs to.
    pub morph: u16,
    /// Whether the next sound was the same consonant as this one before any
    /// law. Such a pair stands where two parts of a word meet, as in English
    /// *bookcase*, and is no long consonant.
    pub seam: bool,
    /// The parent's segment this one descends from; `None` if inserted.
    pub origin: Option<Segment>,
    /// Where that segment stood in the parent's form, counted from 0; `None`
    /// if inserted. This aligns a word with its etymon, for the
    /// correspondences between cognates.
    pub source: Option<u16>,
}

impl Carrier for Unit {
    fn segment(&self) -> Segment {
        self.seg
    }

    fn stress(&self) -> Option<StressDegree> {
        Some(if self.stressed {
            StressDegree::Main
        } else if self.secondary {
            StressDegree::Secondary
        } else {
            StressDegree::Unstressed
        })
    }

    fn tone(&self) -> Option<Option<Tone>> {
        Some(self.tone)
    }

    fn with_tone(self, tone: Option<Tone>) -> Self {
        Self {
            tone: tone.filter(|_| self.seg.is_vowel()),
            ..self
        }
    }

    fn with_secondary(self, secondary: bool) -> Self {
        Self { secondary, ..self }
    }

    fn replaced(&self, seg: Segment) -> Self {
        let vowel = seg.is_vowel();
        Self {
            seg,
            stressed: self.stressed && vowel,
            secondary: self.secondary && vowel,
            tone: self.tone.filter(|_| vowel),
            morph: self.morph,
            seam: self.seam,
            origin: self.origin,
            source: self.source,
        }
    }

    fn inserted(seg: Segment, left: Option<&Self>, right: Option<&Self>) -> Self {
        Self {
            seg,
            stressed: false,
            secondary: false,
            tone: None,
            morph: right.or(left).map_or(NO_MORPH, |u| u.morph),
            seam: false,
            origin: None,
            source: None,
        }
    }

    fn swapped(first: Self, second: Self) -> [Self; 2] {
        let place = |of: Self, sound: Self| Self {
            morph: of.morph,
            seam: of.seam,
            ..sound
        };
        [place(first, second), place(second, first)]
    }

    /// The main stress goes to the nearest vowel left, and of two that are as
    /// near to the one that follows.
    fn bequeathed(lost: Self, rest: &mut [Self], at: usize) {
        if !lost.stressed {
            return;
        }
        // Counted in half steps, so that what stood after the loss is nearer.
        let distance = |i: usize| {
            if i < at {
                2 * (at - i)
            } else {
                2 * (i - at) + 1
            }
        };
        let vowels = rest
            .iter_mut()
            .enumerate()
            .filter(|(_, u)| u.seg.is_vowel());
        if let Some((_, heir)) = vowels.min_by_key(|(i, _)| distance(*i)) {
            heir.stressed = true;
        }
    }
}

/// A word's segments as units, all in morpheme `morph`, each with its own
/// place as its source.
#[must_use]
pub fn units_of(word: &Word, morph: u16) -> Vec<Unit> {
    let mut out = Vec::new();
    for (i, syl) in word.syllables.iter().enumerate() {
        for seg in syl.segments() {
            let nucleus = seg == syl.nucleus && seg.is_vowel();
            out.push(Unit {
                seg,
                stressed: nucleus && word.stress == Some(i),
                secondary: false,
                tone: if nucleus { syl.tone } else { None },
                morph,
                seam: false,
                origin: Some(seg),
                source: u16::try_from(out.len()).ok(),
            });
        }
    }
    note_seams(&mut out);
    out
}

/// Marks the like consonants that meet in a word no law has been at yet.
fn note_seams(units: &mut [Unit]) {
    for i in 1..units.len() {
        units[i - 1].seam = is_like_consonant(units[i - 1].seg, units[i].seg);
    }
}

/// Makes one sound of like consonants that a change has brought together
/// within a morpheme, where there is no telling two from one (Hayes 1986,
/// "Inalterability in CV phonology"): a long one between vowels if the
/// language has long consonants, and otherwise a short one.
fn fuse(units: &mut Vec<Unit>, frame: Frame<'_>) {
    let mut i = 0;
    while i + 1 < units.len() {
        let (a, b) = (units[i], units[i + 1]);
        if a.seam || a.morph != b.morph || !is_like_consonant(a.seg, b.seg) {
            i += 1;
            continue;
        }
        // What an open edge hides may be a vowel.
        let before = i
            .checked_sub(1)
            .map_or(frame.left == Edge::Open, |j| units[j].seg.is_vowel());
        let after = units
            .get(i + 2)
            .map_or(frame.right == Edge::Open, |u| u.seg.is_vowel());
        let long = frame.long_consonants && before && after;
        let long = a.seg.consonant_of_length(long);
        units[i].seg = long.or(a.seg.consonant_of_length(false)).unwrap_or(a.seg);
        units[i].seam = b.seam;
        units.remove(i + 1);
    }
}

/// Bare segments as units with no marks, as for an affix.
#[must_use]
pub fn units_of_segments(segs: &[Segment], morph: u16) -> Vec<Unit> {
    let unit = |(i, &seg): (usize, &Segment)| Unit {
        seg,
        stressed: false,
        secondary: false,
        tone: None,
        morph,
        seam: false,
        origin: Some(seg),
        source: u16::try_from(i).ok(),
    };
    let mut out: Vec<Unit> = segs.iter().enumerate().map(unit).collect();
    note_seams(&mut out);
    out
}

/// The segments of a unit string.
#[must_use]
pub fn segments(units: &[Unit]) -> Vec<Segment> {
    units.iter().map(|u| u.seg).collect()
}

/// The sounds that occur. Few of the units bring a new one, so each is first
/// looked up in a table.
#[must_use]
pub fn sounds_of<'a>(units: impl IntoIterator<Item = &'a Unit>) -> BTreeSet<Segment> {
    let mut seen = [0u64; 1 << 10];
    let mut out = BTreeSet::new();
    for u in units {
        let code = usize::from(u.seg.code());
        let (at, bit) = (code / 64, 1 << (code % 64));
        if seen[at] & bit == 0 {
            seen[at] |= bit;
            out.insert(u.seg);
        }
    }
    out
}

/// Whether two unit strings have the same segments.
#[must_use]
pub fn same_sounds(a: &[Unit], b: &[Unit]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.seg == y.seg)
}

/// The tones of a unit string's syllables.
#[must_use]
pub fn tones(units: &[Unit]) -> Vec<Option<Tone>> {
    let nuclei = units.iter().filter(|u| u.seg.is_vowel());
    nuclei.map(|u| u.tone).collect()
}

/// The different tones of a unit string.
#[must_use]
pub fn tone_set(units: &[Unit]) -> Vec<Tone> {
    let nuclei = units.iter().filter(|u| u.seg.is_vowel());
    let mut out: Vec<Tone> = nuclei.filter_map(|u| u.tone).collect();
    out.sort_unstable();
    out.dedup();
    out
}

pub(super) fn has_vowel(units: &[Unit]) -> bool {
    units.iter().any(|u| u.seg.is_vowel())
}

/// Applies a law's rules in order. With `protect`, a rule that would leave
/// a word with no vowel does not apply to it: a law never empties a word.
/// Like consonants that a rule brings together in a morpheme are one sound
/// before the next rule applies.
#[must_use]
pub fn apply_law(rules: &[Rule], units: &[Unit], frame: Frame<'_>, protect: bool) -> Vec<Unit> {
    law_applied(rules, units, frame, protect).unwrap_or_else(|| units.to_vec())
}

/// What [`apply_law`] makes of the word, or `None` if it leaves the word as
/// it is. Laws are tried on every word many times over and leave most alone,
/// so that costs no copy.
#[must_use]
pub fn law_applied(
    rules: &[Rule],
    units: &[Unit],
    frame: Frame<'_>,
    protect: bool,
) -> Option<Vec<Unit>> {
    let mut changed: Option<Vec<Unit>> = None;
    for rule in rules {
        let current = changed.as_deref().unwrap_or(units);
        if let Some(mut next) = rule.applied(current, frame)
            && (!protect || has_vowel(&next) || !has_vowel(current))
        {
            fuse(&mut next, frame);
            changed = Some(next);
        }
    }
    changed.filter(|c| c != units)
}

/// Applies a law to a word in place.
pub fn apply_law_to(rules: &[Rule], units: &mut Vec<Unit>, frame: Frame<'_>, protect: bool) {
    if let Some(next) = law_applied(rules, units, frame, protect) {
        *units = next;
    }
}

/// Syllabifies any string with at least one vowel: medial clusters give the
/// following syllable the longest onset `base` allows, and the rest goes to
/// the coda; word-edge clusters join the nearest syllable whatever their
/// shape. Tone and stress are left unset. This is how forms are syllabified
/// in the middle of a history, before the daughter's phonotactics exist, and
/// it is the division that `σ` in a law refers to.
#[must_use]
pub fn loose_syllabify(segs: &[Segment], base: &Phonotactics) -> Option<Word> {
    let nuclei: Vec<usize> = segs
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.is_vowel().then_some(i))
        .collect();
    let mut starts = vec![0];
    for pair in nuclei.windows(2) {
        let cluster = &segs[pair[0] + 1..pair[1]];
        starts.push(pair[0] + 1 + coda_share(cluster, &base.onset_clusters));
    }
    if nuclei.is_empty() {
        return None;
    }
    let syllables = nuclei
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            let end = starts.get(i + 1).copied().unwrap_or(segs.len());
            Syllable {
                onset: segs[starts[i]..n].to_vec(),
                nucleus: segs[n],
                coda: segs[n + 1..end].to_vec(),
                tone: None,
            }
        })
        .collect();
    Some(Word {
        syllables,
        stress: None,
        secondary: Vec::new(),
    })
}

/// Puts the units' stress and tone on a syllabification of their segments.
/// Stress goes to the first syllable whose nucleus carries it.
#[must_use]
pub fn mark(mut word: Word, units: &[Unit]) -> Word {
    let nuclei = units.iter().filter(|u| u.seg.is_vowel());
    word.stress = None;
    for (i, (syl, unit)) in word.syllables.iter_mut().zip(nuclei).enumerate() {
        syl.tone = unit.tone;
        if unit.stressed && word.stress.is_none() {
            word.stress = Some(i);
        }
    }
    word
}

/// A unit string as a word in the middle of a history: syllabified loosely
/// against `base`, with its own stress and tone. `None` if it has no vowel.
#[must_use]
pub fn loose_word(units: &[Unit], base: &Phonotactics) -> Option<Word> {
    loose_syllabify(&segments(units), base).map(|w| mark(w, units))
}

/// Stresses a word whose stressed vowel the laws removed, by `rule`;
/// `parent` is the parent's prosody and phonotactics, by which the word is
/// loosely syllabified. A word that still has its stress is left alone.
#[must_use]
pub fn restress(units: &[Unit], rule: StressRule, parent: (&Prosody, &Phonotactics)) -> Vec<Unit> {
    let mut out = units.to_vec();
    if units.iter().any(|u| u.stressed) {
        return out;
    }
    let (prosody, base) = parent;
    let prosody = Prosody {
        stress: Some(rule),
        ..prosody.clone()
    };
    let nucleus = loose_word(units, base).and_then(|w| prosody.stress_position(&w, None));
    if let Some(u) = nucleus.and_then(|n| out.iter_mut().filter(|u| u.seg.is_vowel()).nth(n)) {
        u.stressed = true;
    }
    out
}

/// Whether a word has a cluster beyond an obstruent or nasal with a liquid or
/// glide after it: two consonants at its end, any other two at its start, or
/// more between vowels than a coda of one and such an onset. It is what makes
/// syllables complex (WALS 12A).
#[must_use]
pub fn has_hard_cluster(units: &[Unit]) -> bool {
    let easy_onset = |c: &[Unit]| match c {
        [] | [_] => true,
        [a, b] => is_easy_onset(a.seg, b.seg),
        _ => false,
    };
    let mut runs = units.split(|u| u.seg.is_vowel()).peekable();
    if runs.next().is_some_and(|run| !easy_onset(run)) {
        return true;
    }
    std::iter::from_fn(|| Some((runs.next()?, runs.peek().is_none()))).any(|(run, last)| {
        if last {
            run.len() > 1
        } else {
            !easy_onset(run) && !easy_onset(&run[1..])
        }
    })
}

/// Whether every syllable is a vowel with one consonant before it at most.
#[must_use]
pub fn is_open(units: &[Unit]) -> bool {
    let ends = units.last().is_none_or(|u| u.seg.is_vowel());
    let pairs = units.windows(2);
    ends && pairs
        .into_iter()
        .all(|p| p.iter().any(|u| u.seg.is_vowel()))
}

/// A word with a vowel put into each of its hard clusters: after the first
/// consonant at its start, before the last one at its end, and between vowels
/// after what can be a coda. The vowel goes to the morpheme of its neighbour
/// away from the stem's side, as the *e* of English *buses* goes to the ending.
#[must_use]
pub fn eased(units: &[Unit], vowel: Segment) -> Vec<Unit> {
    let mut out = units.to_vec();
    if !has_vowel(&out) {
        return out;
    }
    while has_hard_cluster(&out) {
        let nuclei: Vec<usize> = (0..out.len()).filter(|&i| out[i].seg.is_vowel()).collect();
        let (first, last) = (nuclei[0], nuclei[nuclei.len() - 1]);
        // The word with nothing but one of its clusters.
        let hard = |run: &[Unit], before: bool, after: bool| {
            let v = out[first];
            let edge = |yes: bool| yes.then_some(v);
            let word: Vec<Unit> = edge(before)
                .into_iter()
                .chain(run.iter().copied())
                .chain(edge(after))
                .collect();
            has_hard_cluster(&word)
        };
        let medial = nuclei
            .windows(2)
            .find(|p| hard(&out[p[0] + 1..p[1]], true, true));
        let at = if hard(&out[..first], false, true) {
            1
        } else if hard(&out[last + 1..], true, false) {
            out.len() - 1
        } else if let Some(p) = medial {
            p[0] + 3
        } else {
            break;
        };
        let near = if at == 1 { out[0] } else { out[at] };
        out.insert(
            at,
            Unit {
                seg: vowel,
                stressed: false,
                secondary: false,
                tone: None,
                morph: near.morph,
                seam: false,
                origin: None,
                source: None,
            },
        );
    }
    out
}

/// A unit string as a finished word of the daughter: syllabified by its
/// phonotactics, with the units' stress and tone. A syllable with no tone
/// of its own (an inserted vowel) gets the default tone.
#[must_use]
pub fn finish(units: &[Unit], phonotactics: &Phonotactics, prosody: &Prosody) -> Option<Word> {
    let segs = segments(units);
    let word = phonotactics
        .syllabify(&segs)
        .or_else(|| loose_syllabify(&segs, phonotactics))?;
    let mut word = mark(word, units);
    if let Some(t) = prosody.default_tone() {
        for s in &mut word.syllables {
            s.tone.get_or_insert(t);
        }
    }
    Some(word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phonology::rule::WORD_EDGES;

    fn base() -> Phonotactics {
        let seg = |s: &str| crate::phonology::ipa::parse_segments(s).expect("parses");
        Phonotactics {
            complexity: crate::phonology::catalogue::Complexity::Moderate,
            onset_required: false,
            max_onset: 2,
            max_coda: 1,
            coda_class: crate::phonology::catalogue::CodaClass::Any,
            min_onset_rise: 2,
            s_clusters: false,
            hiatus: false,
            onset_clusters: vec![seg("tr")],
            codas: vec![seg("n")],
            epenthetic_vowel: seg("ə")[0],
            onset_filler: seg("ʔ")[0],
        }
    }

    fn word(s: &str) -> Word {
        s.parse().expect("word parses")
    }

    proptest::proptest! {
        /// Each word has one stressed vowel, whatever law has been at it.
        #[test]
        fn no_law_leaves_a_word_without_stress(
            word in "[ptkʔhslrmnjwaiueoə]{1,9}",
            place in 0..9_usize,
        ) {
            static LAWS: std::sync::OnceLock<Vec<Vec<Rule>>> = std::sync::OnceLock::new();
            let laws = LAWS.get_or_init(|| {
                let cat = crate::data::Catalogue::load_default().expect("data loads");
                cat.sound_changes.laws.into_iter().map(|l| l.rules).collect()
            });
            let segs = crate::phonology::ipa::parse_segments(&word).expect("parses");
            let mut units = units_of_segments(&segs, 0);
            let vowels = segs.iter().filter(|s| s.is_vowel()).count();
            proptest::prop_assume!(vowels > 0);
            if let Some(u) = units.iter_mut().filter(|u| u.seg.is_vowel()).nth(place % vowels) {
                u.stressed = true;
            }
            for law in laws {
                let after = apply_law(law, &units, WORD_EDGES, true);
                let stressed: Vec<&Unit> = after.iter().filter(|u| u.stressed).collect();
                proptest::prop_assert_eq!(stressed.len(), 1);
                proptest::prop_assert!(stressed[0].seg.is_vowel());
            }
        }

        /// Easing leaves no hard cluster, keeps every sound in its order, and
        /// changes nothing in a word without one.
        #[test]
        fn eased_words_have_no_hard_clusters(word in "[ptkslrmnjwaiu]{1,9}") {
            let segs = crate::phonology::ipa::parse_segments(&word).expect("parses");
            let units = units_of_segments(&segs, 0);
            let i = crate::phonology::ipa::parse_segment("i").expect("parses");
            let out = eased(&units, i);
            proptest::prop_assert!(!has_vowel(&units) || !has_hard_cluster(&out));
            let own: Vec<Segment> = out.iter().filter(|u| u.source.is_some()).map(|u| u.seg).collect();
            let was: Vec<Segment> = units.iter().filter(|u| u.source.is_some()).map(|u| u.seg).collect();
            proptest::prop_assert_eq!(own, was);
            if !has_hard_cluster(&units) {
                proptest::prop_assert_eq!(out, units);
            }
        }
    }

    #[test]
    fn units_keep_stress_and_tone_on_their_vowel() {
        let w = word("ka˥.ˈtra˩");
        let units = units_of(&w, 0);
        assert_eq!(loose_word(&units, &base()), Some(w));
    }

    #[test]
    fn loose_syllabification_prefers_the_parent_onsets() {
        let segs = |s: &str| crate::phonology::ipa::parse_segments(s).expect("parses");
        let b = base();
        let show = |s: &str| loose_syllabify(&segs(s), &b).map(|w| w.to_string());
        assert_eq!(show("katra").as_deref(), Some("ka.tra"));
        assert_eq!(show("akta").as_deref(), Some("ak.ta"));
        // Edge clusters stay whole, whatever their shape.
        assert_eq!(show("rtakst").as_deref(), Some("rtakst"));
        assert_eq!(show("aa").as_deref(), Some("a.a"));
        assert_eq!(show("kt"), None);
    }

    #[test]
    fn a_lost_vowel_leaves_its_stress_to_the_nearest() {
        let show = |rule: &str, w: &str| {
            let rule: Rule = rule.parse().expect("parses");
            let after = apply_law(&[rule], &units_of(&word(w), 0), WORD_EDGES, true);
            loose_word(&after, &base()).expect("has vowels").to_string()
        };
        let elision = "V > Ø / _ V";
        assert_eq!(show(elision, "be.ˈka.o"), "be.ˈko");
        // The heir is lost in its turn, and hands the stress on.
        assert_eq!(show(elision, "be.ˈka.i.o"), "be.ˈko");
        assert_eq!(show("V > Ø / _ #", "ka.ta.ˈi"), "ka.ˈta");
        assert_eq!(show("i > Ø", "ka.ˈti.ra"), "ka.ˈtra");
        assert_eq!(show("i > Ø", "ˈka.ti.ra"), "ˈka.tra");
    }

    #[test]
    fn only_a_word_without_stress_is_restressed() {
        let prosody = Prosody {
            tone_system: crate::phonology::catalogue::ToneSystem::None,
            tones: vec![],
            stress: Some(StressRule::Initial),
            secondary: None,
            tone_rules: vec![],
        };
        let b = base();
        let show = |s: &str| {
            let units = restress(&units_of(&word(s), 0), StressRule::Final, (&prosody, &b));
            loose_word(&units, &b).expect("has vowels").to_string()
        };
        assert_eq!(show("ka.ti"), "ka.ˈti");
        assert_eq!(show("ˈka.ti"), "ˈka.ti");
    }

    #[test]
    fn metathesis_moves_the_sound_and_not_the_morpheme() {
        let rule: Rule = "C C > 2 1 / V _ V".parse().expect("parses");
        let mut units = units_of(&word("ˈat"), 0);
        units.extend(units_of(&word("ka˥"), 1));
        let after = apply_law(&[rule], &units, WORD_EDGES, true);
        assert_eq!(
            crate::phonology::ipa::render_segments(&segments(&after)),
            "akta"
        );
        let of = |f: fn(&Unit) -> u16| after.iter().map(f).collect::<Vec<_>>();
        assert_eq!(of(|u| u.morph), [0, 0, 1, 1]);
        assert_eq!(of(|u| u.source.unwrap_or(9)), [0, 0, 1, 1]);
        assert_eq!(after[1].origin, units[2].origin);
    }

    #[test]
    fn like_consonants_that_meet_are_one() {
        let has_long = WORD_EDGES.with_long_consonants(true);
        let show_in = |frame, rule: &str, w: &str| {
            let rule: Rule = rule.parse().expect("parses");
            let after = apply_law(&[rule], &units_of(&word(w), 0), frame, true);
            crate::phonology::ipa::render_segments(&segments(&after))
        };
        let show = |rule: &str, w: &str| show_in(has_long, rule, w);
        assert_eq!(show("ə > Ø", "ka.tə.ta"), "katːa");
        // A language without long consonants gets none by this.
        assert_eq!(show_in(WORD_EDGES, "ə > Ø", "ka.tə.ta"), "kata");
        assert_eq!(show("ə > Ø", "ka.tə.tra"), "katra");
        assert_eq!(show("a > Ø / _ #", "ka.tə.ta"), "katət");
        assert_eq!(show("ə > Ø", "ka.tə.ta.tə"), "katːat");
        assert_eq!(show("ŋ > n", "aŋ.na"), "anːa");
        assert_eq!(show("a > Ø / t _", "a.ta.tːa"), "atːa");
        // Those that met when the word was made are still two.
        assert_eq!(show("ə > Ø", "kat.ta.kə.ka"), "kattakːa");
        // Nor are those of two morphemes one.
        let mut units = units_of(&word("ka.tə"), 0);
        units.extend(units_of(&word("ta"), 1));
        let rule: Rule = "ə > Ø".parse().expect("parses");
        let after = apply_law(&[rule], &units, has_long, true);
        assert_eq!(
            crate::phonology::ipa::render_segments(&segments(&after)),
            "katta"
        );
    }

    #[test]
    fn a_law_never_empties_a_word() {
        let rule: Rule = "V > Ø".parse().expect("parses");
        let units = units_of(&word("ta"), 0);
        assert_eq!(
            apply_law(std::slice::from_ref(&rule), &units, WORD_EDGES, true),
            units
        );
        // An affix may lose its vowel.
        assert_eq!(apply_law(&[rule], &units, WORD_EDGES, false).len(), 1);
    }
}
