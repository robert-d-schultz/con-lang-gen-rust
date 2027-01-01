//! Word formation on a branch (docs/parts/words.md). A derivational
//! affix goes through the branch's laws like any affix. It may cease to make
//! words, and a word that has been the head of compounds may become a new
//! one, as `person` in "hunt person" comes to be heard as an ending for
//! those who do something. Such changes are drawn once for a branch and have
//! no epoch.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::History;
use super::form::{NO_MORPH, apply_law, segments, units_of_segments};
use crate::data::Catalogue;
use crate::grammar::Lever;
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::{AffixUse, ConceptId};
use crate::lexicon::formation::{Affix, Parts, WordFormation, first_shape, obscured};
use crate::lexicon::forms::FormMaker;
use crate::phonology::rule::{Edge, Frame};
use crate::phonology::segment::{Segment, distance};
use crate::phonology::word::{Morph, Word};
use crate::rng::Stream;

/// What happened to the ways of making words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FormationChange {
    /// An affix no longer makes new words. Those it made stay.
    AffixLost {
        #[serde(rename = "use")]
        by: AffixUse,
        /// What the sound laws had left of it; empty if that is why.
        form: Morph,
    },
    /// The head of some compounds, or a verb said beside another, became an
    /// affix.
    AffixArose {
        affix: Affix,
        /// The word's form.
        word: Word,
        /// The compounds that it was the head of; none if it was a verb
        /// beside another.
        shown_by: Vec<LexemeId>,
    },
    /// New compounds have their head on the other side, following the order
    /// of the genitive and its noun.
    CompoundsTurned { head_last: bool },
}

/// The parent's word formation as the laws of a branch left it.
fn carried(parent: &Language, history: &History, daughter: &Language) -> WordFormation {
    let word = parent.phonology.word_frame();
    let own: Vec<Segment> = daughter.phonology.inventory.all().collect();
    let affix = |a: &Affix| {
        let (left, right) = if a.suffix {
            (Edge::Open, Edge::Word)
        } else {
            (Edge::Word, Edge::Open)
        };
        // An affix alone has no main stress to count from.
        let frame = Frame {
            left,
            right,
            rhythm: None,
            ..word
        };
        let mut units = units_of_segments(&a.form.0, NO_MORPH);
        for i in &history.inherited {
            units = apply_law(std::slice::from_ref(&i.rule), &units, frame, false);
        }
        for c in &history.sound_changes {
            units = apply_law(&c.rules, &units, frame, false);
        }
        // A sound that no word shows any more is taken for the likest.
        let known = |s: Segment| {
            let same = own.iter().copied().filter(|x| x.is_vowel() == s.is_vowel());
            same.min_by_key(|&x| (distance(s, x), x)).unwrap_or(s)
        };
        let segs = history.phonemic(&segments(&units));
        let segs = segs.into_iter().map(known).collect();
        Affix {
            form: first_shape(daughter.phonology.harmony.as_ref(), segs),
            ..a.clone()
        }
    };
    WordFormation {
        affixes: parent.formation.affixes.iter().map(affix).collect(),
        head_last: parent.formation.head_last,
        obscured: Vec::new(),
    }
}

/// The built words of a language that are compounds with this head.
fn compounds_with(language: &Language, head: LexemeId) -> Vec<LexemeId> {
    let lexemes = language.lexicon.lexemes.iter();
    let has_head = |parts: Parts| match parts {
        Parts::Compound {
            first,
            second,
            head_last,
        } => head == if head_last { second } else { first },
        Parts::Derived { .. } => false,
    };
    lexemes
        .filter(|l| l.built.as_ref().is_some_and(|b| has_head(b.parts)))
        .map(|l| l.id)
        .collect()
}

/// What is left of a word that becomes an affix: its first syllable, with
/// its coda only if there is no other.
fn worn(word: &Word) -> Vec<Segment> {
    let coda = word.len() == 1;
    let syllable = word.syllables.first();
    syllable
        .map(|s| {
            let kept = s.onset.len() + 1 + if coda { s.coda.len() } else { 0 };
            s.segments().take(kept).collect()
        })
        .unwrap_or_default()
}

