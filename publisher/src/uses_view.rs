//! What the values of a language's categories are used for, with the examples
//! that show it. The uses come from the record, and which value serves for
//! which follows from the values that the language has.

use conlang_engine::grammar::terms::Category;
use conlang_engine::grammar::uses::Use;
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::function_view::listed;
use crate::shared::host_name;

/// The categories that are told of, those of the noun first. What articles,
/// modals and voices are for is told of with the syntax.
const TOLD: [Category; 6] = [
    Category::Number,
    Category::Case,
    Category::Tense,
    Category::Aspect,
    Category::Mood,
    Category::Evidentiality,
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ValueUseView {
    pub gram: String,
    /// The value by its name, as "recent past".
    pub name: String,
    /// What it is used for.
    pub covers: String,
    /// Whether it is the value that a word without a marker has.
    pub unmarked: bool,
    /// Whether its marker has worn away.
    pub silent: bool,
    /// The examples that show it, by id.
    pub examples: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CategoryUseView {
    /// As in "number agreement".
    pub name: String,
    pub host: String,
    pub values: Vec<ValueUseView>,
    /// What no value is used for.
    pub without: Option<String>,
    /// Whether the language compared uses its values alike.
    pub same: bool,
}

/// The examples that show a use.
const fn examples_of(name: Use) -> &'static [&'static str] {
    match name {
        Use::Two => &["dual"],
        Use::Three => &["trial"],
        Use::Few => &["paucal"],
        Use::Many => &["quantifier"],
        Use::Agent | Use::Object | Use::Past | Use::Completed => &["transitive"],
        Use::Owner => &["genitive"],
        Use::Place => &["place"],
        Use::Source => &["comparison"],
        Use::Instrument => &["instrument"],
        Use::Recipient => &["recipient"],
        Use::Holder => &["possession"],
        Use::Remote => &["remote_past"],
        Use::Recent => &["recent_past"],
        Use::Future => &["future"],
        Use::Underway => &["in_progress", "background"],
        Use::Lasting => &["copula"],
        Use::Habitual => &["habit"],
        Use::Wanted => &["wanting"],
        Use::Wished => &["wish"],
        Use::Unreal => &["unreal"],
        Use::Unseen => &["unseen"],
        Use::Inferred => &["inferred"],
        Use::Reported => &["reported"],
        Use::One
        | Use::Subject
        | Use::Goal
        | Use::Companion
        | Use::Present
        | Use::Stated
        | Use::Seen => &[],
    }
}

fn category(record: &FamilyRecord, lang: &Language, c: Category) -> Option<CategoryUseView> {
    let morphology = &lang.grammar.morphology;
    let system = morphology.system(c)?;
    let shows = |id: &str, gram: &Gram| {
        let mut all = lang.sentences.examples.iter();
        all.find(|s| s.id == id).is_some_and(|s| {
            let mut morphs = s.words.iter().flat_map(|w| &w.morphs);
            morphs.any(|m| m.grammatical && m.gloss.split('.').any(|g| g == gram.0))
        })
    };
    let mut open: Vec<Use> = Use::ALL.to_vec();
    let mut values = Vec::new();
    for (i, gram) in system.values.iter().enumerate() {
        let uses = record.uses.of(system, gram);
        open.retain(|u| !uses.contains(u));
        // That what is not marked is so, now and one goes without saying.
        let plain = [Use::One, Use::Present, Use::Stated];
        let nothing_new = i == 0 && uses.len() == 1 && plain.contains(&uses[0]);
        if uses.is_empty() || nothing_new {
            continue;
        }
        let mut examples: Vec<String> = Vec::new();
        for id in uses.iter().flat_map(|u| examples_of(*u)) {
            // What has no marker shows nothing.
            if (i == 0 || shows(id, gram)) && !examples.iter().any(|x| x == id) {
                examples.push((*id).to_owned());
            }
        }
        values.push(ValueUseView {
            gram: gram.0.clone(),
            name: record
                .abbreviations
                .get(&gram.0)
                .cloned()
                .unwrap_or_default(),
            covers: listed(&record.uses.in_words(&uses), "and"),
            unmarked: i == 0,
            silent: i > 0 && !morphology.is_heard(c, gram),
            examples,
        });
    }
    let of_category = |u: &Use| {
        let mut all = record.uses.single.iter();
        all.any(|x| x.name == *u && x.category == c)
    };
    open.retain(of_category);
    (!values.is_empty()).then(|| CategoryUseView {
        name: c.label().to_owned(),
        host: host_name(system.host).to_owned(),
        values,
        without: (!open.is_empty()).then(|| listed(&record.uses.in_words(&open), "or")),
        same: false,
    })
}

/// `compared` is the language, if any, whose description spares this one the
/// uses that are the same.
#[must_use]
pub fn build(
    record: &FamilyRecord,
    lang: &Language,
    compared: Option<&Language>,
) -> Vec<CategoryUseView> {
    let view = |c: Category| {
        let own = category(record, lang, c)?;
        let other = compared.and_then(|l| category(record, l, c));
        let told = |v: &CategoryUseView| -> Vec<(String, String, bool)> {
            let all = v.values.iter();
            all.map(|x| (x.gram.clone(), x.covers.clone(), x.silent))
                .collect()
        };
        let same = other.is_some_and(|o| told(&o) == told(&own) && o.without == own.without);
        Some(CategoryUseView { same, ..own })
    };
    TOLD.into_iter().filter_map(view).collect()
}
