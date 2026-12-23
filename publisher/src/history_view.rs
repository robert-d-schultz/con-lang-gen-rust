//! The view of one branch's history: its sound laws in the order they
//! applied, sample derivations, and a summary of what changed. Every
//! fact comes from the daughter node's change log; nothing is re-derived.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::history::{History, Split, SplitOutcome, Successor, VowelShift};
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::catalogue::ConceptId;
use conlang_engine::phonology::catalogue::{Complexity, StressRule};
use conlang_engine::phonology::word::Word;
use conlang_engine::record::{FamilyRecord, Language};
use serde::Serialize;

use crate::grammar_view::{self, GrammarItem};
use crate::vowel_chart::{self, VowelCharts};

/// How many examples a law shows.
const LAW_EXAMPLES: usize = 3;
/// How many words are traced through every law.
const DERIVATIONS: usize = 8;

/// One form in a derivation, and the law that produced it.
#[derive(Debug, Serialize)]
pub struct Step {
    pub form: String,
    /// The law that produced this form; `None` for the starting form.
    pub law: Option<usize>,
    /// Whether this is the daughter's own form, which carries no asterisk.
    /// It is in brackets when the law made an allophone, which the
    /// daughter's phonemic form does not show.
    pub attested: bool,
}

/// A word's forms through some laws, with its gloss.
#[derive(Debug, Serialize)]
pub struct Derivation {
    pub gloss: String,
    pub steps: Vec<Step>,
}

#[derive(Debug, Serialize)]
pub struct LawView {
    /// Its place in the chronology, from 1.
    pub number: usize,
    pub name: String,
    pub kind: String,
    pub rules: Vec<String>,
    pub epoch: u32,
    /// The epoch's span, as "1600–1100".
    pub dates: String,
    /// How many words of the lexicon it changed.
    pub count: usize,
    pub examples: Vec<Derivation>,
    /// For a law that made new sounds only in some surroundings, what
    /// became of them.
    pub split: Option<SplitView>,
}

/// What became of new sounds made in some surroundings.
#[derive(Debug, Serialize)]
pub struct SplitView {
    /// `allophonic`, `phonemic` or `lost`.
    pub status: String,
    /// The new sounds and their sources, in IPA.
    pub to: Vec<String>,
    pub from: Vec<String>,
    /// The law that made them unpredictable or changed them again.
    pub after: Option<usize>,
    pub after_name: Option<String>,
    /// Of sounds that became phonemes, those the daughter still has, and
    /// the others by the law that removed them.
    pub kept: Vec<String>,
    pub removed: Vec<RemovalView>,
}

/// Sounds that became phonemes and were then removed.
#[derive(Debug, Serialize)]
pub struct RemovalView {
    /// The law that removed them, when one did.
    pub law: Option<usize>,
    pub law_name: Option<String>,
    pub sounds: Vec<String>,
}

/// One of the parent's allophonic rules, and what became of its sounds.
#[derive(Debug, Serialize)]
pub struct InheritedView {
    pub name: String,
    pub split: SplitView,
}

/// An affix whose form changed.
#[derive(Debug, Serialize)]
pub struct AffixChange {
    pub category: String,
    pub value: String,
    pub before: String,
    pub after: String,
}

/// A core-vocabulary word that was replaced on a branch.
#[derive(Debug, Serialize)]
pub struct Replacement {
    pub gloss: String,
    /// The parent's word and the daughter's, phonemic.
    pub before: String,
    pub after: String,
    /// For a word extended from a related concept, that concept's gloss;
    /// `None` for a new word.
    pub extended_from: Option<String>,
    /// For a loanword, the lender's name.
    pub borrowed_from: Option<String>,
    /// The start of the epoch it happened in, in years before the present.
    pub date_bp: u32,
    pub epoch_end_bp: u32,
}

/// A word borrowed on a branch.
#[derive(Debug, Serialize)]
pub struct Loan {
    pub gloss: String,
    /// The lender's word at the time, phonemic.
    pub model: String,
    /// As the borrowers first said it.
    pub adapted: String,
    /// As the daughter has it; `None` if it was lost again.
    pub now: Option<String>,
    /// The parent's word that it replaced.
    pub replaced: String,
}

