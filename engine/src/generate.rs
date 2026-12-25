//! Generating a family from a seed: the tree and the world are drawn, the
//! proto-language made, every other language grown from its parent, and the
//! finished family named, written and compared.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Catalogue;
use crate::grammar::Lever;
use crate::history::loans::{Exposure, Model};
use crate::history::{self, Alignments, Branch, Causes, Evolved, GrammarEvent, History, Stage};
use crate::lexicon::Lexeme;
use crate::lexicon::catalogue::ConceptId;
use crate::phonology::inventory::Inventory;
use crate::phonology::orthography::Romanization;
use crate::phonology::word::Word;
use crate::record::{ConceptInfo, FamilyRecord, Language, LanguageNode, OutsideLanguage};
use crate::rng::{Probability, Seed, Stream};
use crate::tree::{self, Shape};
use crate::world::{self, Meeting, People, Relation, World};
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

/// What a people met of its neighbours: the words of each as they were when
/// the contact began, and what it had changed.
fn exposures(
    cat: &Catalogue,
    world: &World,
    outside: &[OutsideLanguage],
    grown: &BTreeMap<String, Grown>,
    parents: &BTreeMap<&str, &str>,
    (borrower, start_bp, end_bp): (&str, u32, u32),
) -> Vec<Exposure> {
    let epoch_years = cat.sound_changes.timing.epoch_years;
    // Short rule leaves little behind.
    let realms = &cat.world.realms;
    let under = |lender: &str| {
        let times = world.rules_over(borrower, (start_bp, end_bp));
        let theirs = times.iter().filter(|(r, ..)| r.ruler == lender);
        let years: u32 = theirs.map(|(_, from, to)| from - to).sum();
        realms.ruled_percent * years.min(realms.ruled_years) / realms.ruled_years
    };
    let one = |m: Meeting<'_>| {
        let ruled = m.relation == Relation::Rule;
        let dominant = m.relation != Relation::Neighbours;
        let blank = Exposure {
            lender: m.lender.to_owned(),
            percent: match m.relation {
                Relation::Neighbours => 100,
                Relation::Dominance => cat.world.contact.dominant_percent,
                Relation::Rule => under(m.lender),
            },
            fields: if ruled {
                realms.fields.clone()
            } else {
                BTreeMap::new()
            },
            specialties: world.specialties(&cat.world, m.lender),
            words: BTreeMap::new(),
            epoch: 1 + start_bp.saturating_sub(m.date_bp) / epoch_years.max(1),
            dominant,
            laws: Vec::new(),
            settings: BTreeMap::new(),
        };
        if let Some(l) = outside.iter().find(|l| l.id == m.lender) {
            let words = models_of(l);
            return Some(Exposure { words, ..blank });
        }
        let g = grown.get(m.lender)?;
        let lender_parent = &grown.get(*parents.get(m.lender)?)?.language;
        let history = g.history.as_ref()?;
        Some(Exposure {
            words: words_then(lender_parent, g, history, m.date_bp),
            laws: (history.sound_changes.iter())
                .map(|c| (c.name.clone(), c.date_bp))
                .collect(),
            settings: settings_then(lender_parent, history, m.date_bp),
            ..blank
        })
    };
    let met = world.meetings(borrower);
    met.into_iter().filter_map(one).collect()
}

/// The words of a language of another family, which does not change.
fn models_of(l: &OutsideLanguage) -> BTreeMap<ConceptId, Model> {
    let of = |x: &Lexeme| {
        let form = Word {
            stress: None,
            ..x.form.clone()
        };
        Model {
            lexeme: x.id,
            units: history::stage_units(&x.form),
            form,
        }
    };
    let lexemes = l.lexicon.lexemes.iter();
    lexemes
        .flat_map(|x| x.concepts.iter().map(move |c| (c.clone(), of(x))))
        .collect()
}

/// The words of a language of the family at a date on its branch.
fn words_then(
    parent: &Language,
    g: &Grown,
    history: &History,
    date_bp: u32,
) -> BTreeMap<ConceptId, Model> {
    // Its forms are known as they were at the ends of its epochs: the nearest
    // of those will do.
    let away = |epoch: usize| {
        let years = u32::try_from(epoch).unwrap_or(0) * history.epoch_years;
        let end = history.start_bp.saturating_sub(years).max(history.end_bp);
        end.abs_diff(date_bp)
    };
    let Some(epoch) = (0..g.stages.len()).min_by_key(|&e| away(e)) else {
        return BTreeMap::new();
    };
    let stage = &g.stages[epoch];
    let epoch = u32::try_from(epoch).unwrap_or(0);
    let base = &parent.phonology.phonotactics;
    let changes = (
        history.lexical_changes.as_slice(),
        history.lexical_losses.as_slice(),
    );
    history::words_in(&parent.lexicon, changes, epoch)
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
        .collect()
}

