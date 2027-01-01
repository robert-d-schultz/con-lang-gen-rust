//! What words bring to their inflection, for the morphology section: gender,
//! inflection classes, irregular words, pronouns and demonstratives.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::terms::{Category, Host};
use conlang_engine::grammar::{
    Cell, Ending, Exponent, InflectionClass, Paradigm, Placement, Process, StemPlace,
};
use conlang_engine::lexicon::Lexeme;
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::lexicon::catalogue::PartOfSpeech;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::shared::{
    Row, Table, WordView, category_labels, exponent_form, gloss_of, host_name, person_order,
};

/// How many nouns are given as examples of a gender.
const EXAMPLES: usize = 4;
/// How many are named that have it against the rule.
const STRAYS: usize = 3;

/// The percentage of words that must bear out a rule for it to be given.
const MOSTLY: usize = 80;

/// One gender, with some of its nouns.
#[derive(Debug, Serialize)]
pub struct GenderView {
    pub gram: String,
    pub count: usize,
    /// The groups of meanings whose nouns have it.
    pub groups: Vec<&'static str>,
    /// The endings whose nouns have it where the meaning does not tell.
    pub endings: Vec<&'static str>,
    pub otherwise: bool,
    /// Nouns that have it by the rule.
    pub examples: Vec<WordView>,
    /// Some that have it against the rule, for their meaning would give
    /// another.
    pub strays: Vec<WordView>,
}

#[derive(Debug, Serialize)]
pub struct GendersView {
    pub genders: Vec<GenderView>,
    pub by_ending: bool,
    pub adjectives: bool,
    pub number: bool,
    pub verbs: bool,
    /// Whether endings tell the gender much less often than in the parent or
    /// the proto-language.
    pub blurred: bool,
    /// Those of the parent, if they are others.
    pub before: Vec<String>,
}

/// An affix with a hyphen on the side of the stem.
pub fn affix(e: &Exponent) -> String {
    let form = exponent_form(e);
    let shapes = form.split(" / ").map(|shape| match e.placement {
        _ if shape == "Ø" => shape.to_owned(),
        Placement::Prefix => format!("{shape}-"),
        Placement::Suffix => format!("-{shape}"),
        _ => shape.to_owned(),
    });
    shapes.collect::<Vec<_>>().join(" / ")
}

/// Whether an exponent of the pronouns' case, number or gender is the one that
/// nouns or adjectives have too.
pub fn as_on_nouns(lang: &Language, e: &Exponent) -> bool {
    let of = match e.categories[..] {
        [Category::PronounCase] => Category::Case,
        [Category::PronounGender] => Category::Gender,
        [Category::PronounNumber] => Category::Number,
        _ => return false,
    };
    let of_others = |x: &&Exponent| x.categories == [of] && x.class.is_none();
    let mut others = lang.grammar.morphology.exponents.iter().filter(of_others);
    others.any(|x| x.grams == e.grams && affix(x) == affix(e) && x.placement == e.placement)
}

/// The exponents for the table of them: those of a category together,
/// persons from the first to the third, and of the pronouns' cases those that
/// nouns do not have alike.
pub fn listed(lang: &Language) -> Vec<&Exponent> {
    let m = &lang.grammar.morphology;
    let place = |c: Category, g: &Gram| {
        let values = m.system(c).map_or(&[][..], |s| &s.values);
        let at = values.iter().position(|v| v == g);
        let person = person_order(g);
        (person, if person.0 == 0 { at } else { None })
    };
    let key = |e: &Exponent| -> Vec<_> {
        let pairs = e.categories.iter().zip(&e.grams);
        pairs.map(|(c, g)| place(*c, g)).collect()
    };
    let mut out: Vec<&Exponent> = m.exponents.iter().collect();
    // A value gained late comes after the exponents of other categories.
    let first = |e: &Exponent| {
        let mut all = m.exponents.iter();
        all.position(|x| (&x.categories, x.class) == (&e.categories, e.class))
    };
    out.sort_by_key(|e| first(e));
    for run in out.chunk_by_mut(|a, b| (&a.categories, a.class) == (&b.categories, b.class)) {
        run.sort_by_key(|e| key(e));
    }
    out.retain(|e| !as_on_nouns(lang, e));
    out
}

