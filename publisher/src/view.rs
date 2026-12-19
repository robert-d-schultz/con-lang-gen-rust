//! The view model: the record's facts arranged for the templates (chart
//! grids, paradigm tables, lexicon by field). Arrangement only; every
//! linguistic fact comes from the record.

use std::collections::BTreeMap;

use conlang_engine::grammar::catalogue::{Category, Host};
use conlang_engine::grammar::{Cell, Expression, Paradigm, Placement};
use conlang_engine::phonology::catalogue::{CodaClass, Complexity, StressRule, ToneSystem};
use conlang_engine::phonology::segment::{Backness, Height, Manner, Place, Segment};
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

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
    pub phonemic: String,
    pub surface: Option<String>,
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
    pub consonants: Table,
    pub vowels: Table,
    /// The oral short vowels placed on the IPA vowel trapezoid.
    pub vowel_points: Vec<VowelPoint>,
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
    pub fields: Vec<Field>,
    pub lexeme_count: usize,
    pub colour_stage: String,
}

#[derive(Debug, Serialize)]
pub struct View {
    pub family: String,
    pub seed: u64,
    pub engine_version: String,
    pub data_fingerprint: String,
    pub abbreviations: Vec<(String, String)>,
    pub proto: LanguageView,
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

/// A vowel's place on the IPA trapezoid, in tenths of a millimetre from the
/// close front corner (y grows downward). Integers, so the `.tex` is the same
/// on every platform.
#[derive(Debug, Serialize)]
pub struct VowelPoint {
    pub ipa: String,
    /// The dot marking the vowel's position on the chart.
    pub x: i32,
    pub y: i32,
    /// Where the symbol sits relative to its dot, as a TikZ anchor: left of
    /// the dot if unrounded, right if rounded (the IPA chart's convention),
    /// and raised off the bottom edge for open vowels.
    pub anchor: &'static str,
}

/// Width of the trapezoid's top edge, and the front edge's inward slant.
const TRAPEZOID_WIDTH: i32 = 600;
const TRAPEZOID_SLANT: i32 = 50;
const TRAPEZOID_STEP: i32 = 70;

fn vowel_points(lang: &Language) -> Vec<VowelPoint> {
    lang.phonology
        .inventory
        .vowels
        .iter()
        .filter_map(|s| s.vowel())
        .filter(|v| !v.long && !v.nasal)
        .map(|v| {
            let r = i32::from(v.height.rank());
            let front = TRAPEZOID_SLANT * r;
            let x = match v.backness {
                Backness::Front => front,
                Backness::Central => (front + TRAPEZOID_WIDTH) / 2,
                Backness::Back => TRAPEZOID_WIDTH,
            };
            let anchor = match (v.height == Height::Open, v.rounded) {
                (false, false) => "east",
                (false, true) => "west",
                (true, false) => "south east",
                (true, true) => "south west",
            };
            VowelPoint {
                ipa: Segment::Vowel(v).to_string(),
                x,
                y: TRAPEZOID_STEP * r,
                anchor,
            }
        })
        .collect()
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

fn language_view(record: &FamilyRecord, lang: &Language) -> LanguageView {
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
    syntax.insert("order".to_owned(), syn.order.label().to_owned());
    syntax.insert(
        "adpositions".to_owned(),
        if syn.postpositions {
            "postpositions"
        } else {
            "prepositions"
        }
        .to_owned(),
    );
    syntax.insert(
        "genitive".to_owned(),
        if syn.genitive_first {
            "before"
        } else {
            "after"
        }
        .to_owned(),
    );
    syntax.insert(
        "adjective".to_owned(),
        if syn.adjective_first {
            "before"
        } else {
            "after"
        }
        .to_owned(),
    );
    syntax.insert(
        "relative".to_owned(),
        if syn.relative_first {
            "before"
        } else {
            "after"
        }
        .to_owned(),
    );
    syntax.insert(
        "alignment".to_owned(),
        format!("{:?}", syn.alignment).to_lowercase(),
    );
    syntax.insert("pro_drop".to_owned(), syn.pro_drop.to_string());
    syntax.insert(
        "polar".to_owned(),
        match (syn.polar_question, syn.question_particle_final) {
            (conlang_engine::grammar::catalogue::PolarQuestion::Particle, Some(true)) => {
                "a clause-final question particle"
            }
            (conlang_engine::grammar::catalogue::PolarQuestion::Particle, _) => {
                "a clause-initial question particle"
            }
            (conlang_engine::grammar::catalogue::PolarQuestion::VerbMorphology, _) => {
                "interrogative verb morphology"
            }
            (conlang_engine::grammar::catalogue::PolarQuestion::Intonation, _) => {
                "intonation alone"
            }
            (conlang_engine::grammar::catalogue::PolarQuestion::WordOrder, _) => {
                "a change of word order"
            }
        }
        .to_owned(),
    );
    syntax.insert(
        "wh".to_owned(),
        if syn.wh_initial {
            "clause-initially"
        } else {
            "in situ"
        }
        .to_owned(),
    );
    syntax.insert(
        "negation".to_owned(),
        if syn.negation_before_verb {
            "before"
        } else {
            "after"
        }
        .to_owned(),
    );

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
        let entry = LexEntry {
            gloss,
            spelling: rendering.map(|r| r.spelling.clone()).unwrap_or_default(),
            phonemic: l.form.to_string(),
            surface,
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
        consonants: consonant_chart(lang),
        vowels: vowel_chart(lang),
        vowel_points: vowel_points(lang),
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
            CodaClass::Any => "any",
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
        fields,
        lexeme_count: lang.lexicon.lexemes.len(),
        colour_stage: lang.lexicon.colour_stage.clone(),
    }
}

/// Builds the view of a record.
#[must_use]
pub fn build(record: &FamilyRecord) -> View {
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
        proto: language_view(record, &record.root.language),
    }
}
