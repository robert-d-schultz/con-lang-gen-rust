//! The view of a branch's grammatical history: the log's events, with the
//! steps of each word-order change gathered into one account.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::construction::{Construction, Pattern};
use conlang_engine::grammar::functions::Range;
use conlang_engine::grammar::terms::{Category, Host, INCLUSIVE, Person};
use conlang_engine::grammar::{Lever, Niche, Placement, Rival, StemPlace, Syntax};
use conlang_engine::history::{Cause, GrammarChange, GrammarEvent, History};
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::catalogue::{ConceptId, Gram};
use conlang_engine::phonology::catalogue::Side;
use conlang_engine::phonology::word::Word;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::paradigm_view::telling_of_a_stage;
use crate::past_form::PastForms;
use crate::shared::{WordView, glosses, host_name, period_end};
use crate::{construction_view, dates, function_view};

/// The most examples of words levelled together.
const MAX_LEVELLED: usize = 3;

/// A word that became a marker.
#[derive(Debug, Serialize)]
pub struct MarkerView {
    pub gram: String,
    pub gloss: String,
    pub form: String,
}

/// A form before and after a change.
#[derive(Debug, Serialize)]
pub struct FormView {
    pub gloss: String,
    pub grams: String,
    /// What the earlier form expressed, where that is less: a value that the
    /// change brought into the language is not one it had before.
    pub earlier_grams: Option<String>,
    pub before: String,
    pub after: String,
}

/// One grammatical change, as the template tells it. Fields that do not
/// bear on its `kind` are empty.
#[derive(Debug, Default, Serialize)]
pub struct GrammarItem {
    pub kind: &'static str,
    /// The years it took, as "400–900 CE".
    pub dates: String,
    /// The first and the last of them.
    #[serde(skip)]
    pub years: (u32, u32),
    pub cause: &'static str,
    /// For a lever: the new setting and the old, as noun phrases.
    pub new: String,
    pub old: String,
    /// The forms of these at the time, where they are words by gloss.
    pub new_form: String,
    pub old_form: String,
    /// Whether the new setting is a plural noun.
    pub plural: bool,
    /// Where the new setting arose, unless it did so before the branch.
    pub niche: Option<&'static str>,
    /// Where the old setting survives.
    pub relic: Option<&'static str>,
    /// The neighbour whose language had the new setting already.
    pub neighbour: Option<String>,
    /// Whether a setting still competing is at the last step before it wins.
    pub level: bool,
    /// What a marker came to be used for beside what it was, and what it
    /// ceased to be used for; `None` where that does not tell the change.
    pub gained: Option<String>,
    pub ceased: Option<String>,
    /// The sound law after which harmony no longer showed, if one did it, or
    /// which set it up.
    pub law: Option<usize>,
    /// The two sets of vowels of a new harmony.
    pub sets: [Vec<String>; 2],
    /// Which shape levelled affixes kept.
    pub kept: &'static str,
    pub category: String,
    pub grams: Vec<String>,
    /// The name of a merged value, where it is a new one.
    pub into: Option<String>,
    pub markers: Vec<MarkerView>,
    /// What the markers became, as "a particle after the noun".
    pub placement: String,
    /// Whether the category is new, rather than a value of an old one.
    pub new_category: bool,
    /// The word that the change is about, and its form at the time.
    pub gloss: String,
    pub form: String,
    /// Whether another marker gave way to this one.
    pub taken: bool,
    /// The value that was given up for this one.
    pub dropped: Option<String>,
    /// The words whose paradigms were levelled in one period.
    pub words: Vec<WordView>,
    pub examples: Vec<FormView>,
}

/// An exception to a word-order rule, or a setting that competes with it.
#[derive(Debug, Serialize)]
pub struct VariationView {
    /// What it is about: `clause`, `modifier`, `determiner`, `relative`,
    /// `adposition`, `negation` or `question`.
    pub about: &'static str,
    pub setting: String,
    pub plural: bool,
    pub niche: &'static str,
    /// `exception`, `minority` or, if it is nearly as common as the main
    /// setting, `level`.
    pub kind: &'static str,
    /// The examples that are built with this setting, by id. A language need
    /// not have them all.
    pub examples: &'static [&'static str],
}

const fn niche_phrase(n: Niche) -> &'static str {
    match n {
        Niche::Subordinate => "in subordinate clauses",
        Niche::Question => "in questions",
        Niche::PronounObject => "with pronoun objects",
        Niche::Topic => "with topical objects",
        Niche::Emphasis => "under emphasis",
        Niche::PronounPossessor => "with pronoun possessors",
        Niche::CommonAdjective => "with a few common adjectives",
        Niche::NewAdposition => "among adpositions newly made from nouns and verbs",
        Niche::OldAdposition => "among a few old adpositions",
        Niche::LongModifier => "with long relative clauses",
        Niche::Prohibition => "in prohibitions",
        Niche::LowNumber => "with the numerals for one and two",
        Niche::SameSubject => "where the subject is that of the preceding clause",
    }
}

