//! The view of writing systems: the signs of a script in charts, how its
//! spelling fits the language now, what happened to it on the branch, and
//! the scripts of the family by descent.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::edit_distance;
use conlang_engine::history::History;
use conlang_engine::lexicon::LexemeId;
use conlang_engine::phonology::segment::{Backness, Height, Manner, Place, Segment};
use conlang_engine::record::{FamilyRecord, Language, LanguageNode, OutsideLanguage};
use conlang_engine::sentence::Sentence;
use conlang_engine::writing::likeness::Look;
use conlang_engine::writing::steps::{self, Step, StepKind};
use conlang_engine::writing::{
    Change, Convention, Direction, Division, Feature, Glyph, HandChange, InscribedWord, Naming,
    Nib, NumberSystem, Placement, Redrawing, Role, Script, ScriptChange, ScriptKind, ScriptOrigin,
    Sign, SignId, Writing,
};
use serde::Serialize;

use crate::dates;
use crate::sentence_view::{self, SentenceView};
use crate::shared::{display_name, glosses, period_end};
use crate::tex;

/// Signs in one row of a chart.
const COLUMNS: usize = 8;
/// How many old spellings are shown.
const OLD_SPELLINGS: usize = 8;
/// How many foreign spellings are shown.
const FOREIGN: usize = 4;
/// The numbers shown as they are written, as far as the script goes.
const NUMBERS: [u32; 5] = [12, 47, 365, 1984, 20_306];
/// How many signs are shown as they were and as they are.
const REDRAWN: usize = 8;
/// How many signs are shown step by step, and how many shapes each has.
const EVOLVED: usize = 4;
const LEAST_STEPS: usize = 3;
const MOST_STEPS: usize = 8;
/// How many shared elements of word signs are shown, and words with each.
const ELEMENTS: usize = 5;
const WORDS_PER_ELEMENT: usize = 5;
/// How many signs stand for each script in the family's tree.
const SAMPLES: usize = 5;

/// Text in a script: its characters and the language whose font has them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Native {
    /// The node id, which ends the name of the font's command.
    pub font: String,
    pub text: String,
}

/// A sign with its name and what it stands for.
#[derive(Debug, Serialize)]
pub struct SignCell {
    pub text: String,
    pub name: String,
    /// The phonemes it writes today.
    pub sounds: Vec<String>,
    /// Whether it is often silent.
    pub silent: bool,
}

#[derive(Debug, Serialize)]
pub struct SyllableRow {
    pub label: String,
    pub cells: Vec<Option<String>>,
}

/// The signs of a syllabary by consonant and vowel.
#[derive(Debug, Serialize)]
pub struct SyllableTable {
    pub vowels: Vec<String>,
    pub rows: Vec<SyllableRow>,
}

#[derive(Debug, Serialize)]
pub struct WordSign {
    pub text: String,
    pub gloss: String,
}

/// Word signs that share an element, which hints at their meaning.
#[derive(Debug, Serialize)]
pub struct ElementRow {
    pub element: String,
    pub signs: Vec<WordSign>,
}

