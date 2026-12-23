//! Grammatical change on a branch (DESIGN.md "M4 as built"): rival settings of
//! the syntactic levers, the grammar's answers to erosion, new markers made
//! from words, and analogical levelling.
//!
//! This module draws the events; [`super::state`] applies them. An event
//! holds everything that was drawn, so the log alone can be replayed.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::lexical::{LexicalChange, Successor};
use super::state::State;
use crate::data::Catalogue;
use crate::grammar::catalogue::{BasicOrder, Category, Gram, Host, PolarQuestion};
use crate::grammar::{Lever, Niche, PARADIGM_CONCEPTS, Placement, Source};
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::{LexemeId, Lexicon};
use crate::phonology::word::Word;
use crate::rng::{Probability, Stream};

/// How many example forms an event keeps.
const EXAMPLES: usize = 3;

/// `data/grammar_change.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrammarChangeData {
    pub drift: Drift,
    pub erosion: Erosion,
    pub disuse: Vec<Disuse>,
    pub levelling: Levelling,
    pub grammaticalization: Grammaticalization,
    pub clines: Vec<Cline>,
    pub agreement: AgreementSource,
}

/// How levers shift.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drift {
    pub rival_per_millennium: Probability,
    pub harmony_percent: u32,
    pub clause_percent: u32,
    /// Weights of what a rival does in an epoch.
    pub advance: u32,
    pub fade: u32,
    pub settle: u32,
    /// The steps of a rival's share, in percent.
    pub shares: Vec<u8>,
    pub relic: Probability,
    pub relic_lost_per_millennium: Probability,
    pub case_loss_percent: u32,
    pub niches: Vec<LeverNiches>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeverNiches {
    pub levers: Vec<Lever>,
    pub arises: Vec<Niche>,
    pub survives: Vec<Niche>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Erosion {
    pub respond_per_millennium: Probability,
    /// Weights of the two responses.
    pub renew: u32,
    pub merge: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disuse {
    pub gram: Gram,
    pub per_millennium: Probability,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levelling {
    /// By frequency class, 1 to 5.
    pub per_millennium: [Probability; 5],
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grammaticalization {
    pub new_category_per_millennium: Probability,
    pub lost_category_per_millennium: Probability,
    pub new_value_per_millennium: Probability,
    pub bind_per_millennium: Probability,
    pub bind_isolating_per_millennium: Probability,
    pub question_particle_per_millennium: Probability,
    pub question_sources: Vec<ConceptId>,
}

/// A path from words to a grammatical value.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cline {
    pub category: Category,
    pub gram: Gram,
    pub sources: Vec<ConceptId>,
    pub weight: u32,
    /// Whether the word becomes an affix at once.
    #[serde(default)]
    pub affix: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgreementSource {
    pub unmarked: Gram,
    pub pronouns: Vec<Pronoun>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pronoun {
    pub gram: Gram,
    pub source: ConceptId,
}

impl GrammarChangeData {
    /// Checks what the types cannot: that every lever has niches to arise
    /// in, and that shares grow and stay below the whole.
    pub fn validate(&self) -> Result<(), String> {
        for lever in Lever::ALL {
            let n = self.drift.niches.iter().find(|n| n.levers.contains(&lever));
            if n.is_none_or(|n| n.arises.is_empty()) {
                return Err(format!("drift.niches: nowhere for {lever:?} to arise"));
            }
        }
        let s = &self.drift.shares;
        if s.is_empty() || s.windows(2).any(|w| w[0] >= w[1]) || s.iter().any(|&x| x >= 100) {
            return Err("drift.shares must grow and stay below 100".to_owned());
        }
        if let Some(c) = self.clines.iter().find(|c| c.sources.is_empty()) {
            return Err(format!("the cline to {} has no sources", c.gram));
        }
        Ok(())
    }
}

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
    /// A word became the particle of polar questions.
    QuestionParticle {
        source: Source,
        /// Whether it ends the clause.
        last: bool,
    },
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
}

/// Which lexeme expresses each concept in an epoch.
pub(super) fn words_in(
    parent: &Lexicon,
    changes: &[LexicalChange],
    epoch: u32,
) -> BTreeMap<ConceptId, LexemeId> {
    let mut out: BTreeMap<ConceptId, LexemeId> = parent
        .lexemes
        .iter()
        .flat_map(|l| l.concepts.iter().map(|c| (c.clone(), l.id)))
        .collect();
    for c in changes.iter().filter(|c| c.epoch <= epoch) {
        debug_assert!(!matches!(c.successor, Successor::NewWord { .. }) || c.new != c.old);
        out.insert(c.concept.clone(), c.new);
    }
    out
}

/// A chance scaled by another, or by a count out of a hundred.
fn scaled(p: Probability, by: u64, out_of: u64) -> Probability {
    let ppm = u64::from(p.ppm()) * by / out_of.max(1);
    Probability::from_ppm(u32::try_from(ppm).unwrap_or(Probability::SCALE))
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
    d.erosion();
    d.disuse();
    d.abandonment();
    d.levelling();
    d.binding();
    d.new_values();
    d.question_particle();
    d.drift();
}

impl<'a> Draw<'a, '_, '_> {
    /// Whether something with this chance per millennium happens in the
    /// epoch.
    fn happens(&mut self, per_millennium: Probability) -> bool {
        self.rng
            .chance(scaled(per_millennium, u64::from(self.now.years), 1000))
    }

    fn enact(&mut self, cause: Cause, event: GrammarEvent) {
        let before = match event {
            GrammarEvent::Grammaticalized { .. }
            | GrammarEvent::Bound { .. }
            | GrammarEvent::Levelled { .. } => Some(self.state.clone()),
            _ => None,
        };
        self.state.enact(&event);
        let examples = before.map_or_else(Vec::new, |b| examples(&b, self.state, &event));
        self.log.push(GrammarChange {
            epoch: self.now.epoch,
            date_bp: self.now.date_bp,
            cause,
            event,
            examples,
        });
    }

    /// The categories the language has now.
    fn categories(&self) -> Vec<Category> {
        let systems = &self.state.morphology.categories;
        systems.iter().map(|s| s.category).collect()
    }

    fn erosion(&mut self) {
        for category in self.categories() {
            let Some(values) = self.state.system(category).map(|s| s.values.clone()) else {
                continue;
            };
            if category == Category::Agreement || values.len() < 3 {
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
        let into = if category == Category::Case && core {
            Gram("CMN".to_owned())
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
            if !self.happens(d.per_millennium) {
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
        for c in &self.cat.grammar.categories {
            let without = Probability::SCALE - c.p.ppm();
            let rate = scaled(rate, u64::from(without), u64::from(Probability::SCALE));
            if self.state.system(c.name).is_some() && self.happens(rate) {
                let category = c.name;
                self.enact(Cause::Drift, GrammarEvent::CategoryLost { category });
            }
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
            let frequency = self
                .now
                .words
                .iter()
                .filter(|(_, l)| **l == lexeme)
                .filter_map(|(c, _)| self.cat.lexicon.concept(c))
                .map(|c| c.frequency)
                .min()
                .unwrap_or(1);
            let class = usize::from(frequency.clamp(1, 5) - 1);
            if self.happens(self.data.levelling.per_millennium[class]) {
                self.enact(Cause::Analogy, GrammarEvent::Levelled { lexeme });
            }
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
            .categories
            .iter()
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
        for c in &self.cat.grammar.categories {
            let is_new = self.state.system(c.name).is_none();
            let rate = if is_new {
                scaled(
                    g.new_category_per_millennium,
                    u64::from(c.p.ppm()),
                    u64::from(Probability::SCALE),
                )
            } else {
                g.new_value_per_millennium
            };
            if self.state.fused(c.name) || !self.happens(rate) {
                continue;
            }
            if c.name == Category::Agreement {
                if is_new {
                    self.agreement();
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
            .collect();
        self.introduce(cause, category, host, innovations, placement);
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
        let mut categories = self.cat.grammar.categories.iter();
        categories.find(|c| c.name == category).map(|c| c.pos)
    }

    /// The lexemes to show for a word class that starts to inflect.
    fn sample_paradigms(&self, host: Host) -> Vec<NewParadigm> {
        let mut out: Vec<NewParadigm> = Vec::new();
        let (_, concepts) = PARADIGM_CONCEPTS[usize::from(host == Host::Verb)];
        for concept in concepts {
            let Some(c) = self.cat.lexicon.concept(&ConceptId(concept.to_owned())) else {
                continue;
            };
            let Some(&lexeme) = self.now.words.get(&c.id) else {
                continue;
            };
            let fresh = !out.iter().any(|p| p.lexeme == lexeme);
            if out.len() < 2 && fresh && self.now.survivors.contains(&lexeme) {
                let gloss = c.short_gloss().to_owned();
                out.push(NewParadigm { lexeme, gloss });
            }
        }
        out
    }

    /// Subject pronouns join the verb.
    fn agreement(&mut self) {
        if !self.has_affixes() {
            return;
        }
        let data = &self.data.agreement;
        let inclusive = self.now.words.contains_key(&ConceptId("we_incl".into()));
        let mut innovations = vec![Innovation {
            gram: data.unmarked.clone(),
            source: None,
            word: None,
        }];
        let mut forms = BTreeSet::new();
        for p in &data.pronouns {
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
                gram: p.gram.clone(),
                word: self.word(&source),
                source: Some(source),
            });
        }
        let placement = placement(true, self.state.morphology.suffixing);
        self.introduce(
            Cause::Drift,
            Category::Agreement,
            Host::Verb,
            innovations,
            placement,
        );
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
                return Some((scaled(share, more, 100), Cause::CaseLoss));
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
            let rate = scaled(
                scaled(d.rival_per_millennium, u64::from(pace), 100),
                u64::from(share.ppm()),
                u64::from(Probability::SCALE),
            );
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
            }
        }
    }

    /// What a rival does in the epoch. In an epoch cut short it may do
    /// nothing yet.
    fn rival(&mut self, lever: Lever, cause: Cause, niche: Niche, share: u8, survives: &[Niche]) {
        let d = &self.data.drift;
        let full = u64::from(self.cat.sound_changes.timing.epoch_years);
        let years = u64::from(self.now.years);
        if !self.rng.chance(scaled(Probability::ALWAYS, years, full)) {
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
    use crate::history::form::segments;
    use crate::record::Language;
    use crate::rng::Seed;

    fn catalogue() -> Catalogue {
        Catalogue::load_default().expect("data loads")
    }

    /// Languages of several families, worn by a branch's changes.
    fn languages(cat: &Catalogue) -> Vec<Language> {
        (0..12)
            .flat_map(|s| crate::generate(Seed(s), cat).root.children)
            .map(|n| n.language)
            .collect()
    }

    fn moment<'a>(language: &Language, survivors: &'a BTreeSet<LexemeId>) -> Moment<'a> {
        Moment {
            epoch: 1,
            date_bp: 1000,
            years: 500,
            words: words_in(&language.lexicon, &[], 1),
            survivors,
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
                let stem = state.lexeme(lexeme).expect("in the lexicon").len();
                for c in &p.cells {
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
