//! The constructions of a language in words, for the syntax section and the
//! history of the grammar.

use conlang_engine::grammar::Syntax;
use conlang_engine::grammar::construction::{Classifier, Construction, Linker, Pattern};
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
            "with the copula, the possessor being marked like a recipient or a place"
        }
        (_, Pattern::PossessorOf) => "with the copula and a genitive: `the man's dog is'",
        (_, Pattern::PossessorTopic) => {
            "with the copula, the possessor standing before the clause as its topic"
        }
        (_, Pattern::WithPossessed) => "with the copula and a companion: `the man is with a dog'",
        (_, Pattern::Be) => "with the copula",
        (_, Pattern::Posture) => "with the verb `sit'",
        (_, Pattern::Coordination) => "by clauses joined with `and'",
        (_, Pattern::Converb) => "with participles for all verbs but the last",
        (_, Pattern::Serial) => "by verbs in series, with nothing to join them",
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
