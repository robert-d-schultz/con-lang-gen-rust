//! The view model: the record's facts arranged for the templates (chart
//! grids, paradigm tables, lexicon by field). Arrangement only; every
//! linguistic fact comes from the record.

use std::collections::BTreeMap;

use conlang_engine::grammar::catalogue::{Alignment, Category, Gram, Host, PolarQuestion};
use conlang_engine::grammar::{Cell, Exponent, Expression, Grammar, Lever, Paradigm, Placement};
use conlang_engine::lexicon::Origin;
use conlang_engine::phonology::catalogue::{CodaClass, Complexity, StressRule, ToneSystem};
use conlang_engine::phonology::segment::{Backness, Height, Manner, Place, Segment};
use conlang_engine::phonology::word::Word;
use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use serde::Serialize;

use crate::comparative::{self, ComparativeView};
use crate::grammar_view::{self, VariationView};
use crate::history_view::{self, HistoryView, VocabularyView};
use crate::sentence_view::{self, MarkingView, SentenceView, TreeView};
use crate::tree_view::{self, TreeFigure};
use crate::vowel_chart::VowelCharts;
use crate::world_view::{self, WorldView};
use crate::writing_view::{self, ScriptsView, WritingView};

/// One row of a chart: a label and its cells.
#[derive(Debug, Serialize)]
pub struct Row {
    pub label: String,
    pub cells: Vec<String>,
}

/// A table with a header row. Captions are written by the templates.
#[derive(Debug, Serialize)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Row>,
}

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

