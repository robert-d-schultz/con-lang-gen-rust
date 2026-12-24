//! Lexical change on a branch (DESIGN.md "Lexical change"): a concept's
//! word gives way to a new word of unknown origin, to one made of other
//! words, or to the word for a related concept, at a rate set by the
//! concept's stability.
//!
//! Replacements are drawn before the sound laws run. A new word is made in
//! the parent's phonology and goes through every law of the branch along
//! with the inherited words, as if it had been in marginal use all along (a
//! slang word, a taboo substitute, a neighbour's word) until it displaced
//! the old word in its epoch. So a new word is as regular as an inherited
//! one: it shows every sound law since the branch began.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::data::Catalogue;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::formation::{Built, Workshop};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{LexemeId, Lexicon};
use crate::phonology::word::Word;
use crate::record::Language;
use crate::rng::{Seed, Stream};

/// Where a concept's new word came from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Successor {
    /// A word of unknown origin: a new lexeme.
    NewWord {
        /// Its form at the start of the branch, in the parent's phonology.
        /// The branch's laws run on it from there.
        source: Word,
    },
    /// A word made of the language's own words: a new lexeme.
    Coined {
        /// Its form at the start of the branch, in the parent's phonology.
        source: Word,
        /// Which of the parent's words it was made of, and how.
        built: Built,
    },
    /// The word for a related concept took this one over too, as a word
    /// for 'tree' comes to mean 'wood'.
    Extension {
        /// The related concept, whose word the new one is.
        from: ConceptId,
    },
    /// A word of a neighbour's language: a new lexeme.
    Loan {
        /// Its form as the borrowers first said it, in the parent's
        /// phonology. The branch's laws run on it from there.
        source: Word,
        /// The lender, by node id, and its word.
        from: String,
        word: LexemeId,
        /// The word as the lender said it at the time, without its stress.
        model: Word,
    },
}

impl Successor {
    /// The first form of a word that was new to the language; `None` for
    /// an extension, which makes no new lexeme.
    #[must_use]
    pub const fn source(&self) -> Option<&Word> {
        match self {
            Self::NewWord { source } | Self::Coined { source, .. } | Self::Loan { source, .. } => {
                Some(source)
            }
            Self::Extension { .. } => None,
        }
    }
}

/// One concept's word replaced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LexicalChange {
    pub concept: ConceptId,
    /// The epoch it happened in, counted from 1, and that epoch's start in
    /// years before the present.
    pub epoch: u32,
    pub date_bp: u32,
    /// The lexeme that expressed the concept before; `None` for a number
    /// that had no word of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<LexemeId>,
    /// The lexeme that expresses it after.
    pub new: LexemeId,
    pub successor: Successor,
}

/// What the changes leave of a lexicon.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// Every lexeme the branch ever had, in lexicon order: the parent's,
    /// with each new word right after the lexeme it first replaced.
    pub order: Vec<LexemeId>,
    /// Each lexeme's concepts at the end; empty for a lexeme that was lost.
    pub concepts: BTreeMap<LexemeId, Vec<ConceptId>>,
    /// The epoch each new word entered in.
    pub born: BTreeMap<LexemeId, u32>,
    /// The epoch each lost lexeme lost its last concept in.
    pub died: BTreeMap<LexemeId, u32>,
}

impl Outcome {
    /// Whether a lexeme was in use during `epoch`: entered in it or
    /// before, and not lost in it or before.
    #[must_use]
    pub fn alive(&self, id: LexemeId, epoch: u32) -> bool {
        self.born.get(&id).is_none_or(|&b| b <= epoch)
            && self.died.get(&id).is_none_or(|&d| epoch < d)
    }

    /// The lexemes that survive the branch, in lexicon order.
    pub fn survivors(&self) -> impl Iterator<Item = LexemeId> + '_ {
        self.order.iter().copied().filter(|id| {
            self.concepts
                .get(id)
                .is_some_and(|concepts| !concepts.is_empty())
        })
    }
}

