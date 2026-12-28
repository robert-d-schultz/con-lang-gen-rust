//! How a script is used, beside the shapes and values of its signs: which
//! way its lines run, what divides its words and sentences, and the silent
//! signs for the kind of a word's meaning. Each of these is drawn on a
//! stream of its own.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::Divisions;
use super::change::{Change, joined, turn_round};
use super::hand::{Artist, Taken};
use super::ink::Legible;
use super::making::Maker;
use super::script::{
    Direction, Division, Ligature, Placement, Role, Script, ScriptKind, Sign, SignId,
};
use super::stroke::Glyph;
use super::{Practice, Scribe, ScriptOrigin, dated, over, refresh};
use crate::rng::Stream;

/// The marks for the end of a sentence and of a text.
const STOPS: [Role; 2] = [Role::SentenceEnd, Role::TextEnd];

fn draw_division(weights: Divisions, rng: &mut Stream) -> Division {
    let options = [
        (Division::None, weights.none),
        (Division::Sign, weights.sign),
        (Division::Space, weights.space),
    ];
    let drawn = rng.choose_weighted(&options, |o| o.1);
    drawn.map_or(Division::Space, |o| o.0)
}

/// Words of joined letters are apart if anything is: a space parts them where
/// nothing else would.
fn fitting(division: Division, script: &Script) -> Division {
    if script.hand.cursive && division == Division::None {
        Division::Space
    } else {
        division
    }
}

