//! Sporadic changes: those that strike a single word here and there, where a
//! law would change every word alike (Campbell 2013, ch. 2). They are the
//! true exceptions to the laws.
//!
//! They come at the end of an epoch, after its laws and before what happens
//! to the grammar. A change never brings in a sound the language does not
//! have, nor puts one of its allophones in a new place, where it would be
//! taken for another sound. The words of the sample paradigms are left alone.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::form::{Unit, eased, has_hard_cluster};
use super::state::State;
use crate::lexicon::LexemeId;
use crate::phonology::segment::Segment;
use crate::phonology::word::Word;
use crate::rng::{Probability, Stream};

/// What happened to the word.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum SporadicKind {
    /// Of two like consonants with a vowel or more between them, one became
    /// another sound: the first or the second.
    Dissimilation {
        from: Segment,
        to: Segment,
        first: bool,
    },
    /// Two different liquids with a vowel or more between them changed
    /// places.
    Exchange,
    /// One of two like syllables in a row was dropped.
    Haplology,
    /// A vowel came into the clusters of a word, in a language with hardly
    /// any such clusters.
    Anaptyxis { vowel: Segment },
}

impl SporadicKind {
    /// English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dissimilation { .. } => "dissimilation",
            Self::Exchange => "exchange of liquids",
            Self::Haplology => "haplology",
            Self::Anaptyxis { .. } => "anaptyxis",
        }
    }
}

/// A sporadic change as it happened on a branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SporadicChange {
    pub lexeme: LexemeId,
    #[serde(flatten)]
    pub change: SporadicKind,
    /// The epoch it belongs to, counted from 1; it came after its laws.
    pub epoch: u32,
    /// The start of that epoch, in years before the present.
    pub date_bp: u32,
    /// The word's form just before.
    pub before: Word,
    /// Its form just after.
    pub after: Word,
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

/// The first two places, in order, that `fits` and that have a vowel between
/// them.
fn pair(units: &[Unit], fits: impl Fn(Segment, Segment) -> bool) -> Option<(usize, usize)> {
    (0..units.len()).find_map(|i| {
        let j = (i + 2..units.len()).find(|&j| fits(units[i].seg, units[j].seg))?;
        let apart = units[i + 1..j].iter().any(|u| u.seg.is_vowel());
        apart.then_some((i, j))
    })
}

fn is_liquid(s: Segment) -> bool {
    s.consonant().is_some_and(|c| c.is_liquid())
}

/// The first of two like open syllables of a consonant and a vowel.
fn doubled(units: &[Unit]) -> Option<usize> {
    let open = |w: &[Unit]| {
        !w[0].seg.is_vowel()
            && w[1].seg.is_vowel()
            && w[0].seg == w[2].seg
            && w[1].seg.vowel().map(|v| v.quality()) == w[3].seg.vowel().map(|v| v.quality())
    };
    units.windows(4).position(open)
}

/// The word after the change, or `None` if it cannot undergo it.
#[must_use]
pub fn strike(kind: SporadicKind, units: &[Unit]) -> Option<Vec<Unit>> {
    // Most words cannot undergo most changes: nothing is copied for those.
    match kind {
        SporadicKind::Dissimilation { from, to, first } => {
            let (i, j) = pair(units, |a, b| a == from && b == from)?;
            let mut out = units.to_vec();
            out[if first { i } else { j }].seg = to;
            Some(out)
        }
        SporadicKind::Exchange => {
            let (i, j) = pair(units, |a, b| a != b && is_liquid(a) && is_liquid(b))?;
            let [a, b] = [units[i].morph, units[j].morph];
            let mut out = units.to_vec();
            out[i] = Unit {
                morph: a,
                ..units[j]
            };
            out[j] = Unit {
                morph: b,
                ..units[i]
            };
            Some(out)
        }
        SporadicKind::Haplology => {
            let at = doubled(units)?;
            // The stressed one stays.
            let at = if units[at + 1].stressed { at + 2 } else { at };
            let mut out = units.to_vec();
            out.drain(at..at + 2);
            Some(out)
        }
        SporadicKind::Anaptyxis { vowel } => has_hard_cluster(units).then(|| eased(units, vowel)),
    }
}

/// Strikes one word of a language, if it can undergo the change.
pub(super) fn apply(state: &mut State<'_>, id: LexemeId, kind: SporadicKind) {
    if let Some(new) = state.lexeme(id).and_then(|u| strike(kind, u)) {
        state.respell(id, &new);
    }
}

/// When a word may be struck, and which may not be.
pub(super) struct Moment<'a> {
    pub epoch: u32,
    pub date_bp: u32,
    pub years: u32,
    pub alive: &'a [bool],
    /// The parent's phonemes. A sound that came up on the branch may be an
    /// allophone, bound to its surroundings.
    pub phonemes: &'a BTreeSet<Segment>,
    /// The words struck on this branch so far.
    pub struck: &'a BTreeSet<LexemeId>,
}

