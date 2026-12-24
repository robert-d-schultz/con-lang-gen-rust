//! Naming the languages, the regions and the people, once the whole family exists, so
//! that no two names are alike.

use std::collections::BTreeSet;

use crate::data::Catalogue;
use crate::edit::edit_distance;
use crate::lexicon::Lexicon;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::formation::{self, Parts};
use crate::lexicon::forms::FormMaker;
use crate::phonology::orthography::Orthography;
use crate::phonology::word::Word;
use crate::record::{Language, LanguageNode, OutsideLanguage, PersonalName};
use crate::rng::{Seed, Stream};
use crate::tree::NamingData;
use crate::world::World;

/// Roman numerals for telling apart languages that would share a name.
fn roman(n: usize) -> String {
    const NUMERALS: [&str; 9] = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    NUMERALS
        .get(n.wrapping_sub(2))
        .map_or_else(|| n.to_string(), |s| (*s).to_owned())
}

/// How unlike two names are, by letter. Capitals make no difference.
fn distance(a: &str, b: &str) -> usize {
    let letters = |s: &str| -> Vec<char> { s.chars().flat_map(char::to_lowercase).collect() };
    edit_distance(&letters(a), &letters(b))
}

/// A name unlike every name in `taken`, with its meaning: a language's own
/// word for the first of `concepts` that gives one, or failing that the first
/// such word with a numeral.
fn name_for<'a>(
    concepts: impl Iterator<Item = &'a ConceptId>,
    min_distance: usize,
    (lexicon, orthography): (&Lexicon, &Orthography),
    taken: &BTreeSet<String>,
) -> (String, Vec<ConceptId>) {
    let names: Vec<(String, Vec<ConceptId>)> = concepts
        .filter_map(|c| Some((c, lexicon.for_concept(&c.0)?)))
        .map(|(c, l)| (orthography.spell_name(&l.form), vec![c.clone()]))
        .collect();
    let unlike = |n: &String| taken.iter().all(|t| distance(n, t) >= min_distance);
    if let Some(n) = names.iter().find(|(n, _)| unlike(n)) {
        return n.clone();
    }
    let first = names.first().cloned();
    let (base, meaning) = first.unwrap_or_else(|| ("Language".to_owned(), Vec::new()));
    let numbered = (2..)
        .map(|k| format!("{base} {}", roman(k)))
        .find(|n| !taken.contains(n));
    (numbered.unwrap_or(base), meaning)
}

/// Names every language, parent before children, so that no two names
/// are alike.
fn name_languages(naming: &NamingData, node: &mut LanguageNode, taken: &mut BTreeSet<String>) {
    let own = (&node.language.lexicon, &node.language.orthography);
    let (name, _) = name_for(naming.concepts.iter(), naming.min_distance, own, taken);
    taken.insert(name.clone());
    node.language.name = name;
    for c in &mut node.children {
        name_languages(naming, c, taken);
    }
}

/// A word of `lang` made of a modifier and a head, as it makes compounds.
fn compound(
    cat: &Catalogue,
    lang: &Language,
    modifier: &ConceptId,
    head: &ConceptId,
) -> Option<Word> {
    let word = |c: &ConceptId| lang.lexicon.for_concept(&c.0).map(|l| l.id);
    let (modifier, head) = (word(modifier)?, word(head)?);
    if modifier == head {
        return None;
    }
    let head_last = lang.formation.head_last;
    let (first, second) = if head_last {
        (modifier, head)
    } else {
        (head, modifier)
    };
    let parts = Parts::Compound {
        first,
        second,
        head_last,
    };
    let maker = FormMaker::of(cat, lang);
    let word = formation::compose(&maker, &lang.formation, &lang.lexicon, parts)?;
    (word.len() <= cat.formation.longest).then_some(word)
}

