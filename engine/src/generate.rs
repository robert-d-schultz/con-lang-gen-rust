//! Generating a family from a seed.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Catalogue;
use crate::grammar::{self, Grammar};
use crate::history::loans::{Exposure, Model};
use crate::history::{self, Alignments, Branch, Evolved, History, Stage};
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{self, Lexeme, Lexicon};
use crate::phonology::inventory::{self, Inventory};
use crate::phonology::phonotactics::{self, Phonotactics};
use crate::phonology::segment::Segment;
use crate::phonology::word::Word;
use crate::phonology::{allophony, orthography, prosody, vowel_space};
use crate::record::{ConceptInfo, FamilyRecord, Language, LanguageNode, Phonology, Rendering};
use crate::rng::{Seed, Stream};
use crate::sentence::{self, Sentences};
use crate::tree::{self, NamingData, Shape};
use crate::world::{self, Relation, World};

/// Every segment that occurs in the language's phonemic forms: lexemes,
/// affixes, paradigm cells and the question particle.
#[must_use]
pub fn occurring_segments(lexicon: &Lexicon, grammar: &Grammar) -> BTreeSet<Segment> {
    let mut set: BTreeSet<Segment> = lexicon
        .lexemes
        .iter()
        .flat_map(|l| l.form.segments())
        .collect();
    for e in &grammar.morphology.exponents {
        set.extend(e.form.0.iter().copied());
    }
    for p in &grammar.paradigms {
        for c in &p.cells {
            for w in &c.words {
                set.extend(w.segments());
            }
        }
    }
    if let Some(w) = &grammar.syntax.question_particle {
        set.extend(w.segments());
    }
    set
}

/// Restricts the inventory and phonotactics to the segments in use, so the
/// inventory is exactly the set of occurring segments (DESIGN.md
/// invariant).
fn prune(
    cat: &Catalogue,
    inventory: &Inventory,
    phonotactics: &mut Phonotactics,
    used: &BTreeSet<Segment>,
) -> Inventory {
    let pruned = Inventory::from_segments(inventory.all().filter(|s| used.contains(s)));
    phonotactics
        .onset_clusters
        .retain(|c| c.iter().all(|s| used.contains(s)));
    phonotactics
        .codas
        .retain(|c| c.iter().all(|s| used.contains(s)));
    // The repair segments must be phonemes too; if one never occurred, take
    // the next preference that did.
    if !pruned.contains(phonotactics.epenthetic_vowel)
        && let Some(v) = cat
            .phonology
            .syllables
            .epenthetic
            .iter()
            .copied()
            .chain(pruned.vowels.iter().copied())
            .find(|v| pruned.contains(*v))
    {
        phonotactics.epenthetic_vowel = v;
    }
    if !pruned.contains(phonotactics.onset_filler)
        && let Some(c) = pruned.consonants.first()
    {
        phonotactics.onset_filler = *c;
    }
    pruned
}

fn gloss(cat: &Catalogue, lexeme: &Lexeme) -> String {
    lexeme
        .concepts
        .first()
        .and_then(|c| cat.lexicon.concept(c))
        .map_or_else(|| "?".to_owned(), |c| c.short_gloss().to_owned())
}

