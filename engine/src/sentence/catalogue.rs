//! The typed contents of `data/sentences.toml`: sentences as meanings, with
//! nothing said of how a language puts them.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::grammar::construction::{Construction, Pattern};
use crate::grammar::functions::{ClassifierUse, Modal, Reference};
use crate::grammar::terms::Category;
pub use crate::grammar::terms::Person;
use crate::grammar::uses::Use;
use crate::grammar::{Lever, Niche};
use crate::lexicon::catalogue::Gram;
use crate::lexicon::catalogue::{ConceptId, LexiconData, PartOfSpeech};
use crate::world::{Subsistence, Terrain};

/// A concept, or a slot (`$a`) that a choice fills with one.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Term(String);

impl Term {
    /// A concept that no choice fills.
    #[must_use]
    pub fn of(concept: &str) -> Self {
        Self(concept.to_owned())
    }

    /// The concept it stands for under a choice.
    #[must_use]
    pub fn concept<'a>(&'a self, choice: &'a Choice) -> Option<&'a str> {
        match self.0.strip_prefix('$') {
            Some(slot) => choice.get(slot).map(|c| c.0.as_str()),
            None => Some(&self.0),
        }
    }
}

/// What fills each slot of a template.
pub type Choice = BTreeMap<String, ConceptId>;

/// What a noun phrase is built around.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Noun(Term),
    Pronoun(Person),
    /// A question word.
    Question(Term),
    /// The place in a relative clause of the noun it modifies.
    Gap,
}

impl Np {
    /// A pronoun for the subject of the clause before, which is not said.
    #[must_use]
    pub fn unsaid(person: Person) -> Self {
        Self {
            unsaid: true,
            same: true,
            ..Self::of(Head::Pronoun(person))
        }
    }

    /// A phrase that is only its head.
    #[must_use]
    pub const fn of(head: Head) -> Self {
        Self {
            head,
            plural: false,
            indefinite: false,
            reference: None,
            same: false,
            stands_for: None,
            unsaid: false,
            inclusive: false,
            polite: false,
            adjective: None,
            demonstrative: None,
            number: None,
            amount: None,
            quantifier: None,
            long: false,
            possessor: None,
            relative: None,
            and: None,
            worn: None,
        }
    }
}

/// What a noun says as a pronoun.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Worn {
    Oneself,
    EachOther,
}

impl Worn {
    #[must_use]
    pub const fn gloss(self) -> &'static str {
        match self {
            Self::Oneself => "REFL",
            Self::EachOther => "RECP",
        }
    }
}

/// A noun phrase.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "RawNp")]
pub struct Np {
    pub head: Head,
    pub plural: bool,
    pub indefinite: bool,
    /// What it does in the talk, if the data says or once it is worked out.
    pub reference: Option<Reference>,
    /// A pronoun for the subject of the clause before.
    pub same: bool,
    /// The noun of an earlier sentence that a pronoun stands for.
    pub stands_for: Option<Term>,
    /// Never said, whatever the language does with its pronouns.
    pub unsaid: bool,
    /// 'We' that takes in the one spoken to.
    pub inclusive: bool,
    /// 'You' said with respect.
    pub polite: bool,
    pub adjective: Option<Term>,
    /// 'This' or 'that'.
    pub demonstrative: Option<Term>,
    /// How many there are, which a pronoun may show without a word for it.
    pub number: Option<u32>,
    /// How many there are, where no numeral says it.
    pub amount: Option<u32>,
    /// 'All', 'many' or 'some'.
    pub quantifier: Option<Term>,
    /// Whether its relative clause is a long one.
    pub long: bool,
    pub possessor: Option<Box<Np>>,
    pub relative: Option<Box<Clause>>,
    pub and: Option<Box<Np>>,
    /// Whether it is a noun that does the work of a pronoun, and so has no
    /// article.
    pub worn: Option<Worn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNp {
    noun: Option<Term>,
    pronoun: Option<Person>,
    question: Option<Term>,
    #[serde(default)]
    gap: bool,
    #[serde(default)]
    plural: bool,
    #[serde(default)]
    indefinite: bool,
    reference: Option<Reference>,
    #[serde(default)]
    same: bool,
    stands_for: Option<Term>,
    #[serde(default)]
    inclusive: bool,
    #[serde(default)]
    polite: bool,
    adjective: Option<Term>,
    demonstrative: Option<Term>,
    number: Option<u32>,
    amount: Option<u32>,
    quantifier: Option<Term>,
    #[serde(default)]
    long: bool,
    of: Option<Box<Np>>,
    relative: Option<Box<Clause>>,
    and: Option<Box<Np>>,
}

impl TryFrom<RawNp> for Np {
    type Error = &'static str;