#[derive(Debug, Serialize)]
pub struct FinalForm {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct OldSpelling {
    pub gloss: String,
    pub text: String,
    pub transliteration: String,
    pub then: String,
    pub now: String,
}

/// Two words that sound alike and are spelled apart.
#[derive(Debug, Serialize)]
pub struct Homophones {
    pub sound: String,
    pub words: [WordSign; 2],
}

/// How a feature is written: `mark`, `doubled` or `unwritten`, or `letter`.
#[derive(Debug, Serialize)]
pub struct ConventionView {
    pub feature: &'static str,
    pub how: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Given {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
pub struct Pair {
    pub sound: String,
    pub letters: [String; 2],
}

#[derive(Debug, Serialize)]
pub struct NewLetter {
    pub sound: String,
    pub model: Option<String>,
}

/// A word without and with the marks an abjad has for short vowels.
#[derive(Debug, Serialize)]
pub struct Pointed {
    pub gloss: String,
    pub plain: String,
    pub full: String,
    pub sound: String,
}

/// The sign of a syllable, and some signs for words that hold it.
#[derive(Debug, Serialize)]
pub struct SoundPart {
    pub text: String,
    pub sound: String,
    pub words: Vec<WordSign>,
}

/// What was done at one date to fit the script to the language.
#[derive(Debug, Default, Serialize)]
pub struct Adaptation {
    pub date_bp: u32,
    /// Whether spelling was reformed at the time.
    pub reform: bool,
    pub given: Vec<Given>,
    pub new: Vec<NewLetter>,
    /// Sounds that came to be written with the letters of two others.
    pub pairs: Vec<Pair>,
    pub dropped: Vec<String>,
    /// The sounds whose pairs of letters went out of use, and what the marks
    /// were for that did.
    pub pairs_dropped: Vec<String>,
    pub marks_dropped: Vec<String>,
}

/// Two letters joined, beside the two apart.
#[derive(Debug, Serialize)]
pub struct Joined {
    pub text: String,
    pub parts: [String; 2],
}

/// A letter with its name.
#[derive(Debug, Serialize)]
pub struct NameCell {
    pub text: String,
    pub name: String,
    /// What the name means, if it is still a word.
    pub gloss: Option<String>,
}

/// The letters in the order of recital.
#[derive(Debug, Serialize)]
pub struct Names {
    /// Whether they were named by words, and not by their sounds.
    pub words: bool,
    pub rows: Vec<Vec<NameCell>>,
    /// How many of the names are words of the language.
    pub alive: usize,
    pub count: usize,
    /// A name that is a word and no longer begins with a sound of its
    /// letter.
    pub out_of_step: Option<OutOfStep>,
}

#[derive(Debug, Serialize)]
pub struct OutOfStep {
    pub letter: NameCell,
    pub name: String,
    /// The phonemes the letter writes today.
    pub sounds: Vec<String>,
}

/// One shape of a sign. `how` is a key for the template.
#[derive(Debug, Serialize)]
pub struct ShapeView {
    pub text: String,
    pub how: &'static str,
    pub date_bp: u32,
}

/// A sign, step by step from its first shape known.
#[derive(Debug, Serialize)]
pub struct EvolvedView {
    pub name: String,
    pub shapes: Vec<ShapeView>,
}

/// The signs shown step by step.
#[derive(Debug, Serialize)]
pub struct Evolution {
    pub signs: Vec<EvolvedView>,
    /// The most shapes one of them has.
    pub longest: usize,
    /// The language the first shapes are of, if not this one.
    pub since: Option<String>,
}

/// A sign's shapes with the code points they have in the language's font.
pub struct Evolved {
    name: String,
    steps: Vec<Step>,
    pub shapes: Vec<(char, Glyph)>,
}

/// A stretch of a line of an inscription, all of it lost or none.
#[derive(Debug, Serialize)]
pub struct Stretch {
    pub text: String,
    pub lost: bool,
    /// Whether it breaks off inside a word, so that its last letter is not
    /// one that ends a word.
    pub cut: bool,
}

/// An inscription as it stands, and its sentences with what is lost in
/// brackets.
#[derive(Debug, Serialize)]
pub struct InscriptionView {
    pub support: String,
    pub date_bp: u32,
    pub title: String,
    pub lines: Vec<Vec<Stretch>>,
    pub sentences: Vec<SentenceView>,
}

/// A number with its sign or signs.
#[derive(Debug, Serialize)]
pub struct NumberCell {
    pub value: u32,
    pub text: String,
}

/// How numbers are written.
#[derive(Debug, Serialize)]
pub struct NumbersView {
    /// `additive`, `alphabetic` or `place`.
    pub system: &'static str,
    pub base: u32,
    pub signs: Vec<Vec<NumberCell>>,
    /// Some numbers that take more than one sign.
    pub examples: Vec<NumberCell>,
    /// The number of a letter, or of what was one, for an additive system
    /// that takes signs from the words for the numbers.
    pub from_word: Option<NumberCell>,
    /// A number whose sign is a letter that writes no sound any more.
    pub relic: Option<NumberCell>,
}

/// A borrowed word in the spelling of the lender.
#[derive(Debug, Serialize)]
pub struct ForeignWord {
    pub gloss: String,
    pub text: String,
    pub transliteration: String,
    pub now: String,
    pub from: String,
}

/// The silent signs for the kind of a word's meaning.
#[derive(Debug, Serialize)]
pub struct Determinatives {
    /// Whether they stand before their word.
    pub before: bool,
    pub signs: Vec<WordSign>,
}

/// A change of the hand or in how the script is used. `how` is a key for the
/// template.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ChangeView {
    pub how: &'static str,
    /// The people it was learned from.
    pub from: Option<String>,
    /// Whether the script had it once before and gave it up.
    pub again: bool,
}

/// The changes of one period; it ends at 0 in the present.
#[derive(Debug, Serialize)]
pub struct ChangesView {
    pub date_bp: u32,
    pub end_bp: u32,
    pub changes: Vec<ChangeView>,
}

/// A sign as it was and as it is.
#[derive(Debug, Serialize)]
pub struct Redrawn {
    pub name: String,
    pub before: Native,
    /// Whether `before` is a historical form in the language's own font.
    pub historical: bool,
    pub after: String,
}

/// The parent's script, which a language exchanged for another.
#[derive(Debug, Serialize)]
pub struct GivenUp {
    pub from: String,
    pub kind: &'static str,
}

#[derive(Debug, Serialize)]
pub struct WritingView {
    /// The node id, which ends the names of its font commands.
    pub key: String,
    pub kind: &'static str,
    pub logograms: bool,
    /// `invented`, `inherited` or `borrowed`.
    pub origin: &'static str,
    /// The language it was inherited or borrowed from.
    pub from: String,
    /// When it was made or borrowed.
    pub since_bp: Option<u32>,
    /// The language whose speakers first made the script, if not this one.
    pub maker: Option<String>,
    /// The script it had before it borrowed this one.
    pub given_up: Option<GivenUp>,
    pub sign_count: usize,
    pub nib: &'static str,
    pub headline: bool,
    /// Whether the letters of a word are tied together, and some that are
    /// not tied to the next one.
    pub cursive: bool,
    pub untied: Vec<String>,
    pub pointed: Option<Pointed>,
    pub sound_part: Option<SoundPart>,
    pub right_to_left: bool,
    /// What stands between words: `none`, `sign` or `space`.
    pub division: &'static str,
    /// The divider, and the marks for the end of a sentence and of a text.
    pub divider: Option<String>,
    pub sentence_end: Option<String>,
    pub text_end: Option<String>,
    pub determinatives: Option<Determinatives>,
    pub inherent: Option<String>,
    /// Whether vowels that begin a word are written on a carrier.
    pub carrier: bool,
    pub consonants: Vec<Vec<SignCell>>,
    pub vowels: Vec<Vec<SignCell>>,
    /// Whether any of these letters is often silent.
    pub silent: bool,
    pub syllables: Option<SyllableTable>,
    /// Sounds written with two letters; `name` transliterates the pair.
    pub digraphs: Vec<SignCell>,
    pub ligatures: Vec<Joined>,
    /// The names of the letters, for an attested language.
    pub names: Option<Names>,
    pub marks: Vec<Vec<SignCell>>,
    pub finals: Vec<FinalForm>,
    pub word_signs: usize,
    pub elements: Vec<ElementRow>,
    /// How the features are written that sounds of the language have.
    pub conventions: Vec<ConventionView>,
    pub follows_bp: u32,
    pub words: usize,
    /// How many words are spelled as they were said when the spelling was
    /// settled, and are no longer.
    pub old: usize,
    /// Whether any that came in later are not spelled as they are said.
    pub later: bool,
    pub old_spellings: Vec<OldSpelling>,
    pub homophones: Option<Homophones>,
    /// How many borrowed words keep the lender's spelling, and some of them.
    pub foreign: usize,
    pub foreign_words: Vec<ForeignWord>,
    pub numbers: Option<NumbersView>,
    pub adaptations: Vec<Adaptation>,
    /// Whether it was borrowed without its signs for numbers.
    pub numbers_left: bool,
    pub changes: Vec<ChangesView>,
    pub redrawn_count: usize,
    pub redrawn: Vec<Redrawn>,
    /// A few signs step by step, for an attested language.
    pub evolution: Option<Evolution>,
    pub inscription: Option<InscriptionView>,
}

/// The order of the letters in a chart: by place in the mouth, then by
/// manner, and vowels from high to low.
fn order(seg: Segment) -> (usize, usize, Segment) {
    let place = |p| Place::ALL.iter().position(|x| *x == p).unwrap_or(0);
    let manner = |m| Manner::ALL.iter().position(|x| *x == m).unwrap_or(0);
    let height = |h| Height::ALL.iter().position(|x| *x == h).unwrap_or(0);
    let backness = |b| Backness::ALL.iter().position(|x| *x == b).unwrap_or(0);
    match seg {
        Segment::Consonant(c) => (place(c.place), manner(c.manner), seg),
        Segment::Vowel(v) => (height(v.height), backness(v.backness), seg),
    }
}

fn rows<T>(cells: Vec<T>) -> Vec<Vec<T>> {
    rows_of(cells, COLUMNS)
}

fn rows_of<T>(cells: Vec<T>, columns: usize) -> Vec<Vec<T>> {
    let mut out: Vec<Vec<T>> = Vec::new();
    for cell in cells {
        match out.last_mut() {
            Some(row) if row.len() < columns => row.push(cell),
            _ => out.push(vec![cell]),
        }
    }
    out
}

/// Whether a sign writes sounds by itself.
const fn is_letter(role: &Role) -> bool {
    matches!(
        role,
        Role::Letter { .. } | Role::Syllable { .. } | Role::Carrier
    )
}

const fn kind_name(k: ScriptKind) -> &'static str {
    match k {
        ScriptKind::Alphabet => "alphabet",
        ScriptKind::Abjad => "abjad",
        ScriptKind::Abugida => "abugida",
        ScriptKind::Syllabary => "syllabary",
    }
}

const fn feature_name(f: Feature) -> &'static str {
    match f {
        Feature::Long => "length",
        Feature::Nasal => "nasality",
        Feature::Aspirated => "aspiration",
        Feature::Breathy => "breathy voice",
        Feature::Ejective => "glottalization",
        Feature::Labialized => "labialization",
        Feature::Palatalized => "palatalization",
        Feature::Tone => "tone",
    }
}

