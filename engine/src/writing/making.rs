//! Making a script for a language, and fitting one made for another.

use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::{HandData, WritingData};
use super::change::{Change, final_form};
use super::compound::Composer;
use super::hand::{Addition, Artist, Taken};
use super::likeness::Look;
use super::script::{
    Convention, Direction, Division, Feature, Hand, Letter, MarkPlace, Role, Script, ScriptKind,
    Sign, SignId,
};
use super::stroke::Glyph;
use crate::grammar::terms::MorphType;
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::phonology::catalogue::Complexity;
use crate::phonology::orthography::base;
use crate::phonology::segment::{Manner, Place, Segment, distance};
use crate::phonology::word::Tone;
use crate::rng::{Probability, Stream};

/// How a language sounds when its script is made or fitted.
pub struct Speech {
    pub words: BTreeMap<LexemeId, Vec<Letter>>,
    pub phonemes: BTreeSet<Segment>,
}

/// The furthest a letter goes from the sound it had.
const NEAR: u32 = 4;

/// Whether a sign of a script belongs to the letter of `sound`. The marks of
/// an abjad belong to none.
fn writes(kind: ScriptKind, role: &Role, sound: Segment) -> bool {
    match *role {
        Role::VowelMark { .. } if kind == ScriptKind::Abjad => false,
        Role::Letter { sound: s } | Role::VowelMark { vowel: s } => s == sound,
        Role::Syllable { consonant, vowel } => consonant == Some(sound) || vowel == sound,
        _ => false,
    }
}

/// The role with one sound put for another.
fn given_to(role: &Role, from: Segment, to: Segment) -> Role {
    let swap = |s: Segment| if s == from { to } else { s };
    match *role {
        Role::Letter { sound } => Role::Letter { sound: swap(sound) },
        Role::VowelMark { vowel } => Role::VowelMark { vowel: swap(vowel) },
        Role::Syllable { consonant, vowel } => Role::Syllable {
            consonant: consonant.map(swap),
            vowel: swap(vowel),
        },
        ref other => other.clone(),
    }
}

/// Removes the letters of sounds not in `used`, and says which went.
pub fn drop_unused(script: &mut Script, used: &BTreeSet<Segment>) -> Vec<Change> {
    let unused: Vec<Segment> = script
        .letters()
        .into_iter()
        .filter(|s| !used.contains(s) && script.inherent != Some(*s))
        .collect();
    let kind = script.kind;
    script
        .signs
        .retain(|s| !unused.iter().any(|&u| writes(kind, &s.role, u)));
    let dropped = unused.into_iter();
    dropped
        .map(|sound| match script.digraphs.remove(&sound) {
            Some(letters) => Change::PairDropped { sound, letters },
            None => Change::Dropped { sound },
        })
        .collect()
}

/// The feature that a mark is for, if it is for one.
const fn marks(role: &Role) -> Option<Feature> {
    match role {
        Role::FeatureMark { feature } => Some(*feature),
        Role::ToneMark { .. } => Some(Feature::Tone),
        _ => None,
    }
}

/// Leaves out the marks for features and tones that none of the letters
/// `written` bears.
pub fn drop_marks(script: &mut Script, written: &[Letter]) -> Vec<Change> {
    let idle = |role: &Role| match role {
        Role::FeatureMark { feature } => !written.iter().any(|l| feature.of(l.seg)),
        Role::ToneMark { tone } => !written.iter().any(|l| l.tone == Some(*tone)),
        _ => false,
    };
    let (gone, kept) = std::mem::take(&mut script.signs)
        .into_iter()
        .partition(|s| idle(&s.role));
    script.signs = kept;
    forget_marks(script);
    let gone: Vec<Sign> = gone;
    let gone = gone.into_iter();
    gone.map(|s| Change::MarkDropped { mark: s.role }).collect()
}