    fn try_from(raw: RawNp) -> Result<Self, Self::Error> {
        let head = match (raw.noun, raw.pronoun, raw.question, raw.gap) {
            (Some(n), None, None, false) => Head::Noun(n),
            (None, Some(p), None, false) => Head::Pronoun(p),
            (None, None, Some(q), false) => Head::Question(q),
            (None, None, None, true) => Head::Gap,
            _ => return Err("a noun phrase has one of noun, pronoun, question and gap"),
        };
        let several = matches!(head, Head::Pronoun(p) if p.is_plural());
        let counted = (raw.number.is_some() && !several) || raw.quantifier.is_some();
        let modified = raw.adjective.is_some()
            || raw.of.is_some()
            || raw.relative.is_some()
            || raw.demonstrative.is_some()
            || counted;
        if modified && !matches!(head, Head::Noun(_)) {
            return Err("only a noun takes modifiers");
        }
        if raw.stands_for.is_some() && !matches!(head, Head::Pronoun(_)) {
            return Err("only a pronoun stands for a noun");
        }
        if raw.inclusive && !matches!(head, Head::Pronoun(Person::Pl1)) {
            return Err("only 'we' is inclusive");
        }
        if raw.polite && !matches!(head, Head::Pronoun(Person::Sg2)) {
            return Err("only 'you' is polite");
        }
        // Its gender must be known.
        if matches!(head, Head::Pronoun(Person::Sg3)) && !raw.same && raw.stands_for.is_none() {
            return Err("a pronoun of the third person stands for some noun");
        }
        Ok(Self {
            head,
            plural: raw.plural,
            indefinite: raw.indefinite,
            reference: raw.reference,
            same: raw.same,
            stands_for: raw.stands_for,
            unsaid: false,
            inclusive: raw.inclusive,
            polite: raw.polite,
            adjective: raw.adjective,
            demonstrative: raw.demonstrative,
            number: raw.number,
            amount: raw.amount,
            quantifier: raw.quantifier,
            long: raw.long,
            possessor: raw.of,
            relative: raw.relative,
            and: raw.and,
            worn: None,
        })
    }
}

/// When something happens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Time {
    #[default]
    Past,
    /// A moment ago.
    Recent,
    /// Long ago, as in a tale.
    Remote,
    Present,
    Future,
}

/// How an event unfolds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Course {
    #[default]
    Completed,
    /// A state, or whatever has not ended.
    Ongoing,
    /// Going on at the time spoken of.
    Underway,
    Habitual,
}

/// What the speaker makes of an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    /// It is so.
    #[default]
    Stated,
    /// Someone wants it, which the verb above it says.
    Wanted,
    /// The speaker wishes it.
    Wished,
    /// It would be so if something else were.
    Unreal,
}

/// How the speaker knows of an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    #[default]
    Seen,
    /// Heard or felt, not seen.
    Unseen,
    /// Concluded from what it left behind.
    Inferred,
    /// Told by others.
    Reported,
}

/// What an oblique noun phrase is to the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObliqueRole {
    Place,
    Goal,
    Instrument,
    Recipient,
    /// What something is compared with, as the place it is seen from.
    Source,
    /// The one who has something.
    Possessor,
    /// What someone has with them.
    Companion,
    /// After an adposition, whatever cases there are.
    Unmarked,
    /// Like an object, beside another.
    SecondObject,
}

