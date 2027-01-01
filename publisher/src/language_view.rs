//! The view of one language: its sketch, from sounds to lexicon.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::alternation::{Alternation, AlternationExample, AlternationKind};
use conlang_engine::grammar::{Exponent, Expression, Placement};
use conlang_engine::lexicon::catalogue::PartOfSpeech;
use conlang_engine::lexicon::formation::Parts;
use conlang_engine::lexicon::{Lexeme, LexemeId, Origin};
use conlang_engine::names::PersonalName;
use conlang_engine::phonology::catalogue::CodaClass;
use conlang_engine::phonology::segment::Segment;
use conlang_engine::phonology::word::Tone;
use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use conlang_engine::writing::{Script, Writing};
use serde::Serialize;

use crate::construction_view::{self, ConstructionsView};
use crate::formation_view::{self, FormationView, made_of, maker_of};
use crate::function_view::{self, FunctionsView};
use crate::grammar_view::{self, VariationView};
use crate::inflection_view::{self, InflectionView};
use crate::kinship_view::{self, KinshipView};
use crate::notation::{self, Tense};
use crate::numerals_view::{self, NumeralsView};
use crate::paradigm_view::{self, ParadigmView};
use crate::phonology_view::{ClustersView, RhythmView, StatisticsView, ToneRuleView};
use crate::pronoun_view::{self, PronounFacts};
use crate::sentence_view::{self, MarkingView, SentenceView, TreeView};
use crate::shared::{
    Citation, Row, Status, Table, complexity_label, display_name, gloss_of, glosses, host_name,
    in_order, meaning,
};
use crate::syncretism_view::{self, Syncretism};
use crate::uses_view::{self, CategoryUseView};
use crate::vowel_chart::{self, VowelCharts};
use crate::writing_view::{self, WritingView};
use crate::{phonology_view, syntax_view};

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
    /// Whether it must be learnt that it takes the second shapes of affixes.
    pub second_shape: bool,
    /// Its word class, abbreviated.
    pub word_class: &'static str,
    /// Its gender, if it is a noun that has one.
    pub gender: Option<String>,
    /// The number of its inflection class, if not the first.
    pub class: Option<usize>,
    /// Whether the word entered the language on the branch from its parent.
    pub new_word: bool,
    /// The lender's name, if the word was borrowed on that branch.
    pub borrowed_from: Option<String>,
    /// For the proto-language, whether the attested languages of only one
    /// branch have it.
    pub one_branch: bool,
    /// What the language, or its parent as the branch began, made it of.
    pub made_of: Option<String>,
    /// For the proto-language, what the attested languages have of it.
    pub reflexes: Vec<ReflexView>,
    /// The words derived from this one, when they are listed under it: they
    /// have no entry of their own.
    pub derived: Vec<LexEntry>,
}

