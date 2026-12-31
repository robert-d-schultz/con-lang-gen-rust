//! The view of counting: the kind of system, its rules and some numbers.

use conlang_engine::history::History;
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::numerals::{NumeralChange, SystemKind};
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

/// A number and how it is said.
#[derive(Debug, Serialize)]
pub struct NumberView {
    pub value: u32,
    pub form: String,
}

/// A change since the parent.
#[derive(Debug, Serialize)]
pub struct NumeralChangeView {
    pub kind: &'static str,
    /// What it changed from and to, or the number or word concerned.
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
pub struct NumeralsView {
    pub system: &'static str,
    pub limit: u32,
    /// The numbers that are single words and were never put together, as
    /// runs of neighbours.
    pub words: Vec<(u32, u32)>,
    /// Those whose parts grew together.
    pub fused_teens: bool,
    pub fused_tens: bool,
    /// A sum and a multiple, to show their order.
    pub sum: Option<NumberView>,
    pub multiple: Option<NumberView>,
    pub multiplier_first: bool,
    pub larger_first: bool,
    /// The linking word, with its meaning.
    pub linker: Option<(String, String)>,
    pub examples: Vec<NumberView>,
    /// The length of the longest of them, in letters.
    pub longest: usize,
    pub changes: Vec<NumeralChangeView>,
}

const fn name(kind: SystemKind) -> &'static str {
    match kind {
        SystemKind::Decimal => "decimal",
        SystemKind::VigesimalDecimal => "vigesimal up to a hundred and decimal above",
        SystemKind::Vigesimal => "vigesimal",
        SystemKind::QuinaryVigesimal => "quinary and vigesimal",
        SystemKind::Restricted => "restricted to low numbers",
    }
}

/// `form` is a word's form in the parent, and `linker` the word that now
/// stands between the parts of a sum.
fn change(
    c: &NumeralChange,
    form: &dyn Fn(LexemeId) -> String,
    linker: Option<LexemeId>,
) -> NumeralChangeView {
    let view = |kind, from: String, to: String| NumeralChangeView { kind, from, to };
    let none = String::new;
    match c {
        NumeralChange::System { from, to } => {
            view("system", name(*from).to_owned(), name(*to).to_owned())
        }
        NumeralChange::Fused { teens: true } => view("fused_teens", none(), none()),
        NumeralChange::Fused { teens: false } => view("fused_tens", none(), none()),
        NumeralChange::Power { value } => view("power", none(), value.to_string()),
        NumeralChange::SumTurned { larger_first } => {
            let first = if *larger_first { "larger" } else { "smaller" };
            view("turned", none(), first.to_owned())
        }
        // The word that was first used may since have given way to another.
        NumeralChange::LinkerGained { word } => {
            let same = linker == Some(*word);
            let form = if same { form(*word) } else { none() };
            view("linker_gained", none(), form)
        }
        NumeralChange::LinkerLost => view("linker_lost", none(), none()),
    }
}

/// Reads off how the language counts, and what changed since its parent.
pub fn build(
    record: &FamilyRecord,
    lang: &Language,
    parent: Option<(&Language, &History)>,
) -> NumeralsView {
    let n = &lang.numerals;
    let form = |id: LexemeId| {
        let lexeme = lang.lexicon.get(id);
        lexeme.map(|l| l.form.to_string()).unwrap_or_default()
    };
    let say = |value: u32| {
        let words = n.compose(value)?;
        let forms: Vec<String> = words.into_iter().map(form).collect();
        Some(NumberView {
            value,
            form: forms.join(" "),
        })
    };
    let mut words: Vec<(u32, u32)> = Vec::new();
    for v in n.words.keys().copied().filter(|v| !n.fused.contains(v)) {
        match words.last_mut() {
            Some((_, end)) if *end + 1 == v => *end = v,
            _ => words.push((v, v)),
        }
    }
    let first = |sum: bool| {
        // A number of the tens shows more than one below ten.
        let mut shown = n.examples.keys().copied().filter(|v| *v > 10);
        let mut all = n.examples.keys().copied();
        let fits = |v: &u32| n.is_sum(*v) == Some(sum);
        shown.find(fits).or_else(|| all.find(fits)).and_then(say)
    };
    let changes = parent.map(|(p, h)| {
        let form = |id| {
            let was = p.lexicon.get(id);
            was.map(|l| l.form.to_string()).unwrap_or_default()
        };
        let changes = h.numeral_changes.iter();
        changes.map(|c| change(c, &form, n.linker)).collect()
    });
    let examples: Vec<NumberView> = n.examples.keys().filter_map(|v| say(*v)).collect();
    NumeralsView {
        system: name(n.system),
        limit: n.limit,
        words,
        fused_teens: n.fused.contains(&11),
        fused_tens: n.fused.contains(&30),
        sum: first(true),
        multiple: first(false),
        multiplier_first: n.multiplier_first,
        larger_first: n.larger_first,
        linker: n
            .linker
            .map(|id| (form(id), crate::shared::gloss_of(record, lang, id))),
        longest: examples
            .iter()
            .map(|x| x.form.chars().count())
            .max()
            .unwrap_or(0),
        examples,
        changes: changes.unwrap_or_default(),
    }
}
