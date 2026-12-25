//! Sample paradigms, laid out as tables.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::terms::Host;
use conlang_engine::grammar::{Cell, PARADIGM_CONCEPTS, Paradigm};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::inflection_view::cell_text;
use crate::shared::{Row, Table, gloss_of, host_name};

/// The lines that a table takes beside its rows: header, caption and space.
const AROUND_TABLE: usize = 4;

/// One table of a paradigm: the categories outside the table's rows and
/// columns have the values in `fixed`.
#[derive(Debug, Serialize)]
pub struct ParadigmTable {
    /// Its place in the paradigm, from 1.
    pub number: usize,
    pub fixed: Vec<String>,
    pub table: Table,
    /// Set if its forms are those of an earlier table with a particle.
    pub added: Option<Added>,
}

/// A table whose forms are those of another with one word more.
#[derive(Debug, Serialize)]
pub struct Added {
    pub word: String,
    /// Whether it stands before them.
    pub before: bool,
    /// The other table's place in the paradigm, from 1.
    pub to: usize,
}

/// Leaves out the columns that have no form in any row.
fn drop_empty_columns(table: &mut Table) {
    let filled = |c: usize| {
        let mut cells = table.rows.iter().filter_map(|r| r.cells.get(c));
        cells.any(|x| !x.is_empty())
    };
    let keep: Vec<bool> = (0..table.header.len()).map(filled).collect();
    let prune = |list: &mut Vec<String>| {
        let mut kept = keep.iter();
        list.retain(|_| kept.next().copied().unwrap_or(true));
    };
    prune(&mut table.header);
    for row in &mut table.rows {
        prune(&mut row.cells);
    }
}

/// The word that turns every form of `base` into that of `table`, if one
/// word does.
fn added(base: &Table, table: &Table) -> Option<(String, bool)> {
    if base.header != table.header {
        return None;
    }
    // It may have fewer rows than the other.
    let mut pairs: Vec<(&String, &String)> = Vec::new();
    for row in &table.rows {
        let old = base.rows.iter().find(|r| r.label == row.label)?;
        pairs.extend(old.cells.iter().zip(&row.cells));
    }
    let mut found: Option<(String, bool)> = None;
    for (old, new) in pairs {
        if new.is_empty() {
            continue;
        }
        let after = new.strip_prefix(old.as_str());
        let after = after.and_then(|w| Some((w.strip_prefix(' ')?, false)));
        let before = new.strip_suffix(old.as_str());
        let before = before.and_then(|w| Some((w.strip_suffix(' ')?, true)));
        let (word, first) = after.or(before)?;
        if old.is_empty() || word.is_empty() || word.contains(' ') {
            return None;
        }
        let this = (word.to_owned(), first);
        if found.get_or_insert_with(|| this.clone()) != &this {
            return None;
        }
    }
    found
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
    // Rows: the category with most values. Columns: the one that takes the
    // least room, since a paradigm does not show every combination; of
    // several, that with most values.
    let mut by_size: Vec<usize> = (0..systems.len()).collect();
    by_size.sort_by_key(|&i| std::cmp::Reverse(systems[i].values.len()));
    let ri = *by_size.first()?;
    let length_with = |col: usize| -> usize {
        let mut tables: BTreeMap<Vec<&Gram>, (usize, BTreeSet<&Gram>)> = BTreeMap::new();
        for cell in &p.cells {
            let grams = cell.grams.iter().enumerate();
            let fixed = grams.filter(|(i, _)| *i != ri && *i != col);
            let table = tables.entry(fixed.map(|(_, g)| g).collect()).or_default();
            table.0 += 1;
            table.1.extend(cell.grams.get(ri));
        }
        let lines = |(cells, rows): &(usize, BTreeSet<&Gram>)| match cells {
            1 => 1,
            _ => rows.len() + AROUND_TABLE,
        };
        tables.values().map(lines).sum()
    };
    let col = (by_size.iter().skip(1).copied()).min_by_key(|&i| length_with(i));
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
        let table = Table {
            header: col_values.clone(),
            rows,
        };
        let known = tables.iter().enumerate();
        let mut known = known.filter(|(_, t): &(usize, &ParadigmTable)| t.added.is_none());
        let added = known.find_map(|(i, t)| {
            let (word, before) = added(&t.table, &table)?;
            Some(Added {
                word,
                before,
                to: i + 1,
            })
        });
        tables.push(ParadigmTable {
            number: tables.len() + 1,
            added,
            fixed: fixed
                .iter()
                .filter_map(|&i| first.grams.get(i).map(|g| g.0.clone()))
                .collect(),
            table,
        });
    }
    for t in &mut tables {
        drop_empty_columns(&mut t.table);
    }
    Some(ParadigmView {
        host: host_name(p.host).to_owned(),
        gloss: gloss_of(record, lang, p.lexeme),
        tables,
        others,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(cells: [[&str; 2]; 2]) -> Table {
        let row = |label: &str, cells: [&str; 2]| Row {
            label: label.to_owned(),
            cells: cells.map(str::to_owned).to_vec(),
        };
        Table {
            header: vec!["SG".to_owned(), "PL".to_owned()],
            rows: vec![row("1", cells[0]), row("2", cells[1])],
        }
    }

    #[test]
    fn empty_columns_go() {
        let mut t = table([["kata", ""], ["katu", ""]]);
        drop_empty_columns(&mut t);
        assert_eq!(t.header, ["SG"]);
        assert!(t.rows.iter().all(|r| r.cells.len() == 1));
    }

    #[test]
    fn a_particle_is_found_and_an_affix_is_not() {
        let base = table([["kata", "katan"], ["katu", ""]]);
        let after = table([["kata me", "katan me"], ["katu me", ""]]);
        assert_eq!(added(&base, &after), Some(("me".to_owned(), false)));
        let before = table([["me kata", "me katan"], ["me katu", ""]]);
        assert_eq!(added(&base, &before), Some(("me".to_owned(), true)));
        let affix = table([["katame", "katanme"], ["katume", ""]]);
        assert_eq!(added(&base, &affix), None);
        let mixed = table([["kata me", "katan mo"], ["katu me", ""]]);
        assert_eq!(added(&base, &mixed), None);
    }
}