/// What became of a parent's vocabulary on a branch.
#[derive(Debug, Serialize)]
pub struct VocabularyView {
    /// Concepts whose word was replaced, counting every replacement.
    pub changes: usize,
    pub new_words: usize,
    pub extensions: usize,
    pub loans: Vec<Loan>,
    /// The lender's name and node id, if there are loans.
    pub lender: Option<(String, String)>,
    /// The parent's words that the daughter no longer has.
    pub lost: usize,
    /// Swadesh concepts the daughter expresses with the parent's word, out
    /// of those the parent has a word for.
    pub core_kept: usize,
    pub core_of: usize,
    /// The core concepts whose word changed, in the parent's lexicon order.
    pub core: Vec<Replacement>,
}

#[derive(Debug, Serialize)]
pub struct HistoryView {
    pub start_bp: u32,
    pub end_bp: u32,
    /// The years between the parent and the daughter.
    pub span_years: u32,
    pub epoch_years: u32,
    pub epochs: u32,
    pub laws: Vec<LawView>,
    pub derivations: Vec<Derivation>,
    /// The parent's vowels with arrows for the laws that moved them, but
    /// not for changes that are still allophonic.
    pub shift_chart: VowelCharts,
    /// Whether any arrow is dashed.
    pub dashed_shifts: bool,
    /// Whether vowel changes that are still allophonic were left out.
    pub hidden_shifts: bool,
    pub inherited: Vec<InheritedView>,
    pub phonemes_lost: Vec<String>,
    pub phonemes_gained: Vec<String>,
    /// The stress patterns before and after, as adjectives ("penultimate").
    pub stress_before: String,
    pub stress_after: String,
    pub complexity_before: String,
    pub complexity_after: String,
    /// The changes of the grammar, in order.
    pub grammar: Vec<GrammarItem>,
    pub affix_changes: Vec<AffixChange>,
}

fn gloss_of(record: &FamilyRecord, lang: &Language, id: LexemeId) -> String {
    lang.lexicon
        .get(id)
        .map(|l| {
            l.concepts
                .iter()
                .filter_map(|c| record.concepts.get(c).map(|i| i.gloss.clone()))
                .collect::<Vec<_>>()
                .join("; ")
        })
        .unwrap_or_default()
}

/// The stress pattern as an adjective for "stress".
pub fn stress_adjective(rule: Option<StressRule>) -> &'static str {
    match rule {
        None => "no",
        Some(StressRule::Initial) => "initial",
        Some(StressRule::Second) => "second-syllable",
        Some(StressRule::Penultimate) => "penultimate",
        Some(StressRule::Final) => "final",
        Some(StressRule::Antepenultimate) => "antepenultimate",
        Some(StressRule::WeightSensitive) => "weight-sensitive",
        Some(StressRule::Lexical) => "lexical",
    }
}

/// The WALS syllable-structure class, as in "moderately complex".
pub const fn complexity_label(c: Complexity) -> &'static str {
    match c {
        Complexity::Simple => "simple",
        Complexity::Moderate => "moderately complex",
        Complexity::Complex => "complex",
    }
}

/// The daughter's own form of a word, given the laws' output for it:
/// phonemic if that is what the laws left, else in brackets, with the
/// laws' sounds in the daughter's syllables.
fn own_form(form: &Word, output: &Word) -> String {
    let sounds = output.segments();
    if form.segments() == sounds {
        return form.to_string();
    }
    let mut said = form.clone();
    let slots = said.syllables.iter_mut().flat_map(|s| {
        s.onset
            .iter_mut()
            .chain(std::iter::once(&mut s.nucleus))
            .chain(s.coda.iter_mut())
    });
    for (slot, sound) in slots.zip(sounds) {
        *slot = sound;
    }
    format!("[{said}]")
}

