//! Word formation on a branch (DESIGN.md "M11 as built"): a derivational
//! affix goes through the branch's laws like any affix.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::History;
use super::form::{NO_MORPH, apply_law, segments, units_of_segments};
use crate::data::Catalogue;
use crate::lexicon::formation::{Affix, AffixUse, WordFormation, first_shape, obscured};
use crate::lexicon::forms::FormMaker;
use crate::phonology::rule::{Edge, Frame};
use crate::phonology::segment::{Segment, distance};
use crate::phonology::word::Morph;
use crate::record::Language;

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

/// Applies the changes to word formation as the laws left it.
fn enact(now: &mut WordFormation, changes: &[FormationChange]) {
    for c in changes {
        match c {
            FormationChange::AffixLost { by, .. } => now.affixes.retain(|a| a.by != *by),
        }
    }
}

/// The changes of a branch, whose laws are in `history` and whose words are
/// in `daughter`: an affix that the laws wore away makes no more words.
pub(super) fn draw(
    parent: &Language,
    history: &History,
    daughter: &Language,
) -> Vec<FormationChange> {
    let affixes = carried(parent, history, daughter).affixes.into_iter();
    let gone = affixes.filter(|a| a.form.0.is_empty());
    gone.map(|a| FormationChange::AffixLost {
        by: a.by,
        form: a.form,
    })
    .collect()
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
    now.obscured = obscured(&FormMaker::of(cat, daughter), &now, &daughter.lexicon);
    now
}