impl ObliqueRole {
    /// The use of case that it is, if it is one.
    #[must_use]
    pub const fn of_case(self) -> Option<Use> {
        match self {
            Self::Place => Some(Use::Place),
            Self::Goal => Some(Use::Goal),
            Self::Instrument => Some(Use::Instrument),
            Self::Recipient => Some(Use::Recipient),
            Self::Source => Some(Use::Source),
            Self::Possessor => Some(Use::Holder),
            Self::Companion => Some(Use::Companion),
            Self::Unmarked | Self::SecondObject => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Oblique {
    pub role: ObliqueRole,
    /// The adposition to use where no case marks the role.
    #[serde(default)]
    pub word: Option<Term>,
    /// What the adposition means here, if not what its word does.
    #[serde(skip)]
    pub sense: Option<&'static str>,
    pub np: Np,
}

/// A voice other than the active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceKind {
    /// What is done matters, and who does it is not said.
    Passive,
    /// Who does it matters, and to what is not said.
    Antipassive,
    /// The doers do it to themselves.
    Reflexive,
    /// They do it to each other.
    Reciprocal,
}

/// How a verb is told from the other of a pair such as 'the house burned' and
/// 'he burned the house'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paired {
    /// It takes the causative affix.
    Causative,
    /// It takes the ending of the passive, though nobody did it.
    Anticausative,
}

/// The part of a clause that answers a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusPart {
    Subject,
    Object,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    /// To be answered with yes or no.
    Polar,
}

/// A clause as a meaning.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub subject: Np,
    pub verb: Term,
    #[serde(default)]
    pub object: Option<Np>,
    /// What the subject is said to be, with a copula: an adjective or a
    /// noun phrase.
    #[serde(default)]
    pub adjective: Option<Term>,
    #[serde(default)]
    pub noun: Option<Np>,
    /// A clause as the object.
    #[serde(default)]
    pub that: Option<Box<Clause>>,
    #[serde(default)]
    pub obliques: Vec<Oblique>,
    #[serde(default)]
    pub tense: Time,
    #[serde(default)]
    pub aspect: Course,
    #[serde(default)]
    pub negative: bool,
    #[serde(default)]
    pub question: Option<QuestionKind>,
    /// Whether the object is what the sentence is about.
    #[serde(default)]
    pub topic: bool,
    #[serde(default)]
    pub and: Option<Box<Clause>>,
    #[serde(default)]
    pub because: Option<Box<Clause>>,
    #[serde(default, rename = "if")]
    pub condition: Option<Box<Clause>>,
    #[serde(default)]
    pub when: Option<Box<Clause>>,
    /// What the same subject does next, as one chain of actions.
    #[serde(default)]
    pub then: Option<Box<Clause>>,
    /// What the subject does it for.
    #[serde(default)]
    pub purpose: Option<Box<Clause>>,
    /// What the subject wants or begins to do.
    #[serde(default)]
    pub to: Option<Box<Clause>>,
    /// What the subject has the adjective more than.
    #[serde(default)]
    pub than: Option<Np>,
    /// How much of it the subject has.
    #[serde(default)]
    pub degree: Option<Degree>,
    /// Who makes the subject do it.
    #[serde(default)]
    pub causer: Option<Np>,
    /// That there is such a thing as the subject.
    #[serde(default)]
    pub exists: bool,
    /// An order to the one spoken to.
    #[serde(default)]
    pub command: bool,
    #[serde(default)]
    pub voice: Option<VoiceKind>,
    /// That the subject does it to itself.
    #[serde(default)]
    pub reflexive: bool,
    /// That the two of the subject do it to each other.
    #[serde(default)]
    pub reciprocal: bool,
    #[serde(default)]
    pub focus: Option<FocusPart>,
    #[serde(default)]
    pub modal: Option<Modal>,
    /// The gloss of the verb, where it only marks what is possible or
    /// necessary.
    #[serde(skip)]
    pub auxiliary: Option<Gram>,
    /// The form of the verb where it is not finite, which the grammar
    /// decides.
    #[serde(skip)]
    pub form: Option<&'static str>,
    #[serde(default)]
    pub stance: Stance,
    /// Whether nothing introduces a clause that is the object.
    #[serde(skip)]
    pub bare: bool,
    /// Whether the verb takes the causative affix.
    #[serde(skip)]
    pub caused: bool,
    /// What tells the verb from the other of its pair, if it has one.
    #[serde(skip)]
    pub paired: Option<Paired>,
    /// What stands before the clause as its topic.
    #[serde(skip)]
    pub frame: Option<Np>,
    /// A clause that follows with nothing between.
    #[serde(skip)]
    pub next: Option<Box<Clause>>,
    /// How the subject is linked to what it is said to be.
    #[serde(skip)]
    pub link: Link,
}

/// A degree of a quality that is no comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Degree {
    Very,
    TooMuch,
}

