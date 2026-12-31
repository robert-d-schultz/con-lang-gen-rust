//! An inscription for each extinct language: a few sentences of its text as
//! they stand on some object, line by line, with the damage that time has
//! done. Which signs are lost is drawn here and kept in the record.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::Inscriptions;
use super::script::Nib;
use crate::rng::Stream;

/// A sign with its marks, as it stands in an inscription.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InscribedSign {
    /// In the script's own characters.
    pub text: String,
    /// What it shows, romanized.
    pub reading: String,
    /// Whether it can no longer be read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lost: bool,
}

/// A word of an inscription.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InscribedWord {
    /// Its sentence in the language's text, and its place there, both
    /// counted from 0.
    pub sentence: usize,
    pub word: usize,
    /// The line it stands in, counted from 0.
    pub line: usize,
    pub signs: Vec<InscribedSign>,
}

/// A text on some object, with gaps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Inscription {
    /// What it is written on, as named in the data.
    pub support: String,
    /// The date of the language it is in.
    pub date_bp: u32,
    pub words: Vec<InscribedWord>,
}

/// The signs of the words of each sentence of a text: a word's place and its
/// signs. Words that are not written are left out.
pub(super) type Text = Vec<Vec<(usize, Vec<InscribedSign>)>>;

/// Sets a passage of a text in lines on something that its tool can write on,
/// and damages it. `None` for a language without a text.
pub(super) fn draw(
    d: &Inscriptions,
    nib: Nib,
    text: &Text,
    date_bp: u32,
    rng: &mut Stream,
) -> Option<Inscription> {
    let support = rng.choose_weighted(&d.supports, |s| s.weight(nib))?;
    let support = support.name.clone();
    let draw = |[lo, hi]: [u32; 2], rng: &mut Stream| {
        usize::try_from(rng.range_inclusive(lo, hi)).unwrap_or(1)
    };
    let n = draw(d.sentences, rng).min(text.len());
    let first = rng.index(text.len() - n + 1);
    let width = draw(d.signs_per_line, rng);
    let mut words: Vec<InscribedWord> = Vec::new();
    let (mut line, mut filled) = (0, 0);
    for (sentence, written) in text.iter().enumerate().skip(first).take(n) {
        for (word, signs) in written {
            if filled > 0 && filled + signs.len() > width {
                (line, filled) = (line + 1, 0);
            }
            filled += signs.len();
            words.push(InscribedWord {
                sentence,
                word: *word,
                line,
                signs: signs.clone(),
            });
        }
    }

    // The signs of each line, as places among the words.
    let mut lines: Vec<Vec<(usize, usize)>> = vec![Vec::new(); line + 1];
    for (k, w) in words.iter().enumerate() {
        lines[w.line].extend((0..w.signs.len()).map(|s| (k, s)));
    }
    let all: usize = lines.iter().map(Vec::len).sum();
    if all == 0 {
        return None;
    }
    let mut left = (all * d.most_lost_percent / 100).max(1);
    let mut lose = |words: &mut Vec<InscribedWord>, places: &[(usize, usize)]| {
        for &(word, sign) in places {
            let lost = &mut words[word].signs[sign].lost;
            if !*lost && left > 0 {
                *lost = true;
                left -= 1;
            }
        }
    };
    // A corner that has broken off takes less of each line further in.
    if rng.chance(d.corner) {
        let (below, at_end) = (rng.index(2) == 0, rng.index(2) == 0);
        let mut size = draw(d.corner_signs, rng);
        let mut depth = 0;
        while size > 0 && depth < lines.len() {
            let row = if below {
                lines.len() - 1 - depth
            } else {
                depth
            };
            let n = size.min(lines[row].len());
            let part = if at_end {
                &lines[row][lines[row].len() - n..]
            } else {
                &lines[row][..n]
            };
            lose(&mut words, part);
            size = size.saturating_sub(2);
            depth += 1;
        }
    }
    for _ in 0..draw(d.gaps, rng) {
        let line = &lines[rng.index(lines.len())];
        if line.is_empty() {
            continue;
        }
        let from = rng.index(line.len());
        let to = (from + draw(d.gap_signs, rng)).min(line.len());
        lose(&mut words, &line[from..to]);
    }
    Some(Inscription {
        support,
        date_bp,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    /// Whatever is drawn, something is lost, no more than allowed, and no
    /// line but one with a single long word is too full.
    #[test]
    fn damage_keeps_within_its_limits() {
        let cat = Catalogue::load_default().expect("data loads");
        let d = &cat.writing.inscriptions;
        let sign = |k: usize| InscribedSign {
            text: "x".to_owned(),
            reading: k.to_string(),
            lost: false,
        };
        let mut corners = 0;
        for seed in 0..2000 {
            let mut rng = Stream::new(Seed(seed), "test/inscription");
            let sentence = |n: usize| {
                (0..n)
                    .map(|w| (w, (0..=w % 6).map(sign).collect()))
                    .collect()
            };
            let text: Text = (0..6)
                .map(|s| sentence(1 + (s + rng.index(5)) % 7))
                .collect();
            let nib = *rng.choose(&Nib::ALL).expect("some");
            let i = draw(d, nib, &text, 1000, &mut rng).expect("there is a text");
            assert!(nib == Nib::Wedge || !i.support.contains("clay"), "{nib:?}");
            let n: usize = i.words.iter().map(|w| w.signs.len()).sum();
            let signs = || i.words.iter().flat_map(|w| &w.signs);
            let lost = signs().filter(|s| s.lost).count();
            assert!(lost > 0 && lost <= (n * d.most_lost_percent / 100).max(1));
            let sentences = i.words[i.words.len() - 1].sentence - i.words[0].sentence + 1;
            assert!(
                (d.sentences[0]..=d.sentences[1]).contains(&u32::try_from(sentences).expect("few"))
            );
            let lines = i.words[i.words.len() - 1].line;
            for line in 0..=lines {
                let words = i.words.iter().filter(|w| w.line == line);
                let filled: usize = words.map(|w| w.signs.len()).sum();
                assert!(filled > 0 && filled <= usize::try_from(d.signs_per_line[1]).expect("few"));
            }
            let first = i.words[0].signs[0].lost;
            corners += usize::from(first);
        }
        assert!((100..1000).contains(&corners), "{corners}");
    }
}