/// Applies the changes to word formation as the laws left it.
fn enact(now: &mut WordFormation, changes: &[FormationChange]) {
    for c in changes {
        match c {
            FormationChange::AffixLost { by, .. } => now.affixes.retain(|a| a.by != *by),
            FormationChange::AffixArose { affix, .. } => {
                now.affixes.push(affix.clone());
                now.affixes.sort_by_key(|a| a.by);
            }
            FormationChange::CompoundsTurned { head_last } => now.head_last = *head_last,
        }
    }
}

/// The affix that a verb said beside another becomes. It stands where the
/// verb stood: after the other where the object comes first.
fn from_verb(by: AffixUse, verb: &ConceptId, daughter: &Language) -> Option<FormationChange> {
    let l = daughter.lexicon.for_concept(&verb.0)?;
    Some(FormationChange::AffixArose {
        affix: Affix {
            by,
            form: first_shape(daughter.phonology.harmony.as_ref(), worn(&l.form)),
            suffix: daughter.grammar.syntax.order().is_ov(),
            source: Some(l.id),
        },
        word: l.form.clone(),
        shown_by: Vec::new(),
    })
}

/// Draws the changes of a branch, whose laws are in `history` and whose
/// words are in `daughter`.
pub(super) fn draw(
    cat: &Catalogue,
    parent: &Language,
    history: &History,
    daughter: &Language,
    rng: &mut Stream,
) -> Vec<FormationChange> {
    let data = &cat.formation;
    let years = u64::from(history.start_bp.saturating_sub(history.end_bp));
    let mut now = carried(parent, history, daughter);
    let mut changes = Vec::new();
    for a in now.affixes.clone() {
        if rng.chance(data.lost_per_millennium.scaled(years, 1000)) || a.form.0.is_empty() {
            changes.push(FormationChange::AffixLost {
                by: a.by,
                form: a.form,
            });
        }
    }
    let genitive_first = daughter.grammar.syntax.is(Lever::GenitiveFirst);
    if rng.chance(data.turned_per_millennium.scaled(years, 1000)) && genitive_first != now.head_last
    {
        changes.push(FormationChange::CompoundsTurned {
            head_last: genitive_first,
        });
    }
    enact(&mut now, &changes);
    let mut arisen = Vec::new();
    for a in &data.affixes {
        let arises = rng.chance(data.arises_per_millennium.scaled(years, 1000));
        if !arises || now.affix(a.by).is_some() {
            continue;
        }
        if let Some(verb) = rng.choose(&a.verbs) {
            arisen.extend(from_verb(a.by, verb, daughter));
            continue;
        }
        let mut sources = a.sources.iter();
        arisen.extend(sources.find_map(|c| {
            let l = daughter.lexicon.for_concept(&c.0)?;
            let shown_by = compounds_with(daughter, l.id);
            let first = daughter.lexicon.get(*shown_by.first()?)?.built.as_ref()?;
            let Parts::Compound { head_last, .. } = first.parts else {
                return None;
            };
            Some(FormationChange::AffixArose {
                affix: Affix {
                    by: a.by,
                    form: first_shape(daughter.phonology.harmony.as_ref(), worn(&l.form)),
                    suffix: head_last,
                    source: Some(l.id),
                },
                word: l.form.clone(),
                shown_by,
            })
        }));
    }
    changes.extend(arisen);
    changes
}

/// A daughter's word formation, from the parent's and the branch's log.
#[must_use]
pub fn follow(
    cat: &Catalogue,
    parent: &Language,
    history: &History,
    daughter: &Language,
) -> WordFormation {
    let mut now = carried(parent, history, daughter);
    enact(&mut now, &history.formation_changes);
    let percent = cat.formation.recognizable_percent;
    now.obscured = obscured(
        percent,
        &FormMaker::of(cat, daughter),
        &now,
        &daughter.lexicon,
    );
    now
}
