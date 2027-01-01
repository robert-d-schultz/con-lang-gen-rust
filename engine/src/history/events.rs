//! What can happen on a branch, as the record tells it: words replaced or
//! lost, and changes to the grammar. The modules that draw the events and
//! the one that plays them on a language's forms both build on these.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::grammar::construction::{Classifier, Construction, Linker, Pattern};
use crate::grammar::copula::Copula;
use crate::grammar::functions::{Auxiliary, ClassifierUse};
use crate::grammar::reflexive::takes_noun;
use crate::grammar::terms::{BasicOrder, Category, Host, Person, PolarQuestion};
use crate::grammar::{Lever, Niche, Placement, Rival, SoundPair, Source, StemPlace, Syntax};
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::{ConceptId, Gram, PartOfSpeech};
use crate::lexicon::formation::Built;
use crate::phonology::catalogue::Side;
use crate::phonology::harmony::Harmony;
use crate::phonology::word::Word;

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
        /// Its form as the borrowers first said it: in the parent's
        /// phonology if it came as the branch began, and otherwise with the
        /// sounds of the time, allophones and all. The laws run on it from
        /// there.
        source: Word,
        /// The lender, by node id, and its word.
        from: String,
        word: LexemeId,
        /// The word as the lender said it at the time, without its stress.
        model: Word,
        /// The laws it came too late for, though they would have changed it:
        /// earlier ones of the branch, by number, or for a word that came as
        /// the branch began, those of the parent's branch.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        missed: Vec<u32>,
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

impl LexicalChange {
    /// Whether the word came into the language in the middle of the branch,
    /// so that the laws before its epoch never touched it. Any other new word
    /// had been there, in marginal use, since the branch began.
    #[must_use]
    pub const fn enters_late(&self) -> bool {
        matches!(self.successor, Successor::Loan { .. }) && self.epoch > 1
    }
}

/// A concept that a language lost its word for: a thing that was not to be
/// found where its speakers had come to live, or the 'we' that takes in the
/// one spoken to, for which the other 'we' then serves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WordLoss {
    pub concept: ConceptId,
    /// The epoch it happened in, counted from 1, and that epoch's start in
    /// years before the present.
    pub epoch: u32,
    pub date_bp: u32,
    /// The lexeme that had expressed it.
    pub lexeme: LexemeId,
}

/// An inherited word that ended the branch as another part of speech, since
/// it had come to mean nothing of its old one: a noun `inside' that is left
/// with `in' alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Conversion {
    pub lexeme: LexemeId,
    pub from: PartOfSpeech,
    pub to: PartOfSpeech,
    /// The gender and the inflection class that the rules give it in its new
    /// part of speech, if words of that have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gender: Option<Gram>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<u8>,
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
    /// Its person, if it is a personal pronoun.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<Person>,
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
    /// The last sound law of the branch had made the vowels of every word
    /// belong to one of two sets, and affixes, which went with their stems,
    /// came to have a shape for each.
    HarmonyArose { harmony: Harmony },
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
    /// Another word came to be the copula, or a language without one got one.
    CopulaChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Copula>,
        to: Copula,
    },
    /// Another noun came to stand for oneself as an object, or one did for
    /// the first time.
    ReflexiveChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<ConceptId>,
        to: ConceptId,
    },
    /// Another word came to mean 'very', or one did for the first time.
    DegreeWordChanged {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<ConceptId>,
        to: ConceptId,
    },
    /// A word came to be used as a classifier. The first of a language is the
    /// one that counts everything.
    ClassifierArose { classifier: Classifier },
    /// A classifier went out of use, and another counts what it counted.
    ClassifierLost { concept: ConceptId },
    /// Classifiers came to be used with something else as well.
    ClassifierUseGained { usage: ClassifierUse },
    /// They were no longer used with something.
    ClassifierUseLost { usage: ClassifierUse },
    /// An article or a modal, a word or an ending, came to cover more
    /// meanings, or fewer.
    RangeChanged {
        category: Category,
        from: Gram,
        to: Gram,
    },
    /// The marker of one value came to mark another, of its own category or of
    /// another one: what said that a thing is finished says that it is past.
    /// A marker that the new value had already gave way to it.
    ValueShifted {
        category: Category,
        from: Gram,
        /// The category of the new value.
        into: Category,
        to: Gram,
        /// What the unmarked value of that category is called from then on,
        /// where the category or the name is new.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unmarked: Option<Gram>,
        /// The value that went with it: once the old passive is the plain way
        /// to say who does what, there is no accusative.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dropped: Option<Gram>,
    },
    /// A word came to be said beside the negator, on the other side of the
    /// verb, so that negation has two parts.
    NegationDoubled { concept: ConceptId },
    /// The older of the two negators was no longer said, and the word that had
    /// joined it negates by itself.
    NegatorDropped,
    /// A verb came to mark possibility or necessity.
    AuxiliaryArose { auxiliary: Auxiliary },
    /// Such a verb no longer did.
    AuxiliaryLost { gram: Gram },
    /// A word for 'we' that takes in the one spoken to came up, and the old
    /// one was left for 'we without you'.
    InclusiveArose {
        lexeme: LexemeId,
        /// Its sample paradigm, if pronouns inflect.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paradigm: Option<NewParadigm>,
    },
    /// That word went out of use, and the other 'we' took over, on the verb
    /// as well.
    InclusiveLost { lexeme: LexemeId },
    /// The verb gave up a number in agreement that the pronouns no longer
    /// had, and the plural took it over in every person.
    AgreementNumberLost { number: Gram },
    /// The pronoun of the third person took the affixes that adjectives have
    /// for gender.
    PronounsShowGender {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        paradigms: Vec<NewParadigm>,
    },
}

