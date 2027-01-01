//! Replaying a branch from its log, to check that the log tells all.

use std::collections::{BTreeMap, BTreeSet};

use super::events::GrammarEvent;
use super::form::finish;
use super::state::State;
use super::{History, ProsodyChange, lexical, sporadic};
use crate::grammar::Grammar;
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::Gram;
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::Prosody;
use crate::phonology::word::Word;

/// What a replay gives: the lexicon's ids and forms, in order, and the
/// grammar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replayed {
    pub lexemes: Vec<(LexemeId, Option<Word>)>,
    pub grammar: Grammar,
    /// The gender and the class of the parent's words, where they have one.
    pub genders: BTreeMap<LexemeId, Gram>,
    pub classes: BTreeMap<LexemeId, u8>,
}

/// Whether an event comes when all else is over: harmony is seen to be gone
/// in the forms that the branch ends with, and a new one comes up by the last
/// law, after the other changes of its epoch.
const fn is_last(event: &GrammarEvent) -> bool {
    matches!(
        event,
        GrammarEvent::HarmonyLost { .. } | GrammarEvent::HarmonyArose { .. }
    )
}

/// Replays a branch on the parent: its lexical changes, then epoch by epoch
/// its laws and grammatical changes on every form, stressing the words
/// without stress, mapping the new sounds that are allophones back
/// to their sources, and finishing the forms with the daughter's
/// phonotactics and prosody. For a daughter made by [`evolve`](super::evolve), this gives
/// exactly its lexicon and grammar.
#[must_use]
pub fn replay(
    parent: &Language,
    history: &History,
    phonotactics: &Phonotactics,
    prosody: &Prosody,
) -> Replayed {
    let life = lexical::outcome(
        &parent.lexicon,
        &history.lexical_changes,
        &history.lexical_losses,
    );
    let mut state = State::new(parent, &history.lexical_changes);
    for c in &history.prosody_changes {
        if let ProsodyChange::ToneRuleFrozen { rule } = c {
            state.freeze_tones(rule.rule);
        }
    }
    for i in &history.inherited {
        state.apply(std::slice::from_ref(&i.rule));
    }
    let arose = (history.grammar_changes.iter().map(|c| &c.event))
        .find(|e| matches!(e, GrammarEvent::HarmonyArose { .. }));
    let (sound_changes, harmonizing) = match history.harmonizing_law() {
        Some(at) => history.sound_changes.split_at(at),
        None => (history.sound_changes.as_slice(), [].as_slice()),
    };
    let laws = history.sound_changes.iter().map(|c| c.epoch);
    let struck = history.sporadic_changes.iter().map(|c| c.epoch);
    let laws = laws.chain(struck);
    let events = history.grammar_changes.iter().map(|c| c.epoch);
    let entries = history.lexical_changes.iter().map(|c| c.epoch);
    for epoch in 1..=laws.chain(events).chain(entries).max().unwrap_or(1) {
        for c in history.lexical_changes.iter().filter(|c| c.epoch == epoch) {
            state.enter(c);
        }
        for c in sound_changes.iter().filter(|c| c.epoch == epoch) {
            state.apply(&c.rules);
        }
        for c in history.sporadic_changes.iter().filter(|c| c.epoch == epoch) {
            sporadic::apply(&mut state, c.lexeme, c.change);
        }
        let events = history.grammar_changes.iter();
        for c in events.filter(|c| c.epoch == epoch && !is_last(&c.event)) {
            state.enact(&c.event);
        }
        state.ease_inflection();
    }
    if let (Some(event), [law]) = (arose, harmonizing) {
        state.apply(&law.rules);
        state.enact(event);
    }
    let survivors: BTreeSet<LexemeId> = life.survivors().collect();
    let keep: Vec<bool> = state.ids.iter().map(|i| survivors.contains(i)).collect();
    state.keep(&keep);
    if let Some(rule) = history.restressed_by {
        state.restress_by(rule);
    }
    for c in &history.prosody_changes {
        match c {
            ProsodyChange::StressShifted { to, .. } => state.shift_stress(*to),
            ProsodyChange::StressLevelled { rule, .. } => state.shift_stress(Some(*rule)),
            _ => {}
        }
    }
    for back in history.restore_maps() {
        state.restore(&back);
    }
    for c in &history.grammar_changes {
        if matches!(c.event, GrammarEvent::HarmonyLost { .. }) {
            state.enact(&c.event);
        }
    }
    let grammar = state.grammar(phonotactics, prosody);
    for c in &history.conversions {
        state.genders.remove(&c.lexeme);
        state.classes.remove(&c.lexeme);
        let gender = c.gender.iter().map(|g| (c.lexeme, g.clone()));
        state.genders.extend(gender);
        state.classes.extend(c.class.map(|n| (c.lexeme, n)));
    }
    let alive = |id: &LexemeId| survivors.contains(id);
    Replayed {
        genders: (state.genders.iter().filter(|(id, _)| alive(id)))
            .map(|(id, g)| (*id, g.clone()))
            .collect(),
        classes: (state.classes.iter().filter(|(id, _)| alive(id)))
            .map(|(id, c)| (*id, *c))
            .collect(),
        lexemes: life
            .survivors()
            .map(|id| {
                let units = state.lexeme(id);
                (id, units.and_then(|u| finish(u, phonotactics, prosody)))
            })
            .collect(),
        grammar,
    }
}
