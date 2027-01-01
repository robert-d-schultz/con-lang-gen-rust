//! The two indexes: of the forms the sections on history discuss, and of
//! subjects. An entry has the labels of the places it is found at, in the
//! order of the book. LaTeX turns them into page numbers (`\pages` in
//! `pamphlet.tex`), so no outside program has to sort anything.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::terms::Category;
use conlang_engine::history::{GrammarEvent, Successor};
use conlang_engine::lexicon::LexemeId;
use conlang_engine::names::letters;
use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::writing::script::ScriptKind;
use serde::Serialize;

use crate::apparatus_view::{ApparatusView, BranchNotes};
use crate::history_view::HistoryView;
use crate::shared::{Citation, display_name, gloss_of};

/// The section on one branch, as far as the indexes need it.
pub struct Section<'a> {
    /// The language's node id.
    pub key: &'a str,
    pub history: &'a HistoryView,
    pub notes: &'a BranchNotes,
}

/// A word with the places that discuss it.
#[derive(Debug, Serialize)]
pub struct FormEntry {
    pub word: Citation,
    pub gloss: String,
    pub labels: Vec<String>,
}

/// The words of one language.
#[derive(Debug, Serialize)]
pub struct FormGroup {
    pub language: String,
    pub reconstructed: bool,
    pub entries: Vec<FormEntry>,
}

