//! Evolving a parent into a daughter along one edge of the tree.

use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::{CatalogueLaw, Load, Pressure, SoundChangeData, Timing};
use super::counting::Renewals;
use super::events::{self, Conversion, Span, WordLoss};
use super::form::{self, Unit, apply_law, finish, law_applied, loose_word, sounds_of};
use super::phonemicize::{self, Settled};
use super::state::{State, derive_stress};
use super::{
    Affected, Alignments, Cause, Causes, Exposure, GrammarChange, GrammarEvent, History,
    InheritedAllophony, Interaction, LexicalChange, ProsodyChange, SoundChange, Split,
    SplitOutcome, SporadicChange, Stage, StageUnit, Successor, Trigger, causes, counting,
    derivational, grammatical, harmonic, interactions, kin, lexical, prosodic, select, shifts,
    split, sporadic,
};
use crate::data::Catalogue;
use crate::grammar::Ending;
use crate::language::Language;
use crate::lexicon::catalogue::{ConceptId, Gram, PartOfSpeech};
use crate::lexicon::formation::WordFormation;
use crate::lexicon::kinship::KinshipChange;
use crate::lexicon::numerals::NumeralChange;
use crate::lexicon::{Lexeme, LexemeId, Lexicon, Origin, kinship, numerals};
use crate::phonology::allophony::{self, AllophonicRule};
use crate::phonology::catalogue::StressRule;
use crate::phonology::harmony::{self, Harmony};
use crate::phonology::inventory::Inventory;
use crate::phonology::phonotactics::Phonotactics;
use crate::phonology::prosody::{Prosody, Rhythm};
use crate::phonology::rule::{Frame, Rule};
use crate::phonology::segment::{Backness, Consonant, Height, Manner, Place, Segment};
use crate::phonology::tone::NamedToneRule;
use crate::phonology::word::{Tone, Word};
use crate::phonology::{Sounds, word_frame};
use crate::rng::{Probability, Seed, Stream};

/// One edge of the family tree, as [`evolve`] runs it.
#[derive(Clone, Copy, Debug)]
pub struct Branch<'a> {
    /// The daughter's node id, which names its random streams.
    pub id: &'a str,
    /// The parent's date, in years before the present.
    pub start_bp: u32,
    /// The daughter's date.
    pub end_bp: u32,
    /// The laws already applied on the lineage above this branch. A law
    /// applies at most once along a lineage, so each stage of a language's
    /// history has changes of its own.
    pub used: &'a BTreeSet<String>,
    /// The laws of the parent's own branch.
    pub earlier: &'a [SoundChange],
    /// The id for the branch's first new word. Ids are unique across the
    /// family, so lexemes with one id are always cognate.
    pub first_lexeme_id: u32,
    /// The neighbours the people met, as the branch began and later on it.
    pub contacts: &'a [Exposure],
    /// When its speakers ruled an empire: the first and the last date.
    pub empire: Option<(u32, u32)>,
    /// What its speakers got to know as the branch began, where the parent
    /// had no word for it, and what they left behind.
    pub met: &'a BTreeSet<ConceptId>,
    pub left: &'a BTreeMap<ConceptId, Probability>,
}

impl Branch<'_> {
    /// How many epochs the branch is cut into.
    #[must_use]
    pub fn epochs(&self, epoch_years: u32) -> u32 {
        self.start_bp
            .saturating_sub(self.end_bp)
            .div_ceil(epoch_years.max(1))
    }

    /// The years an epoch (counted from 1) covers: all of `epoch_years`,
    /// except that the last epoch stops at the daughter's date.
    #[must_use]
    pub fn epoch_length(&self, epoch: u32, epoch_years: u32) -> u32 {
        self.epoch_start(epoch, epoch_years)
            .saturating_sub(self.end_bp)
            .min(epoch_years)
    }

    /// The start of an epoch (counted from 1), in years before the present.
    #[must_use]
    pub fn epoch_start(&self, epoch: u32, epoch_years: u32) -> u32 {
        self.start_bp
            .saturating_sub(epoch.saturating_sub(1) * epoch_years)
    }
}

/// What [`evolve`] makes of a parent.
pub struct Evolved {
    pub language: Language,
    pub history: History,
    pub alignments: Alignments,
    /// What changed each sound of the inherited words. Not in the record
    /// either: the conditions of its correspondences come from it.
    pub causes: Causes,
    /// The words at the start of the branch, then at the end of each epoch.
    /// They are not in the record, which has the laws they follow from.
    pub stages: Vec<Stage>,
}

/// The laws available now, by their places in the catalogue: those not yet
/// used that the language is eligible for.
fn candidates<'c>(
    cat: &'c Catalogue,
    parent: &Language,
    used: &BTreeSet<String>,
    phonemes: &BTreeSet<Segment>,
    tonal: bool,
) -> impl Iterator<Item = (usize, &'c CatalogueLaw)> {
    let has_stress = parent.phonology.prosody.stress.is_some();
    let laws = cat.sound_changes.laws.iter().enumerate();
    let laws = laws.filter(|(_, l)| l.harmony.is_none());
    laws.filter(move |(_, l)| !used.contains(&l.name) && l.eligible(phonemes, has_stress, tonal))
}

/// What a law would do to a word.
#[derive(Clone)]
struct Trial {
    changes: bool,
    /// The tones it would leave the word, asked for only of a law that sets
    /// tones.
    tones: Vec<Tone>,
}

/// What each law would do to each word as it stands. Every law is tried on
/// the lexicon before each draw, and a law changes few of the words, so what
/// is known of the others is kept.
struct Trials<'a> {
    word: Frame<'a>,
    /// The words that the trials are of.
    words: Vec<Vec<Unit>>,
    /// By law and word.
    known: Vec<Vec<Option<Trial>>>,
}

impl<'a> Trials<'a> {
    fn new(cat: &Catalogue, word: Frame<'a>) -> Self {
        Self {
            word,
            words: Vec::new(),
            known: vec![Vec::new(); cat.sound_changes.laws.len()],
        }
    }

    /// Forgets the trials of the words that have changed.
    fn update(&mut self, lexemes: &[Vec<Unit>]) {
        if self.words.len() != lexemes.len() {
            self.words = lexemes.to_vec();
            self.known.iter_mut().for_each(Vec::clear);
            return;
        }
        for (w, (old, new)) in self.words.iter_mut().zip(lexemes).enumerate() {
            if old != new {
                old.clone_from(new);
                for law in &mut self.known {
                    if let Some(t) = law.get_mut(w) {
                        *t = None;
                    }
                }
            }
        }
    }

    /// The trials of a law on the words in use, each made when it is asked
    /// for.
    fn of(&mut self, law: usize, rules: &[Rule], alive: &[bool]) -> impl Iterator<Item = &Trial> {
        let known = &mut self.known[law];
        known.resize(self.words.len(), None);
        let (word, tonal) = (self.word, rules.iter().any(Rule::sets_tone));
        let words = self.words.iter().zip(known).zip(alive);
        words.filter(|(_, alive)| **alive).map(move |((l, t), _)| {
            &*t.get_or_insert_with(|| {
                let after = law_applied(rules, l, word, true);
                Trial {
                    changes: after.is_some(),
                    tones: if tonal {
                        form::tone_set(after.as_ref().unwrap_or(l))
                    } else {
                        Vec::new()
                    },
                }
            })
        })
    }

