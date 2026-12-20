//! The comparative appendix: the record's analysis of the attested
//! languages arranged as tables. Shares are rounded integer percentages;
//! every count comes from the record.

use conlang_engine::analysis::Reflex;
use conlang_engine::lexicon::LexemeId;
use conlang_engine::record::{FamilyRecord, LanguageNode};
use serde::Serialize;

use crate::view::{display_name, glosses};

/// A row of a comparative table.
#[derive(Debug, Serialize)]
pub struct CompRow {
    pub label: String,
    pub cells: Vec<String>,
}

/// A cognate set as a row.
#[derive(Debug, Serialize)]
pub struct CognateRow {
    /// The etymon's form in the language it goes back to, and that
    /// language's printed name, when it is not the proto-language.
    pub etymon: String,
    pub origin: Option<String>,
    pub gloss: String,
    /// The form in each attested language, empty where it has none.
    pub forms: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ComparativeView {
    /// The attested languages' printed names, in tree order.
    pub languages: Vec<String>,
    pub extinct: Vec<bool>,
    /// Percentages of the proto-language's core vocabulary each keeps.
    pub retention: Vec<String>,
    /// Shared core vocabulary, as a lower triangle of percentages.
    pub shared: Vec<CompRow>,
    /// One row per proto-language segment.
    pub correspondences: Vec<CompRow>,
    /// Cognate sets going back to the proto-language, then those going back
    /// to an ancestor of a branch.
    pub cognates: Vec<CognateRow>,
    pub branches: Vec<BranchCognates>,
    /// Each language column's width in the landscape tables.
    pub widths: Widths,
}

/// The cognate sets going back to the ancestor of one branch, set out
/// for that branch's attested languages only.
#[derive(Debug, Serialize)]
pub struct BranchCognates {
    pub key: String,
    pub ancestor: String,
    pub languages: Vec<String>,
    pub rows: Vec<CognateRow>,
    /// Each language column's width; the table is set landscape when
    /// the branch has more than three languages.
    pub width: String,
    pub landscape: bool,
}

/// Column widths, as fractions of the line, so the tables fit however
/// many languages there are.
#[derive(Debug, Serialize)]
pub struct Widths {
    pub reflex: String,
    pub cognate: String,
}

/// `share` thousandths of the line split among `n` columns, in LaTeX.
fn width(share: usize, n: usize) -> String {
    let each = share / n.max(1);
    format!("0.{each:03}\\linewidth")
}

/// The attested languages at or below `node`, in tree order.
fn attested_below<'a>(
    node: &'a LanguageNode,
    attested: &[String],
    out: &mut Vec<&'a LanguageNode>,
) {
    if attested.contains(&node.id) {
        out.push(node);
    }
    for c in &node.children {
        attested_below(c, attested, out);
    }
}

fn find<'a>(node: &'a LanguageNode, id: &str) -> Option<&'a LanguageNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, id))
}

fn walk_ids(node: &LanguageNode, out: &mut Vec<String>) {
    out.push(node.id.clone());
    for c in &node.children {
        walk_ids(c, out);
    }
}

/// `n` out of `of` as a rounded percentage.
fn percent(n: u32, of: u32) -> String {
    if of == 0 {
        return String::new();
    }
    ((u64::from(n) * 100 + u64::from(of) / 2) / u64::from(of)).to_string()
}

/// A language's reflexes of one segment: most frequent first, those
/// behind under a tenth of the words in parentheses.
fn reflex_cell(reflexes: &[Reflex]) -> String {
    let total: u32 = reflexes.iter().map(|r| r.count).sum();
    if total == 0 {
        return "—".to_owned();
    }
    reflexes
        .iter()
        .map(|r| {
            let s = r.segment.map_or_else(|| "∅".to_owned(), |s| s.to_string());
            if r.count * 10 < total {
                format!("({s})")
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Builds the comparative view of a record.
#[must_use]
pub fn build(record: &FamilyRecord) -> ComparativeView {
    let a = &record.analysis;
    let leaves: Vec<&LanguageNode> = a
        .languages
        .iter()
        .filter_map(|id| find(&record.root, id))
        .collect();
    let index = |id: &str| a.languages.iter().position(|x| x == id);

    let retention = a.retention.iter().map(|r| percent(r.kept, r.of)).collect();
    let shared = leaves
        .iter()
        .enumerate()
        .map(|(i, leaf)| CompRow {
            label: display_name(leaf),
            cells: (0..leaves.len())
                .map(|j| {
                    if j >= i {
                        return String::new();
                    }
                    a.shared
                        .iter()
                        .find(|s| index(&s.a) == Some(j) && index(&s.b) == Some(i))
                        .map(|s| percent(s.shared, s.of))
                        .unwrap_or_default()
                })
                .collect(),
        })
        .collect();

    let correspondences = a
        .correspondences
        .iter()
        .map(|c| CompRow {
            label: c.proto.to_string(),
            cells: c.reflexes.iter().map(|r| reflex_cell(r)).collect(),
        })
        .collect();

    let row = |lexeme: LexemeId, origin: &LanguageNode, columns: &[&LanguageNode]| {
        let etymon = origin.language.lexicon.get(lexeme)?;
        Some(CognateRow {
            etymon: etymon.form.to_string(),
            origin: (origin.history.is_some()).then(|| display_name(origin)),
            gloss: glosses(record, &etymon.concepts),
            forms: columns
                .iter()
                .map(|leaf| {
                    leaf.language
                        .lexicon
                        .get(lexeme)
                        .map(|l| l.form.to_string())
                        .unwrap_or_default()
                })
                .collect(),
        })
    };
    let mut cognates = Vec::new();
    let mut branches: Vec<BranchCognates> = Vec::new();
    for set in &a.cognate_sets {
        let Some(origin) = find(&record.root, &set.origin) else {
            continue;
        };
        if origin.history.is_none() {
            cognates.extend(row(set.lexeme, origin, &leaves));
            continue;
        }
        let mut members = Vec::new();
        attested_below(origin, &a.languages, &mut members);
        let Some(r) = row(set.lexeme, origin, &members) else {
            continue;
        };
        match branches.iter_mut().find(|b| b.key == origin.id) {
            Some(b) => b.rows.push(r),
            None => branches.push(BranchCognates {
                key: origin.id.clone(),
                ancestor: display_name(origin),
                languages: members.iter().map(|l| display_name(l)).collect(),
                rows: vec![r],
                width: width(if members.len() > 3 { 580 } else { 540 }, members.len()),
                landscape: members.len() > 3,
            }),
        }
    }
    // Tree order, so the tables follow the chapters.
    let mut tree_order = Vec::new();
    walk_ids(&record.root, &mut tree_order);
    branches.sort_by_key(|b| tree_order.iter().position(|id| *id == b.key));

    ComparativeView {
        languages: leaves.iter().map(|l| display_name(l)).collect(),
        extinct: leaves.iter().map(|l| l.date_bp > 0).collect(),
        retention,
        shared,
        correspondences,
        cognates,
        branches,
        widths: Widths {
            reflex: width(780, leaves.len()),
            cognate: width(620, leaves.len()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_share_the_line() {
        assert_eq!(width(780, 6), "0.130\\linewidth");
        assert_eq!(width(640, 9), "0.071\\linewidth");
    }

    #[test]
    fn percentages_round_to_the_nearest() {
        assert_eq!(percent(1, 3), "33");
        assert_eq!(percent(2, 3), "67");
        assert_eq!(percent(1, 2), "50");
        assert_eq!(percent(0, 0), "");
    }
}
