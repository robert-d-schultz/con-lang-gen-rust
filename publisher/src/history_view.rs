//! The view of one branch's history: its sound laws in the order they
//! applied, sample derivations, and a summary of what changed. Every
//! fact comes from the daughter node's change log; nothing is re-derived.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::terms::INCLUSIVE;
use conlang_engine::history::{
    History, LexicalChange, ProsodyChange, Split, SplitOutcome, SporadicKind, Successor,
};
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::catalogue::{ConceptId, PartOfSpeech};
use conlang_engine::phonology::catalogue::StressRule;
use conlang_engine::phonology::word::{Tone, Word};
use conlang_engine::record::{ConceptInfo, FamilyRecord, Language, LanguageNode};
use conlang_engine::scholarship::LawRef;
use serde::Serialize;

use crate::dates;
use crate::formation_view::made_of;
use crate::grammar_view::{self, GrammarItem};
use crate::inflection_view;
use crate::notation::{self, Tense};
use crate::outcome_view::{Outcomes, outcomes, telling};
use crate::phonology_view::rhythm_text;
use crate::settlement_view::{self, Strangers};
use crate::shared::{WordView, complexity_label, exponent_form, gloss_of, share};
use crate::shared::{law_label, period_end};
use crate::vowel_chart::{self, Panel};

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
    /// Whether a sporadic change produced it, not a law.
    pub sporadic: bool,
    /// Whether this is the daughter's own form, which carries no asterisk.
    /// It is in brackets when the law made an allophone, which the
    /// daughter's phonemic form does not show.
    pub attested: bool,
}

/// A word's forms through some laws, with its gloss.
#[derive(Debug, Serialize)]
pub struct Derivation {
    pub lexeme: LexemeId,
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
    /// The epoch's span, as "400–900 CE".
    pub dates: String,
    /// The neighbour whose language had had it not long before.
    pub neighbour: Option<String>,
    /// How many words of the lexicon it changed.
    pub count: usize,
    /// The sounds it changed, and into what.
    pub outcomes: Outcomes,
    pub examples: Vec<Derivation>,
    /// For a law that made new sounds only in some surroundings, what
    /// became of them.
    pub splits: Vec<SplitView>,
}

/// The words that changed sporadically in one way.
#[derive(Debug, Serialize)]
pub struct SporadicView {
    /// `dissimilation`, `exchange`, `haplology` or `anaptyxis`.
    pub kind: String,
    pub words: Vec<Derivation>,
}

/// A change of a word: a law or a sporadic change, by its epoch and its
/// place in the log. The sporadic changes of an epoch come after its laws.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    epoch: u32,
    sporadic: bool,
    index: usize,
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

/// One of the parent's allophonic rules, and what became of its sounds, or
/// of some of them.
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
    /// Its shapes, each with a hyphen on the side of the stem.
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
    /// What the new word was made of.
    pub made_of: Option<String>,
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
    /// As the daughter has it.
    pub now: String,
    /// The parent's word that it replaced, unless that was newer or there
    /// was none.
    pub replaced: Option<String>,
}

/// A borrowed word that a sound law would have changed, had it been in the
/// language in time.
#[derive(Debug, Serialize)]
pub struct Witness {
    pub gloss: String,
    /// As it was first said.
    pub form: String,
    /// The label of the law in the text, and its name.
    pub label: String,
    pub law: String,
    /// The language whose law it is, if that is not the borrower's own.
    pub branch: Option<String>,
}

/// The words taken from one lender at one time.
#[derive(Debug, Serialize)]
pub struct Layer {
    pub lender: String,
    /// Whether the lender's language is of another family.
    pub outside: bool,
    /// The period in which they were borrowed; it ends at 0 in the present.
    pub date_bp: u32,
    pub end_bp: u32,
    /// Whether it came as the branch began.
    pub first: bool,
    pub loans: Vec<Loan>,
    /// What shows that they came late.
    pub witness: Option<Witness>,
}

/// A word for something new to the speakers.
#[derive(Debug, Serialize)]
pub struct Learned {
    pub gloss: String,
    pub form: String,
    pub extended_from: Option<String>,
    pub borrowed_from: Option<String>,
    pub made_of: Option<String>,
}

