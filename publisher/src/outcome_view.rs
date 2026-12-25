//! Which sounds a sound law turned into which, read off the words it changed.

use conlang_engine::phonology::segment::Segment;
use conlang_engine::phonology::word::Word;
use serde::Serialize;

/// The most outcomes given of one law.
const MAX_OUTCOMES: usize = 8;

/// Some sounds and what a law made of them, in IPA; nothing is "∅".
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Outcome {
    pub from: String,
    pub to: String,
    /// In how many words.
    pub words: usize,
}

/// What a law did, the commonest first.
#[derive(Debug, Default, Serialize)]
pub struct Outcomes {
    pub shown: Vec<Outcome>,
    /// How many more there are.
    pub more: usize,
}

type Change = (Vec<Segment>, Vec<Segment>);

/// The stretches in which two forms differ, by an alignment that changes as
/// few sounds as can be.
fn stretches(before: &[Segment], after: &[Segment]) -> Vec<Change> {
    let (n, m) = (before.len(), after.len());
    // The fewest changes that lead from the rest of one to that of the other.
    let mut cost = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..=n).rev() {
        for j in (0..=m).rev() {
            cost[i][j] = match (i < n, j < m) {
                (false, false) => 0,
                (true, false) => n - i,
                (false, true) => m - j,
                (true, true) => {
                    let replaced = cost[i + 1][j + 1] + usize::from(before[i] != after[j]);
                    replaced.min(cost[i + 1][j] + 1).min(cost[i][j + 1] + 1)
                }
            };
        }
    }
    let mut out = Vec::new();
    let mut run: Change = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        let here = cost[i][j];
        // A run goes on while that costs nothing, so that [iːj] > [ajj] is
        // iː > aj, not iː > a with a j out of nowhere.
        let open = run != (Vec::new(), Vec::new());
        if open && j < m && here == cost[i][j + 1] + 1 {
            run.1.push(after[j]);
            j += 1;
        } else if open && i < n && here == cost[i + 1][j] + 1 {
            run.0.push(before[i]);
            i += 1;
        } else if i < n && j < m && before[i] == after[j] && here == cost[i + 1][j + 1] {
            if run != (Vec::new(), Vec::new()) {
                out.push(std::mem::take(&mut run));
            }
            i += 1;
            j += 1;
        } else if i < n && j < m && here == cost[i + 1][j + 1] + 1 {
            run.0.push(before[i]);
            run.1.push(after[j]);
            i += 1;
            j += 1;
        } else if i < n && here == cost[i + 1][j] + 1 {
            run.0.push(before[i]);
            i += 1;
        } else {
            run.1.push(after[j]);
            j += 1;
        }
    }
    if run != (Vec::new(), Vec::new()) {
        out.push(run);
    }
    out
}

/// The changes of one word: sound by sound where each has its own outcome,
/// and as a whole where sounds merged, split or changed places.
fn changes(before: &Word, after: &Word) -> Vec<(String, String)> {
    let show = |sounds: &[Segment]| {
        if sounds.is_empty() {
            "∅".to_owned()
        } else {
            sounds.iter().map(ToString::to_string).collect()
        }
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for (from, to) in stretches(&before.segments(), &after.segments()) {
        let sorted = |s: &[Segment]| {
            let mut s = s.to_vec();
            s.sort();
            s
        };
        if from.len() == to.len() && sorted(&from) != sorted(&to) {
            let pairs = from.iter().zip(&to).filter(|(a, b)| a != b);
            out.extend(pairs.map(|(a, b)| (a.to_string(), b.to_string())));
        } else {
            out.push((show(&from), show(&to)));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// What a law did to the words it changed.
pub fn outcomes<'a>(words: impl Iterator<Item = (&'a Word, &'a Word)>) -> Outcomes {
    let mut all: Vec<Outcome> = Vec::new();
    for (before, after) in words {
        for (from, to) in changes(before, after) {
            match all.iter_mut().find(|o| o.from == from && o.to == to) {
                Some(o) => o.words += 1,
                None => all.push(Outcome { from, to, words: 1 }),
            }
        }
    }
    // The sort is stable: those equally common stay as the lexicon has them.
    all.sort_by_key(|o| std::cmp::Reverse(o.words));
    let more = all.len().saturating_sub(MAX_OUTCOMES);
    all.truncate(MAX_OUTCOMES);
    Outcomes { shown: all, more }
}

/// The places of up to `n` words that show between them as many of the
/// outcomes as they can, in the order of the words.
pub fn telling<'a>(words: impl Iterator<Item = (&'a Word, &'a Word)>, n: usize) -> Vec<usize> {
    let all: Vec<_> = words.map(|(b, a)| changes(b, a)).collect();
    let mut seen: Vec<&(String, String)> = Vec::new();
    let mut chosen: Vec<usize> = Vec::new();
    for (i, of_word) in all.iter().enumerate() {
        if chosen.len() < n && of_word.iter().any(|c| !seen.contains(&c)) {
            seen.extend(of_word);
            chosen.push(i);
        }
    }
    let rest = (0..all.len()).filter(|i| !chosen.contains(i));
    let rest: Vec<usize> = rest.take(n - chosen.len()).collect();
    chosen.extend(rest);
    chosen.sort_unstable();
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(s: &str) -> Word {
        s.parse().expect("a word")
    }

    fn read(pairs: &[(&str, &str)]) -> Vec<(String, String, usize)> {
        let words: Vec<_> = pairs.iter().map(|(a, b)| (word(a), word(b))).collect();
        let all = outcomes(words.iter().map(|(a, b)| (a, b)));
        let shown = all.shown.into_iter();
        shown.map(|o| (o.from, o.to, o.words)).collect()
    }

    fn is(from: &str, to: &str, words: usize) -> (String, String, usize) {
        (from.to_owned(), to.to_owned(), words)
    }

    #[test]
    fn each_sound_has_its_outcome() {
        assert_eq!(
            read(&[("ta.pa", "ta.ba"), ("a.ta", "a.da"), ("i.pi", "i.bi")]),
            [is("p", "b", 2), is("t", "d", 1)]
        );
        // Two neighbours that change are two changes.
        assert_eq!(
            read(&[("ap.ta", "ab.da")]),
            [is("p", "b", 1), is("t", "d", 1)]
        );
    }

    #[test]
    fn lost_merged_and_exchanged_sounds_are_told() {
        assert_eq!(read(&[("ta.ka", "tak")]), [is("a", "∅", 1)]);
        assert_eq!(read(&[("taj", "te")]), [is("aj", "e", 1)]);
        assert_eq!(read(&[("ti.ja", "taj.ja")]), [is("i", "aj", 1)]);
        assert_eq!(read(&[("as.ka", "ak.sa")]), [is("sk", "ks", 1)]);
    }

    #[test]
    fn examples_show_different_outcomes() {
        let words = [("a.pa", "a.ba"), ("i.pa", "i.ba"), ("a.ta", "a.da")];
        let words: Vec<_> = words.iter().map(|(a, b)| (word(a), word(b))).collect();
        let of = |n| telling(words.iter().map(|(a, b)| (a, b)), n);
        assert_eq!(of(2), [0, 2]);
        assert_eq!(of(5), [0, 1, 2]);
    }
}
