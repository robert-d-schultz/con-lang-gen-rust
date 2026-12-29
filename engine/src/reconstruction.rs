//! A simple comparative reconstruction (docs/parts/family.md): how much
//! of the proto-language could be recovered from its attested descendants?
//!
//! [`reconstruct`] sees the words of the attested languages, which of them
//! are cognate, and the family tree. It is never given the proto-language or
//! an ancestor's words: [`score`] alone is, to compare the outcome.
//!
//! Cognates are aligned sound by sound, and each place in the alignment is
//! reconstructed as the sound, among those the languages have there, from
//! which the cheapest changes down the tree lead to all of them (Sankoff
//! 1975). A change that the catalogue of sound laws knows is cheaper than
//! one it does not, and loss is cheaper than insertion, as any historical
//! linguist would have it. All arithmetic is on integers.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::analysis::Analysis;
use crate::history::catalogue::SoundChangeData;
use crate::lexicon::{LexemeId, Lexicon};
use crate::phonology::rule::Rule;
use crate::phonology::segment::{Segment, distance};
use crate::phonology::word::Morph;
use crate::record::LanguageNode;

/// `[reconstruction]` in `data/scholarship.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReconstructionData {
    pub usual: u32,
    pub unusual: u32,
    pub per_feature: u32,
    pub loss: u32,
    pub insertion: u32,
    pub gap: u32,
}

/// A word as reconstructed: its sounds only, without stress or tone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReconstructedWord {
    /// The word whose descendants it was reconstructed from.
    pub lexeme: LexemeId,
    pub form: Morph,
}

/// A sound that was reconstructed wrongly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Mistake {
    /// The proto-language's sound; `None` where it had none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proto: Option<Segment>,
    /// The sound reconstructed; `None` where one was missed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconstructed: Option<Segment>,
    pub count: u32,
}

/// What came of reconstructing the proto-language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Reconstruction {
    /// Every word whose descendants are found in two or more of the
    /// branches that the proto-language split into.
    pub words: Vec<ReconstructedWord>,
    /// How many words the proto-language had.
    pub proto_words: u32,
    /// How many of `words` have every sound right.
    pub exact: u32,
    /// The sounds of the proto-language in the reconstructed words, and how
    /// many of them were recovered.
    pub segments: u32,
    pub right: u32,
    /// The phonemes of the proto-language, how many of them occur in the
    /// reconstructed words, and the sounds reconstructed that it did not have.
    pub phonemes: u32,
    pub phonemes_found: u32,
    pub phonemes_wrong: Vec<Segment>,
    /// The commonest mistakes first.
    pub mistakes: Vec<Mistake>,
}

/// The family tree without its words: each leaf is the place of an attested
/// language in [`Attested::languages`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tree {
    Leaf(usize),
    Split(Vec<Tree>),
}

impl Tree {
    fn leaves(&self) -> BTreeSet<usize> {
        match self {
            Self::Leaf(i) => BTreeSet::from([*i]),
            Self::Split(daughters) => daughters.iter().flat_map(Self::leaves).collect(),
        }
    }
}

/// All that the comparative method is given.
#[derive(Clone, Debug)]
pub struct Attested<'a> {
    pub languages: Vec<&'a Lexicon>,
    pub tree: Tree,
    /// The cognate words, by the id they share.
    pub cognates: Vec<LexemeId>,
}

/// A place in an alignment: each language's sound there. The outer `None` is
/// a language without the word, the inner one a word without a sound there.
type Column = Vec<Option<Option<Segment>>>;

/// A pair of sequences aligned: for each place, the one's element and the
/// other's.
fn align<T: Copy>(
    a: &[T],
    b: &[Segment],
    gap: u32,
    cost: impl Fn(T, Segment) -> u32,
) -> Vec<(Option<T>, Option<Segment>)> {
    let width = b.len() + 1;
    let mut table = vec![0_u32; (a.len() + 1) * width];
    let at = |i: usize, j: usize| i * width + j;
    let steps = |n: usize| u32::try_from(n).unwrap_or(u32::MAX).saturating_mul(gap);
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            table[at(i, j)] = if i == 0 || j == 0 {
                steps(i + j)
            } else {
                (table[at(i - 1, j - 1)] + cost(a[i - 1], b[j - 1]))
                    .min(table[at(i - 1, j)] + gap)
                    .min(table[at(i, j - 1)] + gap)
            };
        }
    }
    let (mut i, mut j) = (a.len(), b.len());
    let mut out = Vec::with_capacity(a.len().max(b.len()));
    while i > 0 || j > 0 {
        let here = table[at(i, j)];
        if i > 0 && j > 0 && here == table[at(i - 1, j - 1)] + cost(a[i - 1], b[j - 1]) {
            (i, j) = (i - 1, j - 1);
            out.push((Some(a[i]), Some(b[j])));
        } else if i > 0 && here == table[at(i - 1, j)] + gap {
            i -= 1;
            out.push((Some(a[i]), None));
        } else {
            j -= 1;
            out.push((None, Some(b[j])));
        }
    }
    out.reverse();
    out
}