/// A word that is another part of speech than it was.
#[derive(Debug, Serialize)]
pub struct Converted {
    pub from: &'static str,
    /// Its form in the parent, and what it meant as that.
    pub was: String,
    pub meant: Vec<String>,
    pub to: &'static str,
    /// Its form in the daughter, and what it means there.
    pub is: String,
    pub means: Vec<String>,
}

/// A word of the daughter that took on a related meaning.
#[derive(Debug, Serialize)]
pub struct Moved {
    pub form: String,
    pub from: String,
    pub to: String,
}

/// What became of a parent's vocabulary on a branch.
#[derive(Debug, Serialize)]
pub struct VocabularyView {
    /// How many concepts the parent has a word for, and how many words.
    pub concepts: usize,
    pub words: usize,
    /// Concepts whose word is not the parent's. A word that came and went on
    /// the branch left no trace and is counted nowhere.
    pub changes: usize,
    pub new_words: usize,
    /// Those who may have been the source of some of them, and new words
    /// for things that one learns from the people of a land.
    pub strangers: Option<Strangers>,
    pub local: Vec<WordView>,
    /// Words made of the language's own.
    pub coined: usize,
    pub extensions: usize,
    /// Some words that moved to a related meaning outside the core
    /// vocabulary, which has a table.
    pub moved: Vec<Moved>,
    pub converted: Vec<Converted>,
    pub borrowed: usize,
    /// The words borrowed, by lender and date, with those for new concepts.
    pub layers: Vec<Layer>,
    /// Words for things that the parent's speakers had not known.
    pub learned: Vec<Learned>,
    /// Words that were forgotten, for things not found in the new land.
    pub forgotten: Vec<WordView>,
    /// The third demonstrative, if the daughter gained or lost it.
    pub distance: Option<&'static str>,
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
    /// How many words the parent has, of which the laws changed some.
    pub words: usize,
    pub start_bp: u32,
    pub end_bp: u32,
    /// The years between the parent and the daughter.
    pub span_years: u32,
    pub epoch_years: u32,
    pub epochs: u32,
    pub laws: Vec<LawView>,
    pub sporadic: Vec<SporadicView>,
    pub derivations: Vec<Derivation>,
    /// A chart for each law that moved vowels, but not for changes that are
    /// still allophonic.
    pub shifts: Vec<Panel>,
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
    /// Whether `prosody_changes` tells how the stress changed.
    pub stress_told: bool,
    /// A sentence for each change of the secondary stress or the tone rules.
    pub prosody_changes: Vec<String>,
    pub complexity_before: String,
    pub complexity_after: String,
    /// The changes of the grammar, in order.
    pub grammar: Vec<GrammarItem>,
    pub affix_changes: Vec<AffixChange>,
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

/// Follows the words of a branch through its changes.
pub struct Tracer<'a> {
    record: &'a FamilyRecord,
    parent: &'a Language,
    daughter: &'a Language,
    /// Whether the daughter is attested, and not the ancestor of a branch.
    known: bool,
    history: &'a History,
    /// Every change, in order, with the forms it found and left.
    steps: Vec<(Place, LexemeId, &'a Word, &'a Word)>,
    /// The last change of each lexeme: its form after that is the
    /// daughter's, if the daughter still has the word.
    last: BTreeMap<LexemeId, Place>,
}

impl<'a> Tracer<'a> {
    #[must_use]
    pub fn new(
        record: &'a FamilyRecord,
        parent: &'a Language,
        node: &'a LanguageNode,
        history: &'a History,
    ) -> Self {
        let mut steps: Vec<(Place, LexemeId, &Word, &Word)> = Vec::new();
        for (index, c) in history.sound_changes.iter().enumerate() {
            let at = Place {
                epoch: c.epoch,
                sporadic: false,
                index,
            };
            let of_law = c.affected.iter();
            steps.extend(of_law.map(|a| (at, a.lexeme, &a.before, &a.after)));
        }
        for (index, c) in history.sporadic_changes.iter().enumerate() {
            let at = Place {
                epoch: c.epoch,
                sporadic: true,
                index,
            };
            steps.push((at, c.lexeme, &c.before, &c.after));
        }
        steps.sort_by_key(|(at, id, ..)| (*at, *id));
        let last = steps.iter().map(|(at, id, ..)| (*id, *at)).collect();
        Self {
            record,
            parent,
            daughter: &node.language,
            known: node.children.is_empty(),
            history,
            steps,
            last,
        }
    }

