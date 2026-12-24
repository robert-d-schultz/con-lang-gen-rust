//! Grammatical change on a branch (DESIGN.md "M4 as built"): rival settings of
//! the syntactic levers, the grammar's answers to erosion, new markers made
//! from words, and analogical levelling.
//!
//! This module draws the events; [`super::state`] applies them. An event
//! holds everything that was drawn, so the log alone can be replayed.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{Cline, GrammarChangeData, Pronoun as AgreementPronoun};
use super::lexical::{LexicalChange, WordLoss};
use super::loans::Exposure;
use super::state::State;
use crate::data::Catalogue;
use crate::grammar::catalogue::{BasicOrder, Category, Gram, Host, PolarQuestion};
use crate::grammar::construction::{Classifier, Construction, Linker, Pattern, PatternData};
use crate::grammar::{Lever, Niche, PARADIGM_CONCEPTS, Placement, SoundPair, Source, StemPlace};
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::{LexemeId, Lexicon};
use crate::phonology::harmony::Side;
use crate::phonology::segment::Segment;
use crate::phonology::word::Word;
use crate::rng::{Probability, Stream};

/// How many example forms an event keeps.
const EXAMPLES: usize = 3;

/// A new exponent of a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Innovation {
    pub gram: Gram,
    /// The word it comes from; `None` for a value left unmarked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// The word's form at the time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<Word>,
}

/// A sample paradigm that starts on the branch, for a word class that did
/// not inflect before.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NewParadigm {
    pub lexeme: LexemeId,
    pub gloss: String,
}

/// What happened to the grammar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GrammarEvent {
    /// A setting opposite to a lever's own arose in a niche.
    RivalArose {
        lever: Lever,
        niche: Niche,
        share: u8,
    },
    /// The rival gained ground.
    RivalSpread { lever: Lever, share: u8 },
    /// The rival went out of use.
    RivalFaded { lever: Lever },
    /// The rival became the rule in its niche, and only there.
    RivalSettled { lever: Lever },
    /// The rival replaced the lever's setting.
    RivalWon {
        lever: Lever,
        /// Where the old setting survives.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        relic: Option<Niche>,
        /// The basic order before and after, for a lever of the clause.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        orders: Option<(BasicOrder, BasicOrder)>,
    },
    /// An exception gave way to the lever's main setting.
    RelicLost { lever: Lever, niche: Niche },
    /// Two values of a category became one.
    ValuesMerged {
        category: Category,
        kept: Gram,
        lost: Gram,
        /// The name of the merged value: usually `kept`.
        into: Gram,
    },
    /// A category lost its last contrast.
    CategoryLost { category: Category },
    /// Words became markers of a category's values: a new category, a new
    /// value of an old one, or a new marker for a value whose own had worn
    /// away.
    Grammaticalized {
        category: Category,
        host: Host,
        innovations: Vec<Innovation>,
        placement: Placement,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        paradigms: Vec<NewParadigm>,
    },
    /// A category's particles became affixes.
    Bound { category: Category },
    /// An irregular paradigm was remade from its citation form and the
    /// usual affixes.
    Levelled { lexeme: LexemeId },
    /// An affix had worn away, but its effect on the stem was left and came
    /// to express the value.
    StemChanged {
        category: Category,
        gram: Gram,
        /// The inflection class whose affix it was, if not the main one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        class: Option<u8>,
        place: StemPlace,
        pairs: Vec<SoundPair>,
    },
    /// A word took a stem from another word for one of its values.
    SuppletionArose {
        lexeme: LexemeId,
        from: Source,
        host: Host,
        category: Category,
        gram: Gram,
        /// The stem at the time.
        stem: Word,
        /// The word's sample paradigm, if it had none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paradigm: Option<NewParadigm>,
    },
    /// A word gave up its stems of another origin.
    SuppletionLost { lexeme: LexemeId },
    /// The words of an inflection class went over to the main one, all but
    /// those kept.
    ClassEmptied { class: u8, kept: Vec<LexemeId> },
    /// The two sets of vowels could no longer be told apart in every word, so
    /// harmony stopped being a rule. Affixes in two shapes keep them, and
    /// each word the one it had.
    HarmonyLost {
        /// The law (counted from 1) after which stems no longer showed their
        /// set, where the words alone tell.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<usize>,
    },
    /// Affixes in two shapes, left by a harmony that had gone, kept only one.
    AffixesLevelled { kept: Side },
    /// A word became the particle of polar questions.
    QuestionParticle {
        source: Source,
        /// Whether it ends the clause.
        last: bool,
    },
    /// A construction came to follow another pattern. None before for one
    /// that the language had no forms for, and none after for one it has
    /// none for any more.
    PatternChanged {
        construction: Construction,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Pattern>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Pattern>,
    },
    /// Another word came to introduce a kind of clause, or one did for the
    /// first time, or none does any more.
    LinkerChanged {
        linker: Linker,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<ConceptId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<ConceptId>,
    },
    /// A word came to be used as a classifier. The first of a language is the
    /// one that counts everything.
    ClassifierArose { classifier: Classifier },
    /// A classifier went out of use, and another counts what it counted.
    ClassifierLost { concept: ConceptId },
}

/// Why it happened, as far as the grammar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// No cause but the language's own drift.
    Drift,
    /// The new setting suits the order of verb and object better.
    Harmony,
    /// Case no longer told subject from object.
    CaseLoss,
    /// Sound change had made the forms alike.
    Erosion,
    /// The regular forms of other words were the model.
    Analogy,
    /// The forms it needed had come into the language, or had gone.
    Forms,
}

/// An inflected form before and after an event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FormChange {
    pub lexeme: LexemeId,
    /// The values of the form after the event.
    pub grams: Vec<Gram>,
    pub before: Vec<Word>,
    pub after: Vec<Word>,
}

/// One grammatical event as it happened on a branch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GrammarChange {
    /// The epoch it belongs to, counted from 1. Within an epoch, the
    /// grammar changes after the sounds have.
    pub epoch: u32,
    /// The start of that epoch, in years before the present.
    pub date_bp: u32,
    pub cause: Cause,
    /// The neighbour, by node id, whose language had the same setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neighbour: Option<String>,
    pub event: GrammarEvent,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<FormChange>,
}

/// The epoch being drawn, and the words in use in it.
pub(super) struct Moment<'a> {
    pub epoch: u32,
    pub date_bp: u32,
    pub years: u32,
    /// Which lexeme expresses each concept.
    pub words: BTreeMap<ConceptId, LexemeId>,
    /// The lexemes that last to the end of the branch.
    pub survivors: &'a BTreeSet<LexemeId>,
    /// The peoples in contact with this one by then.
    pub neighbours: Vec<&'a Exposure>,
    /// How fast inflection is simplified, in percent of the usual.
    pub pace: u32,
}