/// The example sentences in which a lever set apart in a niche shows.
const fn shown_by(lever: Lever, niche: Niche) -> &'static [&'static str] {
    match (lever, niche) {
        (_, Niche::CommonAdjective) => &["common_adjective"],
        (_, Niche::LowNumber) => &["low_numeral"],
        (_, Niche::LongModifier) => &["long_relative"],
        (_, Niche::Topic) => &["topic"],
        (Lever::DemonstrativeFirst, Niche::Emphasis) => &["emphatic_demonstrative"],
        (Lever::NumeralFirst, Niche::Emphasis) => &["emphatic_numeral"],
        (Lever::AdjectiveFirst, Niche::Emphasis) => &["emphatic_adjective"],
        (Lever::GenitiveFirst, Niche::Emphasis) => &["emphatic_genitive"],
        (Lever::NegationBeforeVerb, Niche::Emphasis) => &["emphatic_negation"],
        (Lever::WhInitial, Niche::Emphasis) => &["emphatic_question"],
        (Lever::QuestionParticleFinal, Niche::Emphasis) => &["emphatic_polar_question"],
        (Lever::WhInitial, Niche::Subordinate) => &["embedded_question"],
        (Lever::NegationBeforeVerb, Niche::Prohibition) => &["prohibition"],
        _ => &[],
    }
}

/// The two settings of a lever that no other bears on, on and off, as noun
/// phrases.
const fn pair(lever: Lever) -> (&'static str, &'static str) {
    match lever {
        Lever::Postpositions => ("postpositions", "prepositions"),
        Lever::GenitiveFirst => ("genitives before the noun", "genitives after the noun"),
        Lever::AdjectiveFirst => ("adjectives before the noun", "adjectives after the noun"),
        Lever::RelativeFirst => (
            "relative clauses before the noun",
            "relative clauses after the noun",
        ),
        Lever::WhInitial => ("clause-initial question words", "question words in situ"),
        Lever::NegationBeforeVerb => ("negation before the verb", "negation after the verb"),
        Lever::QuestionParticleFinal => (
            "a clause-final question particle",
            "a clause-initial question particle",
        ),
        Lever::ProDrop => ("omitted subject pronouns", "expressed subject pronouns"),
        Lever::DemonstrativeFirst => (
            "demonstratives before the noun",
            "demonstratives after the noun",
        ),
        Lever::NumeralFirst => ("numerals before the noun", "numerals after the noun"),
        // A movement that another now hides leaves the order as it is.
        Lever::VerbFinal | Lever::VerbFronting | Lever::SubjectFinal | Lever::ObjectFronting => {
            ("the old order", "the new order")
        }
    }
}

/// A setting of a lever of the noun phrase, as a noun phrase.
pub const fn setting(lever: Lever, on: bool) -> &'static str {
    let (yes, no) = pair(lever);
    if on { yes } else { no }
}

/// The two settings of a lever as noun phrases: its main one, then the
/// other.
fn settings(syntax: &Syntax, lever: Lever) -> (String, String) {
    if let Some(to) = syntax.order_with(lever) {
        let order = |o: &str| format!("{o} order");
        return (order(syntax.order().label()), order(to.label()));
    }
    let (on, off) = pair(lever);
    let pair = if syntax.is(lever) {
        (on, off)
    } else {
        (off, on)
    };
    (pair.0.to_owned(), pair.1.to_owned())
}

/// Whether a lever's settings read as plural nouns.
fn plural(lever: Lever) -> bool {
    !lever.is_clausal()
        && !matches!(
            lever,
            Lever::NegationBeforeVerb | Lever::QuestionParticleFinal
        )
}

/// The part of the syntax that a lever belongs to.
const fn about(lever: Lever) -> &'static str {
    match lever {
        Lever::GenitiveFirst | Lever::AdjectiveFirst => "modifier",
        Lever::DemonstrativeFirst | Lever::NumeralFirst => "determiner",
        Lever::RelativeFirst => "relative",
        Lever::Postpositions => "adposition",
        Lever::NegationBeforeVerb => "negation",
        Lever::WhInitial | Lever::QuestionParticleFinal => "question",
        Lever::ProDrop
        | Lever::VerbFinal
        | Lever::VerbFronting
        | Lever::SubjectFinal
        | Lever::ObjectFronting => "clause",
    }
}

/// Whether a competing setting is nearly as common as the main one.
const fn is_level(r: &Rival) -> bool {
    r.share >= 40
}