    fn own(&self, id: LexemeId, at: Place, output: &Word) -> Option<String> {
        let is_last = self.last.get(&id) == Some(&at);
        let lexeme = self.daughter.lexicon.get(id).filter(|_| is_last)?;
        Some(own_form(&lexeme.form, output))
    }

    /// The steps of one word through some laws, in order. There are none if
    /// none of the laws changed it.
    #[must_use]
    pub fn derive(&self, id: LexemeId, laws: &[usize]) -> Derivation {
        self.follow(id, |at| !at.sporadic && laws.contains(&at.index))
    }

    /// The steps of one word through the changes to be shown, in order.
    fn follow(&self, id: LexemeId, show: impl Fn(Place) -> bool) -> Derivation {
        let of_word = self.steps.iter().filter(|(_, l, ..)| *l == id);
        let mut steps: Vec<Step> = Vec::new();
        for (at, _, before, after) in of_word {
            if !show(*at) {
                continue;
            }
            if steps.is_empty() {
                steps.push(Step {
                    form: before.to_string(),
                    law: None,
                    sporadic: false,
                    attested: false,
                });
            }
            let own = self.own(id, *at, after);
            steps.push(Step {
                attested: self.known && own.is_some(),
                form: own.unwrap_or_else(|| after.to_string()),
                law: (!at.sporadic).then_some(at.index + 1),
                sporadic: at.sporadic,
            });
        }
        // A word that entered the branch has no gloss in the parent, and
        // one that was replaced again before the branch ended none in the
        // daughter either: it is glossed by the concepts it was coined for.
        let mut gloss = gloss_of(self.record, self.parent, id);
        if gloss.is_empty() {
            gloss = gloss_of(self.record, self.daughter, id);
        }
        if gloss.is_empty() {
            gloss = self
                .history
                .lexical_changes
                .iter()
                .filter(|c| c.new == id && c.successor.source().is_some())
                .filter_map(|c| self.record.concepts.get(&c.concept))
                .map(|i| i.gloss.clone())
                .collect::<Vec<_>>()
                .join("; ");
        }
        Derivation {
            lexeme: id,
            gloss,
            steps,
        }
    }
}