/// Builds the view of the history that turned `parent` into `daughter`.
#[must_use]
pub fn build(
    record: &FamilyRecord,
    parent: &Language,
    daughter: &Language,
    history: &History,
) -> HistoryView {
    let changes = &history.sound_changes;
    // The last law to change each lexeme: its form after that law is the
    // daughter's, if the daughter still has the word.
    let mut last: BTreeMap<LexemeId, usize> = BTreeMap::new();
    for (k, c) in changes.iter().enumerate() {
        for a in &c.affected {
            last.insert(a.lexeme, k);
        }
    }
    let own = |id: LexemeId, k: usize, output: &Word| -> Option<String> {
        let is_last = last.get(&id) == Some(&k);
        let lexeme = daughter.lexicon.get(id).filter(|_| is_last)?;
        Some(own_form(&lexeme.form, output))
    };
    // The steps of one word through some laws, in order.
    let derive = |id: LexemeId, laws: &[usize]| -> Derivation {
        let mut steps: Vec<Step> = Vec::new();
        for &k in laws {
            let Some(a) = changes
                .get(k)
                .and_then(|c| c.affected.iter().find(|a| a.lexeme == id))
            else {
                continue;
            };
            if steps.is_empty() {
                steps.push(Step {
                    form: a.before.to_string(),
                    law: None,
                    attested: false,
                });
            }
            let own = own(id, k, &a.after);
            steps.push(Step {
                attested: own.is_some(),
                form: own.unwrap_or_else(|| a.after.to_string()),
                law: Some(k + 1),
            });
        }
        // A word that entered the branch has no gloss in the parent, and
        // one that was replaced again before the branch ended none in the
        // daughter either: it is glossed by the concepts it was coined for.
        let mut gloss = gloss_of(record, parent, id);
        if gloss.is_empty() {
            gloss = gloss_of(record, daughter, id);
        }
        if gloss.is_empty() {
            gloss = history
                .lexical_changes
                .iter()
                .filter(|c| c.new == id && c.successor.source().is_some())
                .filter_map(|c| record.concepts.get(&c.concept).map(|i| i.gloss.clone()))
                .collect::<Vec<_>>()
                .join("; ");
        }
        Derivation { gloss, steps }
    };

    let epoch_years = history.epoch_years;
    let laws = changes
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let end = c.date_bp.saturating_sub(epoch_years).max(history.end_bp);
            LawView {
                number: k + 1,
                name: c.name.clone(),
                kind: c.kind.label().to_owned(),
                rules: c.rules.iter().map(ToString::to_string).collect(),
                epoch: c.epoch,
                dates: format!("{}–{}", c.date_bp, end),
                count: c.affected.len(),
                examples: c
                    .affected
                    .iter()
                    .take(LAW_EXAMPLES)
                    .map(|a| derive(a.lexeme, &[k]))
                    .collect(),
                split: c.split.as_ref().map(|s| split_view(s, history)),
            }
        })
        .collect();

    // The words that went through the most laws, in lexicon order on ties.
    let mut count: BTreeMap<LexemeId, usize> = BTreeMap::new();
    for c in changes {
        for a in &c.affected {
            *count.entry(a.lexeme).or_default() += 1;
        }
    }
    let mut order: Vec<(usize, LexemeId)> = parent
        .lexicon
        .lexemes
        .iter()
        .enumerate()
        .filter(|(_, l)| count.get(&l.id).copied().unwrap_or(0) >= 2)
        .map(|(i, l)| (i, l.id))
        .collect();
    order.sort_by_key(|(i, id)| (std::cmp::Reverse(count.get(id).copied().unwrap_or(0)), *i));
    let all: Vec<usize> = (0..changes.len()).collect();
    let derivations = order
        .iter()
        .take(DERIVATIONS)
        .map(|(_, id)| derive(*id, &all))
        .collect();

    let before: BTreeSet<String> = parent
        .phonology
        .inventory
        .all()
        .map(|s| s.to_string())
        .collect();
    let after: BTreeSet<String> = daughter
        .phonology
        .inventory
        .all()
        .map(|s| s.to_string())
        .collect();
    let in_order = |lang: &Language, keep: &dyn Fn(&String) -> bool| -> Vec<String> {
        lang.phonology
            .inventory
            .all()
            .map(|s| s.to_string())
            .filter(|s| keep(s))
            .collect()
    };

    let affix_changes = parent
        .grammar
        .morphology
        .exponents
        .iter()
        // The same marker in the daughter, if it is still in use as it was.
        .filter_map(|a| {
            let mut now = daughter.grammar.morphology.exponents.iter();
            let same = now.find(|b| {
                (&a.categories, &a.grams, a.placement, &a.source)
                    == (&b.categories, &b.grams, b.placement, &b.source)
            });
            same.map(|b| (a, b))
        })
        .filter(|(a, b)| a.form != b.form)
        .map(|(a, b)| {
            let show = |m: &conlang_engine::phonology::word::Morph| {
                if m.0.is_empty() {
                    "∅".to_owned()
                } else {
                    m.to_string()
                }
            };
            AffixChange {
                category: a
                    .categories
                    .iter()
                    .map(|c| c.label())
                    .collect::<Vec<_>>()
                    .join(" + "),
                value: a
                    .grams
                    .iter()
                    .map(|g| g.0.as_str())
                    .collect::<Vec<_>>()
                    .join("."),
                before: show(&a.form),
                after: show(&b.form),
            }
        })
        .collect();

    // Changes that are still allophonic are no shifts of the phonemes:
    // the daughter's own chart shows them.
    let shifts: Vec<&VowelShift> = history
        .vowel_shifts
        .iter()
        .filter(|s| {
            changes
                .get(s.law.wrapping_sub(1))
                .and_then(|c| c.split.as_ref())
                .is_none_or(|sp| sp.outcome != SplitOutcome::Allophonic)
        })
        .collect();
    let shift_chart = vowel_chart::shift_chart(parent, &shifts);

    HistoryView {
        start_bp: history.start_bp,
        end_bp: history.end_bp,
        span_years: history.start_bp.saturating_sub(history.end_bp),
        epoch_years,
        epochs: history
            .start_bp
            .saturating_sub(history.end_bp)
            .div_ceil(epoch_years.max(1)),
        laws,
        derivations,
        dashed_shifts: shift_chart.arrows.iter().any(|a| a.dashed),
        hidden_shifts: shifts.len() < history.vowel_shifts.len(),
        shift_chart,
        inherited: history
            .inherited
            .iter()
            .map(|i| InheritedView {
                name: i.name.clone(),
                split: split_view(&i.split, history),
            })
            .collect(),
        phonemes_lost: in_order(parent, &|s| !after.contains(s)),
        phonemes_gained: in_order(daughter, &|s| !before.contains(s)),
        stress_before: stress_adjective(parent.phonology.prosody.stress).to_owned(),
        stress_after: stress_adjective(daughter.phonology.prosody.stress).to_owned(),
        complexity_before: complexity_label(parent.phonology.phonotactics.complexity).to_owned(),
        complexity_after: complexity_label(daughter.phonology.phonotactics.complexity).to_owned(),
        grammar: grammar_view::build(record, parent, history),
        affix_changes,
    }
}