/// The exceptions and competing settings of a language's syntax.
#[must_use]
pub fn variation(syntax: &Syntax) -> Vec<VariationView> {
    let mut out = Vec::new();
    for (&lever, s) in syntax.levers() {
        for &n in &s.exceptions {
            let setting = if lever.is_clausal() {
                // A niche whose order comes out the same is no exception.
                if syntax.order_in(n) == syntax.order() {
                    continue;
                }
                format!("{} order", syntax.order_in(n).label())
            } else {
                settings(syntax, lever).1
            };
            out.push(VariationView {
                setting,
                plural: plural(lever),
                about: about(lever),
                niche: niche_phrase(n),
                kind: "exception",
                examples: shown_by(lever, n),
            });
        }
        if let Some(r) = &s.rival {
            out.push(VariationView {
                setting: settings(syntax, lever).1,
                plural: plural(lever),
                about: about(lever),
                niche: niche_phrase(r.niche),
                kind: if is_level(r) { "level" } else { "minority" },
                examples: shown_by(lever, r.niche),
            });
        }
    }
    out
}

const fn cause_key(c: Cause) -> &'static str {
    match c {
        Cause::Drift => "drift",
        Cause::Harmony => "harmony",
        Cause::CaseLoss => "case_loss",
        Cause::Erosion => "erosion",
        Cause::Analogy => "analogy",
        Cause::Forms => "forms",
    }
}

fn joined(words: &[Word]) -> String {
    words
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn examples(
    record: &FamilyRecord,
    parent: &Language,
    child: &Language,
    history: &History,
    c: &GrammarChange,
) -> Vec<FormView> {
    // A marker that wore away and was renewed is of a value as old as before.
    let new: Vec<&Gram> = match &c.event {
        GrammarEvent::Grammaticalized { innovations, .. } if c.cause != Cause::Erosion => {
            innovations.iter().map(|i| &i.gram).collect()
        }
        _ => Vec::new(),
    };
    let told = |grams: &[Gram]| telling_of_a_stage(&[parent, child], grams).join(".");
    c.examples
        .iter()
        .map(|e| {
            let old: Vec<Gram> = (e.grams.iter())
                .filter(|g| !new.contains(g))
                .cloned()
                .collect();
            let grams = told(&e.grams);
            FormView {
                gloss: word_gloss(record, parent, history, e.lexeme),
                earlier_grams: Some(told(&old)).filter(|old| *old != grams),
                grams,
                before: joined(&e.before),
                after: joined(&e.after),
            }
        })
        .collect()
}

fn placement_phrase(p: Placement, host: Host) -> String {
    let place = match p {
        Placement::Prefix => "a prefix on",
        Placement::Suffix => "a suffix on",
        Placement::ParticleBefore => "a particle before",
        Placement::ParticleAfter => "a particle after",
    };
    format!("{place} the {}", host_name(host))
}

/// What a marker of a category with ranges is called.
const fn range_name(c: Category) -> &'static str {
    match c {
        Category::Definiteness => "article",
        _ => "modal marker",
    }
}

/// A competing setting whose outcome is not known yet.
struct Open {
    /// The epoch it arose in; `None` if before the branch.
    since: Option<u32>,
    rival: Rival,
    /// The neighbour, by node id, that had the setting then.
    neighbour: Option<String>,
}

/// The changes of a branch being told, with the settings as they stand,
/// followed through the log.
struct Teller<'a> {
    record: &'a FamilyRecord,
    parent: &'a Language,
    child: &'a Language,
    history: &'a History,
    past: PastForms<'a>,
    name_of: &'a dyn Fn(&str) -> String,
    syntax: Syntax,
    /// The categories the language has, with their values.
    values: BTreeMap<Category, BTreeSet<Gram>>,
    open: BTreeMap<Lever, Open>,
    out: Vec<GrammarItem>,
}

