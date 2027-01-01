//! The constructions of a language in words, for the syntax section and the
//! history of the grammar.

use conlang_engine::grammar::Syntax;
use conlang_engine::grammar::construction::{Classifier, Construction, Linker, Pattern};
use conlang_engine::grammar::copula::Copula;
use conlang_engine::grammar::terms::Host;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

/// The name of a construction, as the subject of a change.
#[must_use]
pub const fn name(c: Construction) -> &'static str {
    match c {
        Construction::Comparison => "comparison",
        Construction::Possession => "possession",
        Construction::Existence => "existence",
        Construction::Chaining => "a chain of actions by one subject",
        Construction::ObjectMarking => "the object",
        Construction::Focus => "focus",
        Construction::Prohibition => "a prohibition",
        Construction::Wanting => "the complement of `want' or `begin'",
        Construction::Purpose => "purpose",
        Construction::CountedNoun => "a counted noun",
        Construction::Giving => "the recipient of a gift",
        Construction::VerbPairs => "a pair such as `the house burned' and `he burned the house'",
        Construction::Quality => "adjectives as predicates",
        Construction::Identity => "a noun as predicate",
        Construction::Address => "respect for the one spoken to",
        Construction::Reflexive => "acting on oneself",
        Construction::Reciprocal => "acting on each other",
        Construction::Owned => "the possessor of kin and parts of the body",
        Construction::Joining => "`and'",
        Construction::Degree => "`very'",
        Construction::Excess => "`too'",
        Construction::ObjectIndexing => "the object",
    }
}

/// How a pattern expresses its construction, to follow "is expressed" or
/// the like.
#[must_use]
pub const fn manner(c: Construction, p: Pattern) -> &'static str {
    match (c, p) {
        (_, Pattern::FromStandard) => "with the standard marked like a place",
        (_, Pattern::Exceed) => "with the verb `win', in the sense of `exceed'",
        (_, Pattern::Contrast) => "by two clauses, one of them negated",
        (_, Pattern::ThanWord) => "with a word for `than', which is also the word for `what'",
        (Construction::Existence, Pattern::Have) => "with the verb `have' and no subject",
        (_, Pattern::Have) => "with a verb `have'",
        (_, Pattern::AtPossessor) => {
            "with the verb `be', the possessor being marked like a recipient or a place"
        }
        (_, Pattern::PossessorOf) => "with the verb `be' and a genitive: `the man's dog is'",
        (_, Pattern::PossessorTopic) => {
            "with the verb `be', the possessor standing before the clause as its topic"
        }
        (_, Pattern::WithPossessed) => {
            "with the verb `be' and a companion: `the man is with a dog'"
        }
        (Construction::Identity, Pattern::Be) => "with a copula in every tense",
        (_, Pattern::Be) => "with the verb `be'",
        (_, Pattern::Posture) => "with the verb `sit'",
        (_, Pattern::Coordination) => "with an independent clause for each action",
        (_, Pattern::Converb) => "with participles for all verbs but the last",
        (_, Pattern::Serial) => "by verbs in series, with nothing to join them",
        (Construction::ObjectIndexing, Pattern::Every) => "on the verb throughout",
        (Construction::ObjectIndexing, Pattern::Definite) => "on the verb only if it is definite",
        (Construction::ObjectIndexing, Pattern::Animate) => {
            "on the verb only if it is a person or an animal"
        }
        (_, Pattern::Every) => "by the accusative throughout",
        (_, Pattern::Definite) => "by the accusative only if it is definite",
        (_, Pattern::Animate) => "by the accusative only if it is a person or an animal",
        (_, Pattern::Fronted) => "by moving the phrase to the front of the clause",
        (_, Pattern::Cleft) => "by a cleft: `it is the wolf that…'",
        (_, Pattern::InPlace) => "by intonation alone, the phrase staying in its place",
        (_, Pattern::NegatedImperative) => "with the imperative and the negator",
        (_, Pattern::OwnForm) => "with a prohibitive form of the verb",
        (_, Pattern::NegatedStatement) => "with a negated statement: `you do not eat'",
        (_, Pattern::VerbalNoun) => "with a verbal noun",
        (_, Pattern::Clause) => "with a clause of its own",
        (_, Pattern::BareVerb) => "by a bare verb",
        (_, Pattern::Plural) => "in the plural",
        (_, Pattern::Singular) => "in the singular",
        (_, Pattern::RecipientMarked) => "with a case or an adposition, like a goal",
        (_, Pattern::TwoObjects) => "as a second object, without a mark of its own",
        (_, Pattern::RecipientAsObject) => {
            "as the object of `give', the gift being marked like an instrument"
        }
        (_, Pattern::Causative) => "by the plain verb without an object and its causative with one",
        (_, Pattern::Anticausative) => {
            "by the plain verb with an object and its passive without one"
        }
        (_, Pattern::Labile) => "by one verb with and without an object",
        (_, Pattern::TwoRoots) => "by two different verbs",
        (_, Pattern::AsVerb) => "like verbs",
        (_, Pattern::SomeAsVerbs) => "like verbs, but for a few common ones",
        (_, Pattern::AsNoun) => "like nouns",
        (_, Pattern::NotInPresent) => "with a copula, but not in the present",
        (_, Pattern::Never) => "without a copula",
        (_, Pattern::PlainYou) => "by no pronoun of its own",
        (_, Pattern::PluralYou) => "with the plural `you'",
        (_, Pattern::PoliteThey) => "with `they' in place of `you'",
        (_, Pattern::Title) => "with `the lord' in place of `you'",
        (_, Pattern::OnVerb) => "by a form of the verb",
        (_, Pattern::OwnWord) => "with a noun that does the work of a pronoun",
        (_, Pattern::PossessedNoun) => "with a noun and its possessor, as in `wash one's body'",
        (_, Pattern::OtherWord) => "with the word for `other'",
        (_, Pattern::AsReflexive) => "in the same way as acting on oneself",
        (_, Pattern::TwoClauses) => "in two clauses, one for each",
        (_, Pattern::Alike) => "as with any other noun",
        (_, Pattern::Unmarked) => "without the genitive",
        (_, Pattern::MustHave) => "in every case, if need be by a pronoun",
        (_, Pattern::SameWord) => "by one word for nouns and clauses",
        (_, Pattern::WithForNouns) => {
            "by a word between clauses, and by that for `with' between nouns"
        }
        (_, Pattern::Juxtaposed) => "by nothing but putting the two side by side",
        (_, Pattern::DegreeWord) => "by a word beside the adjective",
        (_, Pattern::Repeated) => "by saying the adjective twice",
        (_, Pattern::AsVery) => "in the same way as `very'",
    }
}