/// The parent's form of each lexeme, for the daughter's lexicon.
#[must_use]
pub fn etyma(parent: &Language) -> BTreeMap<u32, Word> {
    parent
        .lexicon
        .lexemes
        .iter()
        .map(|l| (l.id.0, l.form.clone()))
        .collect()
}

fn split_view(s: &Split, history: &History) -> SplitView {
    let (status, after) = match s.outcome {
        SplitOutcome::Allophonic => ("allophonic", None),
        SplitOutcome::Phonemic { after } => ("phonemic", after),
        SplitOutcome::Lost { after } => ("lost", after),
    };
    let law_name = |law: Option<usize>| {
        law.and_then(|n| history.sound_changes.get(n.wrapping_sub(1)))
            .map(|c| c.name.clone())
    };
    let mut removed: BTreeMap<Option<usize>, Vec<String>> = BTreeMap::new();
    for l in &s.lost {
        removed
            .entry(l.after)
            .or_default()
            .push(l.sound.to_string());
    }
    SplitView {
        status: status.to_owned(),
        to: s.sounds.iter().map(|p| p.to.to_string()).collect(),
        // A sound still allophonic may come from a sound that is itself an
        // allophone ([yː] of [y] of /u/): name the phoneme behind it.
        from: s
            .sounds
            .iter()
            .map(|p| {
                if s.outcome == SplitOutcome::Allophonic {
                    history
                        .phonemic(&[p.from])
                        .iter()
                        .map(ToString::to_string)
                        .collect()
                } else {
                    p.from.to_string()
                }
            })
            .collect(),
        after,
        after_name: law_name(after),
        kept: s
            .sounds
            .iter()
            .filter(|p| !s.lost.iter().any(|l| l.sound == p.to))
            .map(|p| p.to.to_string())
            .collect(),
        removed: removed
            .into_iter()
            .map(|(law, sounds)| RemovalView {
                law,
                law_name: law_name(law),
                sounds,
            })
            .collect(),
    }
}