impl Teller<'_> {
    fn gloss(&self, c: &ConceptId) -> Option<String> {
        self.record.concepts.get(c).map(|i| i.gloss.clone())
    }

    fn word_gloss(&self, id: LexemeId) -> String {
        word_gloss(self.record, self.parent, self.history, id)
    }

    fn span(&self, from: u32, to: u32) -> (u32, u32) {
        (from, period_end(self.history, to))
    }

    /// The side of the verb that the word joining the negator is on.
    fn beside_negator(&self) -> &'static str {
        if self.syntax.is(Lever::NegationBeforeVerb) {
            "after"
        } else {
            "before"
        }
    }

    /// A change that was complete in one epoch.
    fn plain(&self, c: &GrammarChange, kind: &'static str) -> GrammarItem {
        GrammarItem {
            kind,
            years: self.span(c.date_bp, c.date_bp),
            cause: cause_key(c.cause),
            examples: examples(self.record, self.parent, self.child, self.history, c),
            ..GrammarItem::default()
        }
    }

    /// What became of a competing setting by a date.
    fn story(&self, lever: Lever, o: Option<&Open>, kind: &'static str, now: u32) -> GrammarItem {
        let (old, new) = settings(&self.syntax, lever);
        let since = o.and_then(|o| o.since);
        GrammarItem {
            kind,
            years: self.span(since.unwrap_or(self.history.start_bp), now),
            new,
            old,
            plural: plural(lever),
            neighbour: o.and_then(|o| Some((self.name_of)(o.neighbour.as_ref()?))),
            niche: o
                .filter(|o| o.since.is_some() || kind == "settled")
                .map(|o| niche_phrase(o.rival.niche)),
            ..GrammarItem::default()
        }
    }

    fn tell(&mut self, c: &GrammarChange) {
        match &c.event {
            GrammarEvent::RivalArose { .. }
            | GrammarEvent::RivalSpread { .. }
            | GrammarEvent::RivalFaded { .. }
            | GrammarEvent::RivalSettled { .. }
            | GrammarEvent::RivalWon { .. }
            | GrammarEvent::RelicLost { .. } => self.rival(c),
            GrammarEvent::ValuesMerged { .. }
            | GrammarEvent::CategoryLost { .. }
            | GrammarEvent::Grammaticalized { .. }
            | GrammarEvent::Bound { .. }
            | GrammarEvent::RangeChanged { .. }
            | GrammarEvent::ValueShifted { .. }
            | GrammarEvent::AuxiliaryArose { .. }
            | GrammarEvent::AuxiliaryLost { .. } => self.marking(c),
            GrammarEvent::InclusiveArose { .. }
            | GrammarEvent::InclusiveLost { .. }
            | GrammarEvent::AgreementNumberLost { .. }
            | GrammarEvent::PronounsShowGender { .. } => self.pronouns(c),
            GrammarEvent::Levelled { .. }
            | GrammarEvent::StemChanged { .. }
            | GrammarEvent::SuppletionArose { .. }
            | GrammarEvent::SuppletionLost { .. }
            | GrammarEvent::ClassEmptied { .. }
            | GrammarEvent::HarmonyArose { .. }
            | GrammarEvent::HarmonyLost { .. }
            | GrammarEvent::AffixesLevelled { .. } => self.forms(c),
            GrammarEvent::QuestionParticle { .. }
            | GrammarEvent::PatternChanged { .. }
            | GrammarEvent::LinkerChanged { .. }
            | GrammarEvent::CopulaChanged { .. }
            | GrammarEvent::ReflexiveChanged { .. }
            | GrammarEvent::DegreeWordChanged { .. }
            | GrammarEvent::ClassifierArose { .. }
            | GrammarEvent::ClassifierLost { .. }
            | GrammarEvent::ClassifierUseGained { .. }
            | GrammarEvent::ClassifierUseLost { .. }
            | GrammarEvent::NegationDoubled { .. }
            | GrammarEvent::NegatorDropped => self.sentences(c),
        }
        c.event.enact_on(&mut self.syntax);
    }

    /// One setting of the syntax competes with another, and wins, settles or
    /// fades. Those still at it when the branch ends are told of there.
    fn rival(&mut self, c: &GrammarChange) {
        match &c.event {
            GrammarEvent::RivalArose {
                lever,
                niche,
                share,
            } => {
                let rival = Rival {
                    niche: *niche,
                    share: *share,
                };
                let since = Some(c.date_bp);
                let neighbour = c.neighbour.clone();
                self.open.insert(
                    *lever,
                    Open {
                        since,
                        rival,
                        neighbour,
                    },
                );
            }
            GrammarEvent::RivalSpread { lever, share } => {
                if let Some(o) = self.open.get_mut(lever) {
                    o.rival.share = *share;
                }
            }
            GrammarEvent::RivalFaded { lever } => {
                let o = self.open.remove(lever);
                if o.as_ref().is_some_and(|o| o.since.is_none()) {
                    self.out
                        .push(self.story(*lever, o.as_ref(), "faded", c.date_bp));
                }
            }
            GrammarEvent::RivalSettled { lever } => {
                let o = self.open.remove(lever);
                self.out
                    .push(self.story(*lever, o.as_ref(), "settled", c.date_bp));
            }
            GrammarEvent::RivalWon { lever, relic, .. } => {
                let o = self.open.remove(lever);
                self.out.push(GrammarItem {
                    cause: cause_key(c.cause),
                    relic: relic.map(niche_phrase),
                    ..self.story(*lever, o.as_ref(), "won", c.date_bp)
                });
            }
            GrammarEvent::RelicLost { lever, niche } => {
                let (new, old) = settings(&self.syntax, *lever);
                self.out.push(GrammarItem {
                    new,
                    old,
                    niche: Some(niche_phrase(*niche)),
                    ..self.plain(c, "relic_lost")
                });
            }
            _ => {}
        }
    }

    /// Categories and the values they mark come and go.
    fn marking(&mut self, c: &GrammarChange) {
        match &c.event {
            GrammarEvent::ValuesMerged {
                category,
                kept,
                lost,
                into,
            } if Range::unmarked(*category) == Some(kept.0.as_str()) => {
                self.out.push(GrammarItem {
                    category: range_name(*category).to_owned(),
                    grams: vec![lost.0.clone()],
                    old: function_view::covers(*category, lost).unwrap_or_default(),
                    ..self.plain(c, "marker_lost")
                })
            }
            GrammarEvent::ValuesMerged {
                category,
                kept,
                lost,
                into,
            } => {
                if let Some(values) = self.values.get_mut(category) {
                    values.retain(|g| g != kept && g != lost);
                    values.insert(into.clone());
                }
                self.out.push(GrammarItem {
                    category: category.label().to_owned(),
                    grams: vec![kept.0.clone(), lost.0.clone()],
                    into: (into != kept).then(|| into.0.clone()),
                    ..self.plain(c, "merged")
                });
            }
            GrammarEvent::CategoryLost { category } => {
                self.values.remove(category);
                self.out.push(GrammarItem {
                    category: category.label().to_owned(),
                    ..self.plain(c, "lost")
                });
            }
            GrammarEvent::Grammaticalized {
                category,
                innovations,
                placement,
                host,
                ..
            } => {
                let new_category = !self.values.contains_key(category);
                let values = self.values.entry(*category).or_default();
                let rest = |values: &BTreeSet<Gram>| {
                    let all: Vec<Gram> = values.iter().cloned().collect();
                    category.name_of_rest(&all)
                };
                let was = rest(values);
                values.extend(innovations.iter().map(|i| i.gram.clone()));
                let renamed =
                    rest(values).filter(|name| !new_category && Some(name) != was.as_ref());
                let mut item = self.plain(c, "grammaticalized");
                // A particle is the same with every form of the word.
                let new = innovations.iter().filter(|i| i.source.is_some()).count();
                if placement.is_particle() && new == 1 {
                    item.examples.truncate(1);
                }
                self.out.push(GrammarItem {
                    category: category.label().to_owned(),
                    new_category,
                    into: renamed.map(|g| g.0),
                    placement: placement_phrase(*placement, *host),
                    markers: innovations
                        .iter()
                        .filter_map(|i| {
                            Some(MarkerView {
                                gram: i.gram.0.clone(),
                                gloss: self.gloss(&i.source.as_ref()?.concept)?,
                                form: i.word.as_ref()?.to_string(),
                            })
                        })
                        .collect(),
                    ..item
                });
            }
            GrammarEvent::Bound { category } => self.out.push(GrammarItem {
                category: category.label().to_owned(),
                ..self.plain(c, "bound")
            }),
            GrammarEvent::RangeChanged { category, from, to } => {
                let (gained, ceased) = function_view::moved(*category, from, to).unzip();
                let told = |s: Option<String>| s.filter(|s| !s.is_empty());
                self.out.push(GrammarItem {
                    category: range_name(*category).to_owned(),
                    grams: vec![from.0.clone(), to.0.clone()],
                    old: function_view::covers(*category, from).unwrap_or_default(),
                    new: function_view::covers(*category, to).unwrap_or_default(),
                    gained: told(gained),
                    ceased: told(ceased),
                    ..self.plain(c, "range")
                });
            }
            GrammarEvent::ValueShifted {
                category,
                from,
                into,
                to,
                unmarked,
                dropped,
            } => {
                let new_category = !self.values.contains_key(into);
                if let Some(old) = self.values.get_mut(category) {
                    old.remove(from);
                    old.retain(|g| dropped.as_ref() != Some(g));
                }
                let values = self.values.entry(*into).or_default();
                let taken = !values.insert(to.clone());
                // A category that has only its unmarked value is none.
                let left = self.values.get(category).map_or(0, BTreeSet::len);
                let lost = into != category && left < 2;
                if lost {
                    self.values.remove(category);
                }
                let name = |g: &Gram| self.record.abbreviations.get(&g.0).cloned();
                self.out.push(GrammarItem {
                    category: category.label().to_owned(),
                    grams: vec![from.0.clone(), to.0.clone()],
                    old: name(from).unwrap_or_default(),
                    new: name(to).unwrap_or_default(),
                    new_category,
                    taken,
                    ceased: lost.then(|| category.label().to_owned()),
                    gained: new_category.then(|| into.label().to_owned()),
                    into: unmarked.as_ref().map(|g| g.0.clone()),
                    dropped: dropped.as_ref().map(|g| g.0.clone()),
                    ..self.plain(c, "value_shifted")
                });
            }
            GrammarEvent::AuxiliaryArose { auxiliary } => self.out.push(GrammarItem {
                gloss: self.gloss(&auxiliary.concept).unwrap_or_default(),
                form: self.past.for_concept(&auxiliary.concept, c.epoch),
                grams: vec![auxiliary.gram.0.clone()],
                new: function_view::covers(Category::Modality, &auxiliary.gram).unwrap_or_default(),
                ..self.plain(c, "auxiliary")
            }),
            GrammarEvent::AuxiliaryLost { gram } => self.out.push(GrammarItem {
                category: range_name(Category::Modality).to_owned(),
                grams: vec![gram.0.clone()],
                old: function_view::covers(Category::Modality, gram).unwrap_or_default(),
                ..self.plain(c, "marker_lost")
            }),
            _ => {}
        }
    }

    /// What pronouns tell apart changes, and what the verb tells with them.
    fn pronouns(&mut self, c: &GrammarChange) {
        let word = |concept: &str| {
            let concept = ConceptId(concept.to_owned());
            self.past.for_concept(&concept, c.epoch)
        };
        let agrees = self.values.contains_key(&Category::Agreement);
        let item = match &c.event {
            GrammarEvent::InclusiveArose { .. } => GrammarItem {
                new_form: word(INCLUSIVE),
                old_form: word(Person::Pl1.concept()),
                ..self.plain(c, "inclusive")
            },
            GrammarEvent::InclusiveLost { .. } => GrammarItem {
                old_form: word(INCLUSIVE),
                new_form: word(Person::Pl1.concept()),
                plural: agrees && self.parent.grammar.has_clusivity(),
                ..self.plain(c, "inclusive_lost")
            },
            GrammarEvent::AgreementNumberLost { number } => GrammarItem {
                grams: vec![number.0.clone()],
                ..self.plain(c, "agreement_number")
            },
            _ => GrammarItem {
                form: word(Person::Sg3.concept()),
                ..self.plain(c, "pronoun_gender")
            },
        };
        self.out.push(item);
    }

    /// The forms of words are remade.
    fn forms(&mut self, c: &GrammarChange) {
        match &c.event {
            GrammarEvent::Levelled { lexeme } => {
                let word = WordView {
                    form: self.past.of(*lexeme, c.epoch).unwrap_or_default(),
                    gloss: self.word_gloss(*lexeme),
                };
                let new = self.plain(c, "levelled");
                let same = |i: &&mut GrammarItem| i.kind == new.kind && i.years == new.years;
                match self.out.iter_mut().find(same) {
                    Some(item) => {
                        // One example of each word does for several.
                        if item.words.len() == 1 {
                            item.examples.truncate(1);
                        }
                        if item.examples.len() < MAX_LEVELLED {
                            item.examples.extend(new.examples.into_iter().next());
                        }
                        item.words.push(word);
                    }
                    None => self.out.push(GrammarItem {
                        words: vec![word],
                        ..new
                    }),
                }
            }
            GrammarEvent::StemChanged { gram, place, .. } => self.out.push(GrammarItem {
                grams: vec![gram.0.clone()],
                placement: match place {
                    StemPlace::FirstVowel | StemPlace::LastVowel => "vowel",
                    StemPlace::FirstConsonant | StemPlace::LastConsonant => "consonant",
                }
                .to_owned(),
                ..self.plain(c, "stem_changed")
            }),
            GrammarEvent::SuppletionArose {
                lexeme,
                from,
                gram,
                stem,
                ..
            } => self.out.push(GrammarItem {
                gloss: self.word_gloss(*lexeme),
                form: self.past.of(*lexeme, c.epoch).unwrap_or_default(),
                grams: vec![gram.0.clone()],
                markers: vec![MarkerView {
                    gram: gram.0.clone(),
                    gloss: self.gloss(&from.concept).unwrap_or_default(),
                    form: stem.to_string(),
                }],
                ..self.plain(c, "suppletion")
            }),
            GrammarEvent::SuppletionLost { lexeme } => self.out.push(GrammarItem {
                gloss: self.word_gloss(*lexeme),
                form: self.past.of(*lexeme, c.epoch).unwrap_or_default(),
                ..self.plain(c, "suppletion_lost")
            }),
            GrammarEvent::ClassEmptied { class, kept } => {
                let classes = &self.parent.grammar.morphology.classes;
                let host = classes.iter().find(|c| c.id == *class).map(|c| c.host);
                let kept = kept.iter().filter(|id| {
                    self.parent
                        .lexicon
                        .get(**id)
                        .is_some_and(|l| l.class == Some(*class))
                });
                self.out.push(GrammarItem {
                    category: host.map(host_name).unwrap_or_default().to_owned(),
                    markers: kept
                        .map(|id| MarkerView {
                            gram: String::new(),
                            gloss: self.word_gloss(*id),
                            form: self.past.of(*id, c.epoch).unwrap_or_default(),
                        })
                        .collect(),
                    ..self.plain(c, "class_emptied")
                });
            }
            GrammarEvent::HarmonyArose { harmony } => self.out.push(GrammarItem {
                law: Some(self.history.sound_changes.len()),
                sets: [&harmony.first, &harmony.second]
                    .map(|s| s.iter().map(ToString::to_string).collect()),
                ..self.plain(c, "harmony_arose")
            }),
            GrammarEvent::HarmonyLost { after } => self.out.push(GrammarItem {
                law: *after,
                ..self.plain(c, "harmony_lost")
            }),
            GrammarEvent::AffixesLevelled { kept } => self.out.push(GrammarItem {
                kept: match kept {
                    Side::First => "first",
                    Side::Second => "second",
                },
                ..self.plain(c, "affixes_levelled")
            }),
            _ => {}
        }
    }

    /// Sentences are put together in another way.
    fn sentences(&mut self, c: &GrammarChange) {
        match &c.event {
            GrammarEvent::QuestionParticle { source, last } => {
                self.out.push(GrammarItem {
                    gloss: self.gloss(&source.concept).unwrap_or_default(),
                    form: self.past.of(source.lexeme, c.epoch).unwrap_or_default(),
                    placement: if *last { "end" } else { "beginning" }.to_owned(),
                    ..self.plain(c, "question")
                });
            }
            GrammarEvent::PatternChanged {
                construction,
                from,
                to,
            } => {
                // That the verb begins or ceases to agree with objects is
                // told as the category's gain or loss.
                let begins = from.is_none() && *to == Some(Pattern::Every);
                let known = begins || to.is_none();
                if *construction == Construction::ObjectIndexing && known {
                    return;
                }
                let how = |p: &Option<Pattern>| {
                    let text = p.map(|p| construction_view::manner(*construction, p));
                    text.unwrap_or_default().to_owned()
                };
                self.out.push(GrammarItem {
                    category: construction_view::name(*construction).to_owned(),
                    new: how(to),
                    old: how(from),
                    ..self.plain(c, "pattern")
                });
            }
            GrammarEvent::LinkerChanged { linker, from, to } => {
                let word = |c: &Option<ConceptId>| {
                    let word = c.as_ref().and_then(|c| self.gloss(c));
                    word.unwrap_or_default()
                };
                let form = |concept: &Option<ConceptId>| {
                    let concept = concept.as_ref();
                    concept.map_or_else(String::new, |x| self.past.for_concept(x, c.epoch))
                };
                self.out.push(GrammarItem {
                    category: construction_view::clauses(*linker).to_owned(),
                    new: word(to),
                    old: word(from),
                    new_form: form(to),
                    old_form: form(from),
                    ..self.plain(c, "linker")
                });
            }
            GrammarEvent::CopulaChanged { from, to } => {
                let word = |c: &ConceptId| self.gloss(c).unwrap_or_default();
                self.out.push(GrammarItem {
                    new: word(&to.concept),
                    old: from.as_ref().map(|c| word(&c.concept)).unwrap_or_default(),
                    new_form: self.past.for_concept(&to.concept, c.epoch),
                    ..self.plain(c, "copula")
                });
            }
            GrammarEvent::ReflexiveChanged { from, to }
            | GrammarEvent::DegreeWordChanged { from, to } => {
                let word = |c: &ConceptId| self.gloss(c).unwrap_or_default();
                let kind = match c.event {
                    GrammarEvent::ReflexiveChanged { .. } => "reflexive",
                    _ => "degree",
                };
                self.out.push(GrammarItem {
                    new: word(to),
                    old: from.as_ref().map(word).unwrap_or_default(),
                    new_form: self.past.for_concept(to, c.epoch),
                    ..self.plain(c, kind)
                });
            }
            GrammarEvent::ClassifierArose { classifier } => {
                let view = construction_view::classifier(self.record, self.parent, classifier);
                self.out.push(GrammarItem {
                    gloss: view.gloss,
                    form: self.past.for_concept(&classifier.concept, c.epoch),
                    category: view.counts,
                    new_category: classifier.groups.is_empty(),
                    ..self.plain(c, "classifier")
                });
            }
            GrammarEvent::NegationDoubled { concept } => self.out.push(GrammarItem {
                gloss: self.gloss(concept).unwrap_or_default(),
                form: self.past.for_concept(concept, c.epoch),
                placement: self.beside_negator().to_owned(),
                ..self.plain(c, "negation_doubled")
            }),
            GrammarEvent::NegatorDropped => {
                let second = self.syntax.second_negator.clone();
                let gloss = second.as_ref().and_then(|c| self.gloss(c));
                self.out.push(GrammarItem {
                    gloss: gloss.unwrap_or_default(),
                    form: second.map_or_else(String::new, |x| self.past.for_concept(&x, c.epoch)),
                    placement: self.beside_negator().to_owned(),
                    ..self.plain(c, "negator_dropped")
                });
            }
            GrammarEvent::ClassifierLost { concept } => self.out.push(GrammarItem {
                gloss: self.gloss(concept).unwrap_or_default(),
                form: self.past.for_concept(concept, c.epoch),
                ..self.plain(c, "classifier_lost")
            }),
            GrammarEvent::ClassifierUseGained { usage } => self.out.push(GrammarItem {
                new: function_view::usage(*usage).to_owned(),
                ..self.plain(c, "classifier_use")
            }),
            GrammarEvent::ClassifierUseLost { usage } => self.out.push(GrammarItem {
                old: function_view::usage(*usage).to_owned(),
                ..self.plain(c, "classifier_use_lost")
            }),
            _ => {}
        }
    }

    /// The settings that still compete when the branch ends.
    fn unsettled(&mut self) {
        for (lever, o) in std::mem::take(&mut self.open) {
            // One that came with the parent and gained nothing is no change.
            let had = self.parent.grammar.syntax.levers().get(&lever);
            let had = had.and_then(|s| s.rival.as_ref());
            if o.since.is_none() && had == Some(&o.rival) {
                continue;
            }
            self.out.push(GrammarItem {
                level: is_level(&o.rival),
                ..self.story(lever, Some(&o), "competing", self.history.end_bp)
            });
        }
    }
}

