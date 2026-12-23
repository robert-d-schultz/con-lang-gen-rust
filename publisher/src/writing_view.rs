//! The view of writing systems: the signs of a script in charts, how its
//! spelling fits the language now, what happened to it on the branch, and
//! the scripts of the family by descent.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::edit_distance;
use conlang_engine::lexicon::LexemeId;
use conlang_engine::phonology::segment::{Backness, Height, Manner, Place, Segment};
use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use conlang_engine::writing::{
    Change, Convention, Direction, Division, Feature, Glyph, HandChange, Naming, Nib, Placement,
    Role, Script, ScriptKind, ScriptOrigin, Sign, SignId, Writing,
};
use serde::Serialize;

use crate::shared::{display_name, glosses};
use crate::tex;

/// Signs in one row of a chart.
const COLUMNS: usize = 8;
/// How many old spellings are shown.
const OLD_SPELLINGS: usize = 8;
/// How many signs are shown as they were and as they are.
const REDRAWN: usize = 8;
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
}

/// A change of the hand: `rounded`, `straightened`, `slanted`, `upright`,
/// `round_pen`, `broad_pen`, `brush`, `headline` or `no_headline`.
#[derive(Debug, Serialize)]
pub struct HandView {
    pub date_bp: u32,
    pub how: &'static str,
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

/// The silent signs for the kind of a word's meaning.
#[derive(Debug, Serialize)]
pub struct Determinatives {
    /// Whether they stand before their word.
    pub before: bool,
    pub signs: Vec<WordSign>,
}

/// A change in how the script is used. `how` is a key for the template.
#[derive(Debug, Serialize)]
pub struct UsageChange {
    pub date_bp: u32,
    pub how: &'static str,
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
    pub sign_count: usize,
    pub nib: &'static str,
    pub headline: bool,
    pub right_to_left: bool,
    /// What stands between words: `none`, `sign` or `space`.
    pub division: &'static str,
    /// The divider, and the marks for the end of a sentence and of a text.
    pub divider: Option<String>,
    pub sentence_end: Option<String>,
    pub text_end: Option<String>,
    pub determinatives: Option<Determinatives>,
    pub usage_changes: Vec<UsageChange>,
    pub inherent: Option<String>,
    /// Whether vowels that begin a word are written on a carrier.
    pub carrier: bool,
    pub consonants: Vec<Vec<SignCell>>,
    pub vowels: Vec<Vec<SignCell>>,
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
    pub conventions: Vec<ConventionView>,
    pub follows_bp: u32,
    pub words: usize,
    /// How many words are spelled as they are no longer said.
    pub old: usize,
    pub old_spellings: Vec<OldSpelling>,
    pub homophones: Option<Homophones>,
    pub adaptations: Vec<Adaptation>,
    pub hand_changes: Vec<HandView>,
    pub redrawn_count: usize,
    pub redrawn: Vec<Redrawn>,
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
    let mut out: Vec<Vec<T>> = Vec::new();
    for cell in cells {
        match out.last_mut() {
            Some(row) if row.len() < COLUMNS => row.push(cell),
            _ => out.push(vec![cell]),
        }
    }
    out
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

struct Builder<'a> {
    record: &'a FamilyRecord,
    lang: &'a Language,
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
        let order = self.script().abecedary.as_ref()?;
        let mut out_of_step = None;
        let mut alive = 0;
        let cells: Vec<NameCell> = order
            .letters
            .iter()
            .filter_map(|l| {
                let sign = self.script().signs.iter().find(|s| s.id == l.sign)?;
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
                    && !v.sounds.contains(first)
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
        let char_of = |id| script.signs.iter().find(|s| s.id == id).map(|s| s.char);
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
            let named = |name: &str| SignCell {
                text: String::new(),
                name: name.to_owned(),
                sounds: Vec::new(),
                silent: false,
            };
            let cell = match &s.role {
                Role::VowelMark { vowel } => self.cell(s, *vowel, String::new()),
                Role::Mute => named("no vowel"),
                Role::FeatureMark { feature } => named(feature_name(*feature)),
                Role::ToneMark { tone } => named(&format!("{} tone", tone.label())),
                _ => named(&s.transliteration),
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

    /// The words whose spelling is furthest from how they are said.
    fn old_spellings(&self) -> Vec<OldSpelling> {
        let mut found = Vec::new();
        for (id, written) in &self.w.words {
            let (Some(once), Some(l)) = (&written.once, self.lang.lexicon.get(LexemeId(*id)))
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
                _ => {}
            }
        }
        out
    }

    fn hand_changes(&self) -> Vec<HandView> {
        let changes = self.w.changes.iter().filter_map(|c| {
            let Change::Hand { how, .. } = &c.change else {
                return None;
            };
            Some(HandView {
                date_bp: c.date_bp,
                how: match how {
                    HandChange::Rounded => "rounded",
                    HandChange::Straightened => "straightened",
                    HandChange::Slant { to: 0 } => "upright",
                    HandChange::Slant { .. } => "slanted",
                    HandChange::Pen { nib, .. } => match nib {
                        Nib::Round => "round_pen",
                        Nib::Broad => "broad_pen",
                        Nib::Brush => "brush",
                    },
                    HandChange::Headline { on: true } => "headline",
                    HandChange::Headline { on: false } => "no_headline",
                },
            })
        });
        changes.collect()
    }

    fn usage_changes(&self) -> Vec<UsageChange> {
        let changes = self.w.changes.iter().filter_map(|c| {
            let how = match &c.change {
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
                _ => return None,
            };
            let date_bp = c.date_bp;
            Some(UsageChange { date_bp, how })
        });
        changes.collect()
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
            let is_letter = matches!(
                s.role,
                Role::Letter { .. } | Role::Syllable { .. } | Role::Carrier
            );
            if !is_letter {
                continue;
            }
            let theirs = inherited.and_then(|(font, w)| {
                let sign = w.script.signs.iter().find(|x| x.id == s.id)?;
                Some((font, sign))
            });
            let (old, font, char, historical) = match (&s.first, theirs) {
                (Some(first), _) => (first, id, s.char, true),
                (None, Some((font, sign))) => (&sign.glyph, font, sign.char, false),
                (None, None) => continue,
            };
            let far = old.raster().distance(&s.glyph.raster());
            if far == 0 {
                continue;
            }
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
        record,
        lang: &node.language,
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
    let char_of = |role: Role| script.sign(&role).map(|s| s.char.to_string());
    let is_word = |s: &&Sign| matches!(s.role, Role::Word { .. });
    Some(WritingView {
        key: node.id.clone(),
        kind: kind_name(script.kind),
        logograms: script.logograms,
        origin,
        from,
        since_bp,
        maker: (w.maker != node.id).then(|| name_of(&w.maker)),
        sign_count: script.signs.len(),
        nib: match script.hand.nib {
            Nib::Round => "round",
            Nib::Broad => "broad",
            Nib::Brush => "brush",
        },
        headline: script.hand.headline,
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
        usage_changes: b.usage_changes(),
        inherent: script.inherent.map(|v| v.to_string()),
        carrier: script.sign(&Role::Carrier).is_some(),
        consonants: b.letters(false),
        vowels: b.letters(true),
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
        old: w.words.values().filter(|x| x.once.is_some()).count(),
        old_spellings: b.old_spellings(),
        homophones: b.homophones(),
        adaptations: b.adaptations(),
        hand_changes: b.hand_changes(),
        redrawn_count,
        redrawn,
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
    pub kind: &'static str,
    /// How many languages, ancestors included, are written with it.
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

/// One script's descent among the languages that use it.
struct Descent<'a> {
    users: BTreeMap<&'a str, (&'a LanguageNode, &'a Writing)>,
    /// The signs shown for each.
    samples: Vec<SignId>,
}

/// The signs most widely shared, and among those the most often redrawn.
fn samples(users: &BTreeMap<&str, (&LanguageNode, &Writing)>) -> Vec<SignId> {
    let mut shapes: BTreeMap<SignId, (usize, BTreeSet<String>)> = BTreeMap::new();
    for (_, w) in users.values() {
        for s in &w.script.signs {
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
        let (_, w) = self.users.get(key)?;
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
        let Some((node, w)) = self.users.get(key) else {
            return;
        };
        if !seen.insert(key) {
            return;
        }
        let signs: Vec<String> = self
            .samples
            .iter()
            .map(|id| {
                let sign = w.script.signs.iter().find(|s| s.id == *id);
                sign.map_or_else(|| "–".to_owned(), |s| s.char.to_string())
            })
            .collect();
        let name = tex::escape(&display_name(node));
        let (how, edge) = match &w.origin {
            ScriptOrigin::Invented { date_bp } => (format!(", {date_bp} BP"), ""),
            ScriptOrigin::Inherited { .. } => (String::new(), ""),
            ScriptOrigin::Borrowed { date_bp, .. } => (format!(", {date_bp} BP"), ", edge=dashed"),
        };
        out.push_str(&format!(
            "[{{{name}{how}\\\\{{\\large\\native{key} {}}}}}{edge}",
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
pub fn scripts(nodes: &[&LanguageNode]) -> ScriptsView {
    let written: Vec<(&LanguageNode, &Writing)> = nodes
        .iter()
        .filter_map(|n| Some((*n, n.language.writing.as_ref()?)))
        .collect();
    let mut by_maker: Vec<(&str, Vec<(&LanguageNode, &Writing)>)> = Vec::new();
    for &(n, w) in &written {
        match by_maker.iter_mut().find(|(m, _)| *m == w.maker) {
            Some((_, users)) => users.push((n, w)),
            None => by_maker.push((&w.maker, vec![(n, w)])),
        }
    }
    let name = |id: &str| {
        let node = nodes.iter().find(|n| n.id == id);
        node.map(|n| display_name(n)).unwrap_or_default()
    };
    let mut families = Vec::new();
    let mut alone = Vec::new();
    let made = by_maker.len();
    for (maker, users) in by_maker {
        if let [(n, _)] = users.as_slice() {
            alone.push(display_name(n));
            continue;
        }
        let kind = users
            .iter()
            .find(|(n, _)| n.id == maker)
            .or(users.first())
            .map_or("script", |(_, w)| kind_name(w.script.kind));
        let users: BTreeMap<_, _> = users.into_iter().map(|u| (u.0.id.as_str(), u)).collect();
        let descent = Descent {
            samples: samples(&users),
            users,
        };
        families.push(ScriptFamily {
            maker_key: maker.to_owned(),
            maker: name(maker),
            kind,
            users: descent.users.len(),
            forest: descent.forest(),
        });
    }
    ScriptsView {
        fonts: written
            .iter()
            .map(|(n, w)| FontView {
                key: n.id.clone(),
                historical: w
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
