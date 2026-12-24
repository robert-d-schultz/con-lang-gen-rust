//! Comparing the attested languages (DESIGN.md "System overview",
//! "Analysis"): which words are cognate, what each proto-language sound
//! became in each language, and how much of the core vocabulary each keeps.
//!
//! The attested languages are the leaves of the tree, living or extinct;
//! the ancestors between them and the proto-language are reconstructions.
//! Cognacy needs no guessing here: lexeme ids are unique across the family
//! and an inherited word keeps its id, so two words are cognate exactly
//! when their ids match. The correspondences come from the branches' exact
//! record of which segment each segment descends from, composed down each
//! lineage, not from aligning forms after the fact.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::data::Catalogue;
use crate::history::causes::Cause;
use crate::history::{Alignments, Causes};
use crate::lexicon::LexemeId;
use crate::phonology::rule::Rule;
use crate::phonology::segment::Segment;
use crate::record::LanguageNode;

/// How many example lexemes a reflex keeps.
const EXAMPLES: usize = 3;

/// Words that share an etymon across the attested languages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CognateSet {
    /// The lexeme, whose id is the same in every language that has it.
    pub lexeme: LexemeId,
    /// The node it goes back to: `proto`, or the ancestor in whose branch
    /// it entered as a new word.
    pub origin: String,
    /// The attested languages that have it, in the order of
    /// [`Analysis::languages`]. Always at least two.
    pub languages: Vec<String>,
}

/// Why a segment had one outcome rather than another, where most of the words
/// that show the outcome have it from one cause and few others do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Condition {
    /// Rules of a sound law, which applied in some surroundings only.
    Law {
        /// The node on whose branch the law applied.
        language: String,
        /// Its place in that branch's `sound_changes`, from 1.
        law: usize,
        /// Which of its rules changed the segment, from 1.
        rules: Vec<usize>,
    },
    /// An allophone of the parent of `language` that became a phoneme.
    Inherited {
        language: String,
        /// Its place in that branch's `inherited`, from 1.
        change: usize,
    },
    /// Changes of single words.
    Sporadic,
    /// The outcome left over where the other common ones have a condition.
    Elsewhere,
}

/// One outcome of a proto-language segment in one language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Reflex {
    /// The segment it became; `None` where it was lost.
    pub segment: Option<Segment>,
    /// How many inherited words show it.
    pub count: u32,
    /// Some of them, in the proto-language's lexicon order.
    pub examples: Vec<LexemeId>,
    /// Only where the segment has several reflexes and one cause explains
    /// this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<Condition>,
}

/// What one segment of the proto-language became in each attested
/// language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Correspondence {
    pub proto: Segment,
    /// In the order of [`Analysis::languages`]: the segment's reflexes in
    /// that language's inherited words, most frequent first. Empty where
    /// no word with the segment survives.
    pub reflexes: Vec<Vec<Reflex>>,
}

/// How much of the proto-language's core vocabulary a language keeps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Retention {
    pub language: String,
    /// Swadesh concepts still expressed by the proto-language's word for
    /// them, out of those the proto-language has a word for.
    pub kept: u32,
    pub of: u32,
}

/// The cognates two attested languages share in their core vocabulary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SharedCognates {
    pub a: String,
    pub b: String,
    /// Swadesh concepts both express with cognate words, out of those both
    /// have a word for.
    pub shared: u32,
    pub of: u32,
}

/// The comparison of the attested languages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Analysis {
    /// The attested languages, by node id, in tree order.
    pub languages: Vec<String>,
    pub cognate_sets: Vec<CognateSet>,
    /// One per segment of the proto-language, in inventory order.
    pub correspondences: Vec<Correspondence>,
    pub retention: Vec<Retention>,
    /// For every pair of attested languages, in tree order.
    pub shared: Vec<SharedCognates>,
}

/// Every node, parent before children, with its path from the root
/// (excluding the root).
fn walk<'a>(
    node: &'a LanguageNode,
    path: &mut Vec<&'a str>,
    out: &mut Vec<(&'a LanguageNode, Vec<&'a str>)>,
) {
    out.push((node, path.clone()));
    for c in &node.children {
        path.push(&c.id);
        walk(c, path, out);
        path.pop();
    }
}

