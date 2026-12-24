//! Kin terms on a branch (DESIGN.md "M11 as built"): relatives come to
//! share a term, or get terms of their own, when one pattern gives way to
//! another. A change comes at the end of the branch, after the replacements
//! of single terms.

use std::collections::{BTreeMap, BTreeSet};

use super::events::{LexicalChange, Span, Successor};
use super::lexical::protected_lexemes;
use crate::data::Catalogue;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::catalogue::KinPart;
use crate::lexicon::formation::Workshop;
use crate::lexicon::forms::FormMaker;
use crate::lexicon::kinship::KinshipChange;
use crate::phonology::word::Word;
use crate::record::Language;
use crate::rng::{Seed, Stream};

/// Draws the changes of pattern on a branch, and adds the words that come of
/// them to `changes`.
pub(super) fn draw(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    span: &Span,
    changes: &mut Vec<LexicalChange>,
) -> Vec<KinshipChange> {
    let mut rng = Stream::new(seed, &format!("{}/kinship", span.id));
    let years: u64 = span.epochs.iter().map(|e| u64::from(e.years)).sum();
    let epoch = u32::try_from(span.epochs.len()).unwrap_or(1).max(1);
    let date_bp = span.epochs.last().map_or(0, |e| e.start_bp);
    let protected = protected_lexemes(parent);
    let maker = FormMaker::of(cat, parent);
    let shop = Workshop {
        maker,
        formation: &parent.formation,
        lexicon: &parent.lexicon,
        longest: cat.formation.longest,
        id: &span.parent,
    };
    let own = parent.lexicon.lexemes.iter();
    let mut used: BTreeSet<String> = own.clone().map(|l| l.form.phonemes()).collect();
    let mut owner: BTreeMap<ConceptId, LexemeId> = own
        .flat_map(|l| l.concepts.iter().map(|c| (c.clone(), l.id)))
        .collect();
    let mut next = span.first_id;
    for c in changes.iter() {
        owner.insert(c.concept.clone(), c.new);
        if let Some(source) = c.successor.source() {
            used.insert(source.phonemes());
            next = next.max(c.new.0 + 1);
        }
    }
    let mut out = Vec::new();
    for part in KinPart::ALL {
        let Some(was) = parent.lexicon.kinship.get(&part) else {
            continue;
        };
        let turns = rng.chance(cat.lexicon.colex.kinship_change.scaled(years, 1000));
        let others = cat.lexicon.colex.kinship.iter();
        let others: Vec<_> = others
            .filter(|p| p.part == part && p.name != *was)
            .collect();
        let Some(to) = rng.choose_weighted(&others, |p| p.weight) else {
            continue;
        };
        let words: BTreeSet<LexemeId> = to
            .groups
            .iter()
            .flatten()
            .filter_map(|c| owner.get(c).copied())
            .collect();
        if !turns || !words.is_disjoint(&protected) {
            continue;
        }
        // The first relative of a group keeps its term, unless that is
        // already another group's, and the others take it.
        let mut claimed = BTreeSet::new();
        for group in &to.groups {
            let Some(first) = group.first().and_then(|c| cat.lexicon.concept(c)) else {
                continue;
            };
            let old = owner.get(&first.id).copied();
            let term = match old.filter(|id| claimed.insert(*id)) {
                Some(id) => id,
                None => {
                    let part = |c: &ConceptId| {
                        let l = parent.lexicon.for_concept(&c.0)?;
                        (Some(l.id) != old).then_some(l.id)
                    };
                    let made = shop.options(first, &part, &used);
                    let successor = match rng.choose(&made).cloned() {
                        Some((built, source)) => Successor::Coined { source, built },
                        None => {
                            let stream = format!("{}/lexicon", span.id);
                            let mut word =
                                Stream::derive(seed, &stream, &format!("kin/{}", first.id));
                            let source = maker.root(first.frequency, &mut word, &used);
                            Successor::NewWord { source }
                        }
                    };
                    used.extend(successor.source().map(Word::phonemes));
                    let new = LexemeId(next);
                    next += 1;
                    claimed.insert(new);
                    changes.push(LexicalChange {
                        concept: first.id.clone(),
                        epoch,
                        date_bp,
                        old,
                        new,
                        successor,
                    });
                    owner.insert(first.id.clone(), new);
                    new
                }
            };
            for c in &group[1..] {
                let old = owner.insert(c.clone(), term);
                if old != Some(term) {
                    changes.push(LexicalChange {
                        concept: c.clone(),
                        epoch,
                        date_bp,
                        old,
                        new: term,
                        successor: Successor::Extension {
                            from: first.id.clone(),
                        },
                    });
                }
            }
        }
        out.push(KinshipChange {
            part,
            from: was.clone(),
            to: to.name.clone(),
        });
    }
    out
}
