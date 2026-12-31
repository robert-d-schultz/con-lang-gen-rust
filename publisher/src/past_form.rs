//! The words of a branch as they were at a date within it, for the changes
//! that the history of its grammar and vocabulary tells. They are read off
//! the log of the sound changes, which does not say when stress, tone or
//! length shifted without a law, so those may be of a later time.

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
        let laws = history.sound_changes.iter().flat_map(|c| {
            let words = c.affected.iter();
            words.map(|a| (c.epoch, false, a.lexeme, &a.before, &a.after))
        });
        let sporadic = history.sporadic_changes.iter();
        let sporadic = sporadic.map(|c| (c.epoch, true, c.lexeme, &c.before, &c.after));
        let mut all: Vec<_> = laws.chain(sporadic).collect();
        // Single words change after the laws of an epoch.
        all.sort_by_key(|(epoch, single, ..)| (*epoch, *single));
        let mut steps: BTreeMap<LexemeId, Vec<Step<'a>>> = BTreeMap::new();
        for (epoch, _, id, before, after) in all {
            steps.entry(id).or_default().push(Step {
                epoch,
                before,
                after,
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
            // Nothing has changed it since, so it is as it is now.
            (Some(last), None) => now.unwrap_or(steps[last].after),
            (Some(last), Some(_)) => steps[last].after,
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
