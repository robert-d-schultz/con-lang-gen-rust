//! The words of a branch as they were at a date within it, for the changes
//! that the history of its grammar and vocabulary tells. They are read off
//! the log of the sound changes, which does not say when stress, tone or
//! length shifted without a law, so those may be of an earlier time.

use std::collections::BTreeMap;

use conlang_engine::history::History;
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::catalogue::ConceptId;
use conlang_engine::phonology::word::Word;
use conlang_engine::record::Language;

/// What one change made of a word, and in which epoch of the branch.
struct Step<'a> {
    epoch: u32,
    before: &'a Word,
    after: &'a Word,
}

/// The words of a branch, followed through its sound changes.
pub struct PastForms<'a> {
    parent: &'a Language,
    daughter: &'a Language,
    history: &'a History,
    /// The changes of each word that had any, in order.
    steps: BTreeMap<LexemeId, Vec<Step<'a>>>,
}

impl<'a> PastForms<'a> {
    #[must_use]
    pub fn new(parent: &'a Language, daughter: &'a Language, history: &'a History) -> Self {
        let mut steps: BTreeMap<LexemeId, Vec<Step<'a>>> = BTreeMap::new();
        for s in history.word_steps() {
            steps.entry(s.lexeme).or_default().push(Step {
                // The changes of the grammar tell of words as they were then.
                epoch: s.at.epoch + u32::from(s.at.follows_grammar()),
                before: s.before,
                after: s.after,
            });
        }
        Self {
            parent,
            daughter,
            history,
            steps,
        }
    }

    /// A word's form once the sounds had changed in an epoch, counted from 1.
    #[must_use]
    pub fn of(&self, id: LexemeId, epoch: u32) -> Option<String> {
        let now = self.daughter.lexicon.get(id).map(|l| &l.form);
        let steps = self.steps.get(&id).map_or(&[][..], Vec::as_slice);
        let done = steps.partition_point(|s| s.epoch <= epoch);
        let first = || {
            let old = self.parent.lexicon.get(id).map(|l| &l.form);
            let mut changes = self.history.lexical_changes.iter();
            let new = || changes.find(|c| c.new == id)?.successor.source();
            old.or_else(new)
        };
        let form = match (done.checked_sub(1), steps.get(done)) {
            (Some(last), _) => steps[last].after,
            (None, Some(next)) => next.before,
            (None, None) => first().or(now)?,
        };
        Some(form.to_string())
    }

    /// The word for a concept in an epoch.
    #[must_use]
    pub fn word_for(&self, concept: &ConceptId, epoch: u32) -> Option<LexemeId> {
        let changes = self.history.lexical_changes.iter();
        let mut changes = changes.filter(|c| c.concept == *concept);
        let old = || Some(self.parent.lexicon.for_concept(&concept.0)?.id);
        let last = changes.rfind(|c| c.epoch <= epoch);
        last.map(|c| c.new).or_else(old)
    }

    /// The form that the word for a concept had in an epoch; empty if there
    /// was none.
    #[must_use]
    pub fn for_concept(&self, concept: &ConceptId, epoch: u32) -> String {
        let id = self.word_for(concept, epoch);
        id.and_then(|id| self.of(id, epoch)).unwrap_or_default()
    }
}
