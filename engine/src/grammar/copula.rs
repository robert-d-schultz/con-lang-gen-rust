//! The copula: the word that links a subject to what it is said to be
//! (docs/parts/grammar.md). Not every language has one, and it need not be a
//! verb.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Grammar;
use super::construction::{Construction, Pattern};
use super::terms::Category;
use crate::lexicon::catalogue::{ConceptId, Gram, LexiconData, PartOfSpeech};
use crate::rng::{Probability, Stream};

/// The word that serves as the copula.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Copula {
    /// The concept whose word it is.
    pub concept: ConceptId,
    /// Whether it is a verb, and not a demonstrative or a pronoun, which
    /// has no endings.
    pub verb: bool,
}

/// One of the words that may become the copula.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopulaWord {
    pub concept: ConceptId,
    /// Whether it is a verb.
    pub verb: bool,
    pub weight: u32,
}

impl CopulaWord {
    fn copula(&self) -> Copula {
        Copula {
            concept: self.concept.clone(),
            verb: self.verb,
        }
    }
}

/// `[copula]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CopulaData {
    /// The chance that a proto-language with a copula uses `be`.
    pub usual_at_first: Probability,
    /// The chance that a new word takes the place of the old one.
    pub renewed_per_millennium: Probability,
    pub words: Vec<CopulaWord>,
}

impl CopulaData {
    /// One of the words that will do in a language that says what something
    /// is by this pattern, but for those that `barred` names. One that is
    /// lacking only in the present must have tenses, and so be a verb.
    pub fn draw(
        &self,
        identity: Option<Pattern>,
        barred: &dyn Fn(&ConceptId) -> bool,
        rng: &mut Stream,
    ) -> Option<Copula> {
        let fits = |w: &&CopulaWord| w.copula().serves(identity) && !barred(&w.concept);
        let words: Vec<&CopulaWord> = self.words.iter().filter(fits).collect();
        let word = rng.choose_weighted(&words, |w| w.weight)?;
        Some(word.copula())
    }

    /// The copula of a proto-language.
    pub fn first(&self, identity: Option<Pattern>, rng: &mut Stream) -> Option<Copula> {
        if matches!(identity, None | Some(Pattern::Never)) {
            return None;
        }
        if rng.chance(self.usual_at_first) {
            return Some(Copula::usual());
        }
        self.draw(identity, &|c| *c == Copula::usual().concept, rng)
    }

    /// Checks that each word is there and of the class it is said to be.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let words = self.words.iter().map(CopulaWord::copula);
        for c in words.chain([Copula::usual()]) {
            let concept = lexicon.concept(&c.concept);
            let concept = concept.ok_or_else(|| format!("unknown concept {}", c.concept))?;
            if (concept.pos == PartOfSpeech::Verb) != c.verb {
                return Err(format!("{} is a verb or not", c.concept));
            }
        }
        Ok(())
    }
}

impl Copula {
    /// The verb with no other sense, which also says that something exists.
    #[must_use]
    pub fn usual() -> Self {
        Self {
            concept: ConceptId("be".to_owned()),
            verb: true,
        }
    }

    /// Whether it will do for this pattern.
    #[must_use]
    pub fn serves(&self, identity: Option<Pattern>) -> bool {
        match identity {
            None | Some(Pattern::Never) => false,
            Some(Pattern::NotInPresent) => self.verb,
            Some(_) => true,
        }
    }
}

impl Grammar {
    /// The copula of the present, or of the other tenses: none where the
    /// language leaves it out. One that is no verb gives way to the usual
    /// verb in the past, if the verbs of the language have one.
    #[must_use]
    pub fn copula(&self, present: bool) -> Option<Copula> {
        let now = self.syntax.copula.clone()?;
        let past = Gram("PST".to_owned());
        match self.syntax.pattern(Construction::Identity) {
            Some(Pattern::NotInPresent) if present => None,
            _ if !present && !now.verb && self.morphology.has(Category::Tense, &past) => {
                Some(Copula::usual())
            }
            _ => Some(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    /// The words are drawn as often as their weights say, and only a verb
    /// where the copula is lacking in the present alone.
    #[test]
    fn copulas_follow_their_weights() {
        const DRAWS: u32 = 20_000;
        let cat = Catalogue::load_default().unwrap();
        let data = &cat.grammar.copula;
        for pattern in [Pattern::Be, Pattern::NotInPresent] {
            let fits = |w: &&CopulaWord| w.copula().serves(Some(pattern));
            let words: Vec<_> = data.words.iter().filter(fits).collect();
            let total: u32 = words.iter().map(|w| w.weight).sum();
            let mut rng = Stream::derive(Seed(1), "test", "copula");
            let mut drawn = Vec::new();
            for _ in 0..DRAWS {
                drawn.push(data.draw(Some(pattern), &|_| false, &mut rng).unwrap());
            }
            assert!(pattern == Pattern::Be || drawn.iter().all(|c| c.verb));
            for w in words {
                let n = drawn.iter().filter(|c| **c == w.copula()).count();
                let n = u32::try_from(n).unwrap();
                let expected = DRAWS * w.weight / total;
                assert!(n.abs_diff(expected) <= DRAWS / 50, "{n}, not {expected}");
            }
        }
        let mut rng = Stream::derive(Seed(1), "test", "none");
        assert_eq!(data.first(Some(Pattern::Never), &mut rng), None);
    }
}
