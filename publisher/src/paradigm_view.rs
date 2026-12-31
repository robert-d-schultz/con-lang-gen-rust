//! Sample paradigms, laid out as tables.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::terms::{Category, Host};
use conlang_engine::grammar::{CategorySystem, Cell, PARADIGM_CONCEPTS, Paradigm};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::inflection_view::cell_text;
use crate::shared::{Row, Table, gloss_of, host_name, in_order};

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
    /// The forms of the table's one full row, if it is printed as two lists:
    /// `table` is then its one full column.
    pub across: Option<Table>,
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

/// The row and the column that have all the forms of a table between them, if
/// the grid would be mostly blank for that.
fn crossing(table: &Table) -> Option<(usize, usize)> {
    let (height, width) = (table.rows.len(), table.header.len());
    let blank = height.saturating_sub(1) * width.saturating_sub(1);
    if blank < 2 {
        return None;
    }
    let mut places = (0..height).flat_map(|r| (0..width).map(move |c| (r, c)));
    places.find(|&(row, col)| {
        table.rows.iter().enumerate().all(|(r, line)| {
            let mut cells = line.cells.iter().enumerate();
            cells.all(|(c, form)| r == row || c == col || form.is_empty())
        })
    })
}

/// Takes the forms of row `row` outside column `col` from a table, which
/// keeps that column, and gives them as a list of their own.
fn split(table: &mut Table, row: usize, col: usize) -> Table {
    let header = std::mem::take(&mut table.header);
    let mut across = Table {
        header: vec![table.rows[row].label.clone()],
        rows: Vec::new(),
    };
    for (r, line) in table.rows.iter_mut().enumerate() {
        for (c, form) in std::mem::take(&mut line.cells).into_iter().enumerate() {
            if c == col {
                line.cells.push(form);
            } else if r == row {
                across.rows.push(Row {
                    label: header[c].clone(),
                    cells: vec![form],
                });
            }
        }
    }
    table.header = vec![header[col].clone()];
    across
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

/// The values of a form that say something of it, of the categories that
/// `asked` picks. That a form is active, affirmative or indicative goes
/// without saying, and a form that is not finite, such as a command or a
/// verbal noun, has no tense or person either: the engine gives it the
/// unmarked value of each. A form with no other value has them all.
fn telling(systems: &[&CategorySystem], cell: &Cell, asked: impl Fn(usize) -> bool) -> Vec<String> {
    let pairs = systems.iter().zip(&cell.grams);
    let values: Vec<Value<'_>> = pairs
        .map(|(s, g)| (Some(s.category), g, s.values.first() == Some(g)))
        .collect();
    told(&values, asked)
}

/// A value of a form, with its category, if that is known, and whether it is
/// the unmarked one of it.
type Value<'a> = (Option<Category>, &'a Gram, bool);