/// Where each segment of a lexeme's form in the node at the end of `path`
/// stood in the root's form, through every branch on the way.
fn to_root(
    path: &[&str],
    alignments: &BTreeMap<String, Alignments>,
    id: LexemeId,
) -> Option<Vec<Option<u16>>> {
    let mut composed: Option<Vec<Option<u16>>> = None;
    for node in path {
        let step = alignments.get(*node)?.get(&id)?;
        composed = Some(match composed {
            None => step.clone(),
            Some(above) => step
                .iter()
                .map(|p| p.and_then(|p| above.get(usize::from(p)).copied().flatten()))
                .collect(),
        });
    }
    composed
}

/// What changed the segment at `at` in the root's form of a lexeme, branch by
/// branch down `path`, in order.
fn trail(
    path: &[&str],
    alignments: &BTreeMap<String, Alignments>,
    causes: &BTreeMap<String, Causes>,
    id: LexemeId,
    mut at: usize,
) -> Vec<(usize, Cause)> {
    let mut out = Vec::new();
    for (depth, node) in path.iter().enumerate() {
        let of_word = causes.get(*node).and_then(|c| c.get(&id));
        let own = of_word.and_then(|w| w.get(at)).into_iter().flatten();
        out.extend(own.map(|c| (depth, *c)));
        let step = alignments.get(*node).and_then(|a| a.get(&id));
        let next = step.and_then(|s| s.iter().position(|q| q.map(usize::from) == Some(at)));
        let Some(next) = next else {
            break;
        };
        at = next;
    }
    out
}

/// One segment of one word: what became of it, and what changed it.
struct Occurrence {
    reflex: Option<Segment>,
    trail: Vec<(usize, Cause)>,
}

/// Outcomes in fewer of the words than one in this many are rare.
pub const RARE: u32 = 10;
/// Of the words with an outcome, the percentage at least that must have it
/// from its cause.
const MOST: usize = 75;
/// Of the words with another outcome, the percentage at most that may show
/// the cause too.
const FEW: usize = 15;

/// Finds the conditions of the reflexes in one language, whose lineage is
/// `path`. `rule` finds a cause's rule in the history of a node.
fn explain(
    reflexes: &mut [Reflex],
    seen: &[Occurrence],
    path: &[&str],
    rule: impl Fn(&str, Cause) -> Option<Rule>,
) {
    if reflexes.len() < 2 {
        return;
    }
    // A law counts as one cause, whichever of its rules did it.
    let whole = |c: Cause| match c {
        Cause::Law { law, .. } => Cause::Law { law, rule: 0 },
        other => other,
    };
    for r in reflexes.iter_mut() {
        // How many occurrences with this reflex, and without it, each cause
        // touched, and by which rules.
        let mut tally: BTreeMap<(usize, Cause), ([usize; 2], BTreeSet<usize>)> = BTreeMap::new();
        let mut total = [0, 0];
        for o in seen {
            let other = usize::from(o.reflex != r.segment);
            total[other] += 1;
            let causes: BTreeSet<_> = o.trail.iter().map(|(d, c)| (*d, whole(*c))).collect();
            for c in causes {
                tally.entry(c).or_default().0[other] += 1;
            }
            if other == 0 {
                for (d, c) in &o.trail {
                    if let Cause::Law { rule, .. } = c {
                        tally.entry((*d, whole(*c))).or_default().1.insert(*rule);
                    }
                }
            }
        }
        let conditioned = |d: usize, c: Cause| {
            let node = path.get(d).copied().unwrap_or_default();
            rule(node, c).is_some_and(|r| r.is_conditioned())
        };
        let best = tally
            .into_iter()
            .filter(|((d, c), (n, rules))| {
                let asks = match c {
                    Cause::Law { law, .. } => rules
                        .iter()
                        .all(|&rule| conditioned(*d, Cause::Law { law: *law, rule })),
                    Cause::Inherited(_) => conditioned(*d, *c),
                    Cause::Sporadic => true,
                };
                asks && n[0] * 100 >= MOST * total[0] && n[1] * 100 <= FEW * total[1]
            })
            // The clearest one, and of equals the latest.
            .max_by_key(|(at, (n, _))| ((n[0] * total[1]).saturating_sub(n[1] * total[0]), *at));
        r.condition = best.map(|((d, c), (_, rules))| {
            let language = path.get(d).copied().unwrap_or_default().to_owned();
            match c {
                Cause::Law { law, .. } => Condition::Law {
                    language,
                    law: law + 1,
                    rules: rules.into_iter().map(|r| r + 1).collect(),
                },
                Cause::Inherited(k) => Condition::Inherited {
                    language,
                    change: k + 1,
                },
                Cause::Sporadic => Condition::Sporadic,
            }
        });
    }
    let total: u32 = reflexes.iter().map(|r| r.count).sum();
    let common = |r: &&mut Reflex| r.count * RARE >= total;
    let (mut left, with): (Vec<_>, Vec<_>) = reflexes
        .iter_mut()
        .filter(common)
        .partition(|r| r.condition.is_none());
    if let ([rest], false) = (left.as_mut_slice(), with.is_empty()) {
        rest.condition = Some(Condition::Elsewhere);
    }
}