#[derive(Debug, Serialize)]
pub struct SubjectEntry {
    pub term: String,
    pub labels: Vec<String>,
    /// The entry to look under for more.
    pub see: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct IndexView {
    pub forms: Vec<FormGroup>,
    pub subjects: Vec<SubjectEntry>,
}

/// The letters in the order a reader looks for them: each that Latin lacks
/// beside the one it is like. Letters that are not here come last, by code
/// point.
const ALPHABET: &str = "aɑæbɓcdđɖɗðeəɛfgɠɣhħiıɨjklłɬmnŋɲoɔøœpqrsʃtŧθuʉvwxyzʒþʔʕ";

/// Where a word or a term stands in an alphabetical list: by its letters
/// without capitals and accents, and only then by the word itself, so that
/// words that differ in those alone have an order too.
pub fn sort_key(text: &str) -> (Vec<(usize, char)>, String) {
    let place = |c: char| ALPHABET.chars().position(|a| a == c).unwrap_or(usize::MAX);
    let bare = letters(text).into_iter();
    let bare = bare.filter(|c| c.is_alphanumeric() && !is_modifier(*c));
    (bare.map(|c| (place(c), c)).collect(), text.to_owned())
}

/// Whether a letter only modifies the one before it, as the ʰ of an
/// aspirated stop does.
const fn is_modifier(c: char) -> bool {
    matches!(c, '\u{2b0}'..='\u{2ff}' | '\u{1d2c}'..='\u{1d6a}')
}

/// The words a branch's section discusses, with the places, in the order
/// they stand there.
fn discussed(node: &Section<'_>) -> Vec<(LexemeId, String)> {
    let mut out = Vec::new();
    for (law, notes) in node.history.laws.iter().zip(&node.notes.laws) {
        out.extend(law.examples.iter().map(|e| (e.lexeme, notes.label.clone())));
    }
    for a in &node.notes.arguments {
        out.extend(a.word.iter().map(|w| (w.lexeme, a.label.clone())));
    }
    for (i, d) in node.history.derivations.iter().enumerate() {
        out.push((d.lexeme, format!("der:{}-{}", node.key, i + 1)));
    }
    out
}

fn group(
    record: &FamilyRecord,
    node: &LanguageNode,
    places: &BTreeMap<LexemeId, Vec<String>>,
) -> Option<FormGroup> {
    let words = places.iter().filter_map(|(id, labels)| {
        let word = node.language.lexicon.get(*id)?;
        Some((Citation::of(&node.language, word), id, labels))
    });
    let mut words: Vec<_> = words.collect();
    words.sort_by_cached_key(|(word, id, _)| (sort_key(&word.spelling), **id));
    let entries: Vec<FormEntry> = words
        .into_iter()
        .map(|(word, id, labels)| FormEntry {
            word,
            gloss: gloss_of(record, &node.language, *id),
            labels: labels.clone(),
        })
        .collect();
    (!entries.is_empty()).then(|| FormGroup {
        language: display_name(node),
        reconstructed: !node.children.is_empty(),
        entries,
    })
}

/// Words of each attested language where its own branch discusses them, and
/// those of the proto-language wherever any does.
fn forms(record: &FamilyRecord, nodes: &[Section<'_>]) -> Vec<FormGroup> {
    let mut everywhere: BTreeMap<LexemeId, Vec<String>> = BTreeMap::new();
    let mut out = Vec::new();
    for view in nodes {
        let mut here: BTreeMap<LexemeId, Vec<String>> = BTreeMap::new();
        for (id, label) in discussed(view) {
            everywhere.entry(id).or_default().push(label.clone());
            here.entry(id).or_default().push(label);
        }
        let node = record.root.find(view.key);
        let attested = node.filter(|n| n.children.is_empty());
        out.extend(attested.and_then(|n| group(record, n, &here)));
    }
    out.extend(group(record, &record.root, &everywhere));
    out
}

/// Gathers labels under terms, each once and in the order given.
#[derive(Default)]
struct Subjects(BTreeMap<String, Vec<String>>);

impl Subjects {
    fn add(&mut self, term: &str, label: String) {
        let labels = self.0.entry(term.to_owned()).or_default();
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
}

/// What the grammatical history of a branch has in it.
const fn event_term(e: &GrammarEvent) -> Option<&'static str> {
    match e {
        GrammarEvent::ValuesMerged { .. } => Some("merger of grammatical values"),
        GrammarEvent::Levelled { .. } => Some("levelling, analogical"),
        GrammarEvent::Grammaticalized { .. } | GrammarEvent::ValueShifted { .. } => {
            Some("grammaticalization")
        }
        GrammarEvent::NegationDoubled { .. } | GrammarEvent::NegatorDropped => {
            Some("negation, renewal of")
        }
        GrammarEvent::RivalWon { .. } => Some("word order, change of"),
        GrammarEvent::StemChanged { .. } => Some("stem change"),
        GrammarEvent::ClassifierArose { .. }
        | GrammarEvent::ClassifierLost { .. }
        | GrammarEvent::ClassifierUseGained { .. }
        | GrammarEvent::ClassifierUseLost { .. } => Some("classifiers"),
        GrammarEvent::RangeChanged {
            category: Category::Definiteness,
            ..
        } => Some("articles, shift in the use of"),
        GrammarEvent::RangeChanged { .. }
        | GrammarEvent::AuxiliaryArose { .. }
        | GrammarEvent::AuxiliaryLost { .. } => Some("modality, change in the marking of"),
        GrammarEvent::InclusiveArose { .. } | GrammarEvent::InclusiveLost { .. } => {
            Some("inclusive and exclusive `we'")
        }
        GrammarEvent::PronounsShowGender { .. } => Some("gender of pronouns"),
        GrammarEvent::LinkerChanged { .. } => Some("linking words, renewal of"),
        GrammarEvent::CopulaChanged { .. } => Some("copula, change of"),
        GrammarEvent::ReflexiveChanged { .. } => Some("reflexive, change of"),
        GrammarEvent::DegreeWordChanged { .. } => Some("degree, change of the word for"),
        GrammarEvent::SuppletionArose { .. } => Some("suppletion"),
        GrammarEvent::ClassEmptied { .. } => Some("inflection classes, loss of"),
        _ => None,
    }
}

const fn script_term(kind: ScriptKind) -> &'static str {
    match kind {
        ScriptKind::Alphabet => "alphabets",
        ScriptKind::Abjad => "abjads",
        ScriptKind::Abugida => "abugidas",
        ScriptKind::Syllabary => "syllabaries",
    }
}

/// The part of a law's name before any parentheses.
fn law_term(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

fn subjects(
    book: &[&LanguageNode],
    nodes: &[Section<'_>],
    apparatus: &ApparatusView,
) -> Vec<SubjectEntry> {
    let mut s = Subjects::default();
    let mut see: BTreeMap<String, String> = BTreeMap::new();
    for d in &apparatus.disputes {
        s.add("subgrouping, disputed", d.label.clone());
        s.add(&d.a, d.label.clone());
        s.add(&d.b, d.label.clone());
    }
    s.add("map", "fig:map".to_owned());
    s.add("migrations", "sec:world".to_owned());
    for node in book {
        let key = &node.id;
        let language = &node.language;
        let name = display_name(node);
        let view = nodes.iter().find(|n| n.key == *key);
        s.add(&name, format!("ch:{key}"));
        if let Some(view) = view {
            s.add(&name, format!("sec:{key}-history"));
            for (law, notes) in view.history.laws.iter().zip(&view.notes.laws) {
                let term = law_term(&law.name);
                s.add(term, notes.label.clone());
                if let Some(e) = &notes.eponym {
                    let own = format!("{e}'s law");
                    s.add(&own, notes.label.clone());
                    see.insert(own, term.to_owned());
                }
                if !notes.worn.is_empty() {
                    s.add("affixes, worn by sound law", notes.label.clone());
                }
            }
            if !view.notes.arguments.is_empty() {
                s.add("chronology, relative", format!("sec:{key}-order"));
            }
        }
        if !language.phonology.prosody.tones.is_empty() {
            s.add("tone", format!("sec:{key}-phonology"));
        }
        let vowels = &language.phonology.inventory.vowels;
        if vowels.iter().any(|v| v.vowel().is_some_and(|v| v.nasal)) {
            s.add("nasal vowels", format!("sec:{key}-phonology"));
        }
        if vowels.iter().any(|v| v.vowel().is_some_and(|v| v.long)) {
            s.add("vowel length", format!("sec:{key}-phonology"));
        }
        let categories: BTreeSet<&str> = language
            .grammar
            .morphology
            .categories
            .iter()
            .map(|c| c.category.label())
            .collect();
        for c in categories {
            s.add(c, format!("tab:{key}-cats"));
        }
        let order = language.grammar.syntax.order().label();
        s.add(&format!("{order} order"), format!("sec:{key}-syntax"));
        s.add("derivation and compounds", format!("sec:{key}-formation"));
        s.add("numerals", format!("sec:{key}-numerals"));
        if let Some(h) = &node.history {
            for term in h
                .grammar_changes
                .iter()
                .filter_map(|c| event_term(&c.event))
            {
                s.add(term, format!("sec:{key}-grammar"));
            }
            let mut changes = h.lexical_changes.iter();
            if changes.any(|c| matches!(c.successor, Successor::Loan { .. })) {
                s.add("loanwords", format!("tab:{key}-loans"));
            }
        }
        // Only the leaves of the tree have a section on their writing.
        if let Some(w) = language
            .writing
            .as_ref()
            .filter(|_| node.children.is_empty())
        {
            s.add(script_term(w.script.kind), format!("sec:{key}-writing"));
            if w.inscription.is_some() {
                s.add("inscriptions", format!("sec:{key}-inscription"));
            }
        }
    }
    s.add("correspondences of sounds", "sec:comp-corr".to_owned());
    s.add("cognate sets", "sec:comp-cognates".to_owned());
    s.add("core vocabulary", "sec:comp-core".to_owned());
    s.add("reconstruction, limits of", "sec:comp-recon".to_owned());
    s.add("parallel text", "ch:text".to_owned());
    let mut out: Vec<SubjectEntry> =
        s.0.into_iter()
            .map(|(term, labels)| SubjectEntry {
                see: see.get(&term).cloned(),
                term,
                labels,
            })
            .collect();
    out.sort_by_cached_key(|e| sort_key(&e.term));
    out
}

/// Builds both indexes. `book` has every language in the order of the book,
/// and `nodes` the sections on their histories in the same order.
#[must_use]
pub fn build(
    record: &FamilyRecord,
    book: &[&LanguageNode],
    nodes: &[Section<'_>],
    apparatus: &ApparatusView,
) -> IndexView {
    IndexView {
        forms: forms(record, nodes),
        subjects: subjects(book, nodes, apparatus),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_are_sorted_by_letter_and_not_by_mark() {
        let mut words = vec![
            "zita", "Ésa", "ŋata", "nátu", "tʰuna", "ĕsa", "Proto-Ab", "nata", "tuma", "ána",
        ];
        words.sort_by_cached_key(|w| sort_key(w));
        assert_eq!(
            words,
            [
                "ána", "Ésa", "ĕsa", "nata", "nátu", "ŋata", "Proto-Ab", "tuma", "tʰuna", "zita"
            ]
        );
    }
}
