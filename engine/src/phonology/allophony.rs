//! Allophony: an ordered set of rules from phonemic to surface forms.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::inventory::Inventory;
use super::phonotactics::Phonotactics;
use super::prosody::Prosody;
use super::rule::{Carrier, Frame, Pattern, Rule, StressDegree};
use super::segment::Segment;
use super::segment::Vowel;
use super::tone::{CatalogueToneRule, ToneRuleData, tones_of};
use super::vowel_space::quality;
use super::word::{Tone, Word};
use crate::phonology::word_frame;
use crate::rng::Stream;

/// The contents of `data/allophony.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllophonyData {
    pub max_rules: usize,
    pub min_affected_words: usize,
    pub rules: Vec<CatalogueRule>,
    pub tone: ToneRuleData,
    pub tone_rules: Vec<CatalogueToneRule>,
}

/// One candidate allophonic rule.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogueRule {
    pub name: String,
    pub rule: Rule,
    pub weight: u32,
    #[serde(default)]
    pub requires: Vec<Pattern>,
    #[serde(default)]
    pub forbids: Vec<Pattern>,
    /// Languages showing the pattern, for the data file's readers.
    #[serde(default)]
    pub example: String,
}

/// An adopted allophonic rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AllophonicRule {
    pub name: String,
    pub rule: Rule,
}

impl CatalogueRule {
    /// Whether a language with this inventory, and with stress or without,
    /// may have the rule.
    #[must_use]
    pub fn eligible(&self, inventory: &Inventory, has_stress: bool) -> bool {
        (has_stress || !self.rule.mentions_stress())
            && self
                .requires
                .iter()
                .all(|p| inventory.all().any(|s| p.matches(s)))
            && !self
                .forbids
                .iter()
                .any(|p| inventory.all().any(|s| p.matches(s)))
    }
}

/// A segment and its syllable's stress and tone, if it is the nucleus, so that
/// a rule conditioned on them (one that began as a sound law) applies.
#[derive(Clone, Copy)]
struct Phone {
    seg: Segment,
    stress: Option<StressDegree>,
    tone: Option<Tone>,
}

impl Carrier for Phone {
    fn segment(&self) -> Segment {
        self.seg
    }
    fn stress(&self) -> Option<StressDegree> {
        self.stress
    }
    fn tone(&self) -> Option<Option<Tone>> {
        Some(self.tone)
    }
    fn with_tone(self, tone: Option<Tone>) -> Self {
        Self { tone, ..self }
    }
    fn with_secondary(self, secondary: bool) -> Self {
        let stress = self.stress.map(|s| match (s, secondary) {
            (StressDegree::Main, _) => s,
            (_, true) => StressDegree::Secondary,
            (_, false) => StressDegree::Unstressed,
        });
        Self { stress, ..self }
    }
    fn replaced(&self, seg: Segment) -> Self {
        Self {
            seg,
            stress: self.stress.map(|s| {
                if seg.is_vowel() {
                    s
                } else {
                    StressDegree::Unstressed
                }
            }),
            tone: self.tone.filter(|_| seg.is_vowel()),
        }
    }
    fn inserted(seg: Segment, _: Option<&Self>, _: Option<&Self>) -> Self {
        Self {
            seg,
            stress: Some(StressDegree::Unstressed),
            tone: None,
        }
    }
}

/// A word's segments, each marked stressed if it is the nucleus of the
/// stressed syllable. Words without stress leave stress unknown.
fn phones(word: &Word) -> Vec<Phone> {
    let mut out = Vec::new();
    for (i, syl) in word.syllables.iter().enumerate() {
        for seg in syl.segments() {
            let nucleus = seg == syl.nucleus && seg.is_vowel();
            out.push(Phone {
                seg,
                stress: word.stress.map(|s| {
                    if nucleus && s == i {
                        StressDegree::Main
                    } else {
                        StressDegree::Unstressed
                    }
                }),
                tone: syl.tone.filter(|_| nucleus),
            });
        }
    }
    out
}

