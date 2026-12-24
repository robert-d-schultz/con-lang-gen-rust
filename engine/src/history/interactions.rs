//! Feeding and bleeding between the laws of a branch: the evidence for
//! their relative chronology (Kiparsky 1968).
//!
//! For each pair of laws, earlier `i` and later `j`:
//! - `i` feeds `j` if, without `i`, `j` would not have applied to a word it
//!   did apply to; `i` bleeds `j` if, without `i`, `j` would have applied to
//!   a word it did not apply to.
//! - had `j` come straight before `i`, it would have fed `i`
//!   (counterfeeding) or bled `i` (counterbleeding).

use super::form::{Unit, law_applied};
use super::{Interaction, InteractionKind};
use crate::lexicon::LexemeId;
use crate::phonology::rule::{Frame, Rule};

/// Finds every interaction. `stages[k]` is the lexicon before law `k`
/// (so `stages[k + 1]` is after it), `ids` names its lexemes, and `word` is
/// the frame its words stand in.
#[must_use]
pub fn find(
    stages: &[Vec<Vec<Unit>>],
    laws: &[&[Rule]],
    ids: &[LexemeId],
    word: Frame<'_>,
    max_examples: usize,
) -> Vec<Interaction> {
    let apply = |rules: &[Rule], units: &[Unit]| law_applied(rules, units, word, true);
    let mut out = Vec::new();
    for i in 0..laws.len() {
        // The words that law i changed, as they would be without it just
        // before law j.
        let mut without: Vec<Option<Vec<Unit>>> = (0..ids.len())
            .map(|w| {
                let (before, after) = (stages[i].get(w)?, stages[i + 1].get(w)?);
                (before != after).then(|| before.clone())
            })
            .collect();
        for j in i + 1..laws.len() {
            let mut found: [Vec<LexemeId>; 4] = Default::default();
            for (w, id) in ids.iter().enumerate() {
                let (Some(before_i), Some(before_j), Some(after_j)) =
                    (stages[i].get(w), stages[j].get(w), stages[j + 1].get(w))
                else {
                    continue;
                };
                let changed = without[w].is_some();
                // The history without law i.
                if let Some(form) = &mut without[w] {
                    let next = apply(laws[j], form);
                    let would = next.is_some();
                    if let Some(next) = next {
                        *form = next;
                    }
                    let did = before_j != after_j;
                    if did && !would {
                        found[0].push(*id);
                    }
                    if !did && would {
                        found[1].push(*id);
                    }
                }
                // Law j moved before law i.
                if let Some(swapped) = apply(laws[j], before_i) {
                    let would = apply(laws[i], &swapped).is_some();
                    if !changed && would {
                        found[2].push(*id);
                    }
                    if changed && !would {
                        found[3].push(*id);
                    }
                }
            }
            let kinds = [
                InteractionKind::Feeds,
                InteractionKind::Bleeds,
                InteractionKind::Counterfeeds,
                InteractionKind::Counterbleeds,
            ];
            for (kind, mut lexemes) in kinds.into_iter().zip(found) {
                if !lexemes.is_empty() {
                    lexemes.truncate(max_examples);
                    out.push(Interaction {
                        earlier: i,
                        later: j,
                        kind,
                        lexemes,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::form::{apply_law, units_of};
    use crate::phonology::rule::WORD_EDGES;
    use crate::phonology::word::Word;

    fn run(laws: &[&str], words: &[&str]) -> Vec<(usize, usize, InteractionKind, usize)> {
        let laws: Vec<Vec<Rule>> = laws
            .iter()
            .map(|r| vec![r.parse().expect("rule parses")])
            .collect();
        let refs: Vec<&[Rule]> = laws.iter().map(Vec::as_slice).collect();
        let mut stage: Vec<Vec<Unit>> = words
            .iter()
            .map(|w| units_of(&w.parse::<Word>().expect("word parses"), 0))
            .collect();
        let mut stages = vec![stage.clone()];
        for law in &refs {
            stage = stage
                .iter()
                .map(|u| apply_law(law, u, WORD_EDGES, true))
                .collect();
            stages.push(stage.clone());
        }
        let ids: Vec<LexemeId> = (0..words.len())
            .map(|i| LexemeId(u32::try_from(i).expect("small")))
            .collect();
        find(&stages, &refs, &ids, WORD_EDGES, 5)
            .into_iter()
            .map(|x| (x.earlier, x.later, x.kind, x.lexemes.len()))
            .collect()
    }

    #[test]
    fn voicing_feeds_spirantization() {
        let got = run(
            &[
                "[-sonorant -continuant -voice] > [+voice] / V _ V",
                "[-sonorant -continuant +voice] > [+continuant] / V _ V",
            ],
            &["a.ta", "a.da", "ta"],
        );
        // /ata/ is voiced and then spirantized: without voicing it would
        // have kept its stop. /ada/ is spirantized either way.
        assert_eq!(got, [(0, 1, InteractionKind::Feeds, 1)]);
    }

    #[test]
    fn palatalization_before_apocope_is_counterbled() {
        // *ki > t͡ʃi, then final vowels are lost: apocope would have bled
        // palatalization had it come first.
        let got = run(
            &["k > t͡ʃ / _ [+front +syllabic]", "V > Ø / C _ #"],
            &["ta.ki", "ka.ta"],
        );
        assert!(got.contains(&(0, 1, InteractionKind::Counterbleeds, 1)));
    }

    #[test]
    fn apocope_feeds_final_devoicing() {
        // Apocope bares /d/ at the end of /ta.da/, feeding final devoicing.
        let got = run(&["V > Ø / C _ #", "d > t / _ #"], &["ta.da"]);
        assert_eq!(got, [(0, 1, InteractionKind::Feeds, 1)]);
        // Reversed, devoicing comes too early: counterfeeding.
        let got = run(&["d > t / _ #", "V > Ø / C _ #"], &["ta.da"]);
        assert_eq!(got, [(0, 1, InteractionKind::Counterfeeds, 1)]);
    }
}