/// Which lexeme expresses each concept in an epoch.
pub(crate) fn words_in(
    parent: &Lexicon,
    (changes, losses): (&[LexicalChange], &[WordLoss]),
    epoch: u32,
) -> BTreeMap<ConceptId, LexemeId> {
    let mut out: BTreeMap<ConceptId, LexemeId> = parent
        .lexemes
        .iter()
        .flat_map(|l| l.concepts.iter().map(|c| (c.clone(), l.id)))
        .collect();
    for c in changes.iter().filter(|c| c.epoch <= epoch) {
        debug_assert!(c.successor.source().is_none() || Some(c.new) != c.old);
        out.insert(c.concept.clone(), c.new);
    }
    for l in losses.iter().filter(|l| l.epoch <= epoch) {
        out.remove(&l.concept);
    }
    out
}

struct Draw<'a, 'b, 'c> {
    cat: &'a Catalogue,
    data: &'a GrammarChangeData,
    now: &'a Moment<'a>,
    state: &'b mut State<'c>,
    rng: &'b mut Stream,
    log: &'b mut Vec<GrammarChange>,
}

/// Draws one epoch's grammatical events, applying and logging each.
pub(super) fn run_epoch(
    cat: &Catalogue,
    now: &Moment<'_>,
    state: &mut State<'_>,
    rng: &mut Stream,
    log: &mut Vec<GrammarChange>,
) {
    let mut d = Draw {
        cat,
        data: &cat.grammar_change,
        now,
        state,
        rng,
        log,
    };
    d.stem_changes();
    d.erosion();
    d.disuse();
    d.abandonment();
    d.genders();
    d.classes();
    d.levelling();
    d.suppletion();
    d.harmony();
    d.binding();
    d.new_values();
    d.question_particle();
    d.drift();
    d.linkers();
    d.patterns();
    d.classifiers();
}

impl<'a> Draw<'a, '_, '_> {
    /// Whether something with this chance per millennium happens in the
    /// epoch.
    fn happens(&mut self, per_millennium: Probability) -> bool {
        self.rng
            .chance(per_millennium.scaled(u64::from(self.now.years), 1000))
    }

    /// The same for something that makes inflection simpler, which depends on
    /// whom the people has dealings with.
    fn simplifies(&mut self, per_millennium: Probability) -> bool {
        self.happens(per_millennium.scaled(u64::from(self.now.pace), 100))
    }

    fn enact(&mut self, cause: Cause, event: GrammarEvent) {
        let before = match event {
            GrammarEvent::Grammaticalized { .. }
            | GrammarEvent::Bound { .. }
            | GrammarEvent::AffixesLevelled { .. }
            | GrammarEvent::SuppletionArose { .. }
            | GrammarEvent::SuppletionLost { .. }
            | GrammarEvent::ClassEmptied { .. }
            | GrammarEvent::Levelled { .. } => Some(self.state.clone()),
            _ => None,
        };
        self.state.enact(&event);
        let examples = match &event {
            GrammarEvent::StemChanged {
                category,
                gram,
                pairs,
                ..
            } => {
                let mut all = contrasts(self.state, *category, gram);
                all.retain(|c| shows_change(c, pairs));
                all.truncate(EXAMPLES);
                all
            }
            _ => before.map_or_else(Vec::new, |b| examples(&b, self.state, &event)),
        };
        self.log.push(GrammarChange {
            epoch: self.now.epoch,
            date_bp: self.now.date_bp,
            cause,
            neighbour: None,
            event,
            examples,
        });
    }

    /// The categories the language has now.
    fn categories(&self) -> Vec<Category> {
        let systems = &self.state.morphology.categories;
        systems.iter().map(|s| s.category).collect()
    }

    /// Affixes that wore away but left their mark on the stem.
    fn stem_changes(&mut self) {
        for e in self.state.worn_away() {
            let Some((place, pairs)) = self.state.stem_change(e) else {
                continue;
            };
            let info = &self.state.exponents[e].info;
            let (Some(&category), Some(gram)) = (info.categories.first(), info.grams.first())
            else {
                continue;
            };
            // The sample paradigms must bear it out.
            let all = contrasts(self.state, category, gram);
            let clear = all.iter().filter(|c| shows_change(c, &pairs)).count();
            if clear == 0 || clear * 2 < all.len() {
                continue;
            }
            let event = GrammarEvent::StemChanged {
                category,
                gram: gram.clone(),
                class: info.class,
                place,
                pairs,
            };
            self.enact(Cause::Erosion, event);
        }
    }

    fn erosion(&mut self) {
        for category in self.categories() {
            let Some(values) = self.state.system(category).map(|s| s.values.clone()) else {
                continue;
            };
            if category.is_agreement() || values.len() < 3 {
                // Persons often share a form, and two values are all the
                // contrast there is: only when all fall together is
                // anything lost.
                let all = values
                    .windows(2)
                    .all(|w| self.state.alike(category, &w[0], &w[1]));
                if values.len() > 1
                    && all
                    && self.happens(self.data.erosion.respond_per_millennium)
                    && !self.renews(category, &values[1..])
                {
                    self.enact(Cause::Erosion, GrammarEvent::CategoryLost { category });
                }
                continue;
            }
            for (i, kept) in values.iter().enumerate() {
                for lost in &values[i + 1..] {
                    // Forms outside the finite verb are not each other.
                    if category == Category::Form && i > 0 {
                        continue;
                    }
                    // Genders that some agreement still tells apart are two.
                    let told = category.agreeing().filter(|c| c == &Category::VerbGender);
                    if told.is_some_and(|c| {
                        self.state.system(c).is_some() && !self.state.alike(c, kept, lost)
                    }) {
                        continue;
                    }
                    // An earlier answer may have removed either value.
                    if !self.state.alike(category, kept, lost)
                        || !self.happens(self.data.erosion.respond_per_millennium)
                        || self.renews(category, std::slice::from_ref(lost))
                    {
                        continue;
                    }
                    self.merge(Cause::Erosion, category, kept, lost);
                }
            }
        }
    }

    fn merge(&mut self, cause: Cause, category: Category, kept: &Gram, lost: &Gram) {
        // The two core cases merge into a common case.
        let core = ["ACC", "ERG"].contains(&lost.0.as_str());
        let cases = matches!(category, Category::Case | Category::PronounCase);
        let sexes = ["M", "F"];
        let into = if cases && core {
            Gram("CMN".to_owned())
        } else if category == Category::Gender
            && [kept, lost].iter().all(|g| sexes.contains(&g.0.as_str()))
        {
            Gram("C".to_owned())
        } else {
            kept.clone()
        };
        self.enact(
            cause,
            GrammarEvent::ValuesMerged {
                category,
                kept: kept.clone(),
                lost: lost.clone(),
                into,
            },
        );
        if self
            .state
            .system(category)
            .is_some_and(|s| s.values.len() < 2)
        {
            self.enact(cause, GrammarEvent::CategoryLost { category });
        }
    }