/// The affixes of a word class in the order in which they stand.
#[derive(Debug, Serialize)]
pub struct TemplateView {
    pub host: &'static str,
    /// The categories marked before the stem, the outermost first, and those
    /// after it, the innermost first.
    pub before: Vec<String>,
    pub after: Vec<String>,
}

/// The order of the affixes of each word class that has more than one kind.
fn templates(lang: &Language) -> Vec<TemplateView> {
    let m = &lang.grammar.morphology;
    let side = |host: Host, placement: Placement| -> Vec<String> {
        let mut slots: BTreeMap<u8, Vec<String>> = BTreeMap::new();
        let mut exponents: Vec<&Exponent> = m.exponents.iter().collect();
        exponents.sort_by_key(|e| e.rank);
        for e in exponents {
            let hosted = e.categories.first().and_then(|c| m.system(*c));
            let ours = hosted.is_some_and(|s| s.host == host);
            let overt = e.process.is_none() && !e.form.0.is_empty();
            if ours && overt && e.placement == placement {
                // A younger marker may stand further out than the others of
                // its category, but a word has only one of them.
                let label = category_labels(e);
                if !slots.values().flatten().any(|l| *l == label) {
                    slots.entry(e.rank).or_default().push(label);
                }
            }
        }
        slots.into_values().map(|s| s.join(" or ")).collect()
    };
    let hosts = [Host::Noun, Host::Verb].into_iter();
    let all = hosts.map(|host| TemplateView {
        host: host_name(host),
        before: side(host, Placement::Prefix).into_iter().rev().collect(),
        after: side(host, Placement::Suffix),
    });
    all.filter(|t| t.before.len() + t.after.len() > 1).collect()
}

/// The endings of the words of a class.
#[derive(Debug, Serialize)]
pub struct EndingsView {
    pub names: Vec<&'static str>,
    /// Whether every word with such an ending is in the class. Sound change
    /// blurs what the proto-language kept apart.
    pub exact: bool,
}

/// The inflection classes of a word class, side by side.
#[derive(Debug, Serialize)]
pub struct ClassesView {
    pub host: &'static str,
    /// The number of words in each class, the main one first.
    pub counts: Vec<usize>,
    /// The endings that tell a class, where they do.
    pub endings: Vec<EndingsView>,
    /// The affixes that are not the same in every class.
    pub table: Table,
    /// The words of a class that has few left.
    pub few: Vec<Vec<WordView>>,
    /// The numbers of the classes with many words that no ending tells.
    pub unmarked: Vec<usize>,
}

/// A form that does not follow from the citation form.
#[derive(Debug, Serialize)]
pub struct PartView {
    pub grams: String,
    pub form: String,
    /// Whether its stem is of another origin.
    pub suppletive: bool,
}

/// Two forms of a word that differ in one value.
#[derive(Debug, Serialize)]
pub struct ContrastView {
    pub gloss: String,
    pub from: String,
    pub plain: String,
    pub to: String,
    pub marked: String,
}

/// A word whose forms must be learnt.
#[derive(Debug, Serialize)]
pub struct IrregularView {
    pub gloss: String,
    pub form: String,
    pub parts: Vec<PartView>,
}

/// The forms of the pronouns.
#[derive(Debug, Serialize)]
pub struct Pronouns {
    pub table: Table,
    /// Whether the rows are the cases and the columns the pronouns, and not
    /// the reverse.
    pub by_case: bool,
}

