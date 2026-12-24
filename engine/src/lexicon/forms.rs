//! Building word forms that obey a language's phonology.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::data::Catalogue;
use crate::phonology::catalogue::{SegmentFrequency, WordData};
use crate::phonology::harmony::{Harmony, Side};
use crate::phonology::inventory::{Inventory, frequency_weight};
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::Prosody;
use crate::phonology::segment::{Segment, is_geminate};
use crate::phonology::word::{Tone, Word};
use crate::record::Language;
use crate::rng::Stream;

/// The segmental shape of a grammatical affix.
#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    schemars::JsonSchema,
)]
pub enum AffixShape {
    V,
    C,
    CV,
    VC,
    CVC,
}

/// Everything needed to build forms for one language.
#[derive(Clone, Copy, Debug)]
pub struct FormMaker<'a> {
    pub words: &'a WordData,
    pub frequency: &'a SegmentFrequency,
    pub inventory: &'a Inventory,
    pub phonotactics: &'a Phonotactics,
    pub prosody: &'a Prosody,
    pub harmony: Option<&'a Harmony>,
}

impl<'a> FormMaker<'a> {
    /// The maker of a finished language's forms.
    #[must_use]
    pub fn of(cat: &'a Catalogue, language: &'a Language) -> Self {
        Self {
            words: &cat.phonology.words,
            frequency: &cat.phonology.segment_frequency,
            inventory: &language.phonology.inventory,
            phonotactics: &language.phonology.phonotactics,
            prosody: &language.phonology.prosody,
            harmony: language.phonology.harmony.as_ref(),
        }
    }
}

