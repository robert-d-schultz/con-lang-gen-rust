//! What a scholar could argue from: which words settle the order of the
//! laws, which branches share laws by accident, and which laws wore an
//! affix down. Nothing here is random. It is all read out of the family.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use super::catalogue::DisputeData;
use super::{Chronology, Confusion, LawRef, Objection, SharedLaw, Wear};
use crate::grammar::Placement;
use crate::history::form::{NO_MORPH, apply_law, segments, units_of_segments};
use crate::history::{History, Interaction, InteractionKind};
use crate::lexicon::{Lexeme, LexemeId};
use crate::phonology::orthography::{Romanization, base};
use crate::phonology::rule::{Edge, Frame};
use crate::phonology::word::Morph;
use crate::record::{Language, LanguageNode};

/// Whether a word's own history shows what an interaction says.
///
/// An interaction that says what the later law would have done if it had
/// come first is about a history that did not happen. Laws between the two
/// may have changed the word so that the later one never touched it. The
/// word shows the point only if the later law changed the very form that
/// the earlier one had left.
#[must_use]
pub fn shows(history: &History, x: &Interaction, word: LexemeId) -> bool {
    let changed = |k: usize| {
        let law = history.sound_changes.get(k);
        law.is_some_and(|c| c.affected.iter().any(|a| a.lexeme == word))
    };
    let between = || (x.earlier + 1..x.later).any(changed);
    let (earlier, later) = (changed(x.earlier), changed(x.later));
    match x.kind {
        InteractionKind::Feeds => earlier && later,
        InteractionKind::Bleeds => earlier && !later,
        InteractionKind::Counterfeeds => !earlier && later && !between(),
        InteractionKind::Counterbleeds => earlier && later && !between(),
    }
}

/// Pairs of words that an old romanization writes alike though they differ:
/// one in a letter, one in what a mark would show, and one in tone, as far as
/// the attested languages have such words. Living languages come first.
pub(super) fn confusions(scheme: &Romanization, nodes: &[&LanguageNode]) -> Vec<Confusion> {
    let mut leaves: Vec<&&LanguageNode> = nodes.iter().filter(|n| n.children.is_empty()).collect();
    leaves.sort_by_key(|n| n.date_bp);
    let mut found: BTreeMap<u8, Confusion> = BTreeMap::new();
    for n in leaves {
        let l = &n.language;
        let old = scheme.orthography(l.phonology.inventory.all(), false);
        let mut written: BTreeMap<String, Vec<&Lexeme>> = BTreeMap::new();
        for x in &l.lexicon.lexemes {
            written.entry(old.spell(&x.form)).or_default().push(x);
        }
        for (spelling, words) in &written {
            for (i, a) in words.iter().enumerate() {
                for b in &words[i + 1..] {
                    let (x, y) = (a.form.segments(), b.form.segments());
                    // Words of other lengths differ in more than one way.
                    if x.len() != y.len()
                        || l.orthography.spell(&a.form) == l.orthography.spell(&b.form)
                    {
                        continue;
                    }
                    let kind = if x == y {
                        2
                    } else if x.iter().zip(&y).all(|(s, t)| base(*s) == base(*t)) {
                        1
                    } else {
                        0
                    };
                    found.entry(kind).or_insert_with(|| Confusion {
                        language: n.id.clone(),
                        words: [a.id, b.id],
                        spelling: spelling.clone(),
                    });
                }
            }
        }
    }
    found.into_values().collect()
}