/// What an attested language has of a word of the proto-language.
#[derive(Debug, Serialize)]
pub struct ReflexView {
    /// The language's printed name.
    pub language: String,
    pub spelling: String,
    /// Its meaning, where that is not the old one.
    pub gloss: Option<String>,
    /// Whether the old word survives only as a part of this one.
    pub within: bool,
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

/// What the syntax section makes its statements of.
#[derive(Debug, Serialize)]
pub struct SyntaxFacts {
    pub syntax: BTreeMap<String, String>,
    /// Exceptions to the order of words, and settings that compete with it.
    pub variation: Vec<VariationView>,
    /// The sets of persons that share an agreement form somewhere in the
    /// sample paradigms.
    pub merged_persons: Vec<Vec<String>>,
    pub constructions: ConstructionsView,
    /// Articles, modals and the uses of classifiers.
    pub functions: FunctionsView,
    /// What the examples show of how the language marks things.
    pub marking: MarkingView,
    pub pronouns: PronounFacts,
}

/// A name that somebody may bear.
#[derive(Debug, Serialize)]
pub struct PersonalNameView {
    pub name: String,
    pub form: String,
    /// What it is made of: `wolf-friend`.
    pub meaning: String,
    pub inherited: bool,
}

pub fn personal_names(record: &FamilyRecord, lang: &Language) -> Vec<PersonalNameView> {
    let view = |n: &PersonalName| PersonalNameView {
        name: n.name.clone(),
        form: n.form.to_string(),
        meaning: meaning(record, &n.meaning),
        inherited: n.inherited,
    };
    lang.personal_names.iter().map(view).collect()
}

fn syntax_facts(record: &FamilyRecord, lang: &Language) -> SyntaxFacts {
    SyntaxFacts {
        syntax: syntax_view::facts(lang),
        variation: grammar_view::variation(&lang.grammar.syntax),
        merged_persons: syntax_view::merged_persons(&lang.grammar),
        constructions: construction_view::build(record, lang),
        functions: function_view::build(record, lang),
        marking: sentence_view::marking(lang),
        pronouns: pronoun_view::facts(lang),
    }
}

/// A language that another is described by comparison with.
#[derive(Debug, Serialize)]
pub struct ComparedView {
    pub name: String,
    pub key: String,
    pub facts: SyntaxFacts,
}

#[derive(Debug, Serialize)]
pub struct LanguageView {
    pub uses: Vec<CategoryUseView>,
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
    pub geminates: phonology_view::GeminatesView,
    pub harmony: Option<phonology_view::HarmonyView>,
    pub nasal_vowels: Vec<String>,
    pub template: String,
    pub complexity: String,
    pub onset_clusters: ClustersView,
    pub codas: Vec<String>,
    pub coda_clusters: ClustersView,
    pub coda_class: String,
    pub hiatus: bool,
    pub onset_required: bool,
    pub epenthetic_vowel: String,
    pub tone: String,
    pub tones: Vec<String>,
    /// Whether some language of the family has tones.
    pub tone_in_family: bool,
    /// The tone of the syllables of affixes that are listed without one,
    /// where there are such.
    pub affix_tone: Option<&'static str>,
    pub tone_rules: Vec<ToneRuleView>,
    pub stress: String,
    pub rhythm: Option<RhythmView>,
    pub allophony: Vec<RuleView>,
    pub allophony_examples: Vec<Example>,
    pub statistics: StatisticsView,
    pub morph_type: String,
    pub suffixing: bool,
    pub categories: Vec<CategoryView>,
    pub exponents: Table,
    pub alternations: Vec<AlternationView>,
    pub paradigms: Vec<ParadigmView>,
    /// Values that share a form somewhere in the sample paradigms.
    pub syncretisms: Vec<Syncretism>,
    pub inflection: InflectionView,
    pub facts: SyntaxFacts,
    /// For an ancestor of a branch, one of its daughters: the reader has met
    /// it, and the section on syntax leaves out what is the same there.
    pub compared: Option<ComparedView>,
    /// What its speakers are called.
    pub personal_names: Vec<PersonalNameView>,
    /// Glossed example sentences, by what they illustrate.
    pub examples: BTreeMap<String, SentenceView>,
    /// A syntax tree, for the few languages of a pamphlet that show one.
    pub tree: Option<TreeView>,
    pub writing: Option<WritingView>,
    /// The node id, if the language is attested in writing, so that its
    /// words are shown in its script.
    pub font: Option<String>,
    pub formation: FormationView,
    pub numerals: NumeralsView,
    pub kinship: KinshipView,
    pub fields: Vec<Field>,
    /// Which words `fields` holds: `full` for all of them, `kept` for those
    /// with a descendant in an attested language, `texts` for those
    /// that are new, changed in meaning or found in the texts, and `changed`
    /// for the first two only.
    pub listing: &'static str,
    pub listed: usize,
    pub lexeme_count: usize,
    /// How many of its words entered it after its parent.
    pub new_words: usize,
    pub colour_stage: String,
}

/// How many words with allophonic changes the allophony table shows.
const MAX_ALLOPHONY_EXAMPLES: usize = 8;

/// The node id, if the language is attested in writing. An ancestor may
/// have been written, but its words are cited as reconstructed.
pub fn native_font(node: &LanguageNode) -> Option<&str> {
    let shown = node.language.writing.is_some() && node.children.is_empty();
    shown.then_some(node.id.as_str())
}

/// The same with the script itself.
pub fn native_script(node: &LanguageNode) -> Option<(&str, &Script)> {
    Some((native_font(node)?, &node.language.writing.as_ref()?.script))
}

/// What the attested languages have of a word of the proto-language, in the
/// order of the tree: the word itself or, where it is gone, the first of those
/// made of it.
fn reflexes(record: &FamilyRecord, old: &Lexeme) -> Vec<ReflexView> {
    let mut out = Vec::new();
    for node in record.root.nodes() {
        if !node.children.is_empty() {
            continue;
        }
        let words = &node.language.lexicon;
        let made = |l: &&Lexeme| {
            let mut parts = l.built.iter().flat_map(|b| b.parts.words());
            parts.any(|id| id == old.id)
        };
        let whole = words.get(old.id);
        let Some(word) = whole.or_else(|| words.lexemes.iter().find(made)) else {
            continue;
        };
        out.push(ReflexView {
            language: display_name(node),
            spelling: Citation::of(&node.language, word).spelling,
            gloss: (word.concepts != old.concepts).then(|| glosses(record, &word.concepts)),
            within: whole.is_none(),
        });
    }
    out
}

/// In how many branches of the family some attested language still has each
/// word of the proto-language, by itself or as part of a word made of it. A
/// word that none has is not in the map.
pub fn branches_with(record: &FamilyRecord) -> BTreeMap<LexemeId, usize> {
    let mut out = BTreeMap::new();
    for branch in &record.root.children {
        let mut kept: BTreeSet<LexemeId> = BTreeSet::new();
        for n in branch.nodes() {
            if !n.children.is_empty() {
                continue;
            }
            for l in &n.language.lexicon.lexemes {
                kept.insert(l.id);
                kept.extend(l.built.iter().flat_map(|b| b.parts.words()));
            }
        }
        for id in kept {
            *out.entry(id).or_insert(0) += 1;
        }
    }
    out
}

/// A word class as dictionaries abbreviate it.
const fn class_label(pos: PartOfSpeech) -> &'static str {
    match pos {
        PartOfSpeech::Noun => "n.",
        PartOfSpeech::Verb => "v.",
        PartOfSpeech::Adjective => "adj.",
        PartOfSpeech::Pronoun => "pron.",
        PartOfSpeech::Numeral => "num.",
        PartOfSpeech::Adverb => "adv.",
        PartOfSpeech::Adposition => "adp.",
        PartOfSpeech::Conjunction => "conj.",
        PartOfSpeech::Particle => "part.",
        PartOfSpeech::Determiner => "det.",
        PartOfSpeech::Question => "interr.",
    }
}