#[derive(Debug, Serialize)]
pub struct InflectionView {
    pub genders: Option<GendersView>,
    pub classes: Vec<ClassesView>,
    pub irregular: Vec<IrregularView>,
    /// Values that a change of the stem marks, with an example of each.
    pub stem_changes: Vec<StemChangeView>,
    pub reduplication: Vec<ReduplicationView>,
    pub pronouns: Option<Pronouns>,
    /// Whether the table of exponents leaves out case affixes of pronouns
    /// that are those of the nouns.
    pub shared_case: bool,
    pub templates: Vec<TemplateView>,
    /// What else pronouns inflect for.
    pub pronoun_marks: Vec<&'static str>,
    /// Whether nouns have a case that pronouns lack, or the reverse.
    pub pronoun_case: &'static str,
}

#[derive(Debug, Serialize)]
pub struct StemChangeView {
    pub gram: String,
    pub place: &'static str,
    pub pairs: Vec<(String, String)>,
    pub example: Option<ContrastView>,
}

#[derive(Debug, Serialize)]
pub struct ReduplicationView {
    pub gram: String,
    pub whole: bool,
    pub example: Option<ContrastView>,
}

/// What the nouns of a group of meanings name, as the items of a list.
#[must_use]
pub fn group_names(group: &str) -> &'static [&'static str] {
    match group {
        "male" => &["males"],
        "female" => &["females"],
        "human" => &["people"],
        "spirit" => &["spirits", "the lights of the sky"],
        "animal" => &["animals"],
        "plant" => &["plants"],
        "long" => &["long things"],
        "round" => &["round things"],
        "flat" => &["flat things"],
        "implement" => &["tools", "weapons"],
        "dwelling" => &["buildings"],
        "vehicle" => &["boats", "carts"],
        "part" => &["parts of the body"],
        "mass" => &["food", "materials"],
        "idea" => &["abstract things"],
        _ => &["other things"],
    }
}

/// Endings in words, as the items of a list: "a low vowel", "a consonant".
/// The three kinds of vowel together are "a vowel".
fn ending_names(endings: &[Ending]) -> Vec<&'static str> {
    const VOWELS: [Ending; 3] = [Ending::LowVowel, Ending::FrontVowel, Ending::BackVowel];
    let any_vowel = VOWELS.iter().all(|v| endings.contains(v));
    let mut names: Vec<&str> = (endings.iter())
        .map(|e| match e {
            Ending::Consonant => "a consonant",
            _ if any_vowel => "a vowel",
            Ending::LowVowel => "a low vowel",
            Ending::FrontVowel => "a front vowel",
            Ending::BackVowel => "a central or back vowel",
        })
        .collect();
    let mut seen = BTreeSet::new();
    names.retain(|n| seen.insert(*n));
    names
}

const fn place_name(p: StemPlace) -> &'static str {
    match p {
        StemPlace::FirstVowel => "first vowel",
        StemPlace::LastVowel => "last vowel",
        StemPlace::FirstConsonant => "first consonant",
        StemPlace::LastConsonant => "last consonant",
    }
}

fn values(lang: &Language, c: Category) -> Option<&Vec<Gram>> {
    lang.grammar.morphology.system(c).map(|s| &s.values)
}

