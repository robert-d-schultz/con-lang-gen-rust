//! Naming the languages and the regions, once the whole family exists, so
//! that no two names are alike.

use std::collections::BTreeSet;

use crate::data::Catalogue;
use crate::record::{Language, LanguageNode};
use crate::tree::NamingData;
use crate::world::World;

/// Roman numerals for telling apart languages that would share a name.
fn roman(n: usize) -> String {
    const NUMERALS: [&str; 9] = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    NUMERALS
        .get(n.wrapping_sub(2))
        .map_or_else(|| n.to_string(), |s| (*s).to_owned())
}

/// The Levenshtein distance between two strings, by character, ignoring
/// case.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().flat_map(char::to_lowercase).collect();
    let b: Vec<char> = b.chars().flat_map(char::to_lowercase).collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitute = diagonal + usize::from(ca != cb);
            diagonal = row[j + 1];
            row[j + 1] = substitute.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    row[b.len()]
}

/// A name in `lang` unlike every name in `taken`: its own word for the first
/// of `concepts` that gives one, or failing that the first such
/// word with a numeral.
fn name_for<'a>(
    concepts: impl Iterator<Item = &'a str>,
    min_distance: usize,
    lang: &Language,
    taken: &BTreeSet<String>,
) -> String {
    let names: Vec<String> = concepts
        .filter_map(|c| lang.lexicon.for_concept(c))
        .map(|l| lang.orthography.spell_name(&l.form))
        .collect();
    let unlike = |n: &String| taken.iter().all(|t| edit_distance(n, t) >= min_distance);
    if let Some(n) = names.iter().find(|n| unlike(n)) {
        return n.clone();
    }
    let base = names
        .first()
        .cloned()
        .unwrap_or_else(|| "Language".to_owned());
    (2..)
        .map(|k| format!("{base} {}", roman(k)))
        .find(|n| !taken.contains(n))
        .unwrap_or(base)
}

/// Names every language, parent before children, so that no two names
/// are alike.
fn name_languages(naming: &NamingData, node: &mut LanguageNode, taken: &mut BTreeSet<String>) {
    let concepts = naming.concepts.iter().map(String::as_str);
    let name = name_for(concepts, naming.min_distance, &node.language, taken);
    taken.insert(name.clone());
    node.language.name = name;
    for c in &mut node.children {
        name_languages(naming, c, taken);
    }
}

/// Names each region that was ever a home by a word of the first people to
/// live there, unlike every name in `taken`.
fn name_regions(
    cat: &Catalogue,
    world: &mut World,
    root: &LanguageNode,
    taken: &mut BTreeSet<String>,
) {
    // A people came when its branch began, the first of them always there.
    // Of those that came at once, the ones higher in the tree go first: an id
    // has a letter for each branch above it.
    let came = |n: &LanguageNode| n.history.as_ref().map_or(u32::MAX, |h| h.start_bp);
    let mut nodes = root.nodes();
    nodes.sort_by_key(|n| (std::cmp::Reverse(came(n)), n.id.len()));
    for n in nodes {
        let Some(home) = world.people(&n.id).map(|p| p.home) else {
            continue;
        };
        let Some(region) = world.regions.get_mut(home.0) else {
            continue;
        };
        if region.name.is_some() {
            continue;
        }
        let Some(land) = cat.world.terrains.get(&region.terrain) else {
            continue;
        };
        let concepts = land.names.iter().map(|c| c.0.as_str());
        let min = cat.family.naming.min_distance;
        let name = name_for(concepts, min, &n.language, taken);
        taken.insert(name.clone());
        region.name = Some(name);
    }
}

/// Names the languages, and then the regions they lived in.
pub(crate) fn name_all(cat: &Catalogue, root: &mut LanguageNode, world: &mut World) {
    let mut taken = BTreeSet::new();
    name_languages(&cat.family.naming, root, &mut taken);
    name_regions(cat, world, root, &mut taken);
}

#[cfg(test)]
mod tests {
    use super::edit_distance;

    #[test]
    fn edit_distance_counts_insertions_deletions_and_changes() {
        assert_eq!(edit_distance("kitten", "sitting"), 3);
        assert_eq!(edit_distance("", "abc"), 3);
        assert_eq!(edit_distance("Piémp", "piémp"), 0);
        assert_eq!(edit_distance("Piémpun", "Piémpyn"), 1);
    }
}
