//! What the personal pronouns of a language tell apart, and how they are used:
//! the facts of the syntax section's part on them.

use conlang_engine::grammar::construction::{Construction, Pattern};
use conlang_engine::grammar::terms::{Category, INCLUSIVE, Person};
use conlang_engine::record::Language;
use serde::Serialize;

/// The two words for 'we'.
#[derive(Debug, Serialize)]
pub struct WeView {
    pub inclusive: String,
    pub exclusive: String,
    /// Whether the verb tells them apart too, if it agrees.
    pub on_verb: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct PronounFacts {
    /// Whether the third person shows gender: that of the `noun`, that of
    /// what it means where nouns have none (`sense`), or `none` though nouns
    /// have one.
    pub gender: Option<&'static str>,
    /// The names of the numbers beside the plural.
    pub numbers: Vec<&'static str>,
    /// Whether nouns have the first of them too.
    pub on_nouns: bool,
    pub we: Option<WeView>,
    /// Whom one speaks to with respect: `plural`, `they` or `title`, or
    /// `same` where it makes no difference.
    pub address: Option<&'static str>,
}

const fn number(gram: &str) -> &'static str {
    match gram.as_bytes() {
        b"DU" => "dual",
        b"TRI" => "trial",
        b"PAUC" => "paucal",
        _ => "plural",
    }
}

#[must_use]
pub fn facts(lang: &Language) -> PronounFacts {
    let m = &lang.grammar.morphology;
    let shown = m.system(Category::PronounGender).is_some();
    let more = m.system(Category::PronounNumber);
    let more = more.into_iter().flat_map(|s| s.values.iter().skip(1));
    let more: Vec<_> = more.collect();
    let word = |c: &str| Some(lang.lexicon.for_concept(c)?.form.to_string());
    let we = word(INCLUSIVE).zip(word(Person::Pl1.concept()));
    PronounFacts {
        gender: match (shown, m.sorts_nouns()) {
            (true, true) => Some("noun"),
            (true, false) => Some("sense"),
            (false, true) => Some("none"),
            (false, false) => None,
        },
        on_nouns: more.first().is_some_and(|g| m.has(Category::Number, g)),
        numbers: more.iter().map(|g| number(&g.0)).collect(),
        we: we.map(|(inclusive, exclusive)| WeView {
            inclusive,
            exclusive,
            on_verb: (m.system(Category::Agreement)).map(|_| lang.grammar.has_clusivity()),
        }),
        address: (lang.grammar.syntax.pattern(Construction::Address)).map(|p| match p {
            Pattern::PluralYou => "plural",
            Pattern::PoliteThey => "they",
            Pattern::Title => "title",
            _ => "same",
        }),
    }
}
