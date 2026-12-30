//! Naming the languages, the regions and the people, once the whole family exists, so
//! that no two names are alike.

use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::data::Catalogue;
use crate::edit::edit_distance;
use crate::lexicon::Lexicon;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::formation::{self, Parts};
use crate::lexicon::forms::FormMaker;
use crate::phonology::orthography::Orthography;
use crate::phonology::word::Word;
use crate::record::{Language, LanguageNode, NameSource, OutsideLanguage, PersonalName};
use crate::rng::{Seed, Stream};
use crate::tree::NamingData;
use crate::world::culture::Culture;
use crate::world::{Holder, PlaceName, RegionId, World};

/// Roman numerals for telling apart languages that would share a name.
fn roman(n: usize) -> String {
    const NUMERALS: [&str; 9] = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    NUMERALS
        .get(n.wrapping_sub(2))
        .map_or_else(|| n.to_string(), |s| (*s).to_owned())
}

/// The letters of a name without capitals and accents: a reader who sees
/// Pjẹ́npū̀ñ and Pjẹ́npų̈̄̀ in running text reads Pjenpun and Pjenpu.
fn letters(name: &str) -> Vec<char> {
    let bare = name.nfd().filter(|c| !is_combining_mark(*c));
    bare.flat_map(char::to_lowercase).collect()
}

/// Whether two names can be told apart: at least `min` letters must change to
/// turn one into the other, or all of them where the names are shorter.
fn unlike(a: &str, b: &str, min: usize) -> bool {
    let (a, b) = (letters(a), letters(b));
    edit_distance(&a, &b) >= min.min(a.len().max(b.len())).max(1)
}

/// Whether a reader would take a name for that of a real language: Tàmíl for
/// Tamil. One letter's difference is enough only in a short name.
fn is_real(name: &str, naming: &NamingData) -> bool {
    let min = |real: &str| if real.chars().count() < 5 { 1 } else { 2 };
    naming.real.iter().any(|r| !unlike(name, r, min(r)))
}

/// A name unlike every name in `taken`, with its meaning: a language's own
/// word for the first of `concepts` that gives one of enough letters, or else
/// a shorter one, or failing that the first such word with a numeral.
fn name_for<'a>(
    concepts: impl Iterator<Item = &'a ConceptId>,
    naming: &NamingData,
    (lexicon, orthography): (&Lexicon, &Orthography),
    taken: &BTreeSet<String>,
) -> (String, Vec<ConceptId>) {
    let names: Vec<(String, Vec<ConceptId>)> = concepts
        .filter_map(|c| Some((c, lexicon.for_concept(&c.0)?)))
        .map(|(c, l)| (orthography.spell_name(&l.form), vec![c.clone()]))
        .filter(|(n, _)| !is_real(n, naming))
        .collect();
    let unlike = |n: &String| taken.iter().all(|t| unlike(n, t, naming.min_distance));
    let long = |n: &String| letters(n).len() >= naming.min_letters;
    let mut free = names.iter().filter(|(n, _)| unlike(n)).peekable();
    let first = free.peek().copied();
    if let Some(n) = free.find(|(n, _)| long(n)).or(first) {
        return n.clone();
    }
    let first = names.first().cloned();
    let (base, meaning) = first.unwrap_or_else(|| ("Language".to_owned(), Vec::new()));
    let numbered = (2..)
        .map(|k| format!("{base} {}", roman(k)))
        .find(|n| !taken.contains(n));
    (numbered.unwrap_or(base), meaning)
}

/// Names a language by its own word.
fn name_by_word(naming: &NamingData, language: &mut Language, taken: &mut BTreeSet<String>) {
    let own = (&language.lexicon, &language.orthography);
    let (name, meaning) = name_for(naming.concepts.iter(), naming, own, taken);
    taken.insert(name.clone());
    language.name = name;
    language.named_after = meaning.into_iter().next().map(NameSource::Word);
}

/// Names the proto-language, whose word names the family, and the attested
/// languages, so that no two names are alike.
fn name_languages(naming: &NamingData, node: &mut LanguageNode, taken: &mut BTreeSet<String>) {
    if node.history.is_none() || node.children.is_empty() {
        name_by_word(naming, &mut node.language, taken);
    }
    for c in &mut node.children {
        name_languages(naming, c, taken);
    }
}