/// Builds the view of the history that turned `parent` into `daughter`.
#[must_use]
pub fn build(
    record: &FamilyRecord,
    parent: &Language,
    node: &LanguageNode,
    history: &History,
    name_of: &dyn Fn(&str) -> String,
) -> HistoryView {
    let changes = &history.sound_changes;
    let tracer = Tracer::new(record, parent, node, history);
    let daughter = &node.language;

    let epoch_years = history.epoch_years;
    let laws = changes
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let end = period_end(history, c.date_bp);
            LawView {
                number: k + 1,
                name: c.name.clone(),
                kind: c.kind.label().to_owned(),
                rules: notation::rules(c.rules_at_work(parent.phonology.word_frame()), Tense::Past),
                epoch: c.epoch,
                dates: dates::span(c.date_bp, end),
                neighbour: c.trigger.neighbour().map(name_of),
                count: c.affected.len(),
                outcomes: outcomes(c.affected.iter().map(|a| (&a.before, &a.after))),
                examples: telling(
                    c.affected.iter().map(|a| (&a.before, &a.after)),
                    LAW_EXAMPLES,
                )
                .into_iter()
                .map(|i| tracer.derive(c.affected[i].lexeme, &[k]))
                .collect(),
                splits: c.splits.iter().map(|s| split_view(s, history)).collect(),
            }
        })
        .collect();

    let mut sporadic: Vec<SporadicView> = Vec::new();
    for (k, c) in history.sporadic_changes.iter().enumerate() {
        let kind = match c.change {
            SporadicKind::Dissimilation { .. } => "dissimilation",
            SporadicKind::Exchange => "exchange",
            SporadicKind::Haplology => "haplology",
            SporadicKind::Anaptyxis { .. } => "anaptyxis",
        };
        let word = tracer.follow(c.lexeme, |at| at.sporadic && at.index == k);
        match sporadic.iter_mut().find(|s| s.kind == kind) {
            Some(s) => s.words.push(word),
            None => sporadic.push(SporadicView {
                kind: kind.to_owned(),
                words: vec![word],
            }),
        }
    }

    // The words that went through the most laws, in lexicon order on ties.
    // A built word or a number put together from others is long, and shows
    // the laws less plainly than its parts do: such words come last.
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
    let numerals = &parent.numerals;
    let long = |id: LexemeId| {
        let built = parent.lexicon.get(id).is_some_and(|l| l.built.is_some());
        built || (numerals.fused.iter()).any(|n| numerals.words.get(n) == Some(&id))
    };
    order.sort_by_key(|(i, id)| {
        let laws = count.get(id).copied().unwrap_or(0);
        (long(*id), std::cmp::Reverse(laws), *i)
    });
    let derivations = order
        .iter()
        .take(DERIVATIONS)
        .map(|(_, id)| tracer.follow(*id, |_| true))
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
            let same = now.find(|b| b.continues(a));
            same.map(|b| (a, b))
        })
        .filter(|(a, b)| exponent_form(a) != exponent_form(b))
        .map(|(a, b)| AffixChange {
            category: inflection_view::label(parent, a),
            value: a.gloss(),
            before: inflection_view::affix(a),
            after: inflection_view::affix(b),
        })
        .collect();

    // Changes that are still allophonic are no shifts of the phonemes:
    // the daughter's own charts show them.
    let (hidden, shown): (Vec<_>, Vec<_>) =
        (1..).zip(changes).partition(|(_, c)| c.is_allophonic());
    let shifts = vowel_chart::shift_panels(parent, shown);

    HistoryView {
        words: parent.lexicon.lexemes.len(),
        start_bp: history.start_bp,
        end_bp: history.end_bp,
        span_years: history.start_bp.saturating_sub(history.end_bp),
        epoch_years,
        epochs: history
            .start_bp
            .saturating_sub(history.end_bp)
            .div_ceil(epoch_years.max(1)),
        laws,
        sporadic,
        derivations,
        dashed_shifts: shifts.iter().any(|p| p.dashed),
        hidden_shifts: !vowel_chart::shift_panels(parent, hidden).is_empty(),
        shifts,
        inherited: history
            .inherited
            .iter()
            .flat_map(|i| i.splits.iter().map(|s| (&i.name, s)))
            .map(|(name, s)| InheritedView {
                name: name.clone(),
                split: split_view(s, history),
            })
            .collect(),
        phonemes_lost: in_order(parent, &|s| !after.contains(s)),
        phonemes_gained: in_order(daughter, &|s| !before.contains(s)),
        stress_before: stress_adjective(parent.phonology.prosody.stress).to_owned(),
        stress_after: stress_adjective(daughter.phonology.prosody.stress).to_owned(),
        stress_told: history.prosody_changes.iter().any(|c| {
            use ProsodyChange::{StressLevelled, StressShifted};
            matches!(c, StressShifted { .. } | StressLevelled { .. })
        }),
        prosody_changes: history
            .prosody_changes
            .iter()
            .map(|c| prosody_change(c, history, parent.lexicon.lexemes.len()))
            .collect(),
        complexity_before: complexity_label(parent.phonology.phonotactics.complexity).to_owned(),
        complexity_after: complexity_label(daughter.phonology.phonotactics.complexity).to_owned(),
        grammar: grammar_view::build(record, parent, &node.language, history, name_of),
        affix_changes,
    }
}