/// What stands in the place of the verb `be`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link {
    /// The verb as it is, and any other verb.
    #[default]
    Verb,
    /// The adjective, with the endings of a verb.
    Quality,
    /// A verb of another sense, used as the copula.
    CopularVerb,
    /// A word without endings.
    Word,
    Nothing,
}

impl Clause {
    /// A clause of a subject and a verb in the past.
    #[must_use]
    pub fn of(subject: Np, verb: Term) -> Self {
        Self {
            subject,
            verb,
            object: None,
            adjective: None,
            noun: None,
            that: None,
            obliques: Vec::new(),
            tense: Time::default(),
            aspect: Course::default(),
            negative: false,
            question: None,
            topic: false,
            and: None,
            because: None,
            condition: None,
            when: None,
            then: None,
            purpose: None,
            to: None,
            than: None,
            degree: None,
            causer: None,
            exists: false,
            command: false,
            voice: None,
            reflexive: false,
            reciprocal: false,
            focus: None,
            modal: None,
            auxiliary: None,
            form: None,
            stance: Stance::default(),
            bare: false,
            caused: false,
            paired: None,
            frame: None,
            next: None,
            link: Link::default(),
        }
    }
}

/// An example sentence with slots.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub id: String,
    /// Only for languages in which some lever is set apart in this niche.
    #[serde(default)]
    pub niche: Option<Niche>,
    /// The lever that must be set apart there, if not just any.
    #[serde(default)]
    pub lever: Option<Lever>,
    /// Only for languages with this value.
    #[serde(default)]
    pub needs: Option<(Category, Gram)>,
    /// Only for languages with this category.
    #[serde(default)]
    pub category: Option<Category>,
    /// Only for languages with a word for this.
    #[serde(default)]
    pub word: Option<ConceptId>,
    /// Only for languages in which a construction follows one of these
    /// patterns.
    #[serde(default)]
    pub patterns: Option<(Construction, Vec<Pattern>)>,
    /// How the speaker knows of it.
    #[serde(default)]
    pub evidence: Evidence,
    /// Whether the English has words for what the verb or the noun says by
    /// its form, which a literal translation would only leave out.
    #[serde(default)]
    pub by_form: bool,
    /// Only for languages with an article for one of these uses.
    #[serde(default)]
    pub article: Vec<Reference>,
    /// Only for languages whose classifiers have this use.
    #[serde(default)]
    pub classifier: Option<ClassifierUse>,
    /// Only for languages that follow this pattern.
    #[serde(default)]
    pub pattern: Option<(Construction, Pattern)>,
    /// Only for languages with another copula in the past than in the
    /// present, or with none in one of the two.
    #[serde(default)]
    pub past_copula: bool,
    /// Whether it is said with emphasis.
    #[serde(default)]
    pub emphatic: bool,
    pub english: String,
    pub clause: Clause,
    pub choices: Vec<Fillings>,
    /// The choices written out, each slot with one concept. Filled in by
    /// [`SentenceData::expand`].
    #[serde(skip)]
    pub fillings: Vec<Choice>,
}

/// What may fill each slot of a template: one concept, or any of a list.
type Fillings = BTreeMap<String, OneOrAny>;

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum OneOrAny {
    One(String),
    Any(Vec<String>),
}

/// What speaks against a choice of words for an example, and for it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variety {
    /// For each earlier use of a concept in the language's examples.
    pub chapter: i64,
    /// For each use in another language's.
    pub family: i64,
    /// Taken off for each concept that the speakers know best.
    pub specialty: i64,
}

/// Every way to take one concept for each slot, none of them twice.
fn written_out(
    fillings: &Fillings,
    groups: &BTreeMap<String, Vec<ConceptId>>,
) -> Result<Vec<Choice>, String> {
    let mut out = vec![Choice::new()];
    for (slot, words) in fillings {
        let words = match words {
            OneOrAny::One(word) => std::slice::from_ref(word),
            OneOrAny::Any(words) => words,
        };
        let mut concepts = Vec::new();
        for word in words {
            match word.strip_prefix('#') {
                Some(name) => {
                    let group = groups.get(name);
                    concepts.extend(group.ok_or_else(|| format!("no group {name:?}"))?.clone());
                }
                None => concepts.push(ConceptId(word.clone())),
            }
        }
        let with = |choice: &Choice| -> Vec<Choice> {
            let free = concepts
                .iter()
                .filter(|c| !choice.values().any(|x| x == *c));
            let more = free.map(|c| {
                let mut choice = choice.clone();
                choice.insert(slot.clone(), c.clone());
                choice
            });
            more.collect()
        };
        out = out.iter().flat_map(with).collect();
    }
    Ok(out)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSentence {
    pub english: String,
    pub clause: Clause,
}

/// The peoples a text is likeliest to come from.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suits {
    pub subsistence: Vec<Subsistence>,
    pub terrains: Vec<Terrain>,
}