fn genders(
    record: &FamilyRecord,
    lang: &Language,
    parent: Option<&Language>,
) -> Option<GendersView> {
    let m = &lang.grammar.morphology;
    let rules = m.gender.as_ref()?;
    let all = |l: &Language| {
        let of = |c| values(l, c);
        of(Category::Gender)
            .or_else(|| of(Category::VerbGender))
            .cloned()
    };
    let grams = all(lang)?;
    let before = parent.and_then(all);
    // The percentage of nouns whose ending and gender go by the rules.
    let regular = |l: &Language| {
        let nouns = l.lexicon.lexemes.iter().filter_map(|w| {
            let gender = w.gender.as_ref()?;
            let ending = Ending::of(&w.form.segments());
            let rule = rules.endings.iter().find(|r| r.ending == ending)?;
            Some(rule.gender == *gender)
        });
        let nouns: Vec<bool> = nouns.collect();
        nouns.iter().filter(|r| **r).count() * 100 / nouns.len().max(1)
    };
    let blurred = [parent, Some(&record.root.language)]
        .into_iter()
        .flatten()
        .any(|l| regular(lang) + 10 <= regular(l));
    let genders = grams
        .iter()
        .map(|g| {
            let nouns: Vec<&Lexeme> = lang
                .lexicon
                .lexemes
                .iter()
                .filter(|l| l.gender.as_ref() == Some(g))
                .collect();
            // The gender that the meaning of a noun gives it.
            let meant = |l: &Lexeme| {
                let concept = record.concepts.get(l.concepts.first()?)?;
                let mut meanings = rules.meanings.iter();
                Some(&meanings.find(|r| concept.groups.contains(&r.group))?.gender)
            };
            let given = rules.meanings.iter().any(|r| r.gender == *g);
            let (strays, regular): (Vec<&Lexeme>, Vec<&Lexeme>) =
                nouns.iter().partition(|l| meant(l).is_some_and(|m| m != g));
            // Where the meaning gives the gender to some nouns, these show it.
            let (typical, rest): (Vec<&Lexeme>, Vec<&Lexeme>) = regular
                .into_iter()
                .partition(|l| !given || meant(l).is_some());
            let typical = if typical.is_empty() { rest } else { typical };
            // Common words from all over the list.
            let step = (typical.len() / EXAMPLES).max(1);
            let examples = typical.iter().step_by(step).take(EXAMPLES);
            let strays = strays.iter().take(STRAYS);
            let groups = rules.meanings.iter().filter(|r| r.gender == *g);
            // Endings that no longer tell the gender are not given for it.
            let endings = rules.endings.iter().filter(|r| !blurred && r.gender == *g);
            GenderView {
                gram: g.0.clone(),
                count: nouns.len(),
                groups: groups
                    .flat_map(|r| group_names(&r.group))
                    .copied()
                    .collect(),
                endings: ending_names(&endings.map(|r| r.ending).collect::<Vec<_>>()),
                otherwise: rules.otherwise == *g,
                examples: examples.map(|l| WordView::of(record, lang, l)).collect(),
                strays: strays.map(|l| WordView::of(record, lang, l)).collect(),
            }
        })
        .collect();
    Some(GendersView {
        genders,
        blurred,
        by_ending: !rules.endings.is_empty(),
        adjectives: values(lang, Category::Gender).is_some(),
        number: values(lang, Category::NumberConcord).is_some(),
        verbs: values(lang, Category::VerbGender).is_some(),
        before: before
            .filter(|b| *b != grams)
            .unwrap_or_default()
            .into_iter()
            .map(|g| g.0)
            .collect(),
    })
}

/// Whether a word is inflected as those of a host are.
fn of_host(l: &Lexeme, host: Host) -> bool {
    matches!(
        (l.pos, host),
        (PartOfSpeech::Noun, Host::Noun) | (PartOfSpeech::Verb, Host::Verb)
    )
}

/// How many of the words have an ending of the class, and how many of those
/// are in it.
fn borne_out(class: &InflectionClass, words: &[&Lexeme]) -> (usize, usize) {
    let with_ending = |l: &&&Lexeme| class.endings.contains(&Ending::of(&l.form.segments()));
    let with_ending: Vec<_> = words.iter().filter(with_ending).collect();
    let ours = with_ending.iter().filter(|l| l.class == Some(class.id));
    (with_ending.len(), ours.count())
}

