//! Writing systems (docs/parts/writing.md).
//!
//! Scripts are added once the whole family exists, on random streams of
//! their own, so they change nothing else. Languages come to be written at
//! some date on their branch, with a script they make or borrow, and hand
//! it down to their daughters. All branches are run together in order of
//! date, so that a script is borrowed as it was at the time.
//!
//! A word is spelled as it was said when its language was first written, or
//! when its spelling was last reformed. The letters of a spelling are thus
//! the sounds of an older form, and what they stand for now follows from
//! the sound laws since.

pub mod catalogue;
pub mod change;
pub mod component;
mod compound;
pub mod hand;
pub mod ink;
pub mod inscription;
pub mod joining;
pub mod likeness;
mod making;
pub mod names;
pub mod numbers;
pub mod script;
pub mod shape;
pub mod steps;
pub mod stroke;
mod usage;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use change::{Change, HandChange, Redrawing, ScriptChange};
pub use inscription::{InscribedSign, InscribedWord, Inscription};
use joining::Links;
use likeness::Look;
pub use script::{Abecedary, NamedLetter, Naming};
pub use script::{
    Convention, Direction, Division, Feature, Hand, Ligature, MarkPlace, Nib, Placement, Role,
    Script, ScriptKind, Sign, SignId,
};
pub use script::{NumberSigns, NumberSystem};
pub use stroke::Glyph;

use crate::data::Catalogue;
use crate::family::{Each, Family, Node};
use crate::history::events::Successor;
use crate::history::{History, Stage, StageUnit, stage_units};
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::ConceptId;
use crate::phonology::orthography::{Orthography, Romanization};
use crate::phonology::segment::{Segment, distance};
use crate::phonology::word::Morph;
use crate::rng::{Probability, Seed, Stream};
use crate::sentence::{GlossedMorph, Sentence, Sentences, Token};
use crate::world::World;
use catalogue::Literacy;
use making::{Maker, Speech};
use script::{Cluster, Letter};

/// The first code point of the first script: the start of the private-use
/// area.
const FIRST_CHAR: u32 = 0xE000;
/// The private-use area ends here; scripts that do not fit go on in the
/// private-use plane.
const LAST_CHAR: u32 = 0xF8FF;
const NEXT_PLANE: u32 = 0xF_0000;

/// Where a script of `n` signs starts, if `next` is the first code point
/// that no other script took.
const fn first_char(next: u32, n: u32) -> u32 {
    if next < NEXT_PLANE && next + n > LAST_CHAR + 1 {
        NEXT_PLANE
    } else {
        next
    }
}

/// How a language came by its script.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScriptOrigin {
    /// Its speakers made it.
    Invented { date_bp: u32 },
    /// It is the parent's.
    Inherited { from: String },
    /// It was taken from another language, of the family or not.
    Borrowed { from: String, date_bp: u32 },
}

/// What a letter stands for today, going by the words it is written in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LetterValue {
    /// The phonemes it writes, commonest first. Those that make up less than
    /// a tenth of its uses are left out. Where it bears a mark or is written
    /// twice, that is the sound without what this adds, if the language has
    /// such a phoneme.
    pub sounds: Vec<Segment>,
    /// Whether it is silent in at least a tenth of its uses.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
}

/// How a language is spelled.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Spelling {
    /// The date whose pronunciation the spelling of its older words follows.
    pub follows_bp: u32,
    /// By the sound each letter was made for or given to.
    pub values: BTreeMap<Segment, LetterValue>,
    /// How each phoneme is spelled where no older form decides: in endings,
    /// and in words that entered later.
    pub phonemes: BTreeMap<Segment, Segment>,
}

/// The written form of a word.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Written {
    /// In the script's own characters.
    pub text: String,
    /// The same with a mark for each short vowel, in an abjad: how the word
    /// is written where nobody should have to guess at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointed: Option<String>,
    /// What the signs show of its sounds, romanized.
    pub transliteration: String,
    /// The pronunciation the spelling follows, where the word is no longer
    /// said that way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub once: Option<Morph>,
    /// When the word was first spelled, if it came into the language after
    /// the date that the spelling follows. Its letters are those nearest to
    /// how it sounded then, and `once` is no pronunciation of the earlier
    /// date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_bp: Option<u32>,
    /// The spelling the word was borrowed with, if it keeps that. Then its
    /// letters are no older pronunciation of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreign: Option<ForeignSpelling>,
}

impl Written {
    /// How the word was said at the date that the spelling follows, where it
    /// was in the language then and is said otherwise now.
    #[must_use]
    pub fn once_as_said(&self) -> Option<&Morph> {
        self.once.as_ref().filter(|_| self.since_bp.is_none())
    }
}

/// The spelling of a word in the language it was borrowed from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ForeignSpelling {
    /// The lender, by node id.
    pub from: String,
    /// The sounds the letters stand for by themselves.
    pub letters: Morph,
}

/// A language's writing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Writing {
    pub origin: ScriptOrigin,
    /// The language whose speakers first made the script, by node id.
    pub maker: String,
    pub script: Script,
    pub spelling: Spelling,
    /// The written citation form of each lexeme, by id.
    pub words: BTreeMap<u32, Written>,
    /// What happened to the script on this branch, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<ScriptChange>,
    /// A damaged inscription in an extinct language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inscription: Option<Inscription>,
}

/// A word's spelling, and which of its letters each segment of the present
/// form is spelled by.
#[derive(Clone, Debug)]
struct Spelt {
    letters: Vec<Letter>,
    places: Vec<Option<u16>>,
    /// The language, as a branch, that the spelling was borrowed from with
    /// the word.
    foreign: Option<usize>,
    /// When the word was first spelled, if it was not there yet at the date
    /// that the spelling of the others follows.
    since_bp: Option<u32>,
}

/// The writing of one language as it stands at some moment.
#[derive(Clone)]
struct Practice {
    script: Script,
    origin: ScriptOrigin,
    maker: usize,
    /// The index into the branch's stages whose forms the words follow, if
    /// that is a stage of this branch.
    stage: Option<usize>,
    follows_bp: u32,
    /// The words' letters, by lexeme. Their places are those of the forms at
    /// the start of the branch, or, once `stage` is set, still to be found.
    words: BTreeMap<LexemeId, Spelt>,
    spelling: Option<Spelling>,
    changes: Vec<ScriptChange>,
}