/// A short text that every language of the family tells.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub title: String,
    pub suits: Suits,
    pub sentences: Vec<TextSentence>,
}

/// What the life of the people and their land put in a slot that every text
/// may use.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Local {
    pub slot: String,
    #[serde(default)]
    pub subsistence: BTreeMap<Subsistence, ConceptId>,
    #[serde(default)]
    pub terrains: BTreeMap<Terrain, ConceptId>,
}

impl Local {
    fn all(&self) -> impl Iterator<Item = &ConceptId> {
        self.subsistence.values().chain(self.terrains.values())
    }
}

/// English forms that the regular rules do not give, by concept.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct English {
    pub past: BTreeMap<ConceptId, String>,
    pub present: BTreeMap<ConceptId, String>,
    pub plural: BTreeMap<ConceptId, String>,
    /// Participles that are not the past.
    pub participle: BTreeMap<ConceptId, String>,
    /// Those in *-ing*.
    pub present_participle: BTreeMap<ConceptId, String>,
    pub comparative: BTreeMap<ConceptId, String>,
    /// The nouns that *he* and *she* stand for in a literal translation; *it*
    /// stands for any other.
    pub he: Vec<ConceptId>,
    pub she: Vec<ConceptId>,
}

/// `data/sentences.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentenceData {
    pub common_adjectives: Vec<ConceptId>,
    /// The adpositions that count as old ones, not newly made.
    pub old_adpositions: Vec<ConceptId>,
    /// Concepts that a choice may name together.
    pub groups: BTreeMap<String, Vec<ConceptId>>,
    pub variety: Variety,
    pub locals: Vec<Local>,
    pub english: English,
    pub examples: Vec<Template>,
    pub texts: Vec<Text>,
}

/// Whether every concept that a clause names is `known`.
pub fn is_sayable(clause: &Clause, choice: &Choice, known: &dyn Fn(&str) -> bool) -> bool {
    let mut all = terms_of(clause).into_iter();
    all.all(|t| t.concept(choice).is_none_or(known))
}

/// The concepts that a clause names, each once.
pub fn named<'a>(clause: &'a Clause, choice: &'a Choice) -> BTreeSet<&'a str> {
    let all = terms_of(clause);
    all.iter().filter_map(|t| t.concept(choice)).collect()
}

/// Every concept a clause names, slots included.
pub fn terms_of(clause: &Clause) -> Vec<&Term> {
    let mut all = Vec::new();
    terms(clause, &mut all);
    all.into_iter().map(|(t, _)| t).collect()
}

/// The same, each with the part of speech that its place asks for.
fn terms<'a>(c: &'a Clause, out: &mut Vec<(&'a Term, PartOfSpeech)>) {
    use PartOfSpeech as P;
    type Terms<'a> = Vec<(&'a Term, PartOfSpeech)>;
    fn of_np<'a>(np: &'a Np, out: &mut Terms<'a>) {
        match &np.head {
            Head::Noun(t) => out.push((t, P::Noun)),
            Head::Question(t) => out.push((t, P::Question)),
            Head::Pronoun(_) | Head::Gap => {}
        }
        out.extend(np.stands_for.iter().map(|t| (t, P::Noun)));
        out.extend(np.adjective.iter().map(|t| (t, P::Adjective)));
        let determiners = np.demonstrative.iter().chain(&np.quantifier);
        out.extend(determiners.map(|t| (t, P::Determiner)));
        for inner in np.possessor.iter().chain(&np.and) {
            of_np(inner, out);
        }
        if let Some(r) = &np.relative {
            terms(r, out);
        }
    }
    out.push((&c.verb, P::Verb));
    out.extend(c.adjective.iter().map(|t| (t, P::Adjective)));
    let further = c.than.iter().chain(&c.causer);
    let nps = std::iter::once(&c.subject).chain(&c.object).chain(&c.noun);
    for np in nps.chain(further) {
        of_np(np, out);
    }
    for o in &c.obliques {
        out.extend(o.word.iter().map(|t| (t, P::Adposition)));
        of_np(&o.np, out);
    }
    let further = [
        &c.that,
        &c.and,
        &c.because,
        &c.condition,
        &c.when,
        &c.then,
        &c.purpose,
        &c.to,
    ];
    for inner in further.into_iter().flatten() {
        terms(inner, out);
    }
}