impl FormMaker<'_> {
    fn weighted(&self, rng: &mut Stream, items: &[Segment]) -> Option<Segment> {
        rng.choose_weighted(items, |s| frequency_weight(self.frequency, *s))
            .copied()
    }

    /// A consonant for anywhere in a word but between vowels, the only place
    /// where a new form has a geminate.
    fn consonant(&self, rng: &mut Stream) -> Option<Segment> {
        let all = &self.inventory.consonants;
        let short: Vec<Segment> = all.iter().copied().filter(|s| !is_geminate(*s)).collect();
        self.weighted(rng, if short.is_empty() { all } else { &short })
    }

    fn vowel(&self, rng: &mut Stream) -> Option<Segment> {
        self.weighted(rng, &self.inventory.vowels)
    }

    fn cluster(&self, rng: &mut Stream, clusters: &[&Vec<Segment>]) -> Option<Vec<Segment>> {
        rng.choose_weighted(clusters, |c| {
            // Geometric mean would need roots; the minimum is a fair proxy
            // for how marked a cluster is.
            c.iter()
                .map(|s| frequency_weight(self.frequency, *s))
                .min()
                .unwrap_or(1)
        })
        .map(|c| (*c).clone())
    }

    /// An onset, which may be a geminate if it stands `after_vowel`.
    fn onset(&self, rng: &mut Stream, initial: bool, after_vowel: bool) -> Vec<Segment> {
        let pt = self.phonotactics;
        let w = self.words;
        if !pt.onset_required {
            let empty = if initial {
                rng.chance(w.initial_vowel)
            } else {
                pt.hiatus && rng.chance(w.medial_hiatus)
            };
            if empty {
                return Vec::new();
            }
        }
        if !pt.onset_clusters.is_empty() && rng.chance(w.complex_onset) {
            let all: Vec<&Vec<Segment>> = pt.onset_clusters.iter().collect();
            if let Some(c) = self.cluster(rng, &all) {
                return c;
            }
        }
        if after_vowel {
            let any = self.weighted(rng, &self.inventory.consonants);
            return any.into_iter().collect();
        }
        self.consonant(rng).into_iter().collect()
    }

    fn coda(&self, rng: &mut Stream) -> Vec<Segment> {
        let pt = self.phonotactics;
        if pt.codas.is_empty() || !rng.chance(self.words.coda) {
            return Vec::new();
        }
        let complex = rng.chance(self.words.complex_coda);
        let pool: Vec<&Vec<Segment>> = pt
            .codas
            .iter()
            .filter(|c| (c.len() > 1) == complex)
            .collect();
        let pool = if pool.is_empty() {
            pt.codas.iter().filter(|c| c.len() == 1).collect()
        } else {
            pool
        };
        self.cluster(rng, &pool).unwrap_or_default()
    }

    fn tone(&self, rng: &mut Stream) -> Option<Tone> {
        rng.choose(&self.prosody.tones).copied()
    }

    /// Syllabifies segments canonically (maximal onsets), repairing if
    /// needed, then gives syllables their tones and assigns stress. `tones`
    /// and `lexical_stress` go by the vowels of `segs`, and stay with those
    /// vowels when the repair inserts others; an elided vowel's pass to the
    /// vowel it gave way to, unless that has its own. Inserted vowels agree
    /// with the others where the language has harmony.
    #[must_use]
    pub fn finish(
        &self,
        segs: &[Segment],
        tones: &[Option<Tone>],
        lexical_stress: Option<usize>,
    ) -> Word {
        let (mut word, places, repaired) = self.phonotactics.repair_traced(segs);
        if let Some(h) = self.harmony.filter(|_| repaired) {
            let class = h.class(segs);
            for (i, syl) in word.syllables.iter_mut().enumerate() {
                if !places.contains(&i) {
                    syl.nucleus = h.to_side(syl.nucleus, class);
                }
            }
        }
        for (&place, tone) in places.iter().zip(tones) {
            if let Some(syl) = word.syllables.get_mut(place).filter(|_| tone.is_some()) {
                syl.tone = *tone;
            }
        }
        let stress = lexical_stress.map(|v| places.get(v).copied().unwrap_or(v));
        self.prosody.apply(&mut word, stress);
        word
    }

    /// Segments with the vowels of one set, where the language has harmony.
    #[must_use]
    pub fn harmonized(&self, segs: Vec<Segment>) -> Vec<Segment> {
        match self.harmony {
            Some(h) => h.harmonized(&segs),
            None => segs,
        }
    }

    /// One attempt at a root of `n` syllables.
    fn attempt(&self, n: usize, rng: &mut Stream) -> Word {
        let mut segs = Vec::new();
        let mut tones = Vec::with_capacity(n);
        for i in 0..n {
            let after_vowel = segs.last().is_some_and(|s: &Segment| s.is_vowel());
            let onset = self.onset(rng, i == 0, after_vowel);
            // Avoid an onsetless syllable right after a vowel when hiatus is
            // not allowed.
            let onset = if onset.is_empty() && i > 0 && !self.phonotactics.hiatus {
                self.consonant(rng).into_iter().collect()
            } else {
                onset
            };
            segs.extend(onset);
            if let Some(v) = self.vowel(rng) {
                segs.push(v);
            }
            segs.extend(self.coda(rng));
            tones.push(self.tone(rng));
        }
        let segs = self.harmonized(segs);
        let lexical = self.prosody.stress.map(|_| rng.index(n));
        self.finish(&segs, &tones, lexical)
    }

    /// A root for a concept of the given frequency class (1 = most
    /// frequent), avoiding the phoneme strings in `used` when it can.
    pub fn root(&self, frequency: u8, rng: &mut Stream, used: &BTreeSet<String>) -> Word {
        let w = self.words;
        let base = match self.phonotactics.complexity {
            crate::phonology::catalogue::Complexity::Simple => w.syllables_simple,
            crate::phonology::catalogue::Complexity::Moderate => w.syllables_moderate,
            crate::phonology::catalogue::Complexity::Complex => w.syllables_complex,
        };
        let bias = w.frequency_bias[usize::from(frequency.clamp(1, 5) - 1)];
        let weights: Vec<u32> = base.iter().zip(bias).map(|(b, f)| b * f).collect();
        let mut word = None;
        for _ in 0..=w.homophone_retries {
            let n = rng.weighted_index(&weights).unwrap_or(1) + 1;
            let candidate = self.attempt(n, rng);
            let fresh = !used.contains(&candidate.phonemes());
            word = Some(candidate);
            if fresh {
                break;
            }
        }
        word.unwrap_or_else(|| self.attempt(1, rng))
    }

    /// A stem with vowels of the set that another word has, if the language
    /// has harmony.
    #[must_use]
    pub fn harmonized_with(&self, stem: &Word, other: &Word) -> Word {
        let Some(h) = self.harmony else {
            return stem.clone();
        };
        let segs = h.shifted(&stem.segments(), h.class(&other.segments()));
        let tones: Vec<Option<Tone>> = stem.syllables.iter().map(|s| s.tone).collect();
        self.finish(&segs, &tones, stem.stress)
    }

    /// The segments of an affix of the given shape, using single consonants
    /// and short vowels: where the language has harmony, those of the first
    /// set.
    pub fn affix(&self, shape: AffixShape, rng: &mut Stream) -> Vec<Segment> {
        let short: Vec<Segment> = self
            .inventory
            .vowels
            .iter()
            .copied()
            .filter(|v| v.vowel().is_some_and(|v| !v.long && !v.nasal))
            .collect();
        let vowel = self.weighted(rng, &short);
        let mut out = Vec::new();
        match shape {
            AffixShape::V => out.extend(vowel),
            AffixShape::C => out.extend(self.consonant(rng)),
            AffixShape::CV => {
                out.extend(self.consonant(rng));
                out.extend(vowel);
            }
            AffixShape::VC => {
                out.extend(vowel);
                out.extend(self.consonant(rng));
            }
            AffixShape::CVC => {
                out.extend(self.consonant(rng));
                out.extend(vowel);
                out.extend(self.consonant(rng));
            }
        }
        match self.harmony {
            Some(h) => h.shifted(&out, Side::First),
            None => out,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FormMaker;
    use crate::data::Catalogue;
    use crate::phonology::catalogue::{CodaClass, Complexity, StressRule, ToneSystem};
    use crate::phonology::inventory::Inventory;
    use crate::phonology::ipa::{parse_segment, parse_segments};
    use crate::phonology::phonotactics::Phonotactics;
    use crate::phonology::prosody::Prosody;
    use crate::phonology::word::Tone;

    /// Finishes `segs` in a CV language with lexical stress and two tones.
    fn finish(segs: &str, tones: &[Option<Tone>], stress: usize) -> String {
        let cat = Catalogue::load_default().expect("data loads");
        let seg = |s: &str| parse_segment(s).expect("parses");
        let inventory = Inventory::from_segments(parse_segments("dŋksaieə").expect("parses"));
        let phonotactics = Phonotactics {
            complexity: Complexity::Simple,
            onset_required: false,
            max_onset: 1,
            max_coda: 0,
            coda_class: CodaClass::Any,
            min_onset_rise: 2,
            s_clusters: false,
            hiatus: false,
            onset_clusters: vec![],
            codas: vec![],
            epenthetic_vowel: seg("ə"),
            onset_filler: seg("k"),
        };
        let prosody = Prosody {
            tone_system: ToneSystem::TwoLevel,
            tones: vec![Tone::High, Tone::Low],
            stress: Some(StressRule::Lexical),
            secondary: None,
            tone_rules: Vec::new(),
        };
        let maker = FormMaker {
            words: &cat.phonology.words,
            frequency: &cat.phonology.segment_frequency,
            inventory: &inventory,
            phonotactics: &phonotactics,
            prosody: &prosody,
            harmony: None,
        };
        maker
            .finish(&parse_segments(segs).expect("parses"), tones, Some(stress))
            .to_string()
    }

    #[test]
    fn stress_and_tone_stay_on_their_vowel_through_epenthesis() {
        // d- + ŋe: the inserted vowel takes neither.
        assert_eq!(finish("dŋe", &[Some(Tone::High)], 0), "də˩.ˈŋe˥");
    }

    #[test]
    fn an_elided_vowel_leaves_its_stress_and_tone() {
        // sa + -i: the suffix has no tone of its own.
        assert_eq!(finish("sai", &[Some(Tone::High), None], 0), "ˈsi˥");
        // ka- + iŋa: the prefix gives way to the stem's vowel, which keeps
        // its own.
        let tones = [None, Some(Tone::High), Some(Tone::Low)];
        assert_eq!(finish("kaiŋa", &tones, 1), "ˈki˥.ŋa˩");
    }
}