fn prosody_change(c: &ProsodyChange, history: &History, lexicon: usize) -> String {
    let names = |tones: &[Tone]| {
        let names: Vec<&str> = tones.iter().map(|t| t.label()).collect();
        match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => names.concat(),
        }
    };
    let by = |law: Option<usize>| {
        let n = law?;
        let c = history.sound_changes.get(n.checked_sub(1)?)?;
        Some(format!("law {n} ({})", c.name))
    };
    match c {
        ProsodyChange::StressShifted {
            from: Some(from),
            to: Some(to),
        } => format!(
            "Stress moved in every word at once, after the laws: from {} stress it went over to {} stress.",
            stress_adjective(Some(*from)),
            stress_adjective(Some(*to))
        ),
        ProsodyChange::StressShifted { from: None, to } => format!(
            "Without tones, the language has come to stress its words, with {} stress.",
            stress_adjective(*to)
        ),
        ProsodyChange::StressShifted { to: None, .. } => {
            "Stress has been given up, and the tones alone are left.".to_owned()
        }
        ProsodyChange::StressLevelled { rule, words } => format!(
            "The laws left {} of the words with stress in another place than the rest; these have been brought in line, and stress is {} throughout.",
            share(
                u32::try_from(*words).unwrap_or(u32::MAX),
                u32::try_from(lexicon).unwrap_or(u32::MAX)
            ),
            stress_adjective(Some(*rule))
        ),
        ProsodyChange::TonesArose { tones, law } => format!(
            "The language has become a tone language: {} gave it its tones, {}.",
            by(*law).unwrap_or_else(|| "the laws".to_owned()),
            names(tones)
        ),
        ProsodyChange::TonesLost { law } => format!(
            "The tones of the parent are gone{}.",
            by(*law).map_or_else(String::new, |l| format!(", by {l}"))
        ),
        ProsodyChange::TonesChanged { from, to, law } => format!(
            "The tones, {} in the parent, are now {}{}.",
            names(from),
            names(to),
            by(*law).map_or_else(String::new, |l| format!(", through {l}"))
        ),
        ProsodyChange::SecondaryStressArose { rhythm } => {
            format!("Secondary stress has arisen, on {}.", rhythm_text(*rhythm))
        }
        ProsodyChange::SecondaryStressLost => "Secondary stress is no longer heard.".to_owned(),
        ProsodyChange::SecondaryStressShifted { from, to } => format!(
            "Secondary stress has moved: once on {}, it now falls on {}.",
            rhythm_text(*from),
            rhythm_text(*to)
        ),
        ProsodyChange::ToneRuleArose { rule } => {
            format!("A tone rule has arisen, the {}.", rule.name)
        }
        ProsodyChange::ToneRuleLost { rule } => {
            format!("A tone rule of the parent, the {}, has gone.", rule.name)
        }
        ProsodyChange::ToneRuleFrozen { rule } => format!(
            "A tone rule of the parent, the {}, has ceased to be one: the tones it gave are now the words' own.",
            rule.name
        ),
    }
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

/// The semantic fields of words that newcomers learn from the people of a
/// land, and how many such words are cited.
const LOCAL_FIELDS: [&str; 2] = ["plants", "animals"];
/// What all plants and animals have, or are, is no such thing.
const EVERYWHERE: [&str; 13] = [
    "wing", "tail", "claw", "horn", "egg", "feather", "nest", "leaf", "root", "bark", "tree",
    "animal", "bird",
];
const MAX_LOCAL: usize = 4;

/// How many words with a new meaning are cited.
const MAX_MOVED: usize = 5;

/// The lexeme a language uses for a concept.
fn word_for<'a>(lang: &'a Language, c: &ConceptId) -> Option<&'a conlang_engine::lexicon::Lexeme> {
    lang.lexicon.lexemes.iter().find(|l| l.concepts.contains(c))
}

