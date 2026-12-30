//! The shape and dates of the family tree, `data/family.toml`.
//!
//! The tree is drawn directly, and the world (`crate::world`) then gives
//! its splits their reasons and places:
//! the proto-language splits, and living languages keep splitting until the
//! family has the number of living languages drawn for it, no deeper than
//! the depth drawn for it (when every leaf is that deep, a split widens by
//! one daughter instead). Each split is dated at an even share of the time
//! left along its lineage, with some jitter, so the generations fall
//! roughly into eras. Extinct languages are then added as side branches of
//! ancestors, each ending at the date of the texts it is known from. Some of
//! them split off on the way to a living language instead, which makes a new
//! ancestor of which that language is the only survivor, as Modern Greek is
//! of Ancient Greek.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::rng::{Probability, Stream};
use crate::world::Terrain;

/// A choice of how many daughters a split gives, with its weight.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitWeight {
    pub daughters: u32,
    pub weight: u32,
}

/// A choice of how many extinct languages the family has, with its weight.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountWeight {
    pub count: u32,
    pub weight: u32,
}

/// `[tree]`: the shape and dates of the tree.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreeData {
    pub proto_age_min: u32,
    pub proto_age_max: u32,
    pub depth_min: u32,
    pub depth_max: u32,
    pub living_min: u32,
    pub living_mode: u32,
    pub living_max: u32,
    pub splits: Vec<SplitWeight>,
    pub extinct: Vec<CountWeight>,
    pub min_extinct_bp: u32,
    /// How often an extinct language makes an ancestor of its own on the way to
    /// a living one, where there is room for it.
    pub sole_survivor: Probability,
    pub jitter_percent: u32,
    pub min_branch_years: u32,
}

/// `[naming]`: how languages are named.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamingData {
    /// Concepts whose word may name a language, in order of preference.
    pub concepts: Vec<ConceptId>,
    /// The fewest edits that must separate two names.
    pub min_distance: usize,
    /// The fewest letters of a name, if there is a choice.
    pub min_letters: usize,
    /// Names of real languages and peoples, which none of the book's may be
    /// taken for.
    #[serde(default)]
    pub real: Vec<String>,
}

/// `[place_names]`: how lands are named.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceNameData {
    /// How often the name says what the land is like.
    pub described: Probability,
    pub modifiers: Vec<ConceptId>,
}

/// `[ancestor_names]`: how the ancestors of branches are named.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AncestorNameData {
    /// The age from which the older stage of a living language is "Ancient"
    /// and not "Old".
    pub ancient_years: u32,
    /// The weights of the ways to name one with several living descendants.
    pub realm: u32,
    pub settlers: u32,
    pub land: u32,
    pub blend: u32,
    pub combined: u32,
    /// What makes the name of a place that of a language.
    pub after_a: String,
    pub after_vowel: String,
    pub after_consonant: String,
    /// Words for "language", in order of preference.
    pub tongues: Vec<ConceptId>,
    /// The fewest letters of a blend.
    pub blend_letters: usize,
    /// The most syllables of a combining form.
    pub combining_syllables: usize,
    /// Words for each kind of land, in order of preference.
    pub lands: BTreeMap<Terrain, Vec<ConceptId>>,
}

/// `[personal_names]`: what people are called.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PersonalNameData {
    /// How many names are given for a language.
    pub count: usize,
    /// How often a name has no modifier.
    pub simple: Probability,
    /// How likely a name is to go out of fashion within a thousand years.
    pub lost_per_millennium: Probability,
    pub modifiers: Vec<ConceptId>,
    pub heads: Vec<ConceptId>,
}

/// `[realm_names]`: what states that rule others are called.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RealmNameData {
    pub heads: Vec<ConceptId>,
    pub modifiers: Vec<ConceptId>,
}

/// `data/family.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyData {
    pub tree: TreeData,
    pub naming: NamingData,
    pub ancestor_names: AncestorNameData,
    pub place_names: PlaceNameData,
    pub realm_names: RealmNameData,
    pub personal_names: PersonalNameData,
}