/// What a mark for a feature or a tone is for.
fn mark_name(role: &Role) -> Option<String> {
    match role {
        Role::FeatureMark { feature } => Some(feature_name(*feature).to_owned()),
        Role::ToneMark { tone } => Some(format!("{} tone", tone.label())),
        _ => None,
    }
}

struct Builder<'a> {
    name_of: &'a dyn Fn(&str) -> String,
    record: &'a FamilyRecord,
    lang: &'a Language,
    history: Option<&'a History>,
    w: &'a Writing,
}

impl Builder<'_> {
    fn script(&self) -> &Script {
        &self.w.script
    }

    fn cell(&self, sign: &Sign, sound: Segment, text: String) -> SignCell {
        let value = self.w.spelling.values.get(&sound);
        SignCell {
            text,
            name: sign.transliteration.clone(),
            sounds: value.map_or_else(Vec::new, |v| {
                v.sounds.iter().map(ToString::to_string).collect()
            }),
            silent: value.is_some_and(|v| v.silent),
        }
    }

    fn letters(&self, vowels: bool) -> Vec<Vec<SignCell>> {
        let mut signs: Vec<(Segment, &Sign)> = self
            .script()
            .signs
            .iter()
            .filter_map(|s| match s.role {
                Role::Letter { sound } if sound.is_vowel() == vowels => Some((sound, s)),
                _ => None,
            })
            .collect();
        signs.sort_by_key(|(sound, _)| order(*sound));
        let cells = signs
            .into_iter()
            .map(|(sound, s)| self.cell(s, sound, s.char.to_string()));
        let mut cells: Vec<SignCell> = cells.collect();
        // The carrier goes with the vowels, if they have letters.
        let any_vowels = self
            .script()
            .signs
            .iter()
            .any(|s| matches!(s.role, Role::Letter { sound } if sound.is_vowel()));
        if vowels == any_vowels
            && let Some(s) = self.script().sign(&Role::Carrier)
        {
            cells.push(SignCell {
                text: s.char.to_string(),
                name: s.transliteration.clone(),
                sounds: Vec::new(),
                silent: false,
            });
        }
        rows(cells)
    }

    fn digraphs(&self) -> Vec<SignCell> {
        let script = self.script();
        let pairs = script.digraphs.iter().filter_map(|(&sound, parts)| {
            let [a, b] = parts.map(|sound| script.sign(&Role::Letter { sound }));
            let (a, b) = (a?, b?);
            let text: String = [a.char, b.char].iter().collect();
            let name = format!("{}{}", a.transliteration, b.transliteration);
            let cell = self.cell(a, sound, script.as_set(&text));
            Some(SignCell { name, ..cell })
        });
        pairs.collect()
    }

    fn names(&self) -> Option<Names> {
        let script = self.script();
        let order = script.abecedary.as_ref()?;
        let mut out_of_step = None;
        let mut alive = 0;
        let cells: Vec<NameCell> = order
            .letters
            .iter()
            .filter_map(|l| {
                let sign = script.sign_by_id(l.sign)?;
                let word = l.lexeme.and_then(|id| self.lang.lexicon.get(id));
                alive += usize::from(word.is_some());
                let cell = || NameCell {
                    text: sign.char.to_string(),
                    name: self.lang.orthography.spell(&l.name),
                    gloss: word.map(|w| glosses(self.record, &w.concepts)),
                };
                let value = match sign.role {
                    Role::Letter { sound } => self.w.spelling.values.get(&sound),
                    _ => None,
                };
                if let (Some(v), Some(first)) = (value, l.name.segments().first())
                    && word.is_some()
                    && out_of_step.is_none()
                    && !v.sounds.is_empty()
                    // What a mark adds to a letter does not make it another.
                    && !v.sounds.iter().any(|s| script.key(*s) == script.key(*first))
                {
                    out_of_step = Some(OutOfStep {
                        letter: cell(),
                        name: l.name.to_string(),
                        sounds: v.sounds.iter().map(ToString::to_string).collect(),
                    });
                }
                Some(cell())
            })
            .collect();
        Some(Names {
            words: order.naming == Naming::Words,
            alive,
            count: cells.len(),
            rows: rows(cells),
            out_of_step,
        })
    }

    fn ligatures(&self) -> Vec<Joined> {
        let script = self.script();
        let char_of = |id| script.sign_by_id(id).map(|s| s.char);
        let joined = script.ligatures.iter().filter_map(|l| {
            let (a, b) = (char_of(l.signs[0])?, char_of(l.signs[1])?);
            Some(Joined {
                text: script.as_set(&String::from_iter([a, b])),
                parts: [a.to_string(), b.to_string()],
            })
        });
        joined.collect()
    }

    /// The marks, each on a letter that shows it.
    fn marks(&self) -> Vec<Vec<SignCell>> {
        let signs = &self.script().signs;
        let bases = signs.iter().filter(|s| {
            let syllable = matches!(
                s.role,
                Role::Syllable {
                    consonant: Some(_),
                    ..
                }
            );
            syllable || matches!(s.role, Role::Letter { sound } if !sound.is_vowel())
        });
        let consonant = bases.map(|s| s.char).next();
        let vowel = signs
            .iter()
            .find(|s| matches!(s.role, Role::Letter { sound } if sound.is_vowel()));
        // Marks for what vowels have go on a vowel, if those have letters.
        let on_vowel = |role: &Role| {
            matches!(
                role,
                Role::ToneMark { .. }
                    | Role::FeatureMark {
                        feature: Feature::Nasal | Feature::Long
                    }
            )
        };
        let mut marks: Vec<&Sign> = signs.iter().filter(|s| s.mark.is_some()).collect();
        marks.sort_by_key(|s| match s.role {
            Role::VowelMark { vowel } => (0, Some(order(vowel))),
            Role::Mute => (1, None),
            _ => (2, None),
        });
        let cells = marks.into_iter().map(|s| {
            let base = vowel
                .filter(|_| on_vowel(&s.role))
                .map(|v| v.char)
                .or(consonant)
                .or(vowel.map(|v| v.char));
            let text = base.into_iter().chain([s.char]).collect();
            let named = |name: String| SignCell {
                text: String::new(),
                name,
                sounds: Vec::new(),
                silent: false,
            };
            let cell = match &s.role {
                // An abjad's marks are for the short vowels, and what it
                // spells with letters says nothing of them.
                Role::VowelMark { vowel } if self.script().kind == ScriptKind::Abjad => {
                    let script = self.script();
                    let of = |v: &Segment| !script.needs_letter(*v) && script.key(*v) == *vowel;
                    let sounds = self.lang.phonology.inventory.all().filter(of);
                    SignCell {
                        text: String::new(),
                        name: s.transliteration.clone(),
                        sounds: sounds.map(|v| v.to_string()).collect(),
                        silent: false,
                    }
                }
                Role::VowelMark { vowel } => self.cell(s, *vowel, String::new()),
                Role::Mute => named("no vowel".to_owned()),
                role => named(mark_name(role).unwrap_or_else(|| s.transliteration.clone())),
            };
            SignCell { text, ..cell }
        });
        rows(cells.collect())
    }

    fn syllables(&self) -> Option<SyllableTable> {
        let mut signs = BTreeMap::new();
        let mut names = BTreeMap::new();
        for s in &self.script().signs {
            if let Role::Syllable { consonant, vowel } = s.role {
                signs.insert((consonant, vowel), s);
                if consonant.is_none() {
                    names.insert(vowel, s.transliteration.clone());
                }
            }
        }
        let sorted = |set: BTreeSet<Segment>| {
            let mut v: Vec<Segment> = set.into_iter().collect();
            v.sort_by_key(|s| order(*s));
            v
        };
        let vowels = sorted(signs.keys().map(|k| k.1).collect());
        let consonants = sorted(signs.keys().filter_map(|k| k.0).collect());
        let row = |c: Option<Segment>| SyllableRow {
            label: c.map(|c| c.to_string()).unwrap_or_default(),
            cells: vowels
                .iter()
                .map(|v| signs.get(&(c, *v)).map(|s| s.char.to_string()))
                .collect(),
        };
        (!signs.is_empty()).then(|| SyllableTable {
            vowels: vowels.iter().map(ToString::to_string).collect(),
            rows: std::iter::once(None)
                .chain(consonants.into_iter().map(Some))
                .map(row)
                .filter(|r| r.cells.iter().any(Option::is_some))
                .collect(),
        })
    }

    fn elements(&self) -> Vec<ElementRow> {
        let mut by: BTreeMap<&str, Vec<WordSign>> = BTreeMap::new();
        for s in &self.script().signs {
            if let Role::Word {
                concept,
                element: Some(e),
                ..
            } = &s.role
            {
                by.entry(e).or_default().push(WordSign {
                    text: s.char.to_string(),
                    gloss: glosses(self.record, std::slice::from_ref(concept)),
                });
            }
        }
        let mut rows: Vec<ElementRow> = by
            .into_iter()
            .filter(|(_, signs)| signs.len() > 1)
            .map(|(element, signs)| ElementRow {
                element: element.replace('_', " "),
                signs,
            })
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.signs.len()));
        rows.truncate(ELEMENTS);
        for r in &mut rows {
            r.signs.truncate(WORDS_PER_ELEMENT);
        }
        rows
    }

    /// Whether any sound of the language has a feature.
    fn has(&self, f: Feature) -> bool {
        let phonology = &self.lang.phonology;
        let inventory = &phonology.inventory;
        match f {
            Feature::Tone => !phonology.prosody.tones.is_empty(),
            _ => (inventory.consonants.iter())
                .chain(&inventory.vowels)
                .any(|&s| f.of(s)),
        }
    }

    /// The syllable whose sign is a part of the most signs for words, these
    /// taken from as many fields as there are.
    fn sound_part(&self) -> Option<SoundPart> {
        /// How many words are shown, and how few would show nothing.
        const SHOWN: usize = 4;
        const FEW: usize = 2;
        let signs = &self.script().signs;
        let mut by: BTreeMap<SignId, BTreeMap<&str, WordSign>> = BTreeMap::new();
        for s in signs {
            if let Role::Word {
                concept,
                element: Some(e),
                sound: Some(id),
            } = &s.role
            {
                let word = || WordSign {
                    text: s.char.to_string(),
                    gloss: glosses(self.record, std::slice::from_ref(concept)),
                };
                by.entry(*id).or_default().entry(e).or_insert_with(word);
            }
        }
        let of = |id: SignId| signs.iter().find(|s| s.id == id);
        let known = by.into_iter().filter(|(id, _)| of(*id).is_some());
        let (id, words) = known.max_by_key(|(id, w)| (w.len(), std::cmp::Reverse(*id)))?;
        let sign = of(id)?;
        (words.len() >= FEW).then(|| SoundPart {
            text: sign.char.to_string(),
            sound: sign.transliteration.clone(),
            words: words.into_values().take(SHOWN).collect(),
        })
    }

    /// The word that has the most to gain from marks for its vowels.
    fn pointed(&self) -> Option<Pointed> {
        let words = self.w.words.iter().filter_map(|(id, w)| {
            let l = self.lang.lexicon.get(LexemeId(*id))?;
            // As it is said today, so that the marks can be followed.
            let full = w.pointed.as_ref()?;
            (w.once.is_none() && w.foreign.is_none()).then_some((id, w, full, l))
        });
        let more = |w: &str, full: &str| full.chars().count().saturating_sub(w.chars().count());
        let best = words.max_by_key(|(id, w, full, _)| {
            // Three marks are enough to show it.
            (more(&w.text, full).min(3), std::cmp::Reverse(**id))
        });
        best.map(|(_, w, full, l)| Pointed {
            gloss: glosses(self.record, &l.concepts),
            plain: self.script().as_set(&w.text),
            full: self.script().as_set(full),
            sound: l.form.to_string(),
        })
    }

    /// The letters that nothing after them is tied to, if only a few are not.
    fn untied(&self) -> Vec<String> {
        const MOST: usize = 8;
        let script = self.script();
        let letters = script.signs.iter().filter(|s| s.role.is_letter());
        let next = |s: &&Sign| match (s.links, script.direction) {
            (Some(l), Direction::LeftToRight) => l.right.is_none(),
            (Some(l), Direction::RightToLeft) => l.left.is_none(),
            (None, _) => true,
        };
        let some: Vec<String> = letters.filter(next).map(|s| s.char.to_string()).collect();
        if script.hand.cursive && some.len() <= MOST {
            some
        } else {
            Vec::new()
        }
    }

    /// The words whose spelling is furthest from how they are said.
    fn old_spellings(&self) -> Vec<OldSpelling> {
        let mut found = Vec::new();
        for (id, written) in &self.w.words {
            let (Some(once), Some(l)) =
                (written.once_as_said(), self.lang.lexicon.get(LexemeId(*id)))
            else {
                continue;
            };
            // A word sign says nothing of the sound.
            if self.script().word_sign(&l.concepts).is_some() {
                continue;
            }
            let far = edit_distance(&once.0, &l.form.segments());
            found.push((std::cmp::Reverse(far), *id, written, once, l));
        }
        found.sort_by_key(|f| (f.0, f.1));
        let found = found.into_iter().take(OLD_SPELLINGS);
        found
            .map(|(_, _, written, once, l)| OldSpelling {
                gloss: glosses(self.record, &l.concepts),
                text: self.script().as_set(&written.text),
                transliteration: written.transliteration.clone(),
                then: once.to_string(),
                now: l.form.to_string(),
            })
            .collect()
    }

    fn homophones(&self) -> Option<Homophones> {
        let mut by_form: BTreeMap<String, Vec<WordSign>> = BTreeMap::new();
        for l in &self.lang.lexicon.lexemes {
            let written = self.w.words.get(&l.id.0)?;
            let same = by_form.entry(l.form.to_string()).or_default();
            if same
                .iter()
                .all(|w| w.text != self.script().as_set(&written.text))
            {
                same.push(WordSign {
                    text: self.script().as_set(&written.text),
                    gloss: glosses(self.record, &l.concepts),
                });
            }
        }
        by_form.into_iter().find_map(|(sound, words)| {
            let mut words = words.into_iter();
            let words = [words.next()?, words.next()?];
            Some(Homophones { sound, words })
        })
    }

    fn numbers(&self) -> Option<NumbersView> {
        let script = self.script();
        let numbers = script.numbers.as_ref()?;
        let sign_of = |id: SignId| script.sign_by_id(id);
        let cell = |(&value, &id): (&u32, &SignId)| {
            let text = sign_of(id)?.char.to_string();
            Some(NumberCell { value, text })
        };
        let signs: Vec<NumberCell> = numbers.signs.iter().filter_map(cell).collect();
        let first = |wanted: &dyn Fn(&Role) -> bool| {
            let mut all = numbers.signs.iter();
            let found = all.find(|(_, id)| sign_of(**id).is_some_and(|s| wanted(&s.role)));
            found.and_then(cell)
        };
        let additive = numbers.system == NumberSystem::Additive;
        let alphabetic = numbers.system == NumberSystem::Alphabetic;
        Some(NumbersView {
            system: match numbers.system {
                NumberSystem::Additive => "additive",
                NumberSystem::Alphabetic => "alphabetic",
                NumberSystem::Place => "place",
            },
            base: numbers.base,
            examples: NUMBERS
                .into_iter()
                .filter_map(|value| {
                    let text = script.as_set(&script.number(value)?);
                    Some(NumberCell { value, text })
                })
                .collect(),
            from_word: first(&|r| !matches!(r, Role::Number { .. })).filter(|_| additive),
            relic: first(&|r| matches!(r, Role::Number { .. })).filter(|_| alphabetic),
            signs: rows_of(signs, 10),
        })
    }

    /// The words that keep the spelling they were borrowed with, those
    /// furthest from their pronunciation first.
    fn foreign_words(&self) -> Vec<ForeignWord> {
        let mut found = Vec::new();
        for (id, written) in &self.w.words {
            let word = self.lang.lexicon.get(LexemeId(*id));
            if let (Some(foreign), Some(l)) = (&written.foreign, word) {
                let far = edit_distance(&foreign.letters.0, &l.form.segments());
                found.push((std::cmp::Reverse(far), *id, written, foreign, l));
            }
        }
        found.sort_by_key(|f| (f.0, f.1));
        let words = found.into_iter();
        words
            .map(|(_, _, written, foreign, l)| ForeignWord {
                gloss: glosses(self.record, &l.concepts),
                text: self.script().as_set(&written.text),
                transliteration: written.transliteration.clone(),
                now: l.form.to_string(),
                from: (self.name_of)(&foreign.from),
            })
            .collect()
    }

    fn adaptations(&self) -> Vec<Adaptation> {
        let mut out: Vec<Adaptation> = Vec::new();
        for c in &self.w.changes {
            if !matches!(
                c.change,
                Change::Reform
                    | Change::Reassigned { .. }
                    | Change::NewLetter { .. }
                    | Change::Digraph { .. }
                    | Change::Dropped { .. }
                    | Change::PairDropped { .. }
                    | Change::MarkDropped { .. }
            ) {
                continue;
            }
            if out.last().is_none_or(|a| a.date_bp != c.date_bp) {
                out.push(Adaptation {
                    date_bp: c.date_bp,
                    ..Adaptation::default()
                });
            }
            let Some(a) = out.last_mut() else {
                continue;
            };
            match &c.change {
                Change::Reform => a.reform = true,
                Change::Reassigned { from, to, .. } => a.given.push(Given {
                    from: from.to_string(),
                    to: to.to_string(),
                }),
                Change::NewLetter { sound, model, .. } => a.new.push(NewLetter {
                    sound: sound.to_string(),
                    model: model.map(|m| m.to_string()),
                }),
                Change::Digraph { sound, letters } => a.pairs.push(Pair {
                    sound: sound.to_string(),
                    letters: letters.map(|l| l.to_string()),
                }),
                Change::Dropped { sound } => a.dropped.push(sound.to_string()),
                Change::PairDropped { sound, .. } => a.pairs_dropped.push(sound.to_string()),
                Change::MarkDropped { mark } => a.marks_dropped.extend(mark_name(mark)),
                _ => {}
            }
        }
        out
    }

    /// Whether a change is that the script came without its numbers.
    fn leaves_numbers(&self, c: &ScriptChange) -> bool {
        let lost = matches!(c.change, Change::Numbers { system: None, .. });
        lost && matches!(self.w.origin, ScriptOrigin::Borrowed { date_bp, .. } if date_bp == c.date_bp)
    }

    /// The changes of the hand and of the use of the script, the oldest
    /// first.
    fn changes(&self) -> Vec<ChangesView> {
        let mut by_date: BTreeMap<std::cmp::Reverse<u32>, Vec<ChangeView>> = BTreeMap::new();
        let mut given_up: BTreeSet<&str> = BTreeSet::new();
        for c in self.w.changes.iter().filter(|c| !self.leaves_numbers(c)) {
            let how = match &c.change {
                Change::Hand { how, .. } => match how {
                    HandChange::Rounded => "rounded",
                    HandChange::Straightened => "straightened",
                    HandChange::Slant { to: 0 } => "upright",
                    HandChange::Slant { .. } => "slanted",
                    HandChange::Pen { nib, .. } => match nib {
                        Nib::Round => "round_pen",
                        Nib::Broad => "broad_pen",
                        Nib::Brush => "brush",
                        Nib::Knife => "knife",
                        Nib::Wedge => "wedge",
                    },
                    HandChange::Cursive { on: true } => "cursive",
                    HandChange::Cursive { on: false } => "no_cursive",
                    HandChange::Headline { on: true } => "headline",
                    HandChange::Headline { on: false } => "no_headline",
                },
                Change::Turned { to, .. } => match to {
                    Direction::LeftToRight => "turned_right",
                    Direction::RightToLeft => "turned_left",
                },
                Change::Division { to, .. } => match to {
                    Division::None => "no_division",
                    Division::Sign => "divider",
                    Division::Space => "space",
                },
                Change::Stop { role, used, .. } => match (role, used) {
                    (Role::TextEnd, true) => "text_end",
                    (Role::TextEnd, false) => "no_text_end",
                    (_, true) => "sentence_end",
                    (_, false) => "no_sentence_end",
                },
                Change::Named { .. } => "named",
                Change::Ligature { used, .. } => {
                    if *used {
                        "ligature"
                    } else {
                        "no_ligature"
                    }
                }
                Change::Determinatives { placement, .. } => match placement {
                    Some(_) => "determinatives",
                    None => "no_determinatives",
                },
                Change::Numbers { system, .. } => match system {
                    Some(NumberSystem::Additive) => "additive",
                    Some(NumberSystem::Alphabetic) => "alphabetic",
                    Some(NumberSystem::Place) => "place",
                    None => "no_numbers",
                },
                _ => continue,
            };
            let from = match &c.change {
                Change::Numbers { from, .. } => from.as_deref().map(self.name_of),
                _ => None,
            };
            let told = by_date.entry(std::cmp::Reverse(c.date_bp)).or_default();
            given_up.extend(how.strip_prefix("no_"));
            let again = given_up.contains(how);
            let new = ChangeView { how, from, again };
            if !told.contains(&new) {
                told.push(new);
            }
        }
        let by_date = by_date.into_iter();
        by_date
            .map(|(std::cmp::Reverse(date_bp), changes)| ChangesView {
                date_bp,
                end_bp: self.history.map_or(date_bp, |h| period_end(h, date_bp)),
                changes,
            })
            .collect()
    }

    /// The inscription in lines, in the order in which their signs are set.
    fn inscription(&self) -> Option<InscriptionView> {
        let i = self.w.inscription.as_ref()?;
        let script = self.script();
        let text = &self.lang.sentences.text;
        let mut lines: Vec<Vec<Stretch>> = Vec::new();
        let mut sentences = Vec::new();
        for of_sentence in i.words.chunk_by(|a, b| a.sentence == b.sentence) {
            let at = of_sentence[0].sentence;
            let plain: Vec<String> = of_sentence
                .iter()
                .map(|w| w.signs.iter().map(|s| s.text.as_str()).collect())
                .collect();
            let whole = script.punctuate(&plain, true, at + 1 == text.len());
            for ((w, plain), whole) in of_sentence.iter().zip(&plain).zip(&whole) {
                if lines.len() <= w.line {
                    lines.resize_with(w.line + 1, Vec::new);
                }
                let line = &mut lines[w.line];
                let runs: Vec<_> = w.signs.chunk_by(|a, b| a.lost == b.lost).collect();
                for (k, run) in runs.iter().enumerate() {
                    let text: String = run.iter().map(|s| s.text.as_str()).collect();
                    line.push(Stretch {
                        text: script.as_set(&text),
                        lost: run[0].lost,
                        cut: k + 1 < runs.len(),
                    });
                }
                let after = &whole[plain.len()..];
                if !after.is_empty() {
                    line.push(Stretch {
                        text: after.to_owned(),
                        lost: after != " " && w.signs.last().is_some_and(|s| s.lost),
                        cut: false,
                    });
                }
            }
            sentences.push(self.edited(text.get(at)?, of_sentence));
        }
        for line in &mut lines {
            // The space at the end of a line is not seen.
            line.pop_if(|s| s.text == " ");
            if script.direction == Direction::RightToLeft {
                line.reverse();
            }
        }
        Some(InscriptionView {
            support: i.support.clone(),
            date_bp: i.date_bp,
            title: self.record.text_title.clone(),
            lines,
            sentences,
        })
    }

    /// A sentence transliterated sign by sign, with brackets around what is
    /// lost.
    fn edited(&self, s: &Sentence, inscribed: &[InscribedWord]) -> SentenceView {
        let syllabic = self.script().kind == ScriptKind::Syllabary;
        let mut view = sentence_view::sentence(s, None, false);
        for (k, word) in view.words.iter_mut().enumerate() {
            let Some(w) = inscribed.iter().find(|w| w.word == k) else {
                "–".clone_into(&mut word.spelling);
                continue;
            };
            let mut out = String::new();
            let mut lost = false;
            for (j, sign) in w.signs.iter().enumerate() {
                if lost && !sign.lost {
                    out.push(']');
                }
                if j > 0 && syllabic {
                    out.push('-');
                }
                if sign.lost && !lost {
                    out.push('[');
                }
                lost = sign.lost;
                out.push_str(&sign.reading);
            }
            if lost {
                out.push(']');
            }
            word.spelling = out;
        }
        view
    }

    fn determinatives(&self) -> Option<Determinatives> {
        let signs = self.script().signs.iter().filter_map(|s| match &s.role {
            Role::Determinative { field } => Some(WordSign {
                text: s.char.to_string(),
                gloss: field.clone(),
            }),
            _ => None,
        });
        Some(Determinatives {
            before: self.script().determinatives? == Placement::Before,
            signs: signs.collect(),
        })
    }

    /// The letters that look different from how the branch received or made
    /// them: how many, and those that changed the most.
    fn redrawn(&self, id: &str, parent: Option<(&str, &Writing)>) -> (usize, Vec<Redrawn>) {
        let inherited = parent.filter(|_| matches!(self.w.origin, ScriptOrigin::Inherited { .. }));
        let mut out = Vec::new();
        for s in &self.script().signs {
            // Marks are too small to compare by eye, and the signs for words
            // too many.
            if !is_letter(&s.role) {
                continue;
            }
            let theirs = inherited.and_then(|(font, w)| {
                let sign = w.script.sign_by_id(s.id)?;
                Some((font, sign))
            });
            let (old, font, char, historical) = match (&s.first, theirs) {
                (Some(first), _) => (first, id, s.char, true),
                (None, Some((font, sign))) => (&sign.glyph, font, sign.char, false),
                (None, None) => continue,
            };
            // As in the figure of the steps, any change that shows counts.
            let (then, now) = (Look::of(old), Look::of(&s.glyph));
            if then.passes_for(&now) {
                continue;
            }
            let far = then.distance(&now);
            let redrawn = Redrawn {
                name: s.transliteration.clone(),
                before: Native {
                    font: font.to_owned(),
                    text: char.to_string(),
                },
                historical,
                after: s.char.to_string(),
            };
            out.push((std::cmp::Reverse(far), out.len(), redrawn));
        }
        let n = out.len();
        out.sort_by_key(|r| (r.0, r.1));
        out.truncate(REDRAWN);
        out.sort_by_key(|r| r.1);
        (n, out.into_iter().map(|r| r.2).collect())
    }
}

