//! The word for 'very', and the nouns that belong to somebody
//! (docs/parts/grammar.md).

use serde::Deserialize;

use crate::lexicon::catalogue::{Concept, ConceptId, LexiconData};
use crate::phonology::catalogue::Weighted;
use crate::rng::{Probability, Stream};

/// `[degree]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DegreeData {
    /// The chance that a new word takes the place of the old one.
    pub renewed_per_millennium: Probability,
    pub words: Vec<Weighted<ConceptId>>,
}

/// `[owned]`: the nouns that are somebody's by their nature.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnedData {
    /// The fields of meaning that they belong to.
    pub fields: Vec<String>,
    /// Those in them that are nobody's all the same.
    pub except: Vec<ConceptId>,
}

impl OwnedData {
    /// Whether a concept is one of these nouns.
    pub fn holds(&self, concept: &Concept) -> bool {
        self.fields.contains(&concept.field) && !self.except.contains(&concept.id)
    }
}

impl DegreeData {
    /// One of the words that `barred` does not name.
    pub fn draw(&self, barred: &dyn Fn(&ConceptId) -> bool, rng: &mut Stream) -> Option<ConceptId> {
        let words: Vec<_> = self.words.iter().filter(|w| !barred(&w.value)).collect();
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

    /// The words are drawn as often as their weights say.
    #[test]
    fn degree_words_follow_their_weights() {
        const DRAWS: u32 = 20_000;
        let cat = Catalogue::load_default().unwrap();
        let data = &cat.grammar.degree;
        let barred = |c: &ConceptId| c.0 == "big";
        let words: Vec<_> = data.words.iter().filter(|w| !barred(&w.value)).collect();
        let total: u32 = words.iter().map(|w| w.weight).sum();
        let mut rng = Stream::derive(Seed(1), "test", "degree");
        let drawn: Vec<_> = (0..DRAWS)
            .map(|_| data.draw(&barred, &mut rng).unwrap())
            .collect();
        for w in words {
            let n = drawn.iter().filter(|c| **c == w.value).count();
            let expected = DRAWS * w.weight / total;
            let n = u32::try_from(n).unwrap();
            assert!(n.abs_diff(expected) <= DRAWS / 50, "{n}, not {expected}");
        }
    }
}