#[derive(Debug, Serialize)]
pub struct LexEntry {
    pub gloss: String,
    pub spelling: String,
    /// The word in the language's script.
    pub native: Option<String>,
    pub phonemic: String,
    pub surface: Option<String>,
    /// The parent language's form of the word, for a daughter.
    pub etymon: Option<String>,
    /// The parent's meaning of the word, where it differs.
    pub etymon_gloss: Option<String>,
    /// Whether the word entered the language on the branch from its parent.
    pub new_word: bool,
    /// The lender's name, if the word was borrowed on that branch.
    pub borrowed_from: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Field {
    pub name: String,
    pub entries: Vec<LexEntry>,
}

#[derive(Debug, Serialize)]
pub struct RuleView {
    pub name: String,
    pub rule: String,
}

#[derive(Debug, Serialize)]
pub struct Example {
    pub gloss: String,
    pub phonemic: String,
    pub surface: String,
}

#[derive(Debug, Serialize)]
pub struct CategoryView {
    pub name: String,
    pub host: String,
    pub values: Vec<String>,
    pub expression: String,
}

#[derive(Debug, Serialize)]
pub struct LanguageView {
    pub name: String,
    /// Whether this is the proto-language at the root of the tree.
    pub root: bool,
    /// Whether the language is reconstructed (the proto-language or an
    /// ancestor of a branch), so described in the hedged terms of
    /// reconstruction.
    pub reconstructed: bool,
    /// Whether the language is spoken today, so could be recorded and
    /// measured.
    pub recorded: bool,
    pub consonants: Table,
    pub vowels: Table,
    /// The vowel charts: means, regions and allophones.
    pub vowel_charts: VowelCharts,
    pub consonant_count: usize,
    pub vowel_count: usize,
    pub long_vowels: bool,
    pub nasal_vowels: Vec<String>,
    pub template: String,
    pub complexity: String,
    pub onset_clusters: Vec<String>,
    pub codas: Vec<String>,
    pub coda_class: String,
    pub hiatus: bool,
    pub onset_required: bool,
    pub epenthetic_vowel: String,
    pub tone: String,
    pub tones: Vec<String>,
    pub stress: String,
    pub allophony: Vec<RuleView>,
    pub allophony_examples: Vec<Example>,
    pub morph_type: String,
    pub suffixing: bool,
    pub categories: Vec<CategoryView>,
    pub exponents: Table,
    pub paradigms: Vec<ParadigmView>,
    pub syntax: BTreeMap<String, String>,
    /// Exceptions to the order of words, and settings that compete with it.
    pub variation: Vec<VariationView>,
    /// The sets of persons that share an agreement form somewhere in the
    /// sample paradigms.
    pub merged_persons: Vec<Vec<String>>,
    /// Glossed example sentences, by what they illustrate.
    pub examples: BTreeMap<String, SentenceView>,
    /// What the examples show of how the language marks things.
    pub marking: MarkingView,
    /// A syntax tree, for the few languages of a pamphlet that show one.
    pub tree: Option<TreeView>,
    pub writing: Option<WritingView>,
    /// The node id, if the language is attested in writing, so that its
    /// words are shown in its script.
    pub font: Option<String>,
    pub fields: Vec<Field>,
    pub lexeme_count: usize,
    /// How many of its words entered it after its parent.
    pub new_words: usize,
    pub colour_stage: String,
}

/// A language below the proto-language: its sketch, the history that made
/// it, and its place in the tree.
#[derive(Debug, Serialize)]
pub struct NodeView {
    /// The node id, used in labels.
    pub key: String,
    /// The name as printed: "Proto-" and the language's own name for an
    /// ancestor.
    pub name: String,
    /// `ancestor`, `living` or `extinct`.
    pub status: String,
    pub date_bp: u32,
    pub parent: String,
    pub parent_key: String,
    /// The daughters' printed names, for an ancestor.
    pub daughters: Vec<String>,
    pub language: LanguageView,
    pub history: HistoryView,
    pub vocabulary: VocabularyView,
}

/// A split, for the introduction's account of the family.
#[derive(Debug, Serialize)]
pub struct SplitView {
    pub name: String,
    pub key: String,
    pub date_bp: u32,
    pub daughters: Vec<String>,
}

/// A row of the introduction's table of languages.
#[derive(Debug, Serialize)]
pub struct LanguageRow {
    pub name: String,
    pub key: String,
    pub status: String,
    pub date_bp: u32,
    pub parent: String,
    /// Depth below the proto-language, for indenting.
    pub depth: usize,
}

#[derive(Debug, Serialize)]
pub struct IntroView {
    pub proto_date: u32,
    pub living: Vec<String>,
    pub extinct: Vec<String>,
    pub ancestors: usize,
    pub splits: Vec<SplitView>,
    pub languages: Vec<LanguageRow>,
    pub figure: TreeFigure,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub family: String,
    pub seed: u64,
    pub engine_version: String,
    pub data_fingerprint: String,
    pub abbreviations: Vec<(String, String)>,
    pub intro: IntroView,
    pub world: WorldView,
    pub proto: LanguageView,
    /// Every language below the proto-language, parent before children.
    pub nodes: Vec<NodeView>,
    pub comparative: ComparativeView,
    pub text: TextView,
    pub scripts: ScriptsView,
}

/// The parallel text as one language tells it.
#[derive(Debug, Serialize)]
pub struct Telling {
    pub name: String,
    pub key: String,
    pub sentences: Vec<SentenceView>,
}

/// The parallel text, in the proto-language and each attested language.
#[derive(Debug, Serialize)]
pub struct TextView {
    pub title: String,
    pub translation: Vec<String>,
    pub tellings: Vec<Telling>,
}

/// How many words with allophonic changes the allophony table shows.
const MAX_ALLOPHONY_EXAMPLES: usize = 8;

fn place_order(p: Place) -> usize {
    Place::ALL.iter().position(|x| *x == p).unwrap_or(0)
}

fn consonant_chart(lang: &Language) -> Table {
    let cons: Vec<_> = lang
        .phonology
        .inventory
        .consonants
        .iter()
        .filter_map(|s| s.consonant().map(|c| (*s, c)))
        .collect();
    let mut places: Vec<Place> = cons.iter().map(|(_, c)| c.place).collect();
    places.sort_by_key(|p| place_order(*p));
    places.dedup();
    let mut rows = Vec::new();
    for manner in Manner::ALL {
        for lateral in [false, true] {
            let in_row: Vec<_> = cons
                .iter()
                .filter(|(_, c)| c.manner == manner && c.lateral == lateral)
                .collect();
            if in_row.is_empty() {
                continue;
            }
            let label = if lateral {
                format!("lateral {}", manner.label())
            } else {
                manner.label().to_owned()
            };
            let cells = places
                .iter()
                .map(|p| {
                    let mut segs: Vec<Segment> = in_row
                        .iter()
                        .filter(|(_, c)| c.place == *p)
                        .map(|(s, _)| *s)
                        .collect();
                    segs.sort_by_key(|s| {
                        s.consonant().map(|c| {
                            (
                                c.phonation.is_voiced(),
                                c.airstream,
                                c.phonation,
                                c.secondary,
                                c.long,
                            )
                        })
                    });
                    segs.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            rows.push(Row { label, cells });
        }
    }
    Table {
        header: places.iter().map(|p| p.label().to_owned()).collect(),
        rows,
    }
}

fn vowel_chart(lang: &Language) -> Table {
    let qualities: Vec<_> = lang
        .phonology
        .inventory
        .vowels
        .iter()
        .filter_map(|s| s.vowel())
        .filter(|v| !v.long && !v.nasal)
        .collect();
    let rows = Height::ALL
        .iter()
        .filter(|h| qualities.iter().any(|v| v.height == **h))
        .map(|h| Row {
            label: h.label().to_owned(),
            cells: Backness::ALL
                .iter()
                .map(|b| {
                    let mut vs: Vec<_> = qualities
                        .iter()
                        .filter(|v| v.height == *h && v.backness == *b)
                        .collect();
                    vs.sort_by_key(|v| v.rounded);
                    vs.iter()
                        .map(|v| Segment::Vowel(**v).to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect(),
        })
        .collect();
    Table {
        header: Backness::ALL.iter().map(|b| b.label().to_owned()).collect(),
        rows,
    }
}

fn template(lang: &Language) -> String {
    let pt = &lang.phonology.phonotactics;
    let mut s = String::new();
    for i in 0..pt.max_onset {
        s.push_str(if i == 0 && pt.onset_required {
            "C"
        } else {
            "(C)"
        });
    }
    s.push('V');
    for _ in 0..pt.max_coda {
        s.push_str("(C)");
    }
    s
}

fn stress_text(rule: Option<StressRule>) -> String {
    match rule {
        None => "There is no contrastive word stress.".to_owned(),
        Some(StressRule::Initial) => "Stress falls on the first syllable of the word.".to_owned(),
        Some(StressRule::Second) => "Stress falls on the second syllable of the word.".to_owned(),
        Some(StressRule::Penultimate) => "Stress falls on the penultimate syllable.".to_owned(),
        Some(StressRule::Final) => "Stress falls on the final syllable.".to_owned(),
        Some(StressRule::Antepenultimate) => "Stress falls on the antepenultimate syllable.".to_owned(),
        Some(StressRule::WeightSensitive) => "Stress is weight-sensitive, as in Latin: it falls on the penultimate syllable if that syllable is heavy (closed or with a long vowel), and otherwise on the antepenultimate.".to_owned(),
        Some(StressRule::Lexical) => "Stress is lexical: its position must be learnt for each word, and it is marked in the transcriptions.".to_owned(),
    }
}

fn concept_gloss(record: &FamilyRecord, lang: &Language, id: u32) -> String {
    lang.lexicon
        .lexemes
        .iter()
        .find(|l| l.id.0 == id)
        .map(|l| {
            l.concepts
                .iter()
                .filter_map(|c| record.concepts.get(c).map(|i| i.gloss.clone()))
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default()
}

fn cell_text(cell: &Cell) -> String {
    cell.words
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn paradigm_view(record: &FamilyRecord, lang: &Language, p: &Paradigm) -> Option<ParadigmView> {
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
        gloss: concept_gloss(record, lang, p.lexeme.0),
        tables,
        others,
    })
}

const fn host_name(host: Host) -> &'static str {
    match host {
        Host::Noun => "noun",
        Host::Verb => "verb",
    }
}

/// What kind of language a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Proto,
    Ancestor,
    Living,
    Extinct,
}

impl Status {
    #[must_use]
    pub fn of(node: &LanguageNode) -> Self {
        if node.history.is_none() {
            Self::Proto
        } else if !node.children.is_empty() {
            Self::Ancestor
        } else if node.date_bp > 0 {
            Self::Extinct
        } else {
            Self::Living
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Proto => "proto",
            Self::Ancestor => "ancestor",
            Self::Living => "living",
            Self::Extinct => "extinct",
        }
    }
}

/// A language's name as the pamphlet prints it: an ancestor of a branch,
/// like the proto-language, is "Proto-" and its own name.
#[must_use]
pub fn display_name(node: &LanguageNode) -> String {
    match Status::of(node) {
        Status::Proto | Status::Ancestor => format!("Proto-{}", node.language.name),
        Status::Living | Status::Extinct => node.language.name.clone(),
    }
}

/// The glosses of a lexeme's concepts, joined.
pub fn glosses(
    record: &FamilyRecord,
    concepts: &[conlang_engine::lexicon::catalogue::ConceptId],
) -> String {
    concepts
        .iter()
        .filter_map(|c| record.concepts.get(c).map(|i| i.gloss.clone()))
        .collect::<Vec<_>>()
        .join("; ")
}

/// The overt exponent of `gram` in a category expressed on its own.
fn exponent<'a>(grammar: &'a Grammar, category: Category, gram: &str) -> Option<&'a Exponent> {
    grammar
        .morphology
        .exponents
        .iter()
        .find(|e| e.categories == [category] && e.grams.iter().any(|g| g.0 == gram))
        .filter(|e| !e.form.0.is_empty())
}

/// The syntax section's facts on how grammatical relations and polar
/// questions are marked, with what the sample paradigms show of them.
fn marking_view(grammar: &Grammar, syntax: &mut BTreeMap<String, String>) {
    let syn = &grammar.syntax;
    let categories = &grammar.morphology.categories;
    let system = |c: Category| categories.iter().find(|s| s.category == c);
    let mut put = |key: &str, value: &str| syntax.insert(key.to_owned(), value.to_owned());
    let agreement = system(Category::Agreement);
    let case = system(Category::Case);
    // The first two cases, where they are those of the core arguments.
    let core = case.and_then(|c| c.values.get(..2)).filter(|c| {
        let object_or_agent = |g: &Gram| ["ACC", "ERG"].contains(&g.0.as_str());
        c.iter().any(object_or_agent)
    });
    if case.is_some() && core.is_none() {
        put("common_case", "yes");
    }
    put(
        "alignment",
        match (syn.alignment, core.is_some()) {
            (Alignment::Ergative, _) => "ergative",
            (Alignment::Accusative, true) => "accusative",
            (Alignment::Accusative, false) => "by_agreement",
            (Alignment::Neutral, _) => "neutral",
        },
    );
    if agreement.is_some() {
        put("agreement", "yes");
    }
    if let Some(core) = core
        && grammar.always_alike(Category::Case, core)
    {
        put("core_cases_alike", "yes");
    }

    let merged = grammar.syncretisms(Category::Agreement);
    let all_alike = agreement.is_some_and(|a| grammar.always_alike(Category::Agreement, &a.values));
    put(
        "pro_drop",
        match (syn.is(Lever::ProDrop), agreement.is_some() && !all_alike) {
            (true, true) if merged.is_empty() => "by_agreement",
            (true, true) => "by_worn_agreement",
            (true, false) => "by_context",
            (false, _) => "no",
        },
    );

    let asking = exponent(grammar, Category::Interrogative, "Q");
    let (polar, form) = match syn.polar_question {
        PolarQuestion::Particle => (
            if syn.is(Lever::QuestionParticleFinal) {
                "a clause-final particle"
            } else {
                "a clause-initial particle"
            },
            syn.question_particle.as_ref().map(ToString::to_string),
        ),
        PolarQuestion::VerbMorphology => match asking {
            Some(e) if e.placement == Placement::Prefix => {
                ("a prefix on the verb", Some(format!("{}-", e.form)))
            }
            Some(e) => ("a suffix on the verb", Some(format!("-{}", e.form))),
            // Sound change wore the affix away.
            None => ("intonation alone", None),
        },
        PolarQuestion::Intonation => ("intonation alone", None),
        PolarQuestion::WordOrder => ("a change of word order", None),
    };
    put("polar", polar);
    if let Some(form) = form {
        put("polar_form", &form);
    }
}

/// The sets of persons that share an agreement form, singulars first.
fn merged_persons(grammar: &Grammar) -> Vec<Vec<String>> {
    let order = |g: &String| (!g.contains("SG"), g.clone());
    let mut sets: Vec<Vec<String>> = grammar
        .syncretisms(Category::Agreement)
        .into_iter()
        .map(|set| {
            let mut persons: Vec<String> = set.into_iter().map(|g| g.0).collect();
            persons.sort_by_key(order);
            persons
        })
        .collect();
    sets.sort_by_key(|set| set.iter().map(order).collect::<Vec<_>>());
    sets
}

/// The syntax section's facts on negation: an affix, or a negator, which is
/// the grammar's particle or else the word for 'not'.
fn negation_view(lang: &Language, syntax: &mut BTreeMap<String, String>) {
    let grammar = &lang.grammar;
    let affixal = grammar
        .morphology
        .categories
        .iter()
        .any(|c| c.category == Category::Negation && c.expression == Expression::Affix);
    let before = grammar.syntax.is(Lever::NegationBeforeVerb);
    let place = match (affixal, before) {
        (true, true) => "prefix",
        (true, false) => "suffix",
        (false, true) => "before",
        (false, false) => "after",
    };
    syntax.insert("negation".to_owned(), place.to_owned());
    let word = lang.lexicon.for_concept("not").map(|l| l.form.to_string());
    let particle = exponent(grammar, Category::Negation, "NEG").map(|e| e.form.to_string());
    if !affixal && let Some(form) = particle.or(word) {
        syntax.insert("negator".to_owned(), form);
    }
}

/// The node id, if the language is attested in writing. An ancestor may
/// have been written, but its words are cited as reconstructed.
fn native_font(node: &LanguageNode) -> Option<&str> {
    let shown = node.language.writing.is_some() && node.children.is_empty();
    shown.then_some(node.id.as_str())
}

/// The view of one language; `parent` is `None` for the proto-language.
fn language_view(
    record: &FamilyRecord,
    node: &LanguageNode,
    parent_node: Option<&LanguageNode>,
    name_of: &dyn Fn(&str) -> String,
) -> LanguageView {
    let lang = &node.language;
    let parent = parent_node.map(|p| &p.language);
    let status = Status::of(node);
    let font = native_font(node);
    let written = lang.writing.as_ref().filter(|_| font.is_some());
    let etyma: Option<BTreeMap<u32, Word>> = parent.map(history_view::etyma);
    let etyma = etyma.as_ref();
    let ph = &lang.phonology;
    let pt = &ph.phonotactics;
    let syn = &lang.grammar.syntax;
    let morph = &lang.grammar.morphology;

    let vowels: Vec<_> = ph
        .inventory
        .vowels
        .iter()
        .filter_map(|s| s.vowel())
        .collect();
    let nasal_vowels = ph
        .inventory
        .vowels
        .iter()
        .filter(|s| s.vowel().is_some_and(|v| v.nasal && !v.long))
        .map(ToString::to_string)
        .collect();

    let mut syntax = BTreeMap::new();
    syntax.insert("order".to_owned(), syn.order().label().to_owned());
    syntax.insert(
        "adpositions".to_owned(),
        if syn.is(Lever::Postpositions) {
            "postpositions"
        } else {
            "prepositions"
        }
        .to_owned(),
    );
    syntax.insert(
        "genitive".to_owned(),
        if syn.is(Lever::GenitiveFirst) {
            "before"
        } else {
            "after"
        }
        .to_owned(),
    );
    syntax.insert(
        "adjective".to_owned(),
        if syn.is(Lever::AdjectiveFirst) {
            "before"
        } else {
            "after"
        }
        .to_owned(),
    );
    syntax.insert(
        "relative".to_owned(),
        if syn.is(Lever::RelativeFirst) {
            "before"
        } else {
            "after"
        }
        .to_owned(),
    );
    marking_view(&lang.grammar, &mut syntax);
    syntax.insert(
        "wh".to_owned(),
        if syn.is(Lever::WhInitial) {
            "clause-initially"
        } else {
            "in situ"
        }
        .to_owned(),
    );
    negation_view(lang, &mut syntax);

    let categories = morph
        .categories
        .iter()
        .map(|c| CategoryView {
            name: c.category.label().to_owned(),
            host: host_name(c.host).to_owned(),
            values: c.values.iter().map(|g| g.0.clone()).collect(),
            expression: match c.expression {
                Expression::Affix => "affix",
                Expression::Particle => "particle",
                Expression::Mixed => "affix, particle",
            }
            .to_owned(),
        })
        .collect();
    let exponents = Table {
        header: vec![
            "category".into(),
            "value".into(),
            "form".into(),
            "position".into(),
        ],
        rows: morph
            .exponents
            .iter()
            .map(|e| Row {
                label: e
                    .categories
                    .iter()
                    .map(|c: &Category| c.label())
                    .collect::<Vec<_>>()
                    .join(" + "),
                cells: vec![
                    e.grams
                        .iter()
                        .map(|g| g.0.as_str())
                        .collect::<Vec<_>>()
                        .join("."),
                    if e.form.0.is_empty() {
                        "∅".to_owned()
                    } else {
                        e.form.to_string()
                    },
                    match e.placement {
                        Placement::Prefix => "prefix",
                        Placement::Suffix => "suffix",
                        Placement::ParticleBefore => "particle before",
                        Placement::ParticleAfter => "particle after",
                    }
                    .to_owned(),
                ],
            })
            .collect(),
    };

    // The lexicon by semantic field, in concept-list order.
    let mut fields: Vec<Field> = Vec::new();
    let mut allophony_examples = Vec::new();
    for l in &lang.lexicon.lexemes {
        let Some(first) = l.concepts.first().and_then(|c| record.concepts.get(c)) else {
            continue;
        };
        let gloss = l
            .concepts
            .iter()
            .filter_map(|c| record.concepts.get(c).map(|i| i.gloss.clone()))
            .collect::<Vec<_>>()
            .join("; ");
        let rendering = lang.renderings.get(&l.id.0);
        let surface = rendering
            .and_then(|r| r.surface.as_ref())
            .map(ToString::to_string);
        if let Some(s) = &surface
            && allophony_examples.len() < MAX_ALLOPHONY_EXAMPLES
        {
            allophony_examples.push(Example {
                gloss: gloss.clone(),
                phonemic: l.form.to_string(),
                surface: s.clone(),
            });
        }
        let parent_word = parent.and_then(|p| p.lexicon.get(l.id));
        let entry = LexEntry {
            native: written
                .and_then(|w| w.words.get(&l.id.0))
                .map(|w| w.text.clone()),
            spelling: rendering.map(|r| r.spelling.clone()).unwrap_or_default(),
            phonemic: l.form.to_string(),
            surface,
            etymon: etyma.and_then(|e| e.get(&l.id.0)).map(ToString::to_string),
            etymon_gloss: parent_word
                .filter(|p| p.concepts != l.concepts)
                .map(|p| glosses(record, &p.concepts)),
            new_word: l.origin == Origin::NewWord,
            borrowed_from: match &l.origin {
                Origin::Loan { from } => Some(name_of(from)),
                _ => None,
            },
            gloss,
        };
        match fields.iter_mut().find(|f| f.name == first.field) {
            Some(f) => f.entries.push(entry),
            None => fields.push(Field {
                name: first.field.clone(),
                entries: vec![entry],
            }),
        }
    }

    LanguageView {
        name: lang.name.clone(),
        root: status == Status::Proto,
        reconstructed: matches!(status, Status::Proto | Status::Ancestor),
        recorded: status == Status::Living,
        consonants: consonant_chart(lang),
        vowels: vowel_chart(lang),
        vowel_charts: crate::vowel_chart::charts(lang),
        consonant_count: ph.inventory.consonants.len(),
        vowel_count: ph.inventory.vowels.len(),
        long_vowels: vowels.iter().any(|v| v.long),
        nasal_vowels,
        template: template(lang),
        complexity: match pt.complexity {
            Complexity::Simple => "simple",
            Complexity::Moderate => "moderately complex",
            Complexity::Complex => "complex",
        }
        .to_owned(),
        onset_clusters: pt
            .onset_clusters
            .iter()
            .map(|c| c.iter().map(ToString::to_string).collect())
            .collect(),
        codas: pt
            .codas
            .iter()
            .map(|c| c.iter().map(ToString::to_string).collect())
            .collect(),
        coda_class: match pt.coda_class {
            // The class only says that no narrower one fits.
            CodaClass::Any => {
                let closes = |s| pt.codas.iter().any(|c| c.contains(s));
                if ph.inventory.consonants.iter().all(closes) {
                    "any"
                } else {
                    "some"
                }
            }
            CodaClass::Sonorants => "sonorants",
            CodaClass::Nasals => "nasals",
            CodaClass::ObstruentsAndNasals => "obstruents_nasals",
        }
        .to_owned(),
        hiatus: pt.hiatus,
        onset_required: pt.onset_required,
        epenthetic_vowel: pt.epenthetic_vowel.to_string(),
        tone: match ph.prosody.tone_system {
            ToneSystem::None => "none",
            ToneSystem::TwoLevel => "two level tones",
            ToneSystem::ThreeLevel => "three level tones",
            ToneSystem::Contour => "three level tones and two contour tones",
        }
        .to_owned(),
        tones: ph
            .prosody
            .tones
            .iter()
            .map(|t| format!("{} {}", t.label(), t.chao()))
            .collect(),
        stress: stress_text(ph.prosody.stress),
        allophony: ph
            .allophony
            .iter()
            .map(|r| RuleView {
                name: r.name.clone(),
                rule: r.rule.to_string(),
            })
            .collect(),
        allophony_examples,
        morph_type: format!("{:?}", morph.kind).to_lowercase(),
        suffixing: morph.suffixing,
        categories,
        exponents,
        paradigms: lang
            .grammar
            .paradigms
            .iter()
            .filter_map(|p| paradigm_view(record, lang, p))
            .collect(),
        syntax,
        variation: grammar_view::variation(&lang.grammar.syntax),
        merged_persons: merged_persons(&lang.grammar),
        examples: sentence_view::examples(lang, font),
        marking: sentence_view::marking(lang),
        tree: None,
        writing: writing_view::build(record, node, parent_node, name_of),
        font: font.map(str::to_owned),
        fields,
        lexeme_count: lang.lexicon.lexemes.len(),
        new_words: lang
            .lexicon
            .lexemes
            .iter()
            .filter(|l| matches!(l.origin, Origin::NewWord | Origin::Loan { .. }))
            .count(),
        colour_stage: lang.lexicon.colour_stage.clone(),
    }
}

/// Every node with its parent, parent before children.
fn walk<'a>(
    node: &'a LanguageNode,
    parent: Option<&'a LanguageNode>,
    depth: usize,
    out: &mut Vec<(&'a LanguageNode, Option<&'a LanguageNode>, usize)>,
) {
    out.push((node, parent, depth));
    for c in &node.children {
        walk(c, Some(node), depth + 1, out);
    }
}

/// The parallel text in the proto-language and the attested languages.
fn text_view(record: &FamilyRecord, all: &[&LanguageNode]) -> TextView {
    let told = all.iter().filter(|n| Status::of(n) != Status::Ancestor);
    let root = &record.root.language.sentences.text;
    TextView {
        title: record.text_title.clone(),
        translation: root.iter().map(|s| s.translation.clone()).collect(),
        tellings: told
            .map(|n| Telling {
                name: display_name(n),
                key: n.id.clone(),
                sentences: n
                    .language
                    .sentences
                    .text
                    .iter()
                    .map(|s| sentence_view::sentence(s, native_font(n)))
                    .collect(),
            })
            .collect(),
    }
}

/// Gives a few languages a syntax tree: the first whose verb has moved, the
/// first whose question word has, and, if there is neither, the
/// proto-language's relative clause. Glossed examples do for the rest.
fn choose_trees(languages: &[&Language], views: &mut [&mut LanguageView]) {
    for kind in ["verb", "question"] {
        let mut free = languages.iter().zip(views.iter_mut());
        let found = free.find_map(|(l, v)| {
            let tree = sentence_view::tree(l, kind).filter(|_| v.tree.is_none())?;
            Some((v, tree))
        });
        if let Some((view, tree)) = found {
            view.tree = Some(tree);
        }
    }
    if views.iter().all(|v| v.tree.is_none())
        && let (Some(l), Some(v)) = (languages.first(), views.first_mut())
    {
        v.tree = sentence_view::tree(l, "relative");
    }
}

/// Builds the view of a record.
#[must_use]
pub fn build(record: &FamilyRecord) -> View {
    let mut all = Vec::new();
    walk(&record.root, None, 0, &mut all);
    let names = |n: &[LanguageNode]| n.iter().map(display_name).collect::<Vec<_>>();
    let name_of = |id: &str| {
        let node = all.iter().find(|(n, _, _)| n.id == id);
        node.map(|(n, _, _)| display_name(n)).unwrap_or_default()
    };

    let mut nodes: Vec<NodeView> = all
        .iter()
        .filter_map(|&(node, parent, _)| {
            let parent = parent?;
            let history = node.history.as_ref()?;
            let status = Status::of(node);
            Some(NodeView {
                key: node.id.clone(),
                name: display_name(node),
                status: status.label().to_owned(),
                date_bp: node.date_bp,
                parent: display_name(parent),
                parent_key: parent.id.clone(),
                daughters: names(&node.children),
                language: language_view(record, node, Some(parent), &name_of),
                history: history_view::build(record, &parent.language, &node.language, history),
                vocabulary: history_view::vocabulary(
                    record,
                    &parent.language,
                    &node.language,
                    history,
                    &name_of,
                ),
            })
        })
        .collect();

    let leaves = |s: Status| -> Vec<String> {
        all.iter()
            .filter(|(n, _, _)| Status::of(n) == s)
            .map(|(n, _, _)| display_name(n))
            .collect()
    };
    let intro = IntroView {
        proto_date: record.root.date_bp,
        living: leaves(Status::Living),
        extinct: leaves(Status::Extinct),
        ancestors: leaves(Status::Ancestor).len(),
        splits: all
            .iter()
            .filter(|(n, _, _)| !n.children.is_empty())
            .map(|(n, _, _)| SplitView {
                name: display_name(n),
                key: n.id.clone(),
                date_bp: n.date_bp,
                daughters: names(&n.children),
            })
            .collect(),
        languages: all
            .iter()
            .map(|&(n, parent, depth)| LanguageRow {
                name: display_name(n),
                key: n.id.clone(),
                status: Status::of(n).label().to_owned(),
                date_bp: n.date_bp,
                parent: parent.map(display_name).unwrap_or_default(),
                depth,
            })
            .collect(),
        figure: tree_view::figure(&record.root, &display_name),
    };

    let mut proto = language_view(record, &record.root, None, &name_of);
    let languages: Vec<&Language> = all.iter().map(|(n, _, _)| &n.language).collect();
    let mut views = vec![&mut proto];
    views.extend(nodes.iter_mut().map(|n| &mut n.language));
    choose_trees(&languages, &mut views);
    let every: Vec<&LanguageNode> = all.iter().map(|(n, _, _)| *n).collect();

    View {
        family: record.family_name.clone(),
        seed: record.seed.0,
        engine_version: record.engine_version.clone(),
        data_fingerprint: record.data_fingerprint.clone(),
        abbreviations: record
            .abbreviations
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        intro,
        world: world_view::build(record, &name_of),
        proto,
        nodes,
        comparative: comparative::build(record),
        text: text_view(record, &every),
        scripts: writing_view::scripts(&every),
    }
}