/// The view of a language's writing, if it is written.
#[must_use]
pub fn build(
    record: &FamilyRecord,
    node: &LanguageNode,
    parent: Option<&LanguageNode>,
    name_of: &dyn Fn(&str) -> String,
) -> Option<WritingView> {
    let w = node.language.writing.as_ref()?;
    let b = Builder {
        name_of,
        record,
        lang: &node.language,
        history: node.history.as_ref(),
        w,
    };
    let script = &w.script;
    let (origin, from, since_bp) = match &w.origin {
        ScriptOrigin::Invented { date_bp } => ("invented", String::new(), Some(*date_bp)),
        ScriptOrigin::Inherited { from } => ("inherited", name_of(from), None),
        ScriptOrigin::Borrowed { from, date_bp } => ("borrowed", name_of(from), Some(*date_bp)),
    };
    let finals = script.signs.iter().filter(|s| s.final_form.is_some());
    let theirs = parent.and_then(|p| Some((p.id.as_str(), p.language.writing.as_ref()?)));
    let (redrawn_count, redrawn) = b.redrawn(&node.id, theirs);
    let mut foreign_words = b.foreign_words();
    let foreign = foreign_words.len();
    foreign_words.truncate(FOREIGN);
    let char_of = |role: Role| script.sign(&role).map(|s| s.char.to_string());
    let is_word = |s: &&Sign| matches!(s.role, Role::Word { .. });
    let (consonants, vowels) = (b.letters(false), b.letters(true));
    Some(WritingView {
        key: node.id.clone(),
        kind: kind_name(script.kind),
        logograms: script.logograms,
        origin,
        from,
        since_bp,
        maker: (w.maker != node.id).then(|| name_of(&w.maker)),
        given_up: parent.filter(|_| origin == "borrowed").and_then(|p| {
            Some(GivenUp {
                from: name_of(&p.id),
                kind: kind_name(p.language.writing.as_ref()?.script.kind),
            })
        }),
        sign_count: script.signs.len(),
        nib: match script.hand.nib {
            Nib::Round => "round",
            Nib::Broad => "broad",
            Nib::Brush => "brush",
            Nib::Knife => "knife",
            Nib::Wedge => "wedge",
        },
        headline: script.hand.headline,
        cursive: script.hand.cursive,
        untied: b.untied(),
        pointed: b.pointed(),
        sound_part: b.sound_part(),
        right_to_left: script.direction == Direction::RightToLeft,
        division: match script.division {
            Division::None => "none",
            Division::Sign => "sign",
            Division::Space => "space",
        },
        divider: char_of(Role::Divider),
        sentence_end: char_of(Role::SentenceEnd),
        text_end: char_of(Role::TextEnd),
        determinatives: b.determinatives(),
        inherent: script.inherent.map(|v| v.to_string()),
        carrier: script.sign(&Role::Carrier).is_some(),
        silent: consonants.iter().chain(&vowels).flatten().any(|c| c.silent),
        consonants,
        vowels,
        syllables: b.syllables(),
        digraphs: b.digraphs(),
        ligatures: b.ligatures(),
        names: b.names().filter(|_| node.children.is_empty()),
        marks: b.marks(),
        finals: finals
            .map(|s| FinalForm {
                name: s.transliteration.clone(),
                text: s.char.to_string(),
            })
            .collect(),
        word_signs: script.signs.iter().filter(is_word).count(),
        elements: b.elements(),
        conventions: script
            .conventions
            .iter()
            .filter(|(f, _)| b.has(**f))
            .map(|(f, how)| ConventionView {
                feature: feature_name(*f),
                how: match how {
                    Convention::Letter => "letter",
                    Convention::Mark => "mark",
                    Convention::Doubled => "doubled",
                    Convention::Unwritten => "unwritten",
                },
            })
            .collect(),
        follows_bp: w.spelling.follows_bp,
        words: w.words.len(),
        old: w
            .words
            .values()
            .filter(|x| x.once_as_said().is_some())
            .count(),
        later: (w.words.values()).any(|x| x.once.is_some() && x.since_bp.is_some()),
        old_spellings: b.old_spellings(),
        homophones: b.homophones(),
        foreign,
        foreign_words,
        numbers: b.numbers(),
        adaptations: b.adaptations(),
        numbers_left: w.changes.iter().any(|c| b.leaves_numbers(c)),
        changes: b.changes(),
        redrawn_count,
        redrawn,
        evolution: evolution_view(record, node, name_of),
        inscription: b.inscription(),
    })
}