/// Which words a language's lexicon lists. The proto-language's has those
/// that an attested language gives evidence of, and the living languages'
/// are complete; an extinct language adds to the new and
/// changed words those of its texts, and an ancestor has only the former.
const fn listing(status: Status) -> &'static str {
    match status {
        Status::Proto => "kept",
        Status::Living => "full",
        Status::Extinct => "texts",
        Status::Ancestor => "changed",
    }
}

/// The lexicon by semantic field, in concept-list order, with the words that
/// `listing` asks for, derived words under their root if it is listed, and a few words that show the allophony.
fn lexicon(
    record: &FamilyRecord,
    lang: &Language,
    parent: Option<&Language>,
    (written, listing): (Option<&Writing>, &str),
    name_of: &dyn Fn(&str) -> String,
) -> (Vec<Field>, Vec<Example>) {
    let in_texts: BTreeSet<LexemeId> = lang
        .sentences
        .text
        .iter()
        .flat_map(|s| s.words.iter().filter_map(|w| w.lexeme))
        .collect();
    // The entries, with the field and the root of each.
    let mut entries: Vec<(LexemeId, String, Option<LexemeId>, LexEntry)> = Vec::new();
    let mut allophony_examples = Vec::new();
    let made_here = |l: &Lexeme| l.built.clone().filter(|_| l.origin == Origin::Coined);
    let branches = if listing == "kept" {
        branches_with(record)
    } else {
        BTreeMap::new()
    };
    for l in &lang.lexicon.lexemes {
        let Some(first) = l.concepts.first().and_then(|c| record.concepts.get(c)) else {
            continue;
        };
        let gloss = gloss_of(record, lang, l.id);
        let rendering = lang.renderings.get(&l.id.0);
        let surface = rendering.and_then(|r| r.surface.as_ref());
        // A surface form may differ only in showing secondary stress.
        if let Some(s) = surface
            && s.segments() != l.form.segments()
            && allophony_examples.len() < MAX_ALLOPHONY_EXAMPLES
        {
            allophony_examples.push(Example {
                gloss: gloss.clone(),
                phonemic: l.form.to_string(),
                surface: s.to_string(),
            });
        }
        let surface = surface.map(ToString::to_string);
        let parent_word = parent.and_then(|p| p.lexicon.get(l.id));
        let same = parent_word.is_some_and(|p| p.concepts == l.concepts);
        if listing == "kept" && !branches.contains_key(&l.id) {
            continue;
        }
        if same && listing != "full" && !(listing == "texts" && in_texts.contains(&l.id)) {
            continue;
        }
        let entry = LexEntry {
            native: written.and_then(|w| {
                // A dictionary shows the vowels where a script can.
                let word = w.words.get(&l.id.0)?;
                Some(w.script.as_set(word.pointed.as_ref().unwrap_or(&word.text)))
            }),
            spelling: rendering.map(|r| r.spelling.clone()).unwrap_or_default(),
            phonemic: l.form.to_string(),
            surface,
            etymon: parent_word.map(|p| p.form.to_string()),
            etymon_gloss: parent_word
                .filter(|p| p.concepts != l.concepts)
                .map(|p| glosses(record, &p.concepts)),
            second_shape: lang.grammar.morphology.second_shape.contains(&l.id),
            word_class: class_label(l.pos),
            gender: l.gender.as_ref().map(|g| g.0.clone()),
            class: inflection_view::class_number(lang, l),
            one_branch: branches.get(&l.id) == Some(&1),
            new_word: l.origin == Origin::NewWord,
            made_of: made_here(l).map(|b| {
                let maker = maker_of(record, &b).unwrap_or(lang);
                made_of(&b, &|id| gloss_of(record, maker, id))
            }),
            derived: Vec::new(),
            reflexes: if listing == "kept" {
                reflexes(record, l)
            } else {
                Vec::new()
            },
            borrowed_from: match &l.origin {
                Origin::Loan { from } => Some(name_of(from)),
                _ => None,
            },
            gloss,
        };
        let root = l.built.as_ref().and_then(|b| match b.parts {
            Parts::Derived { base, .. } => Some(base),
            Parts::Compound { .. } => None,
        });
        entries.push((l.id, first.field.clone(), root, entry));
    }
    let listed: BTreeSet<LexemeId> = entries.iter().map(|e| e.0).collect();
    let roots: BTreeMap<LexemeId, Option<LexemeId>> = entries.iter().map(|e| (e.0, e.2)).collect();
    // A word derived from a derived word goes under the first of them.
    let under = |id: LexemeId| {
        let up = |id: &LexemeId| {
            roots
                .get(id)
                .copied()
                .flatten()
                .filter(|r| listed.contains(r))
        };
        std::iter::successors(up(&id), up).last()
    };
    let mut derived: BTreeMap<LexemeId, Vec<LexEntry>> = BTreeMap::new();
    let mut fields: Vec<Field> = Vec::new();
    let (nested, own): (Vec<_>, Vec<_>) = entries.into_iter().partition(|e| under(e.0).is_some());
    for (id, _, _, entry) in nested {
        derived.extend(
            under(id)
                .filter(|r| !derived.contains_key(r))
                .map(|r| (r, Vec::new())),
        );
        if let Some(list) = under(id).and_then(|r| derived.get_mut(&r)) {
            list.push(entry);
        }
    }
    for (id, field, _, mut entry) in own {
        entry.derived = derived.remove(&id).unwrap_or_default();
        match fields.iter_mut().find(|f| f.name == field) {
            Some(f) => f.entries.push(entry),
            None => fields.push(Field {
                name: field,
                entries: vec![entry],
            }),
        }
    }
    (fields, allophony_examples)
}