/// One branch of the tree, or the root.
struct Branch<'a> {
    id: String,
    parent: Option<usize>,
    language: &'a Language,
    /// What there is to write in it.
    sentences: Option<&'a Sentences>,
    /// The date of the language itself.
    end_bp: u32,
    /// The start of each epoch, then the end of the last one.
    dates: Vec<u32>,
    leaf: bool,
    stages: &'a [Stage],
    /// The lender of each word borrowed on the branch, and its word there.
    loans: BTreeMap<LexemeId, (&'a str, LexemeId)>,
}

/// The words borrowed on a branch.
fn borrowed(history: Option<&History>) -> BTreeMap<LexemeId, (&str, LexemeId)> {
    let changes = history.into_iter().flat_map(|h| &h.lexical_changes);
    changes
        .filter_map(|c| match &c.successor {
            Successor::Loan { from, word, .. } => Some((c.new, (from.as_str(), *word))),
            _ => None,
        })
        .collect()
}

/// What a language's branch means to do about writing, and when: an index
/// into its dates.
#[derive(Clone, Copy, Default)]
struct Plan {
    /// Comes to be written.
    adopts: Option<usize>,
    /// Gives up its inherited script, if there is another to take.
    replaces: Option<usize>,
    reforms: Option<usize>,
}

/// A chance per 500 years, over `years`.
fn over(p: Probability, years: u32) -> Probability {
    p.scaled(u64::from(years), 500)
}

fn flatten<'a>(
    node: &'a Node,
    parent: Option<usize>,
    (stages, texts): (&'a Each<Vec<Stage>>, &'a Each<Sentences>),
    out: &mut Vec<Branch<'a>>,
) {
    let mut dates = Vec::new();
    if let Some(h) = &node.history {
        let mut at = h.start_bp;
        while at > h.end_bp {
            dates.push(at);
            at = at.saturating_sub(h.epoch_years.max(1));
        }
    }
    dates.push(node.date_bp);
    let at = out.len();
    out.push(Branch {
        id: node.id.clone(),
        parent,
        language: &node.language,
        sentences: texts.get(&node.id),
        end_bp: node.date_bp,
        dates,
        leaf: node.children.is_empty(),
        stages: stages.get(&node.id).map_or(&[], Vec::as_slice),
        loans: borrowed(node.history.as_ref()),
    });
    for c in &node.children {
        flatten(c, Some(at), (stages, texts), out);
    }
}

/// When a language comes to be written because its speakers rule others or
/// are ruled, if it does: at the first of its dates in that time.
fn ruled_to_write(
    seed: Seed,
    d: &Literacy,
    world: &World,
    b: &Branch<'_>,
    moments: usize,
) -> Option<usize> {
    let start = *b.dates.first()?;
    let own = world.realm_of(&b.id);
    let own = own.map(|r| (r.from_bp, r.to_bp, false, d.rulers));
    let state = world.state_of(&b.id).filter(|s| s.realm.is_none());
    let state = state.map(|s| (s.from_bp, 0, true, d.rulers));
    let others = world.rules_over(&b.id, (start, b.end_bp));
    let others = others
        .into_iter()
        .map(|r| (r.from_bp, r.to_bp, r.modern, d.subjects));
    let mut rng = Stream::new(seed, &format!("{}/writing/rule", b.id));
    let times = own
        .into_iter()
        .chain(state)
        .chain(others)
        .filter(|(.., p)| rng.chance(*p));
    let first = times.filter_map(|(from, to, modern, _)| {
        let from = from.min(d.earliest_bp);
        let then = (0..moments).find(|&e| b.dates[e] <= from && b.dates[e] >= to);
        // The states of today are younger than the last of the dates.
        then.or_else(|| moments.checked_sub(1).filter(|_| modern))
    });
    first.min()
}

/// Decides which languages come to be written on their own branch, and
/// when, parents first.
fn plan(seed: Seed, cat: &Catalogue, world: &World, branches: &[Branch<'_>]) -> Vec<Plan> {
    let d = &cat.writing.literacy;
    let mut plans: Vec<Plan> = vec![Plan::default(); branches.len()];
    let mut literate = vec![false; branches.len()];
    for (k, b) in branches.iter().enumerate() {
        let Some(parent) = b.parent else {
            // The proto-language is known from no writing.
            continue;
        };
        let mut rng = Stream::new(seed, &format!("{}/writing/literacy", b.id));
        // A living language's last date is the present; nobody waited for
        // the linguist to write.
        let living = b.leaf && b.end_bp == 0;
        let moments = b.dates.len() - usize::from(living);
        if literate[parent] {
            literate[k] = true;
            if rng.chance(d.replacement) {
                plans[k].replaces = Some(rng.index(moments));
            }
            plans[k].reforms =
                (1..moments).find(|&e| rng.chance(over(d.reform, b.dates[e - 1] - b.dates[e])));
            continue;
        }
        let mut adopts = (0..moments).find(|&e| {
            let years = b.dates.get(e + 1).map_or(0, |next| b.dates[e] - next);
            b.dates[e] <= d.earliest_bp && rng.chance(over(d.adoption, years))
        });
        // A state needs writing, and may bring it to its subjects.
        let by_rule = ruled_to_write(seed, d, world, b, moments);
        adopts = adopts.into_iter().chain(by_rule).min();
        // Those that must be written, and have not come to it.
        if adopts.is_none() && b.leaf && (!living || rng.chance(d.living)) {
            let late: Vec<usize> = (0..moments)
                .filter(|&e| b.dates[e] <= d.earliest_bp)
                .collect();
            adopts = rng.choose(&late).copied().or(Some(moments - 1));
        }
        plans[k].adopts = adopts;
        literate[k] = adopts.is_some();
    }
    // A family has at least one script.
    if !literate.contains(&true)
        && let Some(k) = branches.iter().position(|b| b.leaf && b.parent.is_some())
    {
        plans[k].adopts = Some(0);
    }
    plans
}

/// The letters of every word as said at a stage.
fn said_at(stage: &Stage) -> BTreeMap<LexemeId, Vec<Letter>> {
    let words = stage.iter();
    words
        .map(|(id, units)| {
            let letters = units.iter().map(|u| Letter {
                seg: u.seg,
                tone: u.tone,
            });
            (*id, letters.collect())
        })
        .collect()
}

struct Scribe<'a> {
    seed: Seed,
    cat: &'a Catalogue,
    world: &'a World,
    branches: Vec<Branch<'a>>,
    practices: Vec<Option<Practice>>,
    next_id: u32,
}

