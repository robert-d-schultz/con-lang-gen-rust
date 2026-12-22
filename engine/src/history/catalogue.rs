//! The sound-law catalogue, `data/sound_changes.toml`.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::phonology::rule::{Output, Pattern, Rule};
use crate::phonology::segment::Segment;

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
    VowelChange,
    Merger,
    ChainShift,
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
            Self::VowelChange => "vowel change",
            Self::Merger => "merger",
            Self::ChainShift => "chain shift",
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
    /// Languages showing the change, for the data file's readers.
    #[serde(default)]
    pub example: String,
}

impl CatalogueLaw {
    /// Whether the law can apply to a language with these phonemes and,
    /// if its rules mention stress, with stress.
    #[must_use]
    pub fn eligible(&self, phonemes: &BTreeSet<Segment>, has_stress: bool) -> bool {
        let present = |p: &Pattern| phonemes.iter().any(|s| p.matches(*s));
        self.requires.iter().all(present)
            && !self.forbids.iter().any(present)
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
    pub laws: Vec<CatalogueLaw>,
}

impl SoundChangeData {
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
            if !names.insert(law.name.as_str()) {
                return Err(format!("law {:?} is listed twice", law.name));
            }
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

    /// What the catalogue's apocope does to a word.
    fn apocope(word: &str) -> String {
        use crate::history::form::{apply_law, segments, units_of};
        use crate::phonology::ipa::render_segments;
        use crate::phonology::rule::WORD_EDGES;
        let cat = Catalogue::load_default().expect("data loads");
        let laws = &cat.sound_changes.laws;
        let law = laws.iter().find(|l| l.name == "apocope").expect("exists");
        let units = units_of(&word.parse().expect("word parses"), 0);
        render_segments(&segments(&apply_law(&law.rules, &units, WORD_EDGES, true)))
    }

    #[test]
    fn apocope_keeps_the_vowel_after_clusters_that_cannot_end_a_word() {
        assert_eq!(apocope("ˈka.ta"), "kat");
        assert_eq!(apocope("ˈpon.te"), "pont");
        assert_eq!(apocope("ˈos.te"), "ost");
        for kept in ["ˈpa.tre", "ˈte.tja", "ˈaŋ.la", "ˈtot.ma"] {
            let whole = kept.replace(['ˈ', '.'], "");
            assert_eq!(apocope(kept), whole);
        }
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
        assert!(apocope.eligible(&phonemes, true));
        assert!(!apocope.eligible(&phonemes, false));
    }
}