fn told(values: &[Value<'_>], asked: impl Fn(usize) -> bool) -> Vec<String> {
    let mut marked = values.iter().filter(|(.., unmarked)| !unmarked);
    let nonfinite = marked.any(|(c, ..)| *c == Some(Category::Form));
    let silent = |c: Category| {
        use Category as C;
        let always = [
            C::Form,
            C::Voice,
            C::Negation,
            C::Interrogative,
            C::Mood,
            C::Evidentiality,
            C::Definiteness,
            C::Modality,
        ];
        nonfinite || always.contains(&c)
    };
    let of = |short: bool| -> Vec<String> {
        let all = values.iter().enumerate().filter(|(i, _)| asked(*i));
        let said =
            all.filter(|(_, (c, _, unmarked))| !(short && *unmarked && c.is_some_and(silent)));
        said.map(|(_, (_, g, _))| g.0.clone()).collect()
    };
    let short = of(true);
    if short.is_empty() { of(false) } else { short }
}

/// The values of a form in the history of a language that say something of
/// it. The form may be of any stage between `languages`, the first of which
/// that has a value tells what it is a value of.
#[must_use]
pub fn telling_of_a_stage(languages: &[&Language], grams: &[Gram]) -> Vec<String> {
    let values: Vec<Value<'_>> = grams
        .iter()
        .map(|g| {
            let all = languages
                .iter()
                .flat_map(|l| &l.grammar.morphology.categories);
            let system = all.into_iter().find(|s| s.values.contains(g));
            let unmarked = system.is_some_and(|s| s.values.first() == Some(g));
            (system.map(|s| s.category), g, unmarked)
        })
        .collect();
    told(&values, |_| true)
}

/// The view of a paradigm; `None` if its word class has no categories.
pub fn build(record: &FamilyRecord, lang: &Language, p: &Paradigm) -> Option<ParadigmView> {
    let systems = lang.grammar.morphology.host_categories(p.host);
    let values: Vec<Vec<&Gram>> = systems.iter().map(|s| in_order(&s.values)).collect();
    // Rows: the category with most values. Columns: the one that takes the
    // least room, since a paradigm does not show every combination; of
    // several, that with most values.
    // Forms that are not finite have no place among the tenses and persons
    // and are listed after the tables.
    let form = systems.iter().position(|s| s.category == Category::Form);
    let form = form.filter(|_| systems.len() > 1);
    let (finite, nonfinite): (Vec<&Cell>, Vec<&Cell>) = p
        .cells
        .iter()
        .partition(|cell| form.is_none_or(|i| cell.grams.get(i) == systems[i].values.first()));
    let mut by_size: Vec<usize> = (0..systems.len()).filter(|i| Some(*i) != form).collect();
    by_size.sort_by_key(|&i| std::cmp::Reverse(systems[i].values.len()));
    let ri = *by_size.first()?;
    let length_with = |col: usize| -> usize {
        let mut tables: BTreeMap<Vec<&Gram>, (usize, BTreeSet<&Gram>)> = BTreeMap::new();
        for cell in &finite {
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
        .filter(|i| *i != ri && Some(*i) != col && Some(*i) != form)
        .collect();
    let value_index = |sys: usize, cell: &Cell| -> usize {
        cell.grams
            .get(sys)
            .and_then(|g| values[sys].iter().position(|v| *v == g))
            .unwrap_or(usize::MAX)
    };
    // One table per combination of the remaining categories, unmarked
    // values first.
    let mut groups: BTreeMap<Vec<usize>, Vec<&Cell>> = BTreeMap::new();
    for cell in finite {
        let key = fixed.iter().map(|&i| value_index(i, cell)).collect();
        groups.entry(key).or_default().push(cell);
    }
    let col_values: Vec<String> = match col {
        Some(ci) => values[ci].iter().map(|g| g.0.clone()).collect(),
        None => vec![String::new()],
    };
    let mut tables: Vec<ParadigmTable> = Vec::new();
    let mut others = Vec::new();
    for cells in groups.values() {
        // A combination shown in a single cell is listed, not tabulated.
        if let [cell] = cells.as_slice() {
            others.push(OtherForm {
                grams: telling(&systems, cell, |_| true),
                form: cell_text(cell),
            });
            continue;
        }
        let rows: Vec<Row> = values[ri]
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
        let mut known = (tables.iter().enumerate()).filter(|(_, t)| t.added.is_none());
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
            fixed: telling(&systems, first, |i| fixed.contains(&i)),
            table,
            across: None,
        });
    }
    let tabulated = groups.values().filter(|cells| cells.len() > 1);
    for (t, cells) in tables.iter_mut().zip(tabulated) {
        drop_empty_columns(&mut t.table);
        if t.added.is_some() {
            continue;
        }
        let Some((row, column)) = crossing(&t.table) else {
            continue;
        };
        let across = split(&mut t.table, row, column);
        // One form is no list.
        let [lone] = across.rows.as_slice() else {
            t.across = Some(across);
            continue;
        };
        let has = |cell: &Cell, i: Option<usize>, label: &str| {
            i.and_then(|i| cell.grams.get(i))
                .is_some_and(|g| g.0 == label)
        };
        let source = cells
            .iter()
            .find(|c| has(c, Some(ri), &across.header[0]) && has(c, col, &lone.label));
        others.extend(source.map(|cell| OtherForm {
            grams: telling(&systems, cell, |_| true),
            form: cell_text(cell),
        }));
    }
    others.extend(nonfinite.into_iter().map(|cell| OtherForm {
        grams: telling(&systems, cell, |_| true),
        form: cell_text(cell),
    }));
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
    fn a_command_has_no_tense_or_person() {
        let gram = |s: &str| Gram(s.to_owned());
        let system = |category, values: &[&str]| CategorySystem {
            category,
            host: Host::Verb,
            values: values.iter().map(|v| gram(v)).collect(),
            expression: conlang_engine::grammar::Expression::Affix,
            rank: 1,
        };
        let systems = [
            system(Category::Tense, &["PRS", "PST"]),
            system(Category::Agreement, &["3SG", "1SG"]),
            system(Category::Form, &["FIN", "IMP"]),
            system(Category::Negation, &["AFF", "NEG"]),
        ];
        let systems: Vec<&CategorySystem> = systems.iter().collect();
        let told = |grams: [&str; 4]| {
            let cell = Cell {
                grams: grams.map(gram).to_vec(),
                words: Vec::new(),
                morphemes: Vec::new(),
            };
            telling(&systems, &cell, |_| true).join(".")
        };
        assert_eq!(told(["PRS", "3SG", "IMP", "AFF"]), "IMP");
        assert_eq!(told(["PRS", "3SG", "IMP", "NEG"]), "IMP.NEG");
        assert_eq!(told(["PRS", "3SG", "FIN", "AFF"]), "PRS.3SG");
        assert_eq!(told(["PST", "1SG", "FIN", "NEG"]), "PST.1SG.NEG");
    }

    #[test]
    fn empty_columns_go() {
        let mut t = table([["kata", ""], ["katu", ""]]);
        drop_empty_columns(&mut t);
        assert_eq!(t.header, ["SG"]);
        assert!(t.rows.iter().all(|r| r.cells.len() == 1));
    }

    #[test]
    fn a_grid_with_one_row_and_one_column_is_two_lists() {
        let row = |label: &str, cells: [&str; 3]| Row {
            label: label.to_owned(),
            cells: cells.map(str::to_owned).to_vec(),
        };
        let mut t = Table {
            header: ["PRS", "PST", "FUT"].map(str::to_owned).to_vec(),
            rows: vec![
                row("1SG", ["katan", "", ""]),
                row("3SG", ["kata", "katai", "katas"]),
            ],
        };
        assert_eq!(crossing(&t), Some((1, 0)));
        let across = split(&mut t, 1, 0);
        assert_eq!(
            (t.header, across.header),
            (vec!["PRS".to_owned()], vec!["3SG".to_owned()])
        );
        let forms = |t: &[Row]| -> Vec<String> {
            t.iter()
                .map(|r| format!("{} {}", r.label, r.cells.join("|")))
                .collect()
        };
        assert_eq!(forms(&t.rows), ["1SG katan", "3SG kata"]);
        assert_eq!(forms(&across.rows), ["PST katai", "FUT katas"]);
        // With one blank, or a form off the cross, it stays a grid.
        assert_eq!(crossing(&table([["kata", "katan"], ["katu", ""]])), None);
        let full = Table {
            header: ["PRS", "PST", "FUT"].map(str::to_owned).to_vec(),
            rows: vec![row("1SG", ["a", "b", "c"]), row("3SG", ["d", "e", "f"])],
        };
        assert_eq!(crossing(&full), None);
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
