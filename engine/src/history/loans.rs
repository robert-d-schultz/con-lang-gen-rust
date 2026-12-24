//! Loanwords (DESIGN.md "Lexical change", "M7 as built"): words a people
//! takes from its neighbours when its branch begins.
//!
//! A word is borrowed as its lender said it at the time. The borrowers say
//! it with their own sounds and syllables, and from then on it goes through
//! every sound law of the branch. It has missed the laws of the borrower's
//! past, though, and shows those of the lender's, which is how a loan
//! between related languages is told from an inherited word.

use std::collections::{BTreeMap, BTreeSet};

use super::StageUnit;
use super::lexical::{LexicalChange, Span, Successor, protected_lexemes};
use crate::data::Catalogue;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::forms::FormMaker;
use crate::phonology::segment::{Segment, distance, is_geminate};
use crate::phonology::word::{Tone, Word};
use crate::record::Language;
use crate::rng::{Probability, Seed, Stream};

/// A lender's word at the time of the contact.
#[derive(Clone, Debug)]
pub struct Model {
    pub lexeme: LexemeId,
    pub units: Vec<StageUnit>,
    /// Its form, for the record.
    pub form: Word,
}

/// A people's contact with a lender, as the borrowing language sees it.
#[derive(Clone, Debug)]
pub struct Exposure {
    /// The lender's node id.
    pub lender: String,
    /// How much is borrowed, in percent of the usual.
    pub percent: u32,
    /// What the lender's people knows best.
    pub specialties: BTreeSet<ConceptId>,
    /// The lender's word for each concept.
    pub words: BTreeMap<ConceptId, Model>,
}

/// The chance that a concept's word is borrowed.
fn chance(cat: &Catalogue, field: &str, concept: &ConceptId, exposure: &Exposure) -> Probability {
    let base = cat.world.loans.get(field).copied();
    let factor = if exposure.specialties.contains(concept) {
        cat.world.specialties.factor
    } else {
        1
    };
    base.unwrap_or(Probability::NEVER)
        .scaled(u64::from(factor) * u64::from(exposure.percent), 100)
}

/// A foreign word as a language says it: each sound is replaced by the
/// likest of its own, and the whole is made to fit its syllables, stress
/// and tones.
#[must_use]
pub fn adapt(maker: &FormMaker<'_>, units: &[StageUnit]) -> Word {
    let own: Vec<Segment> = maker.inventory.all().collect();
    let vowel = |i: Option<usize>| {
        i.and_then(|i| units.get(i))
            .is_some_and(|u| u.seg.is_vowel())
    };
    let segs: Vec<Segment> = units
        .iter()
        .enumerate()
        .map(|(i, u)| {
            // A geminate is only taken for one, and only between vowels.
            let long = is_geminate(u.seg) && vowel(i.checked_sub(1)) && vowel(Some(i + 1));
            own.iter()
                .copied()
                .min_by_key(|&s| (is_geminate(s) && !long, distance(u.seg, s), s))
                .unwrap_or(u.seg)
        })
        .collect();
    let tones: Vec<Option<Tone>> = units
        .iter()
        .filter(|u| u.seg.is_vowel())
        .map(|u| u.tone.filter(|t| maker.prosody.tones.contains(t)))
        .collect();
    maker.finish(&maker.harmonized(segs), &tones, None)
}

