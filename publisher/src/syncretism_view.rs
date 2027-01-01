//! Values of a category that have come to share a form: which, where in the
//! sample paradigms, and whether the parent language still told them apart.

use std::collections::BTreeMap;

use conlang_engine::grammar::terms::{Category, Host};
use conlang_engine::grammar::{Cell, Grammar, Paradigm};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::inflection_view::cell_text;
use crate::shared::{gloss_of, host_name};

/// The categories that the section covers. The persons of the verb are
/// treated with the pronouns that they may stand for.
const COVERED: [Category; 4] = [
    Category::Case,
    Category::PronounCase,
    Category::Number,
    Category::Tense,
];

/// The most sets of values told for one category, the most widespread first.
const MOST: usize = 3;

/// Forms that differed in the parent language.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Earlier {
    /// Each value with its form.
    pub forms: Vec<(String, String)>,
}

/// Values that share a form.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Syncretism {
    pub host: &'static str,
    pub category: &'static str,
    pub grams: Vec<String>,
    /// `throughout` the sample paradigms, `with` certain values of another
    /// category and always there, or only in `places`.
    pub extent: &'static str,
    /// Those values.
    pub with: Vec<String>,
    /// A word that shows it, with the values of the form besides the shared.
    pub gloss: String,
    pub grams_beside: Vec<String>,
    pub form: String,
    /// The word's forms in the parent, if they were distinct there.
    pub earlier: Option<Earlier>,
    /// Whether they were alike in the parent already.
    pub inherited: bool,
}

/// The cells of a paradigm that differ in one category only, by its values.
struct Slot<'a> {
    paradigm: &'a Paradigm,
    /// The other categories with their values.
    rest: Vec<(Category, &'a Gram)>,
    cells: BTreeMap<usize, &'a Cell>,
}

impl Slot<'_> {
    /// Whether these values have one form; `None` if not all are shown.
    fn alike(&self, values: &[usize]) -> Option<bool> {
        let cells = values.iter().map(|v| self.cells.get(v));
        let cells: Vec<&&Cell> = cells.collect::<Option<_>>()?;
        Some(cells.windows(2).all(|w| w[0].words == w[1].words))
    }
}

fn slots<'a>(grammar: &'a Grammar, category: Category, values: &[Gram]) -> Vec<Slot<'a>> {
    let mut out: Vec<Slot<'a>> = Vec::new();
    for paradigm in &grammar.paradigms {
        let systems = grammar
            .morphology
            .categories_of(paradigm.host, paradigm.person);
        let Some(at) = systems.iter().position(|s| s.category == category) else {
            continue;
        };
        for cell in &paradigm.cells {
            let value = cell.grams.get(at);
            let Some(value) = value.and_then(|g| values.iter().position(|v| v == g)) else {
                continue;
            };
            let all = systems.iter().map(|s| s.category).zip(&cell.grams);
            let rest: Vec<_> = all.filter(|(c, _)| *c != category).collect();
            let same = |s: &&mut Slot| std::ptr::eq(s.paradigm, paradigm) && s.rest == rest;
            match out.iter_mut().find(same) {
                Some(slot) => {
                    slot.cells.insert(value, cell);
                }
                None => out.push(Slot {
                    paradigm,
                    rest,
                    cells: BTreeMap::from([(value, cell)]),
                }),
            }
        }
    }
    out
}