impl Scribe<'_> {
    /// What a language sounds like at a stage of its branch, for making or
    /// fitting a script.
    fn speech(&self, k: usize, stage: usize) -> Speech {
        let b = &self.branches[k];
        let said = b.stages.get(stage).map(said_at).unwrap_or_default();
        let mut phonemes: BTreeSet<Segment> = said.values().flatten().map(|l| l.seg).collect();
        // The endings are known only as they are at the end.
        if stage + 1 == b.dates.len() {
            phonemes.extend(b.language.phonology.inventory.all());
        }
        Speech {
            words: said,
            phonemes,
        }
    }

    /// The writing of the languages spoken now that a language could borrow
    /// from. `other_than` leaves out the scripts of one maker.
    fn lenders(&self, k: usize, date_bp: u32, other_than: Option<usize>) -> Vec<usize> {
        (0..self.branches.len())
            .filter(|&j| j != k && self.branches[j].end_bp <= date_bp)
            .filter(|&j| {
                let p = self.practices[j].as_ref();
                p.is_some_and(|p| Some(p.maker) != other_than)
            })
            .collect()
    }

    /// Gives a language a script: a lender's, fitted to its sounds, or, if
    /// `may_invent`, one of its own. Says whether it did.
    fn adopt(&mut self, k: usize, e: usize, may_invent: bool, rng: &mut Stream) -> bool {
        let date_bp = self.branches[k].dates[e];
        let speech = self.speech(k, e);
        let current = self.practices[k].as_ref().map(|p| p.maker);
        let lenders = self.lenders(k, date_bp, current);
        let borrows = !may_invent || rng.chance(self.cat.writing.literacy.borrowing);
        let mut maker = Maker {
            data: &self.cat.writing,
            lexicon: &self.cat.lexicon,
            next_id: self.next_id,
        };
        let mut taken = None;
        let mut pairs = self.stream(k, e, "digraphs");
        let near = |&j: &usize| {
            let (a, b) = (&self.branches[k].id, &self.branches[j].id);
            let start = self.branches[k].dates.first().copied().unwrap_or(date_bp);
            let rules = self.world.rules_over(a, (start, date_bp));
            if rules.iter().any(|r| r.ruler == *b) {
                self.cat.writing.literacy.ruling_script
            } else if self.world.in_reach(&self.cat.world, a, b) {
                self.cat.writing.literacy.near
            } else {
                1
            }
        };
        if borrows && let Some(&j) = rng.choose_weighted(&lenders, near) {
            let lender = self.practices[j].as_ref();
            taken = lender.and_then(|p| {
                let (script, changes) = maker.borrow(&p.script, &speech, rng, &mut pairs)?;
                let origin = ScriptOrigin::Borrowed {
                    from: self.branches[j].id.clone(),
                    date_bp,
                };
                Some((
                    script,
                    changes,
                    origin,
                    p.maker,
                    Some(p.script.signs.clone()),
                ))
            });
        }
        if taken.is_none() && may_invent {
            let rates = &self.cat.writing.change;
            let inked = rates.ink_since_bp.checked_sub(date_bp);
            let inked = inked.is_some_and(|years| rng.chance(over(rates.ink, years)));
            let script = maker.invent(&speech, self.branches[k].language, inked, rng);
            taken = Some((
                script,
                Vec::new(),
                ScriptOrigin::Invented { date_bp },
                k,
                None,
            ));
        }
        self.next_id = maker.next_id;
        let Some((mut script, changes, origin, maker, lent)) = taken else {
            return false;
        };
        // Letters that write numbers outlive the sounds they were for.
        let kept = lent.is_none_or(|old| script.keep_number_signs(&old));
        for s in &mut script.signs {
            s.first = Some(s.glyph.clone());
        }
        let changes = changes.into_iter().chain((!kept).then(Change::no_numbers));
        self.practices[k] = Some(Practice {
            script,
            origin,
            maker,
            stage: Some(e),
            follows_bp: date_bp,
            words: spelt(speech.words),
            spelling: None,
            changes: dated(date_bp, changes.collect()),
        });
        true
    }

    /// Hands a parent's writing down to a daughter. New words of the branch
    /// are spelled by the values the letters have.
    fn inherit(&self, k: usize) -> Option<Practice> {
        let b = &self.branches[k];
        let parent = b.parent?;
        let mut p = self.practices[parent].clone()?;
        let spelling = p.spelling.take();
        for s in &mut p.script.signs {
            s.first = None;
        }
        let known = |id| self.branches[parent].language.lexicon.get(id).is_some();
        for (id, letters) in b.stages.first().map(said_at).unwrap_or_default() {
            if !known(id) {
                let usual = spelling.as_ref().map(|s| &s.phonemes);
                let as_lent = self.as_lent(k, &p.script, id, &letters);
                let word = as_lent.unwrap_or_else(|| by_sound(&p.script, usual, letters));
                let since_bp = b.dates.first().copied().filter(|&d| d < p.follows_bp);
                p.words.insert(id, Spelt { since_bp, ..word });
            }
        }
        Some(Practice {
            origin: ScriptOrigin::Inherited {
                from: self.branches[parent].id.clone(),
            },
            stage: None,
            changes: Vec::new(),
            ..p
        })
    }

    /// Spells the words that have come into the language since its spelling
    /// was last looked at, as they sound then.
    fn take_in(&mut self, k: usize, e: usize) {
        let Some(p) = &self.practices[k] else {
            return;
        };
        let stage = self.branches[k].stages.get(e);
        let mut new = BTreeMap::new();
        for (id, letters) in stage.map(said_at).unwrap_or_default() {
            if !p.words.contains_key(&id) {
                let as_lent = self.as_lent(k, &p.script, id, &letters);
                let word = as_lent.unwrap_or_else(|| by_sound(&p.script, None, letters));
                let date_bp = self.branches[k].dates.get(e).copied();
                let since_bp = date_bp.filter(|&d| d < p.follows_bp);
                new.insert(id, Spelt { since_bp, ..word });
            }
        }
        if let Some(p) = &mut self.practices[k] {
            p.words.extend(new);
        }
    }

    /// A word just borrowed, `said`, in the lender's spelling, if both write
    /// with letters of one descent and the borrowers care to keep it.
    fn as_lent(&self, k: usize, script: &Script, id: LexemeId, said: &[Letter]) -> Option<Spelt> {
        let b = &self.branches[k];
        let (lender, word) = b.loans.get(&id)?;
        let j = self.branches.iter().position(|b| b.id == *lender)?;
        let theirs = self.practices[j].as_ref()?;
        let spelled = &theirs.words.get(word)?.letters;
        let same_way = script.kind == theirs.script.kind
            && matches!(script.kind, ScriptKind::Alphabet | ScriptKind::Abjad);
        let mut rng = Stream::new(self.seed, &format!("{}/writing/loans/{}", b.id, id.0));
        if !same_way || !rng.chance(self.cat.writing.literacy.foreign_spelling) {
            return None;
        }
        // Each letter by the one that comes of the same sign here.
        let mut shared = 0;
        let letters: Vec<Letter> = spelled
            .iter()
            .map(|l| {
                let sound = theirs.script.key(l.seg);
                let sign = theirs.script.sign(&Role::Letter { sound });
                let here = sign.and_then(|s| script.sign_by_id(s.id));
                let seg = match here.map(|s| &s.role) {
                    Some(Role::Letter { sound: s }) => {
                        shared += 1;
                        if *s == sound { l.seg } else { *s }
                    }
                    _ => l.seg,
                };
                Letter {
                    seg: nearest(script, seg),
                    tone: None,
                }
            })
            .collect();
        let sounds = |l: &[Letter]| -> Vec<Segment> { l.iter().map(|x| x.seg).collect() };
        let plain = by_sound(script, None, said.to_vec());
        // Where nothing would tell the spelling from the usual one, it is
        // the usual one.
        let differs = sounds(&plain.letters) != sounds(&letters);
        (shared > 0 && differs).then(|| Spelt {
            places: aligned(&sounds(said), &sounds(&letters)),
            letters,
            foreign: Some(j),
            since_bp: None,
        })
    }

    fn reform(&mut self, k: usize, e: usize, rng: &mut Stream) {
        let date_bp = self.branches[k].dates[e];
        let speech = self.speech(k, e);
        let mut pairs = self.stream(k, e, "digraphs");
        let Some(p) = &mut self.practices[k] else {
            return;
        };
        let mut maker = Maker {
            data: &self.cat.writing,
            lexicon: &self.cat.lexicon,
            next_id: self.next_id,
        };
        let known: BTreeSet<SignId> = p.script.signs.iter().map(|s| s.id).collect();
        // A syllabary may be too small for how the language sounds now.
        let Some((mut script, mut changes)) = maker.refit(&p.script, &speech, rng, &mut pairs)
        else {
            return;
        };
        if !script.keep_number_signs(&p.script.signs) {
            changes.push(Change::no_numbers());
        }
        refresh(&mut script);
        self.next_id = maker.next_id;
        for s in &mut script.signs {
            if !known.contains(&s.id) {
                s.first = Some(s.glyph.clone());
            }
        }
        p.script = script;
        p.words = spelt(speech.words);
        p.stage = Some(e);
        p.follows_bp = date_bp;
        changes.insert(0, Change::Reform);
        p.changes.extend(dated(date_bp, changes));
    }

    /// The changes that creep into a script over an epoch.
    fn drift(&mut self, k: usize, e: usize, rng: &mut Stream) {
        let b = &self.branches[k];
        let date_bp = b.dates[e];
        let years = date_bp - b.dates[e + 1];
        let d = &self.cat.writing;
        let legible = &d.shapes.legible;
        let Some(p) = &mut self.practices[k] else {
            return;
        };
        let mut changes = Vec::new();
        let script = &mut p.script;
        let inked = date_bp <= d.change.ink_since_bp;
        let cut = script.hand.nib.is_straight();
        let how = if inked && cut && rng.chance(over(d.change.ink, years)) {
            change::taken_to_ink(&d.hands, script, rng)
        } else if rng.chance(over(d.change.hand, years)) {
            change::hand_change(&d.change, &d.hands, script, inked, rng)
        } else {
            None
        };
        if let Some(how) = how
            && let Some(how) = change::fitting(how, &script.hand, &script.signs, legible)
        {
            let spared = change::change_hand(&mut script.hand, &mut script.signs, how, legible);
            changes.push(Change::Hand { how, spared });
        }
        let mut looks: Vec<Look> = script.signs.iter().map(|s| Look::of(&s.glyph)).collect();
        for i in 0..script.signs.len() {
            let sign = &script.signs[i];
            // Marks are too small to change, and there are many signs for
            // words, each of them rarer.
            let rate = match sign.role {
                Role::Word { .. } => over(d.change.sign, years / 2),
                _ if sign.mark.is_some() || sign.role.is_punctuation() => continue,
                Role::Determinative { .. } => continue,
                _ => over(d.change.sign, years),
            };
            if !rng.chance(rate) {
                continue;
            }
            let others: Vec<&Look> = (0..script.signs.len())
                .filter(|&j| j != i && script.signs[j].mark.is_none())
                .map(|j| &looks[j])
                .collect();
            let least = d.shapes.min_distance / 2;
            let hand = &script.hand;
            let keeps = |after: &Glyph| hand.keeps(legible, sign, after);
            if let Some((how, after)) =
                change::redrawn(&d.change, &sign.glyph, &others, least, hand, rng)
                    .filter(|(_, after)| keeps(after))
            {
                looks[i] = Look::of(&after);
                let sign = &mut script.signs[i];
                changes.push(Change::Redrawn {
                    sign: sign.id,
                    how,
                    before: std::mem::replace(&mut sign.glyph, after.clone()),
                    after,
                });
            }
        }
        refresh(script);
        p.changes.extend(dated(date_bp, changes));
    }

    /// Settles a language's spelling at the end of its branch: which letter
    /// each segment of its words is spelled by, what the letters stand for
    /// by now, and which have gone out of use.
    fn settle(&mut self, k: usize) {
        let b = &self.branches[k];
        let Some(mut p) = self.practices[k].take() else {
            return;
        };
        let last = b.stages.last();
        let mut words = BTreeMap::new();
        for l in &b.language.lexicon.lexemes {
            let Some(spelt) = p.words.remove(&l.id) else {
                continue;
            };
            let form = l.form.segments();
            let sources = last.and_then(|s| s.get(&l.id));
            let there = |s: &usize| b.stages.get(*s).is_some_and(|s| s.contains_key(&l.id));
            let places = match (sources, p.stage.filter(there)) {
                // Aligned through the source both forms have at the start
                // of the branch.
                (Some(now), Some(stage)) => {
                    let then = b.stages.get(stage).and_then(|s| s.get(&l.id));
                    now.iter()
                        .map(|u| {
                            let at = then?
                                .iter()
                                .position(|t| u.source.is_some() && t.source == u.source)?;
                            u16::try_from(at).ok()
                        })
                        .collect()
                }
                (Some(now), None) => now
                    .iter()
                    .map(|u| *spelt.places.get(usize::from(u.source?))?)
                    .collect(),
                (None, _) => Vec::new(),
            };
            let places: Vec<Option<u16>> = if places.len() == form.len() {
                places
            } else {
                vec![None; form.len()]
            };
            words.insert(l.id, Spelt { places, ..spelt });
        }
        p.words = words;
        making::forget_marks(&mut p.script);
        let spelling = self.spelling(k, &p);
        // Letters no word needs any more are forgotten. A syllabary is
        // learned as a whole.
        if p.script.kind != ScriptKind::Syllabary {
            let mut used: BTreeSet<Segment> = p
                .words
                .values()
                .flat_map(|w| &w.letters)
                .map(|l| l.seg)
                .chain(spelling.phonemes.values().copied())
                .filter(|&s| p.script.needs_letter(s))
                .map(|s| p.script.key(s))
                .collect();
            let pairs = p.script.digraphs.iter();
            let parts: Vec<Segment> = pairs
                .filter(|(s, _)| used.contains(s))
                .flat_map(|(_, parts)| *parts)
                .collect();
            used.extend(parts);
            let old = p.script.signs.clone();
            let mut dropped = making::drop_unused(&mut p.script, &used);
            if !p.script.keep_number_signs(&old) {
                dropped.push(Change::no_numbers());
            }
            let date_bp = b.end_bp;
            p.changes.extend(dated(date_bp, dropped));
        }
        let written = self.written(k, &p, &spelling);
        let dropped = making::drop_marks(&mut p.script, &written);
        p.changes.extend(dated(b.end_bp, dropped));
        refresh(&mut p.script);
        // What was done to signs since lost is of no more interest.
        let kept: BTreeSet<SignId> = p.script.signs.iter().map(|s| s.id).collect();
        for c in &mut p.changes {
            if let Change::Hand { spared, .. } | Change::Turned { spared, .. } = &mut c.change {
                spared.retain(|s| kept.contains(s));
            }
        }
        p.changes.retain(|c| match &c.change {
            Change::Redrawn { sign, .. } => kept.contains(sign),
            _ => true,
        });
        for s in &mut p.script.signs {
            if s.first.as_ref() == Some(&s.glyph) {
                s.first = None;
            }
        }
        p.spelling = Some(spelling);
        self.settle_names(&mut p, k);
        self.practices[k] = Some(p);
    }

    /// The letters of everything that is written in a language: its words, but
    /// for those with a sign of their own, each of its phonemes, and the words made on the spot in its sentences.
    fn written(&self, k: usize, p: &Practice, spelling: &Spelling) -> Vec<Letter> {
        let b = &self.branches[k];
        let plain = |seg: Segment| Letter { seg, tone: None };
        let usual = |l: Letter| Letter {
            seg: spelling.phonemes.get(&l.seg).copied().unwrap_or(l.seg),
            ..l
        };
        let sentences = b.sentences.into_iter().flat_map(Sentences::all);
        let tokens = sentences.flat_map(|s| &s.words);
        let loose = tokens.filter(|t| t.lexeme.is_none_or(|id| !p.words.contains_key(&id)));
        let loose = loose.flat_map(|t| Letter::of_word(&t.word)).map(usual);
        let lexemes = b.language.lexicon.lexemes.iter();
        let spelt = lexemes.filter(|l| p.script.word_sign(&l.concepts).is_none());
        let words = spelt.filter_map(|l| p.words.get(&l.id));
        let words = words.flat_map(|w| &w.letters).copied();
        words
            .chain(loose)
            .chain(spelling.phonemes.values().copied().map(plain))
            .collect()
    }

    fn spelling(&self, k: usize, p: &Practice) -> Spelling {
        let b = &self.branches[k];
        // How often each letter writes each sound, or none.
        let mut uses: BTreeMap<Segment, BTreeMap<Option<Segment>, u32>> = BTreeMap::new();
        let mut spells: BTreeMap<Segment, BTreeMap<Segment, u32>> = BTreeMap::new();
        let inventory = &b.language.phonology.inventory;
        let alone = |letter: Segment, sound: Segment| {
            let bare = p.script.unmarked(letter, sound);
            if inventory.contains(bare) {
                bare
            } else {
                sound
            }
        };
        for l in &b.language.lexicon.lexemes {
            let Some(w) = p.words.get(&l.id) else {
                continue;
            };
            let form = l.form.segments();
            for (j, letter) in w.letters.iter().enumerate() {
                let place = u16::try_from(j).ok();
                let mut now: Vec<Option<Segment>> = form
                    .iter()
                    .zip(&w.places)
                    .filter(|(_, at)| at.is_some() && **at == place)
                    .map(|(s, _)| Some(*s))
                    .collect();
                for s in now.iter().flatten() {
                    *spells.entry(*s).or_default().entry(letter.seg).or_default() += 1;
                }
                if now.is_empty() {
                    now.push(None);
                }
                if p.script.needs_letter(letter.seg) {
                    let tally = uses.entry(p.script.key(letter.seg)).or_default();
                    for s in now {
                        let s = s.map(|s| alone(letter.seg, s));
                        *tally.entry(s).or_default() += 1;
                    }
                }
            }
        }
        let values = uses
            .into_iter()
            .map(|(letter, tally)| {
                let all: u32 = tally.values().sum();
                let common = |n: u32| n * 10 >= all;
                let mut sounds: Vec<(Segment, u32)> = tally
                    .iter()
                    .filter_map(|(s, &n)| Some((((*s)?), n)))
                    .filter(|(_, n)| common(*n))
                    .collect();
                sounds.sort_by_key(|&(s, n)| (std::cmp::Reverse(n), s));
                let value = LetterValue {
                    sounds: sounds.into_iter().map(|(s, _)| s).collect(),
                    silent: tally.get(&None).is_some_and(|&n| common(n)),
                };
                (letter, value)
            })
            .collect();
        let phonemes = b
            .language
            .phonology
            .inventory
            .all()
            .map(|s| {
                let usual = spells.get(&s).and_then(|t| {
                    t.iter()
                        .max_by_key(|&(l, n)| (*n, *l == s, std::cmp::Reverse(*l)))
                        .map(|(l, _)| *l)
                });
                (s, usual.unwrap_or_else(|| nearest(&p.script, s)))
            })
            .collect();
        Spelling {
            follows_bp: p.follows_bp,
            values,
            phonemes,
        }
    }
}