/// Draws the sporadic changes of an epoch, applying each.
pub(super) fn run_epoch(
    data: &SporadicData,
    now: &Moment<'_>,
    state: &mut State<'_>,
    rng: &mut Stream,
) -> Vec<SporadicChange> {
    let mut out = ease(data, now, state, rng);
    let most = state.lexemes.len() * data.most_per_mille / 1000;
    let p = data.per_millennium.scaled(u64::from(now.years), 1000);
    let mut sounds = state.phonemes_in_use(now.alive);
    sounds.retain(|s| now.phonemes.contains(s));
    let mut kinds = vec![SporadicKind::Exchange, SporadicKind::Haplology];
    for d in data
        .dissimilations
        .iter()
        .filter(|d| sounds.contains(&d.to))
    {
        kinds.extend([true, false].map(|first| SporadicKind::Dissimilation {
            from: d.from,
            to: d.to,
            first,
        }));
    }
    let inflected = state.shown_lexemes();
    let words: Vec<LexemeId> = state
        .ids
        .iter()
        .zip(now.alive)
        .filter(|(id, alive)| **alive && !inflected.contains(id) && !now.struck.contains(id))
        .filter(|(id, _)| out.iter().all(|c| c.lexeme != **id))
        .map(|(id, _)| *id)
        .collect();
    for lexeme in words {
        let possible: Vec<SporadicKind> = state.lexeme(lexeme).map_or_else(Vec::new, |units| {
            let can = |k: &&SporadicKind| {
                strike(**k, units).is_some_and(|new| {
                    let moved = || new.iter().zip(units).filter(|(a, b)| a.seg != b.seg);
                    let free = || moved().all(|(a, _)| sounds.contains(&a.seg));
                    let clean = has_hard_cluster(units) || !has_hard_cluster(&new);
                    new != *units && clean && (**k != SporadicKind::Exchange || free())
                })
            };
            kinds.iter().filter(can).copied().collect()
        });
        if possible.is_empty() || !rng.chance(p) || now.struck.len() + out.len() >= most {
            continue;
        }
        let (Some(&change), Some(before)) = (rng.choose(&possible), state.loose_word(lexeme))
        else {
            continue;
        };
        apply(state, lexeme, change);
        if let Some(after) = state.loose_word(lexeme) {
            out.push(SporadicChange {
                lexeme,
                change,
                epoch: now.epoch,
                date_bp: now.date_bp,
                before,
                after,
            });
        }
    }
    out
}

/// Breaks up the clusters of a language that has them in a few words only.
fn ease(
    data: &SporadicData,
    now: &Moment<'_>,
    state: &mut State<'_>,
    rng: &mut Stream,
) -> Vec<SporadicChange> {
    let words = state.ids.iter().zip(&state.lexemes).zip(now.alive);
    let hard: Vec<LexemeId> = words
        .filter(|((_, l), alive)| **alive && has_hard_cluster(l))
        .map(|((id, _), _)| *id)
        .collect();
    let few = hard.len() * 1000 <= state.lexemes.len() * data.eased_most_per_mille;
    let p = (data.eased_per_millennium).scaled(u64::from(now.years), 1000);
    let mut out = Vec::new();
    for lexeme in hard {
        if !few || now.struck.contains(&lexeme) || !rng.chance(p) {
            continue;
        }
        let vowel = (state.easing_vowel()).filter(|v| now.phonemes.contains(v));
        let (Some(vowel), Some(before)) = (vowel, state.loose_word(lexeme)) else {
            continue;
        };
        let vowel = (state.lexeme(lexeme)).map_or(vowel, |u| state.easing_vowel_in(u, vowel));
        let change = SporadicKind::Anaptyxis { vowel };
        apply(state, lexeme, change);
        if let Some(after) = state.loose_word(lexeme) {
            out.push(SporadicChange {
                lexeme,
                change,
                epoch: now.epoch,
                date_bp: now.date_bp,
                before,
                after,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::form::{segments, units_of};
    use crate::phonology::ipa::{parse_segment, render_segments};

    fn struck(kind: SporadicKind, word: &str) -> Option<String> {
        let units = units_of(&word.parse().expect("word parses"), 0);
        strike(kind, &units).map(|u| render_segments(&segments(&u)))
    }

    #[test]
    fn like_sounds_part_ways() {
        let kind = |first| SporadicKind::Dissimilation {
            from: parse_segment("r").expect("parses"),
            to: parse_segment("l").expect("parses"),
            first,
        };
        // Latin arbor > Spanish árbol, peregrīnus > pelegrīnus.
        assert_eq!(struck(kind(false), "ar.bor").as_deref(), Some("arbol"));
        assert_eq!(struck(kind(true), "pe.re.ɡri").as_deref(), Some("peleɡri"));
        assert_eq!(struck(kind(true), "ar.bo"), None);
        assert_eq!(struck(kind(true), "ar.ra").as_deref(), None);
    }

    #[test]
    fn a_vowel_comes_into_hard_clusters_only() {
        let vowel = parse_segment("i").expect("parses");
        let ease = |w| struck(SporadicKind::Anaptyxis { vowel }, w);
        assert_eq!(ease("kalb").as_deref(), Some("kalib"));
        assert_eq!(ease("tɡu.al").as_deref(), Some("tiɡual"));
        assert_eq!(ease("lyb.sri").as_deref(), None);
        assert_eq!(ease("lybs.ta").as_deref(), Some("lybsita"));
        assert_eq!(ease("a.kra"), None);
        assert_eq!(ease("al.ta"), None);
    }

    #[test]
    fn liquids_change_places_and_syllables_drop() {
        // Latin mīrāculum > Spanish milagro.
        let swap = |w| struck(SporadicKind::Exchange, w);
        assert_eq!(swap("mi.ra.klo").as_deref(), Some("milakro"));
        assert_eq!(swap("mi.ra.ro"), None);
        let drop = |w| struck(SporadicKind::Haplology, w);
        assert_eq!(drop("nu.ti.tis").as_deref(), Some("nutis"));
        assert_eq!(drop("nu.ti.tas"), None);
        let units = units_of(&"ˈta.ta.ka".parse().expect("parses"), 0);
        let kept = strike(SporadicKind::Haplology, &units).expect("doubled");
        assert!(kept[1].stressed && kept[0].source == Some(0));
    }
}