fn ends_in_any(word: &str, endings: &[&str]) -> bool {
    endings.iter().any(|e| word.ends_with(e))
}

/// The regular `-s` of nouns and verbs.
fn with_s(word: &str) -> String {
    if ends_in_any(word, &["s", "x", "ch", "sh"]) {
        format!("{word}es")
    } else {
        format!("{word}s")
    }
}

impl SentenceData {
    /// Writes out the choices of every example.
    pub fn expand(mut self) -> Result<Self, String> {
        for t in &mut self.examples {
            for c in &t.choices {
                let all = written_out(c, &self.groups).map_err(|e| format!("{}: {e}", t.id))?;
                t.fillings.extend(all);
            }
        }
        Ok(self)
    }

    /// The English word for a concept, in a form such as `past`.
    pub fn english_form(
        &self,
        lexicon: &LexiconData,
        id: &ConceptId,
        form: &str,
    ) -> Result<String, String> {
        let concept = lexicon
            .concept(id)
            .ok_or_else(|| format!("unknown concept {id}"))?;
        let word = concept.short_gloss();
        let e = &self.english;
        let irregular = |m: &BTreeMap<ConceptId, String>| m.get(id).cloned();
        let regular_past = || {
            let ending = if word.ends_with('e') { "d" } else { "ed" };
            format!("{word}{ending}")
        };
        Ok(match form {
            "" => word.to_owned(),
            "past" => irregular(&e.past).unwrap_or_else(regular_past),
            "s" => irregular(&e.present).unwrap_or_else(|| with_s(word)),
            "pl" => irregular(&e.plural).unwrap_or_else(|| with_s(word)),
            "part" => irregular(&e.participle)
                .or_else(|| irregular(&e.past))
                .unwrap_or_else(regular_past),
            "ing" => irregular(&e.present_participle)
                .unwrap_or_else(|| format!("{}ing", word.strip_suffix('e').unwrap_or(word))),
            "er" => match word.strip_suffix('y') {
                Some(stem) => format!("{stem}ier"),
                None if word.ends_with('e') => format!("{word}r"),
                None => irregular(&e.comparative).unwrap_or_else(|| format!("{word}er")),
            },
            "upper" => {
                let mut letters = word.chars();
                let first = letters.next().map(|c| c.to_uppercase().to_string());
                first.unwrap_or_default() + letters.as_str()
            }
            "self" if e.he.contains(id) => "himself".to_owned(),
            "self" if e.she.contains(id) => "herself".to_owned(),
            "self" => "itself".to_owned(),
            "a" if word.starts_with(['a', 'e', 'i', 'o', 'u']) => format!("an {word}"),
            "a" => format!("a {word}"),
            other => return Err(format!("unknown form {other:?}")),
        })
    }

    /// Fills the slots of an English sentence: `{a}`, or with a form,
    /// `{a:past}`.
    pub fn translate(
        &self,
        lexicon: &LexiconData,
        english: &str,
        choice: &Choice,
    ) -> Result<String, String> {
        let mut out = String::new();
        let mut rest = english;
        while let Some((before, after)) = rest.split_once('{') {
            let (slot, tail) = after
                .split_once('}')
                .ok_or_else(|| format!("unclosed slot in {english:?}"))?;
            let (name, form) = slot.split_once(':').unwrap_or((slot, ""));
            let id = choice
                .get(name)
                .ok_or_else(|| format!("no {name:?} for {english:?}"))?;
            out.push_str(before);
            let word = self.english_form(lexicon, id, form);
            out.push_str(&word.map_err(|e| format!("{e} in {english:?}"))?);
            rest = tail;
        }
        out.push_str(rest);
        Ok(out)
    }