/// Draws the words borrowed at the start of a branch, in concept-list order.
/// Words that would sound like one the language has are not borrowed, which
/// leaves out cognates that are still the same.
#[must_use]
pub fn draw(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    span: &Span,
    exposure: &Exposure,
) -> Vec<LexicalChange> {
    let Some(first) = span.epochs.first() else {
        return Vec::new();
    };
    let mut rng = Stream::new(seed, &format!("{}/lexicon/loans", span.id));
    let protected = protected_lexemes(parent);
    let kin = cat.lexicon.kin();
    let maker = FormMaker::of(cat, parent);
    let mut used: BTreeSet<String> = parent
        .lexicon
        .lexemes
        .iter()
        .map(|l| l.form.phonemes())
        .collect();
    let mut next = span.first_id;
    let mut changes = Vec::new();
    for concept in &cat.lexicon.concepts {
        let taken = rng.chance(chance(cat, &concept.field, &concept.id, exposure));
        let (Some(old), Some(model)) = (
            parent.lexicon.for_concept(&concept.id.0),
            exposure.words.get(&concept.id),
        ) else {
            continue;
        };
        // A term that several relatives share is not borrowed for one.
        let shared = old.concepts.iter().filter(|c| kin.contains(c)).count() > 1;
        let kept = shared
            || protected.contains(&old.id)
            || cat.lexical_change.protected_fields.contains(&concept.field);
        if !taken || kept {
            continue;
        }
        let source = adapt(&maker, &model.units);
        if !used.insert(source.phonemes()) {
            continue;
        }
        changes.push(LexicalChange {
            concept: concept.id.clone(),
            epoch: 1,
            date_bp: first.start_bp,
            old: Some(old.id),
            new: LexemeId(next),
            successor: Successor::Loan {
                source,
                from: exposure.lender.clone(),
                word: model.lexeme,
                model: model.form.clone(),
            },
        });
        next += 1;
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phonology::ipa::parse_segments;

    fn units(s: &str) -> Vec<StageUnit> {
        let segs = parse_segments(s).expect("parses");
        segs.into_iter()
            .map(|seg| StageUnit {
                seg,
                tone: None,
                source: None,
            })
            .collect()
    }

    /// Whatever the word, its borrowed form is one the language could have.
    #[test]
    fn adapted_words_fit_the_language() {
        let cat = Catalogue::load_default().expect("data loads");
        for seed in 0..20 {
            let language = crate::proto_language(Seed(seed), &cat);
            let maker = FormMaker::of(&cat, &language);
            for foreign in ["θaʒ", "strɛŋk", "y", "qʼoːɬi", "mbatu", "ãeo"] {
                let word = adapt(&maker, &units(foreign));
                assert!(
                    language.phonology.phonotactics.word_ok(&word),
                    "seed {seed}: {foreign} gives {word}"
                );
                let known = |s: &Segment| language.phonology.inventory.contains(*s);
                assert!(word.segments().iter().all(known), "seed {seed}: {word}");
            }
        }
    }

    #[test]
    fn a_word_that_fits_already_is_kept() {
        let cat = Catalogue::load_default().expect("data loads");
        let language = crate::proto_language(Seed(3), &cat);
        let maker = FormMaker::of(&cat, &language);
        for l in &language.lexicon.lexemes {
            let own: Vec<StageUnit> = super::super::form::units_of(&l.form, 0)
                .iter()
                .map(|u| StageUnit {
                    seg: u.seg,
                    tone: u.tone,
                    source: None,
                })
                .collect();
            assert_eq!(adapt(&maker, &own).phonemes(), l.form.phonemes());
        }
    }

    /// Borrowed as often as the data say: society far more than the body,
    /// and more from a dominant people.
    #[test]
    fn loan_rates_match_the_data() {
        let cat = Catalogue::load_default().expect("data loads");
        let parent = crate::proto_language(Seed(7), &cat);
        // A lender whose every word is unlike the borrower's and unlike the
        // others: four syllables of the borrower's sounds.
        let inventory = &parent.phonology.inventory;
        let onsets: Vec<Segment> = inventory.consonants.iter().copied().take(6).collect();
        let vowels: Vec<Segment> = inventory.vowels.iter().copied().take(3).collect();
        let (c, v) = (onsets.len(), vowels.len());
        let foreign = |n: usize| -> Vec<StageUnit> {
            let digit = |k: u32| n / (c * v).pow(k) % (c * v);
            let syllable = |d: usize| [onsets[d % c], vowels[d / c]];
            let segs = (0..4).flat_map(|k| syllable(digit(k)));
            segs.map(|seg| StageUnit {
                seg,
                tone: None,
                source: None,
            })
            .collect()
        };
        let mut exposure = Exposure {
            lender: "x".to_owned(),
            percent: 250,
            specialties: BTreeSet::new(),
            words: BTreeMap::new(),
        };
        let mut expected = 0u64;
        let protected = protected_lexemes(&parent);
        let kin = cat.lexicon.kin();
        for (n, c) in cat.lexicon.concepts.iter().enumerate() {
            let Some(l) = parent.lexicon.for_concept(&c.id.0) else {
                continue;
            };
            let shared = l.concepts.iter().filter(|c| kin.contains(c)).count() > 1;
            if shared || protected.contains(&l.id) || c.field == "colour" {
                continue;
            }
            let model = Model {
                lexeme: LexemeId(9999),
                units: foreign(n),
                form: "ka".parse().expect("parses"),
            };
            exposure.words.insert(c.id.clone(), model);
            expected += 100 * u64::from(chance(&cat, &c.field, &c.id, &exposure).ppm());
        }
        let drawn: u64 = (0..100)
            .map(|s| {
                let span = Span {
                    id: format!("test{s}"),
                    parent: "proto".to_owned(),
                    epochs: vec![super::super::lexical::Epoch {
                        start_bp: 1000,
                        years: 500,
                    }],
                    first_id: 10_000,
                };
                draw(Seed(s), &cat, &parent, &span, &exposure).len() as u64
            })
            .sum();
        let expected = expected / 1_000_000;
        assert!(expected > 1000, "{expected}");
        assert!(
            drawn.abs_diff(expected) * 10 < expected,
            "drawn {drawn}, expected {expected}"
        );
    }
}