    /// Draws whether a value that has lost its form gets a new marker, and
    /// gives it one.
    fn renews(&mut self, category: Category, lost: &[Gram]) -> bool {
        if self.state.fused(category) {
            return false;
        }
        let paths: Vec<(&Cline, Source)> = self
            .paths()
            .into_iter()
            .filter(|(c, _)| c.category == category && lost.contains(&c.gram) && !c.affix)
            .collect();
        let e = &self.data.erosion;
        if paths.is_empty() || self.rng.weighted_index(&[e.renew, e.merge]) != Some(0) {
            return false;
        }
        let Some((cline, source)) = self.rng.choose_weighted(&paths, |(c, _)| c.weight).cloned()
        else {
            return false;
        };
        self.grammaticalize(Cause::Erosion, cline, source);
        true
    }

    fn disuse(&mut self) {
        for d in &self.data.disuse {
            let system = self
                .state
                .morphology
                .categories
                .iter()
                .find(|s| s.values.contains(&d.gram));
            let Some((category, values)) = system.map(|s| (s.category, s.values.clone())) else {
                continue;
            };
            let Some(at) = values.iter().position(|v| *v == d.gram).filter(|&i| i > 0) else {
                continue;
            };
            if !self.simplifies(d.per_millennium) {
                continue;
            }
            if values.len() == 2 {
                self.enact(Cause::Drift, GrammarEvent::CategoryLost { category });
            } else {
                // The next larger number takes over; elsewhere, the
                // unmarked value.
                let kept = if category == Category::Number {
                    values.get(at + 1).unwrap_or(&values[0])
                } else {
                    &values[0]
                };
                self.merge(Cause::Drift, category, &kept.clone(), &d.gram);
            }
        }
    }

    /// Whole categories fall out of use, the rarer among languages the
    /// sooner.
    fn abandonment(&mut self) {
        let rate = self.data.grammaticalization.lost_category_per_millennium;
        for n in &self.data.neglect {
            if self.state.system(n.category).is_some() && self.simplifies(n.per_millennium) {
                let category = n.category;
                self.enact(Cause::Drift, GrammarEvent::CategoryLost { category });
            }
        }
        for c in self.cat.grammar.all_categories() {
            let without = Probability::from_ppm(Probability::SCALE - c.p.ppm());
            let rate = rate.and(without);
            if self.state.system(c.name).is_some() && self.simplifies(rate) {
                let category = c.name;
                self.enact(Cause::Drift, GrammarEvent::CategoryLost { category });
            }
        }
    }

    /// Two genders of three or more become one.
    fn genders(&mut self) {
        let Some(values) = (self.state.system(Category::Gender)).map(|s| s.values.clone()) else {
            return;
        };
        if values.len() < 3 || !self.simplifies(self.data.gender.merge_per_millennium) {
            return;
        }
        let kept = self.rng.index(values.len() - 1);
        let lost = kept + 1 + self.rng.index(values.len() - 1 - kept);
        self.merge(Cause::Drift, Category::Gender, &values[kept], &values[lost]);
    }

    /// The words of the lesser inflection classes go over to the main one,
    /// at once if no affix tells the classes apart any more.
    fn classes(&mut self) {
        let classes: Vec<u8> = self.state.morphology.classes.iter().map(|c| c.id).collect();
        for class in classes {
            let idle = self.state.class_is_idle(class);
            let d = self.data.classes;
            if !idle && !self.simplifies(d.empty_per_millennium) {
                continue;
            }
            let mut members: Vec<(u8, LexemeId)> = self
                .state
                .classes
                .iter()
                .filter(|(id, c)| **c == class && self.now.survivors.contains(id))
                .map(|(id, _)| (self.frequency(*id), *id))
                .collect();
            members.sort_unstable();
            let few = members.len() <= d.most_survivors;
            let some = self.rng.chance(d.survivors);
            let kept: BTreeSet<LexemeId> = if idle || few || !some {
                BTreeSet::new()
            } else {
                let n = 1 + self.rng.index(d.most_survivors);
                members.iter().take(n).map(|(_, id)| *id).collect()
            };
            let cause = if idle { Cause::Erosion } else { Cause::Analogy };
            let kept = kept.into_iter().collect();
            self.enact(cause, GrammarEvent::ClassEmptied { class, kept });
        }
    }

    /// The frequency class of a word, 1 the most frequent.
    fn frequency(&self, lexeme: LexemeId) -> u8 {
        let words = self.now.words.iter().filter(|(_, l)| **l == lexeme);
        words
            .filter_map(|(c, _)| self.cat.lexicon.concept(c))
            .map(|c| c.frequency)
            .min()
            .unwrap_or(1)
            .clamp(1, 5)
    }

    /// A word takes a form from the paradigm of another, or gives up such a
    /// form.
    fn suppletion(&mut self) {
        let have: BTreeSet<LexemeId> = (self.state.suppletive.iter())
            .map(|(s, _)| s.lexeme)
            .collect();
        for &lexeme in &have {
            let class = usize::from(self.frequency(lexeme) - 1);
            let levelling = &self.data.levelling;
            let percent = u64::from(levelling.suppletion_percent);
            if self.simplifies(levelling.per_millennium[class].scaled(percent, 100)) {
                self.enact(Cause::Analogy, GrammarEvent::SuppletionLost { lexeme });
            }
        }
        if !self.has_affixes() || !self.happens(self.data.suppletion.arise_per_millennium) {
            return;
        }
        let mut options = Vec::new();
        for p in &self.data.suppletion.pairs {
            let Some(&lexeme) = self.now.words.get(&p.word) else {
                continue;
            };
            if have.contains(&lexeme) || !self.now.survivors.contains(&lexeme) {
                continue;
            }
            let mut data = self.cat.grammar.suppletion.iter();
            let Some(d) = data.find(|d| d.concepts.contains(&p.word)) else {
                continue;
            };
            let marked = |c: Category, g: &Gram| {
                let system = self.state.system(c).filter(|s| s.host == d.host);
                system.is_some_and(|s| s.values.iter().skip(1).any(|v| v == g))
            };
            for from in &p.from {
                let Some(&source) = self.now.words.get(from).filter(|l| **l != lexeme) else {
                    continue;
                };
                if self.state.sides_with(source, lexeme) {
                    let values = d.values.iter().filter(|(c, g)| marked(*c, g));
                    options.extend(
                        values.map(|(c, g)| (d.host, lexeme, &p.word, source, from, *c, g)),
                    );
                }
            }
        }
        let Some(&(host, lexeme, word, source, from, category, gram)) = self.rng.choose(&options)
        else {
            return;
        };
        let from = Source {
            lexeme: source,
            concept: from.clone(),
        };
        let shown = self.state.shown_lexemes().contains(&lexeme);
        let gloss = self.cat.lexicon.concept(word).map(|c| c.short_gloss());
        let paradigm = gloss.filter(|_| !shown).map(|gloss| NewParadigm {
            lexeme,
            gloss: gloss.to_owned(),
        });
        if let Some(stem) = self.word(&from) {
            let event = GrammarEvent::SuppletionArose {
                lexeme,
                from,
                host,
                category,
                gram: gram.clone(),
                stem,
                paradigm,
            };
            self.enact(Cause::Drift, event);
        }
    }

