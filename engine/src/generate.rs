//! Generating a family from a seed.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::Catalogue;
use crate::grammar::{self, Grammar};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{self, Lexeme, Lexicon};
use crate::phonology::inventory::{self, Inventory};
use crate::phonology::phonotactics::{self, Phonotactics};
use crate::phonology::segment::Segment;
use crate::phonology::word::Word;
use crate::phonology::{allophony, orthography, prosody, vowel_space};
use crate::record::{ConceptInfo, FamilyRecord, Language, LanguageNode, Phonology, Rendering};
use crate::rng::{Seed, Stream};

/// Every segment that occurs in the language's phonemic forms: lexemes,
/// affixes and paradigm cells.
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
        .map_or_else(
            || "?".to_owned(),
            |c| {
                // The first word of the gloss, as Leipzig glosses use one word.
                c.gloss
                    .split([',', ' ', '('])
                    .next()
                    .unwrap_or(&c.gloss)
                    .to_owned()
            },
        )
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
    let lexicon = lexicon::generate(&cat.lexicon, &maker, seed, "proto/lexicon");
    let gloss_of = |l: &Lexeme| gloss(cat, l);
    let grammar = grammar::generate(
        &cat.grammar,
        &lexicon,
        &gloss_of,
        &maker,
        &mut stream("grammar"),
    );

    let used = occurring_segments(&lexicon, &grammar);
    let inventory = prune(cat, &inventory, &mut phonotactics, &used);

    let words: Vec<&Word> = lexicon.lexemes.iter().map(|l| &l.form).collect();
    let allophony =
        allophony::generate(cat, &inventory, &words, &mut stream("phonology/allophony"));
    let vowel_space = vowel_space::generate(
        &cat.phonology.vowel_space,
        &inventory,
        &mut stream("phonology/vowel-space"),
    );
    let vowel_allophones = vowel_space::allophones(
        &cat.phonology.vowel_space,
        &vowel_space,
        &allophony::vowel_changes(&allophony, &words),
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

    // A people's name for itself very often means "people" or "person".
    let name = lexicon
        .for_concept("person")
        .map_or_else(|| "Proto".to_owned(), |l| orthography.spell_name(&l.form));

    Language {
        name,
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
    }
}

/// Generates a whole family record from a seed.
#[must_use]
pub fn generate(seed: Seed, cat: &Catalogue) -> FamilyRecord {
    let proto = proto_language(seed, cat);
    let family_name = proto.name.clone();
    let (daughter, history) = crate::history::evolve(seed, cat, &proto, "a");

    let concepts: BTreeMap<_, _> = proto
        .lexicon
        .lexemes
        .iter()
        .flat_map(|l| l.concepts.iter())
        .filter_map(|id| {
            cat.lexicon.concept(id).map(|c| {
                (
                    id.clone(),
                    ConceptInfo {
                        gloss: c.gloss.clone(),
                        pos: c.pos,
                        field: c.field.clone(),
                        swadesh: c.swadesh,
                    },
                )
            })
        })
        .collect();

    let mut used_grams: BTreeSet<String> = BTreeSet::new();
    for c in &proto.grammar.morphology.categories {
        for g in &c.values {
            used_grams.extend(g.0.split('.').map(str::to_owned));
            // Person-number values like 1SG gloss as 1 + SG.
            let (digits, rest) =
                g.0.split_at(g.0.find(|c: char| !c.is_ascii_digit()).unwrap_or(0));
            if !digits.is_empty() {
                used_grams.insert(digits.to_owned());
                used_grams.extend(rest.split('.').map(str::to_owned));
            }
        }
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
        root: LanguageNode {
            id: "proto".to_owned(),
            language: proto,
            history: None,
            children: vec![LanguageNode {
                id: "a".to_owned(),
                language: daughter,
                history: Some(history),
                children: Vec::new(),
            }],
        },
        concepts,
        abbreviations,
    }
}