/// Draws anew the shapes that follow from those of other signs. Ligatures of
/// signs that are gone go too.
fn refresh(script: &mut Script) {
    let (round, direction) = (script.hand.round, script.direction);
    let (thickness, cursive) = (script.hand.thickness, script.hand.cursive);
    let links = |g: &Glyph| {
        let links = cursive.then(|| Links::of(g))?;
        (!links.is_empty()).then_some(links)
    };
    let shapes: BTreeMap<SignId, Glyph> = script
        .signs
        .iter()
        .map(|s| (s.id, s.glyph.clone()))
        .collect();
    script.ligatures.retain_mut(|l| {
        let [Some(a), Some(b)] = l.signs.map(|id| shapes.get(&id)) else {
            return false;
        };
        l.glyph = change::joined(a, b, direction, thickness);
        l.links = links(&l.glyph);
        true
    });
    for s in &mut script.signs {
        s.links = links(&s.glyph).filter(|_| s.role.is_letter());
        if s.final_form.is_some() {
            s.final_form = Some(change::final_form(&s.glyph, round, direction));
        }
    }
}

fn dated(date_bp: u32, changes: Vec<Change>) -> Vec<ScriptChange> {
    let changes = changes.into_iter();
    changes
        .map(|change| ScriptChange { date_bp, change })
        .collect()
}