/// Aligns cognates, one language after another in the order of the tree, so
/// that close relatives meet first.
fn align_all(forms: &[Option<Vec<Segment>>], gap: u32) -> Vec<Column> {
    let mut columns: Vec<Column> = Vec::new();
    let mut before: Vec<usize> = Vec::new();
    let absent = || vec![None; forms.len()];
    for (language, form) in forms.iter().enumerate() {
        let Some(form) = form else { continue };
        // A sound is as far from a column as from the likest sound in it.
        let cost = |c: usize, s: Segment| {
            let there = columns[c].iter().flatten().flatten();
            there.map(|x| distance(*x, s)).min().unwrap_or(gap)
        };
        let places: Vec<usize> = (0..columns.len()).collect();
        let aligned = align(&places, form, gap, cost);
        columns = aligned
            .into_iter()
            .map(|(c, s)| {
                let mut column = c.map_or_else(
                    || {
                        let mut new = absent();
                        for &l in &before {
                            new[l] = Some(None);
                        }
                        new
                    },
                    |c| columns[c].clone(),
                );
                column[language] = Some(s);
                column
            })
            .collect();
        before.push(language);
    }
    columns
}

/// The price of a change, forward in time.
struct Prices<'a> {
    data: &'a ReconstructionData,
    rules: Vec<&'a Rule>,
    /// Which changes the catalogue makes, as far as it has been asked.
    known: BTreeMap<(Segment, Segment), bool>,
}

impl<'a> Prices<'a> {
    fn new(data: &'a ReconstructionData, laws: &'a SoundChangeData) -> Self {
        Self {
            data,
            rules: laws.laws.iter().flat_map(|l| &l.rules).collect(),
            known: BTreeMap::new(),
        }
    }

    fn of(&mut self, from: Option<Segment>, to: Option<Segment>) -> u32 {
        match (from, to) {
            _ if from == to => 0,
            (Some(_), None) | (None, None) => self.data.loss,
            (None, Some(_)) => self.data.insertion,
            (Some(a), Some(b)) => {
                let rules = &self.rules;
                let usual = *self.known.entry((a, b)).or_insert_with(|| {
                    let mut rules = rules.iter();
                    rules.any(|r| r.context_free_effect(a) == Some(Some(b)))
                });
                if usual {
                    self.data.usual
                } else {
                    self.data.unusual + self.data.per_feature * distance(a, b)
                }
            }
        }
    }
}

/// The least cost of the changes below `tree` if its root has each of
/// `candidates`; `None` if no language there has the word.
fn costs(
    tree: &Tree,
    column: &Column,
    candidates: &[Option<Segment>],
    prices: &mut Prices<'_>,
) -> Option<Vec<u32>> {
    /// More than any sum of changes.
    const NEVER: u32 = 1_000_000;
    match tree {
        Tree::Leaf(i) => {
            let sound = column.get(*i).copied().flatten()?;
            let cost = |c: &Option<Segment>| if *c == sound { 0 } else { NEVER };
            Some(candidates.iter().map(cost).collect())
        }
        Tree::Split(daughters) => {
            let mut total: Option<Vec<u32>> = None;
            for d in daughters {
                let Some(below) = costs(d, column, candidates, prices) else {
                    continue;
                };
                let sums = total.get_or_insert_with(|| vec![0; candidates.len()]);
                for (sum, from) in sums.iter_mut().zip(candidates) {
                    let ways = candidates.iter().zip(&below);
                    let best = ways.map(|(to, b)| prices.of(*from, *to) + b).min();
                    *sum += best.unwrap_or(0);
                }
            }
            total
        }
    }
}

