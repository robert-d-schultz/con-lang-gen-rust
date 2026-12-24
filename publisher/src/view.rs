//! The view model: the record's facts arranged for the templates. This is
//! the whole pamphlet; its parts have modules of their own. Arrangement
//! only; every linguistic fact comes from the record.

use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use serde::Serialize;

use crate::apparatus_view::{self, ApparatusView, BranchNotes};
use crate::comparative::{self, ComparativeView};
use crate::history_view::{self, HistoryView, VocabularyView};
use crate::index_view::{self, IndexView, Section};
use crate::language_view::{self, LanguageView, PersonalNameView, native_script};
use crate::sentence_view::{self, SentenceView};
use crate::shared::{Status, display_name};
use crate::tree_view::{self, TreeFigure};
use crate::world_view::{self, WorldView};
use crate::writing_view::{self, ScriptsView};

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
    /// The works on it and the arguments about it.
    pub notes: BranchNotes,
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
    pub apparatus: ApparatusView,
    pub index: IndexView,
}

/// The parallel text as one language tells it.
#[derive(Debug, Serialize)]
pub struct Telling {
    pub name: String,
    pub key: String,
    pub extinct: bool,
    /// The names that whoever told it may bear; none for a language that is
    /// only reconstructed.
    pub tellers: Vec<PersonalNameView>,
    /// The land of its speakers.
    pub home: String,
    pub sentences: Vec<SentenceView>,
}

/// The parallel text, in the proto-language and each attested language.
#[derive(Debug, Serialize)]
pub struct TextView {
    pub title: String,
    pub translation: Vec<String>,
    pub tellings: Vec<Telling>,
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
                extinct: Status::of(n) == Status::Extinct,
                tellers: if Status::of(n) == Status::Proto {
                    Vec::new()
                } else {
                    language_view::personal_names(record, &n.language)
                },
                home: (record.world.people(&n.id))
                    .and_then(|p| record.world.region(p.home)?.name.clone())
                    .unwrap_or_default(),
                sentences: {
                    let text = &n.language.sentences.text;
                    let last = text.len().saturating_sub(1);
                    let text = text.iter().enumerate();
                    text.map(|(k, s)| sentence_view::sentence(s, native_script(n), k == last))
                        .collect()
                },
            })
            .collect(),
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
        let outside = || Some(record.outsiders.iter().find(|l| l.id == id)?.name.clone());
        let name = node.map(|(n, _, _)| display_name(n)).or_else(outside);
        name.unwrap_or_default()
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
                language: language_view::build(record, node, Some(parent), &name_of),
                history: history_view::build(
                    record,
                    &parent.language,
                    &node.language,
                    history,
                    &name_of,
                ),
                vocabulary: history_view::vocabulary(record, parent, node, history, &name_of),
                notes: apparatus_view::branch(record, parent, node),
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

    let mut proto = language_view::build(record, &record.root, None, &name_of);
    let languages: Vec<&Language> = all.iter().map(|(n, _, _)| &n.language).collect();
    let mut views = vec![&mut proto];
    views.extend(nodes.iter_mut().map(|n| &mut n.language));
    language_view::choose_trees(&languages, &mut views);
    let apparatus = apparatus_view::build(record, &name_of);
    let sections: Vec<Section<'_>> = nodes
        .iter()
        .map(|n| Section {
            key: &n.key,
            history: &n.history,
            notes: &n.notes,
        })
        .collect();
    let index = index_view::build(record, &sections, &apparatus);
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
        scripts: writing_view::scripts(record, &every),
        apparatus,
        index,
    }
}
