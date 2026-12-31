//! The names of the letters, and the order they are recited in.
//!
//! People who make letters often call each by a word that begins with its
//! sound, and those who borrow them keep the names, which mean nothing to
//! them, or call the letters by their sounds. A name that is a word changes
//! as the word does, so in time it may no longer begin with the sound of
//! its letter.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::change::Change;
use super::script::{Abecedary, NamedLetter, Naming};
use super::script::{Letter, Role, Script, ScriptKind, SignId};
use super::{Practice, Scribe, ScriptOrigin, dated};
use crate::history::StageUnit;
use crate::history::loans::adapt;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::PartOfSpeech;
use crate::lexicon::forms::FormMaker;
use crate::phonology::segment::{Backness, Height, Manner, Place, Segment};
use crate::phonology::word::Word;
use crate::rng::Stream;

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

/// Sounds without tones.
fn bare(sounds: &[Segment]) -> Vec<StageUnit> {
    let unit = |&seg: &Segment| StageUnit {
        seg,
        tone: None,
        source: None,
    };
    sounds.iter().map(unit).collect()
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
        let named = order.letters.iter().map(|l| l.name.segments());
        let mut names: BTreeSet<Vec<Segment>> = named.collect();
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
                .unwrap_or_else(|| self.named_by_sound(p, k, sign, sound, &mut names));
            names.insert(letter.name.segments());
            order.letters.push(letter);
        }
        p.script.abecedary = Some(order);
    }

    /// Calls letters by their sounds. No two get one name, though the
    /// language may no longer tell their sounds apart: the plain name goes
    /// to a letter that still has its sound, or else to the first in order.
    fn name_by_sounds(&self, p: &Practice, k: usize, names: &mut [NamedLetter]) {
        let sounds: BTreeMap<SignId, Option<Segment>> = letters(&p.script).into_iter().collect();
        let mut taken = BTreeSet::new();
        for keeps in [true, false] {
            for l in &mut *names {
                let Some(&sound) = sounds.get(&l.sign) else {
                    continue;
                };
                let kept = sound.is_none_or(|s| {
                    let said = self.fitted(k, &bare(&[s]));
                    said.segments().contains(&s)
                });
                if kept == keeps {
                    *l = self.named_by_sound(p, k, l.sign, sound, &mut taken);
                }
            }
        }
    }

    /// A letter called by its sound: a consonant with the usual vowel, or,
    /// if another letter has that name, with the next vowel that makes a new
    /// one, and in the end with a consonant to close it.
    fn named_by_sound(
        &self,
        p: &Practice,
        k: usize,
        sign: SignId,
        sound: Option<Segment>,
        taken: &mut BTreeSet<Vec<Segment>>,
    ) -> NamedLetter {
        let mut uses: BTreeMap<Segment, u32> = BTreeMap::new();
        for l in p.words.values().flat_map(|w| &w.letters) {
            *uses.entry(l.seg).or_default() += 1;
        }
        let mut usual: Vec<Segment> = uses.keys().copied().collect();
        usual.sort_by_key(|s| (p.script.inherent != Some(*s), Reverse(uses[s]), *s));
        let (vowels, consonants): (Vec<Segment>, Vec<Segment>) =
            usual.into_iter().partition(|s| s.is_vowel());

        let mut plain: Vec<Vec<Segment>> = match sound {
            Some(s) if s.is_vowel() => vec![vec![s]],
            _ => vowels
                .iter()
                .map(|&v| sound.into_iter().chain([v]).collect())
                .collect(),
        };
        if plain.is_empty() {
            plain.push(sound.into_iter().collect());
        }
        let closed = consonants.iter().flat_map(|&c| {
            let close = move |open: &Vec<Segment>| [open.as_slice(), &[c]].concat();
            plain.iter().map(close)
        });
        let mut names = plain
            .iter()
            .cloned()
            .chain(closed)
            .map(|n| self.fitted(k, &bare(&n)));
        let first = names.next().expect("a letter has a plain name");
        let is_new = |n: &Word| !taken.contains(&n.segments());
        let name = if is_new(&first) {
            first
        } else {
            names.find(is_new).unwrap_or(first)
        };
        taken.insert(name.segments());
        NamedLetter {
            sign,
            name,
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
            self.name_by_sounds(p, k, &mut order.letters);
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
        let there: BTreeSet<SignId> = letters(&p.script).iter().map(|l| l.0).collect();
        let Some(mut order) = p.script.abecedary.take() else {
            return;
        };
        order.letters.retain(|l| there.contains(&l.sign));
        if order.naming == Naming::Sounds {
            self.name_by_sounds(p, k, &mut order.letters);
            p.script.abecedary = Some(order);
            return;
        }
        for l in &mut order.letters {
            let word = l
                .lexeme
                .and_then(|id| self.branches[k].language.lexicon.get(id));
            if let Some(word) = word {
                l.name = word.form.clone();
            } else {
                l.lexeme = None;
                l.name = self.fitted(k, &units(&l.name));
            }
        }
        p.script.abecedary = Some(order);
    }
}