/// The arguments for the order of a branch's laws.
///
/// An interaction between two laws shows that one came before the other,
/// if one of its words does ([`shows`]). What two others show together need
/// not be argued again, so only the interactions that no chain of shorter
/// ones implies are kept.
pub(super) fn chronology(branch: &str, history: &History) -> Chronology {
    let n = history.sound_changes.len();
    let mut order: Vec<usize> = (0..history.interactions.len())
        .filter(|&k| {
            let x = &history.interactions[k];
            x.lexemes.iter().any(|&w| shows(history, x, w))
        })
        .collect();
    order.sort_by_key(|&k| {
        let x = &history.interactions[k];
        (x.later - x.earlier, x.earlier, x.kind)
    });
    // Whether the first law is known to have come before the second.
    let mut before = vec![vec![false; n]; n];
    let mut arguments = Vec::new();
    for k in order {
        let (i, j) = (
            history.interactions[k].earlier,
            history.interactions[k].later,
        );
        if before[i][j] {
            continue;
        }
        arguments.push(k);
        let above: Vec<usize> = (0..n).filter(|&a| a == i || before[a][i]).collect();
        let below: Vec<usize> = (0..n).filter(|&b| b == j || before[j][b]).collect();
        for &a in &above {
            for &b in &below {
                before[a][b] = true;
            }
        }
    }
    arguments.sort_by_key(|&k| {
        let x = &history.interactions[k];
        (x.earlier, x.later)
    });
    Chronology {
        branch: branch.to_owned(),
        arguments,
        open: (1..n).filter(|&i| !before[i - 1][i]).collect(),
    }
}

/// The affixes that each law of a branch changed, for the affixes the
/// daughter still has in the same use.
pub(super) fn wear(branch: &str, parent: &Language, daughter: &Language, h: &History) -> Vec<Wear> {
    let onsets = parent.phonology.word_frame();
    let mut out: Vec<Wear> = Vec::new();
    for old in &parent.grammar.morphology.exponents {
        let mut now = daughter.grammar.morphology.exponents.iter();
        let Some(new) = now.find(|e| {
            (&e.categories, &e.grams, e.placement, &e.source)
                == (&old.categories, &old.grams, old.placement, &old.source)
        }) else {
            continue;
        };
        let (left, right) = match old.placement {
            Placement::Prefix => (Edge::Word, Edge::Open),
            Placement::Suffix => (Edge::Open, Edge::Word),
            // A particle is a word, whose changes are told with the others.
            Placement::ParticleBefore | Placement::ParticleAfter => continue,
        };
        let frame = Frame {
            left,
            right,
            ..onsets
        };
        let mut units = units_of_segments(&old.form.0, NO_MORPH);
        for i in &h.inherited {
            units = apply_law(std::slice::from_ref(&i.rule), &units, frame, false);
        }
        let mut steps = Vec::new();
        for (k, c) in h.sound_changes.iter().enumerate() {
            let after = apply_law(&c.rules, &units, frame, false);
            let (was, is) = (segments(&units), segments(&after));
            if was != is {
                steps.push(Wear {
                    law: LawRef {
                        branch: branch.to_owned(),
                        law: k + 1,
                    },
                    gloss: old.gloss(),
                    placement: old.placement,
                    before: Morph(was),
                    after: Morph(is),
                });
            }
            units = after;
        }
        // An affix that a grammatical change has remade since has a history
        // that the laws alone do not tell.
        if h.phonemic(&segments(&units)) == new.form.0 {
            out.extend(steps);
        }
    }
    out.sort_by_key(|w| w.law.law);
    out
}

/// Two branches that a scholar could take for one subgroup, and why they
/// are none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Accident {
    pub a: String,
    pub b: String,
    pub shared: Vec<SharedLaw>,
    pub objections: Vec<Objection>,
}

/// A law on the way down to a language.
struct Step<'a> {
    name: &'a str,
    at: LawRef,
    date_bp: u32,
}

/// Each node with those above it, the root first and itself last.
fn lineages<'a>(
    node: &'a LanguageNode,
    above: &[&'a LanguageNode],
    out: &mut Vec<Vec<&'a LanguageNode>>,
) {
    let mut path = above.to_vec();
    path.push(node);
    out.push(path.clone());
    for c in &node.children {
        lineages(c, &path, out);
    }
}

