//! The comparative appendix: the record's analysis of the attested
//! languages arranged as tables. Shares are rounded integer percentages;
//! every count comes from the record.

use conlang_engine::analysis::{Condition, RARE, Reflex};
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::catalogue::ConceptId;
use conlang_engine::record::{FamilyRecord, LanguageNode};
use serde::Serialize;

use crate::environment;
use crate::profile::{self, ProfileView};
use crate::shared::{display_name, glosses, percent};
use crate::tex;

/// A row of a comparative table.
#[derive(Debug, Serialize)]
pub struct CompRow {
    pub label: String,
    pub cells: Vec<String>,
}

/// A row of the table of correspondences.
#[derive(Debug, Serialize)]
pub struct CorrespondenceRow {
    pub label: String,
    /// The reflexes in each language, the commonest first; none where no
    /// word with the segment survives.
    pub cells: Vec<Vec<ReflexView>>,
}

#[derive(Debug, Serialize)]
pub struct ReflexView {
    /// The sound, or `Ø`.
    pub sound: String,
    /// Whether it is in under a tenth of the words.
    pub rare: bool,
    /// When it was the outcome, in LaTeX; empty if no one cause says.
    pub when: String,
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
    /// Their grammars beside that of the proto-language.
    pub profile: ProfileView,
    /// Percentages of the proto-language's core vocabulary each keeps.
    pub retention: Vec<String>,
    /// Shared core vocabulary, as a lower triangle of percentages.
    pub shared: Vec<CompRow>,
    /// One row per proto-language segment.
    pub correspondences: Vec<CorrespondenceRow>,
    /// Cognate sets of core concepts going back to the proto-language, then
    /// those going back to an ancestor of a branch.
    pub cognates: Vec<CognateRow>,
    /// How many sets there are in all, and how many of them go back to an
    /// ancestor of a branch: the tables show only core vocabulary.
    pub sets: usize,
    pub innovations: usize,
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
    /// In the tables that have a column for the proto-language too.
    pub profile: String,
}

/// `share` thousandths of the line split among `n` columns, in LaTeX.
fn width(share: usize, n: usize) -> String {
    let each = share / n.max(1);
    format!("0.{each:03}\\linewidth")
}

/// A share in percent, or an empty cell if there is nothing to share.
fn share(n: u32, of: u32) -> String {
    percent(n, of).map_or_else(String::new, |p| p.to_string())
}

/// When an outcome was the outcome in the language `leaf`: the surroundings
/// if they can be told in a few words, else the law, which is another
/// language's if it applied before that of `leaf` split off. In LaTeX.
fn when(record: &FamilyRecord, condition: &Condition, leaf: &LanguageNode) -> String {
    let of = |id: &str| match record.root.find(id) {
        Some(node) if id != leaf.id => format!(" of {}", tex::escape(&display_name(node))),
        _ => String::new(),
    };
    let history = |id: &str| record.root.find(id)?.history.as_ref();
    match condition {
        Condition::Law {
            language,
            law,
            rules,
        } => {
            let change = law.checked_sub(1);
            let change = change.and_then(|k| history(language)?.sound_changes.get(k));
            let rules: Vec<_> = rules
                .iter()
                .filter_map(|r| change?.rules.get(r.checked_sub(1)?))
                .collect();
            let phrase = environment::phrase_all(&rules);
            phrase.unwrap_or_else(|| format!("by law {law}{}", of(language)))
        }
        Condition::Inherited { language, change } => {
            let change = change.checked_sub(1);
            let change = change.and_then(|k| history(language)?.inherited.get(k));
            change
                .and_then(|c| environment::phrase(&c.rule))
                .unwrap_or_default()
        }
        Condition::Sporadic => "sporadically".to_owned(),
        Condition::Elsewhere => "elsewhere".to_owned(),
    }
}

/// A language's reflexes of one segment: most frequent first.
fn reflex_cell(record: &FamilyRecord, reflexes: &[Reflex], leaf: &LanguageNode) -> Vec<ReflexView> {
    let total: u32 = reflexes.iter().map(|r| r.count).sum();
    reflexes
        .iter()
        .map(|r| {
            let when = r.condition.as_ref().map(|c| when(record, c, leaf));
            ReflexView {
                sound: r.segment.map_or_else(|| "Ø".to_owned(), |s| s.to_string()),
                rare: r.count * RARE < total,
                when: when.unwrap_or_default(),
            }
        })
        .collect()
}

/// Builds the comparative view of a record.
#[must_use]
pub fn build(record: &FamilyRecord) -> ComparativeView {
    let a = &record.analysis;
    let leaves: Vec<&LanguageNode> = a
        .languages
        .iter()
        .filter_map(|id| record.root.find(id))
        .collect();
    let index = |id: &str| a.languages.iter().position(|x| x == id);

    let retention = a.retention.iter().map(|r| share(r.kept, r.of)).collect();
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
                        .map(|s| share(s.shared, s.of))
                        .unwrap_or_default()
                })
                .collect(),
        })
        .collect();

    let correspondences = a
        .correspondences
        .iter()
        .map(|c| CorrespondenceRow {
            label: c.proto.to_string(),
            cells: c
                .reflexes
                .iter()
                .zip(&leaves)
                .map(|(r, leaf)| reflex_cell(record, r, leaf))
                .collect(),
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
    let is_core = |c: &ConceptId| record.concepts.get(c).is_some_and(|i| i.swadesh);
    let mut cognates = Vec::new();
    let (mut sets, mut innovations) = (0, 0);
    let mut branches: Vec<BranchCognates> = Vec::new();
    for set in &a.cognate_sets {
        let Some(origin) = record.root.find(&set.origin) else {
            continue;
        };
        sets += 1;
        innovations += usize::from(origin.history.is_some());
        let etymon = origin.language.lexicon.get(set.lexeme);
        if !etymon.is_some_and(|l| l.concepts.iter().any(is_core)) {
            continue;
        }
        if origin.history.is_none() {
            cognates.extend(row(set.lexeme, origin, &leaves));
            continue;
        }
        let mut members = origin.nodes();
        members.retain(|n| a.languages.contains(&n.id));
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
    let tree_order = record.root.nodes();
    branches.sort_by_key(|b| tree_order.iter().position(|n| n.id == b.key));

    ComparativeView {
        languages: leaves.iter().map(|l| display_name(l)).collect(),
        profile: profile::build(record, &leaves),
        extinct: leaves.iter().map(|l| l.date_bp > 0).collect(),
        retention,
        shared,
        correspondences,
        cognates,
        sets,
        innovations,
        branches,
        widths: Widths {
            reflex: width(780, leaves.len()),
            cognate: width(620, leaves.len()),
            profile: width(640, leaves.len() + 1),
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
}
