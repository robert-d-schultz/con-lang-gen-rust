//! Tone and stress.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{PhonologyData, RhythmData, RhythmOrigin, StressRule, ToneSystem, pick};
use super::tone::NamedToneRule;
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
    /// Which syllables bear secondary stress, if any do. It follows from the
    /// main stress and the length of the word, so phonemic forms leave it
    /// out and surface forms have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<Rhythm>,
    /// What the tones of a word do to each other, in the order the rules
    /// apply. Phonemic forms have the tones as they are before them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tone_rules: Vec<NamedToneRule>,
}

/// Secondary stress on every second syllable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Rhythm {
    pub from: RhythmOrigin,
    /// The last syllable never bears it.
    pub spares_final: bool,
}

impl Rhythm {
    /// Draws a rhythm.
    pub fn draw(data: &RhythmData, rng: &mut Stream) -> Self {
        Self {
            from: pick(rng, &data.from).unwrap_or(RhythmOrigin::Main),
            spares_final: rng.chance(data.spares_final),
        }
    }

    /// The syllables with secondary stress in a word of `n` syllables with
    /// main stress on `main`. None is next to the main stress.
    #[must_use]
    pub fn syllables(self, n: usize, main: usize) -> Vec<usize> {
        let last = n - usize::from(self.spares_final && n > 1);
        (0..last)
            .filter(|&i| i.abs_diff(main) > 1)
            .filter(|&i| match self.from {
                RhythmOrigin::Main => i.abs_diff(main) % 2 == 0,
                RhythmOrigin::Start => i % 2 == 0,
                RhythmOrigin::End => (last - 1 - i).is_multiple_of(2),
            })
            .collect()
    }

    /// Whether enough words show it. A word is its number of syllables and
    /// its stressed one.
    #[must_use]
    pub fn shows(self, data: &RhythmData, words: &[(usize, usize)]) -> bool {
        let long = words
            .iter()
            .filter(|(n, main)| !self.syllables(*n, *main).is_empty());
        long.count() >= data.min_words
    }
}

/// The number of syllables and the stressed one of each word with stress.
#[must_use]
pub fn stress_places<'a>(words: impl IntoIterator<Item = &'a Word>) -> Vec<(usize, usize)> {
    let words = words.into_iter();
    words.filter_map(|w| Some((w.len(), w.stress?))).collect()
}

/// Draws the proto-language's secondary stress, once its words show whether
/// it can be heard.
pub fn secondary(
    data: &PhonologyData,
    words: &[(usize, usize)],
    rng: &mut Stream,
) -> Option<Rhythm> {
    let d = &data.prosody.rhythm;
    let has = rng.chance(d.p);
    let rhythm = Rhythm::draw(d, rng);
    (has && rhythm.shows(d, words)).then_some(rhythm)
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
        secondary: None,
        tone_rules: Vec::new(),
    }
}

impl Prosody {
    /// The tone given to syllables with no lexical tone of their own, such as
    /// epenthetic ones: low in a two-tone system, mid otherwise (the usual
    /// default tones; Yip 2002 ch. 4), or the nearest to it that there is.
    #[must_use]
    pub fn default_tone(&self) -> Option<Tone> {
        let order = match self.tone_system {
            ToneSystem::None => return None,
            ToneSystem::TwoLevel => [Tone::Low, Tone::Mid, Tone::High],
            ToneSystem::ThreeLevel | ToneSystem::Contour => [Tone::Mid, Tone::Low, Tone::High],
        };
        let level = order.into_iter().find(|t| self.tones.contains(t));
        level.or_else(|| self.tones.first().copied())
    }

    /// The same prosody with only these tones.
    #[must_use]
    pub fn with_tones(&self, tones: &BTreeSet<Tone>) -> Self {
        let contour = |t: &Tone| matches!(t, Tone::Rising | Tone::Falling);
        Self {
            tone_system: match tones.len() {
                0 => ToneSystem::None,
                _ if tones.iter().any(contour) => ToneSystem::Contour,
                1 | 2 => ToneSystem::TwoLevel,
                _ => ToneSystem::ThreeLevel,
            },
            tones: tones.iter().copied().collect(),
            ..self.clone()
        }
    }

    /// The stressed syllable of `word` under the language's stress rule.
    /// `lexical` is the stem's own stress, used when stress is lexical.
    #[must_use]
    pub fn stress_position(&self, word: &Word, lexical: Option<usize>) -> Option<usize> {
        place_of_stress(self.stress?, word.len(), |s| word.is_heavy(s), lexical)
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

/// The syllable that a rule stresses in a word of `n`, where `heavy` says
/// whether one of them is, and `lexical` is the word's own choice.
pub fn place_of_stress(
    rule: StressRule,
    n: usize,
    heavy: impl Fn(usize) -> bool,
    lexical: Option<usize>,
) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(match rule {
        StressRule::Initial => 0,
        StressRule::Second => 1.min(last),
        StressRule::Penultimate => last.saturating_sub(1),
        StressRule::Final => last,
        StressRule::Antepenultimate => last.saturating_sub(2),
        StressRule::WeightSensitive => {
            if n >= 3 && !heavy(n - 2) {
                n - 3
            } else {
                last.saturating_sub(1)
            }
        }
        StressRule::Lexical => lexical.unwrap_or(0).min(last),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prosody(rule: StressRule) -> Prosody {
        Prosody {
            tone_system: ToneSystem::None,
            tones: vec![],
            stress: Some(rule),
            secondary: None,
            tone_rules: Vec::new(),
        }
    }

    #[test]
    fn secondary_stress_alternates_and_keeps_clear_of_the_main_stress() {
        let at = |from, spares_final, n, main| Rhythm { from, spares_final }.syllables(n, main);
        assert_eq!(at(RhythmOrigin::Main, false, 5, 0), [2, 4]);
        assert_eq!(at(RhythmOrigin::Main, true, 5, 0), [2]);
        assert_eq!(at(RhythmOrigin::Main, false, 5, 2), [0, 4]);
        assert_eq!(at(RhythmOrigin::Start, false, 5, 3), [0]);
        assert_eq!(at(RhythmOrigin::End, false, 5, 0), [2, 4]);
        assert_eq!(at(RhythmOrigin::End, true, 5, 0), [3]);
        assert!(at(RhythmOrigin::Main, false, 2, 0).is_empty());
        for from in [RhythmOrigin::Main, RhythmOrigin::Start, RhythmOrigin::End] {
            for n in 1..9 {
                for main in 0..n {
                    let s = at(from, false, n, main);
                    assert!(s.iter().all(|i| i.abs_diff(main) > 1));
                    assert!(s.windows(2).all(|p| p[1] - p[0] > 1));
                }
            }
        }
    }

    #[test]
    fn the_tones_make_the_system_and_the_default() {
        use Tone::{Falling, High, Low, Mid};
        let of = |tones: &[Tone]| {
            let p = prosody(StressRule::Initial).with_tones(&tones.iter().copied().collect());
            (p.tone_system, p.default_tone())
        };
        assert_eq!(of(&[]), (ToneSystem::None, None));
        assert_eq!(of(&[Low, High]), (ToneSystem::TwoLevel, Some(Low)));
        assert_eq!(of(&[Low, Mid, High]), (ToneSystem::ThreeLevel, Some(Mid)));
        assert_eq!(of(&[Falling, High]), (ToneSystem::Contour, Some(High)));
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