/// How many of `words` a rule changes, on its own.
#[must_use]
pub fn words_changed(rule: &Rule, words: &[&Word], frame: Frame<'_>) -> usize {
    words
        .iter()
        .filter(|w| {
            let before = phones(w);
            let same = |after: Vec<Phone>| {
                after.len() == before.len()
                    && after.iter().zip(&before).all(|(a, b)| a.seg == b.seg)
            };
            rule.applied(&before, frame).is_some_and(|a| !same(a))
        })
        .count()
}

/// The surface (phonetic) form of a phonemic word, after its tone rules and
/// with its secondary stress.
#[must_use]
pub fn surface(
    rules: &[AllophonicRule],
    phonotactics: &Phonotactics,
    prosody: &Prosody,
    word: &Word,
) -> Word {
    let frame = word_frame(phonotactics, prosody);
    let mut ps = phones(word);
    for r in rules {
        if let Some(next) = r.rule.applied(&ps, frame) {
            ps = next;
        }
    }
    let segs: Vec<Segment> = ps.iter().map(|p| p.seg).collect();
    let mut out = reshape(word, &segs, phonotactics);
    for r in &prosody.tone_rules {
        let tones = r.rule.apply(&tones_of(&out));
        for (syl, tone) in out.syllables.iter_mut().zip(tones) {
            syl.tone = tone;
        }
    }
    if let (Some(rhythm), Some(main)) = (prosody.secondary, out.stress) {
        out.secondary = rhythm.syllables(out.len(), main);
    }
    out
}

/// For each rule (counted from 0), the vowel qualities it changes in
/// `words`: the phoneme's quality and the quality the rule gives it. A
/// change made to an earlier rule's output is credited to the original
/// phoneme. Words whose length a rule changes are not followed past it.
#[must_use]
pub fn vowel_changes(
    rules: &[AllophonicRule],
    words: &[&Word],
    frame: Frame<'_>,
) -> std::collections::BTreeSet<(usize, Vowel, Vowel)> {
    let mut out = std::collections::BTreeSet::new();
    for w in words {
        let mut segs = phones(w);
        let origin: Vec<Option<Vowel>> = segs.iter().map(|s| s.seg.vowel()).collect();
        for (i, r) in rules.iter().enumerate() {
            let next = r.rule.apply_in(&segs, frame);
            if next.len() != segs.len() {
                break;
            }
            for ((before, after), from) in segs.iter().zip(&next).zip(&origin) {
                if let (Some(b), Some(a), Some(o)) = (before.seg.vowel(), after.seg.vowel(), from)
                    && quality(b) != quality(a)
                    && quality(*o) != quality(a)
                {
                    out.insert((i, quality(*o), quality(a)));
                }
            }
            segs = next;
        }
    }
    out
}

/// Fits new segments back into a word's syllables: slot by slot when the
/// length is unchanged, otherwise by resyllabifying, keeping each
/// syllable's tone and the stress position.
fn reshape(word: &Word, segs: &[super::segment::Segment], phonotactics: &Phonotactics) -> Word {
    let mut out = word.clone();
    if segs.len() == word.segments().len() {
        let mut it = segs.iter().copied();
        for syl in &mut out.syllables {
            for s in syl
                .onset
                .iter_mut()
                .chain(std::iter::once(&mut syl.nucleus))
                .chain(syl.coda.iter_mut())
            {
                if let Some(n) = it.next() {
                    *s = n;
                }
            }
        }
        return out;
    }
    let (mut w, _) = phonotactics.repair(segs);
    if w.len() == word.len() {
        for (new, old) in w.syllables.iter_mut().zip(&word.syllables) {
            new.tone = old.tone;
        }
        w.stress = word.stress;
    }
    w
}

