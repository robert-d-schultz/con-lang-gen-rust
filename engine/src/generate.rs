//! Generating a family from a seed. The family is grown first; then each
//! stage reads what the ones before it made, and returns its own part; and
//! at the end the parts are put together as the record.

use std::collections::{BTreeMap, BTreeSet};

use crate::alternation;
use crate::analysis;
use crate::data::Catalogue;
use crate::family::{Each, Family, Node};
use crate::grammar::terms::INCLUSIVE;
use crate::grow::{Growth, grow};
use crate::history::GrammarEvent;
use crate::language;
use crate::lexicon::catalogue::ConceptId;
use crate::names::{self, LanguageName, Names, PersonalName};
use crate::phonology::inventory::Inventory;
use crate::phonology::orthography::{Orthography, Romanization};
use crate::reconstruction;
use crate::record::{ConceptInfo, FamilyRecord, Language, OutsideLanguage, Rendering};
use crate::rng::{Seed, Stream};
use crate::scholarship;
use crate::sentence::{self, Sentences, Texts};
use crate::statistics;
use crate::writing::{self, Writing};

/// What every concept in the lexicons means.
fn concepts(cat: &Catalogue, family: &Family) -> BTreeMap<ConceptId, ConceptInfo> {
    // 'We' means 'we without you' only beside another word for 'we'.
    let clusivity = family
        .root
        .nodes()
        .iter()
        .all(|n| n.language.lexicon.for_concept(INCLUSIVE).is_some());
    let lexemes = family.languages().flat_map(|(_, l)| &l.lexicon.lexemes);
    let nodes = family.root.nodes();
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
                groups: {
                    let groups = cat.grammar.groups.iter().filter(|(_, g)| g.has(c));
                    groups.map(|(name, _)| name.clone()).collect()
                },
            };
            Some((id.clone(), info))
        })
        .collect()
}