/// A few signs of an attested language that have gone through the most
/// shapes, back to where the script was made or borrowed.
#[must_use]
pub fn evolution(record: &FamilyRecord, node: &LanguageNode) -> Vec<Evolved> {
    let (Some(w), true) = (&node.language.writing, node.children.is_empty()) else {
        return Vec::new();
    };
    let line: Vec<&Writing> = record
        .script_line(&node.id)
        .into_iter()
        .filter_map(|n| n.language.writing.as_ref())
        .collect();
    let letters = w.script.signs.iter().filter(|s| is_letter(&s.role));
    let mut signs: Vec<(&Sign, Vec<Step>)> = letters
        .map(|s| (s, steps::steps(&line, s.id)))
        .filter(|(_, steps)| (LEAST_STEPS..=MOST_STEPS).contains(&steps.len()))
        .collect();
    signs.sort_by_key(|(s, steps)| (std::cmp::Reverse(steps.len()), s.id));
    signs.truncate(EVOLVED);
    // The last private-use plane is not used by the record.
    let mut chars = '\u{100000}'..='\u{10FFFD}';
    signs
        .into_iter()
        .map(|(s, steps)| Evolved {
            name: s.transliteration.clone(),
            shapes: chars
                .by_ref()
                .zip(steps.iter().map(|x| x.glyph.clone()))
                .take(steps.len())
                .collect(),
            steps,
        })
        .collect()
}

