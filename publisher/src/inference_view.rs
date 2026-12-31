//! What is known of the time before the first texts of the area. Nobody
//! wrote of it, so an event is told only if the record has something that a
//! scholar could infer it from: laws of a branch, loanwords, the name of a
//! land, sites, or a language spoken there later.

use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::world::land::CellId;
use conlang_engine::world::{Event, Folk, Holder, RegionId};
use conlang_engine::writing::ScriptOrigin;
use serde::Serialize;

use crate::history_view::loans;
use crate::settlement_view::Citing;
use crate::shared::{Status, WordView, gloss_of};

/// Who wrote first, and when.
#[derive(Debug, Serialize)]
pub struct FirstTexts {
    pub language: String,
    /// Whether it is another family, whose languages go by one name.
    pub outside: bool,
    pub date_bp: u32,
}

/// What an event is inferred from.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Evidence {
    /// The name of the land is from this language.
    Name { language: String, means: String },
    /// The language has words from those of a family.
    Loans {
        language: String,
        family: String,
        /// Whether the language is reconstructed.
        old: bool,
        words: Vec<WordView>,
    },
    /// So many sites of the culture lie in the land.
    Sites { culture: String, count: usize },
    /// The language was spoken there later.
    Later { language: String },
}

/// The most loanwords that are cited for an event.
const CITED: usize = 2;

/// The oldest writing that is known, of the family and of the others. An
/// ancestor has some if there are inscriptions of it.
#[must_use]
pub fn first_texts(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Option<FirstTexts> {
    let nodes = record.root.nodes().into_iter();
    let own = nodes.map(|n| (&n.id, n.language.writing.as_ref(), false));
    let others = record
        .outsiders
        .iter()
        .map(|l| (&l.id, l.writing.as_ref(), true));
    let written = own.chain(others).filter_map(|(id, writing, outside)| {
        let (ScriptOrigin::Invented { date_bp } | ScriptOrigin::Borrowed { date_bp, .. }) =
            &writing?.origin
        else {
            return None;
        };
        Some(FirstTexts {
            language: name_of(id),
            outside,
            date_bp: *date_bp,
        })
    });
    // Of several of one date the first in the tree.
    written.reduce(|a, b| if b.date_bp > a.date_bp { b } else { a })
}

/// What a change of hands before the first texts is inferred from; empty if
/// nothing speaks for it.
#[must_use]
pub fn evidence(record: &FamilyRecord, event: &Event, cite: Citing<'_>) -> Vec<Evidence> {
    let Event::Taking {
        region, by, from, ..
    } = event
    else {
        return Vec::new();
    };
    let nodes = record.root.nodes();
    let node = |folk: &Folk| match &folk.who {
        Holder::Speakers { language } => nodes.iter().copied().find(|n| n.id == *language),
        _ => None,
    };
    let mut out = Vec::new();
    match (node(by), node(from)) {
        (Some(new), old) => {
            out.extend(name(record, *region, new, cite));
            if let Holder::Outside { family, .. } = &from.who {
                out.extend(loanwords(record, new, family, cite));
            }
            if old.is_none() {
                out.extend(sites(record, *region));
            }
            if out.is_empty() {
                out.extend(later(record, *region, new, cite));
            }
        }
        // Somebody took land from the family: only its name can tell.
        (None, Some(old)) => out.extend(name(record, *region, old, cite)),
        (None, None) => {}
    }
    out
}

/// The name of a land, if it is from a language.
fn name(
    record: &FamilyRecord,
    region: RegionId,
    node: &LanguageNode,
    cite: Citing<'_>,
) -> Option<Evidence> {
    let named = record.world.region(region)?.named.as_ref()?;
    (named.named_in == node.id).then_some(())?;
    Some(Evidence::Name {
        language: (cite.name_of)(&node.id),
        means: (cite.meaning_of)(region)?,
    })
}

/// The words of a branch from the language of those who had the land.
fn loanwords(
    record: &FamilyRecord,
    node: &LanguageNode,
    lender: &str,
    cite: Citing<'_>,
) -> Option<Evidence> {
    let from_them = loans(node).filter(|(from, _)| *from == lender);
    let words: Vec<WordView> = from_them
        .filter_map(|(_, c)| {
            Some(WordView {
                form: node.language.lexicon.get(c.new)?.form.to_string(),
                gloss: gloss_of(record, &node.language, c.new),
            })
        })
        .take(CITED)
        .collect();
    (!words.is_empty()).then(|| Evidence::Loans {
        language: (cite.name_of)(&node.id),
        family: (cite.name_of)(lender),
        old: matches!(Status::of(node), Status::Proto | Status::Ancestor),
        words,
    })
}

/// The sites of the proto-language's culture in a land.
fn sites(record: &FamilyRecord, region: RegionId) -> Option<Evidence> {
    let culture = record.world.culture.as_ref()?;
    let cells: &[CellId] = &record.world.region(region)?.cells;
    let there = culture.sites.iter().filter(|s| cells.contains(&s.cell));
    let count = there.count();
    (count > 0).then(|| Evidence::Sites {
        culture: culture.name.clone(),
        count,
    })
}

/// The first attested language, from a node down, that was spoken in a land
/// at its date.
fn later(
    record: &FamilyRecord,
    region: RegionId,
    node: &LanguageNode,
    cite: Citing<'_>,
) -> Option<Evidence> {
    let mut below = node.nodes().into_iter().filter(|n| n.children.is_empty());
    let there = below.find(|n| record.world.lands(&n.id, n.date_bp).contains(&region))?;
    Some(Evidence::Later {
        language: (cite.name_of)(&there.id),
    })
}
