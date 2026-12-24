//! Sample paradigms, laid out as tables.

use std::collections::BTreeMap;

use conlang_engine::grammar::catalogue::Host;
use conlang_engine::grammar::{Cell, PARADIGM_CONCEPTS, Paradigm};
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::inflection_view::cell_text;
use crate::shared::{Row, Table, gloss_of, host_name};

/// One table of a paradigm: the categories outside the table's rows and
/// columns have the values in `fixed`.
#[derive(Debug, Serialize)]
pub struct ParadigmTable {
    pub fixed: Vec<String>,
    pub table: Table,
}

/// A form outside the paradigm's tables, with all its values.
#[derive(Debug, Serialize)]
pub struct OtherForm {
    pub grams: Vec<String>,
    pub form: String,
}

#[derive(Debug, Serialize)]
pub struct ParadigmView {
    pub host: String,
    pub gloss: String,
    pub tables: Vec<ParadigmTable>,
    pub others: Vec<OtherForm>,
}

/// Whether a paradigm is printed as tables. The pronouns have a table of
/// their own, and of the others the regular words show enough: those kept
/// for their class or their irregular stem are treated with those.
#[must_use]
pub fn in_full(lang: &Language, p: &Paradigm) -> bool {
    let shown = PARADIGM_CONCEPTS.iter().find(|(h, ..)| *h == p.host);
    let of_concept = |c: &&str| {
        lang.lexicon
            .for_concept(c)
            .is_some_and(|l| l.id == p.lexeme)
    };
    p.host != Host::Pronoun && shown.is_some_and(|(.., all)| all.iter().any(of_concept))
}

/// The view of a paradigm; `None` if its word class has no categories.
pub fn build(record: &FamilyRecord, lang: &Language, p: &Paradigm) -> Option<ParadigmView> {
    let systems = lang.grammar.morphology.host_categories(p.host);
    // Rows: the category with most values; columns: the next.
    let mut by_size: Vec<usize> = (0..systems.len()).collect();
    by_size.sort_by_key(|&i| std::cmp::Reverse(systems[i].values.len()));
    let ri = *by_size.first()?;
    let col = by_size.get(1).copied();
    let fixed: Vec<usize> = (0..systems.len())
        .filter(|i| *i != ri && Some(*i) != col)
        .collect();
    let value_index = |sys: usize, cell: &Cell| -> usize {
        cell.grams
            .get(sys)
            .and_then(|g| systems[sys].values.iter().position(|v| v == g))
            .unwrap_or(usize::MAX)
    };
    // One table per combination of the remaining categories, unmarked
    // values first.
    let mut groups: BTreeMap<Vec<usize>, Vec<&Cell>> = BTreeMap::new();
    for cell in &p.cells {
        let key = fixed.iter().map(|&i| value_index(i, cell)).collect();
        groups.entry(key).or_default().push(cell);
    }
    let col_values: Vec<String> = match col {
        Some(ci) => systems[ci].values.iter().map(|g| g.0.clone()).collect(),
        None => vec![String::new()],
    };
    let mut tables = Vec::new();
    let mut others = Vec::new();
    for cells in groups.into_values() {
        // A combination shown in a single cell is listed, not tabulated.
        if let [cell] = cells.as_slice() {
            others.push(OtherForm {
                grams: cell.grams.iter().map(|g| g.0.clone()).collect(),
                form: cell_text(cell),
            });
            continue;
        }
        let rows: Vec<Row> = systems[ri]
            .values
            .iter()
            .enumerate()
            .filter_map(|(r, rv)| {
                let row: Vec<String> = (0..col_values.len())
                    .map(|c| {
                        cells
                            .iter()
                            .find(|cell| {
                                value_index(ri, cell) == r
                                    && col.is_none_or(|ci| value_index(ci, cell) == c)
                            })
                            .map(|cell| cell_text(cell))
                            .unwrap_or_default()
                    })
                    .collect();
                row.iter().any(|c| !c.is_empty()).then(|| Row {
                    label: rv.0.clone(),
                    cells: row,
                })
            })
            .collect();
        let Some(first) = cells.first() else {
            continue;
        };
        tables.push(ParadigmTable {
            fixed: fixed
                .iter()
                .filter_map(|&i| first.grams.get(i).map(|g| g.0.clone()))
                .collect(),
            table: Table {
                header: col_values.clone(),
                rows,
            },
        });
    }
    Some(ParadigmView {
        host: host_name(p.host).to_owned(),
        gloss: gloss_of(record, lang, p.lexeme),
        tables,
        others,
    })
}