/// The largest sets of values that share a form in some slot, in the order
/// of the category's values.
fn sets(slots: &[Slot<'_>]) -> Vec<Vec<usize>> {
    let mut found: Vec<Vec<usize>> = Vec::new();
    for slot in slots {
        let mut by_form: Vec<(&Cell, Vec<usize>)> = Vec::new();
        for (&value, &cell) in &slot.cells {
            match by_form.iter_mut().find(|(c, _)| c.words == cell.words) {
                Some((_, set)) => set.push(value),
                None => by_form.push((cell, vec![value])),
            }
        }
        for (_, set) in by_form {
            if set.len() > 1 && !found.contains(&set) {
                found.push(set);
            }
        }
    }
    let within = |a: &[usize], b: &[usize]| a != b && a.iter().all(|x| b.contains(x));
    let mut out: Vec<Vec<usize>> = (found.iter())
        .filter(|s| !found.iter().any(|t| within(s, t)))
        .cloned()
        .collect();
    out.sort();
    out
}

/// Where a set is alike: `told` are the slots that show all its values, each
/// with whether they are alike there.
fn extent(told: &[(&Slot<'_>, bool)]) -> (&'static str, Vec<String>) {
    if told.iter().all(|(_, alike)| *alike) {
        return ("throughout", Vec::new());
    }
    // A category whose value decides it.
    let categories = told
        .iter()
        .flat_map(|(s, _)| s.rest.iter().map(|(c, _)| *c));
    let mut categories: Vec<Category> = categories.collect();
    categories.sort_unstable();
    categories.dedup();
    for category in categories {
        let mut by_value: Vec<(&Gram, Vec<bool>)> = Vec::new();
        for (slot, alike) in told {
            let own = slot.rest.iter().find(|(c, _)| *c == category);
            let Some((_, gram)) = own else { continue };
            match by_value.iter_mut().find(|(g, _)| g == gram) {
                Some((_, seen)) => seen.push(*alike),
                None => by_value.push((gram, vec![*alike])),
            }
        }
        let decided = |seen: &[bool]| seen.windows(2).all(|w| w[0] == w[1]);
        if by_value.iter().all(|(_, seen)| decided(seen)) {
            let with = by_value.iter().filter(|(_, seen)| seen[0]);
            return ("with", with.map(|(g, _)| g.0.clone()).collect());
        }
    }
    ("places", Vec::new())
}

fn of_category(
    record: &FamilyRecord,
    lang: &Language,
    parent: Option<&Language>,
    category: Category,
) -> Vec<Syncretism> {
    let Some(system) = lang.grammar.morphology.system(category) else {
        return Vec::new();
    };
    let values = &system.values;
    let slots = slots(&lang.grammar, category, values);
    let before = parent.map_or_else(Vec::new, |p| self::slots(&p.grammar, category, values));
    let mut out: Vec<(usize, Syncretism)> = Vec::new();
    for set in sets(&slots) {
        let told: Vec<(&Slot, bool)> = (slots.iter())
            .filter_map(|s| Some((s, s.alike(&set)?)))
            .collect();
        let alike: Vec<&Slot> = told.iter().filter(|(_, a)| *a).map(|(s, _)| *s).collect();
        // The same cells in the parent.
        let then = |s: &Slot| -> Option<&Slot> {
            let same = |b: &&Slot| b.paradigm.lexeme == s.paradigm.lexeme && b.rest == s.rest;
            before.iter().find(same)
        };
        let distinct = |s: &&&Slot| then(s).and_then(|b| b.alike(&set)) == Some(false);
        let new = alike.iter().find(distinct);
        let Some(shown) = new.or_else(|| alike.first()) else {
            continue;
        };
        let earlier = new.and_then(|s| then(s)).map(|b| Earlier {
            forms: (set.iter())
                .filter_map(|v| Some((values[*v].0.clone(), cell_text(b.cells.get(v)?))))
                .collect(),
        });
        let known = alike.iter().filter_map(|s| then(s)?.alike(&set)).count();
        let (extent, with) = extent(&told);
        let marked = shown.rest.iter().map(|(_, g)| g.0.clone());
        let form = set.first().and_then(|v| shown.cells.get(v));
        let told = Syncretism {
            host: host_name(system.host),
            category: if category == Category::PronounCase {
                Category::Case.label()
            } else {
                category.label()
            },
            grams: set.iter().map(|v| values[*v].0.clone()).collect(),
            extent,
            with,
            gloss: gloss_of(record, lang, shown.paradigm.lexeme),
            grams_beside: marked.collect(),
            form: form.map(|c| cell_text(c)).unwrap_or_default(),
            inherited: earlier.is_none() && known > 0,
            earlier,
        };
        out.push((alike.len(), told));
    }
    // The sort is stable.
    out.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    out.truncate(MOST);
    out.into_iter().map(|(_, s)| s).collect()
}

/// The syncretisms of a language's sample paradigms, by category.
#[must_use]
pub fn build(record: &FamilyRecord, lang: &Language, parent: Option<&Language>) -> Vec<Syncretism> {
    let all = COVERED.into_iter();
    all.filter(|c| {
        // Number on adjectives goes by another category.
        let host = lang.grammar.morphology.system(*c).map(|s| s.host);
        host.is_some_and(|h| h != Host::Adjective)
    })
    .flat_map(|c| of_category(record, lang, parent, c))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use conlang_engine::lexicon::LexemeId;

    fn paradigm(cells: &[(&str, &str, &str)]) -> Paradigm {
        let cell = |(number, case, word): &(&str, &str, &str)| Cell {
            grams: vec![Gram((*number).to_owned()), Gram((*case).to_owned())],
            words: vec![word.parse().expect("parses")],
            morphemes: Vec::new(),
        };
        Paradigm {
            lexeme: LexemeId(0),
            person: None,
            host: Host::Noun,
            cells: cells.iter().map(cell).collect(),
        }
    }

    fn slots_of(p: &Paradigm) -> Vec<Slot<'_>> {
        let mut out: Vec<Slot> = Vec::new();
        for cell in &p.cells {
            let value = usize::from(cell.grams[1].0 == "ACC");
            let rest = vec![(Category::Number, &cell.grams[0])];
            match out.iter_mut().find(|s| s.rest == rest) {
                Some(s) => {
                    s.cells.insert(value, cell);
                }
                None => out.push(Slot {
                    paradigm: p,
                    rest,
                    cells: BTreeMap::from([(value, cell)]),
                }),
            }
        }
        out
    }

    #[test]
    fn cases_alike_in_one_number_are_told_with_it() {
        let p = paradigm(&[
            ("SG", "NOM", "ka.ta"),
            ("SG", "ACC", "ka.tan"),
            ("PL", "NOM", "ka.ti"),
            ("PL", "ACC", "ka.ti"),
        ]);
        let slots = slots_of(&p);
        assert_eq!(sets(&slots), [vec![0, 1]]);
        let told: Vec<(&Slot, bool)> = (slots.iter())
            .map(|s| (s, s.alike(&[0, 1]).expect("both are shown")))
            .collect();
        assert_eq!(extent(&told), ("with", vec!["PL".to_owned()]));
        assert_eq!(extent(&told[1..]), ("throughout", Vec::new()));
    }

    #[test]
    fn distinct_forms_make_no_set() {
        let p = paradigm(&[("SG", "NOM", "ka.ta"), ("SG", "ACC", "ka.tan")]);
        assert!(sets(&slots_of(&p)).is_empty());
    }
}
