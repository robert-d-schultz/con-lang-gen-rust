//! The catalogues of change: sound laws (`data/sound_changes.toml`), the
//! replacement of words (`data/lexical_change.toml`) and grammatical change
//! (`data/grammar_change.toml`).

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::grammar::terms::Category;
use crate::grammar::{Lever, Niche};
use crate::lexicon::catalogue::Gram;
use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::phonology::catalogue::HarmonyFeature;
use crate::phonology::rule::{Output, Pattern, Rule};
use crate::phonology::segment::{Consonant, Phonation, Segment, Vowel};
use crate::rng::Probability;

/// What sort of change a law is, for the history chapter's prose.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Lenition,
    Fortition,
    Assimilation,
    Palatalization,
    Loss,
    Insertion,
    Metathesis,
    VowelChange,
    Merger,
    ChainShift,
    /// Tones left behind by lost consonants or a lost contrast between them.
    Tonogenesis,
    /// A change of the tones there are.
    ToneChange,
}

impl ChangeKind {
    /// English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Lenition => "lenition",
            Self::Fortition => "fortition",
            Self::Assimilation => "assimilation",
            Self::Palatalization => "palatalization",
            Self::Loss => "loss",
            Self::Insertion => "insertion",
            Self::Metathesis => "metathesis",
            Self::VowelChange => "vowel change",
            Self::Merger => "merger",
            Self::ChainShift => "chain shift",
            Self::Tonogenesis => "tonogenesis",
            Self::ToneChange => "tone change",
        }
    }
}

/// When a branch's changes happen.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub epoch_years: u32,
    pub laws_per_epoch_min: u32,
    pub laws_per_epoch_max: u32,
}

/// How often words are struck, and how.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SporadicData {
    /// The chance that a word that could be struck is.
    pub per_millennium: Probability,
    /// The most words one branch may strike, per thousand of its lexicon.
    pub most_per_mille: usize,
    pub dissimilations: Vec<Dissimilation>,
    /// The chance per thousand years that a word with a hard cluster gets a
    /// vowel into it, if at most so many words per thousand have one.
    pub eased_per_millennium: Probability,
    pub eased_most_per_mille: usize,
}

/// A sound that keeps away from its like, and what it becomes.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dissimilation {
    pub from: Segment,
    pub to: Segment,
}

/// How stress moves by a change of rule.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StressShiftData {
    pub per_millennium: Probability,
    /// The chance per thousand years that a tone language gives up stress.
    pub lost_with_tone: Probability,
    pub min_moved_words: usize,
    /// The least share of words, in percent, that must already follow a rule
    /// for the others to be brought in line with it.
    pub levelled_from: u32,
    pub levelled_per_millennium: Probability,
}

/// What there can be too much of in a language's sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Load {
    /// The number of vowels.
    Vowels,
    /// The number of consonants.
    Consonants,
    /// The percentage of words with a cluster that is hard to say.
    Clusters,
    /// The number of front rounded vowels.
    FrontRoundedVowels,
    /// The number of back unrounded vowels that are not low.
    BackUnroundedVowels,
    /// The number of dental fricatives.
    DentalFricatives,
    /// One for \[ɸ\], and one more if \[f\] is there to be told from it.
    BilabialFricative,
    /// The number of voiceless labiodental fricatives.
    LabiodentalFricative,
    /// One if any syllable ends in a consonant or begins with two.
    ClosedSyllables,
}

/// How a language is kept from more and more of a [`Load`]: laws that add to
/// it are let through less often, and laws that ease it are likelier.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pressure {
    pub load: Load,
    /// How much of it costs nothing.
    pub comfortable: u32,
    /// The chance, in percent, of a law that brings the load just above
    /// that, how much each further unit takes from it, and where that ends.
    pub tolerated: u32,
    pub resisted: u32,
    pub least: u32,
    /// How much each unit above adds to the weight of the laws that ease the
    /// load, in percent.
    pub eased: u32,
}

