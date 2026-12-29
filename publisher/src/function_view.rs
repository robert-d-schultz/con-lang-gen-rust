//! The function words of a language in words: what its articles, its markers
//! of possibility and necessity and its classifiers cover, and what nothing
//! marks.

use conlang_engine::grammar::functions::{
    ArticleRange, ClassifierUse, Flavour, Force, ModalRange, Range, Reference,
};
use conlang_engine::grammar::terms::Category;
use conlang_engine::grammar::{Exponent, Placement};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::construction_view::short;
use crate::shared::exponent_form;

/// One article, or one marker of possibility and necessity.
#[derive(Debug, Serialize)]
pub struct MarkerView {
    /// With a hyphen, if it is an affix.
    pub form: String,
    pub gloss: String,
    /// What kind of thing it is, as "a suffix on the noun".
    pub kind: String,
    /// What it is used for, to follow "for".
    pub covers: String,
    /// The word that an article is the same as, or the verb that a modal is.
    pub word: Option<String>,
    /// For a modal that leaves open whether it says that a thing is possible
    /// or necessary: the kind of matter it does tell, if it tells one.
    pub open: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct FunctionsView {
    pub articles: Vec<MarkerView>,
    /// What no article is used for, where there are articles.
    pub without_article: Option<String>,
    /// Whether an article goes with a demonstrative or a possessor, where
    /// one could.
    pub stacks: Option<bool>,
    pub modals: Vec<MarkerView>,
    /// What no modal says, where there are modals.
    pub without_modal: Option<String>,
    /// What a classifier follows, as "a number or a demonstrative".
    pub classified: Option<String>,
    pub classifier_with_possessor: bool,
    pub classifier_as_article: bool,
}

/// Joins phrases that follow "for", as "a, for b and for c".
fn listed(all: &[&str], word: &str) -> String {
    match all {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first @ .., last] => format!("{} {word} for {last}", first.join(", for ")),
    }
}

const fn step(r: Reference) -> &'static str {
    match r {
        Reference::Anaphoric => "what was mentioned before",
        Reference::Unique => "what is known without having been mentioned",
        Reference::Introduced => "something new of which more will be said",
        Reference::Incidental => "a certain thing that is named only in passing",
        Reference::Nonspecific => "no certain thing, as in `any horse'",
    }
}

/// What a run of steps comes to, to follow "for".
fn steps(first: Reference, last: Reference) -> String {
    use Reference as R;
    let whole = match (first, last) {
        (R::Anaphoric, R::Unique) => {
            "whatever the hearer can identify, whether it was mentioned before or not"
        }
        (R::Anaphoric, R::Incidental) => "any certain thing, known to the hearer or new",
        (R::Anaphoric, R::Nonspecific) => {
            "known things and new ones alike, so that it only shows that a noun is there"
        }
        (R::Unique, R::Nonspecific) => "everything but what was mentioned before",
        (R::Introduced, R::Incidental) => {
            "a certain thing that the hearer does not know, but not for `any'"
        }
        (R::Introduced, R::Nonspecific) => {
            "what the hearer cannot identify, whether a certain thing is meant or any at all"
        }
        _ => {
            let all = Reference::ALL.into_iter();
            let all: Vec<&str> = all
                .filter(|r| first <= *r && *r <= last)
                .map(step)
                .collect();
            return listed(&all, "and");
        }
    };
    whole.to_owned()
}

fn article_covers(r: ArticleRange) -> String {
    let all = r.steps();
    match (all.first(), all.last()) {
        (Some(&first), Some(&last)) => steps(first, last),
        _ => String::new(),
    }
}