/// Plays the changes over the parent's lexicon.
#[must_use]
pub fn outcome(parent: &Lexicon, changes: &[LexicalChange]) -> Outcome {
    let mut out = Outcome {
        order: parent.lexemes.iter().map(|l| l.id).collect(),
        concepts: parent
            .lexemes
            .iter()
            .map(|l| (l.id, l.concepts.clone()))
            .collect(),
        ..Outcome::default()
    };
    for c in changes {
        if let Some(old) = c.old
            && let Some(list) = out.concepts.get_mut(&old)
        {
            list.retain(|x| *x != c.concept);
            if list.is_empty() {
                out.died.insert(old, c.epoch);
            }
        }
        if c.successor.source().is_some() {
            let at = out
                .order
                .iter()
                .position(|id| Some(*id) == c.old)
                .map_or(out.order.len(), |i| i + 1);
            out.order.insert(at, c.new);
            out.born.insert(c.new, c.epoch);
        }
        out.concepts
            .entry(c.new)
            .or_default()
            .push(c.concept.clone());
    }
    out
}

/// One epoch of a branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Epoch {
    /// Its start, in years before the present.
    pub start_bp: u32,
    /// Its length: the last epoch of a branch may be cut short.
    pub years: u32,
}

/// The branch as the draw needs it.
pub struct Span {
    pub id: String,
    /// The parent's node id.
    pub parent: String,
    /// The epochs, from the first.
    pub epochs: Vec<Epoch>,
    /// The id the first new lexeme gets; later ones count up from it.
    pub first_id: u32,
}

/// The words no change replaces: those of the sample paradigms, the word for
/// 'not' where it is the grammar's negative particle, and numbers whose
/// parts have grown together, since one of a series does not change alone.
pub(super) fn protected_lexemes(parent: &Language) -> BTreeSet<LexemeId> {
    let mut out: BTreeSet<LexemeId> = parent.grammar.paradigms.iter().map(|p| p.lexeme).collect();
    if parent.grammar.negates_by_particle() {
        out.extend(parent.lexicon.for_concept("not").map(|l| l.id));
    }
    let numerals = &parent.numerals;
    let fused = numerals.fused.iter().filter_map(|n| numerals.words.get(n));
    out.extend(fused);
    out
}

/// The concepts a lexeme expresses now.
fn concepts_of(
    owner: &BTreeMap<ConceptId, LexemeId>,
    id: LexemeId,
) -> impl Iterator<Item = &ConceptId> {
    owner.iter().filter(move |(_, o)| **o == id).map(|(c, _)| c)
}