/// What kind of clause a linker introduces.
#[must_use]
pub const fn clauses(l: Linker) -> &'static str {
    match l {
        Linker::Relativizer => "relative clauses",
        Linker::Complementizer => "complement clauses",
        Linker::Purpose => "clauses of purpose",
        Linker::Temporal => "clauses of time",
    }
}

fn group_names(c: &Classifier) -> String {
    let names: Vec<&str> = (c.groups.iter())
        .flat_map(|g| crate::inflection_view::group_names(g))
        .copied()
        .collect();
    if names.is_empty() {
        "everything else".to_owned()
    } else {
        crate::function_view::listed(&names, "and")
    }
}

#[derive(Debug, Serialize)]
pub struct ClassifierView {
    pub form: String,
    pub gloss: String,
    pub counts: String,
}

/// The syntax section's facts on constructions.
#[derive(Debug, Serialize)]
pub struct ConstructionsView {
    pub comparison: Option<&'static str>,
    pub possession: Option<&'static str>,
    pub existence: Option<&'static str>,
    pub chaining: Option<&'static str>,
    pub object_marking: Option<&'static str>,
    pub focus: Option<&'static str>,
    pub prohibition: Option<&'static str>,
    pub wanting: Option<&'static str>,
    pub purpose: Option<&'static str>,
    pub counted_noun: Option<&'static str>,
    pub copula: CopulaView,
    /// How one acts on oneself and two on each other: `verb`, `word`,
    /// `noun`, `other`, `same` or `clauses`; and the noun, by gloss.
    pub reflexive: &'static str,
    pub reciprocal: &'static str,
    pub reflexive_word: Option<String>,
    /// How kin and parts of the body go with their possessor, what joins
    /// nouns and clauses, and how `too' is said, as the patterns are called.
    pub owned: Option<Pattern>,
    pub joining: Option<Pattern>,
    pub excess: Option<Pattern>,
    /// The word for `very', by gloss. None where the adjective is said twice.
    pub very: Option<String>,
    /// The words that introduce clauses of purpose and time, by gloss.
    pub purpose_word: Option<String>,
    pub temporal_word: Option<String>,
    pub classifiers: Vec<ClassifierView>,
    /// Whether the verb has a passive, an antipassive and an imperative.
    pub passive: bool,
    pub antipassive: bool,
    pub imperative: bool,
    /// How pairs like 'burn' with and without an object are told apart.
    pub verb_pairs: Option<Pattern>,
    /// The words of such a pair with two roots.
    pub pair_words: Vec<(String, String)>,
    /// The affix that makes a verb causative.
    pub causative: Option<String>,
}

/// What links a subject with a noun or an adjective that is said of it.
#[derive(Debug, Serialize)]
pub struct CopulaView {
    /// The copula of the present, and that of the past, by gloss. None where
    /// there is none.
    pub present: Option<String>,
    pub past: Option<String>,
    /// Whether that of the present is a verb.
    pub verb: bool,
    /// Whether it also has a sense of its own.
    pub other_sense: bool,
    /// How adjectives are predicated: `verb`, `some` or `noun`.
    pub quality: &'static str,
    /// Whether verbs have forms for an adjective to share.
    pub verbs_inflect: bool,
}

