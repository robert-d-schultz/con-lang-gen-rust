//! The view of a branch's grammatical history: the log's events, with the
//! steps of each word-order change gathered into one account.

use std::collections::BTreeMap;

use conlang_engine::grammar::catalogue::Host;
use conlang_engine::grammar::{self, Lever, Niche, Placement, Rival, Syntax};
use conlang_engine::history::{Cause, GrammarChange, GrammarEvent, History};
use conlang_engine::phonology::harmony::Side;
use conlang_engine::phonology::word::Word;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::shared::{glosses, host_name};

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
    pub before: String,
    pub after: String,
}

/// One grammatical change, as the template tells it. Fields that do not
/// bear on its `kind` are empty.
#[derive(Debug, Default, Serialize)]
pub struct GrammarItem {
    pub kind: &'static str,
    /// The years it took, as "1600–1100".
    pub dates: String,
    pub cause: &'static str,
    /// For a lever: the new setting and the old, as noun phrases.
    pub new: String,
    pub old: String,
    /// Whether the new setting is a plural noun.
    pub plural: bool,
    /// Where the new setting arose, unless it did so before the branch.
    pub niche: Option<&'static str>,
    /// Where the old setting survives.
    pub relic: Option<&'static str>,
    /// Whether a setting still competing is the commoner one.
    pub majority: bool,
    /// The sound law after which harmony no longer showed, if one did it.
    pub law: Option<usize>,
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
    /// The gloss of a levelled paradigm.
    pub gloss: String,
    pub examples: Vec<FormView>,
}

/// An exception to a word-order rule, or a setting that competes with it.
#[derive(Debug, Serialize)]
pub struct VariationView {
    pub setting: String,
    pub plural: bool,
    pub niche: &'static str,
    /// `exception`, `minority` or `majority`.
    pub kind: &'static str,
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
        Niche::SameSubject => "where the subject is that of the preceding clause",
    }
}