/// Names each region that was ever a home by the words of the first people to
/// live there, unlike every name in `taken`.
fn name_regions(
    seed: Seed,
    cat: &Catalogue,
    world: &mut World,
    root: &LanguageNode,
    taken: &mut BTreeSet<String>,
) {
    let data = &cat.family.place_names;
    let min = cat.family.naming.min_distance;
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
        let lang = &n.language;
        let mut rng = Stream::derive(seed, "names/places", &n.id);
        let mut described: Vec<[&ConceptId; 2]> = Vec::new();
        if rng.chance(data.described) {
            let modifiers = data.modifiers.iter();
            described.extend(modifiers.flat_map(|m| land.names.iter().map(move |h| [m, h])));
            rng.shuffle(&mut described);
        }
        let unlike = |n: &String| taken.iter().all(|t| distance(n, t) >= min);
        let mut found = described.into_iter().filter_map(|[m, h]| {
            let name = lang.orthography.spell_name(&compound(cat, lang, m, h)?);
            unlike(&name).then(|| (name, vec![m.clone(), h.clone()]))
        });
        let (name, meaning) = found.next().unwrap_or_else(|| {
            let concepts = land.names.iter();
            name_for(concepts, min, (&lang.lexicon, &lang.orthography), taken)
        });
        taken.insert(name.clone());
        region.name = Some(name);
        region.meaning = meaning;
        region.named_in = Some(n.id.clone());
    }
}

/// The names people bear, each language keeping most of its parent's and
/// saying them in its own words.
fn name_people(seed: Seed, cat: &Catalogue, node: &mut LanguageNode, parent: &[Vec<ConceptId>]) {
    let data = &cat.family.personal_names;
    let mut rng = Stream::derive(seed, "names/people", &node.id);
    let lang = &node.language;
    let years = (node.history.as_ref()).map_or(0, |h| h.start_bp.saturating_sub(h.end_bp));
    let say = |meaning: &[ConceptId]| match meaning {
        [m, h] => compound(cat, lang, m, h),
        [h] => Some(lang.lexicon.for_concept(&h.0)?.form.clone()),
        _ => None,
    };
    let mut names: Vec<PersonalName> = Vec::new();
    let mut add = |meaning: Vec<ConceptId>, inherited: bool| {
        let Some(form) = say(&meaning) else { return };
        let name = lang.orthography.spell_name(&form);
        if names.iter().all(|n| n.name != name && n.meaning != meaning) {
            names.push(PersonalName {
                meaning,
                form,
                name,
                inherited,
            });
        }
    };
    for meaning in parent {
        let lost = data.lost_per_millennium;
        if !rng.chance(lost.scaled(u64::from(years), 1000)) {
            add(meaning.clone(), true);
        }
    }
    // A language may lack the words for some, or say two alike.
    for _ in 0..data.count * 4 {
        let modifier = rng.choose(&data.modifiers);
        let head = rng.choose(&data.heads);
        let simple = rng.chance(data.simple);
        let modifier = modifier.filter(|_| !simple);
        add(modifier.into_iter().chain(head).cloned().collect(), false);
    }
    names.truncate(data.count);
    let meanings: Vec<Vec<ConceptId>> = names.iter().map(|n| n.meaning.clone()).collect();
    node.language.personal_names = names;
    for c in &mut node.children {
        name_people(seed, cat, c, &meanings);
    }
}

/// Names the languages, those of the family first, then the regions they
/// lived in, and last their speakers. The land of another people has its own
/// name for it.
pub(crate) fn name_all(
    seed: Seed,
    cat: &Catalogue,
    root: &mut LanguageNode,
    outsiders: &mut [OutsideLanguage],
    world: &mut World,
) {
    let mut taken = BTreeSet::new();
    let naming = &cat.family.naming;
    name_languages(naming, root, &mut taken);
    for l in outsiders.iter_mut() {
        let own = (&l.lexicon, &l.orthography);
        l.name = name_for(naming.concepts.iter(), naming.min_distance, own, &taken).0;
        taken.insert(l.name.clone());
    }
    name_regions(seed, cat, world, root, &mut taken);
    for l in outsiders.iter() {
        let home = world.people(&l.id).map(|p| p.home);
        let Some(region) = home.and_then(|h| world.regions.get_mut(h.0)) else {
            continue;
        };
        let land = cat.world.terrains.get(&region.terrain);
        let concepts = land.into_iter().flat_map(|t| &t.names);
        let own = (&l.lexicon, &l.orthography);
        let (name, meaning) = name_for(concepts, naming.min_distance, own, &taken);
        taken.insert(name.clone());
        region.name = Some(name);
        region.meaning = meaning;
        region.named_in = Some(l.id.clone());
    }
    name_people(seed, cat, root, &[]);
}

#[cfg(test)]
mod tests {
    use super::distance;

    #[test]
    fn names_differ_by_letters_but_not_by_capitals() {
        assert_eq!(distance("Piémp", "piémp"), 0);
        assert_eq!(distance("Piémpun", "Piémpyn"), 1);
    }
}