const fn acting(pattern: Option<Pattern>) -> &'static str {
    match pattern {
        Some(Pattern::OwnWord) => "word",
        Some(Pattern::PossessedNoun) => "noun",
        Some(Pattern::OtherWord) => "other",
        Some(Pattern::AsReflexive) => "same",
        Some(Pattern::TwoClauses) => "clauses",
        _ => "verb",
    }
}

fn copula(record: &FamilyRecord, lang: &Language) -> CopulaView {
    let grammar = &lang.grammar;
    let (present, past) = (grammar.copula(true), grammar.copula(false));
    let word = |c: &Option<Copula>| c.as_ref().map(|c| short(record, &c.concept.0));
    let shown = present.as_ref().or(past.as_ref());
    CopulaView {
        present: word(&present),
        past: word(&past),
        verb: shown.is_some_and(|c| c.verb),
        other_sense: shown.is_some_and(|c| *c != Copula::usual()),
        quality: match grammar.syntax.pattern(Construction::Quality) {
            Some(Pattern::AsVerb) => "verb",
            Some(Pattern::SomeAsVerbs) => "some",
            _ => "noun",
        },
        verbs_inflect: !grammar.morphology.host_categories(Host::Verb).is_empty(),
    }
}

#[must_use]
pub fn classifier(record: &FamilyRecord, lang: &Language, c: &Classifier) -> ClassifierView {
    let word = lang.lexicon.for_concept(&c.concept.0);
    ClassifierView {
        form: word.map(|l| l.form.to_string()).unwrap_or_default(),
        gloss: short(record, &c.concept.0),
        counts: group_names(c),
    }
}

/// The gloss of a concept without its explanation.
#[must_use]
pub fn short(record: &FamilyRecord, concept: &str) -> String {
    let found = record.concepts.iter().find(|(id, _)| id.0 == concept);
    found.map_or_else(
        || concept.to_owned(),
        |(_, c)| c.gloss.split(" (").next().unwrap_or_default().to_owned(),
    )
}

#[must_use]
pub fn build(record: &FamilyRecord, lang: &Language) -> ConstructionsView {
    use conlang_engine::grammar::terms::Category;
    use conlang_engine::lexicon::catalogue::Gram;
    let s: &Syntax = &lang.grammar.syntax;
    let how = |c: Construction| s.pattern(c).map(|p| manner(c, p));
    let has = |c: Category, g: &str| lang.grammar.morphology.has(c, &Gram(g.to_owned()));
    let causative = conlang_engine::lexicon::catalogue::AffixUse::Causative;
    let linker = |l| s.linker(l).map(|c| short(record, &c.0));
    ConstructionsView {
        comparison: how(Construction::Comparison),
        possession: how(Construction::Possession),
        existence: how(Construction::Existence),
        chaining: how(Construction::Chaining),
        object_marking: how(Construction::ObjectMarking),
        focus: how(Construction::Focus),
        prohibition: how(Construction::Prohibition),
        wanting: how(Construction::Wanting),
        purpose: how(Construction::Purpose),
        counted_noun: how(Construction::CountedNoun),
        copula: copula(record, lang),
        reflexive: acting(s.pattern(Construction::Reflexive)),
        reciprocal: acting(s.pattern(Construction::Reciprocal)),
        owned: s.pattern(Construction::Owned),
        joining: s.pattern(Construction::Joining),
        excess: s.pattern(Construction::Excess),
        very: s.degree.as_ref().map(|c| short(record, &c.0)),
        reflexive_word: s.reflexive.as_ref().map(|c| short(record, &c.0)),
        // Only a clause of its own is introduced by a word.
        purpose_word: linker(Linker::Purpose)
            .filter(|_| s.pattern(Construction::Purpose) == Some(Pattern::Clause)),
        temporal_word: linker(Linker::Temporal),
        classifiers: (s.classifiers.iter())
            .map(|c| classifier(record, lang, c))
            .collect(),
        verb_pairs: s.pattern(Construction::VerbPairs),
        pair_words: ["burn", "burn_tr"]
            .map(|c| lang.lexicon.for_concept(c).map(|l| l.form.to_string()))
            .into_iter()
            .collect::<Option<Vec<_>>>()
            .and_then(|w| Some((w.first()?.clone(), w.get(1)?.clone())))
            .into_iter()
            .collect(),
        passive: has(Category::Voice, "PASS"),
        antipassive: has(Category::Voice, "ANTIP"),
        imperative: has(Category::Form, "IMP"),
        causative: lang.formation.affix(causative).map(|a| {
            let form = a.form.to_string();
            if a.suffix {
                format!("-{form}")
            } else {
                format!("{form}-")
            }
        }),
    }
}
