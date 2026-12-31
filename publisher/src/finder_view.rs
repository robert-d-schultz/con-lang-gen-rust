//! The English finder: for each meaning the words that the languages have for
//! it, with what became of the proto-language's word where one was replaced.

use conlang_engine::lexicon::Origin;
use conlang_engine::lexicon::catalogue::ConceptId;
use conlang_engine::record::{FamilyRecord, LanguageNode};
use serde::Serialize;

use crate::formation_view::{made_of, maker_of};
use crate::index_view::sort_key;
use crate::language_view::branches_with;
use crate::shared::{Citation, Status, display_name, gloss_of, glosses, line_to};

/// Where a language has its word for a meaning from, if it is not the
/// proto-language's word for the same.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "of")]
pub enum Source {
    /// A new word, without a known origin.
    New,
    /// The printed name of the lender.
    Loan(String),
    /// What it was made of.
    Made(String),
    /// What the word meant before.
    Shifted(String),
}

#[derive(Debug, Serialize)]
pub struct FinderWord {
    /// The language's printed name.
    pub language: String,
    pub spelling: String,
    pub source: Option<Source>,
}

/// A meaning with its words.
#[derive(Debug, Serialize)]
pub struct FinderEntry {
    pub gloss: String,
    /// The proto-language's word, if an attested language gives evidence of
    /// it.
    pub proto: Option<Citation>,
    /// Those of the attested languages, in the order of the tree.
    pub words: Vec<FinderWord>,
}

/// How the last language of a line, from the proto-language down, came by its
/// word for a concept: what happened when that word first stood for it.
fn source(
    record: &FamilyRecord,
    line: &[&LanguageNode],
    concept: &ConceptId,
    name_of: &dyn Fn(&str) -> String,
) -> Option<Source> {
    let word = line.last()?.language.lexicon.for_concept(&concept.0)?.id;
    let had = |n: &&LanguageNode| {
        let words = &n.language.lexicon;
        words.for_concept(&concept.0).is_some_and(|w| w.id == word)
    };
    let kept = line.iter().rev().take_while(|n| had(n)).count();
    // Where it starts at the root, it is the old word.
    let before = line.len().checked_sub(kept + 1)?;
    if let Some(older) = line[before].language.lexicon.get(word) {
        return Some(Source::Shifted(glosses(record, &older.concepts)));
    }
    let new = line[before + 1].language.lexicon.get(word)?;
    Some(match &new.origin {
        Origin::Loan { from } => Source::Loan(name_of(from)),
        Origin::Coined => {
            let built = new.built.as_ref()?;
            let maker = maker_of(record, built).unwrap_or(&line[before + 1].language);
            Source::Made(made_of(built, &|id| gloss_of(record, maker, id)))
        }
        Origin::NewWord | Origin::ProtoRoot | Origin::Inherited => Source::New,
    })
}

/// Every meaning that an attested language has a word for, in the order of
/// the English alphabet.
#[must_use]
pub fn build(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<FinderEntry> {
    let attested: Vec<&LanguageNode> = (record.root.nodes().into_iter())
        .filter(|n| matches!(Status::of(n), Status::Living | Status::Extinct))
        .collect();
    let lines: Vec<Vec<&LanguageNode>> = attested
        .iter()
        .map(|n| line_to(&record.root, &n.id))
        .collect();
    let continued = branches_with(record);
    let root = &record.root.language;
    let mut out = Vec::new();
    for (concept, info) in &record.concepts {
        let word = |(node, line): (&&LanguageNode, &Vec<&LanguageNode>)| {
            let word = node.language.lexicon.for_concept(&concept.0)?;
            Some(FinderWord {
                language: display_name(node),
                spelling: Citation::of(&node.language, word).spelling,
                source: source(record, line, concept, name_of),
            })
        };
        let words: Vec<FinderWord> = attested.iter().zip(&lines).filter_map(word).collect();
        if words.is_empty() {
            continue;
        }
        let proto = root.lexicon.for_concept(&concept.0);
        let proto = proto.filter(|w| continued.contains_key(&w.id));
        out.push(FinderEntry {
            gloss: info.gloss.clone(),
            proto: proto.map(|w| Citation::of(root, w)),
            words,
        });
    }
    out.sort_by_cached_key(|e| sort_key(&e.gloss));
    out
}