fn classes(record: &FamilyRecord, lang: &Language, host: Host) -> Option<ClassesView> {
    let m = &lang.grammar.morphology;
    let own: Vec<&InflectionClass> = m.classes.iter().filter(|c| c.host == host).collect();
    if own.is_empty() {
        return None;
    }
    let members = |id: Option<u8>| -> Vec<&Lexeme> {
        let words = lang.lexicon.lexemes.iter();
        words
            .filter(|l| of_host(l, host) && l.class == id)
            .collect()
    };
    let ids: Vec<Option<u8>> = std::iter::once(None)
        .chain(own.iter().map(|c| Some(c.id)))
        .collect();
    let ours = |e: &&Exponent| ids.contains(&e.class) && e.class.is_some();
    let mut seen = BTreeSet::new();
    let rows = m.exponents.iter().filter(ours).filter_map(|e| {
        if !seen.insert((e.categories.clone(), e.grams.clone())) {
            return None;
        }
        let of = |id: Option<u8>| {
            let same = |x: &&Exponent| {
                x.class == id && (&x.categories, &x.grams) == (&e.categories, &e.grams)
            };
            m.exponents.iter().find(same).map(affix)
        };
        let main = of(None).unwrap_or_default();
        Some(Row {
            label: e.gloss(),
            cells: ids
                .iter()
                .map(|id| of(*id).unwrap_or_else(|| main.clone()))
                .collect(),
        })
    });
    let rows = rows.collect();
    let few = |id: &Option<u8>| -> Vec<WordView> {
        let words = members(*id);
        if words.len() > 6 {
            return Vec::new();
        }
        words
            .into_iter()
            .map(|l| WordView::of(record, lang, l))
            .collect()
    };
    let hosted: Vec<&Lexeme> = {
        let words = lang.lexicon.lexemes.iter();
        words.filter(|l| of_host(l, host)).collect()
    };
    let told_by = |c: &&InflectionClass| {
        let (all, ours) = borne_out(c, &hosted);
        // The rule must hold for the words that have the ending, and there
        // must be words of the class that it finds.
        let members = members(Some(c.id)).len();
        let useful = ours > 0 && ours * 100 >= all * MOSTLY && ours * 2 >= members;
        EndingsView {
            names: if useful {
                ending_names(&c.endings)
            } else {
                Vec::new()
            },
            exact: ours == all,
        }
    };
    let endings: Vec<EndingsView> = own.iter().map(told_by).collect();
    let few: Vec<Vec<WordView>> = ids.iter().skip(1).map(few).collect();
    let told = endings.iter().zip(&few);
    let told = told.map(|(e, f)| !e.names.is_empty() || !f.is_empty());
    let unmarked = told
        .enumerate()
        .filter(|(_, told)| !told)
        .map(|(i, _)| i + 2);
    Some(ClassesView {
        unmarked: unmarked.collect(),
        host: host_name(host),
        counts: ids.iter().map(|id| members(*id).len()).collect(),
        endings,
        table: Table {
            header: (1..=ids.len()).map(|i| format!("class {i}")).collect(),
            rows,
        },
        few,
    })
}

/// The words of a cell, as one string.
pub fn cell_text(cell: &Cell) -> String {
    let words: Vec<String> = cell.words.iter().map(ToString::to_string).collect();
    words.join(" ")
}

/// The words with a stem of another origin, each with the forms it is in.
fn irregular(record: &FamilyRecord, lang: &Language) -> Vec<IrregularView> {
    let g = &lang.grammar;
    let mut words: BTreeMap<u32, IrregularView> = BTreeMap::new();
    for s in &g.morphology.suppletive {
        let Some(l) = lang.lexicon.get(s.lexeme) else {
            continue;
        };
        let shown = g.paradigms.iter().find(|p| p.lexeme == s.lexeme);
        let person = shown.and_then(|p| p.person);
        let systems = g.morphology.categories_of(s.host, person);
        let at = systems.iter().position(|x| x.category == s.category);
        let cell = shown.zip(at).and_then(|(p, at)| {
            let mut cells = p.cells.iter();
            cells.find(|c| c.grams.get(at) == Some(&s.gram))
        });
        let part = PartView {
            grams: s.gram.0.clone(),
            form: cell.map_or_else(|| s.stem.to_string(), cell_text),
            suppletive: true,
        };
        let entry = words.entry(s.lexeme.0).or_insert_with(|| IrregularView {
            gloss: gloss_of(record, lang, l.id),
            form: l.form.to_string(),
            parts: Vec::new(),
        });
        entry.parts.push(part);
    }
    words.into_values().collect()
}