/// Reconstructs the word behind each set of cognates that is found in two or
/// more of the branches at the top of the tree.
#[must_use]
pub fn reconstruct(
    data: &ReconstructionData,
    laws: &SoundChangeData,
    attested: &Attested<'_>,
) -> Vec<ReconstructedWord> {
    let branches: Vec<BTreeSet<usize>> = match &attested.tree {
        Tree::Leaf(_) => return Vec::new(),
        Tree::Split(daughters) => daughters.iter().map(Tree::leaves).collect(),
    };
    let mut aligned: Vec<(LexemeId, Vec<Column>)> = Vec::new();
    for &id in &attested.cognates {
        let forms: Vec<Option<Vec<Segment>>> = attested
            .languages
            .iter()
            .map(|l| l.get(id).map(|l| l.form.segments()))
            .collect();
        let found = |b: &&BTreeSet<usize>| b.iter().any(|&i| forms[i].is_some());
        if branches.iter().filter(found).count() >= 2 {
            aligned.push((id, align_all(&forms, data.gap)));
        }
    }
    // Of two sounds that explain the reflexes as cheaply, the one that is
    // commoner in the languages is taken.
    let mut common: BTreeMap<Segment, u32> = BTreeMap::new();
    let columns = aligned.iter().flat_map(|(_, columns)| columns);
    for s in columns.flatten().flatten().flatten() {
        *common.entry(*s).or_default() += 1;
    }
    let mut prices = Prices::new(data, laws);
    let mut solved: BTreeMap<Column, Option<Segment>> = BTreeMap::new();
    aligned
        .into_iter()
        .map(|(lexeme, columns)| {
            let mut form = Vec::new();
            for column in columns {
                let sound = match solved.get(&column) {
                    Some(sound) => *sound,
                    None => {
                        let candidates: BTreeSet<Option<Segment>> =
                            column.iter().copied().flatten().collect();
                        let candidates: Vec<_> = candidates.into_iter().collect();
                        let cost = costs(&attested.tree, &column, &candidates, &mut prices);
                        let sound = candidates
                            .iter()
                            .zip(cost.unwrap_or_default())
                            .min_by_key(|(c, cost)| {
                                let often = c.and_then(|c| common.get(&c)).copied().unwrap_or(0);
                                (*cost, Reverse(often))
                            })
                            .and_then(|(c, _)| *c);
                        solved.insert(column, sound);
                        sound
                    }
                };
                form.extend(sound);
            }
            ReconstructedWord {
                lexeme,
                form: Morph(form),
            }
        })
        .collect()
}

/// Compares the reconstructed words with the proto-language's own.
#[must_use]
pub fn score(
    data: &ReconstructionData,
    words: Vec<ReconstructedWord>,
    proto: &Lexicon,
) -> Reconstruction {
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let (mut exact, mut segments, mut right) = (0, 0, 0);
    let mut had: BTreeSet<Segment> = BTreeSet::new();
    let mut found: BTreeSet<Segment> = BTreeSet::new();
    let mut mistakes: BTreeMap<(Option<Segment>, Option<Segment>), u32> = BTreeMap::new();
    for l in &proto.lexemes {
        had.extend(l.form.segments());
    }
    for w in &words {
        let Some(etymon) = proto.get(w.lexeme) else {
            continue;
        };
        let truth = etymon.form.segments();
        found.extend(&w.form.0);
        segments += count(truth.len());
        exact += u32::from(truth == w.form.0);
        for pair in align(&truth, &w.form.0, data.gap, distance) {
            if pair.0 == pair.1 {
                right += 1;
            } else {
                *mistakes.entry(pair).or_default() += 1;
            }
        }
    }
    let mut mistakes: Vec<Mistake> = mistakes
        .into_iter()
        .map(|((proto, reconstructed), count)| Mistake {
            proto,
            reconstructed,
            count,
        })
        .collect();
    mistakes.sort_by_key(|m| Reverse(m.count));
    Reconstruction {
        words,
        proto_words: count(proto.lexemes.len()),
        exact,
        segments,
        right,
        phonemes: count(had.len()),
        phonemes_found: count(found.intersection(&had).count()),
        phonemes_wrong: found.difference(&had).copied().collect(),
        mistakes,
    }
}

/// The shape of the tree at and below `node`, over the attested languages.
fn shape(node: &LanguageNode, languages: &[String]) -> Tree {
    if node.children.is_empty() {
        let at = languages.iter().position(|id| *id == node.id);
        return at.map_or(Tree::Split(Vec::new()), Tree::Leaf);
    }
    Tree::Split(node.children.iter().map(|c| shape(c, languages)).collect())
}