fn steps<'a>(branches: &[&'a LanguageNode]) -> Vec<Step<'a>> {
    let laws = branches.iter().flat_map(|n| {
        let laws = n.history.iter().flat_map(|h| &h.sound_changes);
        laws.enumerate().map(|(k, c)| Step {
            name: &c.name,
            at: LawRef {
                branch: n.id.clone(),
                law: k + 1,
            },
            date_bp: c.date_bp,
        })
    });
    laws.collect()
}

/// Why the languages `a` and `b`, whose lineages below their common
/// ancestor are given, are no subgroup in spite of the laws they share.
fn objections(
    data: &DisputeData,
    (a, b): (&[&LanguageNode], &[&LanguageNode]),
    shared: &[SharedLaw],
    laws: (&[Step<'_>], &[Step<'_>]),
) -> Vec<Objection> {
    let mut out = Vec::new();
    // One of them has laws in common with closer relatives.
    for (lineage, own, other) in [(a, laws.0, laws.1), (b, laws.1, laws.0)] {
        let [.., parent, node] = lineage else {
            continue;
        };
        let kin: Vec<LawRef> = own
            .iter()
            .filter(|s| s.at.branch != node.id && !other.iter().any(|o| o.name == s.name))
            .map(|s| s.at.clone())
            .collect();
        if !kin.is_empty() {
            out.push(Objection::CloserKin {
                language: node.id.clone(),
                ancestor: parent.id.clone(),
                laws: kin,
            });
        }
    }
    // They have two of the laws in opposite orders.
    let place = |of: &[Step<'_>], at: &LawRef| of.iter().position(|s| s.at == *at);
    let crossed = (0..shared.len()).find_map(|i| {
        (i + 1..shared.len())
            .find(|&j| place(laws.1, &shared[j].in_b) < place(laws.1, &shared[i].in_b))
            .map(|j| (i, j))
    });
    if let Some((first, second)) = crossed {
        out.push(Objection::OppositeOrders { first, second });
    }
    // One of the laws came to them at very different times.
    let date = |of: &[Step<'_>], at: &LawRef| of.iter().find(|s| s.at == *at).map(|s| s.date_bp);
    let gap = |s: &SharedLaw| {
        let (x, y) = (date(laws.0, &s.in_a), date(laws.1, &s.in_b));
        x.zip(y).map_or(0, |(x, y)| x.abs_diff(y))
    };
    let widest = (0..shared.len()).max_by_key(|&i| (gap(&shared[i]), Reverse(i)));
    if let Some(law) = widest.filter(|&i| gap(&shared[i]) >= data.apart_years) {
        out.push(Objection::ApartInTime {
            shared: law,
            years: gap(&shared[law]),
        });
    }
    out
}

/// The pairs of branches that share the most laws by accident, best first,
/// no language being in two of them. Only the laws of their own branches
/// count: an older one is also found in their closer relatives, and would
/// not single the two out.
pub(super) fn accidents(data: &DisputeData, root: &LanguageNode) -> Vec<Accident> {
    let mut paths = Vec::new();
    lineages(root, &[], &mut paths);
    let mut found: Vec<(usize, Accident)> = Vec::new();
    for (i, x) in paths.iter().enumerate() {
        for y in &paths[i + 1..] {
            let common = x.iter().zip(y).take_while(|(p, q)| p.id == q.id).count();
            // Neither may be the other's ancestor.
            let (a, b) = (&x[common..], &y[common..]);
            let (Some(own_a), Some(own_b)) = (a.last(), b.last()) else {
                continue;
            };
            // The only two daughters of a language are a subgroup.
            let ancestor = x[common - 1];
            if a.len() == 1 && b.len() == 1 && ancestor.children.len() == 2 {
                continue;
            }
            let laws_b = steps(&b[b.len() - 1..]);
            let shared: Vec<SharedLaw> = steps(&a[a.len() - 1..])
                .into_iter()
                .filter_map(|s| {
                    let same = laws_b.iter().find(|t| t.name == s.name)?;
                    Some(SharedLaw {
                        name: s.name.to_owned(),
                        in_a: s.at,
                        in_b: same.at.clone(),
                    })
                })
                .collect();
            if shared.len() < data.min_shared_laws {
                continue;
            }
            let objections = objections(data, (a, b), &shared, (&steps(a), &steps(b)));
            if objections.is_empty() {
                continue;
            }
            let accident = Accident {
                a: own_a.id.clone(),
                b: own_b.id.clone(),
                shared,
                objections,
            };
            found.push((a.len() + b.len(), accident));
        }
    }
    found.sort_by_key(|(depth, x)| (Reverse(x.shared.len()), *depth));
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for (_, x) in found {
        // Ids are paths, so a language's begins with those above it.
        let near = |id: &str| {
            taken
                .iter()
                .any(|t| t.starts_with(id) || id.starts_with(t.as_str()))
        };
        if out.len() < data.max && !near(&x.a) && !near(&x.b) {
            taken.extend([x.a.clone(), x.b.clone()]);
            out.push(x);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Affected;

    /// A history in which every law changes word 0, and the pairs feed.
    fn history(laws: usize, pairs: &[(usize, usize)]) -> History {
        let law = |k: usize| {
            format!(
                "{{\"name\":\"law {k}\",\"kind\":\"loss\",\"rules\":[],\"epoch\":1,\
                 \"date_bp\":500,\"trigger\":\"internal\",\"affected\":[]}}"
            )
        };
        let laws: Vec<String> = (0..laws).map(law).collect();
        let mut h: History = serde_json::from_str(&format!(
            "{{\"start_bp\":500,\"end_bp\":0,\"epoch_years\":500,\
             \"sound_changes\":[{}],\"interactions\":[]}}",
            laws.join(",")
        ))
        .expect("a history");
        for law in &mut h.sound_changes {
            law.affected.push(Affected {
                lexeme: LexemeId(0),
                before: "ta".parse().expect("a word"),
                after: "da".parse().expect("a word"),
            });
        }
        h.interactions = pairs
            .iter()
            .map(|&(earlier, later)| Interaction {
                earlier,
                later,
                kind: InteractionKind::Feeds,
                lexemes: vec![LexemeId(0)],
            })
            .collect();
        h
    }

    #[test]
    fn what_follows_from_two_arguments_is_not_argued_again() {
        // 1 < 2 and 2 < 3 give 1 < 3; law 4 is only known to follow law 1.
        let h = history(4, &[(0, 2), (0, 1), (0, 3), (1, 2)]);
        let got = chronology("a", &h);
        assert_eq!(got.arguments, [1, 2, 3]);
        assert_eq!(got.open, [3], "laws 3 and 4 could change places");
    }

    #[test]
    fn an_argument_needs_a_word_that_shows_it() {
        // Law 3 would have fed law 1, had it come first. Law 2 has changed
        // the word in between, so the word does not show it.
        let mut h = history(3, &[(0, 2)]);
        h.interactions[0].kind = InteractionKind::Counterfeeds;
        h.sound_changes[0].affected.clear();
        assert!(!shows(&h, &h.interactions[0], LexemeId(0)));
        assert!(chronology("a", &h).arguments.is_empty());
        h.sound_changes[1].affected.clear();
        assert!(shows(&h, &h.interactions[0], LexemeId(0)));
        assert_eq!(chronology("a", &h).arguments, [0]);
        // Nor does it if law 3 never touched the word.
        h.sound_changes[2].affected.clear();
        assert!(chronology("a", &h).arguments.is_empty());
    }

    #[test]
    fn without_interactions_every_order_is_open() {
        let got = chronology("a", &history(3, &[]));
        assert!(got.arguments.is_empty());
        assert_eq!(got.open, [1, 2]);
        assert!(chronology("a", &history(1, &[])).open.is_empty());
    }
}
