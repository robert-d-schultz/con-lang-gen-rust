//! A language: its sounds, words and grammar. This is what a branch changes
//! and what a daughter gets from its parent. What follows from it, and what
//! is made for it once the family exists, is no part of it: each of those
//! comes from a module of its own, and [`crate::record`] puts them together.

use std::collections::BTreeSet;

use crate::data::Catalogue;
use crate::grammar::{Grammar, Process};
use crate::lexicon::Lexicon;
use crate::lexicon::formation::{WordFormation, Workshop};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::numerals::Numerals;
use crate::phonology::Phonology;
use crate::phonology::segment::Segment;

/// A language by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    pub phonology: Phonology,
    pub lexicon: Lexicon,
    pub grammar: Grammar,
    /// How it makes new words from its own.
    pub formation: WordFormation,
    pub numerals: Numerals,
}

impl<'a> FormMaker<'a> {
    /// The maker of a language's forms.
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
    /// That of a language, which has the node id `id`.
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
