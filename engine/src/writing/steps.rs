//! The shapes a sign went through, one step at a time, from its making to
//! the present, as the logs of the branches tell it.

use super::change::{Change, HandChange, Redrawing, mirrored, restyled};
use super::likeness::Look;
use super::script::SignId;
use super::stroke::Glyph;
use super::{ScriptOrigin, Writing};
use crate::record::LanguageNode;

/// What brought a shape about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    /// The first shape known.
    First,
    Redrawn(Redrawing),
    Rounded,
    Straightened,
    /// The whole script was turned round.
    Turned,
}

/// One shape of a sign.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub date_bp: u32,
    pub how: StepKind,
    pub glyph: Glyph,
}

/// The languages that handed a script down to the language `id`, the oldest
/// first, and that language: back to where the script was made or borrowed.
#[must_use]
pub fn line<'a>(root: &'a LanguageNode, id: &str) -> Vec<&'a LanguageNode> {
    let mut out = Vec::new();
    let mut at = root.find(id);
    while let Some(node) = at {
        let Some(w) = &node.language.writing else {
            break;
        };
        out.push(node);
        at = match &w.origin {
            ScriptOrigin::Inherited { from } => root.find(from),
            ScriptOrigin::Invented { .. } | ScriptOrigin::Borrowed { .. } => None,
        };
    }
    out.reverse();
    out
}

/// Whether a change brought a sign into being.
fn made(change: &Change, id: SignId) -> bool {
    match change {
        Change::NewLetter { signs, .. }
        | Change::Determinatives { signs, .. }
        | Change::Numbers { signs, .. } => signs.contains(&id),
        Change::Division { sign, .. } => *sign == Some(id),
        Change::Stop { sign, used, .. } => *used && *sign == id,
        _ => false,
    }
}

/// The shapes of a sign along a line of languages, as [`line()`] gives it.
/// Empty if the last of them does not have the sign.
#[must_use]
pub fn steps(line: &[&Writing], id: SignId) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    for w in line {
        let Some(sign) = w.script.signs.iter().find(|s| s.id == id) else {
            out.clear();
            continue;
        };
        let mut from = 0;
        if out.is_empty() {
            let made = w.changes.iter().position(|c| made(&c.change, id));
            let date_bp = match (made, &w.origin) {
                (Some(k), _) => w.changes[k].date_bp,
                (
                    None,
                    ScriptOrigin::Invented { date_bp } | ScriptOrigin::Borrowed { date_bp, .. },
                ) => *date_bp,
                // A mark made in a reform, which is not in the log.
                (None, ScriptOrigin::Inherited { .. }) => w.spelling.follows_bp,
            };
            from = made.map_or(0, |k| k + 1);
            out.push(Step {
                date_bp,
                how: StepKind::First,
                glyph: sign.first.clone().unwrap_or_else(|| sign.glyph.clone()),
            });
        }
        for c in &w.changes[from..] {
            let Some(before) = out.last().map(|s| s.glyph.clone()) else {
                continue;
            };
            let (how, glyph) = match &c.change {
                Change::Redrawn {
                    sign, how, after, ..
                } if *sign == id => (StepKind::Redrawn(*how), after.clone()),
                Change::Hand { how, spared } if !spared.contains(&id) => {
                    let kind = match how {
                        HandChange::Rounded => StepKind::Rounded,
                        // No other change of the hand redraws a sign.
                        _ => StepKind::Straightened,
                    };
                    (kind, restyled(*how, &before))
                }
                Change::Turned { spared, .. } if !spared.contains(&id) && sign.mark.is_none() => {
                    (StepKind::Turned, mirrored(&before))
                }
                _ => continue,
            };
            // A sign with two like halves looks the same turned round.
            if Look::of(&glyph).passes_for(&Look::of(&before)) {
                if let Some(last) = out.last_mut() {
                    last.glyph = glyph;
                }
            } else {
                out.push(Step {
                    date_bp: c.date_bp,
                    how,
                    glyph,
                });
            }
        }
    }
    out
}
