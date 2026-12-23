//! Tone rules: what the tones of a word do to each other.
//!
//! A rule is written like a sound law, with the names of tones for sounds:
//! `low > falling / high _` turns a low tone into a falling one after a high
//! one. `#` is the edge of the word. All changes of a rule are made at once.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::word::{Tone, Word};
use crate::rng::{Probability, Stream};

/// What stands beside the tone a rule changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Neighbour {
    /// `#`: nothing, the edge of the word.
    Edge,
    Tone(Tone),
}

/// A rule `from > to / left _ right`. A side left out may be anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToneRule {
    pub from: Tone,
    pub to: Tone,
    pub left: Option<Neighbour>,
    pub right: Option<Neighbour>,
}

/// A tone rule string the engine cannot read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("tone rule {0:?} must look like `low > high / high _`")]
pub struct ToneRuleError(String);

impl ToneRule {
    /// The tones after the rule.
    #[must_use]
    pub fn apply(&self, tones: &[Option<Tone>]) -> Vec<Option<Tone>> {
        let fits = |want: Option<Neighbour>, i: Option<usize>| {
            let there = i.and_then(|i| tones.get(i));
            match want {
                None => true,
                Some(Neighbour::Edge) => there.is_none(),
                Some(Neighbour::Tone(t)) => there == Some(&Some(t)),
            }
        };
        tones
            .iter()
            .enumerate()
            .map(|(i, &t)| {
                let here = t == Some(self.from)
                    && fits(self.left, i.checked_sub(1))
                    && fits(self.right, Some(i + 1));
                if here { Some(self.to) } else { t }
            })
            .collect()
    }

    /// Whether a language with these tones could have the rule.
    #[must_use]
    pub fn eligible(&self, tones: &[Tone]) -> bool {
        let known = |n: Option<Neighbour>| match n {
            Some(Neighbour::Tone(t)) => tones.contains(&t),
            _ => true,
        };
        tones.contains(&self.from) && known(self.left) && known(self.right)
    }

    /// How many of the words, each given as its tones, the rule changes.
    #[must_use]
    pub fn words_changed(&self, words: &[Vec<Option<Tone>>]) -> usize {
        words.iter().filter(|w| self.apply(w) != **w).count()
    }
}

/// The tones of a word's syllables.
#[must_use]
pub fn tones_of(word: &Word) -> Vec<Option<Tone>> {
    word.syllables.iter().map(|s| s.tone).collect()
}

impl std::fmt::Display for ToneRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let show = |n: Neighbour| match n {
            Neighbour::Edge => "#",
            Neighbour::Tone(t) => t.label(),
        };
        write!(f, "{} > {} /", self.from.label(), self.to.label())?;
        if let Some(n) = self.left {
            write!(f, " {}", show(n))?;
        }
        f.write_str(" _")?;
        if let Some(n) = self.right {
            write!(f, " {}", show(n))?;
        }
        Ok(())
    }
}

impl std::str::FromStr for ToneRule {
    type Err = ToneRuleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let error = || ToneRuleError(s.to_owned());
        let tone = |name: &str| {
            let mut all = Tone::ALL.into_iter();
            all.find(|t| t.label() == name).ok_or_else(error)
        };
        let neighbour = |name: &str| match name {
            "" => Ok(None),
            "#" => Ok(Some(Neighbour::Edge)),
            _ => tone(name).map(|t| Some(Neighbour::Tone(t))),
        };
        let (change, env) = s.split_once('/').ok_or_else(error)?;
        let (from, to) = change.split_once('>').ok_or_else(error)?;
        let (left, right) = env.split_once('_').ok_or_else(error)?;
        Ok(Self {
            from: tone(from.trim())?,
            to: tone(to.trim())?,
            left: neighbour(left.trim())?,
            right: neighbour(right.trim())?,
        })
    }
}

