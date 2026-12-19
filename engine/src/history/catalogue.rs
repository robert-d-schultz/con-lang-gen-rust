//! The sound-law catalogue, `data/sound_changes.toml`.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::phonology::rule::{Pattern, Rule};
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
    /// An allophonic rule of the parent that became a sound law.
    Phonologization,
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
            Self::Phonologization => "phonologization",
        }
    }
}

/// When a branch's changes happen.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub proto_age_min: u32,
    pub proto_age_max: u32,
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
    pub phonologization_weight: u32,
    pub max_interaction_examples: usize,
    pub timing: Timing,
    pub laws: Vec<CatalogueLaw>,
}

impl SoundChangeData {
    /// Checks what the types cannot: every law has rules and a weight, and
    /// names are unique (a law is never drawn twice on one branch, by name).
    pub fn validate(&self) -> Result<(), String> {
        let t = &self.timing;
        if t.epoch_years == 0
            || t.proto_age_min > t.proto_age_max
            || t.laws_per_epoch_min > t.laws_per_epoch_max
        {
            return Err("bad [timing]".to_owned());
        }
        let mut names = BTreeSet::new();
        for law in &self.laws {
            if law.rules.is_empty() || law.weight == 0 {
                return Err(format!("law {:?} needs rules and a weight", law.name));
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