/// How a language's syntax was set at a date on its branch.
fn settings_then(parent: &Language, history: &History, date_bp: u32) -> BTreeMap<Lever, bool> {
    let levers = parent.grammar.syntax.levers();
    let mut out: BTreeMap<Lever, bool> = levers.iter().map(|(l, s)| (*l, s.value)).collect();
    let past = history.grammar_changes.iter();
    for c in past.filter(|c| c.date_bp >= date_bp) {
        if let GrammarEvent::RivalWon { lever, .. } = &c.event
            && let Some(value) = out.get_mut(lever)
        {
            *value = !*value;
        }
    }
    out
}

/// Makes the languages of the peoples of other families: sounds and words
/// that are kept, and nothing else.
fn outside_languages(
    seed: Seed,
    cat: &Catalogue,
    world: &World,
) -> (Vec<OutsideLanguage>, Vec<Language>) {
    let one = |p: &People| {
        let mut rng = Stream::derive(seed, "outsiders", &p.language);
        let own = Seed(rng.next_u64());
        let language = proto::generate(own, cat, &unknown(own, cat, world, &p.language));
        let known = OutsideLanguage {
            id: p.language.clone(),
            name: String::new(),
            inventory: language.phonology.inventory.clone(),
            orthography: language.orthography.clone(),
            lexicon: language.lexicon.clone(),
            writing: None,
        };
        (known, language)
    };
    world.outsiders.iter().map(one).unzip()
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
    outside: &[OutsideLanguage],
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
        let lenders = world.meetings(&c.id);
        let known = |id: &str| world.is_outside(id) || grown.contains_key(id);
        grown.contains_key(&parent.id) && lenders.iter().all(|m| known(m.lender))
    }) {
        let (parent, c) = waiting.remove(at);
        let span = (c.id.as_str(), parent.date_bp, c.date_bp);
        let contacts = exposures(cat, world, outside, &grown, &parents, span);
        let Some(from) = grown.get(&parent.id) else {
            break;
        };
        let lexicon = &from.language.lexicon;
        let unknown = world.unknown(&cat.world, &c.id);
        let (left, met): (BTreeSet<ConceptId>, BTreeSet<ConceptId>) = (cat
            .world
            .lands
            .iter()
            .flat_map(|l| l.concepts.iter().cloned()))
        .partition(|c| unknown.contains(c));
        let has = |c: &ConceptId| lexicon.for_concept(&c.0).is_some();
        let forgotten = cat.world.new_lands.forgotten_per_millennium;
        let left = left.into_iter().filter(|c| has(c));
        let mut left: BTreeMap<ConceptId, Probability> = left.map(|c| (c, forgotten)).collect();
        let mut met: BTreeSet<ConceptId> = met.into_iter().filter(|c| !has(c)).collect();
        // The third demonstrative comes and goes whatever the land.
        let distance = &cat.grammar.distance;
        let years = u64::from(parent.date_bp.saturating_sub(c.date_bp));
        let gained = distance.gained_per_millennium.scaled(years, 1000);
        if has(&distance.third) {
            left.insert(distance.third.clone(), distance.lost_per_millennium);
        } else if Stream::new(seed, &format!("{}/distance", c.id)).chance(gained) {
            met.insert(distance.third.clone());
        }
        let branch = Branch {
            id: &c.id,
            start_bp: parent.date_bp,
            end_bp: c.date_bp,
            used: &from.used,
            earlier: from.history.as_ref().map_or(&[], |h| &h.sound_changes),
            first_lexeme_id: next_lexeme_id.unwrap_or(0),
            contacts: &contacts,
            empire: (world.realm_of(&c.id))
                .filter(|r| r.empire)
                .map(|r| (r.from_bp, r.to_bp)),
            met: &met,
            left: &left,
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

/// What every concept in the lexicons means.
fn concepts(
    cat: &Catalogue,
    root: &LanguageNode,
    outsiders: &[OutsideLanguage],
) -> BTreeMap<ConceptId, ConceptInfo> {
    let clusivity = root.language.grammar.has_clusivity();
    let nodes = root.nodes();
    let lexemes = nodes.iter().flat_map(|n| &n.language.lexicon.lexemes);
    let lexemes = lexemes.chain(outsiders.iter().flat_map(|l| &l.lexicon.lexemes));
    // A word may also have come and gone within a branch.
    let histories = nodes.iter().filter_map(|n| n.history.as_ref());
    let passing = histories.flat_map(|h| h.lexical_changes.iter().map(|c| &c.concept));
    let ids: BTreeSet<&ConceptId> = lexemes.flat_map(|l| &l.concepts).chain(passing).collect();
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
    let (_, world) = setting(seed, cat);
    let mut proto = proto::generate(seed, cat, &unknown(seed, cat, &world, "proto"));
    let scheme = romanization(seed, cat, &[&proto], &[]);
    proto.romanize(&scheme);
    proto
}

/// Draws the romanization of a family, whose neighbours' words are written in
/// it too.
fn romanization(
    seed: Seed,
    cat: &Catalogue,
    family: &[&Language],
    neighbours: &[&Language],
) -> Romanization {
    let sounds = |l: &&Language| l.phonology.inventory.clone();
    let own: Vec<Inventory> = family.iter().map(sounds).collect();
    let others: Vec<Inventory> = neighbours.iter().map(sounds).collect();
    let tones = (family.iter().chain(neighbours)).any(|l| !l.phonology.prosody.tones.is_empty());
    Romanization::draw(
        &cat.romanization,
        &own,
        &others,
        tones,
        &mut Stream::new(seed, "romanization"),
    )
}

/// What a first language has no word for: the things its speakers never saw,
/// and maybe the third demonstrative.
fn unknown(seed: Seed, cat: &Catalogue, world: &World, people: &str) -> BTreeSet<ConceptId> {
    let mut out = world.unknown(&cat.world, people);
    let distance = &cat.grammar.distance;
    if !Stream::new(seed, "proto/distance").chance(distance.three) {
        out.insert(distance.third.clone());
    }
    out
}

/// The tree of a seed's family and its world.
fn setting(seed: Seed, cat: &Catalogue) -> (Shape, World) {
    let shape = tree::draw(&cat.family.tree, &mut Stream::new(seed, "tree"));
    let epoch_years = cat.sound_changes.timing.epoch_years;
    let world = world::draw(seed, &cat.world, &shape, epoch_years);
    (shape, world)
}

/// Generates a whole family record from a seed.
#[must_use]
pub fn generate(seed: Seed, cat: &Catalogue) -> FamilyRecord {
    let (shape, mut world) = setting(seed, cat);
    let proto = proto::generate(seed, cat, &unknown(seed, cat, &world, &shape.id));
    let (mut outsiders, mut whole) = outside_languages(seed, cat, &world);
    let mut grown = grow(seed, cat, proto, &shape, &world, &outsiders);
    let family: Vec<&Language> = grown.values().map(|g| &g.language).collect();
    let neighbours: Vec<&Language> = whole.iter().collect();
    let romanization = romanization(seed, cat, &family, &neighbours);
    for g in grown.values_mut() {
        g.language.romanize(&romanization);
    }
    for (l, known) in whole.iter_mut().zip(&mut outsiders) {
        l.romanize(&romanization);
        known.orthography = l.orthography.clone();
    }
    let mut stages: BTreeMap<String, Vec<Stage>> = BTreeMap::new();
    let mut alignments: BTreeMap<String, Alignments> = BTreeMap::new();
    let mut causes: BTreeMap<String, Causes> = BTreeMap::new();
    for (id, g) in grown.iter_mut().filter(|(_, g)| g.history.is_some()) {
        stages.insert(id.clone(), std::mem::take(&mut g.stages));
        alignments.insert(id.clone(), std::mem::take(&mut g.alignments));
        causes.insert(id.clone(), std::mem::take(&mut g.causes));
    }
    let mut root = assemble(&shape, &mut grown).expect("the proto-language is always grown");
    names::name_all(seed, cat, &mut root, &mut outsiders, &mut world);
    let text_title = sentence::compose_family(seed, cat, &world, &mut root);
    crate::writing::write_family(
        seed,
        cat,
        &world,
        &mut root,
        &stages,
        (&mut outsiders, &whole),
        &romanization,
    );
    let analysis = crate::analysis::analyse(cat, &root, &alignments, &causes);
    let reconstruction = crate::reconstruction::check(
        &cat.scholarship.reconstruction,
        &cat.sound_changes,
        &root,
        &analysis,
    );
    let scholarship = crate::scholarship::compose(seed, cat, &root, &outsiders, &world);
    let concepts = concepts(cat, &root, &outsiders);
    let abbreviations = abbreviations(cat, &root);

    FamilyRecord {
        schema_version: crate::RECORD_SCHEMA_VERSION,
        engine_version: env!("CARGO_PKG_VERSION").to_owned(),
        seed,
        data_fingerprint: cat.fingerprint.clone(),
        family_name: root.language.name.clone(),
        romanization,
        world,
        root,
        outsiders,
        text_title,
        analysis,
        reconstruction,
        scholarship,
        concepts,
        covering: cat.lexicon.colex.covering.clone(),
        abbreviations,
    }
}