    /// Whether the rules change at least `enough` of the lexemes in use. It
    /// stops looking when they have.
    fn changes_enough(
        &mut self,
        law: usize,
        rules: &[Rule],
        alive: &[bool],
        enough: usize,
    ) -> bool {
        let changed = self.of(law, rules, alive).filter(|t| t.changes);
        changed.take(enough).count() >= enough
    }

    /// Whether a law leaves the tones a system: any it brings in is in enough
    /// of the words, and never is one tone all there is.
    fn keeps_tones_apart(
        &mut self,
        law: usize,
        rules: &[Rule],
        alive: &[bool],
        least: usize,
    ) -> bool {
        if !rules.iter().any(Rule::sets_tone) {
            return true;
        }
        let mut after: BTreeMap<Tone, usize> = BTreeMap::new();
        for t in self.of(law, rules, alive).flat_map(|t| &t.tones) {
            *after.entry(*t).or_default() += 1;
        }
        let before = |tone: Tone| {
            let mut words = self.words.iter().zip(alive).filter(|(_, a)| **a);
            words.any(|(l, _)| l.iter().any(|u| u.seg.is_vowel() && u.tone == Some(tone)))
        };
        after.len() != 1 && after.iter().all(|(t, n)| *n >= least || before(*t))
    }
}

/// How many laws of the catalogue a language could undergo next, if its
/// lineage had used none: what the survey reports.
#[must_use]
pub fn possible_laws(cat: &Catalogue, language: &Language) -> usize {
    let state = State::new(language, &[]);
    let alive = vec![true; state.lexemes.len()];
    let mut trials = Trials::new(cat, language.phonology.word_frame());
    trials.update(&state.lexemes);
    let enough = cat.sound_changes.min_affected_words;
    let (none, tonal) = (BTreeSet::new(), !state.tones().is_empty());
    candidates(cat, language, &none, &state.phonemes(), tonal)
        .filter(|(law, l)| trials.changes_enough(*law, &l.rules, &alive, enough))
        .count()
}

/// The laws of a branch as they are drawn.
struct Laws<'a> {
    /// Those already applied on the lineage, by name.
    used: BTreeSet<String>,
    log: Vec<SoundChange>,
    /// The lexicon before the first law, then after each.
    stages: Vec<Vec<Vec<Unit>>>,
    trials: Trials<'a>,
}

/// The epoch whose laws are drawn.
#[derive(Clone, Copy)]
struct Epoch<'a> {
    /// Counted from 1.
    number: u32,
    /// Its start, in years before the present.
    date_bp: u32,
    /// Its length, and whether it is the last of the branch.
    years: u32,
    last: bool,
    /// Which lexemes of the state are in use in it: a law is drawn, and its
    /// effects logged, by those.
    alive: &'a [bool],
    /// The peoples in contact with this one by then.
    neighbours: &'a [&'a Exposure],
}

/// How fast inflection is simplified in an epoch, in percent of the usual.
fn pace(
    cat: &Catalogue,
    branch: &Branch<'_>,
    (epoch, date_bp): (u32, u32),
    neighbours: &[&Exposure],
) -> u32 {
    let p = &cat.world.pace;
    let years = branch.epoch_length(epoch, cat.sound_changes.timing.epoch_years);
    let end = date_bp.saturating_sub(years);
    let rules = (branch.empire).is_some_and(|(from, to)| from > end && to < date_bp);
    if neighbours.iter().any(|n| n.dominant) {
        p.dominated
    } else if rules {
        p.ruling
    } else if neighbours.is_empty() {
        p.isolated
    } else {
        100
    }
}

/// How much of a load the words are under.
fn load_of(load: Load, sounds: &BTreeSet<Segment>, words: &[&Vec<Unit>]) -> u32 {
    let count = |of: &dyn Fn(&Segment) -> bool| sounds.iter().filter(|s| of(s)).count();
    // The fricatives of a place that are voiceless, or voiced.
    let fricatives = |at: Place, voiced: bool| {
        let fits = |c: Consonant| {
            c.manner == Manner::Fricative && c.place == at && c.phonation.is_voiced() == voiced
        };
        count(&|s| s.consonant().is_some_and(fits))
    };
    let amount = match load {
        Load::Vowels => count(&|s| s.is_vowel()),
        Load::Consonants => count(&|s| !s.is_vowel()),
        Load::FrontRoundedVowels => count(&|s| {
            let v = s.vowel();
            v.is_some_and(|v| v.rounded && v.backness == Backness::Front)
        }),
        Load::BackUnroundedVowels => count(&|s| {
            let v = s.vowel();
            v.is_some_and(|v| {
                !v.rounded && v.backness == Backness::Back && v.height < Height::NearOpen
            })
        }),
        Load::DentalFricatives => {
            fricatives(Place::Dental, false) + fricatives(Place::Dental, true)
        }
        Load::BilabialFricative => match fricatives(Place::Bilabial, false) {
            0 => 0,
            _ => 1 + fricatives(Place::Labiodental, false).min(1),
        },
        Load::LabiodentalFricative => fricatives(Place::Labiodental, false),
        Load::ClosedSyllables => usize::from(words.iter().any(|w| !form::is_open(w))),
        // Rounded up, so that a single word counts.
        Load::Clusters => {
            let hard = words.iter().filter(|w| form::has_hard_cluster(w)).count();
            (hard * 100).div_ceil(words.len().max(1))
        }
    };
    u32::try_from(amount).unwrap_or(u32::MAX)
}

/// How likely a law is let through: less often if it adds to what the
/// language has much of already, or if it would break its vowel harmony.
/// `None` if nothing speaks against it.
fn resistance(
    d: &SoundChangeData,
    state: &State<'_>,
    law: &CatalogueLaw,
    before: &[(Pressure, u32)],
) -> Option<Probability> {
    let mut after = state.clone();
    after.apply(&law.rules);
    let words = after.words();
    let sounds = after.phonemes();
    let burdens = before
        .iter()
        .filter_map(|(p, was)| p.tolerance(*was, load_of(p.load, &sounds, &words)));
    let broken = state.lasting_harmony().is_some() && after.lasting_harmony().is_none();
    burdens.chain(broken.then_some(d.harmony_broken)).min()
}

/// How many laws an epoch has, in proportion to its length: each of those a
/// whole one would have is let through with the chance that it falls within
/// the years there are. A branch that comes to its end with no law yet has
/// one all the same.
fn number_of_laws(t: &Timing, epoch: &Epoch<'_>, none_yet: bool, rng: &mut Stream) -> u32 {
    let whole = rng.range_inclusive(t.laws_per_epoch_min, t.laws_per_epoch_max);
    let share = Probability::ALWAYS.scaled(u64::from(epoch.years), u64::from(t.epoch_years));
    let n: u32 = (0..whole).map(|_| u32::from(rng.chance(share))).sum();
    if epoch.last && none_yet { n.max(1) } else { n }
}