fn evolution_view(
    record: &FamilyRecord,
    node: &LanguageNode,
    name_of: &dyn Fn(&str) -> String,
) -> Option<Evolution> {
    let signs = evolution(record, node);
    let longest = signs.iter().map(|e| e.steps.len()).max()?;
    let first = record.script_line(&node.id).first()?.id.clone();
    let shape = |(step, (char, _)): (&Step, &(char, Glyph))| ShapeView {
        text: char.to_string(),
        date_bp: step.date_bp,
        how: match step.how {
            StepKind::First => "first",
            StepKind::Rounded => "rounded",
            StepKind::Straightened => "straightened",
            StepKind::Turned | StepKind::Redrawn(Redrawing::Mirror) => "turned",
            StepKind::Redrawn(Redrawing::DropStroke) => "dropped",
            StepKind::Redrawn(Redrawing::JoinStrokes) => "joined",
            StepKind::Redrawn(Redrawing::Bend) => "bent",
            StepKind::Redrawn(Redrawing::MoveEnd) => "moved",
            StepKind::Redrawn(Redrawing::Lengthen) => "lengthened",
            StepKind::Redrawn(Redrawing::Shorten) => "shortened",
        },
    };
    Some(Evolution {
        longest,
        since: (first != node.id).then(|| name_of(&first)),
        signs: signs
            .iter()
            .map(|e| EvolvedView {
                name: e.name.clone(),
                shapes: e.steps.iter().zip(&e.shapes).map(shape).collect(),
            })
            .collect(),
    })
}

