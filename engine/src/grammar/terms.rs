//! The terms grammars are described in: categories, word classes that
//! inflect, and the types of morphology and clause that languages have.
//! Everything else about grammar builds on them.

use crate::lexicon::catalogue::Gram;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lexicon::catalogue::ConceptId;

/// The concept of the 'we' that takes in the one spoken to.
pub const INCLUSIVE: &str = "we_incl";

/// A grammatical category.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Number,
    Case,
    /// What the noun phrase does in the talk, as articles say it. Its values
    /// are ranges ([`ArticleRange`](super::functions::ArticleRange)).
    Definiteness,
    Aspect,
    Tense,
    Mood,
    /// Possibility and necessity, where the verb itself or a particle marks
    /// them. Its values are ranges
    /// ([`ModalRange`](super::functions::ModalRange)).
    Modality,
    Evidentiality,
    /// Subject person-number agreement on the verb.
    Agreement,
    Negation,
    /// Declarative or interrogative, where polar questions are marked on
    /// the verb.
    Interrogative,
    /// The gender of the noun, on what modifies it.
    Gender,
    /// The number of the noun, on what modifies it.
    NumberConcord,
    /// The gender of the subject, on the verb.
    VerbGender,
    /// The person of the possessor, on the noun.
    Possessor,
    /// Case on pronouns, which may keep more of it than nouns do.
    PronounCase,
    Voice,
    /// Whether a verb is finite, a command, or a noun or adjective.
    Form,
    /// The gender of the noun that a pronoun of the third person singular
    /// stands for.
    PronounGender,
    /// How many a plural pronoun means, where the language tells more than
    /// one from many.
    PronounNumber,
    /// Object person-number agreement on the verb.
    ObjectAgreement,
}

impl Category {
    /// The categories of the verb of which one at least is there wherever it
    /// agrees with something (Greenberg's Universal 30).
    pub const OF_EVENTS: [Self; 3] = [Self::Tense, Self::Aspect, Self::Mood];

    /// What the unmarked value is called beside these marked ones, where its
    /// name says what they leave over: a present beside a past and a future,
    /// but a non-past beside a past alone.
    #[must_use]
    pub fn name_of_rest(self, values: &[Gram]) -> Option<Gram> {
        let has = |all: &[&str]| values.iter().any(|g| all.contains(&g.0.as_str()));
        let name = match self {
            Self::Tense => match (has(&["PST", "REM", "REC"]), has(&["FUT"])) {
                (true, true) => "PRS",
                (true, false) => "NPST",
                (false, true) => "NFUT",
                (false, false) => return None,
            },
            // Who marks what was not seen means by the rest what was.
            Self::Evidentiality if has(&["NVIS"]) => return None,
            Self::Evidentiality if has(&["INFR"]) => "DIR",
            Self::Evidentiality if has(&["REP"]) => "NREP",
            _ => return None,
        };
        Some(Gram(name.to_owned()))
    }

    /// Values of this category, the unmarked one first, with the name that it
    /// has beside the others.
    #[must_use]
    pub fn renamed(self, mut values: Vec<Gram>) -> Vec<Gram> {
        if let Some(name) = self.name_of_rest(&values)
            && let Some(first) = values.first_mut()
        {
            *first = name;
        }
        values
    }

    /// What a language with this category always has too: at least one of
    /// these.
    #[must_use]
    pub const fn rests_on(self) -> &'static [Self] {
        match self {
            Self::Agreement | Self::VerbGender => &Self::OF_EVENTS,
            // WALS 102A: with both arguments in 193 languages, with the
            // object alone in 24.
            Self::ObjectAgreement => &[Self::Agreement],
            // Greenberg's Universal 36.
            Self::Gender => &[Self::Number],
            _ => &[],
        }
    }

    /// English name.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Case => "case",
            Self::Definiteness => "definiteness",
            Self::Aspect => "aspect",
            Self::Tense => "tense",
            Self::Mood => "mood",
            Self::Modality => "modality",
            Self::Evidentiality => "evidentiality",
            Self::Agreement => "subject agreement",
            Self::Negation => "negation",
            Self::Interrogative => "polar question",
            Self::Gender => "gender",
            Self::NumberConcord => "number agreement",
            Self::VerbGender => "gender agreement",
            Self::Possessor => "possessor",
            Self::PronounCase => "case of pronouns",
            Self::Voice => "voice",
            Self::Form => "verb form",
            Self::PronounGender => "gender of pronouns",
            Self::PronounNumber => "number of pronouns",
            Self::ObjectAgreement => "object agreement",
        }
    }

    /// The categories that show agreement with this one, and so change when
    /// this one does.
    #[must_use]
    pub const fn agreeing(self) -> &'static [Self] {
        match self {
            Self::Gender => &[Self::VerbGender, Self::PronounGender],
            Self::Number => &[Self::NumberConcord],
            _ => &[],
        }
    }

    /// Whether a word shows the category, given the person it means if it is
    /// a personal pronoun. Every other category belongs to all the words of
    /// its host.
    #[must_use]
    pub fn is_of(self, person: Option<Person>) -> bool {
        match self {
            Self::PronounGender => person == Some(Person::Sg3),
            Self::PronounNumber => person.is_some_and(Person::is_plural),
            _ => true,
        }
    }

    /// Whether its values are those of another category or of the lexicon,
    /// so that none of them can go while the others stay.
    #[must_use]
    pub const fn is_agreement(self) -> bool {
        matches!(
            self,
            Self::Agreement
                | Self::VerbGender
                | Self::NumberConcord
                | Self::Possessor
                | Self::PronounGender
                | Self::ObjectAgreement
        )
    }

    /// Whether it belongs to the many forms of a full paradigm. The values
    /// of the others are each shown once.
    #[must_use]
    pub const fn is_crossed(self) -> bool {
        matches!(
            self,
            Self::Number
                | Self::Case
                | Self::Agreement
                | Self::Tense
                | Self::Gender
                | Self::NumberConcord
                | Self::PronounCase
                | Self::PronounGender
                | Self::PronounNumber
        )
    }
}

