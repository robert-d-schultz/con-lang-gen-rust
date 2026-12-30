//! The family as it was grown: its languages in their tree, and those of its
//! neighbours. Every later stage reads it, and none changes it.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::history::History;
use crate::language::Language;

/// One thing for each of several languages, by node id.
pub type Each<T> = BTreeMap<String, T>;

// `L` is what is known of the language: the language by itself while the
// family is studied, and everything about it in the record.
/// A node of the family tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LanguageNode")]
pub struct Node<L = Language> {
    /// Stable identifier: `proto` for the root, and otherwise the path of
    /// letters from the root, such as `ab` for the second daughter of the
    /// root's first daughter.
    pub id: String,
    /// When the language was spoken, in years before the present: the date
    /// of its split into daughters for an ancestor, the date of the texts
    /// it is known from for an extinct language, 0 for a living one.
    pub date_bp: u32,
    pub language: L,
    /// How the language came from its parent; `None` for the root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    pub children: Vec<Node<L>>,
}

impl<L> Node<L> {
    /// This node and all below it, in tree order: a parent comes right
    /// before its first child, and each child before the next one's branch.
    #[must_use]
    pub fn nodes(&self) -> Vec<&Self> {
        let mut out = vec![self];
        for c in &self.children {
            out.extend(c.nodes());
        }
        out
    }

    /// The node with this id, at or below this one.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Self> {
        if self.id == id {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find(id))
    }

    /// The same tree with something else in the place of each language.
    #[must_use]
    pub fn map<M>(self, make: &mut impl FnMut(&str, L) -> M) -> Node<M> {
        let language = make(&self.id, self.language);
        let children = self.children.into_iter();
        Node {
            id: self.id,
            date_bp: self.date_bp,
            language,
            history: self.history,
            children: children.map(|c| c.map(make)).collect(),
        }
    }
}

/// A language of another family. It is not followed through time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outsider {
    /// `x1`, `x2` and so on, as in the world's peoples.
    pub id: String,
    pub language: Language,
}

/// The languages of a family, and of its neighbours.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Family {
    pub root: Node,
    pub outsiders: Vec<Outsider>,
}

impl Family {
    /// Every language, those of the family first, with its id.
    pub fn languages(&self) -> impl Iterator<Item = (&str, &Language)> {
        let own = self.root.nodes().into_iter();
        let own = own.map(|n| (n.id.as_str(), &n.language));
        own.chain(self.outsiders.iter().map(|l| (l.id.as_str(), &l.language)))
    }

    /// The language with this id, of the family or not.
    #[must_use]
    pub fn language(&self, id: &str) -> Option<&Language> {
        let own = self.root.find(id).map(|n| &n.language);
        own.or_else(|| {
            let outsider = self.outsiders.iter().find(|l| l.id == id);
            outsider.map(|l| &l.language)
        })
    }
}
