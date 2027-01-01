//! The view model: the record's facts arranged for the templates. This is
//! the whole pamphlet; its parts have modules of their own. Arrangement
//! only; every linguistic fact comes from the record.

use conlang_engine::lexicon::catalogue::AffixUse;
use conlang_engine::names::NameSource;
use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use serde::Serialize;

use crate::apparatus_view::{self, ApparatusView, BranchNotes};
use crate::comparative::{self, ComparativeView};
use crate::finder_view::{self, FinderEntry};
use crate::history_view::{self, HistoryView, VocabularyView};
use crate::index_view::{self, IndexView, Section};
use crate::language_view::{self, LanguageView, PersonalNameView, native_script};
use crate::realm_view::{self, Rules};
use crate::romanization_view::{self, RomanizationView};
use crate::sentence_view::{self, SentenceView};
use crate::settlement_view::era_at;
use crate::shared::{Status, affix_form, display_name, glosses, meaning};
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
    /// Whether anything written in it is known.
    pub written: bool,
    /// The daughters' printed names, for an ancestor.
    pub daughters: Vec<String>,
    pub language: LanguageView,
    pub history: HistoryView,
    /// The states that its speakers founded or were ruled by.
    pub rules: Rules,
    pub vocabulary: VocabularyView,
    /// The works on it and the arguments about it.
    pub notes: BranchNotes,
}

/// The kinds of evidence that a language can be known from, best first. They
/// divide the book.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    /// Its speakers.
    Speech,
    /// What was written in it.
    Writing,
    /// Only the languages that came from it.
    Descendants,
}

impl Evidence {
    fn of(node: &LanguageNode) -> Self {
        match Status::of(node) {
            Status::Living => Self::Speech,
            Status::Extinct => Self::Writing,
            Status::Ancestor if node.language.writing.is_some() => Self::Writing,
            Status::Ancestor | Status::Proto => Self::Descendants,
        }
    }
}