/// What became of the parent's vocabulary on the branch to `daughter`.
#[must_use]
pub fn vocabulary(
    record: &FamilyRecord,
    parent_node: &LanguageNode,
    node: &LanguageNode,
    history: &History,
    name_of: &dyn Fn(&str) -> String,
) -> VocabularyView {
    let (parent, daughter) = (&parent_node.language, &node.language);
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
                    Successor::NewWord { .. }
                    | Successor::Coined { .. }
                    | Successor::Loan { .. } => None,
                },
                made_of: match &last.successor {
                    Successor::Coined { built, .. } => {
                        Some(made_of(built, &|id| gloss_of(record, parent, id)))
                    }
                    _ => None,
                },
                borrowed_from: match &last.successor {
                    Successor::Loan { from, .. } => Some(name_of(from)),
                    _ => None,
                },
                date_bp: last.date_bp,
                epoch_end_bp: period_end(history, last.date_bp),
            });
        }
    }
    let layers = layers(record, (parent_node, node), history, name_of);
    let info = |c: &ConceptId| record.concepts.get(c);
    let gloss = |c: &ConceptId| info(c).map(|i| i.gloss.clone()).unwrap_or_default();
    let number = |c: &ConceptId| info(c).is_some_and(|i| i.pos == PartOfSpeech::Numeral);
    let third = |c: &ConceptId| c.0 == THIRD_DEGREE;
    let cited = |l: &Language, c: &ConceptId| {
        let form = word_for(l, c)?.form.to_string();
        Some(WordView {
            form,
            gloss: gloss(c),
        })
    };
    let kept = |c: &&LexicalChange| word_for(daughter, &c.concept).is_some_and(|l| l.id == c.new);
    let entered = || changes.iter().filter(kept).filter(|c| c.old.is_none());
    let learned = entered().filter(|c| !number(&c.concept) && !third(&c.concept));
    let learned = learned.map(|c| Learned {
        gloss: gloss(&c.concept),
        form: word_for(daughter, &c.concept)
            .map(|l| l.form.to_string())
            .unwrap_or_default(),
        extended_from: match &c.successor {
            Successor::Extension { from } => Some(gloss(from)),
            _ => None,
        },
        borrowed_from: match &c.successor {
            Successor::Loan { from, .. } => Some(name_of(from)),
            _ => None,
        },
        made_of: match &c.successor {
            Successor::Coined { built, .. } => {
                Some(made_of(built, &|id| gloss_of(record, parent, id)))
            }
            _ => None,
        },
    });
    // The loss of a pronoun belongs to the grammar.
    let lost = history.lexical_losses.iter().map(|l| &l.concept);
    let lost = lost.filter(|c| c.0 != INCLUSIVE);
    let has_third = |l: &Language| word_for(l, &ConceptId(THIRD_DEGREE.to_owned())).is_some();
    let replaced = || changes.iter().filter(kept).filter(|c| c.old.is_some());
    let new = |c: &&LexicalChange| matches!(c.successor, Successor::NewWord { .. });
    let local = |c: &&LexicalChange| {
        let known = info(&c.concept).is_some_and(|i| LOCAL_FIELDS.contains(&i.field.as_str()));
        known && !EVERYWHERE.contains(&c.concept.0.as_str())
    };
    let local = changes.iter().filter(new).filter(kept).filter(local);
    let lexemes = &parent.lexicon.lexemes;
    VocabularyView {
        concepts: lexemes.iter().map(|l| l.concepts.len()).sum(),
        words: lexemes.len(),
        strangers: settlement_view::strangers(&record.world, &node.id, history.start_bp, name_of)
            .filter(|_| changes.iter().filter(kept).any(|c| new(&c))),
        local: local
            .filter_map(|c| cited(daughter, &c.concept))
            .take(MAX_LOCAL)
            .collect(),
        borrowed: replaced()
            .filter(|c| matches!(c.successor, Successor::Loan { .. }))
            .count(),
        layers,
        changes: replaced().count(),
        learned: learned.collect(),
        forgotten: lost
            .filter(|c| !third(c))
            .filter_map(|c| cited(parent, c))
            .collect(),
        distance: match (has_third(parent), has_third(daughter)) {
            (false, true) => Some("gained"),
            (true, false) => Some("lost"),
            _ => None,
        },
        new_words: replaced()
            .filter(|c| matches!(c.successor, Successor::NewWord { .. }))
            .count(),
        coined: replaced()
            .filter(|c| matches!(c.successor, Successor::Coined { .. }))
            .count(),
        extensions: replaced()
            .filter(|c| matches!(c.successor, Successor::Extension { .. }))
            .count(),
        lost: parent
            .lexicon
            .lexemes
            .iter()
            .filter(|l| daughter.lexicon.get(l.id).is_none())
            .count(),
        moved: replaced()
            .filter_map(|c| {
                let Successor::Extension { from } = &c.successor else {
                    return None;
                };
                let to = record.concepts.get(&c.concept).filter(|i| !i.swadesh)?;
                let from = record.concepts.get(from)?;
                Some(Moved {
                    form: word_for(daughter, &c.concept)?.form.to_string(),
                    from: from.gloss.clone(),
                    to: to.gloss.clone(),
                })
            })
            .take(MAX_MOVED)
            .collect(),
        converted: converted(record, (parent, daughter), history),
        core_kept,
        core_of,
        core,
    }
}

/// The words that passed to another part of speech, except a demonstrative
/// that became the third one, which has a sentence of its own.
fn converted(
    record: &FamilyRecord,
    (parent, daughter): (&Language, &Language),
    history: &History,
) -> Vec<Converted> {
    let conversions = history.conversions.iter().filter_map(|c| {
        let was = parent.lexicon.get(c.lexeme)?;
        let is = daughter.lexicon.get(c.lexeme)?;
        let info = |c: &ConceptId| record.concepts.get(c);
        // The sentence says itself that `trade (v.)` is a verb.
        let gloss = |i: &ConceptInfo| i.gloss.replace(" (v.)", "").replace(" (n.)", "");
        let of_old = was.concepts.iter().filter_map(info);
        let of_old = of_old.filter(|i| i.pos == c.from);
        Some(Converted {
            from: class_name(c.from),
            was: was.form.to_string(),
            meant: of_old.map(gloss).collect(),
            to: class_name(c.to),
            is: is.form.to_string(),
            means: (is.concepts.iter().filter(|c| c.0 != THIRD_DEGREE))
                .filter_map(info)
                .map(gloss)
                .collect(),
        })
    });
    conversions
        .filter(|c| !c.meant.is_empty() && !c.means.is_empty())
        .collect()
}