/// The abbreviations that the family's glosses use, with their meanings.
fn abbreviations(
    cat: &Catalogue,
    root: &Node,
    sentences: &Each<Sentences>,
) -> BTreeMap<String, String> {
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
        for c in &node.language.grammar.morphology.categories {
            c.values.iter().for_each(|g| note(&g.0));
        }
        // The history tells of values that came and went too.
        let changes = node.history.iter().flat_map(|h| &h.grammar_changes);
        for c in changes {
            match &c.event {
                GrammarEvent::Grammaticalized { innovations, .. } => {
                    innovations.iter().for_each(|i| note(&i.gram.0));
                }
                GrammarEvent::ValueShifted { from, to, .. } => {
                    note(&from.0);
                    note(&to.0);
                }
                _ => {}
            }
        }
    }
    let words = sentences.values().flat_map(Sentences::all);
    let morphs = words.flat_map(|s| &s.words).flat_map(|w| &w.morphs);
    morphs
        .filter(|m| m.grammatical)
        .for_each(|m| note(&m.gloss));
    cat.grammar
        .abbreviations
        .iter()
        .filter(|(k, _)| used.contains(*k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Draws the romanization of a family, whose neighbours' words are written in
/// it too.
pub(crate) fn romanization(seed: Seed, cat: &Catalogue, family: &Family) -> Romanization {
    let own = family.root.nodes().into_iter();
    let own: Vec<Inventory> = own
        .map(|n| n.language.phonology.inventory.clone())
        .collect();
    let others = family.outsiders.iter();
    let others: Vec<Inventory> = others
        .map(|l| l.language.phonology.inventory.clone())
        .collect();
    let mut all = family.languages();
    let tones = all.any(|(_, l)| !l.phonology.prosody.tones.is_empty());
    Romanization::draw(
        &cat.romanization,
        &own,
        &others,
        tones,
        &mut Stream::new(seed, "romanization"),
    )
}

/// How each language is written by a romanization.
pub(crate) fn orthographies(scheme: &Romanization, family: &Family) -> Each<Orthography> {
    let one = |l: &language::Language| {
        let tonal = !l.phonology.prosody.tones.is_empty();
        scheme.orthography(l.phonology.inventory.all(), tonal)
    };
    let all = family.languages();
    all.map(|(id, l)| (id.to_owned(), one(l))).collect()
}

/// What was made for a language of the family once all of them existed.
struct Made {
    name: LanguageName,
    orthography: Orthography,
    sentences: Sentences,
    personal_names: Vec<PersonalName>,
    writing: Option<Writing>,
}

/// Puts everything about a language together, with what follows from its
/// sounds, words and grammar.
fn describe(cat: &Catalogue, language: language::Language, made: Made) -> Language {
    let lexemes = language.lexicon.lexemes.iter();
    let renderings = lexemes
        .map(|l| {
            let surface = language.phonology.surface(&l.form);
            let rendering = Rendering {
                spelling: made.orthography.spell(&l.form),
                surface: (surface != l.form).then_some(surface),
            };
            (l.id.0, rendering)
        })
        .collect();
    let alternations = alternation::find(&language, cat);
    let statistics = statistics::count(
        &language.phonology.inventory,
        &language.phonology.prosody.tones,
        &language.lexicon,
    );
    let language::Language {
        phonology,
        lexicon,
        grammar,
        formation,
        numerals,
    } = language;
    Language {
        name: made.name.name,
        named_after: made.name.after,
        phonology,
        statistics,
        orthography: made.orthography,
        lexicon,
        renderings,
        grammar,
        formation,
        numerals,
        alternations,
        sentences: made.sentences,
        personal_names: made.personal_names,
        writing: made.writing,
    }
}

/// Takes a language's part of what a stage made.
fn take<T>(from: &mut Each<T>, id: &str) -> T {
    from.remove(id)
        .expect("every stage has a part for each language")
}

/// Generates a whole family record from a seed.
#[must_use]
pub fn generate(seed: Seed, cat: &Catalogue) -> FamilyRecord {
    let Growth {
        family,
        mut world,
        stages,
        alignments,
        causes,
    } = grow(seed, cat);
    let romanization = romanization(seed, cat, &family);
    let mut spelling = orthographies(&romanization, &family);
    let mut names = names::name_all(seed, cat, &family, &spelling, &mut world);
    let Texts {
        title: text_title,
        mut sentences,
    } = sentence::compose_family(seed, cat, &world, &family.root, &spelling);
    let mut writing = writing::write_family(
        seed,
        cat,
        &world,
        &family,
        &stages,
        &mut sentences,
        &romanization,
    );
    let written = writing.keys().cloned().collect();
    let of = (&family, &spelling);
    names::name_ancestors(seed, cat, of, &world, written, &mut names);
    let Names {
        languages: mut names,
        mut people,
        ..
    } = names;
    let analysis = analysis::analyse(cat, &family.root, &alignments, &causes);
    let reconstruction = reconstruction::check(
        &cat.scholarship.reconstruction,
        &cat.sound_changes,
        &family.root,
        &analysis,
    );
    let known = scholarship::Known {
        names: &names,
        spelling: &spelling,
        writing: &writing,
        world: &world,
    };
    let scholarship = scholarship::compose(seed, cat, &family.root, known);
    let concepts = concepts(cat, &family);
    let abbreviations = abbreviations(cat, &family.root, &sentences);

    let Family { root, outsiders } = family;
    let root = root.map(&mut |id, language| {
        let made = Made {
            name: take(&mut names, id),
            orthography: take(&mut spelling, id),
            sentences: take(&mut sentences, id),
            personal_names: take(&mut people, id),
            writing: writing.remove(id),
        };
        describe(cat, language, made)
    });
    let outsiders = outsiders
        .into_iter()
        .map(|l| OutsideLanguage {
            name: take(&mut names, &l.id).name,
            inventory: l.language.phonology.inventory,
            orthography: take(&mut spelling, &l.id),
            lexicon: l.language.lexicon,
            writing: writing.remove(&l.id),
            id: l.id,
        })
        .collect();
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
        uses: cat.grammar.uses.clone(),
    }
}