impl FamilyData {
    /// Checks the numbers are usable.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let t = &self.tree;
        if t.proto_age_min > t.proto_age_max
            || t.depth_min == 0
            || t.depth_min > t.depth_max
            || t.living_min < 2
            || t.living_min > t.living_max
            || t.min_branch_years == 0
        {
            return Err("bad [tree] ranges".to_owned());
        }
        if t.splits.iter().any(|s| s.daughters < 2) || t.splits.iter().all(|s| s.weight == 0) {
            return Err("[tree] splits need two or more daughters and a weight".to_owned());
        }
        // Every lineage needs room for its splits.
        if u64::from(t.proto_age_min) < u64::from(t.depth_max + 1) * u64::from(t.min_branch_years) {
            return Err("[tree] proto_age_min is too short for depth_max".to_owned());
        }
        if self.naming.concepts.is_empty() {
            return Err("[naming] needs at least one concept".to_owned());
        }
        let (places, people) = (&self.place_names, &self.personal_names);
        let named = self.naming.concepts.iter().chain(&places.modifiers);
        let named = named.chain(&people.modifiers).chain(&people.heads);
        let ancestors = &self.ancestor_names;
        let named = named.chain(&ancestors.tongues);
        let named = named.chain(ancestors.lands.values().flatten());
        let realms = &self.realm_names;
        let mut named = named.chain(&realms.heads).chain(&realms.modifiers);
        if let Some(c) = named.find(|c| lexicon.concept(c).is_none()) {
            return Err(format!("names use the unknown concept {}", c.0));
        }
        Ok(())
    }
}

/// A node of the drawn tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shape {
    /// `proto` for the root; otherwise the parent's id (empty for the
    /// root's children) followed by a letter for the child's place.
    pub id: String,
    /// When the language was spoken: the date of its split for an
    /// ancestor, the date of its texts for an extinct language, 0 for a
    /// living one. In years before the present.
    pub date_bp: u32,
    pub children: Vec<Shape>,
}

impl Shape {
    /// Every node, parent before children.
    #[must_use]
    pub fn nodes(&self) -> Vec<&Self> {
        let mut out = vec![self];
        for c in &self.children {
            out.extend(c.nodes());
        }
        out
    }
}

struct Node {
    parent: Option<usize>,
    depth: u32,
    children: Vec<usize>,
    date: u32,
}

fn round_100(years: u32) -> u32 {
    (years + 50) / 100 * 100
}

fn daughters(data: &TreeData, rng: &mut Stream, room: usize) -> usize {
    let k = rng
        .choose_weighted(&data.splits, |s| s.weight)
        .map_or(2, |s| s.daughters);
    usize::try_from(k).unwrap_or(2).min(room).max(2)
}

fn split(nodes: &mut Vec<Node>, at: usize, k: usize) {
    let depth = nodes[at].depth + 1;
    for _ in 0..k {
        let id = nodes.len();
        nodes.push(Node {
            parent: Some(at),
            depth,
            children: Vec::new(),
            date: 0,
        });
        nodes[at].children.push(id);
    }
}

/// The number of splits from a node down to its deepest leaf.
fn height(nodes: &[Node], at: usize) -> u32 {
    nodes[at]
        .children
        .iter()
        .map(|&c| height(nodes, c) + 1)
        .max()
        .unwrap_or(0)
}

fn letter(i: usize) -> char {
    // At most 26 daughters per node: far more than any split draws.
    char::from(b'a' + u8::try_from(i % 26).unwrap_or(0))
}

fn to_shape(nodes: &[Node], at: usize, id: String) -> Shape {
    let prefix = if at == 0 { String::new() } else { id.clone() };
    Shape {
        children: nodes[at]
            .children
            .iter()
            .enumerate()
            .map(|(i, &c)| to_shape(nodes, c, format!("{prefix}{}", letter(i))))
            .collect(),
        id,
        date_bp: nodes[at].date,
    }
}

/// The date of an ancestor with `h` splits on the longest way from it to the
/// present, that one included: an even share of the time that was left at its
/// `parent`'s date, moved by the jitter.
fn split_date(data: &TreeData, parent: u32, h: u32, rng: &mut Stream) -> u32 {
    let gap = parent / (h + 1);
    let jitter = gap * data.jitter_percent / 100;
    (parent - gap + rng.range_inclusive(0, 2 * jitter)).saturating_sub(jitter)
}

