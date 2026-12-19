//! Phonotactics: what syllables a language allows, syllabification, and the
//! repair of ill-formed strings.
//!
//! Clusters are licensed by the Sonority Sequencing Principle: onsets rise in
//! sonority by at least a language-specific minimum distance and codas fall
//! (Selkirk 1984; Clements 1990). Sibilant+stop onsets, which violate it, are
//! a separate parameter. The permitted clusters are listed explicitly, so the
//! pamphlet can print them and every check is a lookup.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{CodaClass, Complexity, PhonologyData, pick};
use super::inventory::Inventory;
use super::segment::{Articulator, Manner, Phonation, Place, Segment, Sonority};
use super::word::{Syllable, Word};
use crate::rng::Stream;

/// A language's syllable structure constraints.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Phonotactics {
    pub complexity: Complexity,
    /// Every syllable needs an onset.
    pub onset_required: bool,
    pub max_onset: usize,
    pub max_coda: usize,
    pub coda_class: CodaClass,
    /// Minimum sonority rise between adjacent onset consonants.
    pub min_onset_rise: u8,
    /// Sibilant + voiceless stop onsets are allowed despite falling sonority.
    pub s_clusters: bool,
    /// Vowels may stand next to each other across a syllable boundary.
    pub hiatus: bool,
    /// Permitted onsets of two or more consonants (any single consonant is a
    /// permitted onset).
    pub onset_clusters: Vec<Vec<Segment>>,
    /// Permitted codas of one or more consonants.
    pub codas: Vec<Vec<Segment>>,
    /// The vowel inserted to break up illegal clusters.
    pub epenthetic_vowel: Segment,
    /// The consonant inserted before a vowel that lacks a required onset.
    pub onset_filler: Segment,
}

fn sonority(seg: Segment) -> u8 {
    seg.sonority().level()
}

fn is_voiceless_stop(seg: Segment) -> bool {
    seg.consonant().is_some_and(|c| {
        c.manner == Manner::Stop && c.phonation == Phonation::Voiceless && c.place != Place::Glottal
    })
}

fn is_s(seg: Segment) -> bool {
    seg.consonant().is_some_and(|c| {
        c.is_sibilant() && c.manner == Manner::Fricative && c.phonation == Phonation::Voiceless
    })
}

fn is_guttural(seg: Segment) -> bool {
    seg.consonant()
        .is_some_and(|c| c.place.articulator() == Articulator::Guttural)
}

/// Pairs that sonority allows but languages very often ban: homorganic
/// clusters (*tl, *kx), labial+/w/ (*pw), palatal+/j/, laryngeals in
/// clusters, and secondary-articulated first members.
fn banned_pair(a: Segment, b: Segment) -> bool {
    let (Some(x), Some(y)) = (a.consonant(), b.consonant()) else {
        return true;
    };
    if is_guttural(a) || is_guttural(b) {
        return true;
    }
    if x.place.articulator() == Articulator::Coronal
        && matches!(x.manner, Manner::Stop | Manner::Affricate)
        && y.lateral
    {
        return true;
    }
    // Homorganic pairs (/kx/, /nl/, /pm/-type same-place clusters) are rare
    // onsets; sibilant-initial (/sn/) and rhotic-final (/tr/) ones are not.
    if x.place == y.place && !x.is_sibilant() && !(y.is_liquid() && !y.lateral) {
        return true;
    }
    if y.is_glide() && x.place.articulator() == y.place.articulator() {
        return true;
    }
    if y.is_glide() && y.place == Place::Palatal && x.place == Place::Palatal {
        return true;
    }
    x.secondary != super::segment::Secondary::None
}

/// Whether a two-consonant onset obeys the language's sonority constraints.
fn onset_pair_ok(a: Segment, b: Segment, complexity: Complexity, min_rise: u8) -> bool {
    if banned_pair(a, b) {
        return false;
    }
    match complexity {
        Complexity::Simple => false,
        // Obstruent or nasal + liquid/glide (Latin/Romance-type).
        Complexity::Moderate => {
            a.sonority() <= Sonority::Nasal
                && matches!(b.sonority(), Sonority::Liquid | Sonority::Glide)
                && sonority(b) >= sonority(a) + min_rise
        }
        Complexity::Complex => sonority(b) >= sonority(a) + min_rise,
    }
}