    fn levelling(&mut self) {
        let irregular = self.state.irregular();
        let lexemes: Vec<LexemeId> = self
            .state
            .paradigms
            .iter()
            .zip(irregular)
            .filter(|(_, irregular)| *irregular)
            .map(|(p, _)| p.lexeme)
            .collect();
        for lexeme in lexemes {
            let class = usize::from(self.frequency(lexeme) - 1);
            if self.happens(self.data.levelling.per_millennium[class]) {
                self.enact(Cause::Analogy, GrammarEvent::Levelled { lexeme });
            }
        }
    }

    /// Affixes in two shapes are levelled to one, once the stems do not show
    /// which to use. The shape of the larger class of words is the likelier
    /// to win.
    fn harmony(&mut self) {
        if !self.state.alternates() || self.state.harmony().is_some() {
            return;
        }
        if self.happens(self.data.harmony.level_per_millennium) {
            let weights = self.state.class_sizes();
            let kept = match self.rng.weighted_index(&weights) {
                Some(1) => Side::Second,
                _ => Side::First,
            };
            self.enact(Cause::Analogy, GrammarEvent::AffixesLevelled { kept });
        }
    }

    fn binding(&mut self) {
        for category in self.categories() {
            let state = &self.state;
            let any = state.exponents_of(category).any(|e| {
                let e = &state.exponents[e];
                e.info.placement.is_particle() && !e.units.is_empty()
            });
            let g = &self.data.grammaticalization;
            let rate = if self.has_affixes() {
                g.bind_per_millennium
            } else {
                g.bind_isolating_per_millennium
            };
            if any && self.happens(rate) {
                self.enact(Cause::Drift, GrammarEvent::Bound { category });
            }
        }
    }

    fn has_affixes(&self) -> bool {
        self.state
            .exponents
            .iter()
            .any(|e| e.live && !e.units.is_empty() && !e.info.placement.is_particle())
    }

    /// Every cline open to the language with a word for it: the word is in
    /// use, and marks nothing else already.
    fn paths(&self) -> Vec<(&'a Cline, Source)> {
        let taken: BTreeSet<LexemeId> = self
            .state
            .exponents
            .iter()
            .filter(|e| e.live)
            .filter_map(|e| e.info.source.as_ref().map(|s| s.lexeme))
            .collect();
        let data: &'a GrammarChangeData = self.data;
        data.clines
            .iter()
            .flat_map(|c| c.sources.iter().map(move |s| (c, s)))
            .filter_map(|(c, concept)| {
                let lexeme = *self.now.words.get(concept)?;
                let concept = concept.clone();
                (!taken.contains(&lexeme)).then_some((c, Source { lexeme, concept }))
            })
            .collect()
    }

    /// Whether a value could join the values a category has: the result
    /// must be part of a system in the catalogue, and a new category must be
    /// a whole one.
    fn fits(&self, category: Category, gram: &Gram) -> Option<Vec<Gram>> {
        let systems = &self
            .cat
            .grammar
            .all_categories()
            .find(|c| c.name == category)?
            .systems;
        match self.state.system(category) {
            None => systems
                .iter()
                .find(|s| s.values.len() == 2 && s.values.get(1) == Some(gram))
                .map(|s| s.values.clone()),
            Some(old) => {
                let core = |g: &Gram| category == Category::Case && g.0 == "CMN";
                let fits = !old.values.contains(gram)
                    // A common case that split again would be a new
                    // category, not a new value.
                    && !(gram.0 == "ACC" && old.values.iter().any(core))
                    && systems.iter().any(|s| {
                        s.values.contains(gram)
                            && old.values.iter().all(|g| core(g) || s.values.contains(g))
                    });
                fits.then(|| vec![gram.clone()])
            }
        }
    }

    fn new_values(&mut self) {
        let g = &self.data.grammaticalization;
        for c in self.cat.grammar.all_categories() {
            let is_new = self.state.system(c.name).is_none();
            let rate = if is_new {
                g.new_category_per_millennium.and(c.p)
            } else {
                g.new_value_per_millennium
            };
            if self.state.fused(c.name) || !self.happens(rate) {
                continue;
            }
            if c.name == Category::Agreement {
                if is_new {
                    self.person_marking(Category::Agreement);
                }
                continue;
            }
            if c.name == Category::Possessor {
                if is_new {
                    self.person_marking(Category::Possessor);
                }
                continue;
            }
            let affixes = self.has_affixes();
            let paths: Vec<(&Cline, Source)> = self
                .paths()
                .into_iter()
                .filter(|(x, _)| x.category == c.name && (affixes || !x.affix))
                .filter(|(x, _)| self.fits(c.name, &x.gram).is_some())
                .collect();
            let choice = self.rng.choose_weighted(&paths, |(x, _)| x.weight).cloned();
            if let Some((cline, source)) = choice {
                self.grammaticalize(Cause::Drift, cline, source);
            }
        }
    }

    /// The form of a source word as it stands.
    fn word(&self, source: &Source) -> Option<Word> {
        self.state.loose_word(source.lexeme)
    }

    fn grammaticalize(&mut self, cause: Cause, cline: &Cline, source: Source) {
        let category = cline.category;
        let Some(host) = self.host(category) else {
            return;
        };
        let syntax = &self.state.syntax;
        let after = match category {
            Category::Case => syntax.is(Lever::Postpositions),
            Category::Negation => !syntax.is(Lever::NegationBeforeVerb),
            // What was a verb or determiner stands where heads do.
            _ => syntax.order().is_ov(),
        };
        let placement = placement(cline.affix, after);
        // A new category's other value goes unmarked.
        let unmarked = if self.state.system(category).is_none() {
            let values = self.fits(category, &cline.gram);
            values.and_then(|v| v.first().cloned())
        } else {
            None
        };
        let word = self.word(&source);
        let innovations = unmarked
            .into_iter()
            .map(|gram| Innovation {
                gram,
                source: None,
                word: None,
            })
            .chain([Innovation {
                gram: cline.gram.clone(),
                source: Some(source),
                word,
            }])
            .collect::<Vec<Innovation>>();
        // A marker of case joins pronouns as it joins nouns, unless they
        // have such a case still.
        let of_pronouns = (category == Category::Case).then(|| {
            let system = self.state.system(Category::PronounCase);
            let has = |g: &Gram| system.is_some_and(|s| s.values.contains(g));
            let bare = |i: &&Innovation| system.is_none() || i.source.is_some();
            // Pronouns that have lost their cases get none back one by one.
            let whole = system.is_some() || innovations.iter().any(|i| i.source.is_none());
            let new = innovations.iter().filter(|i| whole && !has(&i.gram));
            new.filter(bare).cloned().collect::<Vec<_>>()
        });
        self.introduce(cause, category, host, innovations, placement);
        if let Some(new) = of_pronouns.filter(|n| n.iter().any(|i| i.source.is_some())) {
            let category = Category::PronounCase;
            self.introduce(cause, category, Host::Pronoun, new, placement);
        }
    }

