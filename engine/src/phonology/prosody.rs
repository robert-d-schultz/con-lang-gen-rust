//! Tone and stress.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{PhonologyData, StressRule, ToneSystem, pick};
use super::word::{Tone, Word};
use crate::rng::Stream;

/// A language's suprasegmental system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Prosody {
    pub tone_system: ToneSystem,
    /// The contrastive tones, empty if the language is not tonal.
    pub tones: Vec<Tone>,
    /// Where stress falls, if the language has stress.
    pub stress: Option<StressRule>,
}

/// Generates a prosodic system.
pub fn generate(data: &PhonologyData, rng: &mut Stream) -> Prosody {
    let d = &data.prosody;
    let tone_system = pick(rng, &d.tone).unwrap_or(ToneSystem::None);
    let tones = match tone_system {
        ToneSystem::None => vec![],
        ToneSystem::TwoLevel => vec![Tone::High, Tone::Low],
        ToneSystem::ThreeLevel => vec![Tone::High, Tone::Mid, Tone::Low],
        ToneSystem::Contour => Tone::ALL.to_vec(),
    };
    let stressless = tone_system != ToneSystem::None && rng.chance(d.stressless_if_tonal);
    let stress = if stressless {
        None
    } else {
        pick(rng, &d.stress)
    };
    Prosody {
        tone_system,
        tones,
        stress,
    }
}

impl Prosody {
    /// The tone given to syllables with no lexical tone of their own, such as
    /// epenthetic ones: low in a two-tone system, mid otherwise (the usual
    /// default tones; Yip 2002 ch. 4).
    #[must_use]
    pub fn default_tone(&self) -> Option<Tone> {
        match self.tone_system {
            ToneSystem::None => None,
            ToneSystem::TwoLevel => Some(Tone::Low),
            ToneSystem::ThreeLevel | ToneSystem::Contour => Some(Tone::Mid),
        }
    }

    /// The stressed syllable of `word` under the language's stress rule.
    /// `lexical` is the stem's own stress, used when stress is lexical.
    #[must_use]
    pub fn stress_position(&self, word: &Word, lexical: Option<usize>) -> Option<usize> {
        let n = word.len();
        if n == 0 {
            return None;
        }
        let last = n - 1;
        Some(match self.stress? {
            StressRule::Initial => 0,
            StressRule::Second => 1.min(last),
            StressRule::Penultimate => last.saturating_sub(1),
            StressRule::Final => last,
            StressRule::Antepenultimate => last.saturating_sub(2),
            StressRule::WeightSensitive => {
                if n >= 3 && !word.is_heavy(n - 2) {
                    n - 3
                } else {
                    last.saturating_sub(1)
                }
            }
            StressRule::Lexical => lexical.unwrap_or(0).min(last),
        })
    }

    /// Sets `word.stress` by rule, and gives toneless syllables the default
    /// tone in a tonal language.
    pub fn apply(&self, word: &mut Word, lexical: Option<usize>) {
        word.stress = self.stress_position(word, lexical);
        if let Some(t) = self.default_tone() {
            for s in &mut word.syllables {
                s.tone.get_or_insert(t);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prosody(rule: StressRule) -> Prosody {
        Prosody {
            tone_system: ToneSystem::None,
            tones: vec![],
            stress: Some(rule),
        }
    }

    #[test]
    fn stress_rules_pick_the_expected_syllable() {
        let w = |s: &str| s.parse::<Word>().unwrap();
        let p = prosody(StressRule::Penultimate);
        assert_eq!(p.stress_position(&w("a.mi.ka"), None), Some(1));
        assert_eq!(p.stress_position(&w("ka"), None), Some(0));
        // Latin: a heavy penult is stressed (a.ˈmin.ta), a light one is not
        // (ˈa.mi.ka).
        let l = prosody(StressRule::WeightSensitive);
        assert_eq!(l.stress_position(&w("a.min.ta"), None), Some(1));
        assert_eq!(l.stress_position(&w("a.mi.ka"), None), Some(0));
        assert_eq!(l.stress_position(&w("a.miː.ka"), None), Some(1));
        // The first half of a geminate closes the syllable before it.
        assert_eq!(l.stress_position(&w("a.mi.kːa"), None), Some(1));
        let x = prosody(StressRule::Lexical);
        assert_eq!(x.stress_position(&w("a.mi.ka"), Some(2)), Some(2));
        assert_eq!(x.stress_position(&w("a.mi"), Some(5)), Some(1));
    }
}