/// One word that shows an alternation.
#[derive(Debug, Serialize)]
pub struct AlternationWord {
    pub gloss: String,
    /// Its glossed parts, as "kata + -n".
    pub parts: String,
    pub grams: String,
    pub word: String,
    /// The word alone, or its two pronunciations where those are what differ.
    pub citation: String,
    pub surfaces: Vec<String>,
}

/// A kind of alternation, with the words that show it.
#[derive(Debug, Serialize)]
pub struct AlternationView {
    pub kind: &'static str,
    /// The allophonic rule's name and its number.
    pub rule: Option<(String, usize)>,
    pub words: Vec<AlternationWord>,
}

fn alternations(record: &FamilyRecord, lang: &Language) -> Vec<AlternationView> {
    let word = |e: &AlternationExample| {
        let forms = e.morphemes.iter().map(|m| m.form.to_string());
        let affixes = e.morphemes.iter().filter(|m| !m.gloss.is_empty());
        AlternationWord {
            gloss: gloss_of(record, lang, e.lexeme),
            parts: forms.collect::<Vec<_>>().join(" + "),
            grams: affixes
                .map(|m| m.gloss.clone())
                .collect::<Vec<_>>()
                .join("-"),
            word: e.word.to_string(),
            citation: lang
                .lexicon
                .get(e.lexeme)
                .map(|l| l.form.to_string())
                .unwrap_or_default(),
            surfaces: e
                .surfaces
                .iter()
                .flatten()
                .map(ToString::to_string)
                .collect(),
        }
    };
    let view = |a: &Alternation| AlternationView {
        kind: match a.kind {
            AlternationKind::Elision => "elision",
            AlternationKind::Epenthesis => "epenthesis",
            AlternationKind::Allophonic { .. } => "allophonic",
            AlternationKind::Harmony => "harmony",
            AlternationKind::FrozenHarmony => "frozen_harmony",
            AlternationKind::StemChange => "stem_change",
        },
        rule: match a.kind {
            AlternationKind::Allophonic { rule } => {
                let named = lang.phonology.allophony.get(rule.saturating_sub(1));
                named.map(|r| (r.name.clone(), rule))
            }
            _ => None,
        },
        words: a.examples.iter().map(word).collect(),
    };
    lang.alternations.iter().map(view).collect()
}

