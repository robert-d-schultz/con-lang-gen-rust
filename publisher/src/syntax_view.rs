//! A language's syntax as keys for the template: the order of words, and how
//! relations, questions and negation are marked.

use std::collections::BTreeMap;

use conlang_engine::grammar::construction::{Construction, Pattern};
use conlang_engine::grammar::terms::{Alignment, Category, OF_OBJECT, PolarQuestion};
use conlang_engine::grammar::{CategorySystem, Exponent, Expression, Grammar, Lever, Placement};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::Language;

use crate::history_view::THIRD_DEGREE;
use crate::shared::exponent_form;

/// The facts, by name.
#[must_use]
pub fn facts(lang: &Language) -> BTreeMap<String, String> {
    let syn = &lang.grammar.syntax;
    let mut syntax = BTreeMap::new();
    syntax.insert("order".to_owned(), syn.order().label().to_owned());
    for (key, lever, on, off) in [
        (
            "adpositions",
            Lever::Postpositions,
            "postpositions",
            "prepositions",
        ),
        ("genitive", Lever::GenitiveFirst, "before", "after"),
        ("adjective", Lever::AdjectiveFirst, "before", "after"),
        ("relative", Lever::RelativeFirst, "before", "after"),
        (
            "demonstrative",
            Lever::DemonstrativeFirst,
            "before",
            "after",
        ),
        ("numeral", Lever::NumeralFirst, "before", "after"),
        ("wh", Lever::WhInitial, "clause-initially", "in situ"),
    ] {
        let value = if syn.is(lever) { on } else { off };
        syntax.insert(key.to_owned(), value.to_owned());
    }
    let third = lang.lexicon.for_concept(THIRD_DEGREE).is_some();
    let degrees = if third { "three" } else { "two" };
    syntax.insert("distance".to_owned(), degrees.to_owned());
    let objects = syn.pattern(Construction::ObjectMarking);
    if matches!(objects, Some(Pattern::Definite | Pattern::Animate)) {
        syntax.insert("differential".to_owned(), "yes".to_owned());
    }
    let tense = lang.grammar.morphology.system(Category::Tense);
    if tense.is_some_and(|s| s.values.iter().any(|g| g.0 == "REC")) {
        syntax.insert("recent".to_owned(), "yes".to_owned());
    }
    marking_view(&lang.grammar, &mut syntax);
    object_view(&lang.grammar, &mut syntax);
    negation_view(lang, &mut syntax);
    syntax
}

/// The overt exponent of `gram` in a category expressed on its own.
fn exponent<'a>(grammar: &'a Grammar, category: Category, gram: &str) -> Option<&'a Exponent> {
    grammar
        .morphology
        .exponents
        .iter()
        .find(|e| e.categories == [category] && e.grams.iter().any(|g| g.0 == gram))
        .filter(|e| e.is_overt())
}

/// The syntax section's facts on how grammatical relations and polar
/// questions are marked, with what the sample paradigms show of them.
fn marking_view(grammar: &Grammar, syntax: &mut BTreeMap<String, String>) {
    let syn = &grammar.syntax;
    let categories = &grammar.morphology.categories;
    let system = |c: Category| categories.iter().find(|s| s.category == c);
    let mut put = |key: &str, value: &str| syntax.insert(key.to_owned(), value.to_owned());
    let agreement = system(Category::Agreement);
    let of_nouns = system(Category::Case);
    let of_pronouns = system(Category::PronounCase);
    // Pronouns may keep the distinction when nouns have lost it.
    let has_core = |c: &&CategorySystem| {
        let mut values = c.values.iter().take(2);
        values.any(|g| ["ACC", "ERG"].contains(&g.0.as_str()))
    };
    let pronouns_only = of_nouns.filter(has_core).is_none();
    let case = if pronouns_only {
        of_pronouns.filter(has_core).or(of_nouns)
    } else {
        of_nouns
    };
    if pronouns_only && case.is_some_and(|c| has_core(&c)) {
        put("core_case_of_pronouns", "yes");
    }
    if system(Category::Possessor).is_some() {
        put("possessor_marked", "yes");
    }
    // The first two cases, where they are those of the core arguments.
    let core = case.and_then(|c| c.values.get(..2)).filter(|c| {
        let object_or_agent = |g: &Gram| ["ACC", "ERG"].contains(&g.0.as_str());
        c.iter().any(object_or_agent)
    });
    if case.is_some() && core.is_none() {
        put("common_case", "yes");
    }
    put(
        "alignment",
        match (syn.alignment, core.is_some()) {
            (Alignment::Ergative, _) => "ergative",
            (Alignment::Accusative, true) => "accusative",
            (Alignment::Accusative, false) => "by_agreement",
            (Alignment::Neutral, _) => "neutral",
        },
    );
    if agreement.is_some() {
        put("agreement", "yes");
    }
    if let Some(core) = core
        && case.is_some_and(|c| grammar.always_alike(c.category, core))
    {
        put("core_cases_alike", "yes");
    }

    let merged = grammar.syncretisms(Category::Agreement);
    let all_alike = agreement.is_some_and(|a| grammar.always_alike(Category::Agreement, &a.values));
    put(
        "pro_drop",
        match (syn.is(Lever::ProDrop), agreement.is_some() && !all_alike) {
            (true, true) if merged.is_empty() => "by_agreement",
            (true, true) => "by_worn_agreement",
            (true, false) => "by_context",
            (false, _) => "no",
        },
    );

    let asking = exponent(grammar, Category::Interrogative, "Q");
    let (polar, form) = match syn.polar_question {
        PolarQuestion::Particle => (
            if syn.is(Lever::QuestionParticleFinal) {
                "a clause-final particle"
            } else {
                "a clause-initial particle"
            },
            syn.question_particle.as_ref().map(ToString::to_string),
        ),
        PolarQuestion::VerbMorphology => match asking {
            Some(e) if e.placement == Placement::Prefix => (
                "a prefix on the verb",
                Some(format!("{}-", exponent_form(e))),
            ),
            Some(e) => (
                "a suffix on the verb",
                Some(format!("-{}", exponent_form(e))),
            ),
            // Sound change wore the affix away.
            None => ("intonation alone", None),
        },
        PolarQuestion::Intonation => ("intonation alone", None),
        PolarQuestion::WordOrder => ("a change of word order", None),
    };
    put("polar", polar);
    if let Some(form) = form {
        put("polar_form", &form);
    }
}