/// Two forms of a word that differ in one value only, and unlike each other,
/// from the sample paradigms.
fn contrast(
    record: &FamilyRecord,
    lang: &Language,
    category: Category,
    gram: &Gram,
) -> Option<ContrastView> {
    let m = &lang.grammar.morphology;
    let host = m.system(category)?.host;
    let systems = m.host_categories(host);
    let at = systems.iter().position(|s| s.category == category)?;
    let base = systems[at].values.iter().find(|g| *g != gram)?;
    let of = |p: &Paradigm| {
        if m.suppletive.iter().any(|s| s.lexeme == p.lexeme) {
            return None;
        }
        let plain = p.cells.iter().filter(|c| c.grams.get(at) == Some(base));
        plain.into_iter().find_map(|cell| {
            let mut grams = cell.grams.clone();
            grams[at] = gram.clone();
            let marked = p.cells.iter().find(|c| c.grams == grams)?;
            (cell.words != marked.words).then(|| ContrastView {
                gloss: gloss_of(record, lang, p.lexeme),
                from: base.0.clone(),
                plain: cell_text(cell),
                to: gram.0.clone(),
                marked: cell_text(marked),
            })
        })
    };
    let of_host = lang.grammar.paradigms.iter().filter(|p| p.host == host);
    of_host.into_iter().find_map(of)
}

/// The forms of the pronouns in one table, those with a gender or a number of
/// their own on a row for each.
fn pronouns(record: &FamilyRecord, lang: &Language) -> Option<Pronouns> {
    let m = &lang.grammar.morphology;
    let cases = values(lang, Category::PronounCase);
    let mut rows = Vec::new();
    for p in lang.grammar.paradigms.iter() {
        if p.host != Host::Pronoun {
            continue;
        }
        let systems = m.categories_of(p.host, p.person);
        let at = systems
            .iter()
            .position(|s| s.category == Category::PronounCase);
        let gloss = gloss_of(record, lang, p.lexeme);
        for cell in &p.cells {
            let rest = cell.grams.iter().enumerate();
            let rest = rest
                .filter(|(i, _)| Some(*i) != at)
                .map(|(_, g)| g.0.as_str());
            let rest: Vec<&str> = rest.collect();
            let label = if rest.is_empty() {
                format!("`{gloss}'")
            } else {
                format!("`{gloss}', {}", rest.join("."))
            };
            let case = at.and_then(|i| cell.grams.get(i));
            let column = cases.and_then(|c| c.iter().position(|g| Some(g) == case));
            let width = cases.map_or(1, |c| c.len());
            let row = match rows.iter().position(|r: &Row| r.label == label) {
                Some(i) => &mut rows[i],
                None => {
                    rows.push(Row {
                        label,
                        cells: vec![String::new(); width],
                    });
                    rows.last_mut()?
                }
            };
            row.cells[column.unwrap_or(0)] = cell_text(cell);
        }
    }
    if rows.is_empty() {
        return None;
    }
    let table = Table {
        rows,
        header: cases.map_or_else(
            || vec!["form".to_owned()],
            |c| c.iter().map(|g| g.0.clone()).collect(),
        ),
    };
    // Many cases side by side would be set too small to read.
    let by_case = table.header.len() > table.rows.len();
    Some(Pronouns {
        table: if by_case { turned(&table) } else { table },
        by_case,
    })
}

/// A table with its rows as columns.
fn turned(t: &Table) -> Table {
    let row = |(i, label): (usize, &String)| Row {
        label: label.clone(),
        cells: (t.rows.iter())
            .map(|r| r.cells.get(i).cloned().unwrap_or_default())
            .collect(),
    };
    Table {
        header: t.rows.iter().map(|r| r.label.clone()).collect(),
        rows: t.header.iter().enumerate().map(row).collect(),
    }
}