    /// What fills the slots of the texts for a people.
    #[must_use]
    /// Only what `known` says every teller has a word for counts.
    pub fn locals(
        &self,
        living: Option<Subsistence>,
        land: Option<Terrain>,
        known: &dyn Fn(&ConceptId) -> bool,
    ) -> Choice {
        let one = |l: &Local| {
            let by_life = living.and_then(|x| l.subsistence.get(&x));
            let by_land = land.and_then(|x| l.terrains.get(&x));
            let fits = by_life.into_iter().chain(by_land).chain(l.all());
            let found = fits.into_iter().find(|c| known(c))?;
            Some((l.slot.clone(), found.clone()))
        };
        self.locals.iter().filter_map(one).collect()
    }

    /// Checks that every sentence can be built: each term is a concept or a
    /// slot that every choice fills, with a word of the class that its place
    /// asks for, and each translation comes out.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let check = |clause: &Clause, choice: &Choice, english: &str| -> Result<(), String> {
            let mut all = Vec::new();
            terms(clause, &mut all);
            for (t, pos) in all {
                let concept = t
                    .concept(choice)
                    .and_then(|c| lexicon.concept(&ConceptId(c.to_owned())))
                    .ok_or_else(|| format!("{english:?}: no concept for {:?}", t.0))?;
                if concept.pos != pos {
                    return Err(format!("{english:?}: {} is no {pos:?}", concept.id));
                }
            }
            self.translate(lexicon, english, choice).map(|_| ())
        };
        let mut ids = BTreeSet::new();
        for t in &self.examples {
            if !ids.insert(&t.id) {
                return Err(format!("two examples called {:?}", t.id));
            }
            if t.fillings.is_empty() {
                return Err(format!("example {:?} has no choices", t.id));
            }
            for c in &t.fillings {
                check(&t.clause, c, &t.english)?;
            }
        }
        if self.texts.is_empty() {
            return Err("there is no parallel text".to_owned());
        }
        for s in self.texts.iter().flat_map(|t| &t.sentences) {
            // Whatever the people and their land.
            for living in Subsistence::ALL.map(Some) {
                for land in Terrain::ALL.map(Some) {
                    check(&s.clause, &self.locals(living, land, &|_| true), &s.english)?;
                }
            }
        }
        let e = &self.english;
        let further = [&e.participle, &e.present_participle, &e.comparative];
        let forms = [&e.past, &e.present, &e.plural].into_iter().chain(further);
        let ids = forms.flat_map(|m| m.keys()).chain(&self.common_adjectives);
        let ids = ids.chain(&self.old_adpositions).chain(&e.he).chain(&e.she);
        for id in ids {
            if lexicon.concept(id).is_none() {
                return Err(format!("unknown concept {id}"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_written_out_without_repeats() {
        let id = |c: &str| ConceptId(c.to_owned());
        let groups = BTreeMap::from([("beast".to_owned(), vec![id("dog"), id("wolf")])]);
        let any = |words: &[&str]| OneOrAny::Any(words.iter().map(|w| (*w).to_owned()).collect());
        let fillings = Fillings::from([
            ("a".to_owned(), any(&["man", "#beast"])),
            ("p".to_owned(), OneOrAny::One("dog".to_owned())),
        ]);
        let all = written_out(&fillings, &groups).expect("the group is there");
        let pairs: Vec<_> = all.iter().map(|c| [&c["a"].0[..], &c["p"].0]).collect();
        assert_eq!(pairs, [["man", "dog"], ["wolf", "dog"]]);
        assert!(written_out(&fillings, &BTreeMap::new()).is_err());
    }

    /// 'Guard' as a verb of defending would do as a word, but not as a
    /// subject.
    #[test]
    fn a_slot_takes_only_words_of_its_class() {
        let cat = crate::data::Catalogue::load_default().expect("data loads");
        let mut data = cat.sentences;
        assert_eq!(data.validate(&cat.lexicon), Ok(()));
        let mut all = data.examples.iter_mut();
        let example = all.find(|t| t.id == "duty_necessity").expect("there");
        let guard = ConceptId("guard".to_owned());
        example.fillings[0].insert("a".to_owned(), guard);
        let wrong = data.validate(&cat.lexicon).expect_err("no noun");
        assert!(wrong.contains("guard is no Noun"), "{wrong}");
    }
}
