//! The names of the letters, and the order they are recited in.
//!
//! People who make letters often call each by a word that begins with its
//! sound, and those who borrow them keep the names, which mean nothing to
//! them, or call the letters by their sounds. A name that is a word changes
//! as the word does, so in time it may no longer begin with the sound of
//! its letter.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::change::Change;
use super::script::{Letter, Role, Script, ScriptKind, SignId};
use super::{Practice, Scribe, ScriptOrigin, dated};
use crate::history::StageUnit;
use crate::history::loans::adapt;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::{ConceptId, PartOfSpeech};
use crate::lexicon::forms::FormMaker;
use crate::phonology::segment::{Backness, Height, Manner, Place, Segment};
use crate::phonology::word::Word;
use crate::rng::Stream;

/// What the letters are called by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Naming {
    /// Words that began with their sounds when they were named.
    Words,
    /// The sounds themselves, with a vowel after a consonant.
    Sounds,
}

/// A letter in the order of recital.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NamedLetter {
    pub sign: SignId,
    /// Its name as it is said in the language.
    pub name: Word,
    /// The word of the lexicon that the name is, if it still is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lexeme: Option<LexemeId>,
    /// What the word meant to those who first used it as a name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meaning: Option<ConceptId>,
}

/// The letters in the order they are learned and recited in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Abecedary {
    pub naming: Naming,
    pub letters: Vec<NamedLetter>,
}

/// The place of a sound in an order by sounds: vowels first, and consonants
/// from the back of the mouth to the front, as in India.
fn by_sound(sound: Option<Segment>) -> (usize, usize, usize, Option<Segment>) {
    let at = |x: Option<usize>| x.unwrap_or(0);
    match sound {
        None => (0, 0, 0, None),
        Some(Segment::Vowel(v)) => (
            1,
            at(Height::ALL.iter().rev().position(|x| *x == v.height)),
            at(Backness::ALL.iter().position(|x| *x == v.backness)),
            sound,
        ),
        Some(Segment::Consonant(c)) => (
            2,
            at(Place::ALL.iter().rev().position(|x| *x == c.place)),
            at(Manner::ALL.iter().position(|x| *x == c.manner)),
            sound,
        ),
    }
}

/// The letters of a script, each with its sound; the carrier has none.
fn letters(script: &Script) -> Vec<(SignId, Option<Segment>)> {
    let signs = script.signs.iter().filter_map(|s| match s.role {
        Role::Letter { sound } => Some((s.id, Some(sound))),
        Role::Carrier => Some((s.id, None)),
        _ => None,
    });
    signs.collect()
}

/// Whether a word begins with the sound of a letter.
fn begins(script: &Script, word: &[Letter], sound: Option<Segment>) -> bool {
    word.first().is_some_and(|first| match sound {
        Some(sound) => script.needs_letter(first.seg) && script.key(first.seg) == sound,
        None => first.seg.is_vowel() && !script.needs_letter(first.seg),
    })
}

fn units(word: &Word) -> Vec<StageUnit> {
    let letters = Letter::of_word(word).into_iter();
    letters
        .map(|l| StageUnit {
            seg: l.seg,
            tone: l.tone,
            source: None,
        })
        .collect()
}

