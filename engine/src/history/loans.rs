//! Loanwords (docs/parts/words.md): words a people
//! takes from its neighbours when its branch begins.
//!
//! A word is borrowed as its lender said it at the time. The borrowers say
//! it with their own sounds and syllables, and from then on it goes through
//! every sound law of the branch. It has missed the laws of the borrower's
//! past, though, and shows those of the lender's, which is how a loan
//! between related languages is told from an inherited word.

use std::collections::{BTreeMap, BTreeSet};

use super::StageUnit;
use super::events::{LexicalChange, Span, Successor};
use crate::data::Catalogue;
use crate::grammar::Lever;
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::ConceptId;
use crate::lexicon::forms::FormMaker;
use crate::phonology::segment::{Segment, distance, is_geminate, is_like_consonant};
use crate::phonology::word::{Tone, Word};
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
    /// The fields of which more is borrowed than that, in percent of it.
    pub fields: BTreeMap<String, u32>,
    /// What the lender's people knows best.
    pub specialties: BTreeSet<ConceptId>,
    /// The lender's word for each concept.
    pub words: BTreeMap<ConceptId, Model>,
    /// The epoch of the borrower's branch that the contact began in, counted
    /// from 1.
    pub epoch: u32,
    /// Whether the lender was the dominant people.
    pub dominant: bool,
    /// The lender's sound laws, each with its date.
    pub laws: Vec<(String, u32)>,
    /// How the lender's syntax was set at the time.
    pub settings: BTreeMap<Lever, bool>,
}

/// The borrowing language as an epoch begins.
pub(super) struct Ground<'a> {
    pub parent: &'a Language,
    pub protected: &'a BTreeSet<LexemeId>,
    /// Which lexeme expresses each concept.
    pub owner: &'a BTreeMap<ConceptId, LexemeId>,
    /// What its speakers have just got to know.
    pub met: &'a BTreeSet<ConceptId>,
    pub epoch: u32,
    pub date_bp: u32,
}

/// The chance that a concept's word is borrowed.
fn chance(cat: &Catalogue, field: &str, concept: &ConceptId, exposure: &Exposure) -> Probability {
    let base = cat.world.loans.get(field).copied();
    let factor = if exposure.specialties.contains(concept) {
        cat.world.specialties.factor
    } else {
        1
    };
    let more = exposure.fields.get(field).copied().unwrap_or(100);
    let percent = u64::from(exposure.percent) * u64::from(more);
    base.unwrap_or(Probability::NEVER)
        .scaled(u64::from(factor) * percent, 10_000)
}

/// A foreign word as a language says it: each sound is replaced by the
/// likest of its own, and the whole is made to fit its syllables, stress
/// and tones.
#[must_use]
pub fn adapt(maker: &FormMaker<'_>, units: &[StageUnit]) -> Word {
    let own: Vec<Segment> = maker.inventory.all().collect();
    // Whether the lender has one long consonant or two short ones is all the
    // same to a foreign ear.
    let mut heard: Vec<StageUnit> = Vec::new();
    for u in units {
        match heard.last_mut() {
            Some(last) if is_like_consonant(last.seg, u.seg) => {
                last.seg = last.seg.consonant_of_length(true).unwrap_or(last.seg);
            }
            _ => heard.push(*u),
        }
    }
    let units = heard;
    let vowel = |i: Option<usize>| {
        i.and_then(|i| units.get(i))
            .is_some_and(|u| u.seg.is_vowel())
    };
    let mut segs: Vec<Segment> = units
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
    segs.dedup_by(|b, a| is_like_consonant(*a, *b));
    maker.finish(&maker.harmonized(segs), &tones, None)
}

/// Draws the words borrowed in the epoch in which a contact begins, in
/// concept-list order. Words that would sound like one the language has are
/// not borrowed, which leaves out cognates that are still the same. After the
/// first epoch the forms are provisional: how the words are said then shows
/// only once the laws before it have run.
pub(super) fn draw(
    seed: Seed,
    cat: &Catalogue,
    span: &Span,
    ground: &Ground<'_>,
    exposure: &Exposure,
    used: &mut BTreeSet<String>,
    next: &mut u32,
) -> Vec<LexicalChange> {
    let epoch = ground.epoch;
    let name = match epoch {
        1 => format!("{}/lexicon/loans", span.id),
        _ => format!("{}/lexicon/loans/{epoch}", span.id),
    };
    let mut rng = Stream::new(seed, &name);
    let kin = cat.lexicon.kin();
    let maker = FormMaker::of(cat, ground.parent);
    let mut changes = Vec::new();
    for concept in &cat.lexicon.concepts {
        let old = ground.owner.get(&concept.id).copied();
        // A word that the language has no use for takes no draw.
        if old.is_none() && (concept.only_as_reflexive || concept.with_object.is_some()) {
            continue;
        }
        let new = old.is_none() && ground.met.contains(&concept.id) && epoch == 1;
        let new = new && cat.world.loans.contains_key(&concept.field);
        let taken = rng.chance(if new {
            cat.world.new_lands.borrowed
        } else {
            chance(cat, &concept.field, &concept.id, exposure)
        });
        let Some(model) = exposure.words.get(&concept.id) else {
            continue;
        };
        if !taken || (old.is_none() && !new) {
            continue;
        }
        // A term that several relatives share is not borrowed for one.
        let sharing = ground.owner.iter().filter(|(_, l)| Some(**l) == old);
        let shared = old.is_some() && sharing.filter(|(c, _)| kin.contains(*c)).count() > 1;
        let kept = shared
            || old.is_some_and(|l| ground.protected.contains(&l))
            || cat.lexical_change.protected_fields.contains(&concept.field);
        if kept {
            continue;
        }
        let source = adapt(&maker, &model.units);
        if !used.insert(source.phonemes()) {
            continue;
        }
        changes.push(LexicalChange {
            concept: concept.id.clone(),
            epoch,
            date_bp: ground.date_bp,
            old,
            new: LexemeId(*next),
            successor: Successor::Loan {
                source,
                from: exposure.lender.clone(),
                word: model.lexeme,
                missed: Vec::new(),
                model: model.form.clone(),
            },
        });
        *next += 1;
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::super::lexical::protected_lexemes;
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
            fields: BTreeMap::from([("society".to_owned(), 150)]),
            specialties: BTreeSet::new(),
            words: BTreeMap::new(),
            epoch: 1,
            dominant: true,
            laws: Vec::new(),
            settings: BTreeMap::new(),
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
        let owner = parent.lexicon.owners();
        let used = parent.lexicon.forms_in_use();
        let ground = Ground {
            parent: &parent,
            protected: &protected,
            owner: &owner,
            met: &BTreeSet::new(),
            epoch: 1,
            date_bp: 1000,
        };
        let drawn: u64 = (0..100)
            .map(|s| {
                let span = Span {
                    id: format!("test{s}"),
                    parent: "proto".to_owned(),
                    epochs: vec![crate::history::events::Epoch {
                        start_bp: 1000,
                        years: 500,
                    }],
                    first_id: 10_000,
                };
                let (mut used, mut next) = (used.clone(), 10_000);
                let out = &mut used;
                draw(Seed(s), &cat, &span, &ground, &exposure, out, &mut next).len() as u64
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