/// How many tones there are of each kind, as "two level tones and one
/// contour tone".
fn tone_text(tones: &[Tone]) -> String {
    let count = |contour: bool| {
        let kind = |t: &&Tone| matches!(t, Tone::Rising | Tone::Falling) == contour;
        tones.iter().filter(kind).count()
    };
    let part = |n: usize, kind: &str| match n {
        0 => None,
        1 => Some(format!("one {kind} tone")),
        2 => Some(format!("two {kind} tones")),
        _ => Some(format!("three {kind} tones")),
    };
    let parts = [part(count(false), "level"), part(count(true), "contour")];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join(" and ")
    }
}

/// The markers of a language's grammatical categories. The last column, which
/// says what is not plain from the hyphen of an affix, is left out if it would
/// be empty.
fn exponent_table(lang: &Language) -> Table {
    let place = |e: &Exponent| match e.placement {
        _ if e.process.is_some() => inflection_view::process_text(e)
            .unwrap_or_default()
            .to_owned(),
        // What has no form has no place.
        _ if e.form.0.is_empty() => String::new(),
        Placement::Prefix | Placement::Suffix => String::new(),
        Placement::ParticleBefore => "particle before".to_owned(),
        Placement::ParticleAfter => "particle after".to_owned(),
    };
    let row = |e: &Exponent| Row {
        label: inflection_view::label(lang, e),
        cells: vec![e.gloss(), inflection_view::affix(e), place(e)],
    };
    let mut rows: Vec<Row> = inflection_view::listed(lang).into_iter().map(row).collect();
    let mut header = vec!["category", "value", "form", "expression"];
    if rows
        .iter()
        .all(|r| r.cells.last().is_none_or(String::is_empty))
    {
        header.pop();
        for r in &mut rows {
            r.cells.pop();
        }
    }
    Table {
        header: header.into_iter().map(str::to_owned).collect(),
        rows,
    }
}

