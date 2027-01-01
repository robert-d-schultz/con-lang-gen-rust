//! Lexical change on a branch (docs/parts/words.md): a concept's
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

use super::events::{Epoch, LexicalChange, Span, Successor, WordLoss};
use super::loans::{self, Exposure};
use crate::data::Catalogue;
use crate::grammar::terms::INCLUSIVE;
use crate::language::Language;
use crate::lexicon::catalogue::{Concept, ConceptId};
use crate::lexicon::formation::{Parts, Workshop};
use crate::lexicon::{LexemeId, Lexicon};
use crate::phonology::word::Word;
use crate::rng::{Probability, Seed, Stream};

/// What a branch's surroundings do to its words.
#[derive(Clone, Copy, Debug)]
pub struct Surroundings<'a> {
    /// The neighbours it borrows from.
    pub contacts: &'a [Exposure],
    /// The concepts its speakers got to know as the branch began.
    pub met: &'a BTreeSet<ConceptId>,
    /// Those that they have no more use for, and how likely each is to be
    /// forgotten within a thousand years.
    pub left: &'a BTreeMap<ConceptId, Probability>,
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

/// Plays the changes over the parent's lexicon, and the losses, which come
/// after the changes of their epoch.
#[must_use]
pub fn outcome(parent: &Lexicon, changes: &[LexicalChange], losses: &[WordLoss]) -> Outcome {
    let mut out = Outcome {
        order: parent.lexemes.iter().map(|l| l.id).collect(),
        concepts: parent
            .lexemes
            .iter()
            .map(|l| (l.id, l.concepts.clone()))
            .collect(),
        ..Outcome::default()
    };
    let remove = |out: &mut Outcome, old: LexemeId, concept: &ConceptId, epoch: u32| {
        if let Some(list) = out.concepts.get_mut(&old) {
            list.retain(|x| x != concept);
            if list.is_empty() {
                out.died.insert(old, epoch);
            }
        }
    };
    let mut lost = losses.iter().peekable();
    for c in changes {
        while let Some(l) = lost.next_if(|l| l.epoch < c.epoch) {
            remove(&mut out, l.lexeme, &l.concept, l.epoch);
        }
        if let Some(old) = c.old {
            remove(&mut out, old, &c.concept, c.epoch);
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
    for l in lost {
        remove(&mut out, l.lexeme, &l.concept, l.epoch);
    }
    out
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

/// The replacements and losses of a branch being drawn.
struct Draw<'a> {
    seed: Seed,
    cat: &'a Catalogue,
    parent: &'a Language,
    span: &'a Span,
    around: &'a Surroundings<'a>,
    shop: Workshop<'a>,
    protected: BTreeSet<LexemeId>,
    kin: BTreeSet<&'a ConceptId>,
    /// The forms that are taken.
    used: BTreeSet<String>,
    /// Which lexeme expresses each concept now.
    owner: BTreeMap<ConceptId, LexemeId>,
    /// What each built word was made of.
    made_of: BTreeMap<LexemeId, Parts>,
    /// The id of the next new word.
    next: u32,
    changes: Vec<LexicalChange>,
    losses: Vec<WordLoss>,
}

/// An epoch, counted from 1, with its start and its length in years.
#[derive(Clone, Copy)]
struct Moment {
    epoch: u32,
    date_bp: u32,
    years: u32,
}

impl<'a> Draw<'a> {
    /// The concepts a lexeme expresses now.
    fn concepts_of(&self, id: LexemeId) -> impl Iterator<Item = &ConceptId> {
        let own = self.owner.iter().filter(move |(_, o)| **o == id);
        own.map(|(c, _)| c)
    }

    /// Whether a word has all the meanings that one can have.
    fn is_full(&self, id: LexemeId) -> bool {
        let counted = self.concepts_of(id).filter(|c| !self.kin.contains(*c));
        counted.count() >= self.cat.lexical_change.most_meanings
    }

    /// Whether a word was made of `part`, or of a word that was.
    fn made_from(&self, word: LexemeId, part: LexemeId) -> bool {
        let mut parts = self.made_of.get(&word).into_iter().flat_map(|p| p.words());
        parts.any(|p| p == part || self.made_from(p, part))
    }

    /// The concepts whose words may come to mean this one too: its partners
    /// in data order, then those whose words shift to this meaning.
    fn sources(&self, concept: &'a ConceptId) -> impl Iterator<Item = &'a ConceptId> + use<'a> {
        let cat = self.cat;
        let related = cat.lexicon.related(concept);
        related.chain(cat.lexical_change.shifts_to(concept))
    }

    /// The stream that a new word is made with.
    fn stream(&self, place: &str) -> Stream {
        Stream::derive(self.seed, &format!("{}/lexicon", self.span.id), place)
    }

    /// Which way to a word is taken: 0 for a new one, 1 for an extension and
    /// 2 for one made of others, the last two only where they are possible.
    fn way(&self, rng: &mut Stream, extends: bool, made: bool) -> usize {
        let data = &self.cat.lexical_change;
        let weigh = |possible: bool, weight| if possible { weight } else { 0 };
        let weights = [
            data.new_word,
            weigh(extends, data.extension),
            weigh(made, data.coined),
        ];
        rng.weighted_index(&weights).unwrap_or(0)
    }

    /// Takes in a successor's form, and says which lexeme it is; `None` for
    /// the extension of a word that is gone.
    fn enter(&mut self, successor: &Successor) -> Option<LexemeId> {
        if let Successor::Extension { from } = successor {
            return self.owner.get(from).copied();
        }
        let id = LexemeId(self.next);
        self.next += 1;
        self.used.extend(successor.source().map(Word::phonemes));
        if let Successor::Coined { built, .. } = successor {
            self.made_of.insert(id, built.parts);
        }
        Some(id)
    }

    /// Lets a lexeme take over a concept.
    fn change(
        &mut self,
        concept: &ConceptId,
        now: Moment,
        (old, new): (Option<LexemeId>, LexemeId),
        successor: Successor,
    ) {
        self.owner.insert(concept.clone(), new);
        self.changes.push(LexicalChange {
            concept: concept.clone(),
            epoch: now.epoch,
            date_bp: now.date_bp,
            old,
            new,
            successor,
        });
    }

    /// The words borrowed in an epoch. Returns their concepts.
    fn borrow(&mut self, now: Moment) -> BTreeSet<ConceptId> {
        let mut borrowed = BTreeSet::new();
        let around = self.around;
        for exposure in around.contacts.iter().filter(|c| c.epoch == now.epoch) {
            let ground = loans::Ground {
                parent: self.parent,
                protected: &self.protected,
                owner: &self.owner,
                met: around.met,
                epoch: now.epoch,
                date_bp: now.date_bp,
            };
            let (used, next) = (&mut self.used, &mut self.next);
            let loans = loans::draw(
                self.seed, self.cat, self.span, &ground, exposure, used, next,
            );
            for c in &loans {
                self.owner.insert(c.concept.clone(), c.new);
                borrowed.insert(c.concept.clone());
            }
            self.changes.extend(loans);
        }
        borrowed
    }

    /// Words for what is new to the speakers and nobody lent them a word
    /// for. Returns the concepts.
    fn meet(&mut self, now: Moment) -> BTreeSet<ConceptId> {
        let (cat, around) = (self.cat, self.around);
        let new = around.met.iter().filter(|c| !self.owner.contains_key(*c));
        let new: Vec<&ConceptId> = new.collect();
        let mut named = BTreeSet::new();
        for concept in new.into_iter().filter_map(|c| cat.lexicon.concept(c)) {
            if self.name(concept, now) {
                named.insert(concept.id.clone());
            }
        }
        named
    }

    /// Finds a word for something that had none. Says whether there is one.
    fn name(&mut self, concept: &'a Concept, now: Moment) -> bool {
        let mut rng = self.stream(&format!("met/{}", concept.id));
        let old = |c: &ConceptId| Some(self.parent.lexicon.for_concept(&c.0)?.id);
        let made = self.shop.options(concept, &old, &self.used);
        let like: Vec<&ConceptId> = self
            .sources(&concept.id)
            .filter(|c| self.owner.get(*c).is_some_and(|&id| !self.is_full(id)))
            .collect();
        let way = self.way(&mut rng, !like.is_empty(), !made.is_empty());
        let successor = match (way, rng.choose(&like), rng.choose(&made)) {
            (1, Some(&from), _) => Successor::Extension { from: from.clone() },
            (2, _, Some((built, source))) => Successor::Coined {
                source: source.clone(),
                built: built.clone(),
            },
            _ => Successor::NewWord {
                source: self
                    .shop
                    .maker
                    .root(concept.frequency, &mut rng, &self.used),
            },
        };
        let Some(new) = self.enter(&successor) else {
            return false;
        };
        self.change(&concept.id, now, (None, new), successor);
        true
    }

    /// Lets a 'we' that takes in the one spoken to come up beside the other,
    /// or fall out of use. Says whether it did.
    fn inclusive(&mut self, now: Moment, rng: &mut Stream) -> bool {
        let data = &self.cat.lexical_change.inclusive;
        let within = |p: Probability| p.scaled(u64::from(now.years), 1000);
        let concept = ConceptId(INCLUSIVE.to_owned());
        let Some(&lexeme) = self.owner.get(&concept) else {
            let arises = rng.chance(within(data.arises_per_millennium));
            let known = self.cat.lexicon.concept(&concept);
            let named = known.filter(|_| arises).is_some_and(|c| self.name(c, now));
            // It has a paradigm from now on, as the other pronouns have.
            self.protected
                .extend(self.owner.get(&concept).filter(|_| named));
            return named;
        };
        if !rng.chance(within(data.lost_per_millennium)) {
            return false;
        }
        self.owner.remove(&concept);
        self.losses.push(WordLoss {
            concept,
            epoch: now.epoch,
            date_bp: now.date_bp,
            lexeme,
        });
        true
    }

    /// Lets the word for a concept give way to another, if it is its time.
    fn replace(&mut self, concept: &'a Concept, now: Moment, rng: &mut Stream, kept: bool) {
        let data = &self.cat.lexical_change;
        let Some(&old) = self.owner.get(&concept.id) else {
            return;
        };
        if self.protected.contains(&old) || data.protected_fields.contains(&concept.field) {
            return;
        }
        // Relatives that share a term change it together, at the rate of
        // the first of them.
        let is_kin = self.kin.contains(&concept.id);
        let mut relatives: Vec<ConceptId> = Vec::new();
        if is_kin {
            let sharing = self.concepts_of(old).filter(|c| self.kin.contains(c));
            relatives.extend(sharing.cloned());
        }
        let place = |c: &ConceptId| self.cat.lexicon.concepts.iter().position(|x| x.id == *c);
        relatives.sort_by_key(place);
        if relatives.first().is_some_and(|c| *c != concept.id) {
            return;
        }
        let rate = data.replacement_per_millennium[usize::from(concept.stability.clamp(1, 5) - 1)];
        if !rng.chance(rate.scaled(u64::from(now.years), 1000)) || kept {
            return;
        }
        let Some(successor) = self.successor(concept, (old, is_kin), now.epoch, rng) else {
            return;
        };
        let new = self.enter(&successor).unwrap_or(old);
        let from = match &successor {
            Successor::Extension { from } => from.clone(),
            _ => concept.id.clone(),
        };
        self.change(&concept.id, now, (Some(old), new), successor);
        for c in relatives.iter().skip(1) {
            let from = from.clone();
            self.change(c, now, (Some(old), new), Successor::Extension { from });
        }
    }

    /// What the word `old` for a concept gives way to.
    fn successor(
        &self,
        concept: &'a Concept,
        (old, is_kin): (LexemeId, bool),
        epoch: u32,
        rng: &mut Stream,
    ) -> Option<Successor> {
        // Only a concept with a word of its own lends it. A word does not
        // give way to one that was made of it: 'cloud' to a 'fog' that is
        // 'earth cloud'.
        let lends = |c: &&ConceptId| {
            let new = self.owner.get(*c).filter(|o| **o != old);
            let taken = |id| self.concepts_of(id).any(|c| self.kin.contains(c));
            new.is_some_and(|&id| {
                (!is_kin || !taken(id)) && !self.is_full(id) && !self.made_from(id, old)
            })
        };
        let partners: Vec<&ConceptId> = self.sources(&concept.id).filter(lends).collect();
        let part = |c: &ConceptId| {
            let l = self.parent.lexicon.for_concept(&c.0)?;
            (l.id != old && !self.made_from(l.id, old)).then_some(l.id)
        };
        let made = self.shop.options(concept, &part, &self.used);
        Some(
            match self.way(rng, !partners.is_empty(), !made.is_empty()) {
                1 => Successor::Extension {
                    from: (*rng.choose(&partners)?).clone(),
                },
                2 => {
                    let (built, source) = rng.choose(&made).cloned()?;
                    Successor::Coined { source, built }
                }
                _ => {
                    let mut rng = self.stream(&format!("new/{}/{epoch}", concept.id));
                    let maker = &self.shop.maker;
                    Successor::NewWord {
                        source: maker.root(concept.frequency, &mut rng, &self.used),
                    }
                }
            },
        )
    }

    /// Lets go of words for what the speakers have left behind.
    fn forget(&mut self, now: Moment, rng: &mut Stream) {
        for (concept, rate) in self.around.left {
            let forgotten = rng.chance(rate.scaled(u64::from(now.years), 1000));
            let known = self.owner.get(concept);
            let known = known.filter(|l| !self.protected.contains(l));
            if let Some(&lexeme) = known.filter(|_| forgotten) {
                self.owner.remove(concept);
                self.losses.push(WordLoss {
                    concept: concept.clone(),
                    epoch: now.epoch,
                    date_bp: now.date_bp,
                    lexeme,
                });
            }
        }
    }
}

/// Draws the replacements of a branch, epoch by epoch, in concept-list
/// order, each with the chance its length gives. The words of sample
/// paradigms and of protected fields are kept, and so is the word for 'not'
/// where it is a particle of the grammar. The words borrowed in an epoch come
/// first; they last it out. Then, as the branch begins, come words for what is
/// new to its speakers.
#[must_use]
pub fn draw(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    span: &Span,
    around: &Surroundings<'_>,
) -> (Vec<LexicalChange>, Vec<WordLoss>) {
    let mut rng = Stream::new(seed, &format!("{}/lexicon/change", span.id));
    let mut loss_rng = Stream::new(seed, &format!("{}/lexicon/losses", span.id));
    let mut we_rng = Stream::new(seed, &format!("{}/lexicon/inclusive", span.id));
    let mut settled = false;
    let built = parent.lexicon.lexemes.iter();
    let built = built.filter_map(|l| Some((l.id, l.built.as_ref()?.parts)));
    let mut d = Draw {
        seed,
        cat,
        parent,
        span,
        around,
        shop: Workshop::of(cat, parent, &span.parent),
        protected: protected_lexemes(parent),
        kin: cat.lexicon.kin(),
        used: parent.lexicon.forms_in_use(),
        owner: parent.lexicon.owners(),
        made_of: built.collect(),
        next: span.first_id,
        changes: Vec::new(),
        losses: Vec::new(),
    };
    for (epoch, &Epoch { start_bp, years }) in (1..).zip(&span.epochs) {
        let now = Moment {
            epoch,
            date_bp: start_bp,
            years,
        };
        let mut young = d.borrow(now);
        if epoch == 1 {
            young.extend(d.meet(now));
        }
        for concept in &cat.lexicon.concepts {
            d.replace(concept, now, &mut rng, young.contains(&concept.id));
        }
        d.forget(now, &mut loss_rng);
        // Once on a branch: what has just come is not lost again.
        settled = settled || d.inclusive(now, &mut we_rng);
    }
    (d.changes, d.losses)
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
        let o = outcome(&parent, &changes, &[]);
        let ids = |v: &[u32]| v.iter().map(|&i| LexemeId(i)).collect::<Vec<_>>();
        assert_eq!(o.order, ids(&[0, 10, 1, 11, 2]));
        assert_eq!(o.survivors().collect::<Vec<_>>(), ids(&[0, 10, 2]));
        assert_eq!(o.concepts[&LexemeId(2)].len(), 2);
        assert!(o.alive(LexemeId(1), 0) && !o.alive(LexemeId(1), 1));
        assert!(!o.alive(LexemeId(11), 0) && o.alive(LexemeId(11), 2) && !o.alive(LexemeId(11), 3));
    }

    /// A lexeme goes when its last concept does, by whatever way.
    #[test]
    fn a_loss_comes_after_the_changes_of_its_epoch() {
        let parent = Lexicon {
            lexemes: vec![lexeme(0, &["sea", "lake"]), lexeme(1, &["shore"])],
            colour_stage: String::new(),
            kinship: BTreeMap::new(),
        };
        let loss = |concept: &str, epoch: u32, id: u32| WordLoss {
            concept: ConceptId(concept.to_owned()),
            epoch,
            date_bp: 0,
            lexeme: LexemeId(id),
        };
        let changes = [
            change("shore", 2, 1, 10, false),
            change("lake", 3, 0, 11, false),
        ];
        let losses = [loss("sea", 1, 0), loss("shore", 2, 10)];
        let o = outcome(&parent, &changes, &losses);
        assert_eq!(o.died[&LexemeId(0)], 3);
        assert_eq!(o.died[&LexemeId(1)], 2);
        assert_eq!(o.died[&LexemeId(10)], 2);
        assert_eq!(o.survivors().collect::<Vec<_>>(), [LexemeId(11)]);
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
        let parent = &crate::proto_language(Seed(7), &cat);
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
            let none = BTreeSet::new();
            let around = Surroundings {
                contacts: &[],
                met: &none,
                left: &BTreeMap::new(),
            };
            for c in draw(Seed(s), &cat, parent, &span, &around).0 {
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
