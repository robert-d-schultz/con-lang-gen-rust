//! Growing the languages of a family: the tree and the world are drawn, the
//! proto-language made, and every other language grown from its parent.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Catalogue;
use crate::family::{Each, Family, Node, Outsider};
use crate::grammar::Lever;
use crate::history::loans::{Exposure, Model};
use crate::history::{self, Alignments, Branch, Causes, Evolved, GrammarEvent, History, Stage};
use crate::language::Language;
use crate::lexicon::Lexeme;
use crate::lexicon::catalogue::ConceptId;
use crate::phonology::word::Word;
use crate::proto;
use crate::rng::{Probability, Seed, Stream};
use crate::tree::{self, Shape};
use crate::world::{self, Meeting, People, Relation, World};

/// A family as it was grown, with what is known of how.
pub(crate) struct Growth {
    pub family: Family,
    pub world: World,
    /// The forms of the words of each language but the first at the ends of
    /// its branch's epochs.
    pub stages: Each<Vec<Stage>>,
    /// Its inherited words aligned with their etyma in its parent.
    pub alignments: Each<Alignments>,
    /// What changed their sounds.
    pub causes: Each<Causes>,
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
    causes: Causes,
}

/// What a people met of its neighbours: the words of each as they were when
/// the contact began, and what it had changed.
fn exposures(
    cat: &Catalogue,
    world: &World,
    outside: &[Outsider],
    grown: &BTreeMap<String, Grown>,
    parents: &BTreeMap<&str, &str>,
    (borrower, start_bp, end_bp): (&str, u32, u32),
) -> Vec<Exposure> {
    let epoch_years = cat.sound_changes.timing.epoch_years;
    // Short rule leaves little behind.
    let realms = &cat.world.realms;
    let under = |lender: &str| {
        let times = world.rules_over(borrower, (start_bp, end_bp));
        let theirs = times.iter().filter(|r| r.ruler == lender);
        let years: u32 = theirs.map(|r| r.from_bp - r.to_bp).sum();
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
fn models_of(l: &Outsider) -> BTreeMap<ConceptId, Model> {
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
    let lexemes = l.language.lexicon.lexemes.iter();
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

/// Makes the languages of the peoples of other families, which stay as they
/// are.
fn outside_languages(seed: Seed, cat: &Catalogue, world: &World) -> Vec<Outsider> {
    let one = |p: &People| {
        let mut rng = Stream::derive(seed, "outsiders", &p.language);
        let own = Seed(rng.next_u64());
        Outsider {
            id: p.language.clone(),
            language: proto::generate(own, cat, &unknown(own, cat, world, &p.language)),
        }
    };
    world.outsiders.iter().map(one).collect()
}

/// Evolves every language of the drawn tree. A language comes after its
/// parent and after the language it borrows from, and otherwise in the order
/// of the tree. New words are numbered in that order.
fn grow_branches(
    seed: Seed,
    cat: &Catalogue,
    proto: Language,
    shape: &Shape,
    world: &World,
    outside: &[Outsider],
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
fn assemble(shape: &Shape, grown: &mut BTreeMap<String, Grown>) -> Option<Node> {
    let g = grown.remove(&shape.id)?;
    Some(Node {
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

/// The first language of a seed's family, without its descendants.
#[must_use]
pub fn proto_language(seed: Seed, cat: &Catalogue) -> Language {
    let (shape, world) = setting(seed, cat);
    proto::generate(seed, cat, &unknown(seed, cat, &world, &shape.id))
}

/// Grows the family of a seed.
#[must_use]
pub(crate) fn grow(seed: Seed, cat: &Catalogue) -> Growth {
    let (shape, world) = setting(seed, cat);
    let proto = proto::generate(seed, cat, &unknown(seed, cat, &world, &shape.id));
    let outsiders = outside_languages(seed, cat, &world);
    let mut grown = grow_branches(seed, cat, proto, &shape, &world, &outsiders);
    let (mut stages, mut alignments, mut causes) = (Each::new(), Each::new(), Each::new());
    for (id, g) in grown.iter_mut().filter(|(_, g)| g.history.is_some()) {
        stages.insert(id.clone(), std::mem::take(&mut g.stages));
        alignments.insert(id.clone(), std::mem::take(&mut g.alignments));
        causes.insert(id.clone(), std::mem::take(&mut g.causes));
    }
    let root = assemble(&shape, &mut grown).expect("the proto-language is always grown");
    Growth {
        family: Family { root, outsiders },
        world,
        stages,
        alignments,
        causes,
    }
}