impl GrammarEvent {
    /// Makes the change in the syntax, as far as the event is one of syntax.
    /// Both the state of a language and the account of its history follow
    /// the syntax by this.
    pub fn enact_on(&self, syntax: &mut Syntax) {
        match self {
            Self::RivalArose {
                lever,
                niche,
                share,
            } => {
                let rival = Rival {
                    niche: *niche,
                    share: *share,
                };
                syntax.adjust(*lever, |s| s.rival = Some(rival));
            }
            Self::RivalSpread { lever, share } => syntax.adjust(*lever, |s| {
                if let Some(r) = &mut s.rival {
                    r.share = *share;
                }
            }),
            Self::RivalFaded { lever } => syntax.adjust(*lever, |s| s.rival = None),
            Self::RivalSettled { lever } => syntax.adjust(*lever, |s| {
                if let Some(r) = s.rival.take()
                    && !s.exceptions.contains(&r.niche)
                {
                    s.exceptions.push(r.niche);
                    s.exceptions.sort_unstable();
                }
            }),
            Self::RivalWon { lever, relic, .. } => syntax.adjust(*lever, |s| {
                // The old exceptions had the winning setting already.
                s.value = !s.value;
                s.exceptions = relic.iter().copied().collect();
                s.rival = None;
            }),
            Self::RelicLost { lever, niche } => {
                syntax.adjust(*lever, |s| s.exceptions.retain(|n| n != niche))
            }
            // An auxiliary worn to a particle is no verb any more.
            Self::Grammaticalized {
                category: Category::Modality,
                innovations,
                ..
            } => {
                let worn = |g: &Gram| innovations.iter().any(|i| i.gram == *g);
                syntax.modals.retain(|m| !worn(&m.gram));
            }
            // The affix is all that is left of the word.
            Self::Grammaticalized {
                category: Category::Negation,
                ..
            } => syntax.negator = None,
            Self::NegationDoubled { concept } => {
                syntax.second_negator = Some(concept.clone());
            }
            Self::NegatorDropped => {
                syntax.negator = syntax.second_negator.take();
                let before = syntax.is(Lever::NegationBeforeVerb);
                syntax.set(Lever::NegationBeforeVerb, !before);
            }
            Self::QuestionParticle { last, .. } => {
                syntax.polar_question = PolarQuestion::Particle;
                syntax.set(Lever::QuestionParticleFinal, *last);
            }
            Self::PatternChanged {
                construction, to, ..
            } => {
                let all = &mut syntax.constructions;
                match to {
                    Some(p) => all.insert(*construction, *p),
                    None => all.remove(construction),
                };
                if *construction == Construction::Identity && *to == Some(Pattern::Never) {
                    syntax.copula = None;
                }
                if *construction == Construction::Reflexive && !takes_noun(*to) {
                    syntax.reflexive = None;
                }
                if *construction == Construction::Degree && *to != Some(Pattern::DegreeWord) {
                    syntax.degree = None;
                }
            }
            Self::CopulaChanged { to, .. } => syntax.copula = Some(to.clone()),
            Self::ReflexiveChanged { to, .. } => syntax.reflexive = Some(to.clone()),
            Self::DegreeWordChanged { to, .. } => syntax.degree = Some(to.clone()),
            Self::LinkerChanged { linker, to, .. } => {
                syntax.set_linker(*linker, to.clone());
            }
            Self::ClassifierArose { classifier } => {
                let all = &mut syntax.classifiers;
                if all.is_empty() {
                    syntax.classifier_uses.insert(ClassifierUse::Counted);
                }
                let general = all.pop();
                all.push(classifier.clone());
                all.extend(general);
            }
            Self::ClassifierLost { concept } => {
                syntax.classifiers.retain(|c| c.concept != *concept);
                if syntax.classifiers.is_empty() {
                    syntax.classifier_uses.clear();
                }
            }
            Self::ClassifierUseGained { usage } => {
                syntax.classifier_uses.insert(*usage);
            }
            Self::ClassifierUseLost { usage } => {
                syntax.classifier_uses.remove(usage);
            }
            Self::RangeChanged {
                category: Category::Modality,
                from,
                to,
            } => {
                for m in syntax.modals.iter_mut().filter(|m| m.gram == *from) {
                    m.gram = to.clone();
                }
            }
            Self::AuxiliaryArose { auxiliary } => {
                syntax.modals.push(auxiliary.clone());
            }
            Self::AuxiliaryLost { gram } => {
                syntax.modals.retain(|m| m.gram != *gram);
            }
            // These change the forms, or the categories they mark.
            Self::ValuesMerged { .. }
            | Self::CategoryLost { .. }
            | Self::Grammaticalized { .. }
            | Self::Bound { .. }
            | Self::Levelled { .. }
            | Self::StemChanged { .. }
            | Self::SuppletionArose { .. }
            | Self::SuppletionLost { .. }
            | Self::ClassEmptied { .. }
            | Self::HarmonyArose { .. }
            | Self::HarmonyLost { .. }
            | Self::AffixesLevelled { .. }
            | Self::ValueShifted { .. }
            | Self::RangeChanged { .. }
            | Self::InclusiveArose { .. }
            | Self::InclusiveLost { .. }
            | Self::AgreementNumberLost { .. }
            | Self::PronounsShowGender { .. } => {}
        }
    }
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