/// A word whose every segment is spelled by its own letter.
fn whole(letters: Vec<Letter>) -> Spelt {
    Spelt {
        places: (0..letters.len()).map(|i| u16::try_from(i).ok()).collect(),
        letters,
        foreign: None,
        since_bp: None,
    }
}

fn spelt(words: BTreeMap<LexemeId, Vec<Letter>>) -> BTreeMap<LexemeId, Spelt> {
    words.into_iter().map(|(id, l)| (id, whole(l))).collect()
}

/// Which of `letters` each of the sounds `said` is best taken to be spelled
/// by, in their order.
fn aligned(said: &[Segment], letters: &[Segment]) -> Vec<Option<u16>> {
    /// The cost of a silent letter, or of a sound without one.
    const GAP: u32 = 6;
    let (n, m) = (said.len(), letters.len());
    // The least cost of what is left from each pair of places on.
    let mut cost = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..=n).rev() {
        for j in (0..=m).rev() {
            let skip_sound = (i < n).then(|| cost[i + 1][j] + GAP);
            let skip_letter = (j < m).then(|| cost[i][j + 1] + GAP);
            let both = (i < n && j < m && said[i].is_vowel() == letters[j].is_vowel())
                .then(|| cost[i + 1][j + 1] + distance(said[i], letters[j]));
            let least = [both, skip_sound, skip_letter].into_iter().flatten().min();
            cost[i][j] = least.unwrap_or(0);
        }
    }
    let mut out = Vec::with_capacity(n);
    let (mut i, mut j) = (0, 0);
    while i < n {
        let matches = j < m && said[i].is_vowel() == letters[j].is_vowel();
        if matches && cost[i][j] == cost[i + 1][j + 1] + distance(said[i], letters[j]) {
            out.push(u16::try_from(j).ok());
            (i, j) = (i + 1, j + 1);
        } else if cost[i][j] == cost[i + 1][j] + GAP {
            out.push(None);
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// A word spelled as it sounds: each phoneme by its usual letter, if that is
/// known, and otherwise by the likest there is.
fn by_sound(
    script: &Script,
    usual: Option<&BTreeMap<Segment, Segment>>,
    word: Vec<Letter>,
) -> Spelt {
    let letter = |l: Letter| Letter {
        seg: (usual.and_then(|u| u.get(&l.seg)).copied()).unwrap_or_else(|| nearest(script, l.seg)),
        ..l
    };
    whole(word.into_iter().map(letter).collect())
}

/// A sound that the script can write, as like `seg` as possible.
fn nearest(script: &Script, seg: Segment) -> Segment {
    let letters = script.letters();
    if !script.needs_letter(seg) || letters.contains(&script.key(seg)) {
        return seg;
    }
    letters
        .into_iter()
        .min_by_key(|&l| (distance(script.key(seg), l), l))
        .unwrap_or(seg)
}

/// Gives the languages of a family their writing, and writes the `texts`
/// down in it. `stages` holds the forms of each branch's words at the ends
/// of its epochs; `world` says who lives near whom. The neighbours may have
/// come to write by themselves, and then the family can learn from them;
/// after that their writing stays as it was. A language that is not written
/// is not in the result.
pub fn write_family(
    seed: Seed,
    cat: &Catalogue,
    world: &World,
    family: &Family,
    stages: &Each<Vec<Stage>>,
    texts: &mut Each<Sentences>,
    scheme: &Romanization,
) -> Each<Writing> {
    let mut branches = Vec::new();
    flatten(&family.root, None, (stages, texts), &mut branches);
    let mut plans = plan(seed, cat, world, &branches);
    let own = branches.len();
    let outsiders = &family.outsiders;
    let unchanging: Vec<Stage> = outsiders.iter().map(|l| as_ever(&l.language)).collect();
    for (l, stage) in outsiders.iter().zip(&unchanging) {
        let d = &cat.writing.literacy;
        let mut rng = Stream::new(seed, &format!("{}/writing/literacy", l.id));
        /// The dates of peoples known from outside only are known roughly.
        const ROUND: u32 = 50;
        let writes = rng.chance(d.outsiders);
        let [from, to] = d.outsiders_bp;
        branches.push(Branch {
            id: l.id.clone(),
            parent: None,
            language: &l.language,
            sentences: None,
            end_bp: 0,
            dates: vec![rng.range_inclusive(from.div_ceil(ROUND), to / ROUND) * ROUND],
            leaf: false,
            stages: std::slice::from_ref(stage),
            loans: BTreeMap::new(),
        });
        plans.push(Plan {
            adopts: writes.then_some(0),
            ..Plan::default()
        });
    }
    let mut scribe = Scribe {
        seed,
        cat,
        world,
        practices: vec![None; branches.len()],
        branches,
        next_id: 0,
    };
    let mut moments: Vec<(u32, usize, usize)> = Vec::new();
    for (k, b) in scribe.branches.iter().enumerate() {
        if b.parent.is_some() || k >= own {
            let dates = b.dates.iter().enumerate();
            moments.extend(dates.map(|(e, &date)| (date, k, e)));
        }
    }
    // The earliest first; at one date, parents before daughters.
    moments.sort_by_key(|&(date, k, e)| (std::cmp::Reverse(date), k, e));
    for (_, k, e) in moments {
        scribe.step(k, e, plans[k]);
    }
    let mut out = Each::new();
    for (id, (writing, tokens)) in scribe.finish(scheme) {
        let words = texts.get_mut(&id).into_iter().flat_map(Sentences::all_mut);
        for (t, text) in words.flat_map(|s| &mut s.words).zip(tokens) {
            t.written = text;
        }
        out.insert(id, writing);
    }
    out
}

/// The words of a language that is not followed through time, as a stage.
fn as_ever(language: &Language) -> Stage {
    let words = language.lexicon.lexemes.iter();
    words
        .map(|l| {
            let units = (0..).zip(stage_units(&l.form));
            let units = units.map(|(i, u)| StageUnit {
                source: Some(i),
                ..u
            });
            (l.id, units.collect())
        })
        .collect()
}

impl Scribe<'_> {
    fn step(&mut self, k: usize, e: usize, plan: Plan) {
        let name = format!("{}/writing/{e}", self.branches[k].id);
        let mut rng = Stream::new(self.seed, &name);
        if e == 0 {
            self.practices[k] = self.inherit(k);
        }
        self.take_in(k, e);
        if plan.adopts == Some(e) {
            self.adopt(k, e, true, &mut rng);
            self.begin_usage(k, e);
        } else if plan.replaces == Some(e) {
            if self.adopt(k, e, false, &mut rng) {
                self.begin_usage(k, e);
            }
        } else if plan.reforms == Some(e) {
            self.reform(k, e, &mut rng);
            if let Some(mut p) = self.practices[k].take() {
                self.name_letters(&mut p, k, &mut self.stream(k, e, "names"));
                self.practices[k] = Some(p);
            }
        }
        if e + 1 < self.branches[k].dates.len() {
            self.drift(k, e, &mut rng);
            self.change_usage(k, e);
        } else {
            self.settle(k);
        }
    }

    /// The finished writing of each language, with the written form of each
    /// word of its sentences, by node id.
    fn finish(self, scheme: &Romanization) -> Each<(Writing, Vec<Option<String>>)> {
        let mut next_char = FIRST_CHAR;
        let mut out = BTreeMap::new();
        for (k, b) in self.branches.iter().enumerate() {
            let Some(mut p) = self.practices[k].clone() else {
                continue;
            };
            let Some(spelling) = p.spelling.take() else {
                continue;
            };
            // The older sounds need spellings too, by the same scheme.
            let letters = p.words.values().flat_map(|w| &w.letters);
            let letters = letters.flat_map(|l| {
                let shown = p.script.shown(l).into_iter().map(|x| x.seg);
                shown.chain([l.seg])
            });
            let sounds = letters
                .chain(p.script.letters())
                .chain(b.language.phonology.inventory.all());
            let tonal = !b.language.phonology.prosody.tones.is_empty();
            let romanization = scheme.orthography(sounds, tonal);
            self.encode(&mut p.script, &romanization, &mut next_char);
            let words = b
                .language
                .lexicon
                .lexemes
                .iter()
                .filter_map(|l| {
                    let w = p.words.get(&l.id)?;
                    let sign = p.script.word_sign(&l.concepts);
                    let kind = self
                        .field(&l.concepts)
                        .and_then(|f| p.script.determinative(f, sign));
                    let then: Vec<Segment> = w.letters.iter().map(|x| x.seg).collect();
                    let text = sign.map_or_else(|| p.script.spell(&w.letters), |s| s.char.into());
                    let shown = sign.map_or_else(
                        || p.script.transliterate(&w.letters, &romanization),
                        |s| s.transliteration.clone(),
                    );
                    let written = Written {
                        pointed: p.script.pointed(&w.letters),
                        text: beside(&p.script, kind.map(|s| s.char.into()), text),
                        transliteration: beside(
                            &p.script,
                            kind.map(|s| s.transliteration.clone()),
                            shown,
                        ),
                        once: (w.foreign.is_none() && then != l.form.segments())
                            .then(|| Morph(then.clone())),
                        since_bp: w.since_bp,
                        foreign: w.foreign.map(|j| ForeignSpelling {
                            from: self.branches[j].id.clone(),
                            letters: Morph(then),
                        }),
                    };
                    Some((l.id.0, written))
                })
                .collect();
            let sentences = b.sentences.into_iter().flat_map(Sentences::all);
            let tokens = sentences
                .flat_map(|s| &s.words)
                .map(|t| {
                    let clusters = self.write_token(t, b.language, &p, &spelling);
                    let text = p.script.text(&clusters);
                    (!text.is_empty()).then_some(text)
                })
                .collect();
            let extinct = b.leaf && b.end_bp > 0;
            let inscription = extinct
                .then(|| self.inscription(b, &p, &spelling, &romanization))
                .flatten();
            let writing = Writing {
                origin: p.origin,
                maker: self.branches[p.maker].id.clone(),
                script: p.script,
                spelling,
                words,
                changes: p.changes,
                inscription,
            };
            out.insert(b.id.clone(), (writing, tokens));
        }
        out
    }

    /// A few sentences of a language's text on a damaged object.
    fn inscription(
        &self,
        b: &Branch<'_>,
        p: &Practice,
        spelling: &Spelling,
        romanization: &Orthography,
    ) -> Option<Inscription> {
        let sign = |c: &Cluster| InscribedSign {
            text: p.script.text(std::slice::from_ref(c)),
            reading: p.script.reading(c, romanization),
            lost: false,
        };
        let text: &[Sentence] = b.sentences.map_or(&[], |s| &s.text);
        let text = text.iter().map(|s| {
            let words = s.words.iter().enumerate();
            words
                .map(|(k, t)| {
                    let clusters = self.write_token(t, b.language, p, spelling);
                    (k, clusters.iter().map(sign).collect::<Vec<_>>())
                })
                .filter(|(_, signs)| !signs.is_empty())
                .collect()
        });
        let mut rng = Stream::new(self.seed, &format!("{}/writing/inscription", b.id));
        let d = &self.cat.writing.inscriptions;
        let nib = p.script.hand.nib;
        inscription::draw(d, nib, &text.collect(), b.end_bp, &mut rng)
    }

    /// Gives the signs their code points and names.
    fn encode(&self, script: &mut Script, romanization: &Orthography, next: &mut u32) {
        let n = u32::try_from(script.signs.len()).unwrap_or(0);
        *next = first_char(*next, n);
        let named = |s: Segment| romanization.spell_segment(s);
        let mut words = if script.logograms {
            self.cat.lexicon.sign_names()
        } else {
            BTreeMap::new()
        };
        for (s, c) in script.signs.iter_mut().zip(*next..) {
            // Private-use code points are all characters.
            s.char = char::from_u32(c).unwrap_or('\u{E000}');
            s.transliteration = match &s.role {
                Role::Letter { sound } => named(*sound),
                Role::Syllable { consonant, vowel } => {
                    consonant.map(named).unwrap_or_default() + &named(*vowel)
                }
                Role::VowelMark { vowel } => named(*vowel),
                Role::Carrier => "ʾ".to_owned(),
                Role::Number { value } => value.to_string(),
                Role::Mute
                | Role::FeatureMark { .. }
                | Role::ToneMark { .. }
                | Role::Divider
                | Role::SentenceEnd
                | Role::TextEnd => String::new(),
                // Braces show that it is silent.
                Role::Determinative { field } => format!("{{{field}}}"),
                Role::Word { concept, .. } => words.remove(concept).unwrap_or_default(),
            };
        }
        // Each script begins a new row of sixteen.
        *next += n.div_ceil(16) * 16;
    }
}

/// A word with its determinative, if any, on the side where the script has
/// them.
fn beside(script: &Script, determinative: Option<String>, word: String) -> String {
    match (determinative, script.determinatives) {
        (Some(d), Some(Placement::Before)) => d + &word,
        (Some(d), _) => word + &d,
        (None, _) => word,
    }
}

impl Scribe<'_> {
    /// The semantic field of a word that expresses `concepts`.
    fn field(&self, concepts: &[ConceptId]) -> Option<&str> {
        let concept = self.cat.lexicon.concept(concepts.first()?)?;
        Some(&concept.field)
    }

    /// The signs of a word of a sentence: its stem as the dictionary
    /// form is spelled, whatever sandhi did to it, and its endings by the sounds
    /// they have.
    fn write_token(
        &self,
        t: &Token,
        language: &Language,
        p: &Practice,
        spelling: &Spelling,
    ) -> Vec<Cluster> {
        let plain = |seg: Segment| {
            let known = spelling.phonemes.get(&seg).copied();
            known.unwrap_or_else(|| nearest(&p.script, seg))
        };
        let stem = t
            .lexeme
            .and_then(|id| language.lexicon.get(id))
            .and_then(|l| {
                let form = l.form.segments();
                let own = t.morphs.iter().position(|m| !m.grammatical);
                // A word with a grammatical gloss may be a bare lexeme too, such
                // as the negator.
                let at = own.or_else(|| t.morphs.iter().position(|m| m.form.0 == form))?;
                Some((l, at, p.words.get(&l.id)?))
            });
        let Some((lexeme, at, word)) = stem else {
            let letters = Letter::of_word(&t.word).into_iter().map(|l| Letter {
                seg: plain(l.seg),
                ..l
            });
            return p.script.clusters(&letters.collect::<Vec<_>>());
        };
        let field = self.field(&lexeme.concepts);
        let sounds = |morphs: &[GlossedMorph]| -> Vec<Letter> {
            let sounds = morphs.iter().flat_map(|m| m.form.0.iter());
            sounds
                .map(|&s| Letter {
                    seg: plain(s),
                    tone: None,
                })
                .collect()
        };
        let (before, after) = (sounds(&t.morphs[..at]), sounds(&t.morphs[at + 1..]));
        let sign = p.script.word_sign(&lexeme.concepts);
        let mut out = if let Some(sign) = sign {
            let mut out = p.script.clusters(&before);
            out.push(Cluster::silent(sign.role.clone()));
            out.extend(p.script.clusters(&after));
            out
        } else {
            p.script
                .clusters(&[before, word.letters.clone(), after].concat())
        };
        if let Some(kind) = field.and_then(|f| p.script.determinative(f, sign)) {
            let kind = Cluster::silent(kind.role.clone());
            if p.script.determinatives == Some(Placement::Before) {
                out.insert(0, kind);
            } else {
                out.push(kind);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_stay_in_the_private_use_areas() {
        assert_eq!(first_char(FIRST_CHAR, 30), FIRST_CHAR);
        assert_eq!(first_char(LAST_CHAR - 29, 30), LAST_CHAR - 29);
        assert_eq!(first_char(LAST_CHAR - 28, 30), NEXT_PLANE);
        // The scripts before filled the first area to its end.
        assert_eq!(first_char(LAST_CHAR + 1, 30), NEXT_PLANE);
        assert_eq!(first_char(NEXT_PLANE + 30, 30), NEXT_PLANE + 30);
    }
}