fn coda_single_ok(seg: Segment, class: CodaClass) -> bool {
    let Some(c) = seg.consonant() else {
        return false;
    };
    match class {
        CodaClass::Any => true,
        CodaClass::Sonorants => !c.manner.is_obstruent() && !c.is_glide(),
        CodaClass::Nasals => c.manner == Manner::Nasal,
        CodaClass::ObstruentsAndNasals => {
            (c.manner.is_obstruent()
                && c.phonation == Phonation::Voiceless
                && c.airstream == super::segment::Airstream::Pulmonic)
                || c.manner == Manner::Nasal
        }
    }
}

/// Generates phonotactics for an inventory.
pub fn generate(data: &PhonologyData, inventory: &Inventory, rng: &mut Stream) -> Phonotactics {
    let d = &data.syllables;
    let complexity = pick(rng, &d.complexity).unwrap_or(Complexity::Moderate);
    let onset_required = rng.chance(d.onset_required);
    let coda_class = match complexity {
        Complexity::Simple => CodaClass::Any,
        Complexity::Moderate => pick(rng, &d.codas).unwrap_or(CodaClass::Any),
        Complexity::Complex => CodaClass::Any,
    };
    let min_onset_rise = match complexity {
        Complexity::Moderate => pick(rng, &d.min_onset_rise).unwrap_or(2).max(1),
        _ => pick(rng, &d.min_onset_rise).unwrap_or(2),
    };
    let s_clusters = complexity == Complexity::Complex && rng.chance(d.s_clusters_given_complex);
    let hiatus = !onset_required && rng.chance(d.hiatus);
    let (max_onset, max_coda) = match complexity {
        Complexity::Simple => (1, 0),
        Complexity::Moderate => (2, 1),
        Complexity::Complex => (3, 2),
    };

    let consonants: Vec<Segment> = inventory
        .consonants
        .iter()
        .copied()
        // Clusters are built from the plain consonants; ejectives, aspirates
        // and secondary articulations stand alone, as is typical.
        .filter(|s| {
            s.consonant().is_some_and(|c| {
                c.airstream == super::segment::Airstream::Pulmonic
                    && matches!(c.phonation, Phonation::Voiceless | Phonation::Voiced)
                    && c.secondary == super::segment::Secondary::None
            })
        })
        .collect();

    let keep_onset = d.onset_cluster_share;
    let keep_coda = d.coda_cluster_share;

    let mut onsets: BTreeSet<Vec<Segment>> = BTreeSet::new();
    if max_onset >= 2 {
        for &a in &consonants {
            for &b in &consonants {
                if onset_pair_ok(a, b, complexity, min_onset_rise) && rng.chance(keep_onset) {
                    onsets.insert(vec![a, b]);
                }
            }
        }
        if s_clusters {
            for &s in consonants.iter().filter(|s| is_s(**s)) {
                for &t in consonants.iter().filter(|t| is_voiceless_stop(**t)) {
                    onsets.insert(vec![s, t]);
                }
            }
        }
    }
    if max_onset >= 3 && s_clusters {
        let pairs: Vec<Vec<Segment>> = onsets
            .iter()
            .filter(|p| is_voiceless_stop(p[0]) && p[1].sonority() >= Sonority::Liquid)
            .cloned()
            .collect();
        for &s in consonants.iter().filter(|s| is_s(**s)) {
            for p in &pairs {
                if rng.chance(keep_onset) {
                    onsets.insert(vec![s, p[0], p[1]]);
                }
            }
        }
    }

    let mut codas: BTreeSet<Vec<Segment>> = BTreeSet::new();
    if max_coda >= 1 {
        for &c in &consonants {
            if coda_single_ok(c, coda_class) {
                codas.insert(vec![c]);
            }
        }
    }
    if max_coda >= 2 {
        for &a in &consonants {
            for &b in &consonants {
                // Falling sonority from a sonorant to an obstruent (/nt lk rs/).
                let falls = a.sonority() >= Sonority::Nasal
                    && b.sonority() <= Sonority::Fricative
                    && !banned_pair(a, b)
                    && !a.consonant().is_some_and(|c| c.is_glide());
                if falls && rng.chance(keep_coda) {
                    codas.insert(vec![a, b]);
                }
            }
        }
    }

    let epenthetic_vowel = d
        .epenthetic
        .iter()
        .copied()
        .find(|v| inventory.contains(*v))
        .or_else(|| inventory.vowels.first().copied())
        .unwrap_or(d.epenthetic.first().copied().unwrap_or(Segment::Vowel(
            super::segment::Vowel::new(
                super::segment::Height::Mid,
                super::segment::Backness::Central,
                false,
            ),
        )));

    let onset_filler = ["ʔ", "j", "w", "h"]
        .iter()
        .filter_map(|s| super::ipa::parse_segment(s).ok())
        .find(|s| inventory.contains(*s))
        .or_else(|| inventory.consonants.first().copied())
        .unwrap_or(Segment::Consonant(super::segment::Consonant::plain(
            Place::Glottal,
            Manner::Stop,
        )));

    Phonotactics {
        complexity,
        onset_required,
        max_onset,
        max_coda,
        coda_class,
        min_onset_rise,
        s_clusters,
        hiatus,
        onset_clusters: onsets.into_iter().collect(),
        codas: codas.into_iter().collect(),
        epenthetic_vowel,
        onset_filler,
    }
}