/// The two settings of a lever as noun phrases: its main one, then the
/// other.
fn settings(syntax: &Syntax, lever: Lever) -> (String, String) {
    if let Some(to) = syntax.order_with(lever) {
        let order = |o: &str| format!("{o} order");
        return (order(syntax.order().label()), order(to.label()));
    }
    let (on, off) = match lever {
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
        // A movement that another now hides leaves the order as it is.
        Lever::VerbFinal | Lever::VerbFronting | Lever::SubjectFinal | Lever::ObjectFronting => {
            ("the old order", "the new order")
        }
    };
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
                niche: niche_phrase(n),
                kind: "exception",
            });
        }
        if let Some(r) = &s.rival {
            out.push(VariationView {
                setting: settings(syntax, lever).1,
                plural: plural(lever),
                niche: niche_phrase(r.niche),
                kind: if r.share > 50 { "majority" } else { "minority" },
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
    history: &History,
    c: &GrammarChange,
) -> Vec<FormView> {
    c.examples
        .iter()
        .map(|e| FormView {
            gloss: word_gloss(record, parent, history, e.lexeme),
            grams: grammar::joined(&e.grams),
            before: joined(&e.before),
            after: joined(&e.after),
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

/// A competing setting whose outcome is not known yet.
struct Open {
    /// The epoch it arose in; `None` if before the branch.
    since: Option<u32>,
    rival: Rival,
}

/// Tells the grammatical changes of a branch, in the order they were
/// complete. A setting that arose and faded within it is passed over.
#[must_use]
pub fn build(record: &FamilyRecord, parent: &Language, history: &History) -> Vec<GrammarItem> {
    let gloss = |c| record.concepts.get(c).map(|i| i.gloss.clone());
    let span = |from: u32, to: u32| {
        let end = to.saturating_sub(history.epoch_years).max(history.end_bp);
        format!("{from}–{end}")
    };
    // The settings as they stand, followed through the log.
    let mut syntax = parent.grammar.syntax.clone();
    let mut categories: Vec<_> = parent
        .grammar
        .morphology
        .categories
        .iter()
        .map(|s| s.category)
        .collect();
    let mut open: BTreeMap<Lever, Open> = BTreeMap::new();
    for (&lever, s) in syntax.levers() {
        if let Some(r) = &s.rival {
            let rival = r.clone();
            open.insert(lever, Open { since: None, rival });
        }
    }
    let story = |syntax: &Syntax, lever: Lever, o: Option<&Open>, kind, now: u32| {
        let (old, new) = settings(syntax, lever);
        let since = o.and_then(|o| o.since);
        GrammarItem {
            kind,
            dates: span(since.unwrap_or(history.start_bp), now),
            new,
            old,
            plural: plural(lever),
            niche: o
                .filter(|o| o.since.is_some() || kind == "settled")
                .map(|o| niche_phrase(o.rival.niche)),
            ..GrammarItem::default()
        }
    };
    let mut out = Vec::new();
    for c in &history.grammar_changes {
        let plain = |kind| GrammarItem {
            kind,
            dates: span(c.date_bp, c.date_bp),
            cause: cause_key(c.cause),
            examples: examples(record, parent, history, c),
            ..GrammarItem::default()
        };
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
                open.insert(*lever, Open { since, rival });
            }
            GrammarEvent::RivalSpread { lever, share } => {
                if let Some(o) = open.get_mut(lever) {
                    o.rival.share = *share;
                }
            }
            GrammarEvent::RivalFaded { lever } => {
                let o = open.remove(lever);
                if o.as_ref().is_some_and(|o| o.since.is_none()) {
                    out.push(story(&syntax, *lever, o.as_ref(), "faded", c.date_bp));
                }
            }
            GrammarEvent::RivalSettled { lever } => {
                let o = open.remove(lever);
                out.push(story(&syntax, *lever, o.as_ref(), "settled", c.date_bp));
            }
            GrammarEvent::RivalWon { lever, relic, .. } => {
                let o = open.remove(lever);
                out.push(GrammarItem {
                    cause: cause_key(c.cause),
                    relic: relic.map(niche_phrase),
                    ..story(&syntax, *lever, o.as_ref(), "won", c.date_bp)
                });
                syntax.adjust(*lever, |s| s.value = !s.value);
            }
            GrammarEvent::RelicLost { lever, niche } => {
                let (new, old) = settings(&syntax, *lever);
                out.push(GrammarItem {
                    new,
                    old,
                    niche: Some(niche_phrase(*niche)),
                    ..plain("relic_lost")
                });
            }
            GrammarEvent::ValuesMerged {
                category,
                kept,
                lost,
                into,
            } => out.push(GrammarItem {
                category: category.label().to_owned(),
                grams: vec![kept.0.clone(), lost.0.clone()],
                into: (into != kept).then(|| into.0.clone()),
                ..plain("merged")
            }),
            GrammarEvent::CategoryLost { category } => {
                categories.retain(|x| x != category);
                out.push(GrammarItem {
                    category: category.label().to_owned(),
                    ..plain("lost")
                });
            }
            GrammarEvent::Grammaticalized {
                category,
                innovations,
                placement,
                host,
                ..
            } => {
                let new_category = !categories.contains(category);
                if new_category {
                    categories.push(*category);
                }
                out.push(GrammarItem {
                    category: category.label().to_owned(),
                    new_category,
                    placement: placement_phrase(*placement, *host),
                    markers: innovations
                        .iter()
                        .filter_map(|i| {
                            Some(MarkerView {
                                gram: i.gram.0.clone(),
                                gloss: gloss(&i.source.as_ref()?.concept)?,
                                form: i.word.as_ref()?.to_string(),
                            })
                        })
                        .collect(),
                    ..plain("grammaticalized")
                });
            }
            GrammarEvent::Bound { category } => out.push(GrammarItem {
                category: category.label().to_owned(),
                ..plain("bound")
            }),
            GrammarEvent::Levelled { lexeme } => out.push(GrammarItem {
                gloss: word_gloss(record, parent, history, *lexeme),
                ..plain("levelled")
            }),
            GrammarEvent::HarmonyLost { after } => out.push(GrammarItem {
                law: *after,
                ..plain("harmony_lost")
            }),
            GrammarEvent::AffixesLevelled { kept } => out.push(GrammarItem {
                kept: match kept {
                    Side::First => "first",
                    Side::Second => "second",
                },
                ..plain("affixes_levelled")
            }),
            GrammarEvent::QuestionParticle { source, last } => {
                syntax.set(Lever::QuestionParticleFinal, *last);
                out.push(GrammarItem {
                    gloss: gloss(&source.concept).unwrap_or_default(),
                    placement: if *last { "end" } else { "beginning" }.to_owned(),
                    ..plain("question")
                });
            }
        }
    }
    for (lever, o) in open {
        // One that came with the parent and gained nothing is no change.
        let unmoved = o.since.is_none()
            && parent
                .grammar
                .syntax
                .levers()
                .get(&lever)
                .is_some_and(|s| s.rival.as_ref() == Some(&o.rival));
        if !unmoved {
            out.push(GrammarItem {
                majority: o.rival.share > 50,
                ..story(&syntax, lever, Some(&o), "competing", history.end_bp)
            });
        }
    }
    out
}

/// The gloss of a paradigm's word, which the parent has unless it entered
/// on the branch.
fn word_gloss(
    record: &FamilyRecord,
    parent: &Language,
    history: &History,
    id: conlang_engine::lexicon::LexemeId,
) -> String {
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