/// Which lexeme a language uses for each concept.
fn words(node: &LanguageNode) -> BTreeMap<&str, LexemeId> {
    node.language
        .lexicon
        .lexemes
        .iter()
        .flat_map(|l| l.concepts.iter().map(move |c| (c.0.as_str(), l.id)))
        .collect()
}

/// Compares the attested languages of a family. `alignments` holds, for
/// each node but the root, its inherited words aligned with their etyma in
/// its parent, and `causes` what changed their sounds.
#[must_use]
pub fn analyse(
    cat: &Catalogue,
    root: &LanguageNode,
    alignments: &BTreeMap<String, Alignments>,
    causes: &BTreeMap<String, Causes>,
) -> Analysis {
    let mut all = Vec::new();
    walk(root, &mut Vec::new(), &mut all);
    let leaves: Vec<&(&LanguageNode, Vec<&str>)> = all
        .iter()
        .filter(|(n, _)| n.children.is_empty() && n.history.is_some())
        .collect();
    let languages: Vec<String> = leaves.iter().map(|(n, _)| n.id.clone()).collect();

    // Where each lexeme arose.
    let mut origin: BTreeMap<LexemeId, String> = root
        .language
        .lexicon
        .lexemes
        .iter()
        .map(|l| (l.id, root.id.clone()))
        .collect();
    for (node, _) in &all {
        for c in node.history.iter().flat_map(|h| &h.lexical_changes) {
            if c.successor.source().is_some() {
                origin.insert(c.new, node.id.clone());
            }
        }
    }

    // Cognate sets: lexemes in two or more attested languages.
    let mut holders: BTreeMap<LexemeId, Vec<String>> = BTreeMap::new();
    for (node, _) in &leaves {
        for l in &node.language.lexicon.lexemes {
            holders.entry(l.id).or_default().push(node.id.clone());
        }
    }
    let cognate_sets = holders
        .into_iter()
        .filter(|(_, langs)| langs.len() >= 2)
        .map(|(lexeme, languages)| CognateSet {
            lexeme,
            origin: origin.get(&lexeme).cloned().unwrap_or_default(),
            languages,
        })
        .collect();

    // Reflexes of each proto segment, language by language.
    let proto = &root.language;
    let mut tallies: BTreeMap<Segment, Vec<Vec<Reflex>>> = BTreeMap::new();
    let mut seen: BTreeMap<(Segment, usize), Vec<Occurrence>> = BTreeMap::new();
    for (i, (node, path)) in leaves.iter().enumerate() {
        let lexicon = &node.language.lexicon;
        for etymon in &proto.lexicon.lexemes {
            let Some(word) = lexicon.get(etymon.id) else {
                continue;
            };
            let Some(map) = to_root(path, alignments, etymon.id) else {
                continue;
            };
            let segs = word.form.segments();
            for (p, seg) in etymon.form.segments().into_iter().enumerate() {
                let reflex = map
                    .iter()
                    .position(|q| q.map(usize::from) == Some(p))
                    .and_then(|j| segs.get(j).copied());
                seen.entry((seg, i)).or_default().push(Occurrence {
                    reflex,
                    trail: trail(path, alignments, causes, etymon.id, p),
                });
                let row = tallies
                    .entry(seg)
                    .or_insert_with(|| vec![Vec::new(); leaves.len()]);
                let cell = &mut row[i];
                match cell.iter_mut().find(|r| r.segment == reflex) {
                    Some(r) => {
                        r.count += 1;
                        if r.examples.len() < EXAMPLES && !r.examples.contains(&etymon.id) {
                            r.examples.push(etymon.id);
                        }
                    }
                    None => cell.push(Reflex {
                        segment: reflex,
                        count: 1,
                        examples: vec![etymon.id],
                        condition: None,
                    }),
                }
            }
        }
    }
    let rule = |node: &str, cause: Cause| -> Option<Rule> {
        let history = root.find(node)?.history.as_ref()?;
        match cause {
            Cause::Law { law, rule } => history.sound_changes.get(law)?.rules.get(rule).cloned(),
            Cause::Inherited(k) => Some(history.inherited.get(k)?.rule.clone()),
            Cause::Sporadic => None,
        }
    };
    let correspondences = proto
        .phonology
        .inventory
        .all()
        .filter_map(|seg| {
            let mut reflexes = tallies.remove(&seg)?;
            for (i, cell) in reflexes.iter_mut().enumerate() {
                // Most frequent first; ties keep the order first seen.
                cell.sort_by_key(|r| std::cmp::Reverse(r.count));
                if let (Some(seen), Some((_, path))) = (seen.get(&(seg, i)), leaves.get(i)) {
                    explain(cell, seen, path, rule);
                }
            }
            Some(Correspondence {
                proto: seg,
                reflexes,
            })
        })
        .collect();

    // Core vocabulary: which lexeme each language uses for each Swadesh
    // concept.
    let swadesh: Vec<&crate::lexicon::catalogue::ConceptId> = cat
        .lexicon
        .concepts
        .iter()
        .filter(|c| c.swadesh)
        .map(|c| &c.id)
        .collect();
    let proto_words = words(root);
    let leaf_words: Vec<BTreeMap<&str, LexemeId>> = leaves.iter().map(|(n, _)| words(n)).collect();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let retention = leaves
        .iter()
        .zip(&leaf_words)
        .map(|((node, _), w)| {
            let had: Vec<&str> = swadesh
                .iter()
                .map(|c| c.0.as_str())
                .filter(|c| proto_words.contains_key(c))
                .collect();
            Retention {
                language: node.id.clone(),
                kept: count(
                    had.iter()
                        .filter(|c| w.get(*c) == proto_words.get(*c))
                        .count(),
                ),
                of: count(had.len()),
            }
        })
        .collect();
    let mut shared = Vec::new();
    for i in 0..leaves.len() {
        for j in i + 1..leaves.len() {
            let both: Vec<(&LexemeId, &LexemeId)> = swadesh
                .iter()
                .filter_map(|c| {
                    Some((
                        leaf_words[i].get(c.0.as_str())?,
                        leaf_words[j].get(c.0.as_str())?,
                    ))
                })
                .collect();
            shared.push(SharedCognates {
                a: languages[i].clone(),
                b: languages[j].clone(),
                shared: count(both.iter().filter(|(x, y)| x == y).count()),
                of: count(both.len()),
            });
        }
    }

    Analysis {
        languages,
        cognate_sets,
        correspondences,
        retention,
        shared,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cause_that_sets_an_outcome_apart_is_its_condition() {
        let seg = |s: &str| crate::phonology::ipa::parse_segment(s).expect("parses");
        let voiced = (0, Cause::Law { law: 0, rule: 0 });
        let everywhere = (0, Cause::Law { law: 1, rule: 0 });
        let mut seen = Vec::new();
        for _ in 0..8 {
            seen.push(Occurrence {
                reflex: Some(seg("b")),
                trail: vec![voiced, everywhere],
            });
            seen.push(Occurrence {
                reflex: Some(seg("p")),
                trail: vec![everywhere],
            });
        }
        let reflex = |s| Reflex {
            segment: Some(seg(s)),
            count: 8,
            examples: Vec::new(),
            condition: None,
        };
        let mut reflexes = [reflex("b"), reflex("p")];
        let rules = ["p > b / V _ V", "p > p"].map(|r| r.parse::<Rule>().expect("parses"));
        let rule = |_: &str, c: Cause| match c {
            Cause::Law { law, .. } => rules.get(law).cloned(),
            _ => None,
        };
        explain(&mut reflexes, &seen, &["a"], rule);
        let law = Condition::Law {
            language: "a".to_owned(),
            law: 1,
            rules: vec![1],
        };
        let got = reflexes.map(|r| r.condition);
        assert_eq!(got, [Some(law), Some(Condition::Elsewhere)]);
    }

    #[test]
    fn alignments_compose_down_a_lineage() {
        let id = LexemeId(0);
        let mut alignments = BTreeMap::new();
        // The middle language lost the root's second segment and inserted
        // one at the start; the leaf lost the middle language's last.
        alignments.insert(
            "a".to_owned(),
            Alignments::from([(id, vec![None, Some(0), Some(2), Some(3)])]),
        );
        alignments.insert(
            "ab".to_owned(),
            Alignments::from([(id, vec![Some(0), Some(1), Some(2)])]),
        );
        assert_eq!(
            to_root(&["a", "ab"], &alignments, id),
            Some(vec![None, Some(0), Some(2)])
        );
        assert_eq!(to_root(&["a", "ab"], &alignments, LexemeId(1)), None);
    }
}