/// Puts an ancestor halfway to a living language, with that as its only
/// daughter so far, and returns it. `None` if no branch has room for one that
/// can have an extinct daughter too.
fn part_from_survivor(
    nodes: &mut Vec<Node>,
    data: &TreeData,
    depth_max: u32,
    rng: &mut Stream,
) -> Option<usize> {
    let min = data.min_branch_years;
    let earliest = data.min_extinct_bp + min;
    let parent = |n: &Node| n.parent.map(|p| nodes[p].date);
    let room = |n: &Node| {
        let old = parent(n).is_some_and(|date| date >= earliest + min);
        n.children.is_empty() && n.date == 0 && n.depth < depth_max && old
    };
    let open: Vec<usize> = (0..nodes.len()).filter(|&i| room(&nodes[i])).collect();
    let at = *rng.choose(&open)?;
    let parent = parent(&nodes[at])?;
    let date = round_100(split_date(data, parent, 1, rng));
    split(nodes, at, 1);
    nodes[at].date = date.clamp(earliest, parent - min);
    Some(at)
}

/// Draws the family tree.
#[must_use]
pub fn draw(data: &TreeData, rng: &mut Stream) -> Shape {
    let age = rng.range_inclusive(data.proto_age_min / 100, data.proto_age_max / 100) * 100;
    let depth_max = rng.range_inclusive(data.depth_min, data.depth_max);
    let living =
        usize::try_from(rng.triangular(data.living_min, data.living_mode, data.living_max))
            .unwrap_or(2);

    let mut nodes = vec![Node {
        parent: None,
        depth: 0,
        children: Vec::new(),
        date: age,
    }];
    let k = daughters(data, rng, living);
    split(&mut nodes, 0, k);
    let mut leaves = k;
    while leaves < living {
        let open: Vec<usize> = (0..nodes.len())
            .filter(|&i| nodes[i].children.is_empty() && nodes[i].depth < depth_max)
            .collect();
        if let Some(&at) = rng.choose(&open) {
            let k = daughters(data, rng, living - leaves + 1);
            split(&mut nodes, at, k);
            leaves += k - 1;
        } else {
            // Every leaf is as deep as it may be: widen a split instead.
            let ancestors: Vec<usize> = (0..nodes.len())
                .filter(|&i| !nodes[i].children.is_empty())
                .collect();
            let Some(&at) = rng.choose(&ancestors) else {
                break;
            };
            split(&mut nodes, at, 1);
            leaves += 1;
        }
    }

    // Dates, top down: each ancestor splits at an even share of the time
    // left along its lineage, moved by the jitter, and leaves every branch
    // at least the minimum length.
    let min = data.min_branch_years;
    for at in 1..nodes.len() {
        if nodes[at].children.is_empty() {
            continue;
        }
        let parent = nodes[at].parent.map_or(age, |p| nodes[p].date);
        let h = height(&nodes, at);
        let moved = split_date(data, parent, h, rng);
        let latest = parent.saturating_sub(min);
        let earliest = h * min;
        nodes[at].date = round_100(moved).clamp(earliest.min(latest), latest);
    }

    // Extinct side branches, some of them of new ancestors.
    let count = rng
        .choose_weighted(&data.extinct, |c| c.weight)
        .map_or(0, |c| c.count);
    for _ in 0..count {
        let made = if rng.chance(data.sole_survivor) {
            part_from_survivor(&mut nodes, data, depth_max, rng)
        } else {
            None
        };
        let ancestors: Vec<usize> = (0..nodes.len())
            .filter(|&i| !nodes[i].children.is_empty())
            .collect();
        let Some(at) = made.or_else(|| rng.choose(&ancestors).copied()) else {
            break;
        };
        let hi = nodes[at].date.saturating_sub(min);
        if hi < data.min_extinct_bp {
            continue;
        }
        let date = round_100(rng.range_inclusive(data.min_extinct_bp, hi)).min(hi / 100 * 100);
        let id = nodes.len();
        nodes.push(Node {
            parent: Some(at),
            depth: nodes[at].depth + 1,
            children: Vec::new(),
            date: date.max(data.min_extinct_bp),
        });
        let place = rng.index(nodes[at].children.len() + 1);
        nodes[at].children.insert(place, id);
    }

    to_shape(&nodes, 0, "proto".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    fn trees(n: u64) -> Vec<Shape> {
        let cat = Catalogue::load_default().expect("data loads");
        (0..n)
            .map(|s| draw(&cat.family.tree, &mut Stream::new(Seed(s), "tree")))
            .collect()
    }

    fn depth_of_living(s: &Shape, d: u32, out: &mut Vec<u32>) {
        if s.children.is_empty() && s.date_bp == 0 {
            out.push(d);
        }
        for c in &s.children {
            depth_of_living(c, d + 1, out);
        }
    }

    #[test]
    fn trees_have_the_drawn_size_and_depth() {
        let cat = Catalogue::load_default().expect("data loads");
        let t = &cat.family.tree;
        for (seed, tree) in trees(500).iter().enumerate() {
            let mut depths = Vec::new();
            depth_of_living(tree, 0, &mut depths);
            let living = u32::try_from(depths.len()).expect("small");
            assert!(
                (t.living_min..=t.living_max).contains(&living),
                "seed {seed}: {living} living"
            );
            let deepest = depths.iter().copied().max().unwrap_or(0);
            assert!(
                (t.depth_min..=t.depth_max).contains(&deepest),
                "seed {seed}: depth {deepest}"
            );
        }
    }

    #[test]
    fn dates_fall_along_every_lineage() {
        let cat = Catalogue::load_default().expect("data loads");
        let min = cat.family.tree.min_branch_years;
        fn check(s: &Shape, min: u32, seed: usize) {
            assert_eq!(s.date_bp % 100, 0, "seed {seed}: {} at {}", s.id, s.date_bp);
            for c in &s.children {
                assert!(
                    s.date_bp >= c.date_bp + min,
                    "seed {seed}: {} at {} has {} at {}",
                    s.id,
                    s.date_bp,
                    c.id,
                    c.date_bp
                );
                check(c, min, seed);
            }
        }
        for (seed, tree) in trees(500).iter().enumerate() {
            check(tree, min, seed);
        }
    }

    /// Some ancestors have one living descendant and extinct ones beside it,
    /// both older and younger than a thousand years.
    #[test]
    fn some_languages_are_the_only_survivors_of_an_ancestor() {
        let mut families = 0;
        let mut dates = Vec::new();
        for (seed, tree) in trees(500).iter().enumerate() {
            let before = dates.len();
            for n in tree.nodes().into_iter().filter(|n| !n.children.is_empty()) {
                assert!(n.children.len() > 1, "seed {seed}: {}", n.id);
                let mut living = Vec::new();
                depth_of_living(n, 0, &mut living);
                assert!(!living.is_empty(), "seed {seed}: {}", n.id);
                if living.len() == 1 {
                    dates.push(n.date_bp);
                }
            }
            families += usize::from(dates.len() > before);
        }
        assert!((100..=250).contains(&families), "{families} of 500");
        let old = dates.iter().filter(|d| **d < 1000).count();
        assert!(
            old * 10 > dates.len() && old < dates.len(),
            "{old} of {}",
            dates.len()
        );
    }

    #[test]
    fn ids_are_unique_and_name_the_path() {
        for tree in trees(200) {
            let nodes = tree.nodes();
            let ids: std::collections::BTreeSet<&str> =
                nodes.iter().map(|n| n.id.as_str()).collect();
            assert_eq!(ids.len(), nodes.len());
            for n in &nodes {
                for c in &n.children {
                    let prefix = if n.id == "proto" { "" } else { n.id.as_str() };
                    assert!(c.id.starts_with(prefix) && c.id.len() == prefix.len() + 1);
                }
            }
        }
    }

    /// The number of living languages follows the triangular draw, so the
    /// mode is the most common outcome.
    #[test]
    fn living_counts_peak_at_the_mode() {
        let cat = Catalogue::load_default().expect("data loads");
        let mut counts = std::collections::BTreeMap::new();
        for tree in trees(2000) {
            let mut depths = Vec::new();
            depth_of_living(&tree, 0, &mut depths);
            *counts.entry(depths.len()).or_insert(0u32) += 1;
        }
        let mode = usize::try_from(cat.family.tree.living_mode).expect("small");
        let top = counts.iter().max_by_key(|(_, n)| **n).map(|(k, _)| *k);
        assert_eq!(top, Some(mode), "{counts:?}");
    }
}