/// A part of the book: languages known in the same way and, if that is from
/// writing, in the same era.
#[derive(Debug, Serialize)]
pub struct PartView {
    pub evidence: Evidence,
    /// The era of the languages, if they are known from writing.
    pub era: Option<String>,
    /// Its languages, without the proto-language, which ends the last part.
    pub nodes: Vec<NodeView>,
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

/// What the languages that others are descended from are named after.
#[derive(Debug, Serialize)]
pub struct NamingView {
    /// The meaning of the proto-language's word that names the family.
    pub family: Option<String>,
    /// The ancestors of branches.
    pub ancestors: Vec<AncestorName>,
}

/// Where the name of the ancestor of a branch comes from.
#[derive(Debug, Serialize)]
pub struct AncestorName {
    pub name: String,
    /// `word`, `land`, `realm`, `settlers`, `blend`, `combined` or `stage`, as in
    /// `NameSource`.
    pub after: &'static str,
    /// What it is named after: a land, a realm, one language or two; for a
    /// word, what it means.
    pub of: Vec<String>,
    /// The suffix of a combining form.
    pub suffix: Option<String>,
    /// The language in which the name is the genitive of that of the land or
    /// realm. `None` if it is English.
    pub genitive_in: Option<String>,
    /// How old the language is.
    pub date_bp: u32,
}

impl AncestorName {
    fn of(record: &FamilyRecord, n: &LanguageNode) -> Option<Self> {
        let language = |id: &String| record.root.find(id).map(display_name);
        let (after, of) = match n.language.named_after.as_ref()? {
            NameSource::Word(c) => ("word", vec![glosses(record, std::slice::from_ref(c))]),
            NameSource::Settlers(words) => ("settlers", vec![meaning(record, words)]),
            NameSource::Land { land, .. } => {
                let land = record.world.region(*land)?.name()?;
                ("land", vec![land.to_owned()])
            }
            NameSource::Realm { .. } => {
                let realm = record.world.realm_of(&n.id)?;
                ("realm", vec![realm.name.clone()?])
            }
            NameSource::Blend(two) => ("blend", two.iter().filter_map(language).collect()),
            NameSource::Combined(two) => ("combined", two.iter().filter_map(language).collect()),
            NameSource::Stage { language: id } => ("stage", vec![language(id)?]),
        };
        let suffix = match n.language.named_after.as_ref()? {
            NameSource::Combined([maker, _]) => {
                let made = &record.root.find(maker)?.language.formation;
                Some(affix_form(&made.affix(AffixUse::Having)?.form))
            }
            _ => None,
        };
        let genitive_in = match n.language.named_after.as_ref()? {
            NameSource::Land { land, own: true } => {
                let named = record.world.region(*land)?.named.as_ref()?;
                language(&named.named_in)
            }
            NameSource::Realm { own: true } => Some(display_name(n)),
            _ => None,
        };
        Some(Self {
            name: display_name(n),
            after,
            of,
            suffix,
            genitive_in,
            date_bp: n.date_bp,
        })
    }
}

impl NamingView {
    fn of(record: &FamilyRecord) -> Self {
        let nodes = record.root.nodes().into_iter();
        let ancestors = nodes.filter(|n| Status::of(n) == Status::Ancestor);
        Self {
            family: match &record.root.language.named_after {
                Some(NameSource::Word(c)) => Some(glosses(record, std::slice::from_ref(c))),
                _ => None,
            },
            ancestors: ancestors
                .filter_map(|n| AncestorName::of(record, n))
                .collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct IntroView {
    pub proto_date: u32,
    pub living: Vec<String>,
    pub extinct: Vec<String>,
    /// The ancestors of the branches, and those of them that are known from
    /// writing.
    pub ancestors: usize,
    pub written_ancestors: Vec<String>,
    /// Where the names come from.
    pub naming: NamingView,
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
    pub romanization: RomanizationView,
    pub intro: IntroView,
    pub world: WorldView,
    pub proto: LanguageView,
    /// Every language below the proto-language, from the present back: each
    /// comes before the one it descends from.
    pub parts: Vec<PartView>,
    pub comparative: ComparativeView,
    pub text: TextView,
    pub finder: Vec<FinderEntry>,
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

impl View {
    /// Every language below the proto-language, in the order of the book.
    pub fn nodes(&self) -> impl Iterator<Item = &NodeView> {
        self.parts.iter().flat_map(|p| &p.nodes)
    }
}

/// The languages in the order of the book, from the present back to the
/// proto-language: the living ones, in the order of the tree, then those
/// known from writing and those only reconstructed, the latest first.
fn from_the_present<'a>(all: &[&'a LanguageNode]) -> Vec<&'a LanguageNode> {
    let mut out = all.to_vec();
    out.sort_by_key(|n| (Evidence::of(n) as u8, n.date_bp));
    out
}

/// The daughter that an ancestor is described by comparison with: the one
/// that builds its sentences most like it.
fn nearest_daughter(node: &LanguageNode) -> Option<&LanguageNode> {
    let unlike =
        |d: &&LanguageNode| sentence_view::examples(&node.language, Some(&d.language), None).len();
    node.children.iter().min_by_key(unlike)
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

/// The parallel text in the attested languages and the proto-language, in
/// the order of `all`.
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
                    .and_then(|p| record.world.region(p.home)?.name())
                    .unwrap_or_default()
                    .to_owned(),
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

    let every: Vec<&LanguageNode> = all.iter().map(|(n, _, _)| *n).collect();
    let book = from_the_present(&every);
    let mut nodes: Vec<NodeView> = book
        .iter()
        .filter_map(|&node| {
            let parent = all.iter().find(|(n, _, _)| n.id == node.id)?.1?;
            let history = node.history.as_ref()?;
            let status = Status::of(node);
            Some(NodeView {
                key: node.id.clone(),
                name: display_name(node),
                status: status.label().to_owned(),
                date_bp: node.date_bp,
                parent: display_name(parent),
                parent_key: parent.id.clone(),
                written: node.language.writing.is_some(),
                daughters: names(&node.children),
                language: language_view::build(
                    record,
                    node,
                    Some(parent),
                    nearest_daughter(node),
                    &name_of,
                ),
                history: history_view::build(record, &parent.language, node, history, &name_of),
                rules: realm_view::rules(record, node, &name_of),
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
        written_ancestors: all
            .iter()
            .filter(|(n, _, _)| {
                Status::of(n) == Status::Ancestor && Evidence::of(n) == Evidence::Writing
            })
            .map(|(n, _, _)| display_name(n))
            .collect(),
        naming: NamingView::of(record),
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

    let mut proto = language_view::build(record, &record.root, None, None, &name_of);
    let languages: Vec<&Language> = book.iter().map(|n| &n.language).collect();
    let mut views: Vec<&mut LanguageView> = nodes.iter_mut().map(|n| &mut n.language).collect();
    views.push(&mut proto);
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
    let index = index_view::build(record, &book, &sections, &apparatus);
    let mut parts: Vec<PartView> = Vec::new();
    // The proto-language comes last, and has no view among `nodes`.
    let mut views = nodes.into_iter();
    for node in &book {
        let evidence = Evidence::of(node);
        let written = evidence == Evidence::Writing;
        let era = written.then(|| era_at(&record.world, node.date_bp));
        let same = |p: &&mut PartView| p.evidence == evidence && p.era == era;
        if let Some(part) = parts.last_mut().filter(same) {
            part.nodes.extend(views.next());
        } else {
            let nodes = views.next().into_iter().collect();
            parts.push(PartView {
                evidence,
                era,
                nodes,
            });
        }
    }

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
        romanization: romanization_view::build(record),
        intro,
        world: world_view::build(record, &name_of),
        proto,
        parts,
        comparative: comparative::build(record),
        text: text_view(record, &book),
        finder: finder_view::build(record, &name_of),
        scripts: writing_view::scripts(record, &every),
        apparatus,
        index,
    }
}