/// How an exponent that is not an affix is described in the table.
#[must_use]
pub fn process_text(e: &Exponent) -> Option<&'static str> {
    Some(match e.process.as_ref()? {
        Process::Reduplication { whole: true } => "(the stem twice)",
        Process::Reduplication { whole: false } => "(the first syllable twice)",
        Process::StemChange { .. } => "(a change of the stem)",
    })
}

/// The label of an exponent in the table: its categories, and its class.
#[must_use]
pub fn label(lang: &Language, e: &Exponent) -> String {
    let Some(id) = e.class else {
        return category_labels(e);
    };
    let at = number_of(lang, id).unwrap_or(2);
    format!("{}, class {at}", category_labels(e))
}

/// The number of a word's inflection class, if not the first.
#[must_use]
pub fn class_number(lang: &Language, l: &Lexeme) -> Option<usize> {
    number_of(lang, l.class?)
}

/// The number of an inflection class among those of its kind of word. The
/// first class is that of the words without one.
fn number_of(lang: &Language, id: u8) -> Option<usize> {
    let classes = &lang.grammar.morphology.classes;
    let host = classes.iter().find(|c| c.id == id)?.host;
    let mut same = classes.iter().filter(|c| c.host == host);
    same.position(|c| c.id == id).map(|i| i + 2)
}

pub fn build(record: &FamilyRecord, lang: &Language, parent: Option<&Language>) -> InflectionView {
    let m = &lang.grammar.morphology;
    let changes = m.exponents.iter().filter_map(|e| match &e.process {
        Some(Process::StemChange { place, pairs }) => Some(StemChangeView {
            gram: e.gloss(),
            place: place_name(*place),
            pairs: pairs
                .iter()
                .map(|p| (p.from.to_string(), p.to.to_string()))
                .collect(),
            example: contrast(record, lang, e.categories[0], &e.grams[0]),
        }),
        _ => None,
    });
    let copies = m.exponents.iter().filter_map(|e| match &e.process {
        Some(Process::Reduplication { whole }) => Some(ReduplicationView {
            gram: e.gloss(),
            whole: *whole,
            example: contrast(record, lang, e.categories[0], &e.grams[0]),
        }),
        _ => None,
    });
    let (nouns, own) = (
        values(lang, Category::Case),
        values(lang, Category::PronounCase),
    );
    InflectionView {
        genders: genders(record, lang, parent),
        classes: [Host::Noun, Host::Verb]
            .into_iter()
            .filter_map(|h| classes(record, lang, h))
            .collect(),
        irregular: irregular(record, lang),
        stem_changes: changes.collect(),
        reduplication: copies.collect(),
        shared_case: m.exponents.iter().any(|e| as_on_nouns(lang, e)),
        templates: templates(lang),
        pronouns: pronouns(record, lang),
        pronoun_marks: [
            (
                Category::PronounGender,
                "gender in the third person singular",
            ),
            (Category::PronounNumber, "number in the plural"),
        ]
        .into_iter()
        .filter(|(c, _)| values(lang, *c).is_some())
        .map(|(_, name)| name)
        .collect(),
        pronoun_case: match (nouns, own) {
            (Some(a), Some(b)) if a == b => "same",
            (Some(a), Some(b)) if a.len() < b.len() => "more",
            (Some(_), Some(_)) => "other",
            (None, Some(_)) => "only",
            (Some(_), None) => "none",
            (None, None) => "",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_of_vowel_are_named_together_where_all_are_meant() {
        use Ending::{BackVowel, Consonant, FrontVowel, LowVowel};
        assert_eq!(
            ending_names(&[LowVowel, FrontVowel, BackVowel]),
            ["a vowel"]
        );
        assert_eq!(
            ending_names(&[Consonant, BackVowel, LowVowel, FrontVowel]),
            ["a consonant", "a vowel"]
        );
        assert_eq!(
            ending_names(&[LowVowel, BackVowel]),
            ["a low vowel", "a central or back vowel"]
        );
    }
}