/// Generates the proto-language.
fn proto_language(seed: Seed, cat: &Catalogue) -> Language {
    let stream = |name: &str| Stream::new(seed, &format!("proto/{name}"));
    let inventory = inventory::generate(&cat.phonology, &mut stream("phonology/inventory"));
    let mut phonotactics = phonotactics::generate(
        &cat.phonology,
        &inventory,
        &mut stream("phonology/phonotactics"),
    );
    let prosody = prosody::generate(&cat.phonology, &mut stream("phonology/prosody"));
    let maker = FormMaker {
        words: &cat.phonology.words,
        frequency: &cat.phonology.segment_frequency,
        inventory: &inventory,
        phonotactics: &phonotactics,
        prosody: &prosody,
    };
    let mut lexicon = lexicon::generate(&cat.lexicon, &maker, seed, "proto/lexicon");
    let gloss_of = |l: &Lexeme| gloss(cat, l);
    let mut grammar = grammar::generate(
        &cat.grammar,
        &lexicon,
        &gloss_of,
        &maker,
        &mut stream("grammar"),
        &mut stream("grammar/questions"),
    );
    grammar::draw_linkers(
        &cat.grammar,
        &mut grammar.syntax,
        &mut stream("grammar/linkers"),
    );
    if grammar.has_clusivity() {
        lexicon::add_clusivity(&cat.lexicon, &maker, seed, "proto/lexicon", &mut lexicon);
    }

    let used = occurring_segments(&lexicon, &grammar);
    let inventory = prune(cat, &inventory, &mut phonotactics, &used);

    let words: Vec<&Word> = lexicon.lexemes.iter().map(|l| &l.form).collect();
    let allophony = allophony::generate(
        cat,
        &inventory,
        &phonotactics,
        &words,
        &mut stream("phonology/allophony"),
    );
    let vowel_space = vowel_space::generate(
        &cat.phonology.vowel_space,
        &inventory,
        &mut stream("phonology/vowel-space"),
    );
    let vowel_allophones = vowel_space::allophones(
        &cat.phonology.vowel_space,
        &vowel_space,
        &allophony::vowel_changes(&allophony, &words, &phonotactics),
    );
    let orthography = orthography::generate(
        &cat.romanization,
        &inventory,
        !prosody.tones.is_empty(),
        &mut stream("orthography"),
    );

    let renderings = lexicon
        .lexemes
        .iter()
        .map(|l| {
            let surface = allophony::surface(&allophony, &phonotactics, &l.form);
            (
                l.id.0,
                Rendering {
                    spelling: orthography.spell(&l.form),
                    surface: (surface != l.form).then_some(surface),
                },
            )
        })
        .collect();

    Language {
        // Named once the whole family exists, so names stay distinct.
        name: String::new(),
        phonology: Phonology {
            inventory,
            phonotactics,
            prosody,
            allophony,
            vowel_space,
            vowel_allophones,
        },
        orthography,
        lexicon,
        renderings,
        grammar,
        // Composed once the whole family exists.
        sentences: Sentences::default(),
        writing: None,
    }
}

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

/// A language that has been grown, with what others may need of it.
struct Grown {
    language: Language,
    history: Option<History>,
    /// The laws applied on its lineage.
    used: BTreeSet<String>,
    /// The forms of its words at the ends of its branch's epochs.
    stages: Vec<Stage>,
    /// Its inherited words aligned with their etyma in its parent.
    alignments: Alignments,
}

/// Which people meets which lender's words as its branch begins at
/// `date_bp`: the lender's words as they were then.
fn exposure(
    cat: &Catalogue,
    world: &World,
    grown: &BTreeMap<String, Grown>,
    (lender, relation): (&str, Relation),
    (lender_parent, date_bp): (&Language, u32),
) -> Option<Exposure> {
    let g = grown.get(lender)?;
    let history = g.history.as_ref()?;
    // Its forms are known as they were at the ends of its epochs: the nearest
    // of those will do.
    let away = |epoch: usize| {
        let years = u32::try_from(epoch).unwrap_or(0) * history.epoch_years;
        let end = history.start_bp.saturating_sub(years).max(history.end_bp);
        end.abs_diff(date_bp)
    };
    let epoch = (0..g.stages.len()).min_by_key(|&e| away(e))?;
    let stage = &g.stages[epoch];
    let epoch = u32::try_from(epoch).unwrap_or(0);
    let base = &lender_parent.phonology.phonotactics;
    let words = history::words_in(&lender_parent.lexicon, &history.lexical_changes, epoch)
        .into_iter()
        .filter_map(|(concept, lexeme)| {
            // Words the lender has lost since are not known.
            let units = stage.get(&lexeme)?.clone();
            let form = history::stage_word(&units, base)?;
            Some((
                concept,
                Model {
                    lexeme,
                    units,
                    form,
                },
            ))
        })
        .collect();
    Some(Exposure {
        lender: lender.to_owned(),
        percent: match relation {
            Relation::Neighbours => 100,
            Relation::Dominance => cat.world.contact.dominant_percent,
        },
        specialties: world.specialties(&cat.world, lender),
        words,
    })
}

