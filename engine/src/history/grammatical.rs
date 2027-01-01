//! Grammatical change on a branch (docs/parts/grammar.md): rival settings of
//! the syntactic levers, the grammar's answers to erosion, new markers made
//! from words, and analogical levelling.
//!
//! This module draws the events; [`super::state`] applies them. An event
//! holds everything that was drawn, so the log alone can be replayed.

use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::{Cline, GrammarChangeData, Pronoun as AgreementPronoun, ValueShift};
use super::events::{Cause, FormChange, GrammarChange, GrammarEvent, Innovation, NewParadigm};
use super::events::{LexicalChange, WordLoss};
use super::loans::Exposure;
use super::state::State;
use crate::data::Catalogue;
use crate::grammar::catalogue::Traits;
use crate::grammar::construction::{
    Available, Classifier, Construction, ConstructionData, Linker, Pattern, PatternData,
};
use crate::grammar::copula::Copula;
use crate::grammar::functions::{self, Auxiliary, ClassifierUse, Range};
use crate::grammar::reflexive::takes_noun;
use crate::grammar::terms::{
    BasicOrder, Category, Host, INCLUSIVE, OF_OBJECT, Person, PolarQuestion,
};
use crate::grammar::{Lever, Niche, PARADIGM_CONCEPTS, Placement, SoundPair, Source, person_of};
use crate::language::Language;
use crate::lexicon::catalogue::{AffixUse, ConceptId, Gram};
use crate::lexicon::formation::WordFormation;
use crate::lexicon::{LexemeId, Lexicon};
use crate::phonology::catalogue::Side;
use crate::phonology::segment::Segment;
use crate::phonology::word::Word;
use crate::rng::{Probability, Stream};

/// How many example forms an event keeps.
const EXAMPLES: usize = 3;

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
    /// The parent's affixes for making words. Which of them the branch loses
    /// is known only when it is over ([`outlived`]).
    pub formation: &'a WordFormation,
}

impl Moment<'_> {
    /// Whether there are the words that a language with two roots for pairs
    /// of verbs has.
    fn two_roots(&self, cat: &Catalogue) -> bool {
        let mut all = cat.lexicon.concepts.iter();
        all.any(|c| c.with_object.is_some() && self.words.contains_key(&c.id))
    }
}

/// The change of a pattern whose marker a branch has lost: where it was the
/// causative, the passive may mark the other member of a pair, and otherwise
/// nothing does.
pub(super) fn outlived(language: &Language) -> Option<GrammarEvent> {
    let construction = Construction::VerbPairs;
    let from = language.grammar.syntax.pattern(construction);
    let passive = Gram("PASS".to_owned());
    let passive = language
        .grammar
        .morphology
        .is_heard(Category::Voice, &passive);
    let causative = language.formation.affix(AffixUse::Causative).is_some();
    let (lost, to) = match from {
        Some(Pattern::Causative) if passive => (!causative, Pattern::Anticausative),
        Some(Pattern::Causative) => (!causative, Pattern::Labile),
        Some(Pattern::Anticausative) => (!passive, Pattern::Labile),
        _ => return None,
    };
    lost.then_some(GrammarEvent::PatternChanged {
        construction,
        from,
        to: Some(to),
    })
}

/// Which lexeme expresses each concept in an epoch.
pub(crate) fn words_in(
    parent: &Lexicon,
    (changes, losses): (&[LexicalChange], &[WordLoss]),
    epoch: u32,
) -> BTreeMap<ConceptId, LexemeId> {
    let mut out = parent.owners();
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

/// The streams that grammatical change draws from. What has one of its own
/// leaves the draws of the rest as they would be without it.
pub(super) struct Streams<'a> {
    pub main: &'a mut Stream,
    /// One for each construction whose changes are drawn apart, so that none
    /// hangs on another.
    pub apart: &'a dyn Fn(Construction) -> Stream,
    /// For markers that go over to another value, and the cycle of negation.
    pub values: &'a mut Stream,
}

/// Draws one epoch's grammatical events, applying and logging each.
pub(super) fn run_epoch(
    cat: &Catalogue,
    now: &Moment<'_>,
    state: &mut State<'_>,
    streams: Streams<'_>,
    log: &mut Vec<GrammarChange>,
) {
    let Streams {
        main,
        apart,
        mut values,
    } = streams;
    let constructions = &cat.grammar.constructions;
    let mut own: Vec<(&ConstructionData, Stream)> = constructions
        .iter()
        .filter(|c| c.apart)
        .map(|c| (c, apart(c.name)))
        .collect();
    let mut d = Draw {
        cat,
        data: &cat.grammar_change,
        now,
        state,
        rng: main,
        log,
    };
    d.stem_changes();
    d.inclusive();
    d.erosion();
    d.disuse();
    d.abandonment();
    d.pronoun_numbers();
    d.genders();
    d.classes();
    d.levelling();
    d.suppletion();
    d.harmony();
    d.binding();
    d.new_values();
    d.pronouns();
    d.question_particle();
    d.drift();
    d.linkers();
    // Before the constructions, which rest on the values there are.
    d.with(&mut values, Draw::value_shifts);
    for c in constructions.iter().filter(|c| !c.apart) {
        d.pattern(c);
    }
    d.classifiers();
    d.articles();
    d.modals();
    d.with(&mut values, Draw::negation);
    for (c, rng) in &mut own {
        d.rng = rng;
        d.pattern(c);
        match c.name {
            Construction::Identity => d.copula(),
            Construction::Reflexive => d.reflexive(),
            Construction::Degree => d.degree(),
            _ => {}
        }
    }
}