impl Scribe<'_> {
    /// The stream for one part of what happens to a language's writing at a
    /// date.
    pub(super) fn stream(&self, k: usize, e: usize, what: &str) -> Stream {
        let id = &self.branches[k].id;
        Stream::new(self.seed, &format!("{id}/writing/{e}/{what}"))
    }

    /// Adds a sign with a shape of its own to a script.
    pub(super) fn add_sign(&mut self, p: &mut Practice, role: Role, glyph: Glyph) -> SignId {
        let mut maker = Maker {
            data: &self.cat.writing,
            lexicon: &self.cat.lexicon,
            next_id: self.next_id,
        };
        let mut sign = maker.sign(role, None, glyph);
        self.next_id = maker.next_id;
        sign.first = Some(sign.glyph.clone());
        let id = sign.id;
        p.script.signs.push(sign);
        id
    }

    fn add_point(&mut self, p: &mut Practice, role: Role, rng: &mut Stream) -> SignId {
        let artist = Artist::new(&self.cat.writing, &p.script);
        let glyph = artist.point(&Taken::of(&p.script), rng);
        self.add_sign(p, role, glyph)
    }

    /// Settles how a language uses a script that is new to it: all of it,
    /// if its speakers made the script, and otherwise what they change.
    pub(super) fn begin_usage(&mut self, k: usize, e: usize) {
        let Some(mut p) = self.practices[k].take() else {
            return;
        };
        let date_bp = self.branches[k].dates[e];
        let mut changes = Vec::new();
        let mut rng = self.stream(k, e, "direction");
        let d = &self.cat.writing.direction;
        if matches!(p.origin, ScriptOrigin::Invented { .. }) {
            let leftwards = match p.script.kind {
                ScriptKind::Abjad => d.abjad_right_to_left,
                _ => d.right_to_left,
            };
            if rng.chance(leftwards) {
                p.script.direction = Direction::RightToLeft;
            }
            let mut rng = self.stream(k, e, "punctuation");
            let points = &self.cat.writing.punctuation;
            p.script.division = fitting(draw_division(points.division, &mut rng), &p.script);
            if p.script.division == Division::Sign {
                self.add_point(&mut p, Role::Divider, &mut rng);
            }
            for (role, chance) in STOPS.into_iter().zip([points.sentence, points.text]) {
                if rng.chance(chance) {
                    self.add_point(&mut p, role, &mut rng);
                }
            }
            let mut rng = self.stream(k, e, "ligatures");
            let d = &self.cat.writing.ligatures;
            if rng.chance(d.chance) {
                let n = rng.range_inclusive(d.count[0], d.count[1]);
                for _ in 0..n {
                    add_ligature(&mut p, d.least_meetings, &self.cat.writing.shapes.legible);
                }
            }
            let mut rng = self.stream(k, e, "determinatives");
            if p.script.logograms && rng.chance(self.cat.writing.determinatives.chance) {
                self.add_determinatives(&mut p, &mut rng);
            }
        } else {
            if rng.chance(d.turned_when_borrowed) {
                changes.push(turned(&mut p.script));
            }
            self.borrow_names(&mut p, k, e, &mut self.stream(k, e, "names/borrowed"));
        }
        self.name_letters(&mut p, k, &mut self.stream(k, e, "names"));
        let made_here = matches!(p.origin, ScriptOrigin::Invented { .. });
        changes.extend(self.begin_numbers(&mut p, k, e, made_here));
        refresh(&mut p.script);
        p.changes.extend(dated(date_bp, changes));
        self.practices[k] = Some(p);
    }

    /// What changes in how a script is used over an epoch.
    pub(super) fn change_usage(&mut self, k: usize, e: usize) {
        let Some(mut p) = self.practices[k].take() else {
            return;
        };
        let dates = &self.branches[k].dates;
        let (date_bp, years) = (dates[e], dates[e] - dates[e + 1]);
        let mut changes = Vec::new();
        if self
            .stream(k, e, "turn")
            .chance(over(self.cat.writing.direction.turned, years))
        {
            changes.push(turned(&mut p.script));
        }
        let mut rng = self.stream(k, e, "division");
        let points = &self.cat.writing.punctuation;
        if rng.chance(over(points.division_changes, years)) {
            let from = p.script.division;
            let to = fitting(draw_division(points.new_division, &mut rng), &p.script);
            if to != from {
                p.script.signs.retain(|s| s.role != Role::Divider);
                p.script.division = to;
                let sign =
                    (to == Division::Sign).then(|| self.add_point(&mut p, Role::Divider, &mut rng));
                changes.push(Change::Division { from, to, sign });
            }
        }
        let mut rng = self.stream(k, e, "stops");
        for role in STOPS {
            let old = p.script.sign(&role).map(|s| s.id);
            let chance = match old {
                Some(_) => points.stop_lost,
                None => points.stop_gained,
            };
            if !rng.chance(over(chance, years)) {
                continue;
            }
            let sign = match old {
                Some(id) => {
                    p.script.signs.retain(|s| s.id != id);
                    id
                }
                None => self.add_point(&mut p, role.clone(), &mut rng),
            };
            let used = old.is_none();
            changes.push(Change::Stop { role, sign, used });
        }
        let mut rng = self.stream(k, e, "ligatures/change");
        let d = &self.cat.writing.ligatures;
        // Either is drawn, whether or not there is one to give up.
        let (lost, gained) = (
            rng.chance(over(d.lost, years)),
            rng.chance(over(d.gained, years)),
        );
        if lost && !p.script.ligatures.is_empty() {
            let n = p.script.ligatures.len();
            let signs = p.script.ligatures.remove(rng.index(n)).signs;
            changes.push(Change::Ligature { signs, used: false });
        } else if gained
            && let Some(signs) =
                add_ligature(&mut p, d.least_meetings, &self.cat.writing.shapes.legible)
        {
            changes.push(Change::Ligature { signs, used: true });
        }
        let mut rng = self.stream(k, e, "determinatives/change");
        let d = &self.cat.writing.determinatives;
        if p.script.determinatives.is_some() {
            if rng.chance(over(d.lost, years)) {
                p.script.determinatives = None;
                let kind = |s: &Sign| matches!(s.role, Role::Determinative { .. });
                let signs = p.script.signs.iter().filter(|s| kind(s));
                let signs = signs.map(|s| s.id).collect();
                p.script.signs.retain(|s| !kind(s));
                changes.push(Change::Determinatives {
                    placement: None,
                    signs,
                });
            }
        } else if p.script.logograms && rng.chance(over(d.gained, years)) {
            let signs = self.add_determinatives(&mut p, &mut rng);
            changes.push(Change::Determinatives {
                placement: p.script.determinatives,
                signs,
            });
        }
        changes.extend(self.change_numbers(&mut p, k, e));
        refresh(&mut p.script);
        p.changes.extend(dated(date_bp, changes));
        self.practices[k] = Some(p);
    }

    /// Makes silent signs for a few semantic fields.
    fn add_determinatives(&mut self, p: &mut Practice, rng: &mut Stream) -> Vec<SignId> {
        let d = &self.cat.writing.determinatives;
        p.script.determinatives = Some(if rng.chance(d.before) {
            Placement::Before
        } else {
            Placement::After
        });
        let [lo, hi] = d.count;
        let n = usize::try_from(rng.range_inclusive(lo, hi)).unwrap_or(0);
        let chosen: BTreeSet<usize> = rng.sample_indices(d.fields.len(), n).into_iter().collect();
        let fields = chosen.into_iter().map(|i| d.fields[i].clone());
        fields
            .map(|field| {
                let artist = Artist::new(&self.cat.writing, &p.script);
                let glyph = artist.sign(&mut Taken::of(&p.script), rng);
                self.add_sign(p, Role::Determinative { field }, glyph)
            })
            .collect()
    }
}