impl Pressure {
    /// How likely a law is let through that takes the load from `before` to
    /// `after`, if anything speaks against it.
    #[must_use]
    pub fn tolerance(&self, before: u32, after: u32) -> Option<Probability> {
        if after <= before || after <= self.comfortable {
            return None;
        }
        let further = after - self.comfortable - 1;
        let percent = self.tolerated.saturating_sub(further * self.resisted);
        Some(Probability::percent(percent.max(self.least)))
    }

    /// The weight of a law that eases the load, in percent of its own.
    #[must_use]
    pub const fn relief(&self, load: u32) -> u32 {
        100 + load.saturating_sub(self.comfortable) * self.eased
    }
}

/// One law a language may undergo.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogueLaw {
    pub name: String,
    pub kind: ChangeKind,
    /// Applied in order.
    pub rules: Vec<Rule>,
    pub weight: u32,
    #[serde(default)]
    pub requires: Vec<Pattern>,
    #[serde(default)]
    pub forbids: Vec<Pattern>,
    /// Whether the language must have tone, or must not have it.
    #[serde(default)]
    pub tonal: Option<bool>,
    /// Whether the law may take from a language the last sound of a class in
    /// [`SoundChangeData::keep`].
    #[serde(default)]
    pub drastic: bool,
    /// The vowel harmony that the law sets up. Such a law is not drawn with
    /// the others: see [`SoundChangeData::harmony_arises`].
    #[serde(default)]
    pub harmony: Option<HarmonyFeature>,
    /// What the law makes less of.
    #[serde(default)]
    pub eases: Vec<Load>,
    /// Languages showing the change, for the data file's readers.
    #[serde(default)]
    pub example: String,
}

impl CatalogueLaw {
    /// Whether the law can apply to a language with these phonemes and,
    /// if its rules mention stress, with stress.
    #[must_use]
    pub fn eligible(&self, phonemes: &BTreeSet<Segment>, has_stress: bool, tonal: bool) -> bool {
        let present = |p: &Pattern| phonemes.iter().any(|s| p.matches(*s));
        self.requires.iter().all(present)
            && !self.forbids.iter().any(present)
            && self.tonal.is_none_or(|t| t == tonal)
            && (has_stress || !self.rules.iter().any(Rule::mentions_stress))
    }
}

/// The contents of `data/sound_changes.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundChangeData {
    pub min_affected_words: usize,
    pub max_interaction_examples: usize,
    pub timing: Timing,
    pub stress_shift: StressShiftData,
    /// Classes of sounds that next to no language is without. A law that
    /// would leave none of one that the language has is not drawn, unless it
    /// is drastic.
    #[serde(default)]
    pub keep: Vec<Pattern>,
    /// Sounds that seldom come without another.
    #[serde(default)]
    pub partners: Vec<Partner>,
    /// What keeps the sounds and syllables from growing without end.
    pub pressures: Vec<Pressure>,
    /// How likely a law is let through that would end vowel harmony.
    pub harmony_broken: Probability,
    /// The chance per thousand years that a language whose vowels allow
    /// vowel harmony, and which has none, comes to have it by one of the laws
    /// that set it up.
    pub harmony_arises: Probability,
    pub sporadic: SporadicData,
    pub laws: Vec<CatalogueLaw>,
}

/// How the sound that another seldom lacks differs from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plainer {
    /// Voiceless, where the other is voiced.
    Voiceless,
    /// Short, where the other is long.
    Short,
}

/// Sounds that seldom come without a plainer one.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Partner {
    pub sound: Pattern,
    pub plainer: Plainer,
    /// How likely a law is to be let through that leaves a sound without its
    /// partner.
    pub tolerated: Probability,
}

impl Partner {
    /// The plainer partner of a sound, if the sound is of this kind and
    /// there is such a one.
    fn of(&self, sound: Segment) -> Option<Segment> {
        if !self.sound.matches(sound) {
            return None;
        }
        let plainer = match (self.plainer, sound) {
            (Plainer::Voiceless, Segment::Consonant(c)) => Segment::Consonant(Consonant {
                phonation: Phonation::Voiceless,
                ..c
            }),
            (Plainer::Short, Segment::Vowel(v)) => Segment::Vowel(Vowel { long: false, ..v }),
            (Plainer::Short, Segment::Consonant(c)) => {
                Segment::Consonant(Consonant { long: false, ..c })
            }
            (Plainer::Voiceless, Segment::Vowel(_)) => return None,
        };
        (plainer != sound && plainer.is_valid()).then_some(plainer)
    }