/// A part of speech as a sentence calls it.
const fn class_name(pos: PartOfSpeech) -> &'static str {
    match pos {
        PartOfSpeech::Noun => "noun",
        PartOfSpeech::Verb => "verb",
        PartOfSpeech::Adjective => "adjective",
        PartOfSpeech::Pronoun => "pronoun",
        PartOfSpeech::Numeral => "numeral",
        PartOfSpeech::Adverb => "adverb",
        PartOfSpeech::Adposition => "adposition",
        PartOfSpeech::Conjunction => "conjunction",
        PartOfSpeech::Particle => "particle",
        PartOfSpeech::Determiner => "determiner",
        PartOfSpeech::Question => "question word",
    }
}

/// The demonstrative for what is farther off than `that`.
pub const THIRD_DEGREE: &str = "yonder";

/// The borrowings of a branch that its language still has. Of a word that
/// was lost again nobody knows.
pub fn loans(node: &LanguageNode) -> impl Iterator<Item = (&str, &LexicalChange)> {
    let changes = node.history.iter().flat_map(|h| &h.lexical_changes);
    changes.filter_map(|c| match &c.successor {
        Successor::Loan { from, .. } if node.language.lexicon.get(c.new).is_some() => {
            Some((from.as_str(), c))
        }
        _ => None,
    })
}

/// The words borrowed on a branch, by lender and date, with a sign of their
/// age for each lot.
fn layers(
    record: &FamilyRecord,
    (parent, node): (&LanguageNode, &LanguageNode),
    history: &History,
    name_of: &dyn Fn(&str) -> String,
) -> Vec<Layer> {
    let gloss = |c: &ConceptId| {
        let info = record.concepts.get(c);
        info.map(|i| i.gloss.clone()).unwrap_or_default()
    };
    let form = |l: &Language, id| l.lexicon.get(id).map(|l| l.form.to_string());
    let mut lenders: BTreeMap<(Reverse<u32>, &str), Vec<&LexicalChange>> = BTreeMap::new();
    for (from, c) in loans(node) {
        let key = (Reverse(c.date_bp), from);
        lenders.entry(key).or_default().push(c);
    }
    let layer = |((Reverse(date_bp), from), changes): (_, Vec<&LexicalChange>)| {
        let mut witness = None;
        let mut loans = Vec::new();
        for c in changes {
            let Successor::Loan {
                source,
                model,
                missed,
                ..
            } = &c.successor
            else {
                continue;
            };
            let Some(now) = form(&node.language, c.new) else {
                continue;
            };
            let first = !c.enters_late();
            let owner = if first { parent } else { node };
            let laws = owner.history.as_ref().map(|h| &h.sound_changes);
            // The youngest law missed says the most.
            let law = missed.last().and_then(|&n| {
                let n = usize::try_from(n).ok()?;
                Some((n, laws?.get(n.checked_sub(1)?)?))
            });
            if let (None, Some((number, law))) = (&witness, law) {
                witness = Some(Witness {
                    gloss: gloss(&c.concept),
                    form: source.to_string(),
                    label: law_label(&LawRef {
                        branch: owner.id.clone(),
                        law: number,
                    }),
                    law: law.name.clone(),
                    branch: first.then(|| name_of(&owner.id)),
                });
            }
            loans.push(Loan {
                gloss: gloss(&c.concept),
                model: model.to_string(),
                adapted: source.to_string(),
                now,
                replaced: c.old.and_then(|id| form(&parent.language, id)),
            });
        }
        Layer {
            lender: name_of(from),
            outside: record.world.is_outside(from),
            date_bp,
            end_bp: period_end(history, date_bp),
            first: date_bp == history.start_bp,
            loans,
            witness,
        }
    };
    lenders.into_iter().map(layer).collect()
}
