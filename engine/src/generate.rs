//! Generating a family from a seed: the tree and the world are drawn, the
//! proto-language made, every other language grown from its parent, and the
//! finished family named, written and compared.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Catalogue;
use crate::history::loans::{Exposure, Model};
use crate::history::{self, Alignments, Branch, Causes, Evolved, History, Stage};
use crate::lexicon::catalogue::ConceptId;
use crate::record::{ConceptInfo, FamilyRecord, Language, LanguageNode};
use crate::rng::{Seed, Stream};
use crate::tree::{self, Shape};
use crate::world::{self, Relation, World};
use crate::{names, proto, sentence};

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
    causes: Causes,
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
            causes: Causes::new(),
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
            causes,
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
                causes,
            },
        );
    }
    debug_assert!(waiting.is_empty(), "a language waits for its own words");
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

/// What every concept in the family's lexicons means.
fn concepts(cat: &Catalogue, root: &LanguageNode) -> BTreeMap<ConceptId, ConceptInfo> {
    let clusivity = root.language.grammar.has_clusivity();
    let nodes = root.nodes();
    let lexemes = nodes.iter().flat_map(|n| &n.language.lexicon.lexemes);
    let ids: BTreeSet<&ConceptId> = lexemes.flat_map(|l| &l.concepts).collect();
    ids.into_iter()
        .filter_map(|id| {
            let c = cat.lexicon.concept(id)?;
            let info = ConceptInfo {
                gloss: c.gloss_in(clusivity).to_owned(),
                pos: c.pos,
                field: c.field.clone(),
                swadesh: c.swadesh,
            };
            Some((id.clone(), info))
        })
        .collect()
}

/// The abbreviations that the family's glosses use, with their meanings.
fn abbreviations(cat: &Catalogue, root: &LanguageNode) -> BTreeMap<String, String> {
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut note = |gloss: &str| {
        used.extend(gloss.split('.').map(str::to_owned));
        // Person-number values like 1SG gloss as 1 + SG.
        let digits = gloss.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
        let (digits, rest) = gloss.split_at(digits);
        if !digits.is_empty() {
            used.insert(digits.to_owned());
            used.extend(rest.split('.').map(str::to_owned));
        }
    };
    for node in root.nodes() {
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
    }
    cat.grammar
        .abbreviations
        .iter()
        .filter(|(k, _)| used.contains(*k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The proto-language of a seed's family, without its descendants, name and
/// sentences, for whoever needs no more than that.
#[must_use]
pub fn proto_language(seed: Seed, cat: &Catalogue) -> Language {
    proto::generate(seed, cat)
}

/// Generates a whole family record from a seed.
#[must_use]
pub fn generate(seed: Seed, cat: &Catalogue) -> FamilyRecord {
    let shape = tree::draw(&cat.family.tree, &mut Stream::new(seed, "tree"));
    let mut world = world::draw(seed, &cat.world, &shape);
    let proto = proto::generate(seed, cat);
    let mut grown = grow(seed, cat, proto, &shape, &world);
    let mut stages: BTreeMap<String, Vec<Stage>> = BTreeMap::new();
    let mut alignments: BTreeMap<String, Alignments> = BTreeMap::new();
    let mut causes: BTreeMap<String, Causes> = BTreeMap::new();
    for (id, g) in grown.iter_mut().filter(|(_, g)| g.history.is_some()) {
        stages.insert(id.clone(), std::mem::take(&mut g.stages));
        alignments.insert(id.clone(), std::mem::take(&mut g.alignments));
        causes.insert(id.clone(), std::mem::take(&mut g.causes));
    }
    let mut root = assemble(&shape, &mut grown).expect("the proto-language is always grown");
    names::name_all(cat, &mut root, &mut world);
    let text_title = sentence::compose_family(seed, cat, &world, &mut root);
    crate::writing::write_family(seed, cat, &world, &mut root, &stages);
    let analysis = crate::analysis::analyse(cat, &root, &alignments, &causes);
    let reconstruction = crate::reconstruction::check(
        &cat.scholarship.reconstruction,
        &cat.sound_changes,
        &root,
        &analysis,
    );
    let scholarship = crate::scholarship::compose(seed, cat, &root, &world);
    let concepts = concepts(cat, &root);
    let abbreviations = abbreviations(cat, &root);

    FamilyRecord {
        schema_version: crate::RECORD_SCHEMA_VERSION,
        engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        seed,
        data_fingerprint: cat.fingerprint.clone(),
        family_name: root.language.name.clone(),
        world,
        root,
        text_title,
        analysis,
        reconstruction,
        scholarship,
        concepts,
        covering: cat.lexicon.colex.covering.clone(),
        abbreviations,
    }
}