/// The view of one language; `parent_node` is `None` for the proto-language.
/// `compared` is the language, if any, that spares it a full syntax.
pub fn build(
    record: &FamilyRecord,
    node: &LanguageNode,
    parent_node: Option<&LanguageNode>,
    compared: Option<&LanguageNode>,
    name_of: &dyn Fn(&str) -> String,
) -> LanguageView {
    let lang = &node.language;
    let parent = parent_node.map(|p| &p.language);
    let status = Status::of(node);
    let font = native_font(node);
    let written = lang.writing.as_ref().filter(|_| font.is_some());
    let ph = &lang.phonology;
    let pt = &ph.phonotactics;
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

    let categories = morph
        .categories
        .iter()
        .map(|c| CategoryView {
            name: c.category.label().to_owned(),
            host: host_name(c.host).to_owned(),
            values: in_order(&c.values).iter().map(|g| g.0.clone()).collect(),
            expression: match c.expression {
                Expression::Affix => "affix",
                Expression::Particle => "particle",
                Expression::Mixed => "affix, particle",
            }
            .to_owned(),
        })
        .collect();
    let exponents = exponent_table(lang);

    let (fields, allophony_examples) =
        lexicon(record, lang, parent, (written, listing(status)), name_of);

    let codas = |which: &dyn Fn(&[Segment]) -> bool| -> Vec<String> {
        let chosen = pt.codas.iter().filter(|c| which(c));
        chosen
            .map(|c| c.iter().map(ToString::to_string).collect())
            .collect()
    };
    let coda_clusters = phonology_view::clusters(&pt.codas);
    let has_tones = |n: &&LanguageNode| !n.language.phonology.prosody.tones.is_empty();

    LanguageView {
        name: lang.name.clone(),
        root: status == Status::Proto,
        reconstructed: matches!(status, Status::Proto | Status::Ancestor),
        recorded: status == Status::Living,
        consonants: phonology_view::consonant_chart(lang),
        vowels: phonology_view::vowel_chart(lang),
        vowel_charts: vowel_chart::charts(lang),
        consonant_count: ph.inventory.consonants.len(),
        vowel_count: ph.inventory.vowels.len(),
        long_vowels: vowels.iter().any(|v| v.long),
        geminates: phonology_view::geminates(lang),
        harmony: phonology_view::harmony(record, lang),
        nasal_vowels,
        template: phonology_view::template(lang),
        complexity: complexity_label(pt.complexity).to_owned(),
        onset_clusters: phonology_view::clusters(&pt.onset_clusters),
        // Of clusters that have a table only the longer ones are listed.
        codas: codas(&|c| c.len() != 2 || coda_clusters.table.is_none()),
        coda_clusters,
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
        tone: tone_text(&ph.prosody.tones),
        tones: ph
            .prosody
            .tones
            .iter()
            .map(|t| format!("{} {}", t.label(), t.chao()))
            .collect(),
        tone_in_family: record.root.nodes().iter().any(has_tones),
        affix_tone: ph
            .prosody
            .default_tone()
            .filter(|_| {
                let unmarked =
                    |e: &Exponent| e.tones.is_empty() && e.form.0.iter().any(|s| s.is_vowel());
                morph.exponents.iter().any(unmarked)
            })
            .map(Tone::label),
        tone_rules: phonology_view::tone_rules(record, lang),
        stress: phonology_view::stress_text(ph.prosody.stress),
        rhythm: phonology_view::rhythm(record, lang),
        allophony: ph
            .allophony
            .iter()
            .map(|r| RuleView {
                name: r.name.clone(),
                rule: notation::rule(&r.rule, Tense::Present),
            })
            .collect(),
        allophony_examples,
        statistics: phonology_view::statistics(record, lang),
        morph_type: format!("{:?}", morph.kind).to_lowercase(),
        suffixing: morph.suffixing,
        categories,
        exponents,
        alternations: alternations(record, lang),
        paradigms: lang
            .grammar
            .paradigms
            .iter()
            .filter(|p| paradigm_view::in_full(lang, p))
            .filter_map(|p| paradigm_view::build(record, lang, p))
            .collect(),
        syncretisms: syncretism_view::build(record, lang, parent),
        inflection: inflection_view::build(record, lang, parent),
        uses: uses_view::build(record, lang, compared.map(|c| &c.language)),
        facts: syntax_facts(record, lang),
        personal_names: personal_names(record, lang),
        compared: compared.map(|c| ComparedView {
            name: name_of(&c.id),
            key: c.id.clone(),
            facts: syntax_facts(record, &c.language),
        }),
        examples: sentence_view::examples(lang, compared.map(|c| &c.language), native_script(node)),
        tree: None,
        writing: writing_view::build(record, node, parent_node, name_of),
        font: font.map(str::to_owned),
        listing: listing(status),
        formation: formation_view::build(record, node, parent, name_of),
        kinship: kinship_view::build(record, lang, node.history.as_ref()),
        numerals: numerals_view::build(record, lang, parent.zip(node.history.as_ref())),
        listed: fields
            .iter()
            .flat_map(|f| &f.entries)
            .map(|e| 1 + e.derived.len())
            .sum(),
        fields,
        lexeme_count: lang.lexicon.lexemes.len(),
        new_words: lang
            .lexicon
            .lexemes
            .iter()
            .filter(|l| {
                matches!(
                    l.origin,
                    Origin::NewWord | Origin::Coined | Origin::Loan { .. }
                )
            })
            .count(),
        colour_stage: lang.lexicon.colour_stage.clone(),
    }
}

/// Gives a few languages a syntax tree: the first whose verb has moved, the
/// first whose question word has, and, if there is neither, the relative
/// clause of the first of all. Glossed examples do for the rest.
pub fn choose_trees(languages: &[&Language], views: &mut [&mut LanguageView]) {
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