/// A font to load, by node id.
#[derive(Debug, Serialize)]
pub struct FontView {
    pub key: String,
    /// Whether it has historical forms, shown beside the present ones.
    pub historical: bool,
}

/// One script of the family, with the languages it spread to.
#[derive(Debug, Serialize)]
pub struct ScriptFamily {
    pub maker_key: String,
    pub maker: String,
    /// Whether that is a people of another family.
    pub outside: bool,
    pub kind: &'static str,
    /// How many languages of the family, ancestors included, are written
    /// with it.
    pub users: usize,
    /// Its descent, in `forest`'s bracket notation, ready for LaTeX.
    pub forest: String,
}

#[derive(Debug, Serialize)]
pub struct ScriptsView {
    pub fonts: Vec<FontView>,
    /// How many attested languages are written.
    pub written: usize,
    /// How many scripts were made in the family.
    pub made: usize,
    /// Those with more than one user.
    pub families: Vec<ScriptFamily>,
    /// The users of those with one.
    pub alone: Vec<String>,
}

/// A language that is written, of the family or not.
#[derive(Clone)]
struct User<'a> {
    id: &'a str,
    name: String,
    outside: bool,
    writing: &'a Writing,
}

/// The end of the names of a language's font commands, which cannot hold
/// digits: its node id, or, for a people of another family, such as `x1`,
/// one with a letter instead. No node has an `x` in its id's first place.
#[must_use]
pub fn font_key(id: &str) -> String {
    let letter = |c: char| match c.to_digit(10) {
        Some(d) => char::from_u32(u32::from('a') + d).unwrap_or('a'),
        None => c,
    };
    id.chars().map(letter).collect()
}