const fn matter(force: Option<Force>, flavour: Flavour) -> &'static str {
    match (force, flavour) {
        (Some(Force::Possibility), Flavour::Ability) => "what someone is able to do",
        (Some(Force::Necessity), Flavour::Ability) => "what someone needs to do",
        (None, Flavour::Ability) => "what someone is able or needs to do",
        (Some(Force::Possibility), Flavour::Circumstance) => "what circumstances allow",
        (Some(Force::Necessity), Flavour::Circumstance) => "what is bound to happen",
        (None, Flavour::Circumstance) => "what can happen or is bound to",
        (Some(Force::Possibility), Flavour::Duty) => "what is permitted",
        (Some(Force::Necessity), Flavour::Duty) => "what is required",
        (None, Flavour::Duty) => "what is permitted or required",
        (Some(Force::Possibility), Flavour::Knowledge) => "what may be so for all one knows",
        (Some(Force::Necessity), Flavour::Knowledge) => "what one concludes must be so",
        (None, Flavour::Knowledge) => "what may or must be so for all one knows",
    }
}

fn modal_covers(r: &ModalRange) -> String {
    let all: Vec<&str> = r.flavours.iter().map(|f| matter(r.force(), *f)).collect();
    listed(&all, "and")
}

/// The one kind of matter that a marker of open force tells.
fn told_matter(r: &ModalRange) -> Option<&'static str> {
    if r.force().is_some() {
        return None;
    }
    let mut all = r.flavours.iter();
    let one = all.next().filter(|_| all.next().is_none())?;
    Some(match one {
        Flavour::Ability => "ability and need",
        Flavour::Circumstance => "circumstance",
        Flavour::Duty => "duty (it is deontic)",
        Flavour::Knowledge => "knowledge (it is epistemic)",
    })
}

/// What a gloss of an article or a modal covers, in words, for the history
/// of the grammar.
#[must_use]
pub fn covers(category: Category, gram: &Gram) -> Option<String> {
    Some(match Range::of(category, gram)? {
        Range::Article(r) => article_covers(r),
        Range::Modal(r) => modal_covers(&r),
    })
}

/// What a classifier stands with, to follow "with".
#[must_use]
pub const fn usage(u: ClassifierUse) -> &'static str {
    match u {
        ClassifierUse::Counted => "numbers",
        ClassifierUse::Pointed => "demonstratives",
        ClassifierUse::Definite => "a noun alone, to say that the hearer knows which one is meant",
        ClassifierUse::Possessed => "possessors",
    }
}

fn form(e: &Exponent) -> String {
    let form = exponent_form(e);
    match e.placement {
        Placement::Prefix => format!("{form}-"),
        Placement::Suffix => format!("-{form}"),
        Placement::ParticleBefore | Placement::ParticleAfter => form,
    }
}

/// The audible markers of a category on its own, in the order of its values.
fn heard(lang: &Language, category: Category) -> Vec<(&Gram, &Exponent)> {
    let morphology = &lang.grammar.morphology;
    let values = morphology.system(category).map(|s| &s.values);
    let marker = |g| {
        let mut all = morphology.exponents.iter();
        let own = |e: &&Exponent| e.categories == [category] && e.grams == [Gram::clone(g)];
        Some((
            g,
            all.find(|e| own(e) && e.class.is_none() && e.is_overt())?,
        ))
    };
    values.into_iter().flatten().filter_map(marker).collect()
}

fn articles(lang: &Language) -> Vec<(ArticleRange, MarkerView)> {
    let same = |form: &str| {
        let of = |(concept, gloss): (&str, &str)| {
            let word = lang.lexicon.for_concept(concept)?;
            (word.form.to_string() == form).then(|| gloss.to_owned())
        };
        [("that", "that"), ("this", "this"), ("one", "one")]
            .into_iter()
            .find_map(of)
    };
    let view = |(gram, e): (&Gram, &Exponent)| {
        let range = ArticleRange::of(gram)?;
        let form = form(e);
        let kind = match e.placement {
            Placement::Prefix => "a prefix on the noun",
            Placement::Suffix => "a suffix on the noun",
            Placement::ParticleBefore => "a word before the noun and its modifiers",
            Placement::ParticleAfter => "a word after the noun and its modifiers",
        };
        let view = MarkerView {
            gloss: gram.0.clone(),
            kind: kind.to_owned(),
            covers: article_covers(range),
            word: same(&form).filter(|_| e.placement.is_particle()),
            open: None,
            form,
        };
        Some((range, view))
    };
    let all = heard(lang, Category::Definiteness).into_iter();
    all.filter_map(view).collect()
}