/// Evolves every language of the drawn tree. A language comes after its
/// parent and after the language it borrows from, and otherwise in the order
/// of the tree. New words are numbered in that order.
fn grow(
    seed: Seed,
    cat: &Catalogue,
    proto: Language,
    shape: &Shape,
    world: &World,
) -> BTreeMap<String, Grown> {
    let mut next_lexeme_id = proto.lexicon.lexemes.iter().map(|l| l.id.0 + 1).max();
    let mut grown = BTreeMap::from([(
        shape.id.clone(),
        Grown {
            language: proto,
            history: None,
            used: BTreeSet::new(),
            stages: Vec::new(),
            alignments: Alignments::new(),
        },
    )]);
    let parents: BTreeMap<&str, &str> = shape
        .nodes()
        .into_iter()
        .flat_map(|n| n.children.iter().map(|c| (c.id.as_str(), n.id.as_str())))
        .collect();
    let mut waiting: Vec<(&Shape, &Shape)> = shape
        .nodes()
        .into_iter()
        .flat_map(|n| n.children.iter().map(move |c| (n, c)))
        .collect();
    // In the order of the tree: ids are paths.
    waiting.sort_by(|a, b| a.1.id.cmp(&b.1.id));
    // A lender's branch begins before its borrower's, so there is always one
    // that is ready.
    while let Some(at) = waiting.iter().position(|(parent, c)| {
        let lender = world.lender(&c.id);
        grown.contains_key(&parent.id) && lender.is_none_or(|(id, _)| grown.contains_key(id))
    }) {
        let (parent, c) = waiting.remove(at);
        let contact = world.lender(&c.id).and_then(|lender| {
            let above = grown.get(*parents.get(lender.0)?)?;
            exposure(
                cat,
                world,
                &grown,
                lender,
                (&above.language, parent.date_bp),
            )
        });
        let Some(from) = grown.get(&parent.id) else {
            break;
        };
        let branch = Branch {
            id: &c.id,
            start_bp: parent.date_bp,
            end_bp: c.date_bp,
            used: &from.used,
            first_lexeme_id: next_lexeme_id.unwrap_or(0),
            contact: contact.as_ref(),
        };
        let Evolved {
            language,
            history,
            alignments,
            stages,
        } = history::evolve(seed, cat, &from.language, &branch);
        next_lexeme_id =
            next_lexeme_id.max(history.lexical_changes.iter().map(|c| c.new.0 + 1).max());
        let mut used = from.used.clone();
        used.extend(history.sound_changes.iter().map(|c| c.name.clone()));
        grown.insert(
            c.id.clone(),
            Grown {
                language,
                history: Some(history),
                used,
                stages,
                alignments,
            },
        );
    }
    grown
}

/// Puts the grown languages in their places in the tree.
fn assemble(shape: &Shape, grown: &mut BTreeMap<String, Grown>) -> Option<LanguageNode> {
    let g = grown.remove(&shape.id)?;
    Some(LanguageNode {
        id: shape.id.clone(),
        date_bp: shape.date_bp,
        language: g.language,
        history: g.history,
        children: shape
            .children
            .iter()
            .filter_map(|c| assemble(c, grown))
            .collect(),
    })
}