impl Phonotactics {
    /// Whether `cluster` may begin a syllable. The empty onset is legal
    /// unless onsets are required.
    #[must_use]
    pub fn onset_ok(&self, cluster: &[Segment]) -> bool {
        match cluster.len() {
            0 => !self.onset_required,
            1 => !cluster[0].is_vowel(),
            _ => self
                .onset_clusters
                .binary_search_by(|c| c.as_slice().cmp(cluster))
                .is_ok(),
        }
    }

    /// Whether `cluster` may end a syllable.
    #[must_use]
    pub fn coda_ok(&self, cluster: &[Segment]) -> bool {
        cluster.is_empty()
            || self
                .codas
                .binary_search_by(|c| c.as_slice().cmp(cluster))
                .is_ok()
    }

    /// Splits a consonant cluster between two nuclei into coda + onset,
    /// preferring the longest legal onset (the Maximal Onset Principle).
    fn split_medial(&self, cluster: &[Segment]) -> Option<usize> {
        (0..=cluster.len()).find(|&k| {
            // k consonants go to the coda.
            self.coda_ok(&cluster[..k])
                && self.onset_ok(&cluster[k..])
                && !(cluster[k..].is_empty() && !self.hiatus)
        })
    }

    /// Syllabifies a segment string, or `None` if it is not well-formed.
    /// Tone and stress are left unset.
    #[must_use]
    pub fn syllabify(&self, segs: &[Segment]) -> Option<Word> {
        let nuclei: Vec<usize> = segs
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.is_vowel().then_some(i))
            .collect();
        let (&first, &last) = (nuclei.first()?, nuclei.last()?);
        if !self.onset_ok(&segs[..first]) || !self.coda_ok(&segs[last + 1..]) {
            return None;
        }
        // Boundaries: where each syllable starts.
        let mut starts = vec![0];
        for pair in nuclei.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let k = self.split_medial(&segs[a + 1..b])?;
            starts.push(a + 1 + k);
        }
        let mut syllables = Vec::with_capacity(nuclei.len());
        for (i, &n) in nuclei.iter().enumerate() {
            let start = starts[i];
            let end = starts.get(i + 1).copied().unwrap_or(segs.len());
            syllables.push(Syllable {
                onset: segs[start..n].to_vec(),
                nucleus: segs[n],
                coda: segs[n + 1..end].to_vec(),
                tone: None,
            });
        }
        Some(Word {
            syllables,
            stress: None,
        })
    }

    /// Whether a word's syllables all obey the phonotactics.
    #[must_use]
    pub fn word_ok(&self, word: &Word) -> bool {
        let syls = &word.syllables;
        !syls.is_empty()
            && syls.iter().enumerate().all(|(i, s)| {
                s.nucleus.is_vowel()
                    && self.onset_ok(&s.onset)
                    && self.coda_ok(&s.coda)
                    && (self.hiatus
                        || i == 0
                        || !s.onset.is_empty()
                        || !syls[i - 1].coda.is_empty())
            })
    }

    /// Repairs a segment string into a well-formed word: vowel hiatus is
    /// resolved by eliding the first vowel, and illegal clusters are broken
    /// up by inserting the epenthetic vowel. Returns the word and whether
    /// anything was repaired.
    #[must_use]
    pub fn repair(&self, segs: &[Segment]) -> (Word, bool) {
        if let Some(w) = self.syllabify(segs) {
            return (w, false);
        }
        let mut s = self.resolve_hiatus(segs);
        if !s.iter().any(|x| x.is_vowel()) {
            s.push(self.epenthetic_vowel);
        }
        if self.onset_required && s.first().is_some_and(|x| x.is_vowel()) {
            s.insert(0, self.onset_filler);
        }
        let s = self.epenthesize(&s);
        match self.syllabify(&s) {
            Some(w) => (w, true),
            // Epenthesis always yields CV-legal material, so this is only
            // reachable with onset_required and a vowel-initial word; give it
            // the default parse with each vowel a syllable.
            None => (self.fallback(&s), true),
        }
    }

    fn resolve_hiatus(&self, segs: &[Segment]) -> Vec<Segment> {
        if self.hiatus {
            return segs.to_vec();
        }
        let mut out: Vec<Segment> = Vec::with_capacity(segs.len());
        for &seg in segs {
            if seg.is_vowel() && out.last().is_some_and(|p| p.is_vowel()) {
                out.pop();
            }
            out.push(seg);
        }
        out
    }

    /// Breaks every illegal cluster with the epenthetic vowel. The longest
    /// legal coda stays with the preceding syllable; the rest is cut into
    /// legal onsets, each followed by the epenthetic vowel, except the last,
    /// which joins the following nucleus.
    fn epenthesize(&self, segs: &[Segment]) -> Vec<Segment> {
        let v = self.epenthetic_vowel;
        let mut out = Vec::with_capacity(segs.len() + 4);
        let mut i = 0;
        let mut seen_vowel = false;
        while i < segs.len() {
            if segs[i].is_vowel() {
                out.push(segs[i]);
                seen_vowel = true;
                i += 1;
                continue;
            }
            let start = i;
            while i < segs.len() && !segs[i].is_vowel() {
                i += 1;
            }
            let cluster = &segs[start..i];
            let has_right = i < segs.len();
            let fine = match (seen_vowel, has_right) {
                (true, true) => self.split_medial(cluster).is_some(),
                (true, false) => self.coda_ok(cluster),
                (false, true) => self.onset_ok(cluster),
                (false, false) => false,
            };
            if fine {
                out.extend_from_slice(cluster);
                continue;
            }
            let coda_len = if seen_vowel {
                (0..=cluster.len().min(self.max_coda))
                    .rev()
                    .find(|&k| self.coda_ok(&cluster[..k]))
                    .unwrap_or(0)
            } else {
                0
            };
            out.extend_from_slice(&cluster[..coda_len]);
            let mut rest = &cluster[coda_len..];
            while !rest.is_empty() {
                if has_right && self.onset_ok(rest) {
                    out.extend_from_slice(rest);
                    break;
                }
                let take = (1..=rest.len().min(self.max_onset.max(1)))
                    .rev()
                    .find(|&k| self.onset_ok(&rest[..k]))
                    .unwrap_or(1);
                out.extend_from_slice(&rest[..take]);
                rest = &rest[take..];
                out.push(v);
            }
        }
        out
    }

    /// The phonotactics that a set of syllabified words shows: exactly the
    /// clusters and codas that occur, the syllable type they amount to, and
    /// whether onsetless syllables and hiatus occur. This is how a daughter
    /// language's phonotactics are rebuilt after sound change: the new forms
    /// define them, rather than being forced back into the parent's shapes.
    /// The repair segments are kept from `base` while they are still
    /// phonemes, and otherwise re-chosen: the first of `epenthetic` in the
    /// inventory, and a glottal stop, glide or /h/ as onset filler.
    #[must_use]
    pub fn from_words(
        base: &Self,
        words: &[Word],
        inventory: &Inventory,
        epenthetic: &[Segment],
    ) -> Self {
        let syllables = || words.iter().flat_map(|w| w.syllables.iter());
        let onset_clusters: BTreeSet<Vec<Segment>> = syllables()
            .filter(|s| s.onset.len() >= 2)
            .map(|s| s.onset.clone())
            .collect();
        let codas: BTreeSet<Vec<Segment>> = syllables()
            .filter(|s| !s.coda.is_empty())
            .map(|s| s.coda.clone())
            .collect();
        let max_onset = syllables().map(|s| s.onset.len()).max().unwrap_or(0).max(1);
        let max_coda = syllables().map(|s| s.coda.len()).max().unwrap_or(0);
        let liquid_second = onset_clusters
            .iter()
            .all(|c| c.len() == 2 && matches!(c[1].sonority(), Sonority::Liquid | Sonority::Glide));
        let complexity = if max_onset <= 1 && max_coda == 0 {
            Complexity::Simple
        } else if max_onset <= 2 && max_coda <= 1 && liquid_second {
            Complexity::Moderate
        } else {
            Complexity::Complex
        };
        let coda_consonants: BTreeSet<Segment> = codas.iter().flatten().copied().collect();
        let coda_class = [
            CodaClass::Nasals,
            CodaClass::Sonorants,
            CodaClass::ObstruentsAndNasals,
        ]
        .into_iter()
        .find(|class| {
            !coda_consonants.is_empty()
                && coda_consonants.iter().all(|s| coda_single_ok(*s, *class))
        })
        .unwrap_or(CodaClass::Any);
        let s_clusters = onset_clusters
            .iter()
            .any(|c| is_s(c[0]) && is_voiceless_stop(c[1]));
        let min_onset_rise = onset_clusters
            .iter()
            .filter(|c| !(is_s(c[0]) && is_voiceless_stop(c[1])))
            .flat_map(|c| {
                c.windows(2)
                    .map(|p| sonority(p[1]).saturating_sub(sonority(p[0])))
                    .collect::<Vec<_>>()
            })
            .min()
            .unwrap_or(base.min_onset_rise);
        let onset_required = syllables().all(|s| !s.onset.is_empty());
        let hiatus = words.iter().any(|w| {
            w.syllables
                .windows(2)
                .any(|p| p[0].coda.is_empty() && p[1].onset.is_empty())
        });
        let epenthetic_vowel = if inventory.contains(base.epenthetic_vowel) {
            base.epenthetic_vowel
        } else {
            epenthetic
                .iter()
                .chain(&inventory.vowels)
                .copied()
                .find(|v| inventory.contains(*v))
                .unwrap_or(base.epenthetic_vowel)
        };
        let onset_filler = if inventory.contains(base.onset_filler) {
            base.onset_filler
        } else {
            ["ʔ", "j", "w", "h"]
                .iter()
                .filter_map(|s| super::ipa::parse_segment(s).ok())
                .chain(inventory.consonants.iter().copied())
                .find(|s| inventory.contains(*s))
                .unwrap_or(base.onset_filler)
        };
        Self {
            complexity,
            onset_required,
            max_onset,
            max_coda,
            coda_class,
            min_onset_rise,
            s_clusters,
            hiatus,
            onset_clusters: onset_clusters.into_iter().collect(),
            codas: codas.into_iter().collect(),
            epenthetic_vowel,
            onset_filler,
        }
    }

    fn fallback(&self, segs: &[Segment]) -> Word {
        let mut syllables: Vec<Syllable> = Vec::new();
        let mut onset = Vec::new();
        for &s in segs {
            if s.is_vowel() {
                syllables.push(Syllable {
                    onset: std::mem::take(&mut onset),
                    nucleus: s,
                    coda: Vec::new(),
                    tone: None,
                });
            } else {
                onset.push(s);
            }
        }
        if let Some(last) = syllables.last_mut() {
            last.coda = onset;
        }
        Word {
            syllables,
            stress: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::phonology::inventory;
    use crate::phonology::ipa::{parse_segments, render_segments};
    use crate::rng::Seed;
    use proptest::prelude::*;

    fn language(seed: u64) -> (Inventory, Phonotactics) {
        let cat = Catalogue::load_default().expect("data loads");
        let inv = inventory::generate(&cat.phonology, &mut Stream::new(Seed(seed), "inv"));
        let pt = generate(&cat.phonology, &inv, &mut Stream::new(Seed(seed), "pt"));
        (inv, pt)
    }

    fn moderate() -> Phonotactics {
        let seg = |s: &str| parse_segments(s).unwrap();
        Phonotactics {
            complexity: Complexity::Moderate,
            onset_required: false,
            max_onset: 2,
            max_coda: 1,
            coda_class: CodaClass::Sonorants,
            min_onset_rise: 2,
            s_clusters: false,
            hiatus: false,
            onset_clusters: vec![seg("pr"), seg("tr")],
            codas: vec![seg("l"), seg("n")],
            epenthetic_vowel: seg("ə")[0],
            onset_filler: seg("ʔ")[0],
        }
    }

    #[test]
    fn syllabifies_with_maximal_onsets() {
        let pt = moderate();
        let w = pt.syllabify(&parse_segments("antra").unwrap()).unwrap();
        assert_eq!(w.to_string(), "an.tra");
        let w = pt.syllabify(&parse_segments("apra").unwrap()).unwrap();
        assert_eq!(w.to_string(), "a.pra");
        assert!(pt.syllabify(&parse_segments("akta").unwrap()).is_none());
        assert!(
            pt.syllabify(&parse_segments("aa").unwrap()).is_none(),
            "no hiatus"
        );
    }

    #[test]
    fn repairs_illegal_strings() {
        let pt = moderate();
        let fix = |s: &str| pt.repair(&parse_segments(s).unwrap()).0.to_string();
        assert_eq!(fix("akta"), "a.kə.ta");
        assert_eq!(fix("ktra"), "kə.tra");
        assert_eq!(fix("tak"), "ta.kə");
        assert_eq!(fix("kanta"), "kan.ta");
        // Hiatus is resolved by eliding the first vowel.
        assert_eq!(fix("tai"), "ti");
        assert_eq!(fix("k"), "kə");
    }

    #[test]
    fn generated_clusters_obey_sonority() {
        for seed in 0..50 {
            let (_, pt) = language(seed);
            for c in &pt.onset_clusters {
                let sclust = pt.s_clusters && is_s(c[0]);
                if !sclust {
                    for w in c.windows(2) {
                        assert!(
                            sonority(w[1]) >= sonority(w[0]) + pt.min_onset_rise,
                            "seed {seed}: {}",
                            render_segments(c)
                        );
                    }
                }
            }
            for c in pt.codas.iter().filter(|c| c.len() == 2) {
                assert!(
                    sonority(c[0]) > sonority(c[1]),
                    "seed {seed}: {}",
                    render_segments(c)
                );
            }
        }
    }

    proptest! {
        /// Repair always yields a word that satisfies the phonotactics, from
        /// any string over the inventory.
        #[test]
        fn repair_yields_legal_words(seed in 0u64..40, picks in prop::collection::vec(0usize..1000, 1..10)) {
            let (inv, pt) = language(seed);
            let all: Vec<Segment> = inv.all().collect();
            let segs: Vec<Segment> = picks.iter().map(|&i| all[i % all.len()]).collect();
            let (word, _) = pt.repair(&segs);
            prop_assert!(pt.word_ok(&word), "seed {} {:?} -> {}", seed, render_segments(&segs), word);
        }
    }
}
