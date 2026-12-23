//! The charts of a language's sounds, its syllable template and its stress.

use conlang_engine::phonology::catalogue::StressRule;
use conlang_engine::phonology::segment::{Backness, Height, Manner, Place, Segment};
use conlang_engine::record::Language;

use crate::shared::{Row, Table};

fn place_order(p: Place) -> usize {
    Place::ALL.iter().position(|x| *x == p).unwrap_or(0)
}

pub fn consonant_chart(lang: &Language) -> Table {
    let cons: Vec<_> = lang
        .phonology
        .inventory
        .consonants
        .iter()
        .filter_map(|s| s.consonant().map(|c| (*s, c)))
        .collect();
    let mut places: Vec<Place> = cons.iter().map(|(_, c)| c.place).collect();
    places.sort_by_key(|p| place_order(*p));
    places.dedup();
    let mut rows = Vec::new();
    for manner in Manner::ALL {
        for lateral in [false, true] {
            let in_row: Vec<_> = cons
                .iter()
                .filter(|(_, c)| c.manner == manner && c.lateral == lateral)
                .collect();
            if in_row.is_empty() {
                continue;
            }
            let label = if lateral {
                format!("lateral {}", manner.label())
            } else {
                manner.label().to_owned()
            };
            let cells = places
                .iter()
                .map(|p| {
                    let mut segs: Vec<Segment> = in_row
                        .iter()
                        .filter(|(_, c)| c.place == *p)
                        .map(|(s, _)| *s)
                        .collect();
                    segs.sort_by_key(|s| {
                        s.consonant().map(|c| {
                            (
                                c.phonation.is_voiced(),
                                c.airstream,
                                c.phonation,
                                c.secondary,
                                c.long,
                            )
                        })
                    });
                    segs.iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            rows.push(Row { label, cells });
        }
    }
    Table {
        header: places.iter().map(|p| p.label().to_owned()).collect(),
        rows,
    }
}

pub fn vowel_chart(lang: &Language) -> Table {
    let qualities: Vec<_> = lang
        .phonology
        .inventory
        .vowels
        .iter()
        .filter_map(|s| s.vowel())
        .filter(|v| !v.long && !v.nasal)
        .collect();
    let rows = Height::ALL
        .iter()
        .filter(|h| qualities.iter().any(|v| v.height == **h))
        .map(|h| Row {
            label: h.label().to_owned(),
            cells: Backness::ALL
                .iter()
                .map(|b| {
                    let mut vs: Vec<_> = qualities
                        .iter()
                        .filter(|v| v.height == *h && v.backness == *b)
                        .collect();
                    vs.sort_by_key(|v| v.rounded);
                    vs.iter()
                        .map(|v| Segment::Vowel(**v).to_string())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect(),
        })
        .collect();
    Table {
        header: Backness::ALL.iter().map(|b| b.label().to_owned()).collect(),
        rows,
    }
}

pub fn template(lang: &Language) -> String {
    let pt = &lang.phonology.phonotactics;
    let mut s = String::new();
    for i in 0..pt.max_onset {
        s.push_str(if i == 0 && pt.onset_required {
            "C"
        } else {
            "(C)"
        });
    }
    s.push('V');
    for _ in 0..pt.max_coda {
        s.push_str("(C)");
    }
    s
}

pub fn stress_text(rule: Option<StressRule>) -> String {
    match rule {
        None => "There is no contrastive word stress.".to_owned(),
        Some(StressRule::Initial) => "Stress falls on the first syllable of the word.".to_owned(),
        Some(StressRule::Second) => "Stress falls on the second syllable of the word.".to_owned(),
        Some(StressRule::Penultimate) => "Stress falls on the penultimate syllable.".to_owned(),
        Some(StressRule::Final) => "Stress falls on the final syllable.".to_owned(),
        Some(StressRule::Antepenultimate) => "Stress falls on the antepenultimate syllable.".to_owned(),
        Some(StressRule::WeightSensitive) => "Stress is weight-sensitive, as in Latin: it falls on the penultimate syllable if that syllable is heavy (closed or with a long vowel), and otherwise on the antepenultimate.".to_owned(),
        Some(StressRule::Lexical) => "Stress is lexical: its position must be learnt for each word, and it is marked in the transcriptions.".to_owned(),
    }
}