/// A personal pronoun, or the person a verb agrees with.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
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
    pub const ALL: [Self; 6] = [
        Self::Sg1,
        Self::Sg2,
        Self::Sg3,
        Self::Pl1,
        Self::Pl2,
        Self::Pl3,
    ];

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

    /// The person that the pronoun with one of these meanings has. The
    /// inclusive 'we' is a first person plural as well.
    #[must_use]
    pub fn of(concepts: &[ConceptId]) -> Option<Self> {
        concepts.iter().find_map(|c| {
            let mut all = Self::ALL.into_iter();
            all.find(|p| p.concept() == c.0 || (*p == Self::Pl1 && c.0 == INCLUSIVE))
        })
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

/// What ends the name of a value of [`Category::ObjectAgreement`], after the
/// value that agreement with the subject has.
pub const OF_OBJECT: &str = ".OBJ";

/// The word class a category belongs to.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Host {
    Noun,
    Verb,
    /// Adjectives and demonstratives.
    Adjective,
    Pronoun,
}

impl Host {
    pub const ALL: [Self; 4] = [Self::Noun, Self::Verb, Self::Adjective, Self::Pronoun];
}

/// Morphological type.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum MorphType {
    Isolating,
    Agglutinating,
    Fusional,
}

/// Morphosyntactic alignment of core arguments, as case or agreement shows
/// it.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    Accusative,
    Ergative,
    /// Neither case nor agreement tells the core arguments apart.
    Neutral,
}

/// Basic order of subject, object and verb.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum BasicOrder {
    Sov,
    Svo,
    Vso,
    Vos,
    Ovs,
    Osv,
}

impl BasicOrder {
    /// Whether the object precedes the verb.
    #[must_use]
    pub const fn is_ov(self) -> bool {
        matches!(self, Self::Sov | Self::Osv | Self::Ovs)
    }

    /// The order written as in typology, "SOV".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sov => "SOV",
            Self::Svo => "SVO",
            Self::Vso => "VSO",
            Self::Vos => "VOS",
            Self::Ovs => "OVS",
            Self::Osv => "OSV",
        }
    }
}

/// How polar (yes/no) questions are formed.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PolarQuestion {
    Particle,
    VerbMorphology,
    Intonation,
    WordOrder,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_marks_nothing_is_named_by_what_it_leaves_over() {
        let rest = |c: Category, values: &[&str]| {
            let values: Vec<Gram> = values.iter().map(|g| Gram((*g).to_owned())).collect();
            c.name_of_rest(&values).map(|g| g.0)
        };
        let tense = |values: &[&str]| rest(Category::Tense, values);
        assert_eq!(tense(&["PRS", "PST", "FUT"]).as_deref(), Some("PRS"));
        assert_eq!(tense(&["PRS", "PST"]).as_deref(), Some("NPST"));
        assert_eq!(tense(&["NFUT", "FUT"]).as_deref(), Some("NFUT"));
        assert_eq!(tense(&["PRS"]), None);
        let source = |values: &[&str]| rest(Category::Evidentiality, values);
        assert_eq!(source(&["DIR", "INFR", "REP"]).as_deref(), Some("DIR"));
        assert_eq!(source(&["DIR", "REP"]).as_deref(), Some("NREP"));
        assert_eq!(rest(Category::Number, &["SG", "PL"]), None);
    }
}