/// Names the ancestors of the branches. Nobody knows what their speakers
/// called them, so each has the name of the land where it was spoken. Where
/// an older language has that name already, it is named by its own word.
fn name_ancestors(
    naming: &NamingData,
    world: &World,
    node: &mut LanguageNode,
    (lands, taken): (&mut BTreeSet<RegionId>, &mut BTreeSet<String>),
) {
    if node.history.is_some() && !node.children.is_empty() {
        let home = world.people(&node.id).map(|p| p.home);
        let free = home.filter(|h| !lands.contains(h));
        let land = free.and_then(|h| Some((h, world.region(h)?.name()?.to_owned())));
        if let Some((home, name)) = land {
            lands.insert(home);
            node.language.name = name;
            node.language.named_after = Some(NameSource::Land(home));
        } else {
            name_by_word(naming, &mut node.language, taken);
        }
    }
    for c in &mut node.children {
        name_ancestors(naming, world, c, (&mut *lands, &mut *taken));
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

/// Names each region that the family ever held by the words of the first of
/// its peoples to live there, unlike every name in `taken`. Homes are named
/// before other lands.
fn name_regions(
    seed: Seed,
    cat: &Catalogue,
    world: &mut World,
    root: &LanguageNode,
    taken: &mut BTreeSet<String>,
) {
    let data = &cat.family.place_names;
    let min = cat.family.naming.min_distance;
    // Of peoples that came at once, the ones higher in the tree go first: an
    // id has a letter for each branch above it.
    let mut nodes = root.nodes();
    let came = |n: &LanguageNode| n.history.as_ref().map_or(u32::MAX, |h| h.start_bp);
    nodes.sort_by_key(|n| (std::cmp::Reverse(came(n)), n.id.len()));
    let homes = nodes
        .iter()
        .filter_map(|n| Some((*n, world.people(&n.id)?.home)));
    let others = world.holdings.iter().filter_map(|h| match &h.folk.who {
        Holder::Speakers { language } => Some((root.find(language)?, h.region)),
        _ => None,
    });
    let first = |r: RegionId| {
        let mut all = world.holdings.iter().filter(|h| h.region == r);
        all.find_map(|h| match &h.folk.who {
            Holder::Speakers { language } => Some(language.as_str()),
            _ => None,
        })
    };
    let settled: Vec<(&LanguageNode, RegionId)> = homes
        .chain(others)
        .filter(|(n, r)| first(*r) == Some(&n.id))
        .collect();
    for (n, home) in settled {
        let Some(region) = world.regions.get_mut(home.0) else {
            continue;
        };
        if region.named.is_some() {
            continue;
        }
        let Some(land) = cat.world.terrains.get(&region.terrain) else {
            continue;
        };
        let lang = &n.language;
        let mut rng = Stream::derive(seed, "names/places", &format!("{}/{}", n.id, home.0));
        let mut described: Vec<[&ConceptId; 2]> = Vec::new();
        if rng.chance(data.described) {
            let modifiers = data.modifiers.iter();
            described.extend(modifiers.flat_map(|m| land.names.iter().map(move |h| [m, h])));
            rng.shuffle(&mut described);
        }
        let unlike = |n: &String| taken.iter().all(|t| unlike(n, t, min));
        let mut found = described.into_iter().filter_map(|[m, h]| {
            let name = lang.orthography.spell_name(&compound(cat, lang, m, h)?);
            unlike(&name).then(|| (name, vec![m.clone(), h.clone()]))
        });
        let (name, meaning) = found.next().unwrap_or_else(|| {
            let concepts = land.names.iter();
            name_for(
                concepts,
                &cat.family.naming,
                (&lang.lexicon, &lang.orthography),
                taken,
            )
        });
        taken.insert(name.clone());
        region.named = Some(PlaceName {
            name,
            meaning,
            named_in: n.id.clone(),
        });
    }
}

/// Names the regions where no people of the family lived and none that it
/// knows by name: each has the name its nearest neighbours of the family gave
/// it, a plain word if one is left and a compound if not.
fn name_other_regions(
    cat: &Catalogue,
    world: &mut World,
    root: &LanguageNode,
    taken: &mut BTreeSet<String>,
) {
    let min = cat.family.naming.min_distance;
    for i in 0..world.regions.len() {
        if world.regions[i].named.is_some() {
            continue;
        }
        let ways = world.ways(&cat.world, RegionId(i));
        // The earliest of the nearest.
        let nearest = (world.peoples.iter()).min_by_key(|p| ways.get(&p.home).map(|w| w.0));
        let namer = nearest.and_then(|p| root.find(&p.language));
        let land = cat.world.terrains.get(&world.regions[i].terrain);
        let (Some(node), Some(land)) = (namer, land) else {
            continue;
        };
        let lang = &node.language;
        let unlike = |n: &String| taken.iter().all(|t| unlike(n, t, min));
        let plain = land.names.iter().filter_map(|c| {
            let word = &lang.lexicon.for_concept(&c.0)?.form;
            Some((lang.orthography.spell_name(word), vec![c.clone()]))
        });
        let modifiers = cat.family.place_names.modifiers.iter();
        let described = modifiers.flat_map(|m| land.names.iter().map(move |h| (m, h)));
        let described = described.filter_map(|(m, h)| {
            let name = lang.orthography.spell_name(&compound(cat, lang, m, h)?);
            Some((name, vec![m.clone(), h.clone()]))
        });
        let (name, meaning) = plain
            .chain(described)
            .find(|(n, _)| unlike(n))
            .unwrap_or_else(|| {
                let own = (&lang.lexicon, &lang.orthography);
                name_for(land.names.iter(), &cat.family.naming, own, taken)
            });
        taken.insert(name.clone());
        let region = &mut world.regions[i];
        region.named = Some(PlaceName {
            name,
            meaning,
            named_in: node.id.clone(),
        });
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

/// What the speakers of a language call a state, and what that means: two of
/// their words where it is a compound that their language would make, and one
/// where it is not or where how the language makes compounds is unknown.
/// `None` if the language is neither of the family nor a known one.
fn title(
    cat: &Catalogue,
    rng: &mut Stream,
    language: &str,
    (root, outsiders): (&LanguageNode, &[OutsideLanguage]),
    taken: &BTreeSet<String>,
) -> Option<(String, Vec<ConceptId>)> {
    let data = &cat.family.realm_names;
    let min = cat.family.naming.min_distance;
    let mut heads: Vec<&ConceptId> = data.heads.iter().collect();
    rng.shuffle(&mut heads);
    let node = root.find(language);
    let outsider = outsiders.iter().find(|l| l.id == language);
    let family = node.map(|n| (&n.language.lexicon, &n.language.orthography));
    let own = family.or(outsider.map(|l| (&l.lexicon, &l.orthography)))?;
    let unlike = |n: &String| taken.iter().all(|t| unlike(n, t, min));
    let compounded = node.and_then(|n| {
        let modifiers = data.modifiers.iter();
        let mut pairs: Vec<(&ConceptId, &ConceptId)> = modifiers
            .flat_map(|m| heads.iter().map(move |h| (m, *h)))
            .collect();
        rng.shuffle(&mut pairs);
        pairs.into_iter().find_map(|(m, h)| {
            let word = compound(cat, &n.language, m, h)?;
            let name = n.language.orthography.spell_name(&word);
            unlike(&name).then(|| (name, vec![m.clone(), h.clone()]))
        })
    });
    Some(compounded.unwrap_or_else(|| name_for(heads.into_iter(), &cat.family.naming, own, taken)))
}

/// Names each realm in the words of its rulers.
fn name_realms(
    seed: Seed,
    cat: &Catalogue,
    world: &mut World,
    known: (&LanguageNode, &[OutsideLanguage]),
    taken: &mut BTreeSet<String>,
) {
    for realm in &mut world.realms {
        let mut rng = Stream::derive(seed, "names/realms", &realm.ruler);
        let Some((name, meaning)) = title(cat, &mut rng, &realm.ruler, known, taken) else {
            continue;
        };
        taken.insert(name.clone());
        realm.name = Some(name);
        realm.meaning = meaning;
    }
}

/// Names the states of today: in the language of the state; after its
/// capital's land where nothing is known of that language; and as its
/// nearest known people call it where the capital is beyond the map. One
/// that has been a realm keeps its name.
fn name_states(
    seed: Seed,
    cat: &Catalogue,
    world: &mut World,
    known: (&LanguageNode, &[OutsideLanguage]),
    taken: &mut BTreeSet<String>,
) {
    let mut states = std::mem::take(&mut world.states);
    for (k, state) in states.iter_mut().enumerate() {
        if let Some(r) = (state.realm.as_ref()).and_then(|r| world.realm_of(r)) {
            state.named = r.name.clone().map(|name| PlaceName {
                name,
                meaning: r.meaning.clone(),
                named_in: r.ruler.clone(),
            });
            continue;
        }
        let capital = state.capital.and_then(|c| world.region(c));
        if let (None, Some(land)) = (state.language(), capital) {
            state.named.clone_from(&land.named);
            continue;
        }
        let speaks = |r: RegionId| match &world.holder(r, 0)?.who {
            Holder::Speakers { language } => Some(language.clone()),
            Holder::Outside { family, .. } => Some(family.clone()),
            Holder::Unknown { .. } => None,
        };
        let inside: Vec<RegionId> = state.today().collect();
        let beside = inside.iter().flat_map(|r| world.neighbours(*r));
        let all = (0..world.regions.len()).map(RegionId);
        let near = inside.iter().copied().chain(beside).chain(all);
        let own = state.language().map(str::to_owned);
        let Some(language) = own.or_else(|| near.into_iter().find_map(speaks)) else {
            continue;
        };
        let mut rng = Stream::derive(seed, "names/states", &k.to_string());
        if let Some((name, meaning)) = title(cat, &mut rng, &language, known, taken) {
            taken.insert(name.clone());
            state.named = Some(PlaceName {
                name,
                meaning,
                named_in: language,
            });
        }
    }
    world.states = states;
}

/// Names the culture of the first people after its first site, by a word of
/// whoever lives there today. Where nothing is known of their language it
/// keeps the name it has.
fn name_culture(
    cat: &Catalogue,
    world: &mut World,
    root: &LanguageNode,
    outsiders: &[OutsideLanguage],
    taken: &mut BTreeSet<String>,
) {
    let Some(site) = (world.culture.as_ref()).and_then(|c| c.sites.first()) else {
        return;
    };
    let here = match world.owners(0).get(site.cell.0).copied().flatten() {
        Some(Holder::Speakers { language }) => language.clone(),
        Some(Holder::Outside { family, .. }) => family.clone(),
        _ => return,
    };
    let family = root.find(&here);
    let family = family.map(|n| (&n.language.lexicon, &n.language.orthography));
    let outsider = outsiders.iter().find(|l| l.id == here);
    let Some(own) = family.or(outsider.map(|l| (&l.lexicon, &l.orthography))) else {
        return;
    };
    let concepts = cat.world.culture.site_names.iter();
    let (name, meaning) = name_for(concepts, &cat.family.naming, own, taken);
    // Without a word for any of them there is nothing to name it by.
    if let Some(culture) = world.culture.as_mut().filter(|_| !meaning.is_empty()) {
        taken.insert(name.clone());
        culture.name = format!("{name} culture");
        culture.type_site = Some(PlaceName {
            name,
            meaning,
            named_in: here,
        });
    }
}

/// Names the languages, those of the family first, then the regions they
/// lived in, the ancestors of the branches after those, and last their
/// speakers. The land of another people has its own name for it.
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
        l.name = name_for(naming.concepts.iter(), naming, own, &taken).0;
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
        let (name, meaning) = name_for(concepts, naming, own, &taken);
        taken.insert(name.clone());
        region.named = Some(PlaceName {
            name,
            meaning,
            named_in: l.id.clone(),
        });
    }
    name_ancestors(naming, world, root, (&mut BTreeSet::new(), &mut taken));
    name_other_regions(cat, world, root, &mut taken);
    name_realms(seed, cat, world, (root, outsiders), &mut taken);
    let by_site = |c: &mut Culture| std::mem::take(&mut c.by_site);
    if world.culture.as_mut().is_some_and(by_site) {
        name_culture(cat, world, root, outsiders, &mut taken);
    }
    name_states(seed, cat, world, (root, outsiders), &mut taken);
    name_people(seed, cat, root, &[]);
}

#[cfg(test)]
mod tests {
    use super::{NamingData, is_real, unlike};

    #[test]
    fn names_differ_by_letters_but_not_by_capitals_or_accents() {
        assert!(!unlike("Piémp", "piémp", 1));
        assert!(!unlike("Rumjak̓im", "Rúmjákím", 1));
        assert!(!unlike("Piémpun", "Piémpyn", 2));
        assert!(unlike("Piémpun", "Piémpyn", 1));
    }

    #[test]
    fn no_name_is_that_of_a_real_language() {
        let naming = NamingData {
            concepts: Vec::new(),
            min_distance: 3,
            min_letters: 3,
            real: ["Tamil", "Thai"].map(str::to_owned).to_vec(),
        };
        assert!(is_real("Tàmíl", &naming) && is_real("Tamily", &naming));
        assert!(is_real("Tháì", &naming));
        assert!(!is_real("Thaki", &naming) && !is_real("Tomul", &naming));
    }

    #[test]
    fn short_names_differ_in_every_letter() {
        assert!(unlike("Ma", "Bi", 3));
        assert!(!unlike("Ma", "Bá", 3));
    }
}