/// Draws and applies the laws of one epoch.
fn run_laws(
    cat: &Catalogue,
    parent: &Language,
    state: &mut State<'_>,
    rng: &mut Stream,
    epoch: Epoch<'_>,
    laws: &mut Laws<'_>,
) {
    let Epoch {
        number,
        date_bp,
        alive,
        neighbours,
        ..
    } = epoch;
    let d = &cat.sound_changes;
    let base = &parent.phonology.phonotactics;
    let least = d.min_affected_words;
    let spread = cat.world.spread;
    // The neighbour that has had a law lately.
    let model = |law: &CatalogueLaw| {
        let recent = |(name, date): &(String, u32)| {
            *name == law.name && *date >= date_bp && *date <= date_bp + spread.law_years
        };
        let had = neighbours.iter().find(|n| n.laws.iter().any(recent));
        had.map(|n| n.lender.clone())
    };
    let n = number_of_laws(&d.timing, &epoch, laws.log.is_empty(), rng);
    for _ in 0..n {
        let phonemes = state.phonemes_in_use(alive);
        let tonal = !state.tones().is_empty();
        let trials = &mut laws.trials;
        trials.update(&state.lexemes);
        let mut pool: Vec<&CatalogueLaw> = candidates(cat, parent, &laws.used, &phonemes, tonal)
            .filter(|(at, l)| {
                trials.changes_enough(*at, &l.rules, alive, least)
                    && trials.keeps_tones_apart(*at, &l.rules, alive, least)
            })
            .map(|(_, l)| l)
            .collect();
        // What the language has too much of already.
        let sounds = state.phonemes();
        let words = state.words();
        let loads: Vec<(Pressure, u32)> = (d.pressures.iter())
            .map(|p| (*p, load_of(p.load, &sounds, &words)))
            .collect();
        let weight = |l: &&CatalogueLaw| {
            let factor = model(l).map_or(1, |_| spread.law_factor);
            let eased = loads.iter().filter(|(p, _)| l.eases.contains(&p.load));
            let relief = eased.map(|(p, load)| p.relief(*load)).max();
            l.weight * factor * relief.unwrap_or(100)
        };
        // A law that would leave an inventory no language has is drawn again,
        // and so, mostly, is one that leaves a sound without its partner.
        let word = state.frame();
        let law = loop {
            let Some(&law) = rng.choose_weighted(&pool, weight) else {
                break None;
            };
            let words = state.lexemes.iter().zip(alive).filter(|(_, a)| **a);
            let after: Vec<Vec<Unit>> = words
                .map(|(l, _)| apply_law(&law.rules, l, word, true))
                .collect();
            let after = sounds_of(after.iter().flatten());
            let words = state.lexemes.iter().zip(alive).filter(|(_, a)| **a);
            let before = sounds_of(words.flat_map(|(l, _)| l));
            let tolerated = d.tolerance(&before, &after);
            if (law.drastic || d.believable(&phonemes, &after))
                && tolerated.is_none_or(|t| rng.chance(t))
                && resistance(d, state, law, &loads).is_none_or(|t| rng.chance(t))
            {
                break Some(law);
            }
            pool.retain(|l| l.name != law.name);
        };
        let Some(law) = law else {
            break;
        };
        let before = state.lexemes.clone();
        state.apply(&law.rules);
        let affected = before
            .iter()
            .zip(&state.lexemes)
            .zip(&state.ids)
            .zip(alive)
            .filter(|(_, alive)| **alive)
            .map(|(pair, _)| pair)
            .filter(|((b, a), _)| b != a)
            .filter_map(|((b, a), id)| {
                Some(Affected {
                    lexeme: *id,
                    before: loose_word(b, base)?,
                    after: loose_word(a, base)?,
                })
            })
            .collect();
        laws.used.insert(law.name.clone());
        laws.log.push(SoundChange {
            name: law.name.clone(),
            kind: law.kind,
            rules: law.rules.clone(),
            epoch: number,
            date_bp,
            trigger: model(law).map_or(Trigger::Internal, |language| Trigger::Neighbour {
                language,
            }),
            affected,
            splits: Vec::new(),
        });
        laws.stages.push(state.lexemes.clone());
    }
}