/// Reconstructs the proto-language of a family from its attested languages,
/// and says how near that comes.
#[must_use]
pub fn check(
    data: &ReconstructionData,
    laws: &SoundChangeData,
    root: &LanguageNode,
    analysis: &Analysis,
) -> Reconstruction {
    let attested = Attested {
        languages: analysis
            .languages
            .iter()
            .filter_map(|id| root.find(id))
            .map(|n| &n.language.lexicon)
            .collect(),
        tree: shape(root, &analysis.languages),
        cognates: analysis.cognate_sets.iter().map(|s| s.lexeme).collect(),
    };
    let words = reconstruct(data, laws, &attested);
    score(data, words, &root.language.lexicon)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::catalogue::PartOfSpeech;
    use crate::lexicon::{Lexeme, Origin};

    fn data() -> ReconstructionData {
        ReconstructionData {
            usual: 3,
            unusual: 5,
            per_feature: 1,
            loss: 5,
            insertion: 8,
            gap: 5,
        }
    }

    fn laws(rules: &[&str]) -> SoundChangeData {
        let rules: Vec<String> = rules.iter().map(|r| format!("{r:?}")).collect();
        toml::from_str(&format!(
            "min_affected_words = 1\nmax_interaction_examples = 1\n\
             harmony_broken = 0.0\npressures = []\n\
             [timing]\nepoch_years = 500\nlaws_per_epoch_min = 1\nlaws_per_epoch_max = 1\n\
             [stress_shift]\nper_millennium = 0.0\nlost_with_tone = 0.0\nmin_moved_words = 1\n\
             levelled_from = 100\nlevelled_per_millennium = 0.0\n\
             [sporadic]\nper_millennium = 0.0\nmost_per_mille = 0\ndissimilations = []\n\
             eased_per_millennium = 0.0\neased_most_per_mille = 0\n\
             [[laws]]\nname = \"a law\"\nkind = \"lenition\"\nweight = 1\nrules = [{}]\n",
            rules.join(", ")
        ))
        .expect("parses")
    }

    fn lexicon(words: &[&str]) -> Lexicon {
        let mut out = Lexicon {
            lexemes: Vec::new(),
            colour_stage: String::new(),
            kinship: BTreeMap::new(),
        };
        for (i, w) in words.iter().enumerate() {
            out.lexemes.push(Lexeme {
                id: LexemeId(u32::try_from(i).expect("small")),
                form: w.parse().expect("a word"),
                concepts: Vec::new(),
                pos: PartOfSpeech::Noun,
                origin: Origin::Inherited,
                built: None,
                gender: None,
                class: None,
            });
        }
        out
    }

    fn rebuilt(rules: &[&str], languages: &[&[&str]], tree: Tree) -> Vec<String> {
        let lexicons: Vec<Lexicon> = languages.iter().map(|l| lexicon(l)).collect();
        let attested = Attested {
            languages: lexicons.iter().collect(),
            tree,
            cognates: lexicons[0].lexemes.iter().map(|l| l.id).collect(),
        };
        reconstruct(&data(), &laws(rules), &attested)
            .iter()
            .map(|w| w.form.to_string())
            .collect()
    }

    #[test]
    fn a_usual_change_decides_between_two_languages() {
        let tree = Tree::Split(vec![Tree::Leaf(0), Tree::Leaf(1)]);
        // p > f is in the catalogue and f > p is not.
        let got = rebuilt(&["p > f"], &[&["fa.ta"], &["pa.ta"]], tree.clone());
        assert_eq!(got, ["pata"]);
        // A final vowel was lost rather than added.
        let got = rebuilt(&["p > f"], &[&["pat"], &["pa.ta"]], tree);
        assert_eq!(got, ["pata"]);
    }

    #[test]
    fn a_branch_counts_once_however_many_languages_it_has() {
        // Three close relatives share an f that arose once.
        let close = Tree::Split((0..3).map(Tree::Leaf).collect());
        let tree = Tree::Split(vec![close, Tree::Leaf(3), Tree::Leaf(4)]);
        let words: [&[&str]; 5] = [&["fa"], &["fa"], &["fa"], &["pa"], &["pa"]];
        assert_eq!(rebuilt(&["p > b"], &words, tree), ["pa"]);
    }

    #[test]
    fn like_languages_give_their_common_form() {
        let tree = Tree::Split(vec![Tree::Leaf(0), Tree::Leaf(1)]);
        let words: &[&str] = &["ka.ti", "stra.nu"];
        assert_eq!(
            rebuilt(&["p > f"], &[words, words], tree),
            ["kati", "stranu"]
        );
    }

    #[test]
    fn the_score_counts_sounds_and_phonemes() {
        let word = |i, form: &str| ReconstructedWord {
            lexeme: LexemeId(i),
            form: form.parse().expect("sounds"),
        };
        let words = vec![word(0, "pata"), word(1, "ku")];
        let got = score(&data(), words, &lexicon(&["fa.ta", "ku", "mi"]));
        assert_eq!((got.proto_words, got.exact), (3, 1));
        assert_eq!((got.segments, got.right), (6, 5));
        // f, a, t, k, u, m, i; of which all but f, m and i were found.
        assert_eq!((got.phonemes, got.phonemes_found), (7, 4));
        assert_eq!(got.phonemes_wrong.len(), 1);
        assert_eq!(got.mistakes.len(), 1);
    }
}
