//! The noun with which a language says that somebody acts on themselves, where
//! no form of the verb says it (docs/parts/grammar.md).

use serde::Deserialize;

use super::construction::Pattern;
use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::phonology::catalogue::Weighted;
use crate::rng::{Probability, Stream};

/// `[reflexive]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReflexiveData {
    /// The chance that a new word takes the place of the old one.
    pub renewed_per_millennium: Probability,
    pub words: Vec<Weighted<ConceptId>>,
}

/// Whether a language of this pattern has a noun for it.
#[must_use]
pub const fn takes_noun(pattern: Option<Pattern>) -> bool {
    matches!(pattern, Some(Pattern::OwnWord | Pattern::PossessedNoun))
}

impl ReflexiveData {
    /// One of the words that `free` lets through.
    pub fn draw(&self, free: &dyn Fn(&ConceptId) -> bool, rng: &mut Stream) -> Option<ConceptId> {
        let words: Vec<_> = self.words.iter().filter(|w| free(&w.value)).collect();
        rng.choose_weighted(&words, |w| w.weight)
            .map(|w| w.value.clone())
    }

    /// Checks that each word is there.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let mut all = self.words.iter().map(|w| &w.value);
        all.find(|c| lexicon.concept(c).is_none())
            .map_or(Ok(()), |c| Err(format!("unknown concept {c}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    /// The words are drawn as often as their weights say, of those that are
    /// free.
    #[test]
    fn reflexives_follow_their_weights() {
        const DRAWS: u32 = 20_000;
        let cat = Catalogue::load_default().unwrap();
        let data = &cat.grammar.reflexive;
        let free = |c: &ConceptId| c.0 != "self";
        let words: Vec<_> = data.words.iter().filter(|w| free(&w.value)).collect();
        assert!(words.len() < data.words.len());
        let total: u32 = words.iter().map(|w| w.weight).sum();
        let mut rng = Stream::derive(Seed(1), "test", "reflexive");
        let drawn: Vec<_> = (0..DRAWS)
            .map(|_| data.draw(&free, &mut rng).unwrap())
            .collect();
        assert!(drawn.iter().all(free));
        for w in words {
            let n = drawn.iter().filter(|c| **c == w.value).count();
            let expected = DRAWS * w.weight / total;
            let n = u32::try_from(n).unwrap();
            assert!(n.abs_diff(expected) <= DRAWS / 50, "{n}, not {expected}");
        }
    }
}