/// Lets vowel harmony come up at the end of a branch that has none, if its
/// vowels allow one, by a law that makes the vowels of a word agree. It is the
/// last thing that happens, since affixes come to go with their stems by it.
fn bring_harmony(
    cat: &Catalogue,
    parent: &Language,
    branch: &Branch<'_>,
    state: &mut State<'_>,
    events: &mut Events,
    keep: &[bool],
    rng: &mut Stream,
) {
    let d = &cat.sound_changes;
    let years = branch.start_bp.saturating_sub(branch.end_bp);
    let chance = d.harmony_arises.scaled(u64::from(years), 1000);
    if !rng.chance(chance) || parent.phonology.harmony.is_some() || state.alternates() {
        return;
    }
    let base = &parent.phonology.phonotactics;
    let sounds = state.phonemes();
    let inventory = Inventory::from_segments(sounds.iter().copied());
    let data = &cat.phonology.harmony;
    let mut pool: Vec<(&CatalogueLaw, State<'_>, Harmony)> = Vec::new();
    for law in &d.laws {
        let harmony = law.harmony.filter(|_| !branch.used.contains(&law.name));
        let Some(harmony) = harmony.and_then(|f| harmony::possible(data, f, &inventory)) else {
            continue;
        };
        let mut after = state.clone();
        after.apply(&law.rules);
        let words = after.lexemes.iter().zip(&state.lexemes).zip(keep);
        let changed = words.filter(|((a, b), keep)| **keep && a != b).count();
        after.enact(&GrammarEvent::HarmonyArose {
            harmony: harmony.clone(),
        });
        // A vowel of neither set may have stood in the way, or a stem of
        // another origin may be of another set than its word.
        if changed >= d.min_affected_words
            && after.phonemes().is_subset(&sounds)
            && after.lasting_harmony().is_some()
        {
            pool.push((law, after, harmony));
        }
    }
    let Some((law, after, harmony)) = rng.choose_weighted(&pool, |(l, ..)| l.weight) else {
        return;
    };
    let epochs = branch.epochs(d.timing.epoch_years);
    let date_bp = branch.epoch_start(epochs, d.timing.epoch_years);
    let words = state.lexemes.iter().zip(&after.lexemes).zip(&state.ids);
    let affected = words
        .zip(keep)
        .filter(|(((b, a), _), keep)| **keep && b != a);
    events.laws.push(SoundChange {
        name: law.name.clone(),
        kind: law.kind,
        rules: law.rules.clone(),
        epoch: epochs,
        date_bp,
        trigger: Trigger::Internal,
        affected: affected
            .filter_map(|(((b, a), id), _)| {
                Some(Affected {
                    lexeme: *id,
                    before: loose_word(b, base)?,
                    after: loose_word(a, base)?,
                })
            })
            .collect(),
        splits: Vec::new(),
    });
    events.grammar.push(GrammarChange {
        epoch: epochs,
        date_bp,
        cause: Cause::Forms,
        neighbour: None,
        event: GrammarEvent::HarmonyArose {
            harmony: harmony.clone(),
        },
        examples: Vec::new(),
    });
    *state = after.clone();
    events.stages.push(state.lexemes.clone());
}

/// The number of syllables and the stressed one of each word with stress.
fn stress_places(words: &[Vec<Unit>]) -> Vec<(usize, usize)> {
    words
        .iter()
        .filter_map(|w| {
            let nuclei = || w.iter().filter(|u| u.seg.is_vowel());
            Some((nuclei().count(), nuclei().position(|u| u.stressed)?))
        })
        .collect()
}

/// Moves the stress by a change of rule, if the branch has one that enough
/// words show. If it has none, words that the laws have left out of line with
/// the rule that the others follow may be brought back to it. Returns the rule
/// to look for first in the daughter: the new one, or the parent's.
fn shift_stress(
    cat: &Catalogue,
    state: &mut State<'_>,
    (years, by_weight): (u32, bool),
    rng: &mut Stream,
    changes: &mut Vec<ProsodyChange>,
) -> Option<StressRule> {
    let data = cat.sound_changes.stress_shift;
    let from = state.stress_rule();
    let tonal = !state.tones().is_empty();
    let rules = &cat.phonology.prosody.stress;
    let old = state.parent_stress();
    let Some(to) = prosodic::shift_stress(data, rules, (from, tonal, by_weight), years, rng) else {
        let share = usize::try_from(data.levelled_from).unwrap_or(100);
        let levels = rng.chance(data.levelled_per_millennium.scaled(u64::from(years), 1000));
        if levels
            && from == Some(StressRule::Lexical)
            && let Some(rule) = state.usual_stress(share)
            && (by_weight || rule != StressRule::WeightSensitive)
        {
            let before = state.lexemes.clone();
            state.shift_stress(Some(rule));
            let pairs = state.lexemes.iter().zip(&before);
            let words = pairs.filter(|(a, b)| a != b).count();
            changes.push(ProsodyChange::StressLevelled { rule, words });
            return Some(rule);
        }
        return old;
    };
    let mut moved = state.clone();
    moved.shift_stress(to);
    let pairs = moved.lexemes.iter().zip(&state.lexemes);
    if pairs.filter(|(a, b)| a != b).count() < data.min_moved_words {
        return old;
    }
    *state = moved;
    changes.push(ProsodyChange::StressShifted { from, to });
    to
}

fn finish_all(units: &[&Vec<Unit>], pt: &Phonotactics, prosody: &Prosody) -> Vec<Word> {
    units
        .iter()
        .filter_map(|u| finish(u, pt, prosody))
        .collect()
}

/// The daughter's phonotactics and prosody, from its forms.
fn rebuild_phonology(
    cat: &Catalogue,
    parent: &Language,
    state: &State<'_>,
    inventory: &Inventory,
    (toned, secondary, tone_rules): (&Prosody, Option<Rhythm>, Vec<NamedToneRule>),
) -> (Phonotactics, Prosody) {
    let base = &parent.phonology.phonotactics;
    let prefs = &cat.phonology.syllables.epenthetic;
    let units = state.words();
    let loose: Vec<Word> = units.iter().filter_map(|u| loose_word(u, base)).collect();
    // First pass: syllabify by the clusters that occur, allowing anything
    // the forms show.
    let mut open = Phonotactics::from_words(base, &loose, inventory, prefs);
    open.onset_required = false;
    open.hiatus = true;
    let words = finish_all(&units, &open, toned);
    let prosody = Prosody {
        stress: derive_stress(toned, &words),
        secondary,
        tone_rules,
        ..toned.clone()
    };
    // The phonotactics are exactly what the finished words show.
    let pt = Phonotactics::from_words(base, &words, inventory, prefs);
    (pt, prosody)
}

/// The words at the start of a branch and at the end of each epoch, without
/// those that were still to come.
/// `law_stages` holds them before the first law and after each. Sounds that
/// were allophones at the time are mapped back to their phonemes.
fn epoch_stages(
    epochs: u32,
    ids: &[LexemeId],
    law_stages: &[Vec<Vec<Unit>>],
    history: &History,
) -> Vec<Stage> {
    let laws = &history.sound_changes;
    (0..=epochs)
        .map(|epoch| {
            let done = laws.iter().filter(|c| c.epoch <= epoch).count();
            // A split whose sounds a later law was still to make phonemes,
            // or to change again, had left them allophones until then.
            let allophonic = |s: &Split| match s.outcome {
                SplitOutcome::Allophonic => true,
                SplitOutcome::Phonemic { after } | SplitOutcome::Lost { after } => {
                    after.is_some_and(|law| law > done)
                }
            };
            let maps: Vec<BTreeMap<Segment, Segment>> = laws[..done]
                .iter()
                .rev()
                .flat_map(|c| &c.splits)
                .chain(history.inherited.iter().rev().flat_map(|i| &i.splits))
                .filter(|s| allophonic(s))
                .map(Split::restore_map)
                .collect();
            let phoneme = |seg: Segment| {
                maps.iter()
                    .fold(seg, |s, back| back.get(&s).copied().unwrap_or(s))
            };
            let words = law_stages.get(done).into_iter().flatten();
            ids.iter()
                .zip(words)
                .filter(|(_, units)| !units.is_empty())
                .map(|(id, units)| {
                    let units = units.iter().map(|u| StageUnit {
                        seg: phoneme(u.seg),
                        tone: u.tone,
                        source: u.source,
                    });
                    (*id, units.collect())
                })
                .collect()
        })
        .collect()
}

/// The daughter's lexicon: the parent's words that last to the end of the
/// branch and the new ones, as the laws left them. With it, the inherited
/// words aligned with their etyma, and those that are another part of speech
/// now.
fn inherit(
    cat: &Catalogue,
    parent: &Language,
    state: &State<'_>,
    life: &lexical::Outcome,
    lexical_changes: &[LexicalChange],
    (phonotactics, prosody): (&Phonotactics, &Prosody),
) -> (Lexicon, Alignments, Vec<Conversion>) {
    let units: BTreeMap<LexemeId, &Vec<Unit>> =
        state.ids.iter().copied().zip(&state.lexemes).collect();
    let mut alignments = Alignments::new();
    let mut conversions = Vec::new();
    let lexemes: Vec<Lexeme> = life
        .survivors()
        .filter_map(|lid| {
            let u = units.get(&lid)?;
            let concepts = life.concepts.get(&lid).cloned().unwrap_or_default();
            let form = finish(u, phonotactics, prosody);
            match parent.lexicon.get(lid) {
                Some(l) => {
                    alignments.insert(lid, u.iter().map(|x| x.source).collect());
                    let pos = word_class(cat, l.pos, &concepts);
                    let form = form.unwrap_or_else(|| l.form.clone());
                    let (gender, class) = if pos == l.pos {
                        let gender = state.genders.get(&lid).cloned();
                        (gender, state.classes.get(&lid).copied())
                    } else {
                        let (gender, class) = by_rule(cat, state, pos, &concepts, &form);
                        conversions.push(Conversion {
                            lexeme: lid,
                            from: l.pos,
                            to: pos,
                            gender: gender.clone(),
                            class,
                        });
                        (gender, class)
                    };
                    Some(Lexeme {
                        concepts,
                        pos,
                        form,
                        origin: Origin::Inherited,
                        gender,
                        class,
                        ..l.clone()
                    })
                }
                None => {
                    let entered = lexical_changes.iter().find(|c| c.new == lid);
                    let (origin, built) = match entered.map(|c| &c.successor) {
                        Some(Successor::Loan { from, .. }) => {
                            (Origin::Loan { from: from.clone() }, None)
                        }
                        Some(Successor::Coined { built, .. }) => {
                            (Origin::Coined, Some(built.clone()))
                        }
                        _ => (Origin::NewWord, None),
                    };
                    let pos = concepts
                        .first()
                        .and_then(|c| cat.lexicon.concept(c))
                        .map(|c| c.pos)?;
                    let form = form?;
                    let (gender, class) = by_rule(cat, state, pos, &concepts, &form);
                    Some(Lexeme {
                        id: lid,
                        concepts,
                        pos,
                        form,
                        origin,
                        built,
                        gender,
                        class,
                    })
                }
            }
        })
        .collect();
    let lexicon = Lexicon {
        lexemes,
        colour_stage: parent.lexicon.colour_stage.clone(),
        kinship: BTreeMap::new(),
    };
    (lexicon, alignments, conversions)
}

/// The part of speech of a word that was of the class `was`: that one as
/// long as a concept it expresses is of it. A noun that has come to mean
/// nothing but `in' is one no more.
fn word_class(cat: &Catalogue, was: PartOfSpeech, concepts: &[ConceptId]) -> PartOfSpeech {
    let classes = concepts.iter().filter_map(|c| cat.lexicon.concept(c));
    let classes: Vec<PartOfSpeech> = classes.map(|c| c.pos).collect();
    match classes.first() {
        Some(first) if !classes.contains(&was) => *first,
        _ => was,
    }
}

/// The gender and the inflection class that the rules of the time give a
/// word that is new in its class of words.
fn by_rule(
    cat: &Catalogue,
    state: &State<'_>,
    pos: PartOfSpeech,
    concepts: &[ConceptId],
    form: &Word,
) -> (Option<Gram>, Option<u8>) {
    let segs = form.segments();
    let concept = concepts.first().and_then(|c| cat.lexicon.concept(c));
    let rules = state.morphology.gender.as_ref();
    let rules = rules.filter(|_| pos == PartOfSpeech::Noun && state.morphology.sorts_nouns());
    let gender = rules.map(|r| r.of(&cat.grammar.groups, concept, &segs));
    let class = state.morphology.class_by_ending(pos, Ending::of(&segs));
    (gender, class)
}

/// Lets in the words borrowed at the start of a later epoch, said as the
/// language now says them. Says whether there were any.
fn welcome(
    cat: &Catalogue,
    state: &mut State<'_>,
    changes: &mut [LexicalChange],
    contacts: &[Exposure],
    epoch: u32,
) -> bool {
    let mut new: Vec<(&mut LexicalChange, &[StageUnit])> = Vec::new();
    for c in changes
        .iter_mut()
        .filter(|c| c.epoch == epoch && c.enters_late())
    {
        let model = contacts
            .iter()
            .filter(|x| x.epoch == epoch)
            .find_map(|x| x.words.get(&c.concept));
        if let Some(model) = model {
            new.push((c, &model.units));
        }
    }
    if new.is_empty() {
        return false;
    }
    let foreign: Vec<&[StageUnit]> = new.iter().map(|(_, u)| *u).collect();
    let said = state.naturalized(cat, &foreign);
    for ((change, _), word) in new.into_iter().zip(said) {
        if let Successor::Loan { source, .. } = &mut change.successor {
            *source = word;
        }
        state.enter(change);
    }
    true
}

/// Notes for each borrowed word the laws that show how young it is: they were
/// over when it came, and it still had what they change.
fn note_missed(
    changes: &mut [LexicalChange],
    laws: &[SoundChange],
    earlier: &[SoundChange],
    frame: Frame<'_>,
) {
    for c in changes {
        let late = c.enters_late();
        let Successor::Loan { source, missed, .. } = &mut c.successor else {
            continue;
        };
        let word = form::units_of(source, 0);
        let over = if late { laws } else { earlier };
        *missed = (1..)
            .zip(over)
            .filter(|(_, l)| !late || l.epoch < c.epoch)
            // An allophone that a law left behind is not in a borrowed phoneme.
            .filter(|(_, l)| match late {
                true => form::law_applied(&l.rules, &word, frame, true).is_some(),
                false => l.would_change(&word, frame),
            })
            .map(|(number, _)| number)
            .collect();
    }
}

/// Evolves `parent` into a daughter along one edge of the tree.
#[must_use]
pub fn evolve(seed: Seed, cat: &Catalogue, parent: &Language, branch: &Branch<'_>) -> Evolved {
    let weight = StressRule::WeightSensitive;
    let mut allowed = Allowed {
        by_weight: true,
        harmony: true,
    };
    let mut renewals = Renewals::new();
    let mut again = 0;
    loop {
        let evolved = run(seed, cat, parent, branch, allowed, &renewals);
        let mut changes = evolved.history.prosody_changes.iter();
        let levelled = changes.any(|c| match c {
            ProsodyChange::StressLevelled { rule, .. } => *rule == weight,
            ProsodyChange::StressShifted { to, .. } => *to == Some(weight),
            _ => false,
        });
        let language = &evolved.language;
        // What a syllable weighs is only known when the daughter's own
        // syllables and phonemes are. If some words turn out not to follow
        // the rule after all, their stress went by another.
        if allowed.by_weight && levelled && language.phonology.prosody.stress != Some(weight) {
            allowed.by_weight = false;
            continue;
        }
        // Nor whether a new harmony still holds when sounds that were
        // allophones have gone back to their phonemes.
        let mut changes = evolved.history.grammar_changes.iter();
        let arose = changes.any(|c| matches!(c.event, GrammarEvent::HarmonyArose { .. }));
        if arose && language.phonology.harmony.is_none() {
            allowed.harmony = false;
            continue;
        }
        // Nor is it known before the laws have run which numbers they make
        // alike. New words may bring other laws, and those other likenesses.
        let numbers = (&language.numerals, &language.lexicon);
        let alike = counting::tell_apart(&mut renewals, numbers, &evolved.stages);
        again += 1;
        if !alike || again > RENEWALS_MAX {
            return evolved;
        }
    }
}

/// How often a branch is run again to tell its numbers apart. Two or three
/// times are mostly enough.
const RENEWALS_MAX: u32 = 30;

/// The words that come and go on a branch.
struct Words {
    changes: Vec<LexicalChange>,
    losses: Vec<WordLoss>,
    numerals: Vec<NumeralChange>,
    kinship: Vec<KinshipChange>,
    /// What they leave of the lexicon.
    life: lexical::Outcome,
}

/// Draws which words are replaced, and when. New words join the forms from
/// the start, so every law of the branch shapes them.
fn draw_words(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    branch: &Branch<'_>,
    renewals: &Renewals,
) -> Words {
    let id = branch.id;
    let t = &cat.sound_changes.timing;
    let span = Span {
        id: id.to_owned(),
        parent: match &id[..id.len().saturating_sub(1)] {
            "" => "proto".to_owned(),
            up => up.to_owned(),
        },
        epochs: (1..=branch.epochs(t.epoch_years))
            .map(|e| events::Epoch {
                start_bp: branch.epoch_start(e, t.epoch_years),
                years: branch.epoch_length(e, t.epoch_years),
            })
            .collect(),
        first_id: branch.first_lexeme_id,
    };
    let around = lexical::Surroundings {
        contacts: branch.contacts,
        met: branch.met,
        left: branch.left,
    };
    let (mut changes, losses) = lexical::draw(seed, cat, parent, &span, &around);
    let numerals = counting::draw(
        seed,
        cat,
        parent,
        &span,
        branch.contacts.iter().find(|c| c.epoch == 1),
        &mut changes,
    );
    let kinship = kin::draw(seed, cat, parent, &span, &mut changes);
    counting::renew(seed, cat, parent, &span, renewals, &mut changes);
    let life = lexical::outcome(&parent.lexicon, &changes, &losses);
    Words {
        changes,
        losses,
        numerals,
        kinship,
        life,
    }
}

/// What happens on a branch, epoch by epoch.
struct Events {
    laws: Vec<SoundChange>,
    /// The words before the first law, then after each.
    stages: Vec<Vec<Vec<Unit>>>,
    sporadic: Vec<SporadicChange>,
    grammar: Vec<GrammarChange>,
}

/// Runs the epochs of a branch. In each the borrowed words come first, then
/// the sound laws, the sporadic changes, and the changes of the grammar.
fn run_epochs(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    branch: &Branch<'_>,
    state: &mut State<'_>,
    words: &mut Words,
    survivors: &BTreeSet<LexemeId>,
) -> Events {
    let stream = |name: &str| Stream::new(seed, &format!("{}/{name}", branch.id));
    let t = &cat.sound_changes.timing;
    let mut rng = stream("history");
    let mut grammar_rng = stream("grammar/change");
    let mut value_rng = stream("grammar/change/values");
    let mut grammar_changes = Vec::new();
    let mut sporadic_rng = stream("history/sporadic");
    let mut sporadic_changes: Vec<SporadicChange> = Vec::new();
    let phonemes: BTreeSet<Segment> = parent.phonology.inventory.all().collect();
    let mut laws = Laws {
        used: branch.used.clone(),
        log: Vec::new(),
        stages: vec![state.lexemes.clone()],
        trials: Trials::new(cat, parent.phonology.word_frame()),
    };
    let epochs = branch.epochs(t.epoch_years);
    for epoch in 1..=epochs {
        let date_bp = branch.epoch_start(epoch, t.epoch_years);
        let neighbours: Vec<&Exposure> =
            (branch.contacts.iter().filter(|c| c.epoch <= epoch)).collect();
        // The words borrowed now come in as the language stands.
        let any = welcome(cat, state, &mut words.changes, branch.contacts, epoch);
        if let Some(last) = laws.stages.last_mut().filter(|_| any) {
            last.clone_from(&state.lexemes);
        }
        let alive: Vec<bool> = state
            .ids
            .iter()
            .map(|i| words.life.alive(*i, epoch))
            .collect();
        run_laws(
            cat,
            parent,
            state,
            &mut rng,
            Epoch {
                number: epoch,
                date_bp,
                years: branch.epoch_length(epoch, t.epoch_years),
                last: epoch == epochs,
                alive: &alive,
                neighbours: &neighbours,
            },
            &mut laws,
        );
        let struck: BTreeSet<LexemeId> = sporadic_changes.iter().map(|c| c.lexeme).collect();
        let moment = sporadic::Moment {
            epoch,
            date_bp,
            years: branch.epoch_length(epoch, t.epoch_years),
            alive: &alive,
            phonemes: &phonemes,
            struck: &struck,
        };
        let data = &cat.sound_changes.sporadic;
        let new = sporadic::run_epoch(data, &moment, state, &mut sporadic_rng);
        // The last stage is the end of the epoch.
        if let Some(last) = laws.stages.last_mut().filter(|_| !new.is_empty()) {
            last.clone_from(&state.lexemes);
        }
        sporadic_changes.extend(new);
        let now = grammatical::Moment {
            epoch,
            date_bp,
            years: branch.epoch_length(epoch, t.epoch_years),
            words: grammatical::words_in(&parent.lexicon, (&words.changes, &words.losses), epoch),
            survivors,
            pace: pace(cat, branch, (epoch, date_bp), &neighbours),
            formation: &parent.formation,
            neighbours,
        };
        let apart = |c| stream(&format!("grammar/apart/{c:?}/{epoch}"));
        let streams = grammatical::Streams {
            main: &mut grammar_rng,
            apart: &apart,
            values: &mut value_rng,
        };
        grammatical::run_epoch(cat, &now, state, streams, &mut grammar_changes);
        state.ease_inflection();
    }
    Events {
        laws: laws.log,
        stages: laws.stages,
        sporadic: sporadic_changes,
        grammar: grammar_changes,
    }
}

/// Which of the words are evidence for what the laws did.
struct Evidence(Vec<bool>);

impl Evidence {
    /// The laws alone do not explain a word that was struck by a sporadic
    /// change, so it is no evidence for how they bear on one another. Nor do
    /// those before it entered explain a word that came late.
    fn of(ids: &[LexemeId], sporadic: &[SporadicChange], lexical: &[LexicalChange]) -> Self {
        let struck: BTreeSet<LexemeId> = sporadic.iter().map(|c| c.lexeme).collect();
        let late = lexical.iter().filter(|c| c.enters_late());
        let late: BTreeSet<LexemeId> = late.map(|c| c.new).collect();
        let regular = |i: &LexemeId| !struck.contains(i) && !late.contains(i);
        Self(ids.iter().map(regular).collect())
    }

    fn select(&self, stages: &[Vec<Vec<Unit>>]) -> Vec<Vec<Vec<Unit>>> {
        stages.iter().map(|s| select(s, &self.0)).collect()
    }
}

/// How the laws bear on one another, by the words that are evidence for it.
fn find_interactions(
    cat: &Catalogue,
    log: &[SoundChange],
    stages: &[Vec<Vec<Unit>>],
    ids: &[LexemeId],
    evidence: &Evidence,
    life: &lexical::Outcome,
    word: Frame<'_>,
) -> Vec<Interaction> {
    let laws: Vec<&[Rule]> = log.iter().map(|c| c.rules.as_slice()).collect();
    let mut found = interactions::find(
        &evidence.select(stages),
        &laws,
        &select(ids, &evidence.0),
        word,
        cat.sound_changes.max_interaction_examples,
    );
    // A new word is evidence only for laws after it entered.
    for i in &mut found {
        let epoch = log.get(i.earlier).map_or(0, |c| c.epoch);
        i.lexemes.retain(|l| life.alive(*l, epoch));
    }
    found.retain(|i| !i.lexemes.is_empty());
    found
}

/// The splits that the parent's allophonic rules and then the laws made.
/// `stages` holds the words before the first of them and after each.
fn follow_splits(
    spoken: &[AllophonicRule],
    log: &[SoundChange],
    stages: &[Vec<Vec<Unit>>],
    evidence: &Evidence,
    word: Frame<'_>,
) -> Vec<split::Parts> {
    let own = spoken.iter().map(|r| std::slice::from_ref(&r.rule));
    let laws = log.iter().map(|c| c.rules.as_slice());
    let changes: Vec<&[Rule]> = own.chain(laws).collect();
    let mut splits = split::follow(&changes, &evidence.select(stages), spoken.len(), word);
    // One of the parent's rules may show in none but the other words. It
    // acted on the forms all the same, so it is judged by them.
    let mut own = splits.iter().take(spoken.len());
    if own.any(|s| s.parts.is_empty()) {
        let by_all = split::follow(&changes, stages, spoken.len(), word);
        for (s, all) in splits.iter_mut().zip(by_all).take(spoken.len()) {
            if s.parts.is_empty() {
                *s = all;
            }
        }
    }
    splits
}

/// The daughter's phonemes: those of its words and its affixes.
fn inventory_of(state: &State<'_>) -> Inventory {
    let affixes: Vec<Segment> = state
        .exponents
        .iter()
        .zip(state.usual_forms())
        .filter(|(e, _)| e.live)
        .flat_map(|(_, usual)| {
            let shapes = std::iter::once(usual.first).chain(usual.second);
            shapes.flat_map(|u| form::segments(&u)).collect::<Vec<_>>()
        })
        .collect();
    Inventory::from_segments(state.phonemes().into_iter().chain(affixes))
}

/// Notes for each split when the sounds it made were lost again. `stages`
/// holds the words before the first of the parent's `spoken` rules, and after
/// each of those and of the laws.
fn note_lost(
    spoken: usize,
    (inherited, log): (&mut [InheritedAllophony], &mut [SoundChange]),
    inventory: &Inventory,
    stages: &[Vec<Vec<Unit>>],
) {
    // Change `k` (the parent's rules, then the laws) led to stage `k + 1`.
    let since = |k: usize| -> Vec<(Option<usize>, &Vec<Vec<Unit>>)> {
        let law = |s: usize| s.checked_sub(spoken).filter(|&n| n > 0);
        (0..).map(law).zip(stages).skip(k + 1).collect()
    };
    for (k, i) in inherited.iter_mut().enumerate() {
        for s in &mut i.splits {
            s.note_lost(inventory, &since(k));
        }
    }
    for (k, c) in log.iter_mut().enumerate() {
        for s in &mut c.splits {
            s.note_lost(inventory, &since(spoken + k));
        }
    }
}

/// What may come up on a branch that only its end shows to have lasted.
#[derive(Clone, Copy)]
struct Allowed {
    /// Stress by the weight of syllables.
    by_weight: bool,
    /// Vowel harmony where there was none.
    harmony: bool,
}

/// One run of a branch. `renewals` are the numbers that get new words.
fn run(
    seed: Seed,
    cat: &Catalogue,
    parent: &Language,
    branch: &Branch<'_>,
    allowed: Allowed,
    renewals: &Renewals,
) -> Evolved {
    let id = branch.id;
    let stream = |name: &str| Stream::new(seed, &format!("{id}/{name}"));
    let t = &cat.sound_changes.timing;
    let mut words = draw_words(seed, cat, parent, branch, renewals);
    let mut state = State::new(parent, &words.changes);
    let years = branch.start_bp.saturating_sub(branch.end_bp);
    let mut tone_rng = stream("phonology/tone-rules");
    let was = &parent.phonology.prosody;
    let mut prosody_changes =
        prosodic::leave_tone_rules(&cat.allophony.tone, was, years, &mut tone_rng);
    for c in &prosody_changes {
        if let ProsodyChange::ToneRuleFrozen { rule } = c {
            state.freeze_tones(rule.rule);
        }
    }

    // Sound change acts on how words are said: the branch begins with the
    // parent's allophones in its forms.
    let survivors: BTreeSet<LexemeId> = words.life.survivors().collect();
    let keep: Vec<bool> = state.ids.iter().map(|i| survivors.contains(i)).collect();
    let (spoken, stages) = phonemicize::speak(parent, &mut state, &keep);
    let mut events = run_epochs(
        seed, cat, parent, branch, &mut state, &mut words, &survivors,
    );
    if allowed.harmony {
        let mut rng = stream("phonology/harmony");
        bring_harmony(
            cat,
            parent,
            branch,
            &mut state,
            &mut events,
            &keep,
            &mut rng,
        );
    }
    let Events {
        laws: mut log,
        stages: law_stages,
        sporadic: sporadic_changes,
        grammar: mut grammar_changes,
    } = events;

    // From here on only the words that survive count: the forms the
    // daughter's phonology is analysed from.
    state.keep(&keep);
    let mut stages: Vec<Vec<Vec<Unit>>> = stages.iter().map(|s| select(s, &keep)).collect();
    let law_stages: Vec<Vec<Vec<Unit>>> = law_stages.iter().map(|s| select(s, &keep)).collect();
    let ids = state.ids.clone();
    // A word without stress is stressed before its sounds
    // are analysed, since stress may be what makes a sound predictable.
    let restressed_by = state.restress();
    let mut stress_changes = Vec::new();
    let stressed_by = shift_stress(
        cat,
        &mut state,
        (years, allowed.by_weight),
        &mut stream("phonology/stress"),
        &mut stress_changes,
    );

    let word = parent.phonology.word_frame();
    let (secondary, rhythm_change) = prosodic::follow_rhythm(
        &cat.phonology.prosody.rhythm,
        parent.phonology.prosody.secondary,
        &stress_places(&state.lexemes),
        years,
        &mut stream("phonology/rhythm"),
    );
    prosody_changes.extend(rhythm_change);
    let toned = Prosody {
        stress: stressed_by,
        ..was.with_tones(&state.tones())
    };
    prosody_changes.extend(prosodic::follow_tones(&was.tones, &toned.tones, &log));
    // A language that lost its tones may have come to stress its words for it.
    prosody_changes.extend(stress_changes);
    let tone_rules = prosodic::follow_tone_rules(
        &cat.allophony,
        (was, &toned.tones),
        &state
            .lexemes
            .iter()
            .map(|l| form::tones(l))
            .collect::<Vec<_>>(),
        years,
        &mut prosody_changes,
        &mut tone_rng,
    );
    let evidence = Evidence::of(&ids, &sporadic_changes, &words.changes);
    let interactions =
        find_interactions(cat, &log, &law_stages, &ids, &evidence, &words.life, word);
    stages.extend(law_stages.iter().skip(1).cloned());
    let splits = follow_splits(&spoken, &log, &stages, &evidence, word);
    let Settled {
        from_parent: mut allophony,
        from_laws,
        mut inherited,
    } = phonemicize::settle(
        &spoken,
        &mut log,
        splits,
        &stages,
        &mut state,
        (word, word.with_rhythm(secondary)),
    );
    let all_stages = stages;
    let causes = trace_causes(&spoken, &inherited, &log, &all_stages, &ids, word);
    // The vowel shifts are those of the parent's own words.
    let from_parent: Vec<bool> = ids
        .iter()
        .map(|i| !words.life.born.contains_key(i))
        .collect();
    let stages: Vec<Vec<Vec<Unit>>> = law_stages.iter().map(|s| select(s, &from_parent)).collect();

    let inventory = inventory_of(&state);
    note_lost(
        spoken.len(),
        (&mut inherited, &mut log),
        &inventory,
        &all_stages,
    );
    let (phonotactics, prosody) = rebuild_phonology(
        cat,
        parent,
        &state,
        &inventory,
        (&toned, secondary, tone_rules),
    );

    let (mut lexicon, alignments, conversions) = inherit(
        cat,
        parent,
        &state,
        &words.life,
        &words.changes,
        (&phonotactics, &prosody),
    );
    lexicon.kinship = kinship::follow(&parent.lexicon.kinship, &words.kinship);
    let harmony = state.lasting_harmony();
    if let Some(was) = parent.phonology.harmony.as_ref()
        && state.is_harmonic()
        && harmony.is_none()
    {
        let after = harmonic::hidden_after(was, &law_stages, &state.classes());
        let event = GrammarEvent::HarmonyLost { after };
        state.enact(&event);
        let epoch = branch.epochs(t.epoch_years);
        grammar_changes.push(GrammarChange {
            epoch,
            date_bp: branch.epoch_start(epoch, t.epoch_years),
            cause: Cause::Erosion,
            neighbour: None,
            event,
            examples: Vec::new(),
        });
    }
    let grammar = state.grammar(&phonotactics, &prosody);

    // The parent's allophony acts on the forms the laws left, which the
    // daughter's own allophonic laws give back from its phonemic forms.
    let surfaced: Vec<Word> = lexicon
        .lexemes
        .iter()
        .map(|l| allophony::surface(&from_laws, &phonotactics, &prosody, &l.form))
        .collect();
    allophony.extend(from_laws);
    allophony.extend(phonemicize::unspoken(
        cat,
        parent,
        &spoken,
        &inventory,
        word_frame(&phonotactics, &prosody),
        &surfaced.iter().collect::<Vec<_>>(),
    ));
    let numerals = numerals::follow(
        &cat.lexicon,
        (&parent.numerals, &parent.lexicon),
        &words.numerals,
        &lexicon,
    );
    let sounds = Sounds {
        inventory,
        phonotactics,
        prosody,
        harmony,
        allophony,
    };
    let words_now: Vec<&Word> = lexicon.lexemes.iter().map(|l| &l.form).collect();
    let mut language = Language {
        phonology: sounds.measured(
            &cat.phonology.vowel_space,
            &words_now,
            &mut stream("phonology/vowel-space"),
        ),
        lexicon,
        grammar,
        // It is worked out below, from the words.
        formation: WordFormation::default(),
        numerals,
    };
    let vowel_shifts = shifts::follow(cat, parent, &language, &stages);
    let mut history = History {
        start_bp: branch.start_bp,
        end_bp: branch.end_bp,
        epoch_years: t.epoch_years,
        sound_changes: log,
        interactions,
        sporadic_changes,
        vowel_shifts,
        inherited,
        restressed_by,
        prosody_changes,
        grammar_changes,
        lexical_changes: words.changes,
        lexical_losses: words.losses,
        conversions,
        formation_changes: Vec::new(),
        numeral_changes: words.numerals,
        kinship_changes: words.kinship,
    };
    history.formation_changes =
        derivational::draw(cat, parent, &history, &language, &mut stream("formation"));
    language.formation = derivational::follow(cat, parent, &history, &language);
    if let Some(event) = grammatical::outlived(&language) {
        event.enact_on(&mut language.grammar.syntax);
        let epoch = branch.epochs(t.epoch_years);
        history.grammar_changes.push(GrammarChange {
            epoch,
            date_bp: branch.epoch_start(epoch, t.epoch_years),
            cause: Cause::Forms,
            neighbour: None,
            event,
            examples: Vec::new(),
        });
    }
    note_missed(
        &mut history.lexical_changes,
        &history.sound_changes,
        branch.earlier,
        parent.phonology.word_frame(),
    );
    let epochs = branch.epochs(t.epoch_years);
    let stages = epoch_stages(epochs, &ids, &law_stages, &history);
    Evolved {
        language,
        history,
        alignments,
        causes,
        stages,
    }
}

/// What changed each sound of the words: the parent's allophones that became
/// phonemes, the laws and the sporadic changes. `stages` holds the words
/// before the first of them and after each. Changes whose results are still
/// allophones made none of the daughter's phonemes and are left out.
fn trace_causes(
    spoken: &[AllophonicRule],
    inherited: &[InheritedAllophony],
    log: &[SoundChange],
    stages: &[Vec<Vec<Unit>>],
    ids: &[LexemeId],
    word: Frame<'_>,
) -> Causes {
    let allophones = |splits: &[Split]| {
        let still = splits.iter().filter(|s| s.is_allophonic());
        still.flat_map(|s| &s.sounds).map(|p| p.to).collect()
    };
    let own = spoken.iter().map(|r| {
        let at = inherited.iter().position(|i| i.rule == r.rule);
        let splits = at.map_or(&[][..], |k| &inherited[k].splits);
        causes::Step {
            rules: std::slice::from_ref(&r.rule),
            cause: at
                .filter(|&k| !inherited[k].is_allophonic())
                .map(causes::Cause::Inherited),
            allophones: allophones(splits),
        }
    });
    let laws = log.iter().enumerate().map(|(law, c)| causes::Step {
        rules: &c.rules,
        cause: (!c.is_allophonic()).then_some(causes::Cause::Law { law, rule: 0 }),
        allophones: allophones(&c.splits),
    });
    let steps: Vec<causes::Step<'_>> = own.chain(laws).collect();
    causes::trace(&steps, stages, ids, word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laws_come_in_proportion_to_the_years() {
        let timing = Timing {
            epoch_years: 500,
            laws_per_epoch_min: 1,
            laws_per_epoch_max: 3,
        };
        let mut rng = Stream::new(Seed(1), "laws");
        let mut laws_in = |years, last, none_yet| -> u32 {
            let epoch = Epoch {
                number: 1,
                date_bp: 2000,
                years,
                last,
                alive: &[],
                neighbours: &[],
            };
            let one = |_| number_of_laws(&timing, &epoch, none_yet, &mut rng);
            (0..10_000).map(one).sum()
        };
        for (years, want) in [(500, 20_000), (300, 12_000), (100, 4_000)] {
            let n = laws_in(years, true, false);
            assert!(n.abs_diff(want) < 400, "{years} years: {n}");
        }
        // Each of these branches has one at least.
        assert!(laws_in(100, true, true) >= 10_000);
        assert!(laws_in(100, false, true) < 10_000);
    }

    #[test]
    fn rare_sounds_are_a_load_of_their_own() {
        let load = |load, sounds: &str| {
            let sounds = crate::phonology::ipa::parse_segments(sounds).expect("parses");
            load_of(load, &sounds.into_iter().collect(), &[])
        };
        assert_eq!(load(Load::FrontRoundedVowels, "aiuyyːøɯ"), 3);
        assert_eq!(load(Load::BackUnroundedVowels, "aɑiuɯɯːɤʌy"), 4);
        assert_eq!(load(Load::DentalFricatives, "θðszt"), 2);
        // [β] and [v] are not what [ɸ] is taken for.
        assert_eq!(load(Load::BilabialFricative, "fβvp"), 0);
        assert_eq!(load(Load::BilabialFricative, "ɸv"), 1);
        assert_eq!(load(Load::BilabialFricative, "ɸf"), 2);
        assert_eq!(load(Load::LabiodentalFricative, "fvɸ"), 1);
        assert_eq!(load(Load::LabiodentalFricative, "vɸ"), 0);
    }

    #[test]
    fn one_closed_syllable_is_a_load() {
        let load = |words: &[&str]| {
            let units = |w: &&str| form::units_of(&w.parse().expect("word parses"), 0);
            let words: Vec<Vec<Unit>> = words.iter().map(units).collect();
            let words: Vec<&Vec<Unit>> = words.iter().collect();
            load_of(Load::ClosedSyllables, &BTreeSet::new(), &words)
        };
        assert_eq!(load(&["ta.ki", "a.o", "mu"]), 0);
        for closed in ["tak", "tan.ta", "tra"] {
            assert_eq!(load(&["ta.ki", closed]), 1, "{closed}");
        }
    }

    #[test]
    fn the_epochs_cover_the_branch_exactly() {
        let (used, none) = (BTreeSet::new(), BTreeSet::new());
        for (start_bp, end_bp) in [(3000, 2400), (3000, 2000), (700, 0), (400, 0)] {
            let b = Branch {
                id: "a",
                start_bp,
                end_bp,
                used: &used,
                earlier: &[],
                first_lexeme_id: 0,
                contacts: &[],
                empire: None,
                met: &none,
                left: &BTreeMap::new(),
            };
            let lengths: Vec<u32> = (1..=b.epochs(500))
                .map(|e| b.epoch_length(e, 500))
                .collect();
            assert_eq!(lengths.iter().sum::<u32>(), start_bp - end_bp);
            assert!(lengths.iter().all(|&y| (1..=500).contains(&y)));
        }
    }
}