/// A feature shown by marks that the script no longer has goes unwritten,
/// until a reform finds another way.
pub fn forget_marks(script: &mut Script) {
    let left: BTreeSet<Feature> = script.signs.iter().filter_map(|s| marks(&s.role)).collect();
    script
        .conventions
        .retain(|f, how| *how != Convention::Mark || left.contains(f));
}

/// Makes scripts and signs.
pub struct Maker<'a> {
    pub data: &'a WritingData,
    pub lexicon: &'a LexiconData,
    /// The next sign's id. Ids are unique in a family.
    pub next_id: u32,
}

impl Maker<'_> {
    pub fn sign(&mut self, role: Role, mark: Option<MarkPlace>, glyph: Glyph) -> Sign {
        let id = SignId(self.next_id);
        self.next_id += 1;
        Sign {
            id,
            // Given when the whole family's scripts are done.
            char: '\u{E000}',
            role,
            mark,
            transliteration: String::new(),
            glyph,
            final_form: None,
            links: None,
            first: None,
        }
    }

    /// Settles how to write the features of a language that the script has
    /// not had to write yet.
    fn draw_conventions(&self, script: &mut Script, speech: &Speech, rng: &mut Stream) {
        let tonal = speech.words.values().flatten().any(|l| l.tone.is_some());
        for c in &self.data.conventions {
            let f = c.feature;
            let present = match f {
                Feature::Tone => tonal,
                _ => speech.phonemes.iter().any(|&s| f.of(s)),
            };
            if !present || script.conventions.contains_key(&f) {
                continue;
            }
            let drawn = rng.choose_weighted(&c.options(), |o| o.1).map(|o| o.0);
            let drawn = drawn.unwrap_or(Convention::Unwritten);
            let vowels = matches!(f, Feature::Nasal | Feature::Tone);
            let fitting = match (script.kind, drawn) {
                // Their vowels are mostly not there to mark.
                (ScriptKind::Abjad, _) if vowels => Convention::Unwritten,
                // Two vowels cannot share a consonant.
                (ScriptKind::Abugida, Convention::Doubled) => Convention::Mark,
                // Letters of their own would make too many syllables.
                (ScriptKind::Syllabary, Convention::Letter) => Convention::Mark,
                _ => drawn,
            };
            script.conventions.insert(f, fitting);
        }
    }

    /// The sounds a script needs letters for.
    fn needed(script: &Script, speech: &Speech) -> BTreeSet<Segment> {
        let sounds = speech.phonemes.iter().copied();
        sounds
            .filter(|&s| script.needs_letter(s))
            .map(|s| script.key(s))
            .collect()
    }

    /// Whether people would learn a syllabary for these sounds, and how
    /// many signs it would have.
    fn syllables(phonemes: &BTreeSet<Segment>) -> usize {
        let plain: BTreeSet<Segment> = phonemes.iter().map(|&s| base(s)).collect();
        let vowels = plain.iter().filter(|s| s.is_vowel()).count();
        (plain.len() - vowels + 1) * vowels
    }

    fn choose_kind(
        &self,
        speech: &Speech,
        language: &Language,
        rng: &mut Stream,
    ) -> (ScriptKind, bool) {
        let k = &self.data.kinds;
        let consonants = speech.phonemes.iter().filter(|s| !s.is_vowel()).count();
        let qualities: BTreeSet<Segment> = speech
            .phonemes
            .iter()
            .filter(|s| s.is_vowel())
            .map(|&s| base(s))
            .collect();
        let written: usize = speech
            .words
            .values()
            .map(|w| w.iter().filter(|l| !l.seg.is_vowel()).count())
            .sum();
        let abjad = consonants >= k.abjad_min_consonants
            && qualities.len() <= k.abjad_max_vowels
            && written * 10 >= speech.words.len() * k.abjad_min_per_word;
        let small = Self::syllables(&speech.phonemes) <= k.max_syllabary;
        let syllabic = match language.phonology.phonotactics.complexity {
            Complexity::Simple => k.simple_syllables,
            Complexity::Moderate => 1,
            Complexity::Complex => 0,
        };
        let isolating = if language.grammar.morphology.kind == MorphType::Isolating {
            k.isolating
        } else {
            1
        };
        let when = |yes: bool, weight: u32| if yes { weight } else { 0 };
        let options = [
            ((ScriptKind::Alphabet, false), k.alphabet),
            ((ScriptKind::Abjad, false), when(abjad, k.abjad)),
            ((ScriptKind::Abugida, false), k.abugida),
            (
                (ScriptKind::Syllabary, false),
                when(small, k.syllabary * syllabic),
            ),
            (
                (ScriptKind::Syllabary, true),
                when(small, k.logosyllabary * isolating),
            ),
        ];
        rng.choose_weighted(&options, |o| o.1)
            .map_or((ScriptKind::Alphabet, false), |o| o.0)
    }

    /// Draws a hand, which writes in ink if `inked`, and what those who write
    /// it are fond of.
    fn draw_hand(
        &self,
        (kind, logograms): (ScriptKind, bool),
        inked: bool,
        rng: &mut Stream,
    ) -> Option<Hand> {
        let able = |h: &HandData| !(inked && h.nib.is_straight());
        let h = rng.choose_weighted(&self.data.hands, |h| if able(h) { h.weight } else { 0 })?;
        let mut draw = |[lo, hi]: [u32; 2]| u16::try_from(rng.range_inclusive(lo, hi)).ok();
        // Signs of many strokes need a finer pen.
        let pen = if logograms { h.fine } else { h.thickness };
        let (thickness, width, slant) = (draw(pen)?, draw(h.width)?, draw(h.slant)?);
        let odd = draw(h.odd)?;
        let joining = match kind {
            ScriptKind::Alphabet => self.data.joining.alphabet,
            ScriptKind::Abjad => self.data.joining.abjad,
            _ => Probability::NEVER,
        };
        let cursive = !h.nib.is_straight() && rng.chance(joining);
        // Two scripts written with one tool differ in what they like, and in
        // which of the odder shapes they have at all.
        let motifs = h.motifs.iter().map(|(&m, &w)| {
            let shapes = &self.data.shapes;
            let liking = if m.is_odd() {
                rng.choose(&shapes.odd_likings).copied().unwrap_or(0)
            } else {
                rng.range_inclusive(shapes.likings[0], shapes.likings[1])
            };
            (m, w * liking)
        });
        let motifs = motifs.filter(|m| m.1 > 0).collect();
        Some(Hand {
            name: h.name.clone(),
            nib: h.nib,
            thickness,
            width,
            slant,
            round: h.round,
            headline: !logograms && !cursive && rng.chance(h.headline),
            cursive,
            odd,
            motifs,
        })
    }

    /// The commonest vowel letter of the words.
    fn usual_vowel(script: &Script, speech: &Speech, among: &BTreeSet<Segment>) -> Option<Segment> {
        let mut counts: BTreeMap<Segment, u32> = BTreeMap::new();
        for l in speech.words.values().flatten() {
            let key = script.key(l.seg);
            if key.is_vowel() && among.contains(&key) {
                *counts.entry(key).or_default() += 1;
            }
        }
        let usual = counts
            .into_iter()
            .max_by_key(|&(v, n)| (n, std::cmp::Reverse(v)))
            .map(|(v, _)| v);
        usual.or_else(|| among.iter().copied().find(|s| s.is_vowel()))
    }

    /// The marks a script needs that it does not have.
    fn add_marks(&mut self, script: &mut Script, speech: &Speech, rng: &mut Stream) {
        let mut roles = Vec::new();
        if matches!(script.kind, ScriptKind::Abugida | ScriptKind::Syllabary) {
            roles.push(Role::Mute);
        }
        if script.kind == ScriptKind::Abugida {
            let needed = Self::needed(script, speech).into_iter();
            let vowels = needed.filter(|v| v.is_vowel() && Some(*v) != script.inherent);
            roles.extend(vowels.map(|vowel| Role::VowelMark { vowel }));
        }
        if script.kind == ScriptKind::Abjad {
            // They are not part of the spelling, but help those who learn it.
            let short = speech.phonemes.iter().filter(|&&s| !script.needs_letter(s));
            let short: BTreeSet<Segment> = short.map(|&s| script.key(s)).collect();
            roles.extend(short.into_iter().map(|vowel| Role::VowelMark { vowel }));
        }
        for (&feature, &c) in &script.conventions {
            if c != Convention::Mark {
                continue;
            }
            if feature == Feature::Tone {
                let tones: BTreeSet<Tone> = speech
                    .words
                    .values()
                    .flatten()
                    .filter_map(|l| l.tone)
                    .collect();
                // The most neutral tone goes unmarked.
                let plain = if tones.contains(&Tone::Mid) {
                    Tone::Mid
                } else {
                    Tone::Low
                };
                let marked = tones.into_iter().filter(|t| *t != plain);
                roles.extend(marked.map(|tone| Role::ToneMark { tone }));
            } else if speech.phonemes.iter().any(|&s| feature.of(s)) {
                roles.push(Role::FeatureMark { feature });
            }
        }
        for role in roles {
            if script.sign(&role).is_some() {
                continue;
            }
            let shapes = &self.data.shapes;
            let places = [shapes.marks_below, shapes.marks_above];
            let above = rng.weighted_index(&places) == Some(1);
            let place = if above {
                MarkPlace::Above
            } else {
                MarkPlace::Below
            };
            let taken = script.marks(place);
            let glyph = Artist::new(self.data, script).mark(above, &taken, rng);
            let sign = self.sign(role, Some(place), glyph);
            script.signs.push(sign);
        }
    }

    /// Makes a script for a language from nothing, one for ink if `inked`.
    pub fn invent(
        &mut self,
        speech: &Speech,
        language: &Language,
        inked: bool,
        rng: &mut Stream,
    ) -> Script {
        let (kind, logograms) = self.choose_kind(speech, language, rng);
        let hand = self.draw_hand((kind, logograms), inked, rng);
        let hand = hand.unwrap_or(Hand {
            name: String::new(),
            nib: super::script::Nib::Round,
            thickness: 70,
            width: 400,
            slant: 0,
            round: false,
            headline: false,
            cursive: false,
            odd: 0,
            motifs: BTreeMap::new(),
        });
        let mut script = Script {
            kind,
            logograms,
            hand,
            conventions: BTreeMap::new(),
            inherent: None,
            direction: Direction::LeftToRight,
            division: Division::None,
            determinatives: None,
            digraphs: BTreeMap::new(),
            ligatures: Vec::new(),
            abecedary: None,
            numbers: None,
            signs: Vec::new(),
        };
        self.draw_conventions(&mut script, speech, rng);
        let needed = Self::needed(&script, speech);
        if matches!(kind, ScriptKind::Abugida | ScriptKind::Syllabary) {
            script.inherent = Self::usual_vowel(&script, speech, &needed);
        }
        let (vowels, consonants): (Vec<Segment>, Vec<Segment>) =
            needed.iter().partition(|s| s.is_vowel());
        let letter = |sound: Segment| Role::Letter { sound };
        let roles: Vec<Role> = match kind {
            ScriptKind::Alphabet => consonants.into_iter().chain(vowels).map(letter).collect(),
            ScriptKind::Abjad => std::iter::once(Role::Carrier)
                .chain(consonants.into_iter().chain(vowels).map(letter))
                .collect(),
            ScriptKind::Abugida => std::iter::once(Role::Carrier)
                .chain(consonants.into_iter().map(letter))
                .collect(),
            ScriptKind::Syllabary => std::iter::once(None)
                .chain(consonants.into_iter().map(Some))
                .flat_map(|consonant| {
                    let row = vowels.iter();
                    row.map(move |&vowel| Role::Syllable { consonant, vowel })
                })
                .collect(),
        };
        let mut taken = Taken::default();
        for role in roles {
            let glyph = Artist::new(self.data, &script).sign(&mut taken, rng);
            let sign = self.sign(role, None, glyph);
            script.signs.push(sign);
        }
        self.add_marks(&mut script, speech, rng);
        if logograms {
            self.add_word_signs(&mut script, speech, language, &mut taken, rng);
        }
        self.add_final_forms(&mut script, speech, rng);
        script
    }

    /// Signs for the words of a language. Those of a semantic field share a
    /// part, beside the sign of the syllable they begin with or another; a
    /// few are drawn whole.
    fn add_word_signs(
        &mut self,
        script: &mut Script,
        speech: &Speech,
        language: &Language,
        taken: &mut Taken,
        rng: &mut Stream,
    ) {
        let data = self.data;
        let plain = script.clone();
        // The letters were made first, in this order.
        let letters = plain.signs.iter().filter(|s| s.mark.is_none());
        let syllables = letters.map(|s| s.id).zip(taken.made().iter().cloned());
        let mut composer = Composer::new(Artist::new(data, &plain), syllables.collect(), rng);
        for l in &language.lexicon.lexemes {
            let concept = l.concepts.first().and_then(|c| self.lexicon.concept(c));
            let Some(concept) = concept else {
                continue;
            };
            let said = speech.words.get(&l.id);
            let said: Vec<SignId> = said
                .map(|w| plain.clusters(w))
                .into_iter()
                .flatten()
                .filter_map(|c| Some(plain.sign(c.roles.first()?)?.id))
                .collect();
            let simple = rng.chance(data.shapes.simple_logograms);
            let made = if simple {
                None
            } else {
                composer.compose(&concept.field, &said, taken, rng)
            };
            let element = made.is_some().then(|| concept.field.clone());
            let sound = made.as_ref().and_then(|m| m.sound);
            let glyph = made.map_or_else(|| composer.whole(taken, rng), |m| m.glyph);
            let role = Role::Word {
                concept: ConceptId(concept.id.0.clone()),
                element,
                sound,
            };
            let sign = self.sign(role, None, glyph);
            script.signs.push(sign);
        }
    }

    /// In some scripts, gives a few letters another form at the end of a
    /// word.
    fn add_final_forms(&self, script: &mut Script, speech: &Speech, rng: &mut Stream) {
        let s = &self.data.shapes;
        if !matches!(script.kind, ScriptKind::Alphabet | ScriptKind::Abjad)
            || !rng.chance(s.final_form_chance)
        {
            return;
        }
        let last: BTreeSet<Segment> = speech
            .words
            .values()
            .filter_map(|w| w.last())
            .map(|l| script.key(l.seg))
            .collect();
        let ending: Vec<usize> = (0..script.signs.len())
            .filter(|&k| matches!(script.signs[k].role, Role::Letter { sound } if last.contains(&sound)))
            .collect();
        let [lo, hi] = s.final_forms;
        let n = usize::try_from(rng.range_inclusive(lo, hi)).unwrap_or(0);
        for k in rng.sample_indices(ending.len(), n) {
            let sign = &mut script.signs[ending[k]];
            sign.final_form = Some(final_form(&sign.glyph, script.hand.round, script.direction));
        }
    }

    /// A lender's script fitted to another language. `None` if it would not
    /// do: a syllabary with too many syllables to add. The pairs of letters
    /// are drawn from a stream of their own, `pairs`.
    pub fn borrow(
        &mut self,
        from: &Script,
        speech: &Speech,
        rng: &mut Stream,
        pairs: &mut Stream,
    ) -> Option<(Script, Vec<Change>)> {
        let mut script = from.clone();
        if script.kind == ScriptKind::Abjad && rng.chance(self.data.kinds.abjad_to_alphabet) {
            script.kind = ScriptKind::Alphabet;
            // With letters for vowels, the marks for them are not needed.
            let is_vowel = |s: &Sign| matches!(s.role, Role::VowelMark { .. });
            script.signs.retain(|s| !is_vowel(s));
            // The letter for a vowel at the start becomes one for the
            // openest vowel everywhere, as aleph became alpha.
            let open = speech
                .phonemes
                .iter()
                .filter(|s| s.is_vowel())
                .map(|&s| script.key(s))
                .max_by_key(|s| s.vowel().map(|v| (v.height, std::cmp::Reverse(v.backness))));
            if let Some(sound) = open {
                script.signs.retain(|s| s.role != Role::Letter { sound });
                for s in &mut script.signs {
                    if s.role == Role::Carrier {
                        s.role = Role::Letter { sound };
                    }
                }
            }
        }
        self.refit(&script, speech, rng, pairs)
    }

    /// Fits a script to how a language sounds: sounds without a letter get
    /// one that is not needed, or a new one made from the likest there is,
    /// and letters still not needed are left out. Instead of a new letter,
    /// two old ones may do.
    pub fn refit(
        &mut self,
        from: &Script,
        speech: &Speech,
        rng: &mut Stream,
        pairs: &mut Stream,
    ) -> Option<(Script, Vec<Change>)> {
        if from.kind == ScriptKind::Syllabary
            && Self::syllables(&speech.phonemes) > self.data.kinds.max_syllabary
        {
            return None;
        }
        let mut script = from.clone();
        if script.kind == ScriptKind::Abjad {
            // Marks for vowels the language does not have are not learned.
            let short = speech.phonemes.iter().filter(|s| s.is_vowel());
            let short: BTreeSet<Segment> = short.map(|&s| script.key(s)).collect();
            let lost = |r: &Role| matches!(r, Role::VowelMark { vowel } if !short.contains(vowel));
            script.signs.retain(|s| !lost(&s.role));
        }
        let mut changes = Vec::new();
        self.draw_conventions(&mut script, speech, rng);
        let mut needed = Self::needed(&script, speech);
        let idle: Vec<Segment> = script.digraphs.keys().copied().collect();
        for sound in idle.into_iter().filter(|s| !needed.contains(s)) {
            if let Some(letters) = script.digraphs.remove(&sound) {
                changes.push(Change::PairDropped { sound, letters });
            }
        }
        // Some pairs give way to a letter.
        let replaced = self.data.digraphs.replaced;
        let old: BTreeSet<Segment> = script.digraphs.keys().copied().collect();
        let old: BTreeSet<Segment> = old.into_iter().filter(|_| pairs.chance(replaced)).collect();
        script.digraphs.retain(|s, _| !old.contains(s));
        needed.extend(script.digraphs.values().flatten());
        if let Some(v) = script.inherent
            && !needed.contains(&v)
        {
            self.replace_inherent(&mut script, v, speech, &needed, &mut changes);
        }
        let had = script.letters();
        let mut spare: BTreeSet<Segment> = had.difference(&needed).copied().collect();
        for &sound in needed.difference(&had) {
            let likest = |among: &BTreeSet<Segment>| {
                let alike = among.iter().filter(|s| s.is_vowel() == sound.is_vowel());
                alike.copied().min_by_key(|&s| (distance(sound, s), s))
            };
            let near = likest(&spare).filter(|&s| distance(sound, s) <= NEAR);
            // Letters for vowels may come from consonants there is no use
            // for, as the Greeks' did.
            let near = near.or_else(|| {
                let any = script.kind == ScriptKind::Alphabet && sound.is_vowel();
                let consonants: Vec<Segment> =
                    spare.iter().copied().filter(|s| !s.is_vowel()).collect();
                rng.choose(&consonants).copied().filter(|_| any)
            });
            if let Some(old) = near {
                spare.remove(&old);
                let mut signs = Vec::new();
                let kind = script.kind;
                for s in script
                    .signs
                    .iter_mut()
                    .filter(|s| writes(kind, &s.role, old))
                {
                    s.role = given_to(&s.role, old, sound);
                    signs.push(s.id);
                }
                changes.push(Change::Reassigned {
                    from: old,
                    to: sound,
                    signs,
                });
            } else if !old.contains(&sound)
                && let Some(letters) = self.digraph(&script, sound, &needed, speech, pairs)
            {
                script.digraphs.insert(sound, letters);
                changes.push(Change::Digraph { sound, letters });
            } else {
                let model = likest(&script.own_letters());
                let signs = self.add_letter(&mut script, sound, model, rng);
                changes.push(Change::NewLetter {
                    sound,
                    model: model
                        .filter(|_| script.kind != ScriptKind::Abugida || !sound.is_vowel()),
                    signs,
                });
            }
        }
        changes.extend(drop_unused(&mut script, &needed));
        self.add_marks(&mut script, speech, rng);
        let endings = speech
            .phonemes
            .iter()
            .map(|&seg| Letter { seg, tone: None });
        let said = speech.words.values().flatten().copied().chain(endings);
        changes.extend(drop_marks(&mut script, &said.collect::<Vec<_>>()));
        Some((script, changes))
    }

    /// Two letters to write a sound with, if people come to do so: that of
    /// the likest sound, and one for what it lacks, such as *h* or *y* after
    /// a consonant. Letters that already meet in many words will not do.
    fn digraph(
        &self,
        script: &Script,
        sound: Segment,
        needed: &BTreeSet<Segment>,
        speech: &Speech,
        rng: &mut Stream,
    ) -> Option<[Segment; 2]> {
        let fits = match script.kind {
            ScriptKind::Alphabet => true,
            ScriptKind::Abjad => !sound.is_vowel(),
            ScriptKind::Abugida | ScriptKind::Syllabary => false,
        };
        if !fits || !rng.chance(self.data.digraphs.chance) {
            return None;
        }
        // Only letters that stay.
        let own = script.own_letters();
        let own = own.intersection(needed).copied();
        let own: Vec<Segment> = own.filter(|s| s.is_vowel() == sound.is_vowel()).collect();
        let first = own.iter().copied().min_by_key(|&s| (distance(sound, s), s));
        let first = first.filter(|&s| distance(sound, s) <= NEAR)?;
        let meets = |second: Segment| {
            let words = speech.words.values();
            words
                .flat_map(|w| w.windows(2))
                .filter(|w| script.key(w[0].seg) == first && script.key(w[1].seg) == second)
                .count()
        };
        let weak = |s: Segment| {
            s.consonant().is_some_and(|c| match c.manner {
                Manner::Fricative => c.place == Place::Glottal,
                Manner::Approximant => matches!(c.place, Place::Palatal | Place::LabialVelar),
                _ => false,
            })
        };
        // A pair that writes another sound already would not tell the two apart.
        let taken = |s: Segment| script.digraphs.values().any(|pair| *pair == [first, s]);
        let seconds = own.iter().copied().filter(|&s| s != first && !taken(s));
        let second = seconds
            .filter(|&s| meets(s) <= self.data.digraphs.most_meetings)
            .min_by_key(|&s| (!weak(s) && !s.is_vowel(), distance(sound, s), s))?;
        Some([first, second])
    }

    /// Gives an inherent vowel that the language lacks to the likest one it
    /// has, whose own signs are then not needed.
    fn replace_inherent(
        &self,
        script: &mut Script,
        old: Segment,
        speech: &Speech,
        needed: &BTreeSet<Segment>,
        changes: &mut Vec<Change>,
    ) {
        let vowels = needed.iter().copied().filter(|s| s.is_vowel());
        let to = vowels
            .min_by_key(|&s| (distance(old, s), s))
            .or_else(|| Self::usual_vowel(script, speech, needed));
        let Some(to) = to else {
            return;
        };
        if script.kind == ScriptKind::Syllabary && script.letters().contains(&to) {
            script.inherent = Some(to);
            return;
        }
        let kind = script.kind;
        script.signs.retain(|s| !writes(kind, &s.role, to));
        let mut signs = Vec::new();
        for s in script
            .signs
            .iter_mut()
            .filter(|s| writes(kind, &s.role, old))
        {
            s.role = given_to(&s.role, old, to);
            signs.push(s.id);
        }
        script.inherent = Some(to);
        changes.push(Change::Reassigned {
            from: old,
            to,
            signs,
        });
    }

    /// Makes the signs for one more sound, from those of `model` where that
    /// can be done.
    fn add_letter(
        &mut self,
        script: &mut Script,
        sound: Segment,
        model: Option<Segment>,
        rng: &mut Stream,
    ) -> Vec<SignId> {
        if script.kind == ScriptKind::Abugida && sound.is_vowel() {
            // A vowel mark: `add_marks` would make the same.
            let mut draw = |place: MarkPlace| {
                let taken = script.marks(place);
                let above = place == MarkPlace::Above;
                let glyph = Artist::new(self.data, script).mark(above, &taken, rng);
                let look = Look::of_mark(&glyph);
                let apart = taken.iter().map(|t| t.distance(&look)).min();
                (apart.unwrap_or(u32::MAX), glyph)
            };
            // Below the letters only when the marks above are used up.
            let (mut place, (apart, mut glyph)) = (MarkPlace::Above, draw(MarkPlace::Above));
            if apart < self.data.shapes.min_mark_distance {
                let (below, other) = draw(MarkPlace::Below);
                if below > apart {
                    (place, glyph) = (MarkPlace::Below, other);
                }
            }
            let role = Role::VowelMark { vowel: sound };
            let sign = self.sign(role, Some(place), glyph);
            let id = sign.id;
            script.signs.push(sign);
            return vec![id];
        }
        let models: Vec<(Role, Glyph)> = match model {
            Some(m) => script
                .signs
                .iter()
                .filter(|s| writes(script.kind, &s.role, m))
                .map(|s| (given_to(&s.role, m, sound), s.glyph.clone()))
                .collect(),
            None => Vec::new(),
        };
        let mut taken = Taken::of(script);
        let pen = i32::from(script.hand.thickness);
        // One addition serves a whole row of syllables.
        let mut ways = if script.hand.cursive {
            Addition::JOINED.to_vec()
        } else {
            Addition::ALL.to_vec()
        };
        rng.shuffle(&mut ways);
        let made = ways.into_iter().find_map(|way| {
            let glyphs: Vec<Glyph> = models.iter().map(|(_, g)| way.apply(g, pen)).collect();
            let least = self.data.shapes.min_mark_distance;
            let distinct = |g: &Glyph| taken.apart(&script.hand, g) >= least;
            let clear = |g: &Glyph| script.hand.clear(&self.data.shapes.legible, g);
            (!glyphs.is_empty() && glyphs.iter().all(distinct) && glyphs.iter().all(clear))
                .then_some(glyphs)
        });
        let new: Vec<(Role, Glyph)> = match made {
            Some(glyphs) => models
                .into_iter()
                .map(|(role, _)| role)
                .zip(glyphs)
                .collect(),
            None => {
                let roles = if models.is_empty() {
                    vec![Role::Letter { sound }]
                } else {
                    models.into_iter().map(|(role, _)| role).collect()
                };
                let artist = Artist::new(self.data, script);
                roles
                    .into_iter()
                    .map(|role| {
                        let glyph = artist.sign(&mut taken, rng);
                        (role, glyph)
                    })
                    .collect()
            }
        };
        new.into_iter()
            .map(|(role, glyph)| {
                let sign = self.sign(role, None, glyph);
                let id = sign.id;
                script.signs.push(sign);
                id
            })
            .collect()
    }
}