/// The lexeme a language uses for a concept.
fn word_for<'a>(lang: &'a Language, c: &ConceptId) -> Option<&'a conlang_engine::lexicon::Lexeme> {
    lang.lexicon.lexemes.iter().find(|l| l.concepts.contains(c))
}

/// What became of the parent's vocabulary on the branch to `daughter`.
#[must_use]
pub fn vocabulary(
    record: &FamilyRecord,
    parent: &Language,
    daughter: &Language,
    history: &History,
    name_of: &dyn Fn(&str) -> String,
) -> VocabularyView {
    let changes = &history.lexical_changes;
    let mut core = Vec::new();
    let mut core_of = 0;
    let mut core_kept = 0;
    for l in &parent.lexicon.lexemes {
        for c in &l.concepts {
            if !record.concepts.get(c).is_some_and(|i| i.swadesh) {
                continue;
            }
            core_of += 1;
            let Some(now) = word_for(daughter, c) else {
                continue;
            };
            if now.id == l.id {
                core_kept += 1;
                continue;
            }
            let Some(last) = changes.iter().rev().find(|x| x.concept == *c) else {
                continue;
            };
            core.push(Replacement {
                gloss: record
                    .concepts
                    .get(c)
                    .map(|i| i.gloss.clone())
                    .unwrap_or_default(),
                before: l.form.to_string(),
                after: now.form.to_string(),
                extended_from: match &last.successor {
                    Successor::Extension { from } => Some(
                        record
                            .concepts
                            .get(from)
                            .map_or_else(|| from.0.clone(), |i| i.gloss.clone()),
                    ),
                    Successor::NewWord { .. } | Successor::Loan { .. } => None,
                },
                borrowed_from: match &last.successor {
                    Successor::Loan { from, .. } => Some(name_of(from)),
                    _ => None,
                },
                date_bp: last.date_bp,
                epoch_end_bp: last
                    .date_bp
                    .saturating_sub(history.epoch_years)
                    .max(history.end_bp),
            });
        }
    }
    let mut lender = None;
    let loans = changes
        .iter()
        .filter_map(|c| {
            let Successor::Loan {
                source,
                from,
                model,
                ..
            } = &c.successor
            else {
                return None;
            };
            lender = Some((name_of(from), from.clone()));
            let form = |l: &Language, id| l.lexicon.get(id).map(|l| l.form.to_string());
            Some(Loan {
                gloss: record
                    .concepts
                    .get(&c.concept)
                    .map(|i| i.gloss.clone())
                    .unwrap_or_default(),
                model: model.to_string(),
                adapted: source.to_string(),
                now: form(daughter, c.new),
                replaced: form(parent, c.old).unwrap_or_default(),
            })
        })
        .collect();
    VocabularyView {
        loans,
        lender,
        changes: changes.len(),
        new_words: changes
            .iter()
            .filter(|c| matches!(c.successor, Successor::NewWord { .. }))
            .count(),
        extensions: changes
            .iter()
            .filter(|c| matches!(c.successor, Successor::Extension { .. }))
            .count(),
        lost: parent
            .lexicon
            .lexemes
            .iter()
            .filter(|l| daughter.lexicon.get(l.id).is_none())
            .count(),
        core_kept,
        core_of,
        core,
    }
}

/// How many words were borrowed on a branch.
#[must_use]
pub fn loan_count(history: &History) -> usize {
    let changes = history.lexical_changes.iter();
    changes
        .filter(|c| matches!(c.successor, Successor::Loan { .. }))
        .count()
}