impl Scribe<'_> {
    /// Some sounds as speakers of a language would say them.
    fn fitted(&self, k: usize, units: &[StageUnit]) -> Word {
        adapt(&FormMaker::of(self.cat, self.branches[k].language), units)
    }

    /// Names the letters that have no name yet, and puts them at the end.
    /// A new script gets an order here.
    pub(super) fn name_letters(&self, p: &mut Practice, k: usize, rng: &mut Stream) {
        /// The most sounds a name has when it is chosen.
        const LONGEST: usize = 7;
        if p.script.kind == ScriptKind::Syllabary {
            p.script.abecedary = None;
            return;
        }
        let d = &self.cat.writing.names;
        let abugida = p.script.kind == ScriptKind::Abugida;
        let mut new = letters(&p.script);
        let mut order = p.script.abecedary.take().unwrap_or_else(|| {
            let ordered = if abugida {
                d.abugida_in_order
            } else {
                d.in_order
            };
            if rng.chance(ordered) {
                new.sort_by_key(|(_, sound)| by_sound(*sound));
            } else {
                rng.shuffle(&mut new);
            }
            let sounds = abugida || rng.chance(d.by_sound);
            Abecedary {
                naming: if sounds {
                    Naming::Sounds
                } else {
                    Naming::Words
                },
                letters: Vec::new(),
            }
        });
        let there: BTreeSet<SignId> = new.iter().map(|n| n.0).collect();
        order.letters.retain(|l| there.contains(&l.sign));
        let named: BTreeSet<SignId> = order.letters.iter().map(|l| l.sign).collect();
        new.retain(|(sign, _)| !named.contains(sign));

        let language = self.branches[k].language;
        let mut taken: BTreeSet<LexemeId> = order.letters.iter().filter_map(|l| l.lexeme).collect();
        for (sign, sound) in new {
            let mut nouns = Vec::new();
            let mut others = Vec::new();
            for (id, word) in &p.words {
                let fits = begins(&p.script, &word.letters, sound)
                    && (2..=LONGEST).contains(&word.letters.len())
                    && !taken.contains(id);
                let lexeme = language.lexicon.get(*id).filter(|_| fits);
                let concept = lexeme.and_then(|l| self.cat.lexicon.concept(l.concepts.first()?));
                match concept {
                    Some(c) if c.pos == PartOfSpeech::Noun => nouns.push((*id, c)),
                    Some(c) => others.push((*id, c)),
                    None => {}
                }
            }
            let among = if nouns.is_empty() { &others } else { &nouns };
            let word = rng.choose(among).filter(|_| order.naming == Naming::Words);
            let letter = word
                .and_then(|&(id, c)| {
                    taken.insert(id);
                    Some(NamedLetter {
                        sign,
                        name: language.lexicon.get(id)?.form.clone(),
                        lexeme: Some(id),
                        meaning: Some(c.id.clone()),
                    })
                })
                .unwrap_or_else(|| self.named_by_sound(p, k, sign, sound));
            order.letters.push(letter);
        }
        p.script.abecedary = Some(order);
    }

    /// A letter called by its sound.
    fn named_by_sound(
        &self,
        p: &Practice,
        k: usize,
        sign: SignId,
        sound: Option<Segment>,
    ) -> NamedLetter {
        let vowel = p.script.inherent.or_else(|| {
            let mut uses: BTreeMap<Segment, u32> = BTreeMap::new();
            for l in p.words.values().flat_map(|w| &w.letters) {
                if l.seg.is_vowel() {
                    *uses.entry(l.seg).or_default() += 1;
                }
            }
            let usual = uses
                .into_iter()
                .max_by_key(|&(v, n)| (n, std::cmp::Reverse(v)));
            usual.map(|(v, _)| v)
        });
        let vowel = vowel.filter(|_| sound.is_none_or(|s| !s.is_vowel()));
        let units: Vec<StageUnit> = sound
            .into_iter()
            .chain(vowel)
            .map(|seg| StageUnit {
                seg,
                tone: None,
                source: None,
            })
            .collect();
        NamedLetter {
            sign,
            name: self.fitted(k, &units),
            lexeme: None,
            meaning: None,
        }
    }

    /// What borrowers make of the names of the letters: foreign words, as
    /// the lenders said them then, or, if they give those up, their sounds.
    pub(super) fn borrow_names(&self, p: &mut Practice, k: usize, e: usize, rng: &mut Stream) {
        let ScriptOrigin::Borrowed { from, date_bp } = &p.origin else {
            return;
        };
        let date_bp = *date_bp;
        let Some(mut order) = p.script.abecedary.take() else {
            return;
        };
        if order.naming == Naming::Words && rng.chance(self.cat.writing.names.dropped_by_borrowers)
        {
            order.naming = Naming::Sounds;
            let sounds: BTreeMap<SignId, Option<Segment>> =
                letters(&p.script).into_iter().collect();
            for l in &mut order.letters {
                if let Some(&sound) = sounds.get(&l.sign) {
                    *l = self.named_by_sound(p, k, l.sign, sound);
                }
            }
            let to = Naming::Sounds;
            p.changes
                .extend(dated(self.branches[k].dates[e], vec![Change::Named { to }]));
        } else {
            let lender = self.branches.iter().find(|b| b.id == *from);
            // The lenders' words at the last date known before.
            let then = lender.and_then(|b| {
                let before = b.dates.iter().rposition(|&d| d >= date_bp)?;
                b.stages.get(before)
            });
            for l in &mut order.letters {
                let word = l.lexeme.and_then(|id| then?.get(&id));
                let word = word.cloned().unwrap_or_else(|| units(&l.name));
                l.name = self.fitted(k, &word);
                l.lexeme = None;
            }
        }
        p.script.abecedary = Some(order);
    }

    /// Brings the names up to date at the end of a branch. One whose word
    /// has died out lives on, fitted to the sounds of the language. Letters
    /// called by their sounds are called by those they were last given.
    pub(super) fn settle_names(&self, p: &mut Practice, k: usize) {
        let there: BTreeMap<SignId, Option<Segment>> = letters(&p.script).into_iter().collect();
        let Some(mut order) = p.script.abecedary.take() else {
            return;
        };
        order.letters.retain(|l| there.contains_key(&l.sign));
        for l in &mut order.letters {
            let word = l
                .lexeme
                .and_then(|id| self.branches[k].language.lexicon.get(id));
            if order.naming == Naming::Sounds {
                *l = self.named_by_sound(p, k, l.sign, there[&l.sign]);
            } else if let Some(word) = word {
                l.name = word.form.clone();
            } else {
                l.lexeme = None;
                l.name = self.fitted(k, &units(&l.name));
            }
        }
        p.script.abecedary = Some(order);
    }
}