    /// Whether a language with the sounds `before` that comes to have those
    /// `after` has a sound without its partner that it did not have so.
    fn newly_missing(&self, before: &BTreeSet<Segment>, after: &BTreeSet<Segment>) -> bool {
        let alone = |s: &Segment, of: &BTreeSet<Segment>| {
            of.contains(s) && self.of(*s).is_some_and(|p| !of.contains(&p))
        };
        after.iter().any(|s| alone(s, after) && !alone(s, before))
    }
}

impl SoundChangeData {
    /// How likely a change of the sounds in use from `before` to `after` is
    /// to be let through, if it leaves a sound without its partner.
    #[must_use]
    pub fn tolerance(
        &self,
        before: &BTreeSet<Segment>,
        after: &BTreeSet<Segment>,
    ) -> Option<Probability> {
        let missing = self
            .partners
            .iter()
            .filter(|p| p.newly_missing(before, after));
        missing.map(|p| p.tolerated).min()
    }

    /// Whether a language with the sounds `before` could come to have only
    /// those `after`: it still has some of every class to keep.
    #[must_use]
    pub fn believable(&self, before: &BTreeSet<Segment>, after: &BTreeSet<Segment>) -> bool {
        let some = |p: &Pattern, of: &BTreeSet<Segment>| of.iter().any(|s| p.matches(*s));
        self.keep.iter().all(|p| some(p, after) || !some(p, before))
    }

    /// Checks what the types cannot: every law has rules and a weight,
    /// names are unique (a law is never drawn twice on one branch, by name),
    /// and only losses mention `σ`. Any other change may leave allophones,
    /// and the daughter, which need not divide clusters as its parent did,
    /// could then not derive them by the same rule.
    pub fn validate(&self) -> Result<(), String> {
        let t = &self.timing;
        if t.epoch_years == 0 || t.laws_per_epoch_min > t.laws_per_epoch_max {
            return Err("bad [timing]".to_owned());
        }
        let mut names = BTreeSet::new();
        for law in &self.laws {
            if law.rules.is_empty() || law.weight == 0 {
                return Err(format!("law {:?} needs rules and a weight", law.name));
            }
            let changes_by_syllable =
                |r: &Rule| r.mentions_syllables() && r.output != Output::Nothing;
            if law.rules.iter().any(changes_by_syllable) {
                return Err(format!("law {:?}: only a loss may mention σ", law.name));
            }
            if law.tonal.is_none() && law.rules.iter().any(Rule::mentions_tone) {
                return Err(format!("law {:?} must say `tonal`", law.name));
            }
            if !names.insert(law.name.as_str()) {
                return Err(format!("law {:?} is listed twice", law.name));
            }
        }
        Ok(())
    }
}

/// `data/lexical_change.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LexicalChangeData {
    /// The chance of replacement within a thousand years, by stability
    /// class 1 to 5.
    pub replacement_per_millennium: [Probability; 5],
    /// Weights of the kinds of successor.
    pub new_word: u32,
    pub extension: u32,
    pub coined: u32,
    /// The most meanings a word can come to have by extension.
    pub most_meanings: usize,
    /// Semantic fields whose words are never replaced.
    pub protected_fields: Vec<String>,
    /// Shifts of meaning that go one way.
    pub shifts: Vec<MeaningShift>,
    pub inclusive: InclusiveChange,
}

/// How a 'we' that takes in the one spoken to comes and goes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InclusiveChange {
    pub arises_per_millennium: Probability,
    pub lost_per_millennium: Probability,
}

/// The word for one concept comes to be used for another.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeaningShift {
    pub from: ConceptId,
    pub to: ConceptId,
}