/// Tells together what happened to several categories alike in one period:
/// that they were lost, or that the same values of them merged.
fn gathered(items: Vec<GrammarItem>) -> Vec<GrammarItem> {
    let mut out: Vec<(GrammarItem, Vec<String>)> = Vec::new();
    for item in items {
        let alike = |o: &GrammarItem| {
            ["lost", "merged", "bound"].contains(&o.kind)
                && (o.kind, o.years, o.cause) == (item.kind, item.years, item.cause)
                && (&o.grams, &o.into) == (&item.grams, &item.into)
        };
        match out.iter_mut().find(|(o, _)| alike(o)) {
            Some((_, categories)) => categories.push(item.category),
            None => {
                let categories = vec![item.category.clone()];
                out.push((item, categories));
            }
        }
    }
    let joined = |(mut item, mut categories): (GrammarItem, Vec<String>)| {
        item.plural = item.plural || categories.len() > 1;
        // The pronouns' case is one category with that of the nouns to a
        // reader, but two to the engine.
        let pronouns = Category::PronounCase.label();
        let case = Category::Case.label();
        if categories.iter().any(|c| c == case) && categories.iter().any(|c| c == pronouns) {
            categories.retain(|c| c != pronouns);
            item.plural = categories.len() > 1;
            for c in categories.iter_mut().filter(|c| *c == case) {
                "case (of nouns and pronouns alike)".clone_into(c);
            }
        }
        item.category = function_view::listed(&categories, "and");
        item
    };
    out.into_iter().map(joined).collect()
}