impl<'b> Draw<'_, 'b, '_> {
    /// Draws something from another stream.
    fn with(&mut self, rng: &mut &'b mut Stream, draw: impl FnOnce(&mut Self)) {
        std::mem::swap(&mut self.rng, rng);
        draw(self);
        std::mem::swap(&mut self.rng, rng);
    }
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
            | GrammarEvent::ValueShifted { .. }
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
                    self.lose(Cause::Erosion, category);
                }
                continue;
            }
            for (i, kept) in values.iter().enumerate() {
                for lost in &values[i + 1..] {
                    // Forms outside the finite verb are not each other.
                    if category == Category::Form && i > 0 {
                        continue;
                    }
                    // Two markers that sound alike are one only if one marker
                    // could mean what they do.
                    if merged_range(category, kept, lost) == Some(None) {
                        continue;
                    }
                    // Genders that some agreement still tells apart are two.
                    let mut told = category.agreeing().iter();
                    if category == Category::Gender
                        && told.any(|c| {
                            self.state.system(*c).is_some() && !self.state.alike(*c, kept, lost)
                        })
                    {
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
        let into = if let Some(Some(range)) = merged_range(category, kept, lost) {
            range
        } else if cases && core {
            Gram("CMN".to_owned())
        } else if category == Category::Gender
            && [kept, lost].iter().all(|g| sexes.contains(&g.0.as_str()))
        {
            Gram("C".to_owned())
        } else {
            // The unmarked value may be called another name without this one.
            let system = self.state.system(category);
            let mut left = system.map_or_else(Vec::new, |s| s.values.clone());
            left.retain(|g| g != lost);
            let rest = category.name_of_rest(&left);
            let unmarked = left.first() == Some(kept);
            rest.filter(|_| unmarked).unwrap_or_else(|| kept.clone())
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
            self.lose(cause, category);
        }
    }

    /// The categories that would have nothing left to rest on without this
    /// one.
    fn dependents(&self, category: Category) -> Vec<Category> {
        let has = |c: Category| self.state.system(c).is_some();
        let mut all = self.categories();
        all.retain(|c| {
            let bases = c.rests_on();
            bases.contains(&category) && !bases.iter().any(|b| *b != category && has(*b))
        });
        all
    }

    /// Loses a category whose forms are gone, and first what rests on it.
    fn lose(&mut self, cause: Cause, category: Category) {
        for dependent in self.dependents(category) {
            // One may have gone with another.
            if self.state.system(dependent).is_some() {
                self.lose(cause, dependent);
            }
        }
        if self.state.system(category).is_some() {
            self.enact(cause, GrammarEvent::CategoryLost { category });
        }
    }

    /// Draws whether a value that has lost its form gets a new marker, and
    /// gives it one. What another category rests on always gets one, if there
    /// is a word for it.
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
        let merge = if self.dependents(category).is_empty() {
            e.merge
        } else {
            0
        };
        if paths.is_empty() || self.rng.weighted_index(&[e.renew, merge]) != Some(0) {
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
                .filter(|s| s.category != Category::PronounNumber)
                .find(|s| s.values.contains(&d.gram));
            let Some((category, values)) = system.map(|s| (s.category, s.values.clone())) else {
                continue;
            };
            let Some(at) = values.iter().position(|v| *v == d.gram).filter(|&i| i > 0) else {
                continue;
            };
            let waits = values.len() == 2 && !self.dependents(category).is_empty();
            if waits || !self.simplifies(d.per_millennium) {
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

    /// Pronouns give up a number once nouns have, and as readily; and the
    /// verb agrees in no number that they have not.
    fn pronoun_numbers(&mut self) {
        let category = Category::PronounNumber;
        for d in &self.data.disuse {
            let system = self.state.system(category);
            let values = system.map(|s| s.values.clone()).unwrap_or_default();
            let Some(at) = values.iter().position(|v| *v == d.gram) else {
                continue;
            };
            let nouns = self.state.system(Category::Number);
            let kept_by_nouns = nouns.is_some_and(|s| s.values.contains(&d.gram));
            if kept_by_nouns || !self.simplifies(d.per_millennium) {
                continue;
            }
            if values.len() == 2 {
                self.enact(Cause::Drift, GrammarEvent::CategoryLost { category });
            } else {
                let kept = values.iter().enumerate().skip(1).find(|(i, _)| *i != at);
                let kept = kept.map_or(&values[0], |(_, g)| g).clone();
                self.merge(Cause::Drift, category, &kept, &d.gram);
            }
        }
        let numbers = self.state.system(category).map(|s| s.values.clone());
        let numbers = numbers.unwrap_or_default();
        let agreement = self.state.system(Category::Agreement);
        let agreement = agreement.map(|s| s.values.clone()).unwrap_or_default();
        let of = |g: &Gram| Some(g.0.get(1..)?.split('.').next()?.to_owned());
        let told: BTreeSet<String> = agreement.iter().filter_map(of).collect();
        for number in told {
            let number = Gram(number);
            if !["SG", "PL"].contains(&number.0.as_str()) && !numbers.contains(&number) {
                self.enact(Cause::Drift, GrammarEvent::AgreementNumberLost { number });
            }
        }
    }

    /// Takes note of an inclusive 'we' that has come up or gone.
    fn inclusive(&mut self) {
        let concept = ConceptId(INCLUSIVE.to_owned());
        let old = self.state.parent_word(&concept);
        let now = self.now.words.get(&concept).copied();
        let told = |arose: bool| {
            self.log.iter().any(|c| match c.event {
                GrammarEvent::InclusiveArose { .. } => arose,
                GrammarEvent::InclusiveLost { .. } => !arose,
                _ => false,
            })
        };
        match (old, now) {
            (None, Some(lexeme)) if !told(true) => {
                let categories = &self.state.morphology;
                let person = Some(Person::Pl1);
                let inflects = !categories.categories_of(Host::Pronoun, person).is_empty();
                let c = self.cat.lexicon.concept(&concept);
                let paradigm = c.filter(|_| inflects).map(|c| NewParadigm {
                    lexeme,
                    gloss: c.short_gloss().to_owned(),
                    person,
                });
                let event = GrammarEvent::InclusiveArose { lexeme, paradigm };
                self.enact(Cause::Drift, event);
            }
            (Some(lexeme), None) if !told(false) => {
                self.enact(Cause::Drift, GrammarEvent::InclusiveLost { lexeme });
            }
            _ => {}
        }
    }

    /// The pronoun of the third person takes the gender of nouns, and
    /// pronouns get a dual.
    fn pronouns(&mut self) {
        let d = &self.data.pronouns;
        let has = |c: Category| self.state.system(c).is_some();
        let (gender, number) = (has(Category::PronounGender), has(Category::PronounNumber));
        if has(Category::Gender) && !gender && self.happens(d.gender_per_millennium) {
            let paradigms = self.new_paradigms(Category::PronounGender, Host::Pronoun);
            let mut shown = self.state.paradigms.iter();
            let third = Some(Person::Sg3);
            // A word for 'he' that is soon given up, or that is the word for
            // 'that', gets no forms of its own.
            if !paradigms.is_empty() || shown.any(|p| p.person == third) {
                self.enact(
                    Cause::Analogy,
                    GrammarEvent::PronounsShowGender { paradigms },
                );
            }
        }
        if number || !self.has_affixes() || !self.happens(d.dual_per_millennium) {
            return;
        }
        let Some(&lexeme) = self.now.words.get(&d.dual_source) else {
            return;
        };
        let source = Source {
            lexeme,
            concept: d.dual_source.clone(),
        };
        let dual = Innovation {
            gram: Gram("DU".to_owned()),
            word: self.word(&source),
            source: Some(source),
        };
        let side = placement(true, self.state.morphology.suffixing);
        self.number_pronouns(Cause::Drift, dual, side);
    }

    /// Gives plural pronouns a number, and if it is their first, lets the
    /// plural go unmarked beside it.
    fn number_pronouns(&mut self, cause: Cause, new: Innovation, placement: Placement) {
        let category = Category::PronounNumber;
        let system = self.state.system(category);
        let mut innovations = Vec::new();
        match system {
            Some(s) if s.values.contains(&new.gram) => return,
            Some(_) => {}
            None => innovations.push(Innovation {
                gram: Gram("PL".to_owned()),
                source: None,
                word: None,
            }),
        }
        innovations.push(new);
        self.introduce(cause, category, Host::Pronoun, innovations, placement);
    }

    /// Whole categories fall out of use, the rarer among languages the
    /// sooner. One that others rest on waits until they have gone.
    fn abandonment(&mut self) {
        let rate = self.data.grammaticalization.lost_category_per_millennium;
        for n in &self.data.neglect {
            if self.state.system(n.category).is_some() && self.simplifies(n.per_millennium) {
                let category = n.category;
                self.enact(Cause::Drift, GrammarEvent::CategoryLost { category });
            }
        }
        let ov = self.state.syntax.order().is_ov();
        for c in self.cat.grammar.all_categories() {
            let without = Probability::from_ppm(Probability::SCALE - c.p.given(ov).ppm());
            let rate = rate.and(without);
            let free = self.dependents(c.name).is_empty();
            if self.state.system(c.name).is_some() && free && self.simplifies(rate) {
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
            person: person_of(host, std::slice::from_ref(word)),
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
            let rate = if !self.has_affixes() {
                g.bind_isolating_per_millennium
            } else if Range::unmarked(category).is_some() {
                self.cat.functions.change.binds
            } else {
                g.bind_per_millennium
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
        let data: &'a GrammarChangeData = self.data;
        self.open(&data.clines)
    }

    /// Whether a value could join the values a category has: the result
    /// must be part of a system in the catalogue, and a new category must be
    /// a whole one.
    fn fits(&self, category: Category, gram: &Gram) -> Option<Vec<Gram>> {
        if let Some(unmarked) = Range::unmarked(category) {
            return match self.state.system(category) {
                None => Some(vec![Gram(unmarked.to_owned()), gram.clone()]),
                Some(_) => self
                    .is_free(category, gram, None)
                    .then(|| vec![gram.clone()]),
            };
        }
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
            Some(system) => {
                let mut with = system.values.clone();
                with.push(gram.clone());
                with = category.renamed(with);
                let old = system;
                let core = |g: &Gram| category == Category::Case && g.0 == "CMN";
                // A degree of the past joins a past.
                let degree = ["REM", "REC"].contains(&gram.0.as_str());
                let fits = !old.values.contains(gram)
                    && !(degree && !old.values.iter().any(|g| g.0 == "PST"))
                    // A common case that split again would be a new
                    // category, not a new value.
                    && !(gram.0 == "ACC" && old.values.iter().any(core))
                    && systems.iter().any(|s| {
                        s.values.contains(gram)
                            && with.iter().all(|g| core(g) || s.values.contains(g))
                    });
                fits.then(|| vec![gram.clone()])
            }
        }
    }

    fn new_values(&mut self) {
        let g = &self.data.grammaticalization;
        let ov = self.state.syntax.order().is_ov();
        let agreed = self.state.system(Category::Agreement).is_some();
        for c in self.cat.grammar.all_categories() {
            let is_new = self.state.system(c.name).is_none();
            let rate = if is_new {
                g.new_category_per_millennium.and(c.p.given(ov))
            } else {
                g.new_value_per_millennium
            };
            let bases = c.name.rests_on();
            let rests = bases.is_empty() || bases.iter().any(|b| self.state.system(*b).is_some());
            if self.state.fused(c.name) || !rests {
                continue;
            }
            // Where the pronouns of subjects join the verb, those of objects
            // mostly do so with them.
            let together = c.name == Category::ObjectAgreement && is_new && !agreed;
            let arises = if together {
                self.rng.chance(c.p.given(ov))
            } else {
                self.happens(rate)
            };
            if !arises {
                continue;
            }
            if let Category::Agreement | Category::Possessor | Category::ObjectAgreement = c.name {
                if is_new {
                    self.person_marking(c.name);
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
        // So does a new number, but those of pronouns are more than one.
        let mut number = innovations
            .iter()
            .filter(|i| category == Category::Number && i.source.is_some());
        let number = number.find(|i| i.gram.0 != "PL").cloned();
        self.introduce(cause, category, host, innovations, placement);
        if let Some(new) = number {
            self.number_pronouns(cause, new, placement);
        }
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
        let paradigms = self.new_paradigms(category, host);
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

    /// The sample paradigms to add when a word class gets a category: all of
    /// them if it had none, and for pronouns those of the persons that had
    /// none.
    fn new_paradigms(&self, category: Category, host: Host) -> Vec<NewParadigm> {
        let shown = &self.state.paradigms;
        if host != Host::Pronoun && shown.iter().any(|p| p.host == host) {
            return Vec::new();
        }
        let mut new = self.sample_paradigms(host);
        new.retain(|n| category.is_of(n.person) && !shown.iter().any(|p| p.lexeme == n.lexeme));
        new
    }

    fn host(&self, category: Category) -> Option<Host> {
        match category {
            Category::Definiteness => return Some(Host::Noun),
            Category::Modality => return Some(Host::Verb),
            _ => {}
        }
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
                let person = person_of(host, std::slice::from_ref(&c.id));
                out.push(NewParadigm {
                    lexeme,
                    gloss,
                    person,
                });
            }
        }
        out
    }

    /// Pronouns join the verb as marks of its subject or object, or the noun
    /// as marks of its possessor.
    fn person_marking(&mut self, category: Category) {
        if !self.has_affixes() {
            return;
        }
        let data = &self.data.agreement;
        let inclusive = self.now.words.contains_key(&ConceptId("we_incl".into()));
        let possessor = category == Category::Possessor;
        // What the names of the values end in, and the value of a word that
        // has none of these persons.
        let (end, none) = match category {
            Category::Possessor => (".POSS", Some("UNPOSS")),
            Category::ObjectAgreement => (OF_OBJECT, Some("INTR")),
            _ => ("", None),
        };
        // Possessors make no difference between the two kinds of 'we'.
        let inclusive = inclusive && !possessor;
        let named = |g: &Gram| Gram(format!("{g}{end}"));
        let unmarked = none.map_or_else(|| data.unmarked.clone(), |g| Gram(g.to_owned()));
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
        let pronouns = data.pronouns.iter().chain(none.map(|_| &third));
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
        let (suffixing, syntax) = (self.state.morphology.suffixing, &self.state.syntax);
        let share = (self.cat.grammar.morphology).suffixes(category, suffixing, syntax);
        let placement = placement(true, self.rng.chance(share));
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
        let like = Traits::of(&self.state.syntax, false);
        let syntax = &self.cat.grammar.syntax;
        let share = syntax.share_on(Lever::QuestionParticleFinal, like);
        let last = self.rng.chance(share);
        let source = Source { lexeme, concept };
        self.enact(
            Cause::Drift,
            GrammarEvent::QuestionParticle { source, last },
        );
    }

    /// Constructions that change their pattern, and those that must.
    fn pattern(&mut self, c: &ConstructionData) {
        let now = self.state.syntax.pattern(c.name);
        let open: Vec<&PatternData> = {
            let means = Available {
                has: &|k, g| self.state.morphology.has(k, g),
                heard: &|k, g| self.is_heard(k, g),
                affix: &|u| self.now.formation.affix(u).is_some(),
                words: self.now.two_roots(self.cat),
            };
            c.open(&means, &self.state.syntax.constructions)
        };
        let best = open.iter().find(|p| p.always);
        let next = match now.and_then(|n| open.iter().find(|p| p.pattern == n)) {
            Some(_) if best.is_some_and(|b| Some(b.pattern) != now) => {
                (Cause::Forms, best.map(|p| p.pattern))
            }
            // The best pattern leaves no room for others.
            Some(p) => {
                // What the branch has given up does not come back.
                let left = |q: &PatternData| {
                    self.log.iter().any(|x| {
                        matches!(x.event, GrammarEvent::PatternChanged { construction, from, .. }
                                if construction == c.name && from == Some(q.pattern))
                    })
                };
                let to = open.iter();
                let to = to.filter(|q| p.becomes.contains(&q.pattern) && !left(q));
                let to: Vec<&PatternData> = to.copied().collect();
                if to.is_empty() || !self.happens(c.leaves(&open, &to)) {
                    return;
                }
                let to = self.rng.choose_weighted(&to, |p| p.weight);
                (Cause::Drift, to.map(|p| p.pattern))
            }
            None if now.is_none() && open.is_empty() => return,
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

    /// A language that has begun to use a copula finds a word for it, and an
    /// old copula gives way to another word.
    fn copula(&mut self) {
        let identity = self.state.syntax.pattern(Construction::Identity);
        if matches!(identity, None | Some(Pattern::Never)) {
            return;
        }
        let data = &self.cat.grammar.copula;
        let from = self.state.syntax.copula.clone();
        let to = match &from {
            Some(now) if now.serves(identity) => {
                if !self.happens(data.renewed_per_millennium) {
                    return;
                }
                let left = |c: &ConceptId| {
                    let mut all = self.log.iter();
                    all.any(|x| {
                        matches!(&x.event, GrammarEvent::CopulaChanged { from: Some(f), .. }
                            if f.concept == *c)
                    })
                };
                let barred = |c: &ConceptId| *c == now.concept || left(c);
                data.draw(identity, &barred, self.rng)
            }
            // The word of the present is gone; the verb of the past stays.
            Some(_) => Some(Copula::usual()),
            None => data.draw(identity, &|_| false, self.rng),
        };
        if let Some(to) = to {
            self.enact(Cause::Drift, GrammarEvent::CopulaChanged { from, to });
        }
    }

    /// The noun that stands for oneself, found and renewed.
    fn reflexive(&mut self) {
        let pattern = self.state.syntax.pattern(Construction::Reflexive);
        if !takes_noun(pattern) {
            return;
        }
        let data = &self.cat.grammar.reflexive;
        let from = self.state.syntax.reflexive.clone();
        if from.is_some() && !self.happens(data.renewed_per_millennium) {
            return;
        }
        let left = |c: &ConceptId| {
            let mut all = self.log.iter();
            all.any(|x| {
                matches!(&x.event, GrammarEvent::ReflexiveChanged { from: Some(f), .. } if f == c)
            })
        };
        let words = &self.now.words;
        let free = |c: &ConceptId| words.contains_key(c) && Some(c) != from.as_ref() && !left(c);
        if let Some(to) = data.draw(&free, self.rng) {
            self.enact(Cause::Drift, GrammarEvent::ReflexiveChanged { from, to });
        }
    }

    /// The word for 'very', found and renewed.
    fn degree(&mut self) {
        let pattern = self.state.syntax.pattern(Construction::Degree);
        let data = &self.cat.grammar.degree;
        let from = self.state.syntax.degree.clone();
        let idle = from.is_some() && !self.happens(data.renewed_per_millennium);
        if pattern != Some(Pattern::DegreeWord) || idle {
            return;
        }
        let barred = |c: &ConceptId| {
            let left = self.log.iter().any(|x| {
                matches!(&x.event, GrammarEvent::DegreeWordChanged { from: Some(f), .. } if f == c)
            });
            left || Some(c) == from.as_ref()
        };
        if let Some(to) = data.draw(&barred, self.rng) {
            self.enact(Cause::Drift, GrammarEvent::DegreeWordChanged { from, to });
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
            // Nor does a word come back that the branch has given up.
            let left = |w: &ConceptId| {
                self.log.iter().any(|x| {
                    matches!(&x.event, GrammarEvent::LinkerChanged { linker: l, from: Some(f), .. }
                        if *l == linker && f == w)
                })
            };
            let others: Vec<_> = (words.iter())
                .filter(|w| Some(&w.value) != from.as_ref() && !left(&w.value))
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
            if !self.state.morphology.sorts_nouns()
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
        self.classifier_uses();
        if self.state.syntax.classifiers.is_empty() || !self.happens(d.more_per_millennium) {
            return;
        }
        let left = &self.state.syntax.classifiers;
        let taken = |g: &String| left.iter().any(|c| c.groups.contains(g));
        let present = kinds.kinds.iter().filter(|k| k.groups.iter().any(taken));
        let deepest = present.map(|k| k.tier).max().unwrap_or(0);
        // Shapes are told apart after people and animals, and uses last.
        let free = kinds.kinds.iter().filter(|k| k.tier <= deepest + 1);
        let free = free.filter(|k| !k.groups.iter().any(taken));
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

    /// Classifiers come to stand with something else as well, or stop doing
    /// so.
    fn classifier_uses(&mut self) {
        let change = &self.cat.functions.change;
        let now = self.state.syntax.classifier_uses.clone();
        if now.is_empty() {
            return;
        }
        if self.happens(change.classifiers_spread) {
            let mut next = functions::next_uses(&now);
            // An article leaves them nothing to say of what is known.
            let known = [
                functions::Reference::Anaphoric,
                functions::Reference::Unique,
            ];
            let morphology = &self.state.morphology;
            if known.iter().any(|r| morphology.article_for(*r).is_some()) {
                next.retain(|u| *u != ClassifierUse::Definite);
            }
            if let Some(&usage) = self.rng.choose(&next) {
                self.enact(Cause::Drift, GrammarEvent::ClassifierUseGained { usage });
            }
        } else if self.happens(change.classifiers_retreat)
            && let Some(&usage) = self.rng.choose(&functions::loose_uses(&now))
        {
            self.enact(Cause::Drift, GrammarEvent::ClassifierUseLost { usage });
        }
    }

    /// The marked values of a category whose values are ranges.
    fn ranges(&self, category: Category) -> Vec<Gram> {
        let system = self.state.system(category);
        let values = system.into_iter().flat_map(|s| s.values.iter().skip(1));
        values.cloned().collect()
    }

    /// Whether no marker but `own` has any of the meanings of a range.
    fn is_free(&self, category: Category, gram: &Gram, own: Option<&Gram>) -> bool {
        let Some(range) = Range::of(category, gram) else {
            return false;
        };
        let mut others = self.ranges(category);
        if category == Category::Modality {
            let verbs = self.state.syntax.modals.iter();
            others.extend(verbs.map(|m| m.gram.clone()));
        }
        let mut others = others.iter().filter(|g| Some(*g) != own);
        others.all(|g| Range::of(category, g).is_none_or(|r| !r.meets(&range)))
    }

    /// One of the ranges a marker could take on, if any is free.
    fn next_range(&mut self, category: Category, own: &Gram, to: &[Range]) -> Option<Gram> {
        let to = to.iter().map(Range::gram);
        let free: Vec<Gram> = to
            .filter(|g| self.is_free(category, g, Some(own)))
            .collect();
        self.rng.choose(&free).cloned()
    }

    fn change_range(&mut self, category: Category, from: &Gram, to: Gram) {
        let from = from.clone();
        self.enact(
            Cause::Drift,
            GrammarEvent::RangeChanged { category, from, to },
        );
    }

    /// A particle or affix with a range goes out of use, and nothing marks
    /// what it meant.
    fn drop_range(&mut self, category: Category, gram: &Gram) {
        let unmarked = Range::unmarked(category).unwrap_or_default();
        if self.ranges(category).len() < 2 {
            self.enact(Cause::Drift, GrammarEvent::CategoryLost { category });
        } else {
            let unmarked = Gram(unmarked.to_owned());
            self.merge(Cause::Drift, category, &unmarked, gram);
        }
    }

    /// Articles arise, take on more meanings, and go.
    fn articles(&mut self) {
        let category = Category::Definiteness;
        let change = &self.cat.functions.change;
        for gram in self.ranges(category) {
            let Some(range) = Range::of(category, &gram) else {
                continue;
            };
            let to = range.spread();
            let everywhere = functions::Reference::ALL
                .iter()
                .all(|r| self.state.morphology.article_for(*r) == Some(&gram));
            let lost = if everywhere {
                change.article_of_all_lost
            } else {
                change.article_lost
            };
            if self.happens(lost) {
                self.drop_range(category, &gram);
            } else if self.happens(change.article_spreads)
                && let Some(to) = self.next_range(category, &gram, &to)
            {
                self.change_range(category, &gram, to);
            }
        }
        if !self.happens(change.article_arises) {
            return;
        }
        let clines: Vec<Cline> = change
            .articles
            .iter()
            .map(|a| Cline {
                category,
                gram: a.range.clone(),
                sources: a.sources.clone(),
                weight: a.weight,
                affix: false,
            })
            .collect();
        let options: Vec<(&Cline, Source)> = self.open(&clines);
        let Some((cline, source)) = self.rng.choose_weighted(&options, |(c, _)| c.weight) else {
            return;
        };
        let (cline, source) = (*cline, source.clone());
        let new = Range::of(category, &cline.gram);
        // Where classifiers do that work, no article for it is wanted.
        let known = functions::ArticleRange::of(&cline.gram).is_some_and(|r| r.is_definite());
        if known && self.state.syntax.classifies(ClassifierUse::Definite) {
            return;
        }
        if !self.is_free(category, &cline.gram, None) {
            // The older article may keep what the new one does not take.
            let meets = |g: &Gram| {
                let range = Range::of(category, g)?;
                let rest = range.without(new.as_ref()?)?;
                range.meets(new.as_ref()?).then(|| (g.clone(), rest.gram()))
            };
            let old = self.ranges(category);
            let mut old = old.iter().filter_map(meets);
            let (Some((old, rest)), None) = (old.next(), old.next()) else {
                return;
            };
            if !self.rng.chance(change.article_splits) {
                return;
            }
            self.change_range(category, &old, rest);
            if !self.is_free(category, &cline.gram, None) {
                return;
            }
        }
        self.grammaticalize(Cause::Drift, cline, source);
    }

    /// Those of these clines whose word is in use and marks nothing else.
    fn open<'c>(&self, clines: &'c [Cline]) -> Vec<(&'c Cline, Source)> {
        let taken = self.markers();
        let all = clines
            .iter()
            .flat_map(|c| c.sources.iter().map(move |s| (c, s)));
        // Only the noun that stands for oneself becomes a mark of it.
        let reflexive = self.state.syntax.reflexive.as_ref();
        let leads = move |c: &Cline, s: &ConceptId| c.gram.0 != "REFL" || reflexive == Some(s);
        let negator = self.state.syntax.negator.as_ref();
        let word = |(c, concept): (&'c Cline, &ConceptId)| {
            if !leads(c, concept) {
                return None;
            }
            // What says 'not' may be another word by now.
            let negates = concept.0 == "not";
            let concept = negator.filter(|_| negates).unwrap_or(concept);
            let lexeme = *self.now.words.get(concept)?;
            let concept = concept.clone();
            (!taken.contains(&lexeme)).then_some((c, Source { lexeme, concept }))
        };
        all.filter_map(word).collect()
    }

    /// Whether the catalogue has a system with these values of a category, and
    /// maybe others.
    fn is_system(&self, category: Category, values: &[Gram]) -> bool {
        let mut all = self.cat.grammar.all_categories();
        let systems = all.find(|c| c.name == category).map(|c| &c.systems);
        // Subject and object may have come to share a case.
        let common = |g: &Gram| category == Category::Case && g.0 == "CMN";
        systems.is_some_and(|all| {
            let has = |s: &[Gram]| values.iter().all(|g| common(g) || s.contains(g));
            // A new category must be a whole one.
            let new = self.state.system(category).is_none();
            all.iter()
                .any(|s| has(&s.values) && (!new || s.values.len() == values.len()))
        })
    }

    /// Whether a marked value can be heard.
    fn is_heard(&self, category: Category, gram: &Gram) -> bool {
        let mut own = self
            .state
            .exponents_of(category)
            .map(|e| &self.state.exponents[e]);
        own.any(|e| e.is_overt() && e.info.grams.contains(gram))
    }

    /// Whether the marker of one value could take on the other.
    fn can_shift(&self, s: &ValueShift) -> bool {
        let ((category, from), (into, to)) = (&s.from, &s.to);
        let (Some(old), next) = (self.state.system(*category), self.state.system(*into)) else {
            return false;
        };
        if !old.values.iter().skip(1).any(|g| g == from) || !self.is_heard(*category, from) {
            return false;
        }
        let fused = |c: Category| self.state.fused(c);
        // What else marks the subject or the object would clash with it.
        let cases = [Category::Case, Category::PronounCase];
        let clash = |c: &Category| {
            let system = self.state.system(*c);
            system.is_some_and(|x| x.values.iter().any(|g| s.without.contains(g)))
        };
        let of_case = category == &Category::Case;
        if fused(*category)
            || fused(*into)
            || (of_case && cases.iter().any(|c| clash(c) || fused(*c)))
        {
            return false;
        }
        let there = |(c, g): &(Category, Gram)| self.state.morphology.has(*c, g);
        if !s.needs.as_ref().is_none_or(there) {
            return false;
        }
        // Pronouns would be left with one case.
        let pronouns = self.state.system(Category::PronounCase);
        if s.drops.is_some() && pronouns.is_some_and(|p| !p.values.contains(from)) {
            return false;
        }
        // What agrees needs something else to rest on.
        let ends = category != into && old.values.len() == 2;
        if ends && !Category::OF_EVENTS.contains(into) && !self.dependents(*category).is_empty() {
            return false;
        }
        let mut values = next.map_or_else(Vec::new, |s| s.values.clone());
        if values.contains(to) {
            if !s.ousts && self.is_heard(*into, to) {
                return false;
            }
        } else {
            values.push(to.clone());
        }
        if category == into {
            values.retain(|g| g != from);
        }
        values.retain(|g| s.drops.as_ref() != Some(g));
        match &s.unmarked {
            Some(name) if next.is_none() => values.insert(0, name.clone()),
            Some(name) => values[0].clone_from(name),
            None if next.is_none() => return false,
            None => {}
        }
        self.is_system(*into, &into.renamed(values))
    }

    /// Markers go over from one value to another. One that is driven out may
    /// go over to a third.
    fn value_shifts(&mut self) {
        let data: &'a GrammarChangeData = self.data;
        for s in &data.shifts {
            // The order of verb and object has a say in what is ergative.
            let mut rate = s.per_millennium;
            if s.to.1.0 == "ERG" {
                let d = &self.cat.grammar.syntax;
                let ov = self.state.syntax.order().is_ov();
                rate = rate.and(if ov {
                    d.ergative_given_ov
                } else {
                    d.ergative_given_vo
                });
            }
            if !self.can_shift(s) || !self.happens(rate) {
                continue;
            }
            let (into, to) = &s.to;
            let system = self.state.system(*into);
            let was = system.and_then(|s| s.values.first().cloned());
            let taken = system.is_some_and(|x| x.values.contains(to));
            let there = |g: &Gram| system.is_some_and(|x| x.values.contains(g));
            let dropped = s.drops.clone().filter(there);
            if taken
                && self.is_heard(*into, to)
                && let Some((next, p)) = &s.pushes
            {
                let mut values = system.map_or_else(Vec::new, |x| x.values.clone());
                let free = !values.contains(next);
                values.push(next.clone());
                values.retain(|g| *into != s.from.0 || *g != s.from.1);
                if free && self.is_system(*into, &into.renamed(values)) && self.rng.chance(*p) {
                    let event = GrammarEvent::ValueShifted {
                        category: *into,
                        from: to.clone(),
                        into: *into,
                        to: next.clone(),
                        unmarked: None,
                        dropped: None,
                    };
                    self.enact(Cause::Drift, event);
                }
            }
            // By now a marker driven out may have gone over to a third value.
            let now = self.state.system(*into).into_iter();
            let mut after: Vec<Gram> = now.flat_map(|x| x.values.clone()).collect();
            after.retain(|g| *into != s.from.0 || *g != s.from.1);
            after.push(to.clone());
            let name = into.name_of_rest(&after).or_else(|| s.unmarked.clone());
            let unmarked = name.filter(|name| was.as_ref() != Some(name));
            let unmarked = unmarked.filter(|_| s.unmarked.is_some());
            let event = GrammarEvent::ValueShifted {
                category: s.from.0,
                from: s.from.1.clone(),
                into: *into,
                to: to.clone(),
                unmarked,
                dropped,
            };
            self.enact(Cause::Drift, event);
        }
    }

    /// Jespersen's cycle: a word is said beside the negator to strengthen it,
    /// and in the end negates alone.
    fn negation(&mut self) {
        let d = self.data.negation;
        let lever = self.state.syntax.levers().get(&Lever::NegationBeforeVerb);
        // One thing at a time.
        let busy = lever.is_some_and(|s| s.rival.is_some());
        if self.state.syntax.second_negator.is_some() {
            let fused = self.state.fused(Category::Negation);
            if !fused && self.happens(d.dropped_per_millennium) {
                self.enact(Cause::Drift, GrammarEvent::NegatorDropped);
            }
            return;
        }
        if busy || !self.happens(d.doubled_per_millennium) {
            return;
        }
        let taken = self.markers();
        let now = &self.now.words;
        let syntax = &self.state.syntax;
        let free = |c: &ConceptId| {
            let word = now.get(c).filter(|l| self.now.survivors.contains(l));
            word.is_some_and(|l| !taken.contains(l)) && syntax.negator.as_ref() != Some(c)
        };
        let words = self.cat.grammar.syntax.second_negators.iter();
        let words: Vec<_> = words.filter(|w| free(&w.value)).collect();
        let word = self.rng.choose_weighted(&words, |w| w.weight);
        if let Some(concept) = word.map(|w| w.value.clone()) {
            self.enact(Cause::Drift, GrammarEvent::NegationDoubled { concept });
        }
    }

    /// Verbs become marks of what is possible or necessary, and particles in
    /// time; such marks take on other meanings, and go.
    fn modals(&mut self) {
        let category = Category::Modality;
        let change = &self.cat.functions.change;
        for gram in self.ranges(category) {
            if self.happens(change.modal_lost) {
                self.drop_range(category, &gram);
            } else {
                self.shift_modal(&gram);
            }
        }
        for m in self.state.syntax.modals.clone() {
            let gram = m.gram.clone();
            if self.happens(change.modal_lost) {
                self.enact(Cause::Drift, GrammarEvent::AuxiliaryLost { gram });
            } else if self.happens(change.auxiliary_worn) {
                let cline = Cline {
                    category,
                    gram,
                    sources: vec![m.concept],
                    weight: 1,
                    affix: false,
                };
                let word = self.open(std::slice::from_ref(&cline)).pop();
                if let Some((_, source)) = word {
                    self.grammaticalize(Cause::Drift, &cline, source);
                }
            } else {
                self.shift_modal(&gram);
            }
        }
        if !self.happens(change.modal_arises) {
            return;
        }
        let mut taken = self.markers();
        let verbs = self.state.syntax.modals.iter();
        taken.extend(verbs.filter_map(|m| self.now.words.get(&m.concept)));
        let mut options: Vec<(Auxiliary, u32)> = Vec::new();
        for s in &self.cat.functions.modality.sources {
            let gram = Range::Modal(s.range()).gram();
            if !self.is_free(category, &gram, None) {
                continue;
            }
            for concept in &s.concepts {
                let word = self.now.words.get(concept);
                if word.is_some_and(|l| !taken.contains(l)) {
                    let (gram, concept) = (gram.clone(), concept.clone());
                    options.push((Auxiliary { gram, concept }, s.weight));
                }
            }
        }
        if let Some((auxiliary, _)) = self.rng.choose_weighted(&options, |(_, w)| *w).cloned() {
            self.enact(Cause::Drift, GrammarEvent::AuxiliaryArose { auxiliary });
        }
    }

    /// A modal takes in another flavour, or no longer tells its force.
    fn shift_modal(&mut self, gram: &Gram) {
        let category = Category::Modality;
        let change = &self.cat.functions.change;
        let Some(range) = Range::of(category, gram) else {
            return;
        };
        let to = if self.happens(change.modal_spreads) {
            range.spread()
        } else if self.happens(change.force_blurs) {
            range.blurred().into_iter().collect()
        } else {
            return;
        };
        if let Some(to) = self.next_range(category, gram, &to) {
            self.change_range(category, gram, to);
        }
    }

    /// The words that some particle or affix was made from.
    fn markers(&self) -> BTreeSet<LexemeId> {
        let live = self.state.exponents.iter().filter(|e| e.live);
        let sources = live.filter_map(|e| e.info.source.as_ref());
        sources.map(|s| s.lexeme).collect()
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
        // Nor does either of two negators move past the other.
        if lever == Lever::NegationBeforeVerb && syntax.second_negator.is_some() {
            return None;
        }
        let agreement = self.state.system(Category::Agreement).is_some();
        let like = Traits::of(syntax, agreement);
        let on = |ov: bool| data.share_on(lever, Traits { ov, ..like }).ppm();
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
        // difference between a common setting and a rare one, or between one
        // that a language may do without and one that it may not.
        let only_here = |share: u32| here >= share && there < share;
        let cause = if only_here(Probability::SCALE / 2 + 1)
            || only_here(self.data.drift.untenable.ppm())
        {
            Cause::Harmony
        } else {
            Cause::Drift
        };
        Some((Probability::from_ppm(here), cause))
    }

    /// Whether the order of verb and object is changing to one under which
    /// hardly any language has `lever` set so.
    fn untenable_soon(&self, lever: Lever, on: bool) -> bool {
        let syntax = &self.state.syntax;
        let contested = (syntax.levers().get(&Lever::VerbFinal)).is_some_and(|s| s.rival.is_some());
        let agreement = self.state.system(Category::Agreement).is_some();
        let like = Traits::of(syntax, agreement);
        let coming = Traits {
            ov: !like.ov,
            ..like
        };
        let share = self.cat.grammar.syntax.share_on(lever, coming);
        let without = if on {
            Probability::from_ppm(Probability::SCALE - share.ppm())
        } else {
            share
        };
        contested && without >= self.data.drift.untenable
    }

    /// Whether the present setting of a lever won on this branch, too short a
    /// time ago for another to compete with it.
    fn is_fresh(&self, lever: Lever) -> bool {
        let rest = self.data.drift.rest;
        self.log.iter().any(|c| {
            let won = matches!(c.event, GrammarEvent::RivalWon { lever: l, .. } if l == lever);
            won && c.date_bp - self.now.date_bp < rest
        })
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
            // An adjective that has just moved stays for a while, even if the
            // demonstrative and the numeral move on.
            let rests = lever == Lever::AdjectiveFirst && self.is_fresh(lever);
            let untenable = !lever.is_clausal() && share >= d.untenable && !rests;
            // It is the order of verb and object that drives it out.
            let cause = if untenable { Cause::Harmony } else { cause };
            if let Some(rival) = setting.rival {
                let now = (rival.niche, rival.share);
                self.rival(lever, cause, now, untenable, &places.survives);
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
            // While the order of verb and object is itself changing, nothing
            // moves to what the coming order does not tolerate.
            let ill_timed = !lever.is_clausal() && self.untenable_soon(lever, !set);
            // Nor to what the present order does not: it would have to go back.
            let hopeless =
                !lever.is_clausal() && share.ppm() <= Probability::SCALE - d.untenable.ppm();
            if !busy
                && !ill_timed
                && (untenable || !self.is_fresh(lever) && self.happens(rate))
                && !hopeless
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
                if untenable {
                    self.rival(lever, cause, (niche, share), true, &places.survives);
                }
            }
        }
    }

    /// What a rival does in the epoch. In an epoch cut short it may do
    /// nothing yet. Against a setting that is `untenable` it wins at once.
    fn rival(
        &mut self,
        lever: Lever,
        cause: Cause,
        (niche, share): (Niche, u8),
        untenable: bool,
        survives: &[Niche],
    ) {
        let d = &self.data.drift;
        let full = u64::from(self.cat.sound_changes.timing.epoch_years);
        let years = u64::from(self.now.years);
        if !self.rng.chance(Probability::ALWAYS.scaled(years, full)) {
            return;
        }
        let last = d.shares.last().is_none_or(|last| share >= *last);
        let early = u32::from(!last && !untenable);
        let weights = [d.advance, d.fade * early, d.settle * early];
        let event = match self.rng.weighted_index(&weights) {
            Some(1) => GrammarEvent::RivalFaded { lever },
            Some(2) => GrammarEvent::RivalSettled { lever },
            _ => match d.shares.iter().find(|&&s| s > share && !untenable) {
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

/// The value that two values whose range is told by their glosses become:
/// `None` for the values of other categories, `Some(None)` if no marker can
/// mean just what both do.
fn merged_range(category: Category, kept: &Gram, lost: &Gram) -> Option<Option<Gram>> {
    let unmarked = Range::unmarked(category)?;
    if kept.0 == unmarked {
        return Some(Some(kept.clone()));
    }
    let both = Range::of(category, kept).zip(Range::of(category, lost));
    Some(both.and_then(|(a, b)| a.joined(&b)).map(|r| r.gram()))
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
        GrammarEvent::Grammaticalized { category, .. }
        | GrammarEvent::ValueShifted { category, .. } => Some(*category),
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
    use crate::history::form::{Unit, segments};
    use crate::history::state::CellTrace;
    use crate::language::Language;
    use crate::rng::Seed;
    use crate::threads::side_by_side;

    fn catalogue() -> Catalogue {
        Catalogue::load_default().expect("data loads")
    }

    /// Languages of several families, worn by a branch's changes.
    fn languages(cat: &Catalogue) -> Vec<Language> {
        static LANGUAGES: std::sync::OnceLock<Vec<Language>> = std::sync::OnceLock::new();
        let made = LANGUAGES.get_or_init(|| {
            let seeds: Vec<u64> = (0..12).collect();
            let grown = side_by_side(&seeds, |s| crate::grow::grow(Seed(*s), cat).family);
            let children = grown.into_iter().flat_map(|f| f.root.children);
            children.map(|n| n.language).collect()
        });
        made.clone()
    }

    fn moment<'a>(language: &'a Language, survivors: &'a BTreeSet<LexemeId>) -> Moment<'a> {
        Moment {
            epoch: 1,
            date_bp: 1000,
            years: 500,
            words: words_in(&language.lexicon, (&[], &[]), 1),
            survivors,
            neighbours: Vec::new(),
            pace: 100,
            formation: &language.formation,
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
                // allophones, so none is lost or gained but a vowel
                // that parts it from an affix, which has no source.
                let count = |u: &[Unit]| u.iter().filter(|u| u.source.is_some()).count();
                let own = |c: &CellTrace| {
                    let mut stems = state.suppletive.iter();
                    let of =
                        |s: &Suppletion| s.lexeme == lexeme && c.value(s.category) == Some(&s.gram);
                    stems.find(|(s, _)| of(s)).map(|(_, u)| count(u))
                };
                let stem = count(state.lexeme(lexeme).expect("in the lexicon"));
                for c in &p.cells {
                    let stem = own(c).unwrap_or(stem);
                    let at = c.exponents.iter().position(Option::is_none);
                    let at = u16::try_from(at.expect("a stem")).expect("few morphemes");
                    let units = c.words.iter().flatten().filter(|u| u.morph == at);
                    let units = units.filter(|u| u.source.is_some());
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
                assert_eq!(w.gender.is_some(), noun && m.sorts_nouns());
                if let Some(g) = &w.gender {
                    let system = m.system(Category::Gender);
                    let system = system.or_else(|| m.system(Category::VerbGender));
                    assert!(system.is_some_and(|s| s.values.contains(g)), "{g}");
                    genders += 1;
                }
                let Some(host) = host else { continue };
                for spec in m.cell_specs(host, person_of(host, &w.concepts)) {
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
                categories
                    .iter()
                    .any(|s| s.category == Category::Case && s.values.contains(&accusative))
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