    fn introduce(
        &mut self,
        cause: Cause,
        category: Category,
        host: Host,
        innovations: Vec<Innovation>,
        placement: Placement,
    ) {
        let paradigms = if self.state.paradigms.iter().any(|p| p.host == host) {
            Vec::new()
        } else {
            self.sample_paradigms(host)
        };
        self.enact(
            cause,
            GrammarEvent::Grammaticalized {
                category,
                host,
                innovations,
                placement,
                paradigms,
            },
        );
    }

    fn host(&self, category: Category) -> Option<Host> {
        let mut categories = self.cat.grammar.all_categories();
        categories.find(|c| c.name == category).map(|c| c.pos)
    }

    /// The lexemes to show for a word class that starts to inflect.
    fn sample_paradigms(&self, host: Host) -> Vec<NewParadigm> {
        let mut out: Vec<NewParadigm> = Vec::new();
        let samples = PARADIGM_CONCEPTS.iter().find(|(h, ..)| *h == host);
        let Some((_, wanted, concepts)) = samples else {
            return out;
        };
        for concept in *concepts {
            let Some(c) = self.cat.lexicon.concept(&ConceptId((*concept).to_owned())) else {
                continue;
            };
            let Some(&lexeme) = self.now.words.get(&c.id) else {
                continue;
            };
            let fresh = !out.iter().any(|p| p.lexeme == lexeme);
            if out.len() < *wanted && fresh && self.now.survivors.contains(&lexeme) {
                let gloss = c.short_gloss().to_owned();
                out.push(NewParadigm { lexeme, gloss });
            }
        }
        out
    }

    /// Pronouns join the verb as marks of its subject, or the noun as marks
    /// of its possessor.
    fn person_marking(&mut self, category: Category) {
        if !self.has_affixes() {
            return;
        }
        let data = &self.data.agreement;
        let inclusive = self.now.words.contains_key(&ConceptId("we_incl".into()));
        let possessor = category == Category::Possessor;
        // Possessors make no difference between the two kinds of 'we'.
        let inclusive = inclusive && !possessor;
        let named = |g: &Gram| {
            let gram = if possessor {
                format!("{g}.POSS")
            } else {
                g.0.clone()
            };
            Gram(gram)
        };
        let unmarked = if possessor {
            Gram("UNPOSS".to_owned())
        } else {
            data.unmarked.clone()
        };
        let mut innovations = vec![Innovation {
            gram: unmarked,
            source: None,
            word: None,
        }];
        let mut forms = BTreeSet::new();
        let third = AgreementPronoun {
            gram: Gram("3SG".to_owned()),
            source: ConceptId("he".to_owned()),
        };
        let pronouns = data.pronouns.iter().chain(possessor.then_some(&third));
        for p in pronouns {
            // A language with two words for 'we' has two first persons
            // plural, and any other has one.
            let first_plural = p.gram.0.starts_with("1PL");
            if first_plural && p.gram.0.contains('.') != inclusive {
                continue;
            }
            let Some(&lexeme) = self.now.words.get(&p.source) else {
                return;
            };
            // Pronouns too alike when worn down make no agreement.
            if !self.state.reduced(lexeme).is_some_and(|f| forms.insert(f)) {
                return;
            }
            let concept = p.source.clone();
            let source = Source { lexeme, concept };
            innovations.push(Innovation {
                gram: named(&p.gram),
                word: self.word(&source),
                source: Some(source),
            });
        }
        let placement = placement(true, self.state.morphology.suffixing);
        let host = if possessor { Host::Noun } else { Host::Verb };
        self.introduce(Cause::Drift, category, host, innovations, placement);
    }

    fn question_particle(&mut self) {
        let g = &self.data.grammaticalization;
        if self.state.syntax.polar_question != PolarQuestion::Intonation
            || !self.happens(g.question_particle_per_millennium)
        {
            return;
        }
        let Some(concept) = self.rng.choose(&g.question_sources).cloned() else {
            return;
        };
        let Some(&lexeme) = self.now.words.get(&concept) else {
            return;
        };
        let ov = self.state.syntax.order().is_ov();
        let syntax = &self.cat.grammar.syntax;
        let share = syntax.share_on(Lever::QuestionParticleFinal, ov, false);
        let last = self.rng.chance(share);
        let source = Source { lexeme, concept };
        self.enact(
            Cause::Drift,
            GrammarEvent::QuestionParticle { source, last },
        );
    }

    /// Constructions that change their pattern, and those that must.
    fn patterns(&mut self) {
        for c in &self.cat.grammar.constructions {
            let now = self.state.syntax.pattern(c.name);
            let open: Vec<&PatternData> = {
                let has = |k: Category, g: &Gram| self.state.morphology.has(k, g);
                c.open(&has)
            };
            let next = match now.and_then(|n| open.iter().find(|p| p.pattern == n)) {
                // The best pattern leaves no room for others.
                Some(p) => {
                    let to = open.iter().filter(|q| p.becomes.contains(&q.pattern));
                    let to: Vec<&&PatternData> = to.collect();
                    if to.is_empty() || !self.happens(c.per_millennium) {
                        continue;
                    }
                    let to = self.rng.choose_weighted(&to, |p| p.weight);
                    (Cause::Drift, to.map(|p| p.pattern))
                }
                None if now.is_none() && open.is_empty() => continue,
                None => {
                    let to = self.rng.choose_weighted(&open, |p| p.weight);
                    (Cause::Forms, to.map(|p| p.pattern))
                }
            };
            let (cause, to) = next;
            self.enact(
                cause,
                GrammarEvent::PatternChanged {
                    construction: c.name,
                    from: now,
                    to,
                },
            );
        }
    }

    /// Words that introduce clauses come into use and are renewed.
    fn linkers(&mut self) {
        let d = &self.data.linkers;
        for linker in [
            Linker::Relativizer,
            Linker::Complementizer,
            Linker::Purpose,
            Linker::Temporal,
        ] {
            let from = self.state.syntax.linker(linker).cloned();
            let rate = if from.is_some() {
                d.renewed_per_millennium
            } else {
                d.arise_per_millennium
            };
            // Clauses before the noun seldom have a word.
            let hampered = linker == Linker::Relativizer
                && from.is_none()
                && self.state.syntax.is(Lever::RelativeFirst);
            if hampered || !self.happens(rate) {
                continue;
            }
            let words = self.cat.grammar.syntax.linker_words(linker);
            let others: Vec<_> = (words.iter())
                .filter(|w| Some(&w.value) != from.as_ref())
                .collect();
            let to = self.rng.choose_weighted(&others, |w| w.weight);
            if let Some(to) = to.map(|w| w.value.clone()) {
                let to = Some(to);
                self.enact(
                    Cause::Drift,
                    GrammarEvent::LinkerChanged { linker, from, to },
                );
            }
        }
    }