/// Chooses allophonic rules for a language: eligible by inventory, and
/// visibly active in `words`.
pub fn generate(
    d: &AllophonyData,
    inventory: &Inventory,
    frame: Frame<'_>,
    words: &[&Word],
    rng: &mut Stream,
) -> Vec<AllophonicRule> {
    let has_stress = words.iter().any(|w| w.stress.is_some());
    let candidates: Vec<(usize, &CatalogueRule)> = d
        .rules
        .iter()
        .enumerate()
        .filter(|(_, r)| r.eligible(inventory, has_stress))
        .filter(|(_, r)| words_changed(&r.rule, words, frame) >= d.min_affected_words)
        .collect();
    let weights: Vec<u32> = candidates.iter().map(|(_, r)| r.weight).collect();
    let count = rng.range_inclusive(0, u32::try_from(d.max_rules).unwrap_or(u32::MAX));
    let mut chosen: Vec<usize> = rng
        .weighted_sample_indices(&weights, count as usize)
        .into_iter()
        .map(|i| candidates[i].0)
        .collect();
    // The rules apply in catalogue order.
    chosen.sort_unstable();
    chosen
        .into_iter()
        .map(|i| AllophonicRule {
            name: d.rules[i].name.clone(),
            rule: d.rules[i].rule.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{AllophonicRule, vowel_changes};
    use crate::data::Catalogue;
    use crate::history::form::{Unit, units_of_segments};
    use crate::phonology::ipa::{parse_segments, render_segments};
    use crate::phonology::rule::{Carrier, WORD_EDGES};
    use crate::phonology::word::{Tone, Word};

    fn rule(name: &str, notation: &str) -> AllophonicRule {
        AllophonicRule {
            name: name.to_owned(),
            rule: notation.parse().expect("rule parses"),
        }
    }

    #[test]
    fn vowel_changes_credit_the_original_phoneme() {
        let rules = [
            rule("lowering", "[+syllabic -high -low] > [lower] / _ C #"),
            rule("nasalization", "V > [+nasal] / _ [+nasal -syllabic]"),
            rule("raising", "[+syllabic -low] > [raise] / _ C #"),
        ];
        let words: Vec<Word> = ["ˈpe.tek", "ˈma.ne", "ˈto.mon"]
            .iter()
            .map(|w| w.parse().expect("word parses"))
            .collect();
        let refs: Vec<&Word> = words.iter().collect();
        let got: Vec<String> = vowel_changes(&rules, &refs, WORD_EDGES)
            .iter()
            .map(|(i, a, b)| {
                use crate::phonology::segment::Segment;
                format!("{i}:{}>{}", Segment::Vowel(*a), Segment::Vowel(*b))
            })
            .collect();
        // Lowering moves e and o down a step; nasalization changes no
        // quality; raising undoes the lowering, which is credited to the
        // original phonemes, so it adds nothing.
        assert_eq!(got, ["0:e>ɛ", "0:o>ɔ"]);
    }

    fn catalogue_rule(name: &str, word: &str) -> String {
        let cat = Catalogue::load_default().expect("data loads");
        let rule = cat.allophony.rules.iter().find(|r| r.name == name);
        let segs = parse_segments(word).expect("parses");
        render_segments(
            &rule
                .expect("the rule exists")
                .rule
                .apply_in(&segs, WORD_EDGES),
        )
    }

    #[test]
    fn velars_palatalize_before_front_vowels() {
        let name = "palatalization of velars before front vowels";
        assert_eq!(catalogue_rule(name, "kika"), "kʲika");
    }

    #[test]
    fn high_vowels_lax_in_closed_final_syllables() {
        let name = "laxing of high vowels in closed final syllables";
        assert_eq!(catalogue_rule(name, "tik"), "tɪk");
        assert_eq!(catalogue_rule(name, "kuti"), "kuti");
    }

    fn law(name: &str, word: &str) -> String {
        let cat = Catalogue::load_default().expect("data loads");
        let laws = &cat.sound_changes.laws;
        let law = laws.iter().find(|l| l.name == name);
        let units = units_of_segments(&parse_segments(word).expect("parses"), 0);
        let rules = &law.expect("the law exists").rules;
        let out = crate::history::form::apply_law(rules, &units, WORD_EDGES, true);
        render_segments(&crate::history::form::segments(&out))
    }

    #[test]
    fn geminates_arise_resist_and_shorten() {
        assert_eq!(law("assimilation of stop clusters", "okto"), "otːo");
        assert_eq!(law("assimilation of stop clusters", "asta"), "asta");
        assert_eq!(law("gemination before j", "satja"), "satːja");
        assert_eq!(law("loss of j after consonants", "satːja"), "satːa");
        assert_eq!(law("intervocalic voicing of stops", "atatːa"), "adatːa");
        assert_eq!(law("degemination", "atatːa"), "atata");
    }

    #[test]
    fn vowels_break_and_merge() {
        let breaking = "breaking of long high vowels";
        assert_eq!(law(breaking, "tiːna"), "tajna");
        assert_eq!(law(breaking, "tuːna"), "tawna");
        // Only a close vowel: what is made of [ɪː] would be no diphthong.
        assert_eq!(law(breaking, "tɪːna"), "tɪːna");
        let merger = "merger of back unrounded vowels with others";
        assert_eq!(law(merger, "tɯnɯː"), "tiniː");
        assert_eq!(law(merger, "tɤnʌ"), "tena");
        assert_eq!(law(merger, "tunoɔa"), "tunoɔa");
    }

    /// No rule of the catalogues is idle by construction, as one that sets
    /// a feature its targets already have would be.
    #[test]
    fn every_catalogue_rule_can_change_something() {
        let cat = Catalogue::load_default().expect("data loads");
        let consonants = [
            "p", "b", "t", "d", "k", "ɡ", "kʷ", "q", "ʔ", "s", "z", "ʃ", "x", "ɣ", "ɸ", "β", "h",
            "t͡s", "tʰ", "bʱ", "tʼ", "ʈ", "tʲ", "tː", "ɲ", "m", "n", "r", "l", "j", "w", "f", "θ",
            "ŋ", "ʎ", "ʒ",
        ];
        let vowels = [
            "i", "e", "ɛ", "a", "ɔ", "o", "u", "y", "ə", "aː", "eː", "oː", "iː", "uː", "ã", "ɯ",
            "ɤ", "ʌ",
        ];
        // V, CV, VC, VCV, VCCV and VCVCV words and more, stressed or not.
        let mut words = Vec::new();
        for c in consonants {
            for v in vowels {
                words.push(format!("t{v}{c}ta"));
                words.push(format!("m{v}{c}ta"));
                for w in vowels {
                    words.push(format!("{v}{c}{w}"));
                    words.push(format!("{v}{w}"));
                    words.push(format!("t{v}t{w}{c}"));
                    words.push(format!("{c}{v}t{w}"));
                    words.push(format!("a{c}{v}ta"));
                    words.push(format!("t{c}{v}ta"));
                }
            }
            for d in consonants {
                words.push(format!("a{c}{d}a"));
                words.push(format!("{c}{d}a"));
                words.push(format!("a{c}{d}"));
                words.push(format!("a{c}t{d}a"));
                words.push(format!("ta{c}{d}a"));
            }
        }
        let words: Vec<Vec<Unit>> = words
            .iter()
            .map(|w| units_of_segments(&parse_segments(w).expect("parses"), 0))
            .flat_map(|units| {
                let mut stressed = units.clone();
                if let Some(u) = stressed.iter_mut().find(|u| u.seg.is_vowel()) {
                    u.stressed = true;
                }
                [units, stressed]
            })
            .collect();
        let toned: Vec<Vec<Unit>> = words
            .iter()
            .flat_map(|units| {
                let with = |t| units.iter().map(|u| u.with_tone(Some(t))).collect();
                Tone::ALL.map(with)
            })
            .collect();
        for r in &cat.allophony.rules {
            let changed = |w: &Vec<Unit>| r.rule.apply_in(w, WORD_EDGES) != *w;
            let (name, rule) = (&r.name, &r.rule);
            assert!(words.iter().any(changed), "{name}: {rule} changes nothing");
        }
        // The rules of a law apply in order, and a later one may need the
        // mark an earlier one makes.
        for law in &cat.sound_changes.laws {
            let start = if law.tonal == Some(true) {
                &toned
            } else {
                &words
            };
            let mut now = start.clone();
            for rule in &law.rules {
                let next: Vec<_> = now.iter().map(|w| rule.apply_in(w, WORD_EDGES)).collect();
                assert!(next != now, "{}: {rule} changes nothing", law.name);
                now = next;
            }
        }
    }

    #[test]
    fn catalogue_parses_and_rules_round_trip() {
        let cat = Catalogue::load_default().expect("data loads");
        assert!(!cat.allophony.rules.is_empty());
        for r in &cat.allophony.rules {
            let text = r.rule.to_string();
            assert_eq!(text.parse::<super::Rule>().unwrap(), r.rule, "{}", r.name);
        }
    }
}
