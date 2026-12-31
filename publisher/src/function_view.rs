//! The function words of a language in words: what its articles, its markers
//! of possibility and necessity and its classifiers cover, and what nothing
//! marks.

use std::collections::BTreeSet;

use conlang_engine::grammar::functions::{
    ArticleRange, ClassifierUse, Flavour, Force, ModalRange, Range, Reference,
};
use conlang_engine::grammar::terms::Category;
use conlang_engine::grammar::{Exponent, Placement};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::{FamilyRecord, Language};
use conlang_engine::sentence::Sentence;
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
    /// What it is used for.
    pub covers: String,
    /// The word that an article is the same as, or the verb that a modal is.
    pub word: Option<String>,
    /// For a modal, whether it leaves it to the context if a thing is possible
    /// or necessary.
    pub open: bool,
    /// The examples that it occurs in, among those for articles or modals, by
    /// id.
    pub examples: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct FunctionsView {
    pub articles: Vec<MarkerView>,
    /// What no article is used for, where there are articles.
    pub without_article: Option<String>,
    /// Whether an article goes with a demonstrative or a possessor, where
    /// one could.
    pub stacks: Option<bool>,
    /// Whether some article is for what was mentioned before, and for what is
    /// known without mention.
    pub article_when_mentioned: bool,
    pub article_when_known: bool,
    pub modals: Vec<MarkerView>,
    /// What no modal says, where there are modals.
    pub without_modal: Option<String>,
    /// What a classifier follows, as "a numeral or a demonstrative".
    pub classified: Option<String>,
    pub classifier_with_possessor: bool,
    pub classifier_as_article: bool,
}

/// Joins phrases, as "a, b and c".
pub fn listed<S: AsRef<str>>(all: &[S], word: &str) -> String {
    match all {
        [] => String::new(),
        [one] => one.as_ref().to_owned(),
        [first @ .., last] => {
            let first: Vec<&str> = first.iter().map(AsRef::as_ref).collect();
            format!("{} {word} {}", first.join(", "), last.as_ref())
        }
    }
}

/// What a step of the scale of reference is called.
const fn step(r: Reference) -> &'static str {
    match r {
        Reference::Anaphoric => "anaphoric definites",
        Reference::Unique => "definites that were not mentioned before",
        Reference::Introduced => "specific indefinites that are taken up again",
        Reference::Incidental => "specific indefinites that are not taken up again",
        Reference::Nonspecific => "nonspecific indefinites, as in `any horse'",
    }
}

/// What a run of steps comes to.
fn steps(first: Reference, last: Reference) -> String {
    use Reference as R;
    let whole = match (first, last) {
        (R::Anaphoric, R::Unique) => "definites, whether mentioned before or not",
        (R::Anaphoric, R::Incidental) => "definites and specific indefinites",
        (R::Anaphoric, R::Nonspecific) => {
            "definites and indefinites alike, so that it only shows that a noun is there"
        }
        (R::Unique, R::Incidental) => {
            "specific noun phrases, definite or not, unless they were mentioned before"
        }
        (R::Unique, R::Nonspecific) => "all noun phrases but anaphoric definites",
        (R::Introduced, R::Incidental) => "specific indefinites",
        (R::Introduced, R::Nonspecific) => "indefinites, specific or not",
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

/// What some steps come to: neighbours by the name of their run.
fn of_steps(all: &[Reference], word: &str) -> String {
    let place = |r: &Reference| Reference::ALL.iter().position(|x| x == r);
    let run = all
        .windows(2)
        .all(|w| place(&w[0]).map(|p| p + 1) == place(&w[1]));
    match (all.first(), all.last()) {
        (Some(&first), Some(&last)) if run => steps(first, last),
        _ => listed(&all.iter().copied().map(step).collect::<Vec<_>>(), word),
    }
}

fn article_covers(r: ArticleRange) -> String {
    of_steps(&r.steps().into_iter().collect::<Vec<_>>(), "and")
}

/// What possibility or necessity of a kind is called, or both together.
const fn matter(force: Option<Force>, flavour: Flavour) -> &'static str {
    match (force, flavour) {
        (Some(Force::Possibility), Flavour::Ability) => "ability",
        (Some(Force::Necessity), Flavour::Ability) => "need",
        (None, Flavour::Ability) => "ability and need",
        (Some(Force::Possibility), Flavour::Circumstance) => "circumstantial possibility",
        (Some(Force::Necessity), Flavour::Circumstance) => "circumstantial necessity",
        (None, Flavour::Circumstance) => "circumstantial possibility and necessity",
        (Some(Force::Possibility), Flavour::Duty) => "permission",
        (Some(Force::Necessity), Flavour::Duty) => "obligation",
        (None, Flavour::Duty) => "permission and obligation",
        (Some(Force::Possibility), Flavour::Knowledge) => "epistemic possibility",
        (Some(Force::Necessity), Flavour::Knowledge) => "epistemic necessity",
        (None, Flavour::Knowledge) => "epistemic possibility and necessity",
    }
}

/// What the ids of the examples for a flavour begin with.
const fn kind_of_example(flavour: Flavour) -> &'static str {
    match flavour {
        Flavour::Ability => "ability_",
        Flavour::Circumstance => "circumstance_",
        Flavour::Duty => "duty_",
        Flavour::Knowledge => "knowledge_",
    }
}

