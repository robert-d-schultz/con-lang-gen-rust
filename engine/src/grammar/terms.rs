//! The terms grammars are described in: categories, word classes that
//! inflect, and the types of morphology and clause that languages have.
//! Everything else about grammar builds on them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
}

impl Category {
    /// The categories of the verb of which one at least is there wherever it
    /// agrees with something (Greenberg's Universal 30).
    pub const OF_EVENTS: [Self; 3] = [Self::Tense, Self::Aspect, Self::Mood];

    /// What a language with this category always has too: at least one of
    /// these.
    #[must_use]
    pub const fn rests_on(self) -> &'static [Self] {
        match self {
            Self::Agreement | Self::VerbGender => &Self::OF_EVENTS,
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
        }
    }

    /// The category that shows agreement with this one, and so changes when
    /// this one does.
    #[must_use]
    pub const fn agreeing(self) -> Option<Self> {
        match self {
            Self::Gender => Some(Self::VerbGender),
            Self::Number => Some(Self::NumberConcord),
            _ => None,
        }
    }

    /// Whether its values are those of another category or of the lexicon,
    /// so that none of them can go while the others stay.
    #[must_use]
    pub const fn is_agreement(self) -> bool {
        matches!(
            self,
            Self::Agreement | Self::VerbGender | Self::NumberConcord | Self::Possessor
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
        )
    }
}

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