/// Tells the grammatical changes of a branch, the first to begin first. A
/// setting that arose and faded within it is passed over.
#[must_use]
pub fn build(
    record: &FamilyRecord,
    parent: &Language,
    child: &Language,
    history: &History,
    name_of: &dyn Fn(&str) -> String,
) -> Vec<GrammarItem> {
    let syntax = parent.grammar.syntax.clone();
    let rivals = syntax.levers().iter().filter_map(|(&lever, s)| {
        let open = Open {
            since: None,
            rival: s.rival.clone()?,
            neighbour: None,
        };
        Some((lever, open))
    });
    let open = rivals.collect();
    let categories = parent.grammar.morphology.categories.iter();
    let mut teller = Teller {
        record,
        parent,
        child,
        history,
        past: PastForms::new(parent, child, history),
        name_of,
        syntax,
        values: categories
            .map(|s| (s.category, s.values.iter().cloned().collect()))
            .collect(),
        open,
        out: Vec::new(),
    };
    for c in &history.grammar_changes {
        teller.tell(c);
    }
    teller.unsettled();
    let mut out = gathered(teller.out);
    out.sort_by_key(|i| std::cmp::Reverse(i.years));
    for item in &mut out {
        item.dates = dates::span(item.years.0, item.years.1);
    }
    out
}

/// The gloss of a paradigm's word, which the parent has unless it entered
/// on the branch.
fn word_gloss(record: &FamilyRecord, parent: &Language, history: &History, id: LexemeId) -> String {
    let concepts: Vec<_> = match parent.lexicon.get(id) {
        Some(l) => l.concepts.clone(),
        None => history
            .lexical_changes
            .iter()
            .filter(|c| c.new == id)
            .map(|c| c.concept.clone())
            .collect(),
    };
    glosses(record, &concepts)
}