    /// Classifiers come and go; the last to go is the one for everything.
    fn classifiers(&mut self) {
        let d = &self.data.classifiers;
        let kinds = &self.cat.grammar.classifiers;
        let now = self.state.syntax.classifiers.clone();
        if now.is_empty() {
            if self.state.morphology.gender.is_none()
                && self.happens(d.first_per_millennium)
                && let Some(concept) = self.rng.choose(&kinds.general).cloned()
            {
                let groups = Vec::new();
                let classifier = Classifier { concept, groups };
                self.enact(Cause::Drift, GrammarEvent::ClassifierArose { classifier });
            }
            return;
        }
        for c in &now {
            let special = !c.groups.is_empty();
            let rate = if special || now.len() == 1 {
                d.lost_per_millennium
            } else {
                continue;
            };
            if self.happens(rate) {
                let concept = c.concept.clone();
                self.enact(Cause::Drift, GrammarEvent::ClassifierLost { concept });
            }
        }
        if self.state.syntax.classifiers.is_empty() || !self.happens(d.more_per_millennium) {
            return;
        }
        let left = &self.state.syntax.classifiers;
        let free = kinds.kinds.iter().filter(|k| {
            let taken = |g: &String| left.iter().any(|c| c.groups.contains(g));
            !k.groups.iter().any(taken)
        });
        let free: Vec<_> = free.collect();
        let in_use = |c: &ConceptId| left.iter().any(|x| x.concept == *c);
        if let Some(kind) = self.rng.choose(&free)
            && let Some(concept) = self.rng.choose(&kind.concepts)
            && !in_use(concept)
        {
            let classifier = Classifier {
                concept: concept.clone(),
                groups: kind.groups.clone(),
            };
            self.enact(Cause::Drift, GrammarEvent::ClassifierArose { classifier });
        }
    }

    /// The chance, among languages like this one, of having `lever` set the
    /// other way; `None` if the lever cannot shift.
    fn pull(&self, lever: Lever) -> Option<(Probability, Cause)> {
        let syntax = &self.state.syntax;
        let data = &self.cat.grammar.syntax;
        if lever.is_clausal() {
            let (from, to) = (syntax.order(), syntax.order_with(lever)?);
            let share = data.order_share(from, to);
            let core = ["ACC", "ERG"].map(|g| Gram(g.to_owned()));
            let marked = self
                .state
                .system(Category::Case)
                .is_some_and(|s| s.values.iter().any(|v| core.contains(v)));
            if (from, to) == (BasicOrder::Sov, BasicOrder::Svo) && !marked {
                let more = u64::from(self.data.drift.case_loss_percent);
                return Some((share.scaled(more, 100), Cause::CaseLoss));
            }
            return Some((share, Cause::Drift));
        }
        let negates = |e: usize| !self.state.exponents[e].units.is_empty();
        if lever == Lever::NegationBeforeVerb
            && self.state.exponents_of(Category::Negation).any(negates)
        {
            // The marker's own place decides.
            return None;
        }
        let agreement = self.state.system(Category::Agreement).is_some();
        let on = |ov: bool| data.share_on(lever, ov, agreement).ppm();
        let to = |ppm: u32| {
            if syntax.is(lever) {
                Probability::SCALE - ppm
            } else {
                ppm
            }
        };
        let ov = syntax.order().is_ov();
        let (here, there) = (to(on(ov)), to(on(!ov)));
        // The order of verb and object is a cause where it makes the
        // difference between a common setting and a rare one.
        let cause = if here > Probability::SCALE / 2 && there < Probability::SCALE / 2 {
            Cause::Harmony
        } else {
            Cause::Drift
        };
        Some((Probability::from_ppm(here), cause))
    }

    fn drift(&mut self) {
        let d = &self.data.drift;
        let levers: Vec<Lever> = self.state.syntax.levers().keys().copied().collect();
        for lever in levers {
            let Some(setting) = self.state.syntax.levers().get(&lever).cloned() else {
                continue;
            };
            let Some(places) = d.niches.iter().find(|n| n.levers.contains(&lever)) else {
                continue;
            };
            for niche in setting.exceptions {
                if self.happens(d.relic_lost_per_millennium) {
                    self.enact(Cause::Drift, GrammarEvent::RelicLost { lever, niche });
                }
            }
            let Some((share, cause)) = self.pull(lever) else {
                continue;
            };
            if let Some(rival) = setting.rival {
                self.rival(lever, cause, rival.niche, rival.share, &places.survives);
                continue;
            }
            // One change of the clause's order at a time.
            let busy = lever.is_clausal()
                && Lever::CLAUSE.iter().any(|l| {
                    let s = self.state.syntax.levers().get(l);
                    s.is_some_and(|s| s.rival.is_some())
                });
            let pace = if lever.is_clausal() {
                d.clause_percent
            } else if cause == Cause::Harmony {
                d.harmony_percent
            } else {
                100
            };
            let rate = d.rival_per_millennium.scaled(u64::from(pace), 100);
            let set = self.state.syntax.is(lever);
            let model = self.now.neighbours.iter().find(|n| {
                let theirs = n.settings.get(&lever);
                theirs.is_some_and(|t| *t != set)
            });
            let factor = model.map_or(1, |_| self.cat.world.spread.setting_factor);
            let rate = rate.and(share).scaled(u64::from(factor), 1);
            let model = model.map(|n| n.lender.clone());
            if !busy
                && self.happens(rate)
                && let Some(&niche) = self.rng.choose(&places.arises)
                && let Some(&share) = d.shares.first()
            {
                self.enact(
                    cause,
                    GrammarEvent::RivalArose {
                        lever,
                        niche,
                        share,
                    },
                );
                if let Some(last) = self.log.last_mut() {
                    last.neighbour = model;
                }
            }
        }
    }

    /// What a rival does in the epoch. In an epoch cut short it may do
    /// nothing yet.
    fn rival(&mut self, lever: Lever, cause: Cause, niche: Niche, share: u8, survives: &[Niche]) {
        let d = &self.data.drift;
        let full = u64::from(self.cat.sound_changes.timing.epoch_years);
        let years = u64::from(self.now.years);
        if !self.rng.chance(Probability::ALWAYS.scaled(years, full)) {
            return;
        }
        let early = u32::from(share < 50);
        let weights = [d.advance, d.fade * early, d.settle * early];
        let event = match self.rng.weighted_index(&weights) {
            Some(1) => GrammarEvent::RivalFaded { lever },
            Some(2) => GrammarEvent::RivalSettled { lever },
            _ => match d.shares.iter().find(|&&s| s > share) {
                Some(&share) => GrammarEvent::RivalSpread { lever, share },
                None => {
                    // The niche the rival came from is the last place to
                    // look for the old setting.
                    let old: Vec<Niche> =
                        survives.iter().copied().filter(|n| *n != niche).collect();
                    let relic = if self.rng.chance(d.relic) {
                        self.rng.choose(&old).copied()
                    } else {
                        None
                    };
                    let syntax = &self.state.syntax;
                    let orders = syntax.order_with(lever).map(|to| (syntax.order(), to));
                    GrammarEvent::RivalWon {
                        lever,
                        relic,
                        orders,
                    }
                }
            },
        };
        self.enact(cause, event);
    }
}