/// Names each region that was ever a home by a word of the first people to
/// live there, unlike every name in `taken`.
fn name_regions(
    cat: &Catalogue,
    world: &mut World,
    root: &LanguageNode,
    taken: &mut BTreeSet<String>,
) {
    let mut nodes = vec![root];
    let mut at = 0;
    while let Some(n) = nodes.get(at) {
        nodes.extend(&n.children);
        at += 1;
    }
    // A people came when its branch began, the first of them always there.
    let came = |n: &LanguageNode| n.history.as_ref().map_or(u32::MAX, |h| h.start_bp);
    nodes.sort_by_key(|n| std::cmp::Reverse(came(n)));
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

/// Generates a whole family record from a seed.
#[must_use]
pub fn generate(seed: Seed, cat: &Catalogue) -> FamilyRecord {
    let shape = tree::draw(&cat.family.tree, &mut Stream::new(seed, "tree"));
    let mut world = world::draw(seed, &cat.world, &shape);
    let proto = proto_language(seed, cat);
    let mut grown = grow(seed, cat, proto, &shape, &world);
    let mut stages: BTreeMap<String, Vec<Stage>> = BTreeMap::new();
    let mut alignments: BTreeMap<String, Alignments> = BTreeMap::new();
    for (id, g) in grown.iter_mut().filter(|(_, g)| g.history.is_some()) {
        stages.insert(id.clone(), std::mem::take(&mut g.stages));
        alignments.insert(id.clone(), std::mem::take(&mut g.alignments));
    }
    let mut root = assemble(&shape, &mut grown).expect("the proto-language is always grown");
    let mut names = BTreeSet::new();
    name_languages(&cat.family.naming, &mut root, &mut names);
    name_regions(cat, &mut world, &root, &mut names);
    let text_title = sentence::compose_family(seed, cat, &world, &mut root);
    crate::writing::write_family(seed, cat, &world, &mut root, &stages);
    let analysis = crate::analysis::analyse(cat, &root, &alignments);
    let proto = &root.language;
    let family_name = proto.name.clone();

    let mut concept_ids: BTreeSet<&ConceptId> = BTreeSet::new();
    let mut stack = vec![&root];
    while let Some(node) = stack.pop() {
        concept_ids.extend(
            node.language
                .lexicon
                .lexemes
                .iter()
                .flat_map(|l| l.concepts.iter()),
        );
        stack.extend(node.children.iter());
    }
    let clusivity = proto.grammar.has_clusivity();
    let concepts: BTreeMap<_, _> = concept_ids
        .into_iter()
        .filter_map(|id| {
            cat.lexicon.concept(id).map(|c| {
                (
                    id.clone(),
                    ConceptInfo {
                        gloss: c.gloss_in(clusivity).to_owned(),
                        pos: c.pos,
                        field: c.field.clone(),
                        swadesh: c.swadesh,
                    },
                )
            })
        })
        .collect();

    let mut used_grams: BTreeSet<String> = BTreeSet::new();
    let mut note = |gloss: &str| {
        used_grams.extend(gloss.split('.').map(str::to_owned));
        // Person-number values like 1SG gloss as 1 + SG.
        let digits = gloss.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
        let (digits, rest) = gloss.split_at(digits);
        if !digits.is_empty() {
            used_grams.insert(digits.to_owned());
            used_grams.extend(rest.split('.').map(str::to_owned));
        }
    };
    let mut stack = vec![&root];
    while let Some(node) = stack.pop() {
        let language = &node.language;
        for c in &language.grammar.morphology.categories {
            c.values.iter().for_each(|g| note(&g.0));
        }
        let sentences = &language.sentences;
        for s in sentences.examples.iter().chain(&sentences.text) {
            let morphs = s.words.iter().flat_map(|w| &w.morphs);
            morphs
                .filter(|m| m.grammatical)
                .for_each(|m| note(&m.gloss));
        }
        stack.extend(node.children.iter());
    }
    let abbreviations = cat
        .grammar
        .abbreviations
        .iter()
        .filter(|(k, _)| used_grams.contains(*k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    FamilyRecord {
        schema_version: crate::RECORD_SCHEMA_VERSION,
        engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        seed,
        data_fingerprint: cat.fingerprint.clone(),
        family_name,
        world,
        root,
        text_title,
        analysis,
        concepts,
        abbreviations,
    }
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