/// The syntax section's facts on the verb's agreement with its object.
fn object_view(grammar: &Grammar, syntax: &mut BTreeMap<String, String>) {
    let category = Category::ObjectAgreement;
    let m = &grammar.morphology;
    let Some(system) = m.system(category) else {
        return;
    };
    let mut put = |key: &str, value: &str| syntax.insert(key.to_owned(), value.to_owned());
    let scope = match grammar.syntax.pattern(Construction::ObjectIndexing) {
        Some(Pattern::Definite) => "definite",
        Some(Pattern::Animate) => "animate",
        _ => "every",
    };
    put("object_agreement", scope);
    let heard = |person: &str| m.is_heard(category, &Gram(format!("{person}{OF_OBJECT}")));
    put(
        "object_third",
        match (heard("3SG"), heard("3PL")) {
            (true, _) => "marked",
            (false, true) => "plural",
            (false, false) => "none",
        },
    );
    let of = |c: Category| {
        let mut all = m.exponents.iter().filter(|e| e.categories.contains(&c));
        all.find(|e| e.is_overt() && e.process.is_none())
    };
    if let (Some(object), Some(subject)) = (of(category), of(Category::Agreement)) {
        let suffix = object.placement == Placement::Suffix;
        put("object_affix", if suffix { "suffix" } else { "prefix" });
        if object.placement == subject.placement {
            // Of two suffixes the outer comes second, of two prefixes first.
            let place = |c: Category| {
                let mut all = m.exponents.iter();
                all.position(|e| e.categories.contains(&c))
            };
            let outer = (object.rank, place(category)) > (subject.rank, place(Category::Agreement));
            put(
                "object_beside",
                if outer == suffix { "after" } else { "before" },
            );
        }
    }
    if grammar.syntax.is(Lever::ProDrop)
        && system
            .values
            .iter()
            .skip(1)
            .any(|g| m.is_heard(category, g))
    {
        let third = m.system(Category::PronounGender).is_some() && heard("3SG");
        put("object_dropped", if third { "but_gender" } else { "yes" });
    }
}

/// The sets of persons that share an agreement form, singulars first.
pub fn merged_persons(grammar: &Grammar) -> Vec<Vec<String>> {
    let order = |g: &String| (!g.contains("SG"), g.clone());
    let mut sets: Vec<Vec<String>> = grammar
        .syncretisms(Category::Agreement)
        .into_iter()
        .map(|set| {
            let mut persons: Vec<String> = set.into_iter().map(|g| g.0).collect();
            persons.sort_by_key(order);
            persons
        })
        .collect();
    sets.sort_by_key(|set| set.iter().map(order).collect::<Vec<_>>());
    sets
}

/// The syntax section's facts on negation: an affix, or a negator, which is
/// the grammar's particle or else the word for 'not'.
fn negation_view(lang: &Language, syntax: &mut BTreeMap<String, String>) {
    let grammar = &lang.grammar;
    let affixal = grammar
        .morphology
        .categories
        .iter()
        .any(|c| c.category == Category::Negation && c.expression == Expression::Affix);
    let before = grammar.syntax.is(Lever::NegationBeforeVerb);
    let place = match (affixal, before) {
        (true, true) => "prefix",
        (true, false) => "suffix",
        (false, true) => "before",
        (false, false) => "after",
    };
    syntax.insert("negation".to_owned(), place.to_owned());
    let form = |c: &str| lang.lexicon.for_concept(c).map(|l| l.form.to_string());
    let negator = grammar.syntax.negator.as_ref();
    let word = form(negator.map_or("not", |c| &c.0));
    let particle = exponent(grammar, Category::Negation, "NEG").map(|e| e.form.to_string());
    if !affixal && let Some(form) = particle.or(word) {
        syntax.insert("negator".to_owned(), form);
        if let Some(concept) = negator {
            syntax.insert("negator_gloss".to_owned(), concept.0.clone());
        }
    }
    if let Some(second) = &grammar.syntax.second_negator
        && let Some(form) = form(&second.0)
    {
        let side = if before { "after" } else { "before" };
        syntax.insert("second_negator".to_owned(), form);
        syntax.insert("second_gloss".to_owned(), second.0.clone());
        syntax.insert("second_side".to_owned(), side.to_owned());
    }
}