/// Joins the two letters that meet in the most words and are not joined yet.
/// `None` if none meet often enough, or the shapes would not do.
fn add_ligature(p: &mut Practice, least: u32, legible: &Legible) -> Option<[SignId; 2]> {
    let script = &p.script;
    if !matches!(script.kind, ScriptKind::Alphabet | ScriptKind::Abjad) {
        return None;
    }
    let mut meetings: BTreeMap<[SignId; 2], u32> = BTreeMap::new();
    for w in p.words.values() {
        let roles = script.roles(&w.letters);
        let signs: Vec<Option<&Sign>> = roles.iter().map(|r| script.sign(r)).collect();
        let pairs: BTreeSet<[SignId; 2]> = signs
            .windows(2)
            .filter_map(|w| {
                let (a, b) = (w[0]?, w[1]?);
                // A letter with a shape for the end of a word keeps it.
                let plain = a.mark.is_none() && b.mark.is_none() && b.final_form.is_none();
                plain.then_some([a.id, b.id])
            })
            .collect();
        for pair in pairs {
            *meetings.entry(pair).or_default() += 1;
        }
    }
    let mut often: Vec<([SignId; 2], u32)> = meetings.into_iter().collect();
    often.sort_by_key(|&(pair, n)| (Reverse(n), pair));
    let known = |id: SignId| script.signs.iter().find(|s| s.id == id);
    let taken = Taken::of(script);
    let found = often
        .into_iter()
        .take_while(|(_, n)| *n >= least)
        .find_map(|(signs, _)| {
            let old = script.ligatures.iter().any(|l| l.signs == signs);
            let (a, b) = (known(signs[0])?, known(signs[1])?);
            let glyph = joined(&a.glyph, &b.glyph, script.direction, script.hand.thickness);
            let distinct = taken.apart(&script.hand, &glyph) >= 2;
            let clear = || script.hand.clear(&legible.of_parts(2), &glyph);
            (!old && distinct && clear()).then_some(Ligature {
                signs,
                glyph,
                links: None,
            })
        })?;
    let signs = found.signs;
    p.script.ligatures.push(found);
    Some(signs)
}

/// Turns a script round.
fn turned(script: &mut Script) -> Change {
    script.direction = script.direction.reversed();
    Change::Turned {
        to: script.direction,
        spared: turn_round(&mut script.signs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Seed;

    #[test]
    fn divisions_are_drawn_by_weight() {
        let weights = Divisions {
            none: 5,
            sign: 3,
            space: 2,
        };
        let mut rng = Stream::new(Seed(1), "test/division");
        let mut counts = [0u32; 3];
        for _ in 0..10_000 {
            counts[match draw_division(weights, &mut rng) {
                Division::None => 0,
                Division::Sign => 1,
                Division::Space => 2,
            }] += 1;
        }
        for (n, expected) in counts.into_iter().zip([5000u32, 3000, 2000]) {
            assert!(n.abs_diff(expected) < 200, "{counts:?}");
        }
    }
}