impl LexicalChangeData {
    /// The concepts whose words shift to a meaning.
    pub fn shifts_to<'a>(&'a self, to: &'a ConceptId) -> impl Iterator<Item = &'a ConceptId> {
        let shifts = self.shifts.iter().filter(move |s| s.to == *to);
        shifts.map(|s| &s.from)
    }

    /// Checks that the shifts lead from one known concept to another.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        for s in &self.shifts {
            for c in [&s.from, &s.to] {
                if lexicon.concept(c).is_none() {
                    return Err(format!("a shift mentions the unknown concept {c}"));
                }
            }
            if s.from == s.to {
                return Err(format!("{} shifts to itself", s.from));
            }
        }
        Ok(())
    }
}

/// `data/grammar_change.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrammarChangeData {
    pub drift: Drift,
    pub erosion: Erosion,
    pub disuse: Vec<Disuse>,
    pub levelling: Levelling,
    pub harmony: HarmonyChange,
    pub grammaticalization: Grammaticalization,
    pub clines: Vec<Cline>,
    pub shifts: Vec<ValueShift>,
    pub negation: NegationChange,
    pub agreement: AgreementSource,
    pub gender: GenderChange,
    pub pronouns: PronounChange,
    pub classes: ClassChange,
    pub suppletion: SuppletionChange,
    pub neglect: Vec<Neglect>,
    pub linkers: LinkerChange,
    pub classifiers: ClassifierChange,
}

/// What pronouns come to show.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PronounChange {
    /// The chance that 'he' takes the gender affixes of adjectives.
    pub gender_per_millennium: Probability,
    /// The chance of a dual that nouns do not have, and the word it is of.
    pub dual_per_millennium: Probability,
    pub dual_source: ConceptId,
}

/// How the words that introduce clauses change.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkerChange {
    pub arise_per_millennium: Probability,
    pub renewed_per_millennium: Probability,
}

/// How classifiers come and go.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassifierChange {
    /// The first, in a language without gender.
    pub first_per_millennium: Probability,
    pub more_per_millennium: Probability,
    pub lost_per_millennium: Probability,
}

/// What becomes of affixes in two shapes when harmony has gone.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonyChange {
    pub level_per_millennium: Probability,
}