/// Draws the replacements of a branch, epoch by epoch, in concept-list
/// order, each with the chance its length gives. The words of sample
/// paradigms and of protected fields are kept, and so is the word for 'not'
/// where it is a particle of the grammar. `loans` are the words borrowed as
/// the branch began, which come first; they last out their first epoch.
#[must_use]
pub fn draw(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    span: &Span,
    loans: Vec<LexicalChange>,
) -> Vec<LexicalChange> {
    let data = &cat.lexical_change;
    let mut rng = Stream::new(seed, &format!("{}/lexicon/change", span.id));
    let protected = protected_lexemes(parent);
    let maker = FormMaker::of(cat, parent);
    let shop = Workshop {
        maker,
        formation: &parent.formation,
        lexicon: &parent.lexicon,
        longest: cat.formation.longest,
        id: &span.parent,
    };
    let mut used: BTreeSet<String> = parent
        .lexicon
        .lexemes
        .iter()
        .map(|l| l.form.phonemes())
        .collect();
    // Which lexeme expresses each concept now.
    let kin = cat.lexicon.kin();
    let mut owner: BTreeMap<ConceptId, LexemeId> = BTreeMap::new();
    for l in &parent.lexicon.lexemes {
        for c in &l.concepts {
            owner.insert(c.clone(), l.id);
        }
    }
    let borrowed: BTreeSet<ConceptId> = loans.iter().map(|c| c.concept.clone()).collect();
    for c in &loans {
        owner.insert(c.concept.clone(), c.new);
        used.extend(c.successor.source().map(Word::phonemes));
    }
    let newest = loans.iter().map(|c| c.new.0 + 1).max();
    let mut next = newest.unwrap_or(span.first_id);
    let mut changes = loans;
    for (epoch, &Epoch { start_bp, years }) in (1..).zip(&span.epochs) {
        let date_bp = start_bp;
        for concept in &cat.lexicon.concepts {
            let Some(&old) = owner.get(&concept.id) else {
                continue;
            };
            if protected.contains(&old) || data.protected_fields.contains(&concept.field) {
                continue;
            }
            // Relatives that share a term change it together, at the rate of
            // the first of them.
            let is_kin = kin.contains(&concept.id);
            let mut relatives: Vec<ConceptId> = Vec::new();
            if is_kin {
                let sharing = concepts_of(&owner, old).filter(|c| kin.contains(c));
                relatives.extend(sharing.cloned());
            }
            relatives.sort_by_key(|c| cat.lexicon.concepts.iter().position(|x| x.id == *c));
            if relatives.first().is_some_and(|c| *c != concept.id) {
                continue;
            }
            let rate =
                data.replacement_per_millennium[usize::from(concept.stability.clamp(1, 5) - 1)];
            let p = rate.scaled(u64::from(years), 1000);
            if !rng.chance(p) || (epoch == 1 && borrowed.contains(&concept.id)) {
                continue;
            }
            // Partners with a word of their own, in data order, then those
            // whose words shift to this meaning.
            let partners: Vec<&ConceptId> = cat
                .lexicon
                .colex
                .pairs
                .iter()
                .filter_map(|pair| match &pair.concepts {
                    [a, b] if *a == concept.id => Some(b),
                    [a, b] if *b == concept.id => Some(a),
                    _ => None,
                })
                .chain(
                    data.shifts
                        .iter()
                        .filter_map(|s| (s.to == concept.id).then_some(&s.from)),
                )
                .filter(|p| {
                    let new = owner.get(*p).filter(|o| **o != old);
                    let taken = |id| concepts_of(&owner, id).any(|c| kin.contains(c));
                    new.is_some_and(|&id| !is_kin || !taken(id))
                })
                .collect();
            let part = |c: &ConceptId| {
                let l = parent.lexicon.for_concept(&c.0)?;
                (l.id != old).then_some(l.id)
            };
            let made = shop.options(concept, &part, &used);
            let weigh = |possible: bool, weight| if possible { weight } else { 0 };
            let weights = [
                data.new_word,
                weigh(!partners.is_empty(), data.extension),
                weigh(!made.is_empty(), data.coined),
            ];
            let successor = match rng.weighted_index(&weights) {
                Some(1) => {
                    let Some(&from) = rng.choose(&partners) else {
                        continue;
                    };
                    Successor::Extension { from: from.clone() }
                }
                Some(2) => {
                    let Some((built, source)) = rng.choose(&made).cloned() else {
                        continue;
                    };
                    used.insert(source.phonemes());
                    Successor::Coined { source, built }
                }
                _ => {
                    let mut word_rng = Stream::derive(
                        seed,
                        &format!("{}/lexicon", span.id),
                        &format!("new/{}/{epoch}", concept.id),
                    );
                    let source = maker.root(concept.frequency, &mut word_rng, &used);
                    used.insert(source.phonemes());
                    Successor::NewWord { source }
                }
            };
            let new = match &successor {
                Successor::Extension { from } => owner.get(from).copied().unwrap_or(old),
                _ => {
                    next += 1;
                    LexemeId(next - 1)
                }
            };
            let from = match &successor {
                Successor::Extension { from } => from.clone(),
                _ => concept.id.clone(),
            };
            let mut replace = |concept: ConceptId, successor| {
                owner.insert(concept.clone(), new);
                changes.push(LexicalChange {
                    concept,
                    epoch,
                    date_bp,
                    old: Some(old),
                    new,
                    successor,
                });
            };
            replace(concept.id.clone(), successor);
            for c in relatives.into_iter().skip(1) {
                replace(c, Successor::Extension { from: from.clone() });
            }
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::catalogue::PartOfSpeech;
    use crate::lexicon::{Lexeme, Origin};

    fn lexeme(id: u32, concepts: &[&str]) -> Lexeme {
        Lexeme {
            id: LexemeId(id),
            concepts: concepts
                .iter()
                .map(|c| ConceptId((*c).to_owned()))
                .collect(),
            pos: PartOfSpeech::Noun,
            form: "ta".parse().expect("parses"),
            origin: Origin::ProtoRoot,
            built: None,
            gender: None,
            class: None,
        }
    }

    fn change(concept: &str, epoch: u32, old: u32, new: u32, extension: bool) -> LexicalChange {
        LexicalChange {
            concept: ConceptId(concept.to_owned()),
            epoch,
            date_bp: 0,
            old: Some(LexemeId(old)),
            new: LexemeId(new),
            successor: if extension {
                Successor::Extension {
                    from: ConceptId("x".to_owned()),
                }
            } else {
                Successor::NewWord {
                    source: "ka".parse().expect("parses"),
                }
            },
        }
    }

    #[test]
    fn outcome_follows_the_changes() {
        let parent = Lexicon {
            lexemes: vec![
                lexeme(0, &["tree", "wood"]),
                lexeme(1, &["dog"]),
                lexeme(2, &["hand"]),
            ],
            colour_stage: String::new(),
            kinship: BTreeMap::new(),
        };
        let changes = [
            // 'wood' gets a word of its own; 'dog' a new word, itself
            // replaced later by the word for 'hand'.
            change("wood", 1, 0, 10, false),
            change("dog", 1, 1, 11, false),
            change("dog", 3, 11, 2, true),
        ];
        let o = outcome(&parent, &changes);
        let ids = |v: &[u32]| v.iter().map(|&i| LexemeId(i)).collect::<Vec<_>>();
        assert_eq!(o.order, ids(&[0, 10, 1, 11, 2]));
        assert_eq!(o.survivors().collect::<Vec<_>>(), ids(&[0, 10, 2]));
        assert_eq!(o.concepts[&LexemeId(2)].len(), 2);
        assert!(o.alive(LexemeId(1), 0) && !o.alive(LexemeId(1), 1));
        assert!(!o.alive(LexemeId(11), 0) && o.alive(LexemeId(11), 2) && !o.alive(LexemeId(11), 3));
    }

    /// Over the Swadesh list, the replacement rates average about 19% a
    /// millennium, as the data file's comment claims.
    #[test]
    fn swadesh_loss_per_millennium_is_about_nineteen_percent() {
        let cat = Catalogue::load_default().expect("data loads");
        let rates = &cat.lexical_change.replacement_per_millennium;
        let swadesh: Vec<_> = cat.lexicon.concepts.iter().filter(|c| c.swadesh).collect();
        let total: u64 = swadesh
            .iter()
            .map(|c| u64::from(rates[usize::from(c.stability - 1)].ppm()))
            .sum();
        let mean = total / swadesh.len() as u64;
        assert!((180_000..=200_000).contains(&mean), "mean loss {mean} ppm");
    }

    /// Drawn over many seeds, the share of concepts replaced in one epoch of
    /// `years` matches the rate of their stability class, within `tolerance`.
    fn check_rates(years: u32, tolerance: f64) {
        let cat = Catalogue::load_default().expect("data loads");
        let record = crate::generate(Seed(7), &cat);
        let parent = &record.root.language;
        let mut replaced = [0u64; 5];
        let mut exposed = [0u64; 5];
        let protected = protected_lexemes(parent);
        for l in &parent.lexicon.lexemes {
            for c in &l.concepts {
                let Some(concept) = cat.lexicon.concept(c) else {
                    continue;
                };
                if !protected.contains(&l.id)
                    && !cat.lexical_change.protected_fields.contains(&concept.field)
                {
                    exposed[usize::from(concept.stability - 1)] += 400;
                }
            }
        }
        for s in 0..400 {
            let span = Span {
                id: format!("test{s}"),
                parent: "proto".to_owned(),
                epochs: vec![Epoch {
                    start_bp: 1000,
                    years,
                }],
                first_id: 10_000,
            };
            for c in draw(Seed(s), &cat, parent, &span, Vec::new()) {
                let Some(concept) = cat.lexicon.concept(&c.concept) else {
                    continue;
                };
                replaced[usize::from(concept.stability - 1)] += 1;
            }
        }
        for k in 0..5 {
            let expected = f64::from(cat.lexical_change.replacement_per_millennium[k].ppm()) / 1e6
                * f64::from(years)
                / 1000.0;
            #[allow(clippy::cast_precision_loss)]
            let observed = replaced[k] as f64 / exposed[k].max(1) as f64;
            assert!(
                (observed - expected).abs() < tolerance,
                "class {}: observed {observed:.3}, expected {expected:.3}",
                k + 1
            );
        }
    }

    #[test]
    fn replacement_rates_match_the_data() {
        check_rates(1000, 0.03);
    }

    #[test]
    fn a_short_epoch_replaces_in_proportion() {
        check_rates(200, 0.012);
    }
}