const fn placement(affix: bool, after: bool) -> Placement {
    match (affix, after) {
        (true, true) => Placement::Suffix,
        (true, false) => Placement::Prefix,
        (false, true) => Placement::ParticleAfter,
        (false, false) => Placement::ParticleBefore,
    }
}

/// A few words in the unmarked form and in the one that a change of the stem
/// marks.
fn contrasts(state: &State<'_>, category: Category, gram: &Gram) -> Vec<FormChange> {
    let mut out: Vec<FormChange> = Vec::new();
    for p in &state.paradigms {
        let marked = p.cells.iter().filter(|c| c.value(category) == Some(gram));
        let pair = marked.into_iter().find_map(|m| {
            let plain = p.cells.iter().find(|c| {
                let mut rest = c.grams.iter().filter(|(x, _)| *x != category);
                c.value(category) != Some(gram) && rest.all(|g| m.grams.contains(g))
            })?;
            let (was, is) = (state.loose_cell(plain), state.loose_cell(m));
            (was != is).then(|| FormChange {
                lexeme: p.lexeme,
                grams: m.grams.iter().map(|(_, g)| g.clone()).collect(),
                before: was,
                after: is,
            })
        });
        out.extend(pair);
    }
    out
}

/// Whether two forms differ by one of these changes of sound and nothing
/// else.
fn shows_change(c: &FormChange, pairs: &[SoundPair]) -> bool {
    let sounds =
        |words: &[Word]| -> Vec<Segment> { words.iter().flat_map(Word::segments).collect() };
    let (a, b) = (sounds(&c.before), sounds(&c.after));
    let mut other = a.iter().zip(&b).filter(|(x, y)| x != y);
    let first = other.next();
    a.len() == b.len()
        && other.next().is_none()
        && first.is_some_and(|(x, y)| pairs.contains(&SoundPair { from: *x, to: *y }))
}

