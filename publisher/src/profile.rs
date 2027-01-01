//! The grammars of the attested languages side by side with that of the
//! proto-language: a typological profile, and the forms of the pronouns, the
//! low numbers and the inflectional markers. The comparative chapter would
//! otherwise rest on words alone.

use conlang_engine::grammar::terms::Category;
use conlang_engine::grammar::{Exponent, Lever};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use serde::Serialize;

use crate::history_view::stress_adjective;
use crate::inflection_view::{affix, as_on_nouns};
use crate::shared::{Citation, in_order, person_order};
use crate::syntax_view;

/// A row of a table whose first column of forms is the proto-language's.
#[derive(Debug, Serialize)]
pub struct FormsRow {
    /// What the row is under, given on the first row under it.
    pub heading: String,
    pub label: String,
    /// Whether the cells are abbreviations of grammatical values.
    pub grams: bool,
    /// For a row of words, their romanized forms.
    pub spellings: Vec<String>,
    pub cells: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ProfileView {
    /// Traits by language, in words.
    pub traits: Vec<FormsRow>,
    pub pronouns: Vec<FormsRow>,
    pub numerals: Vec<FormsRow>,
    /// Markers that two or more of the languages have.
    pub markers: Vec<FormsRow>,
}

const PRONOUNS: [&str; 7] = ["i", "you_sg", "he", "we", "we_incl", "you_pl", "they"];

const NUMBERS: [&str; 10] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

/// The traits that are given as a list of grammatical values.
const GRAMS: [&str; 3] = ["number", "tense", "aspect"];

/// The traits of one language, under their headings.
fn traits(lang: &Language) -> Vec<(&'static str, &'static str, String)> {
    let facts = syntax_view::facts(lang);
    let fact = |key: &str| facts.get(key).cloned().unwrap_or_default();
    let syntax = &lang.grammar.syntax;
    let order = |lever: Lever, first: &str, last: &str| {
        let on = syntax.is(lever);
        (if on { first } else { last }).to_owned()
    };
    let morphology = &lang.grammar.morphology;
    let values = |c: Category| morphology.system(c).map(|s| s.values.len());
    let count = |n: Option<usize>| n.map_or_else(|| "none".to_owned(), |n| n.to_string());
    let list = |c: Category| {
        let Some(s) = morphology.system(c) else {
            return "none".to_owned();
        };
        let all: Vec<&str> = in_order(&s.values).iter().map(|g| g.0.as_str()).collect();
        all.join(", ")
    };
    let phonology = &lang.phonology;
    let tones = phonology.prosody.tones.len();
    let alignment = match fact("alignment").as_str() {
        "by_agreement" => "accusative".to_owned(),
        other => other.to_owned(),
    };
    let has = |c: Category| morphology.system(c).is_some();
    let mut agreement = Vec::new();
    if has(Category::Agreement) {
        agreement.push("person");
    }
    if has(Category::VerbGender) {
        agreement.push("gender");
    }
    if has(Category::ObjectAgreement) {
        agreement.push("person of object");
    }
    let agreement = if agreement.is_empty() {
        "none".to_owned()
    } else {
        agreement.join(", ")
    };
    let negation = match fact("negation").as_str() {
        "before" => "word before".to_owned(),
        "after" => "word after".to_owned(),
        other => other.to_owned(),
    };
    let negation = match fact("second_side").as_str() {
        side @ ("before" | "after") => format!("{negation} and word {side}"),
        _ => negation,
    };
    let sounds = "sounds";
    let (words, clause, phrase) = ("morphology", "clause", "noun phrase");
    vec![
        (
            sounds,
            "consonants",
            phonology.inventory.consonants.len().to_string(),
        ),
        (
            sounds,
            "vowels",
            phonology.inventory.vowels.len().to_string(),
        ),
        (sounds, "tones", count(Some(tones).filter(|n| *n > 0))),
        (
            sounds,
            "stress",
            phonology
                .prosody
                .stress
                .map_or("none", |s| stress_adjective(Some(s)))
                .to_owned(),
        ),
        (
            words,
            "type",
            format!("{:?}", morphology.kind).to_lowercase(),
        ),
        (words, "cases", count(values(Category::Case))),
        (words, "number", list(Category::Number)),
        (
            words,
            "genders",
            count(values(Category::Gender).or_else(|| values(Category::VerbGender))),
        ),
        (words, "tense", list(Category::Tense)),
        (words, "aspect", list(Category::Aspect)),
        (clause, "order", syntax.order().label().to_owned()),
        (clause, "alignment", alignment),
        (clause, "verb agrees in", agreement),
        (clause, "negation", negation),
        (
            clause,
            "question word",
            order(Lever::WhInitial, "first", "in situ"),
        ),
        (
            phrase,
            "adpositions",
            order(Lever::Postpositions, "after", "before"),
        ),
        (
            phrase,
            "genitive",
            order(Lever::GenitiveFirst, "before", "after"),
        ),
        (
            phrase,
            "adjective",
            order(Lever::AdjectiveFirst, "before", "after"),
        ),
        (
            phrase,
            "relative clause",
            order(Lever::RelativeFirst, "before", "after"),
        ),
        (
            phrase,
            "demonstrative",
            order(Lever::DemonstrativeFirst, "before", "after"),
        ),
        (
            phrase,
            "numeral",
            order(Lever::NumeralFirst, "before", "after"),
        ),
    ]
}

/// The forms of a few words, by what they mean in each language.
fn words(record: &FamilyRecord, languages: &[&Language], concepts: &[&str]) -> Vec<FormsRow> {
    let row = |c: &&str| {
        let gloss = record.concepts.iter().find(|(id, _)| id.0 == *c)?.1;
        let form = |l: &&Language| {
            let word = l.lexicon.for_concept(c);
            word.map(|w| Citation::of(l, w))
        };
        let words: Vec<Option<Citation>> = languages.iter().map(form).collect();
        let part = |of: fn(&Citation) -> &String| -> Vec<String> {
            let part = |w: &Option<Citation>| w.as_ref().map(of).cloned();
            words.iter().map(|w| part(w).unwrap_or_default()).collect()
        };
        let cells = part(|w| &w.form);
        cells.iter().any(|x| !x.is_empty()).then(|| FormsRow {
            heading: String::new(),
            label: gloss.gloss.clone(),
            grams: false,
            spellings: part(|w| &w.spelling),
            cells,
        })
    };
    concepts.iter().filter_map(row).collect()
}

/// The markers of the same values in each language, category by category.
fn markers(languages: &[&Language]) -> Vec<FormsRow> {
    type Key<'a> = (&'a Vec<Category>, &'a Vec<Gram>);
    let own = |l: &&Language| -> Vec<Exponent> {
        let all = l.grammar.morphology.exponents.iter();
        let shown = all.filter(|e| e.class.is_none() && e.process.is_none() && !as_on_nouns(l, e));
        shown.cloned().collect()
    };
    let all: Vec<Vec<Exponent>> = languages.iter().map(own).collect();
    let mut keys: Vec<Key<'_>> = Vec::new();
    for e in all.iter().flatten() {
        if !keys.contains(&(&e.categories, &e.grams)) {
            keys.push((&e.categories, &e.grams));
        }
    }
    // The values of a category together, the persons in their order.
    let first = |c: &Vec<Category>| keys.iter().position(|(k, _)| *k == c);
    let places: Vec<Option<usize>> = keys.iter().map(|(c, _)| first(c)).collect();
    let mut keys: Vec<(Option<usize>, Key<'_>)> = places.into_iter().zip(keys).collect();
    keys.sort_by_key(|(at, (_, grams))| {
        let persons: Vec<_> = grams.iter().map(person_order).collect();
        (*at, persons)
    });
    let mut out: Vec<FormsRow> = Vec::new();
    let mut under: Option<&Vec<Category>> = None;
    for (_, (categories, grams)) in keys {
        let of = |own: &Vec<Exponent>| {
            let mut same = own
                .iter()
                .filter(|e| (&e.categories, &e.grams) == (categories, grams));
            same.next().map(affix).unwrap_or_default()
        };
        let cells: Vec<String> = all.iter().map(of).collect();
        let overt = cells.iter().filter(|c| !c.is_empty() && *c != "Ø").count();
        if overt < 2 {
            continue;
        }
        let labels: Vec<&str> = categories.iter().map(|c| c.label()).collect();
        let grams: Vec<&str> = grams.iter().map(|g| g.0.as_str()).collect();
        out.push(FormsRow {
            heading: if under == Some(categories) {
                String::new()
            } else {
                labels.join(" + ")
            },
            label: grams.join("."),
            grams: false,
            spellings: Vec::new(),
            cells,
        });
        under = Some(categories);
    }
    out
}

/// Sets the proto-language beside the attested languages.
#[must_use]
pub fn build(record: &FamilyRecord, leaves: &[&LanguageNode]) -> ProfileView {
    let proto = std::iter::once(&record.root.language);
    let languages: Vec<&Language> = proto.chain(leaves.iter().map(|l| &l.language)).collect();
    let all: Vec<_> = languages.iter().map(|l| traits(l)).collect();
    let mut rows: Vec<FormsRow> = Vec::new();
    let mut under = "";
    for (i, (heading, label, _)) in all.first().into_iter().flatten().enumerate() {
        rows.push(FormsRow {
            heading: if *heading == under { "" } else { heading }.to_owned(),
            label: (*label).to_owned(),
            grams: GRAMS.contains(label),
            spellings: Vec::new(),
            cells: all
                .iter()
                .filter_map(|t| Some(t.get(i)?.2.clone()))
                .collect(),
        });
        under = heading;
    }
    ProfileView {
        traits: rows,
        pronouns: words(record, &languages, &PRONOUNS),
        numerals: words(record, &languages, &NUMBERS),
        markers: markers(&languages),
    }
}
