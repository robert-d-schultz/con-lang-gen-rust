//! What a branch leaves of its parent's vowel harmony.
//!
//! Every vowel knows which vowel of the parent it descends from, and so which
//! set that one belonged to. A vowel of the daughter belongs to a set if every
//! instance of it goes back to that set; one that goes back to both, or that
//! was inserted, is neutral. Harmony lives on if the words still show it by
//! those sets.

use std::collections::{BTreeMap, BTreeSet};

use super::form::Unit;
use crate::phonology::catalogue::Side;
use crate::phonology::harmony::Harmony;
use crate::phonology::segment::Segment;

/// The parent's harmony carried over to the vowels in `words`, or `None` if
/// one of the two sets has no vowel left.
pub(super) fn follow<'a>(
    parent: &Harmony,
    words: impl IntoIterator<Item = &'a Vec<Unit>>,
) -> Option<Harmony> {
    let mut sides: BTreeMap<Segment, BTreeSet<Option<Side>>> = BTreeMap::new();
    let mut reflexes: BTreeMap<Segment, BTreeMap<Segment, usize>> = BTreeMap::new();
    for u in words.into_iter().flatten().filter(|u| u.seg.is_vowel()) {
        let side = u.origin.and_then(|o| parent.side(o));
        sides.entry(u.seg).or_default().insert(side);
        if let Some(o) = u.origin {
            *reflexes.entry(o).or_default().entry(u.seg).or_default() += 1;
        }
    }
    let of = |want: Option<Side>| -> Vec<Segment> {
        let only = |s: &BTreeSet<Option<Side>>| match want {
            Some(_) => s.len() == 1 && s.contains(&want),
            None => s.len() > 1 || s.contains(&None),
        };
        let vowels = sides.iter().filter(|(_, s)| only(s));
        vowels.map(|(v, _)| *v).collect()
    };
    let (first, second) = (of(Some(Side::First)), of(Some(Side::Second)));
    if first.is_empty() || second.is_empty() {
        return None;
    }
    // What the parent's vowel usually became, of the vowels still in its set.
    let usual = |v: Segment, set: &[Segment]| {
        let became = reflexes.get(&v)?.iter().filter(|(r, _)| set.contains(r));
        became
            .max_by_key(|(r, n)| (**n, std::cmp::Reverse(**r)))
            .map(|(r, _)| *r)
    };
    let mut pairs: Vec<[Segment; 2]> = Vec::new();
    for [a, b] in &parent.pairs {
        if let (Some(a), Some(b)) = (usual(*a, &first), usual(*b, &second))
            && !pairs.contains(&[a, b])
        {
            pairs.push([a, b]);
        }
    }
    Some(Harmony {
        feature: parent.feature,
        neutral: of(None),
        first,
        second,
        pairs,
        default: parent.default,
    })
}

/// Whether each word's vowels are of one set, and show the set it is known
/// to belong to (whether it is the second).
pub(super) fn shows<'a>(
    harmony: &Harmony,
    words: impl IntoIterator<Item = (&'a Vec<Unit>, bool)>,
) -> bool {
    words.into_iter().all(|(w, second)| {
        let segs = super::form::segments(w);
        harmony.obeys(&segs) && (harmony.class(&segs) == Side::Second) == second
    })
}

/// The law (counted from 1) after which the words no longer showed their
/// sets, if they did before it and never again. `stages` holds the words
/// before the first law and after each; `second` says which belong to the
/// second set.
pub(super) fn hidden_after(
    parent: &Harmony,
    stages: &[Vec<Vec<Unit>>],
    second: &[bool],
) -> Option<usize> {
    let shown = |stage: &Vec<Vec<Unit>>| {
        let words = || stage.iter().zip(second.iter().copied());
        follow(parent, stage).is_some_and(|h| shows(&h, words()))
    };
    let last = stages.iter().rposition(shown)?;
    (last + 1 < stages.len()).then_some(last + 1)
}
