//! The typed contents of `data/sentences.toml`: sentences as meanings, with
//! nothing said of how a language puts them.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::grammar::Niche;
use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::world::{Livelihood, Terrain};

/// A personal pronoun, or the person a verb agrees with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Person {
    #[serde(rename = "1sg")]
    Sg1,
    #[serde(rename = "2sg")]
    Sg2,
    #[serde(rename = "3sg")]
    Sg3,
    #[serde(rename = "1pl")]
    Pl1,
    #[serde(rename = "2pl")]
    Pl2,
    #[serde(rename = "3pl")]
    Pl3,
}

impl Person {
    /// The concept of the pronoun.
    #[must_use]
    pub const fn concept(self) -> &'static str {
        match self {
            Self::Sg1 => "i",
            Self::Sg2 => "you_sg",
            Self::Sg3 => "he",
            Self::Pl1 => "we",
            Self::Pl2 => "you_pl",
            Self::Pl3 => "they",
        }
    }

    /// Its gloss, which is also the agreement value.
    #[must_use]
    pub const fn gloss(self) -> &'static str {
        match self {
            Self::Sg1 => "1SG",
            Self::Sg2 => "2SG",
            Self::Sg3 => "3SG",
            Self::Pl1 => "1PL",
            Self::Pl2 => "2PL",
            Self::Pl3 => "3PL",
        }
    }

    #[must_use]
    pub const fn is_plural(self) -> bool {
        matches!(self, Self::Pl1 | Self::Pl2 | Self::Pl3)
    }
}

/// A concept, or a slot (`$a`) that a choice fills with one.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Term(String);

impl Term {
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

/// A noun phrase.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "RawNp")]
pub struct Np {
    pub head: Head,
    pub plural: bool,
    pub indefinite: bool,
    /// A pronoun for the subject of the clause before.
    pub same: bool,
    pub adjective: Option<Term>,
    pub possessor: Option<Box<Np>>,
    pub relative: Option<Box<Clause>>,
    pub and: Option<Box<Np>>,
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
    #[serde(default)]
    same: bool,
    adjective: Option<Term>,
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
        let modified = raw.adjective.is_some() || raw.of.is_some() || raw.relative.is_some();
        if modified && !matches!(head, Head::Noun(_)) {
            return Err("only a noun takes modifiers");
        }
        Ok(Self {
            head,
            plural: raw.plural,
            indefinite: raw.indefinite,
            same: raw.same,
            adjective: raw.adjective,
            possessor: raw.of,
            relative: raw.relative,
            and: raw.and,
        })
    }
}

/// When something happens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Time {
    #[default]
    Past,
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
    /// Going on, or a state.
    Ongoing,
    Habitual,
}

/// What an oblique noun phrase is to the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObliqueRole {
    Place,
    Goal,
    Instrument,
    Recipient,
}

impl ObliqueRole {
    /// The cases that mark it, best first.
    #[must_use]
    pub const fn cases(self) -> &'static [&'static str] {
        match self {
            Self::Place => &["LOC"],
            Self::Goal => &["ALL", "DAT", "LOC"],
            Self::Instrument => &["INS", "COM"],
            Self::Recipient => &["DAT", "ALL"],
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
    pub np: Np,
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
}

/// An example sentence with slots.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub id: String,
    /// Only for languages in which some lever is set apart in this niche.
    #[serde(default)]
    pub niche: Option<Niche>,
    pub english: String,
    pub clause: Clause,
    pub choices: Vec<Choice>,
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
    pub livelihoods: Vec<Livelihood>,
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

/// English forms that the regular rules do not give, by concept.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct English {
    pub past: BTreeMap<ConceptId, String>,
    pub present: BTreeMap<ConceptId, String>,
    pub plural: BTreeMap<ConceptId, String>,
}

/// `data/sentences.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SentenceData {
    pub common_adjectives: Vec<ConceptId>,
    pub english: English,
    pub examples: Vec<Template>,
    pub texts: Vec<Text>,
}

/// Every concept a clause names, slots included.
fn terms<'a>(c: &'a Clause, out: &mut Vec<&'a Term>) {
    fn of_np<'a>(np: &'a Np, out: &mut Vec<&'a Term>) {
        if let Head::Noun(t) | Head::Question(t) = &np.head {
            out.push(t);
        }
        out.extend(&np.adjective);
        for inner in np.possessor.iter().chain(&np.and) {
            of_np(inner, out);
        }
        if let Some(r) = &np.relative {
            terms(r, out);
        }
    }
    out.push(&c.verb);
    out.extend(&c.adjective);
    for np in std::iter::once(&c.subject).chain(&c.object).chain(&c.noun) {
        of_np(np, out);
    }
    for o in &c.obliques {
        out.extend(&o.word);
        of_np(&o.np, out);
    }
    let further = [&c.that, &c.and, &c.because, &c.condition];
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
            let concept = lexicon
                .concept(id)
                .ok_or_else(|| format!("unknown concept {id}"))?;
            let word = concept.short_gloss();
            let e = &self.english;
            let irregular = |m: &BTreeMap<ConceptId, String>| m.get(id).cloned();
            out.push_str(before);
            out.push_str(&match form {
                "" => word.to_owned(),
                "past" => irregular(&e.past).unwrap_or_else(|| {
                    let ending = if word.ends_with('e') { "d" } else { "ed" };
                    format!("{word}{ending}")
                }),
                "s" => irregular(&e.present).unwrap_or_else(|| with_s(word)),
                "pl" => irregular(&e.plural).unwrap_or_else(|| with_s(word)),
                "a" if word.starts_with(['a', 'e', 'i', 'o', 'u']) => format!("an {word}"),
                "a" => format!("a {word}"),
                other => return Err(format!("unknown form {other:?} in {english:?}")),
            });
            rest = tail;
        }
        out.push_str(rest);
        Ok(out)
    }

    /// Checks that every sentence can be built: each term is a concept or a
    /// slot that every choice fills, and each translation comes out.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let nowhere = Choice::new();
        let check = |clause: &Clause, choice: &Choice, english: &str| -> Result<(), String> {
            let mut all = Vec::new();
            terms(clause, &mut all);
            for t in all {
                t.concept(choice)
                    .and_then(|c| lexicon.concept(&ConceptId(c.to_owned())))
                    .ok_or_else(|| format!("{english:?}: no concept for {:?}", t.0))?;
            }
            self.translate(lexicon, english, choice).map(|_| ())
        };
        let mut ids = BTreeSet::new();
        for t in &self.examples {
            if !ids.insert(&t.id) {
                return Err(format!("two examples called {:?}", t.id));
            }
            if t.choices.is_empty() {
                return Err(format!("example {:?} has no choices", t.id));
            }
            for c in &t.choices {
                check(&t.clause, c, &t.english)?;
            }
        }
        if self.texts.is_empty() {
            return Err("there is no parallel text".to_owned());
        }
        for s in self.texts.iter().flat_map(|t| &t.sentences) {
            check(&s.clause, &nowhere, &s.english)?;
        }
        let e = &self.english;
        let forms = [&e.past, &e.present, &e.plural].into_iter();
        let ids = forms.flat_map(|m| m.keys()).chain(&self.common_adjectives);
        for id in ids {
            if lexicon.concept(id).is_none() {
                return Err(format!("unknown concept {id}"));
            }
        }
        Ok(())
    }
}