/// Every flavour of a force, or of both.
const fn every_kind(force: Option<Force>) -> &'static str {
    match force {
        Some(Force::Possibility) => "possibility of every kind",
        Some(Force::Necessity) => "necessity of every kind",
        None => "possibility and necessity of every kind",
    }
}

fn modal_covers(r: &ModalRange) -> String {
    if r.flavours.len() == Flavour::ALL.len() {
        return every_kind(r.force()).to_owned();
    }
    let all: Vec<&str> = r.flavours.iter().map(|f| matter(r.force(), *f)).collect();
    // A pair that is itself "a and b" is set off by commas.
    match all.as_slice() {
        [one] => (*one).to_owned(),
        all if r.force().is_none() => all.join(", "),
        all => listed(all, "and"),
    }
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

/// What a marker gained and what it lost as its range changed; empty for
/// nothing. `None` if it is told better by what it covered and covers.
#[must_use]
pub fn moved(category: Category, from: &Gram, to: &Gram) -> Option<(String, String)> {
    match (Range::of(category, from)?, Range::of(category, to)?) {
        (Range::Article(a), Range::Article(b)) => {
            let (a, b) = (a.steps(), b.steps());
            let only = |x: &BTreeSet<Reference>, y: &BTreeSet<Reference>| {
                let left: Vec<Reference> = x.difference(y).copied().collect();
                of_steps(&left, "and")
            };
            Some((only(&b, &a), only(&a, &b)))
        }
        (Range::Modal(a), Range::Modal(b)) if a.force() == b.force() => {
            let only = |x: &ModalRange, y: &ModalRange| {
                let left = x.flavours.difference(&y.flavours);
                let left: Vec<&str> = left.map(|f| matter(x.force(), *f)).collect();
                listed(&left, "and")
            };
            Some((only(&b, &a), only(&a, &b)))
        }
        _ => None,
    }
}

/// What a classifier stands with, to follow "with".
#[must_use]
pub const fn usage(u: ClassifierUse) -> &'static str {
    match u {
        ClassifierUse::Counted => "numerals",
        ClassifierUse::Pointed => "demonstratives",
        ClassifierUse::Definite => "a bare noun, as a definite article",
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

/// The example sentences, of those with an id that passes, in which a gloss
/// stands.
fn found_in(lang: &Language, gram: &Gram, pass: impl Fn(&str) -> bool) -> Vec<String> {
    let shows = |s: &&Sentence| {
        let mut morphs = s.words.iter().flat_map(|w| &w.morphs);
        pass(&s.id) && morphs.any(|m| m.grammatical && m.gloss == gram.0)
    };
    let all = lang.sentences.examples.iter().filter(shows);
    all.map(|s| s.id.clone()).collect()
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
            open: false,
            examples: found_in(lang, gram, |id| {
                ["new_and_known", "any_at_all"].contains(&id)
            }),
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
            open: range.force().is_none(),
            examples: found_in(lang, gram, |id| {
                let kinds = Flavour::ALL.map(kind_of_example);
                kinds.iter().any(|k| id.starts_with(k))
            }),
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
/// a marker, and a force that has none at all by itself.
fn unsaid(all: &[(ModalRange, MarkerView)]) -> Vec<&'static str> {
    let lacks = |force, flavour| !all.iter().any(|(r, _)| r.covers(force, flavour));
    let whole = Force::ALL
        .into_iter()
        .find(|f| Flavour::ALL.into_iter().all(|x| lacks(*f, x)));
    let of = |flavour| {
        let open = |f: Force| lacks(f, flavour) && whole != Some(f);
        let [possible, necessary] = Force::ALL.map(|f| open(f).then_some(f));
        match (possible, necessary) {
            (None, None) => None,
            (Some(_), Some(_)) => Some(matter(None, flavour)),
            (one, other) => Some(matter(one.or(other), flavour)),
        }
    };
    let whole = whole.map(|f| match f {
        Force::Possibility => "possibility of any kind",
        Force::Necessity => "necessity of any kind",
    });
    let rest = Flavour::ALL.into_iter().filter_map(of);
    whole.into_iter().chain(rest).collect()
}

#[must_use]
pub fn build(record: &FamilyRecord, lang: &Language) -> FunctionsView {
    let syntax = &lang.grammar.syntax;
    let articles = articles(lang);
    let covered = |r: Reference| articles.iter().any(|(a, _)| a.covers(r));
    let bare: Vec<Reference> = (Reference::ALL.into_iter())
        .filter(|r| !covered(*r))
        .collect();
    let known = covered(Reference::Anaphoric) || covered(Reference::Unique);
    let modals = modals(record, lang);
    let unsaid = unsaid(&modals);
    let mut classified = Vec::new();
    for (u, name) in [
        (ClassifierUse::Counted, "a numeral"),
        (ClassifierUse::Pointed, "a demonstrative"),
    ] {
        if syntax.classifies(u) {
            classified.push(name);
        }
    }
    FunctionsView {
        without_article: (!articles.is_empty() && !bare.is_empty()).then(|| of_steps(&bare, "or")),
        stacks: known.then_some(syntax.article_stacks),
        article_when_mentioned: covered(Reference::Anaphoric),
        article_when_known: covered(Reference::Unique),
        articles: articles.into_iter().map(|(_, v)| v).collect(),
        without_modal: (!modals.is_empty() && !unsaid.is_empty()).then(|| listed(&unsaid, "or")),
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
