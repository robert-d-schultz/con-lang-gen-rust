//! Completing a language: what follows from its sounds, words and grammar,
//! however it came by them. The proto-language and every daughter end here,
//! so that they are described alike.

use std::collections::BTreeSet;

use crate::alternation;
use crate::data::Catalogue;
use crate::grammar::{Grammar, Process};
use crate::lexicon::Lexicon;
use crate::lexicon::formation::{WordFormation, Workshop};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::numerals::Numerals;
use crate::phonology::allophony::{self, AllophonicRule};
use crate::phonology::harmony::Harmony;
use crate::phonology::inventory::Inventory;
use crate::phonology::orthography::{Orthography, Romanization};
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::Prosody;
use crate::phonology::segment::Segment;
use crate::phonology::vowel_space;
use crate::phonology::word::Word;
use crate::phonology::word_frame;
use crate::record::{Language, Phonology, Rendering};
use crate::rng::{Seed, Stream};
use crate::sentence::Sentences;
use crate::statistics;

impl<'a> FormMaker<'a> {
    /// The maker of a finished language's forms.
    #[must_use]
    pub fn of(cat: &'a Catalogue, language: &'a Language) -> Self {
        Self {
            words: &cat.phonology.words,
            frequency: &cat.phonology.segment_frequency,
            inventory: &language.phonology.inventory,
            phonotactics: &language.phonology.phonotactics,
            prosody: &language.phonology.prosody,
            harmony: language.phonology.harmony.as_ref(),
        }
    }
}

impl<'a> Workshop<'a> {
    /// That of a finished language, which has the node id `id`.
    #[must_use]
    pub fn of(cat: &'a Catalogue, language: &'a Language, id: &'a str) -> Self {
        Self {
            maker: FormMaker::of(cat, language),
            formation: &language.formation,
            lexicon: &language.lexicon,
            longest: cat.formation.longest,
            id,
        }
    }
}

/// Every segment that occurs in the language's phonemic forms: lexemes,
/// affixes, paradigm cells and the question particle.
#[must_use]
pub fn occurring_segments(
    lexicon: &Lexicon,
    grammar: &Grammar,
    formation: &WordFormation,
) -> BTreeSet<Segment> {
    let mut set: BTreeSet<Segment> = lexicon
        .lexemes
        .iter()
        .flat_map(|l| l.form.segments())
        .collect();
    for e in &grammar.morphology.exponents {
        set.extend(e.shapes().flat_map(|m| m.0.iter().copied()));
    }
    for s in &grammar.morphology.suppletive {
        set.extend(s.stem.segments());
    }
    for p in grammar
        .morphology
        .exponents
        .iter()
        .filter_map(|e| e.process.as_ref())
    {
        if let Process::StemChange { pairs, .. } = p {
            set.extend(pairs.iter().map(|p| p.to));
        }
    }
    for a in &formation.affixes {
        set.extend(a.form.0.iter().copied());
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

impl Language {
    /// Spells every word by the family's romanization.
    pub(crate) fn romanize(&mut self, scheme: &Romanization) {
        let tonal = !self.phonology.prosody.tones.is_empty();
        self.orthography = scheme.orthography(self.phonology.inventory.all(), tonal);
        for l in &self.lexicon.lexemes {
            if let Some(r) = self.renderings.get_mut(&l.id.0) {
                r.spelling = self.orthography.spell(&l.form);
            }
        }
    }
}

/// A language's sounds, words and grammar, from which the rest follows.
pub(crate) struct Draft {
    pub inventory: Inventory,
    pub phonotactics: Phonotactics,
    pub prosody: Prosody,
    pub harmony: Option<Harmony>,
    pub allophony: Vec<AllophonicRule>,
    pub lexicon: Lexicon,
    pub grammar: Grammar,
    pub formation: WordFormation,
    pub numerals: Numerals,
}

impl Draft {
    /// Measures the vowels, and pronounces every word. `id` is
    /// the language's node id, which names its random streams. The
    /// romanization, the name, the sentences and the writing wait until the
    /// whole family exists.
    pub(crate) fn finish(self, seed: Seed, cat: &Catalogue, id: &str) -> Language {
        let Self {
            inventory,
            phonotactics,
            prosody,
            harmony,
            allophony,
            lexicon,
            grammar,
            formation,
            numerals,
        } = self;
        let words: Vec<&Word> = lexicon.lexemes.iter().map(|l| &l.form).collect();
        let vowel_space = vowel_space::generate(
            &cat.phonology.vowel_space,
            &inventory,
            &mut Stream::new(seed, &format!("{id}/phonology/vowel-space")),
        );
        let vowel_allophones = vowel_space::allophones(
            &cat.phonology.vowel_space,
            &vowel_space,
            &allophony::vowel_changes(&allophony, &words, word_frame(&phonotactics, &prosody)),
        );
        let renderings = lexicon
            .lexemes
            .iter()
            .map(|l| {
                let surface = allophony::surface(&allophony, &phonotactics, &prosody, &l.form);
                let rendering = Rendering {
                    spelling: String::new(),
                    surface: (surface != l.form).then_some(surface),
                };
                (l.id.0, rendering)
            })
            .collect();
        let statistics = statistics::count(&inventory, &prosody.tones, &lexicon);
        let mut language = Language {
            name: String::new(),
            phonology: Phonology {
                inventory,
                phonotactics,
                prosody,
                harmony,
                allophony,
                vowel_space,
                vowel_allophones,
                statistics,
            },
            orthography: Orthography::default(),
            lexicon,
            renderings,
            grammar,
            formation,
            numerals,
            alternations: Vec::new(),
            sentences: Sentences::default(),
            personal_names: Vec::new(),
            writing: None,
            named_after: None,
        };
        language.alternations = alternation::find(&language, cat);
        language
    }
}