/// The peoples of other families whose scripts the family has to do with,
/// each with its writing.
#[must_use]
pub fn neighbours(record: &FamilyRecord) -> Vec<(&OutsideLanguage, &Writing)> {
    let nodes = record.root.nodes();
    let written = nodes.iter().filter_map(|n| n.language.writing.as_ref());
    let makers: BTreeSet<&str> = written.map(|w| w.maker.as_str()).collect();
    let outside = record.outsiders.iter();
    outside
        .filter_map(|l| Some((l, l.writing.as_ref()?)))
        .filter(|(_, w)| makers.contains(w.maker.as_str()))
        .collect()
}

/// One script's descent among the languages that use it.
struct Descent<'a> {
    users: BTreeMap<&'a str, User<'a>>,
    /// The signs shown for each.
    samples: Vec<SignId>,
}

/// The signs most widely shared, and among those the most often redrawn.
fn samples(users: &BTreeMap<&str, User<'_>>) -> Vec<SignId> {
    let mut shapes: BTreeMap<SignId, (usize, BTreeSet<String>)> = BTreeMap::new();
    for user in users.values() {
        for s in &user.writing.script.signs {
            if matches!(s.role, Role::Letter { .. } | Role::Syllable { .. }) {
                let seen = shapes.entry(s.id).or_default();
                seen.0 += 1;
                seen.1.insert(Glyph::to_string(&s.glyph));
            }
        }
    }
    let mut ids: Vec<_> = shapes.into_iter().collect();
    ids.sort_by_key(|(id, (n, shapes))| (std::cmp::Reverse((*n, shapes.len())), *id));
    let mut ids: Vec<SignId> = ids.into_iter().map(|x| x.0).take(SAMPLES).collect();
    ids.sort_unstable();
    ids
}

impl<'a> Descent<'a> {
    /// The language of this script that `key` had it from.
    fn source(&self, key: &str) -> Option<&'a str> {
        let w = self.users.get(key)?.writing;
        let from = match &w.origin {
            ScriptOrigin::Invented { .. } => return None,
            ScriptOrigin::Inherited { from } | ScriptOrigin::Borrowed { from, .. } => from,
        };
        // A lender may have taken up another script since. Then the script
        // goes back to its maker, if that still uses it.
        let known = |k: &str| {
            let (k, _) = self.users.get_key_value(k)?;
            (*k != key).then_some(*k)
        };
        known(from).or_else(|| known(&w.maker))
    }

    fn write(&self, key: &'a str, seen: &mut BTreeSet<&'a str>, out: &mut String) {
        let Some(user) = self.users.get(key) else {
            return;
        };
        if !seen.insert(key) {
            return;
        }
        let w = user.writing;
        let signs: Vec<String> = self
            .samples
            .iter()
            .map(|id| {
                let sign = w.script.sign_by_id(*id);
                sign.map_or_else(|| "–".to_owned(), |s| s.char.to_string())
            })
            .collect();
        let name = tex::escape(&user.name);
        let (how, edge) = match &w.origin {
            ScriptOrigin::Invented { date_bp } => (format!(", {}", dates::year(*date_bp)), ""),
            ScriptOrigin::Inherited { .. } => (String::new(), ""),
            ScriptOrigin::Borrowed { date_bp, .. } => {
                (format!(", {}", dates::year(*date_bp)), ", edge=dashed")
            }
        };
        out.push_str(&format!(
            "[{{{name}{how}\\\\{{\\large\\native{} {}}}}}{edge}",
            font_key(key),
            signs.join(" ")
        ));
        for k in self.users.keys() {
            if self.source(k) == Some(key) {
                self.write(k, seen, out);
            }
        }
        out.push(']');
    }

    fn forest(&self) -> String {
        let mut seen = BTreeSet::new();
        let mut trees = Vec::new();
        let tops = self.users.keys().filter(|k| self.source(k).is_none());
        // Then any that were not reached from those.
        for k in tops.chain(self.users.keys()) {
            let mut tree = String::new();
            self.write(k, &mut seen, &mut tree);
            if !tree.is_empty() {
                trees.push(tree);
            }
        }
        match trees.as_slice() {
            [one] => one.clone(),
            _ => format!("[,phantom {}]", trees.join("")),
        }
    }
}

/// The scripts of the family. `nodes` are all its languages, in tree order.
#[must_use]
pub fn scripts(record: &FamilyRecord, nodes: &[&LanguageNode]) -> ScriptsView {
    let written: Vec<(&LanguageNode, &Writing)> = nodes
        .iter()
        .filter_map(|n| Some((*n, n.language.writing.as_ref()?)))
        .collect();
    let own = written.iter().map(|(n, w)| User {
        id: &n.id,
        name: display_name(n),
        outside: false,
        writing: w,
    });
    let others = neighbours(record);
    let others = others.into_iter().map(|(l, w)| User {
        id: &l.id,
        name: l.name.clone(),
        outside: true,
        writing: w,
    });
    let all: Vec<User<'_>> = own.chain(others).collect();
    let mut by_maker: Vec<(&str, Vec<User<'_>>)> = Vec::new();
    for user in &all {
        let maker = user.writing.maker.as_str();
        match by_maker.iter_mut().find(|(m, _)| *m == maker) {
            Some((_, users)) => users.push(user.clone()),
            None => by_maker.push((maker, vec![user.clone()])),
        }
    }
    let mut families = Vec::new();
    let mut alone = Vec::new();
    let made = by_maker.len();
    for (maker, users) in by_maker {
        if let [user] = users.as_slice() {
            alone.push(user.name.clone());
            continue;
        }
        let first = all.iter().find(|u| u.id == maker);
        let kind = first
            .or(users.first())
            .map_or("script", |u| kind_name(u.writing.script.kind));
        let users: BTreeMap<_, _> = users.into_iter().map(|u| (u.id, u)).collect();
        let descent = Descent {
            samples: samples(&users),
            users,
        };
        families.push(ScriptFamily {
            maker_key: font_key(maker),
            maker: first.map(|u| u.name.clone()).unwrap_or_default(),
            outside: first.is_some_and(|u| u.outside),
            kind,
            users: descent.users.values().filter(|u| !u.outside).count(),
            forest: descent.forest(),
        });
    }
    ScriptsView {
        fonts: all
            .iter()
            .map(|u| FontView {
                key: font_key(u.id),
                historical: u
                    .writing
                    .script
                    .signs
                    .iter()
                    .any(|s| s.first.is_some() && s.mark.is_none()),
            })
            .collect(),
        written: written
            .iter()
            .filter(|(n, _)| n.children.is_empty())
            .count(),
        made,
        families,
        alone,
    }
}