/// How levers shift.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drift {
    pub rival_per_millennium: Probability,
    pub harmony_percent: u32,
    pub clause_percent: u32,
    /// A setting that at least this share of languages of the same order
    /// have the opposite of is given up without delay.
    pub untenable: Probability,
    /// The years for which a setting that has won gets no rival.
    pub rest: u32,
    /// Weights of what a rival does in an epoch.
    pub advance: u32,
    pub fade: u32,
    pub settle: u32,
    /// The steps of a rival's share, in percent.
    pub shares: Vec<u8>,
    pub relic: Probability,
    pub relic_lost_per_millennium: Probability,
    pub case_loss_percent: u32,
    pub niches: Vec<LeverNiches>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeverNiches {
    pub levers: Vec<Lever>,
    pub arises: Vec<Niche>,
    pub survives: Vec<Niche>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Erosion {
    pub respond_per_millennium: Probability,
    /// Weights of the two responses.
    pub renew: u32,
    pub merge: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disuse {
    pub gram: Gram,
    pub per_millennium: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levelling {
    /// By frequency class, 1 to 5.
    pub per_millennium: [Probability; 5],
    /// The rate for words with a stem of another origin, in percent of this.
    pub suppletion_percent: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenderChange {
    pub merge_per_millennium: Probability,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassChange {
    pub empty_per_millennium: Probability,
    /// The chance that some words stay in a class the others leave.
    pub survivors: Probability,
    pub most_survivors: usize,
}

/// A word and those that may lend it a stem.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuppletivePair {
    pub word: ConceptId,
    pub from: Vec<ConceptId>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuppletionChange {
    pub arise_per_millennium: Probability,
    pub pairs: Vec<SuppletivePair>,
}

/// A category that may fall out of use by itself.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Neglect {
    pub category: Category,
    pub per_millennium: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grammaticalization {
    pub new_category_per_millennium: Probability,
    pub lost_category_per_millennium: Probability,
    pub new_value_per_millennium: Probability,
    pub bind_per_millennium: Probability,
    pub bind_isolating_per_millennium: Probability,
    pub question_particle_per_millennium: Probability,
    pub question_sources: Vec<ConceptId>,
}

/// A path from words to a grammatical value.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cline {
    pub category: Category,
    pub gram: Gram,
    pub sources: Vec<ConceptId>,
    pub weight: u32,
    /// Whether the word becomes an affix at once.
    #[serde(default)]
    pub affix: bool,
}

/// A path from one grammatical value to another, which its marker takes.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValueShift {
    pub from: (Category, Gram),
    pub to: (Category, Gram),
    /// What the unmarked value beside the new one must be called.
    #[serde(default)]
    pub unmarked: Option<Gram>,
    /// Values with which the new one does not go.
    #[serde(default)]
    pub without: Vec<Gram>,
    /// A value that the language must have.
    #[serde(default)]
    pub needs: Option<(Category, Gram)>,
    /// A value that goes when the new one comes.
    #[serde(default)]
    pub drops: Option<Gram>,
    /// Whether the marker drives out one that the new value has already.
    /// Otherwise it takes the place only of one that can't be heard.
    #[serde(default)]
    pub ousts: bool,
    /// The value that a marker driven out may go over to, and the chance.
    #[serde(default)]
    pub pushes: Option<(Gram, Probability)>,
    pub per_millennium: Probability,
}

/// How negation comes to be said twice, and then once again.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NegationChange {
    pub doubled_per_millennium: Probability,
    pub dropped_per_millennium: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgreementSource {
    pub unmarked: Gram,
    pub pronouns: Vec<Pronoun>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pronoun {
    pub gram: Gram,
    pub source: ConceptId,
}

impl GrammarChangeData {
    /// Checks what the types cannot: that every lever has niches to arise
    /// in, and that shares grow and stay within half.
    pub fn validate(&self) -> Result<(), String> {
        for lever in Lever::ALL {
            let n = self.drift.niches.iter().find(|n| n.levers.contains(&lever));
            if n.is_none_or(|n| n.arises.is_empty()) {
                return Err(format!("drift.niches: nowhere for {lever:?} to arise"));
            }
        }
        let s = &self.drift.shares;
        if s.is_empty() || s.windows(2).any(|w| w[0] >= w[1]) || s.iter().any(|&x| x > 50) {
            return Err("drift.shares must grow and stay within 50".to_owned());
        }
        if let Some(c) = self.clines.iter().find(|c| c.sources.is_empty()) {
            return Err(format!("the cline to {} has no sources", c.gram));
        }
        if let Some(s) = self.shifts.iter().find(|s| s.from == s.to) {
            return Err(format!("{} shifts to itself", s.from.1));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::data::Catalogue;

    #[test]
    fn catalogue_parses_and_rules_round_trip() {
        let cat = Catalogue::load_default().expect("data loads");
        let d = &cat.sound_changes;
        assert!(d.laws.len() > 30);
        for law in &d.laws {
            for r in &law.rules {
                let text = r.to_string();
                assert_eq!(
                    text.parse::<super::Rule>().expect("reparses"),
                    *r,
                    "{}",
                    law.name
                );
            }
        }
    }

    #[test]
    fn only_losses_may_mention_syllables() {
        let mut d = Catalogue::load_default().expect("data loads").sound_changes;
        assert_eq!(d.validate(), Ok(()));
        d.laws[0].rules = vec!["C > Ø / C _ σ C".parse().expect("parses")];
        assert_eq!(d.validate(), Ok(()));
        d.laws[0].rules = vec!["s > h / V _ σ".parse().expect("parses")];
        assert!(d.validate().is_err());
    }

    /// What a law of the catalogue does to a word.
    fn changed(law: &str, word: &str) -> String {
        use crate::history::form::{apply_law, segments, units_of};
        use crate::phonology::ipa::render_segments;
        use crate::phonology::rule::WORD_EDGES;
        let cat = Catalogue::load_default().expect("data loads");
        let laws = &cat.sound_changes.laws;
        let law = laws.iter().find(|l| l.name == law).expect("exists");
        let units = units_of(&word.parse().expect("word parses"), 0);
        render_segments(&segments(&apply_law(&law.rules, &units, WORD_EDGES, true)))
    }

    #[test]
    fn apocope_keeps_the_vowel_after_clusters_that_cannot_end_a_word() {
        let apocope = |word| changed("apocope", word);
        assert_eq!(apocope("ˈka.ta"), "kat");
        assert_eq!(apocope("ˈpon.te"), "pont");
        assert_eq!(apocope("ˈos.te"), "ost");
        for kept in ["ˈpa.tre", "ˈte.tja", "ˈaŋ.la", "ˈtot.ma"] {
            let whole = kept.replace(['ˈ', '.'], "");
            assert_eq!(apocope(kept), whole);
        }
    }

    #[test]
    fn liquids_move_only_to_consonants_they_can_follow() {
        let law = "metathesis of vowels and liquids";
        assert_eq!(changed(law, "ɡor.da"), "ɡroda");
        assert_eq!(changed(law, "mal.ka"), "mlaka");
        assert_eq!(changed(law, "or.ta"), "rota");
        for kept in ["rer.ma", "lal.ta", "jol.ka", "wir.ta"] {
            assert_eq!(changed(law, kept), kept.replace('.', ""));
        }
    }

    #[test]
    fn a_language_keeps_the_sounds_that_nearly_all_have() {
        let data = Catalogue::load_default().expect("data loads").sound_changes;
        let set = |s: &str| {
            let parsed = crate::phonology::ipa::parse_segments(s).expect("parses");
            parsed
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
        };
        let full = set("ptkmnaiu");
        assert!(data.believable(&full, &full));
        for poorer in ["pkʔmnaiu", "tkmnaiu", "ptkmnaiy", "ptkmneiu", "ptkmnayu"] {
            assert!(!data.believable(&full, &set(poorer)), "{poorer}");
        }
        // What was never there cannot be lost.
        assert!(data.believable(&set("tkmnaiu"), &set("tkmnaeiu")));
    }

    #[test]
    fn a_sound_seldom_comes_to_lack_its_partner() {
        let data = Catalogue::load_default().expect("data loads").sound_changes;
        let set = |s: &str| {
            let parsed = crate::phonology::ipa::parse_segments(s).expect("parses");
            parsed
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
        };
        let tolerance = |a: &str, b: &str| data.tolerance(&set(a), &set(b));
        assert!(tolerance("ɡxa", "ɣxa").is_none());
        assert!(tolerance("ɡa", "ɣa").is_some());
        assert!(tolerance("ɣxa", "ɣha").is_some());
        assert!(tolerance("aiaːiː", "aeaːiː").is_some());
        // It lacked it before.
        assert!(tolerance("ɣpa", "ɣfa").is_none());
    }

    #[test]
    fn pressure_grows_with_the_load() {
        use super::{Load, Pressure};
        let p = Pressure {
            load: Load::Vowels,
            comfortable: 8,
            tolerated: 60,
            resisted: 10,
            least: 15,
            eased: 25,
        };
        let percent = |before, after| p.tolerance(before, after).map(|t| t.ppm() / 10_000);
        assert_eq!(percent(5, 8), None);
        assert_eq!(percent(12, 10), None);
        assert_eq!(percent(8, 9), Some(60));
        assert_eq!(percent(8, 11), Some(40));
        assert_eq!(percent(20, 30), Some(15));
        assert_eq!((p.relief(8), p.relief(10)), (100, 150));
    }

    #[test]
    fn stress_laws_need_stress() {
        let cat = Catalogue::load_default().expect("data loads");
        let apocope = cat
            .sound_changes
            .laws
            .iter()
            .find(|l| l.name == "apocope")
            .expect("apocope is in the catalogue");
        let phonemes = std::collections::BTreeSet::new();
        assert!(apocope.eligible(&phonemes, true, false));
        assert!(!apocope.eligible(&phonemes, false, false));
    }
}
