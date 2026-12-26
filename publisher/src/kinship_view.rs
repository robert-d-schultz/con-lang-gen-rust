//! The view of the kin terms: which relatives share a word.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::history::History;
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::catalogue::KinPart;
use conlang_engine::lexicon::kinship::KinshipChange;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::formation_view::WordView;
use crate::shared::gloss_of;

#[derive(Debug, Serialize)]
pub struct KinPartView {
    pub part: &'static str,
    pub pattern: String,
    pub terms: Vec<WordView>,
}

#[derive(Debug, Serialize)]
pub struct KinshipView {
    pub parts: Vec<KinPartView>,
    /// The word for each relative in the diagram, by concept; none if some
    /// relative has no word.
    pub diagram: Option<BTreeMap<&'static str, String>>,
    /// What changed since the parent: the part, and its patterns before and
    /// after.
    pub changes: Vec<(&'static str, String, String)>,
}

const fn name(part: KinPart) -> &'static str {
    match part {
        KinPart::Siblings => "brothers and sisters",
        KinPart::Parents => "parents and their siblings",
        KinPart::Grandparents => "grandparents",
    }
}

/// The relatives of each part, eldest line first.
const fn relatives(part: KinPart) -> &'static [&'static str] {
    match part {
        KinPart::Siblings => &["brother", "sister", "younger_brother", "younger_sister"],
        KinPart::Parents => &[
            "father",
            "mother",
            "fathers_brother",
            "mothers_brother",
            "fathers_sister",
            "mothers_sister",
        ],
        KinPart::Grandparents => &["grandfather", "grandmother"],
    }
}

/// Reads off the kin terms of a language, and what changed since its parent.
pub fn build(record: &FamilyRecord, lang: &Language, history: Option<&History>) -> KinshipView {
    let part = |(part, pattern): (&KinPart, &String)| {
        let mut seen: BTreeSet<LexemeId> = BTreeSet::new();
        let words = relatives(*part).iter().filter_map(|c| {
            let l = lang.lexicon.for_concept(c)?;
            seen.insert(l.id).then(|| WordView {
                form: l.form.to_string(),
                gloss: gloss_of(record, lang, l.id),
            })
        });
        KinPartView {
            part: name(*part),
            pattern: pattern.clone(),
            terms: words.collect(),
        }
    };
    let changes = history.iter().flat_map(|h| &h.kinship_changes);
    let change = |c: &KinshipChange| (name(c.part), c.from.clone(), c.to.clone());
    let parts = [KinPart::Grandparents, KinPart::Parents, KinPart::Siblings];
    let all = parts.iter().flat_map(|p| relatives(*p));
    let called = |c: &&'static str| Some((*c, lang.lexicon.for_concept(c)?.form.to_string()));
    KinshipView {
        diagram: all.map(called).collect(),
        parts: lang.lexicon.kinship.iter().map(part).collect(),
        changes: changes.map(change).collect(),
    }
}
