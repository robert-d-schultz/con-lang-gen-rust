//! The proto-language: drawn from the catalogues, where every other
//! language is grown from its parent (see [`crate::history`]).

use std::collections::BTreeSet;

use crate::data::Catalogue;
use crate::grammar;
use crate::grammar::Lever;
use crate::grammar::construction::{Construction, Pattern};
use crate::grammar::terms::MorphType;
use crate::language::{Language, occurring_segments};
use crate::lexicon::catalogue::{Concept, ConceptId};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{self, formation, numerals};
use crate::phonology::inventory::{self, Inventory};
use crate::phonology::phonotactics::{self, Phonotactics};
use crate::phonology::segment::Segment;
use crate::phonology::tone::{self, tones_of};
use crate::phonology::word::Word;
use crate::phonology::word_frame;
use crate::phonology::{Sounds, allophony, harmony, prosody};
use crate::rng::{Seed, Stream};

/// Restricts the inventory and phonotactics to the segments in use, so the
/// inventory is exactly the set of occurring segments (an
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

/// Generates the proto-language, whose speakers know nothing of the concepts
/// in `unknown`.
pub(crate) fn generate(seed: Seed, cat: &Catalogue, unknown: &BTreeSet<ConceptId>) -> Language {
    let stream = |name: &str| Stream::new(seed, &format!("proto/{name}"));
    let inventory = inventory::generate(&cat.phonology, &mut stream("phonology/inventory"));
    let inventory = inventory::geminates(
        &cat.phonology,
        &inventory,
        &mut stream("phonology/geminates"),
    );
    let mut phonotactics = phonotactics::generate(
        &cat.phonology,
        &inventory,
        &mut stream("phonology/phonotactics"),
    );
    let mut prosody = prosody::generate(&cat.phonology, &mut stream("phonology/prosody"));
    let harmony = harmony::generate(
        &cat.phonology.harmony,
        &inventory,
        &mut stream("phonology/harmony"),
    );
    let maker = FormMaker {
        words: &cat.phonology.words,
        frequency: &cat.phonology.segment_frequency,
        inventory: &inventory,
        phonotactics: &phonotactics,
        prosody: &prosody,
        harmony: harmony.as_ref(),
    };
    let mut lexicon = lexicon::generate(&cat.lexicon, &maker, seed, "proto/lexicon");
    for l in &mut lexicon.lexemes {
        l.concepts.retain(|c| !unknown.contains(c));
    }
    lexicon.lexemes.retain(|l| !l.concepts.is_empty());
    if stream("grammar/pronouns/inclusive").chance(cat.grammar.pronouns.inclusive) {
        let called = |c: &Concept| c.only_with_clusivity;
        lexicon::add_called_for(
            &cat.lexicon,
            &called,
            &maker,
            seed,
            "proto/lexicon",
            &mut lexicon,
        );
    }
    let mut grammar = grammar::generate(&cat.grammar, &lexicon, &maker, &stream);
    grammar::draw_linkers(
        &cat.grammar,
        &mut grammar.syntax,
        &mut stream("grammar/linkers"),
    );
    let words = (&cat.grammar, &cat.functions);
    grammar::draw_function_words(words, &mut grammar, (&lexicon, &maker), &stream);
    let mut formation_rng = stream("formation");
    let follows = formation_rng.chance(cat.formation.follows_genitive);
    let head_last = grammar.syntax.is(Lever::GenitiveFirst) == follows;
    let formation = formation::generate(
        &cat.formation,
        &maker,
        (grammar.morphology.suffixing, head_last),
        &mut formation_rng,
    );
    grammar::draw_constructions(words, &mut grammar, &formation, &stream);
    // The words that the grammar asks for.
    let reflexive = grammar.syntax.reflexive.as_ref();
    let two_roots = grammar.syntax.pattern(Construction::VerbPairs) == Some(Pattern::TwoRoots);
    let called = |c: &Concept| {
        (c.only_as_reflexive && reflexive == Some(&c.id)) || (two_roots && c.with_object.is_some())
    };
    let stem = "proto/lexicon";
    lexicon::add_called_for(&cat.lexicon, &called, &maker, seed, stem, &mut lexicon);
    let mut numerals = numerals::generate(
        &cat.numerals,
        &cat.lexicon,
        &maker,
        (seed, "proto/numerals"),
        &mut lexicon,
    );
    formation::build(
        &cat.formation,
        &cat.lexicon,
        (maker, &formation),
        (seed, "proto/formation"),
        &mut lexicon,
    );
    numerals::fuse_some(
        &cat.numerals,
        &cat.lexicon,
        &maker,
        &mut stream("numerals/fused"),
        &mut lexicon,
        &mut numerals,
    );

    grammar::inflection::assign(
        &cat.grammar,
        &cat.lexicon,
        &grammar.morphology,
        (seed, "proto/inflection"),
        &mut lexicon,
    );
    if grammar.morphology.kind != MorphType::Isolating {
        grammar.morphology.suppletive = grammar::inflection::draw_suppletion(
            &cat.grammar,
            &lexicon,
            &cat.lexicon,
            &maker,
            &grammar.morphology,
            &mut stream("grammar/suppletion"),
        );
    }
    grammar::show(&mut grammar, &lexicon, &cat.lexicon, &maker);

    let used = occurring_segments(&lexicon, &grammar, &formation);
    let inventory = prune(cat, &inventory, &mut phonotactics, &used);

    let harmony = harmony.and_then(|h| h.among(&inventory));

    let words: Vec<&Word> = lexicon.lexemes.iter().map(|l| &l.form).collect();
    prosody.secondary = prosody::secondary(
        &cat.phonology,
        &prosody::stress_places(words.iter().copied()),
        &mut stream("phonology/rhythm"),
    );
    prosody.tone_rules = tone::generate(
        &cat.allophony.tone,
        &cat.allophony.tone_rules,
        &prosody.tones,
        &words.iter().map(|w| tones_of(w)).collect::<Vec<_>>(),
        &mut stream("phonology/tone-rules"),
    );
    let allophony = allophony::generate(
        &cat.allophony,
        &inventory,
        word_frame(&phonotactics, &prosody),
        &words,
        &mut stream("phonology/allophony"),
    );
    let sounds = Sounds {
        inventory,
        phonotactics,
        prosody,
        harmony,
        allophony,
    };
    Language {
        phonology: sounds.measured(
            &cat.phonology.vowel_space,
            &words,
            &mut stream("phonology/vowel-space"),
        ),
        lexicon,
        grammar,
        formation,
        numerals,
    }
}