/// A few forms the event changed, each against the form it replaced: the one
/// that had the same values, or for a new value, the unmarked one.
fn examples(before: &State<'_>, after: &State<'_>, event: &GrammarEvent) -> Vec<FormChange> {
    let category = match event {
        GrammarEvent::Grammaticalized { category, .. } => Some(*category),
        _ => None,
    };
    let mut out = Vec::new();
    for p in &after.paradigms {
        let Some(old) = before.paradigms.iter().find(|q| q.lexeme == p.lexeme) else {
            continue;
        };
        for cell in &p.cells {
            let others_match = |c: &super::state::CellTrace| {
                let mut others = c.grams.iter().filter(|(x, _)| Some(*x) != category);
                others.all(|g| cell.grams.contains(g))
            };
            let same =
                |c: &&super::state::CellTrace| c.grams.iter().all(|g| cell.grams.contains(g));
            let matched = old.cells.iter().find(same);
            let Some(was) = matched.or_else(|| old.cells.iter().find(|c| others_match(c))) else {
                continue;
            };
            let (was, is) = (before.loose_cell(was), after.loose_cell(cell));
            if was != is && out.len() < EXAMPLES {
                out.push(FormChange {
                    lexeme: p.lexeme,
                    grams: cell.grams.iter().map(|(_, g)| g.clone()).collect(),
                    before: was,
                    after: is,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Suppletion;
    use crate::history::form::segments;
    use crate::history::state::CellTrace;
    use crate::record::Language;
    use crate::rng::Seed;

    fn catalogue() -> Catalogue {
        Catalogue::load_default().expect("data loads")
    }

    /// Languages of several families, worn by a branch's changes.
    fn languages(cat: &Catalogue) -> Vec<Language> {
        static LANGUAGES: std::sync::OnceLock<Vec<Language>> = std::sync::OnceLock::new();
        let made = LANGUAGES.get_or_init(|| {
            (0..12)
                .flat_map(|s| crate::generate(Seed(s), cat).root.children)
                .map(|n| n.language)
                .collect()
        });
        made.clone()
    }

    fn moment<'a>(language: &Language, survivors: &'a BTreeSet<LexemeId>) -> Moment<'a> {
        Moment {
            epoch: 1,
            date_bp: 1000,
            years: 500,
            words: words_in(&language.lexicon, (&[], &[]), 1),
            survivors,
            neighbours: Vec::new(),
            pace: 100,
        }
    }

    /// Runs `act` on a language's state, and returns the events it logged.
    fn act(
        cat: &Catalogue,
        language: &Language,
        state: &mut State<'_>,
        rng: &mut Stream,
        act: impl FnOnce(&mut Draw<'_, '_, '_>),
    ) -> Vec<GrammarChange> {
        let survivors = language.lexicon.lexemes.iter().map(|l| l.id).collect();
        let mut log = Vec::new();
        act(&mut Draw {
            cat,
            data: &cat.grammar_change,
            now: &moment(language, &survivors),
            state,
            rng,
            log: &mut log,
        });
        log
    }

    #[test]
    fn levelling_leaves_a_regular_paradigm() {
        let cat = catalogue();
        let mut levelled = 0;
        for l in languages(&cat) {
            let mut state = State::new(&l, &[]);
            for (i, irregular) in state.irregular().into_iter().enumerate() {
                if !irregular {
                    continue;
                }
                let lexeme = state.paradigms[i].lexeme;
                let cells = state.paradigms[i].cells.len();
                state.enact(&GrammarEvent::Levelled { lexeme });
                let p = &state.paradigms[i];
                assert_eq!(p.cells.len(), cells);
                // Every stem has the sounds of the citation form, or their
                // allophones, so none is lost or gained.
                let own = |c: &CellTrace| {
                    let mut stems = state.suppletive.iter();
                    let of =
                        |s: &Suppletion| s.lexeme == lexeme && c.value(s.category) == Some(&s.gram);
                    stems.find(|(s, _)| of(s)).map(|(_, u)| u.len())
                };
                let stem = state.lexeme(lexeme).expect("in the lexicon").len();
                for c in &p.cells {
                    let stem = own(c).unwrap_or(stem);
                    let at = c.exponents.iter().position(Option::is_none);
                    let at = u16::try_from(at.expect("a stem")).expect("few morphemes");
                    let units = c.words.iter().flatten().filter(|u| u.morph == at);
                    assert_eq!(units.count(), stem);
                }
                levelled += 1;
            }
        }
        assert!(levelled > 10, "only {levelled} irregular paradigms");
    }

    /// Every word is in one class, every noun has a gender where there are
    /// genders, and every word has a form for every cell.
    #[test]
    fn every_word_inflects_without_gaps() {
        use crate::grammar::inflection::host_of;
        use crate::lexicon::forms::FormMaker;
        let cat = catalogue();
        let (mut classes, mut genders) = (0, 0);
        for l in languages(&cat) {
            let m = &l.grammar.morphology;
            let maker = FormMaker::of(&cat, &l);
            for w in &l.lexicon.lexemes {
                let host = host_of(w.pos);
                if let Some(id) = w.class {
                    let class = m.classes.iter().find(|c| c.id == id);
                    assert_eq!(class.map(|c| c.host), host, "{}", w.form);
                    classes += 1;
                }
                let noun = host == Some(Host::Noun);
                assert_eq!(w.gender.is_some(), noun && m.gender.is_some());
                if let Some(g) = &w.gender {
                    let system = m.system(Category::Gender);
                    let system = system.or_else(|| m.system(Category::VerbGender));
                    assert!(system.is_some_and(|s| s.values.contains(g)), "{g}");
                    genders += 1;
                }
                let Some(host) = host else { continue };
                for spec in m.cell_specs(host) {
                    let cell = m.inflect(&maker, w, "", host, &spec);
                    assert!(!cell.words.is_empty() && !cell.morphemes.is_empty());
                    assert!(cell.words.iter().all(|w| !w.syllables.is_empty()));
                }
            }
        }
        assert!(classes > 50 && genders > 500, "{classes} {genders}");
    }

    /// A word that took a stem from another has it, then gives it up.
    #[test]
    fn a_borrowed_stem_shows_until_it_is_levelled() {
        let cat = catalogue();
        let mut seen = 0;
        for l in languages(&cat) {
            let mut state = State::new(&l, &[]);
            let mut rng = Stream::new(Seed(7), "suppletion");
            let log = act(&cat, &l, &mut state, &mut rng, |d| {
                for _ in 0..200 {
                    d.suppletion();
                }
            });
            for c in &log {
                if let GrammarEvent::SuppletionArose { stem, .. } = &c.event {
                    assert!(!stem.syllables.is_empty());
                    seen += 1;
                }
            }
            let left: BTreeSet<LexemeId> = state.suppletive.iter().map(|(s, _)| s.lexeme).collect();
            for lexeme in left {
                assert!(state.shown_lexemes().contains(&lexeme));
                state.enact(&GrammarEvent::SuppletionLost { lexeme });
            }
            assert!(state.suppletive.is_empty());
        }
        assert!(seen > 10, "only {seen}");
    }

    /// The words that leave a class inflect as the main one does, and a
    /// class that none are left in is gone.
    #[test]
    fn an_emptied_class_leaves_only_its_survivors() {
        let cat = catalogue();
        let mut seen = 0;
        for l in languages(&cat) {
            for class in l.grammar.morphology.classes.iter().map(|c| c.id) {
                let mut state = State::new(&l, &[]);
                let some = state.classes.iter().find(|(_, c)| **c == class);
                let Some((&first, _)) = some else { continue };
                let kept = vec![first];
                state.enact(&GrammarEvent::ClassEmptied { class, kept });
                let of_class = |state: &State<'_>| -> Vec<LexemeId> {
                    let all = state.classes.iter().filter(|(_, c)| **c == class);
                    all.map(|(l, _)| *l).collect()
                };
                assert_eq!(of_class(&state), [first]);
                let kept = Vec::new();
                state.enact(&GrammarEvent::ClassEmptied { class, kept });
                assert!(of_class(&state).is_empty());
                assert!(state.morphology.classes.iter().all(|c| c.id != class));
                seen += 1;
            }
        }
        assert!(seen > 2, "only {seen} classes");
    }

    #[test]
    fn a_lost_category_leaves_nothing_behind() {
        let cat = catalogue();
        for l in languages(&cat) {
            for category in l.grammar.morphology.categories.iter().map(|s| s.category) {
                let mut state = State::new(&l, &[]);
                state.enact(&GrammarEvent::CategoryLost { category });
                assert!(state.system(category).is_none());
                assert_eq!(state.exponents_of(category).count(), 0);
                for c in state.paradigms.iter().flat_map(|p| &p.cells) {
                    assert!(c.value(category).is_none());
                    assert!(!segments(&c.words[c.main]).is_empty());
                }
            }
        }
    }

    #[test]
    fn a_new_marker_becomes_a_particle_then_an_affix() {
        let cat = catalogue();
        let mut seen = 0;
        for l in languages(&cat) {
            let mut state = State::new(&l, &[]);
            let mut rng = Stream::new(Seed(1), "marker");
            let log = act(&cat, &l, &mut state, &mut rng, |d| {
                let path = d.paths().into_iter().find(|(c, _)| {
                    !c.affix && !d.state.fused(c.category) && d.fits(c.category, &c.gram).is_some()
                });
                if let Some((cline, source)) = path {
                    d.grammaticalize(Cause::Drift, cline, source);
                }
            });
            let Some(GrammarEvent::Grammaticalized {
                category,
                innovations,
                ..
            }) = log.first().map(|c| c.event.clone())
            else {
                continue;
            };
            seen += 1;
            let gram = &innovations.last().expect("a marker").gram;
            let words = |state: &State<'_>| -> Vec<usize> {
                let cells = state.paradigms.iter().flat_map(|p| &p.cells);
                let marked = cells.filter(|c| c.value(category) == Some(gram));
                marked.map(|c| c.words.len()).collect()
            };
            let free = words(&state);
            assert!(!free.is_empty() && free.iter().all(|&n| n > 1));
            state.enact(&GrammarEvent::Bound { category });
            let bound = words(&state);
            assert!(bound.iter().zip(&free).all(|(b, f)| *b == f - 1));
            for e in state.exponents_of(category) {
                assert!(!state.exponents[e].info.placement.is_particle());
            }
        }
        assert!(seen > 10, "only {seen} languages had a path");
    }

    /// Left to drift, a language with case spends its time in each basic
    /// order in proportion to the world's languages, and its adpositions
    /// keep to the order of verb and object.
    #[test]
    fn drift_keeps_to_the_typological_frequencies() {
        const EPOCHS: u32 = 60_000;
        let cat = catalogue();
        let l = languages(&cat)
            .into_iter()
            .find(|l| {
                let categories = &l.grammar.morphology.categories;
                let accusative = Gram("ACC".to_owned());
                categories.iter().any(|s| s.values.contains(&accusative))
            })
            .expect("a language with an accusative");
        let mut state = State::new(&l, &[]);
        let mut rng = Stream::new(Seed(3), "drift");
        let mut orders: BTreeMap<&str, u32> = BTreeMap::new();
        let mut harmonic = 0;
        act(&cat, &l, &mut state, &mut rng, |d| {
            for _ in 0..EPOCHS {
                d.drift();
                d.log.clear();
                let syntax = &d.state.syntax;
                *orders.entry(syntax.order().label()).or_default() += 1;
                harmonic += u32::from(syntax.is(Lever::Postpositions) == syntax.order().is_ov());
            }
        });
        let weights = &cat.grammar.syntax.order;
        let total: u32 = weights.iter().map(|w| w.weight).sum();
        for w in weights {
            let got = orders.get(w.value.label()).copied().unwrap_or(0) * 100 / EPOCHS;
            let want = w.weight * 100 / total;
            assert!(
                got.abs_diff(want) <= 8,
                "{}: {got}%, expected {want}%",
                w.value.label()
            );
        }
        assert!(harmonic * 100 / EPOCHS >= 75, "{harmonic} of {EPOCHS}");
    }
}