impl Serialize for ToneRule {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ToneRule {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for ToneRule {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ToneRule".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "A tone rule, `low > high / high _`: tones by name, `#` for the edge of the word."
        })
    }
}

/// A language's tone rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NamedToneRule {
    pub name: String,
    pub rule: ToneRule,
}

/// One candidate in the catalogue.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogueToneRule {
    pub name: String,
    pub rule: ToneRule,
    pub weight: u32,
    /// Languages showing it, for the data file's readers.
    #[serde(default)]
    pub example: String,
}

/// How many tone rules a language has, and how they change.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToneRuleData {
    pub second: Probability,
    pub min_affected_words: usize,
    pub lost: Probability,
    pub frozen: Probability,
    pub arises: Probability,
}

/// The most tone rules a language has.
pub const MAX_RULES: usize = 2;

/// Draws a rule the language does not have, of those that its tones allow
/// and that change enough words.
pub fn draw(
    data: &ToneRuleData,
    catalogue: &[CatalogueToneRule],
    tones: &[Tone],
    words: &[Vec<Option<Tone>>],
    not: &[NamedToneRule],
    rng: &mut Stream,
) -> Option<NamedToneRule> {
    let pool: Vec<&CatalogueToneRule> = catalogue
        .iter()
        // Two rules for one tone could undo each other.
        .filter(|c| not.iter().all(|r| r.rule.from != c.rule.from))
        .filter(|c| c.rule.eligible(tones))
        .filter(|c| c.rule.words_changed(words) >= data.min_affected_words)
        .collect();
    rng.choose_weighted(&pool, |c| c.weight)
        .map(|c| NamedToneRule {
            name: c.name.clone(),
            rule: c.rule,
        })
}

/// The proto-language's tone rules, in the order they apply.
pub fn generate(
    data: &ToneRuleData,
    catalogue: &[CatalogueToneRule],
    tones: &[Tone],
    words: &[Vec<Option<Tone>>],
    rng: &mut Stream,
) -> Vec<NamedToneRule> {
    let mut out = Vec::new();
    if tones.is_empty() {
        return out;
    }
    let n = 1 + usize::from(rng.chance(data.second));
    while out.len() < n {
        match draw(data, catalogue, tones, words, &out, rng) {
            Some(r) => out.push(r),
            None => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;

    fn apply(rule: &str, word: &str) -> String {
        let rule: ToneRule = rule.parse().expect("rule parses");
        let mut word: Word = word.parse().expect("word parses");
        let tones = rule.apply(&tones_of(&word));
        for (s, t) in word.syllables.iter_mut().zip(tones) {
            s.tone = t;
        }
        word.to_string()
    }

    #[test]
    fn tones_change_beside_others_all_at_once() {
        assert_eq!(apply("low > high / high _", "a˥.ta˩.ta˩"), "a˥.ta˥.ta˩");
        assert_eq!(apply("high > low / high _", "a˥.ta˥.ta˥"), "a˥.ta˩.ta˩");
        assert_eq!(apply("low > rising / _ low", "a˩.ta˩.ta˥"), "a˩˥.ta˩.ta˥");
        assert_eq!(apply("high > falling / _ #", "a˥.ta˥"), "a˥.ta˥˩");
        // A syllable with no tone is no neighbour, and no edge either.
        assert_eq!(apply("high > falling / _ #", "a˥.ta"), "a˥.ta");
    }

    #[test]
    fn the_catalogue_round_trips_and_does_something() {
        let cat = Catalogue::load_default().expect("data loads");
        assert!(!cat.allophony.tone_rules.is_empty());
        for r in &cat.allophony.tone_rules {
            assert_eq!(r.rule.to_string().parse(), Ok(r.rule), "{}", r.name);
            assert_ne!(r.rule.from, r.rule.to, "{}", r.name);
        }
        for bad in ["", "low", "low > high", "low > x / _", "low > high / x _"] {
            assert!(bad.parse::<ToneRule>().is_err(), "{bad}");
        }
    }
}