fn modals(record: &FamilyRecord, lang: &Language) -> Vec<(ModalRange, MarkerView)> {
    let of = |gram: &Gram, form: String, kind: String, word: Option<String>| {
        let range = ModalRange::of(gram)?;
        let view = MarkerView {
            form,
            gloss: gram.0.clone(),
            kind,
            covers: modal_covers(&range),
            word,
            open: told_matter(&range),
        };
        Some((range, view))
    };
    let verbs = lang.grammar.syntax.modals.iter().filter_map(|m| {
        let word = lang.lexicon.for_concept(&m.concept.0)?;
        let gloss = short(record, &m.concept.0);
        of(&m.gram, word.form.to_string(), String::new(), Some(gloss))
    });
    let others = heard(lang, Category::Modality).into_iter();
    let others = others.filter_map(|(gram, e)| {
        let kind = match e.placement {
            Placement::Prefix => "a prefix on the verb",
            Placement::Suffix => "a suffix on the verb",
            Placement::ParticleBefore => "a particle before the verb",
            Placement::ParticleAfter => "a particle after the verb",
        };
        of(gram, form(e), kind.to_owned(), None)
    });
    verbs.chain(others).collect()
}

/// What no modal says: both forces of a flavour together, where neither has
/// a marker.
fn unsaid(all: &[(ModalRange, MarkerView)]) -> Vec<&'static str> {
    let lacks = |force, flavour| !all.iter().any(|(r, _)| r.covers(force, flavour));
    let of = |flavour| {
        let [possible, necessary] = Force::ALL.map(|f| lacks(f, flavour).then_some(f));
        match (possible, necessary) {
            (None, None) => None,
            (Some(_), Some(_)) => Some(matter(None, flavour)),
            (one, other) => Some(matter(one.or(other), flavour)),
        }
    };
    Flavour::ALL.into_iter().filter_map(of).collect()
}

#[must_use]
pub fn build(record: &FamilyRecord, lang: &Language) -> FunctionsView {
    let syntax = &lang.grammar.syntax;
    let articles = articles(lang);
    let covered = |r: Reference| articles.iter().any(|(a, _)| a.covers(r));
    let bare: Vec<&str> = (Reference::ALL.into_iter())
        .filter(|r| !covered(*r))
        .map(step)
        .collect();
    let known = covered(Reference::Anaphoric) || covered(Reference::Unique);
    let modals = modals(record, lang);
    let unsaid = unsaid(&modals);
    let mut classified = Vec::new();
    for (u, name) in [
        (ClassifierUse::Counted, "a number"),
        (ClassifierUse::Pointed, "a demonstrative"),
    ] {
        if syntax.classifies(u) {
            classified.push(name);
        }
    }
    let lacking = |all: &[&str]| (!all.is_empty()).then(|| listed(all, "or"));
    FunctionsView {
        without_article: lacking(&bare).filter(|_| !articles.is_empty()),
        stacks: known.then_some(syntax.article_stacks),
        articles: articles.into_iter().map(|(_, v)| v).collect(),
        without_modal: lacking(&unsaid).filter(|_| !modals.is_empty()),
        modals: modals.into_iter().map(|(_, v)| v).collect(),
        classified: (!classified.is_empty()).then(|| classified.join(" or ")),
        classifier_with_possessor: syntax.classifies(ClassifierUse::Possessed),
        classifier_as_article: syntax.classifies(ClassifierUse::Definite),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_range_is_told_apart_in_words() {
        let mut articles: Vec<String> = ArticleRange::all()
            .into_iter()
            .map(article_covers)
            .collect();
        let mut modals: Vec<String> = ModalRange::all().iter().map(modal_covers).collect();
        for all in [&mut articles, &mut modals] {
            let count = all.len();
            all.sort();
            all.dedup();
            assert_eq!(all.len(), count);
            assert!(all.iter().all(|x| !x.is_empty()));
        }
    }
}
