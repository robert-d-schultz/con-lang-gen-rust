//! What happens on a branch to what is predictable in stress and tone. These
//! are changes of the language's rules, not of its forms, so they are drawn
//! once for a branch and logged without an epoch.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::phonology::catalogue::RhythmData;
use crate::phonology::prosody::Rhythm;
use crate::rng::{Probability, Stream};

/// One change of the prosody.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ProsodyChange {
    SecondaryStressArose {
        rhythm: Rhythm,
    },
    /// Also when too few words are long enough to show it any more.
    SecondaryStressLost,
    /// It is now counted from elsewhere, or the last syllable began or
    /// ceased to bear it.
    SecondaryStressShifted {
        from: Rhythm,
        to: Rhythm,
    },
}

/// What becomes of a parent's secondary stress over `years`. `words` are the
/// daughter's, each its number of syllables and its stressed one.
pub(super) fn follow_rhythm(
    data: &RhythmData,
    parent: Option<Rhythm>,
    words: &[(usize, usize)],
    years: u32,
    rng: &mut Stream,
) -> (Option<Rhythm>, Option<ProsodyChange>) {
    let over = |p: Probability| p.scaled(u64::from(years), 1000);
    let (gone, moved) = (rng.chance(over(data.lost)), rng.chance(over(data.shifts)));
    let arises = rng.chance(over(data.arises));
    let new = Rhythm::draw(data, rng);
    match parent {
        None if arises && new.shows(data, words) => (
            Some(new),
            Some(ProsodyChange::SecondaryStressArose { rhythm: new }),
        ),
        None => (None, None),
        Some(old) => {
            let now = if moved { new } else { old };
            if gone || !now.shows(data, words) {
                (None, Some(ProsodyChange::SecondaryStressLost))
            } else if now == old {
                (Some(old), None)
            } else {
                let change = ProsodyChange::SecondaryStressShifted { from: old, to: now };
                (Some(now), Some(change))
            }
        }
    }
}
