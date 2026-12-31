//! The charts of a language's sounds, its syllable template and its stress.

use std::collections::BTreeSet;

use conlang_engine::grammar::{Exponent, Placement};
use conlang_engine::lexicon::Lexeme;
use conlang_engine::phonology::catalogue::{HarmonyFeature, Side};
use conlang_engine::phonology::catalogue::{RhythmOrigin, StressRule};
use conlang_engine::phonology::harmony::Harmony;
use conlang_engine::phonology::prosody::Rhythm;
use conlang_engine::phonology::segment::{Backness, Height, Manner, Place, Segment, is_geminate};
use conlang_engine::phonology::tone::{NamedToneRule, ToneRule, tones_of};
use conlang_engine::phonology::word::{Morph, Word};
use conlang_engine::record::{FamilyRecord, Language};
use conlang_engine::statistics::{Contrast, PhonemeCount};
use serde::Serialize;

use crate::notation;
use crate::shared::{Row, Table, affix_form, gloss_of, glosses};

/// How many minimal pairs are shown for one kind of contrast.
const PAIRS_PER_CONTRAST: usize = 2;
/// How many of the commonest consonants and vowels are named.
const COMMONEST: usize = 5;
/// In how many words a phoneme that is called marginal occurs at most.
const MARGINAL: usize = 2;

/// A phoneme and its share of all phonemes in the lexicon.
#[derive(Debug, Serialize)]
pub struct Share {
    pub ipa: String,
    pub count: u32,
    /// In percent, to one decimal.
    pub percent: String,
}

/// Two words that show a contrast.
#[derive(Debug, Serialize)]
pub struct PairView {
    pub contrast: String,
    /// The two sounds or tones; empty for stress.
    pub sounds: Vec<String>,
    pub words: [String; 2],
    pub glosses: [String; 2],
    pub exact: bool,
}

/// What the lexicon shows of the phonemes.
#[derive(Debug, Serialize)]
pub struct StatisticsView {
    pub total: u32,
    /// Every phoneme that occurs in the lexicon, commonest first.
    pub shares: Vec<Share>,
    pub consonants: Vec<Share>,
    pub vowels: Vec<Share>,
    /// Phonemes that hardly any word has, with the glosses of those that do.
    pub marginal: Vec<(String, Vec<String>)>,
    /// Consonants that begin no word of the lexicon, and those that end
    /// none, where any consonant ends a word.
    pub never_initial: Vec<String>,
    pub never_final: Vec<String>,
    /// The only consonants that end a word, where they are few.
    pub only_final: Vec<String>,
    pub pairs: Vec<PairView>,
    pub near_pairs: bool,
}

/// The phonemes that only one or two words of the lexicon have.
fn marginal(record: &FamilyRecord, lang: &Language) -> Vec<(String, Vec<String>)> {
    let counts = lang.statistics.phonemes.iter();
    // A phoneme occurs at least as often as there are words that have it.
    let rare = counts.filter(|c| c.count > 0);
    rare.filter_map(|c| {
        let words = lang.lexicon.lexemes.iter();
        let mut words = words.filter(|l| l.form.segments().contains(&c.phoneme));
        let found: Vec<_> = words.by_ref().take(MARGINAL).collect();
        let glosses = found.iter().map(|l| glosses(record, &l.concepts));
        words
            .next()
            .is_none()
            .then(|| (c.phoneme.to_string(), glosses.collect()))
    })
    .collect()
}

pub fn statistics(record: &FamilyRecord, lang: &Language) -> StatisticsView {
    let s = &lang.statistics;
    let mut order: Vec<&PhonemeCount> = s.phonemes.iter().filter(|c| c.count > 0).collect();
    order.sort_by_key(|c| std::cmp::Reverse(c.count));
    let share = |c: &&PhonemeCount| {
        let tenths =
            (u64::from(c.count) * 1000 + u64::from(s.total / 2)) / u64::from(s.total.max(1));
        Share {
            ipa: c.phoneme.to_string(),
            count: c.count,
            percent: format!("{}.{}", tenths / 10, tenths % 10),
        }
    };
    let commonest = |vowels: bool| {
        let of_kind = order.iter().filter(|c| c.phoneme.is_vowel() == vowels);
        of_kind.take(COMMONEST).map(share).collect()
    };
    let consonants = || {
        s.phonemes
            .iter()
            .filter(|c| c.count > 0 && !c.phoneme.is_vowel())
    };
    let names = |test: &dyn Fn(&PhonemeCount) -> bool| -> Vec<String> {
        consonants()
            .filter(|c| test(c))
            .map(|c| c.phoneme.to_string())
            .collect()
    };
    let last = names(&|c| c.last > 0);
    let never_final = names(&|c| c.last == 0);
    // The shorter list says it.
    let few = !last.is_empty() && last.len() < never_final.len();
    let mut shown: Vec<Contrast> = Vec::new();
    let mut pairs = Vec::new();
    // Exact pairs come first within each contrast.
    let mut by_contrast: Vec<_> = s.pairs.iter().collect();
    by_contrast.sort_by_key(|p| (p.contrast, !p.exact));
    for p in by_contrast {
        let already = shown.iter().filter(|c| **c == p.contrast).count();
        if already == PAIRS_PER_CONTRAST {
            continue;
        }
        shown.push(p.contrast);
        let sounds = match (p.sounds, p.tones) {
            (Some(s), _) => s.iter().map(ToString::to_string).collect(),
            (_, Some(t)) => t.iter().map(|t| t.chao().to_owned()).collect(),
            _ => Vec::new(),
        };
        pairs.push(PairView {
            contrast: p.contrast.label().to_owned(),
            sounds,
            words: p.words.map(|id| {
                let word = lang.lexicon.get(id);
                word.map(|l| l.form.to_string()).unwrap_or_default()
            }),
            glosses: p.words.map(|id| gloss_of(record, lang, id)),
            exact: p.exact,
        });
    }
    StatisticsView {
        total: s.total,
        shares: order.iter().map(share).collect(),
        consonants: commonest(false),
        vowels: commonest(true),
        marginal: marginal(record, lang),
        never_initial: names(&|c| c.initial == 0),
        never_final: if few || last.is_empty() {
            Vec::new()
        } else {
            never_final
        },
        only_final: if few { last } else { Vec::new() },
        near_pairs: pairs.iter().any(|p| !p.exact),
        pairs,
    }
}

/// The long consonants, and whether each stands between vowels in every
/// word of the lexicon.
#[derive(Debug, Serialize)]
pub struct GeminatesView {
    pub sounds: Vec<String>,
    pub between_vowels: bool,
}

pub fn geminates(lang: &Language) -> GeminatesView {
    let long = lang.phonology.inventory.consonants.iter();
    let between = |segs: &[Segment]| {
        let vowel = |i: Option<usize>| i.and_then(|i| segs.get(i)).is_some_and(|s| s.is_vowel());
        let mut places = segs.iter().enumerate().filter(|(_, s)| is_geminate(**s));
        places.all(|(i, _)| vowel(i.checked_sub(1)) && vowel(Some(i + 1)))
    };
    GeminatesView {
        sounds: long
            .filter(|s| is_geminate(**s))
            .map(ToString::to_string)
            .collect(),
        between_vowels: lang
            .lexicon
            .lexemes
            .iter()
            .all(|l| between(&l.form.segments())),
    }
}

/// A language's vowel harmony, or what a lost one left in its affixes.
#[derive(Debug, Serialize)]
pub struct HarmonyView {
    /// Whether it is still a rule.
    pub alive: bool,
    pub feature: &'static str,
    pub first: Vec<String>,
    pub second: Vec<String>,
    pub neutral: Vec<String>,
    /// The set whose affixes stems of neutral vowels take, if any stem has
    /// only those.
    pub default: Option<&'static str>,
    /// Some roots of each set, with their glosses.
    pub examples: [Vec<[String; 2]>; 2],
    /// Affixes with two shapes: gloss, and the form for each set.
    pub affixes: Vec<[String; 3]>,
    /// How many words take the second shapes, of how many.
    pub second_words: usize,
    pub words: usize,
}

/// How many roots of each set, and how many affixes, are shown.
const HARMONY_EXAMPLES: usize = 3;

pub fn harmony(record: &FamilyRecord, lang: &Language) -> Option<HarmonyView> {
    let harmony = lang.phonology.harmony.as_ref();
    let morphology = &lang.grammar.morphology;
    let edge = |e: &Exponent, m: &Morph| match e.placement {
        Placement::Prefix => format!("{}-", affix_form(m)),
        _ => format!("-{}", affix_form(m)),
    };
    let affixes: Vec<[String; 3]> = morphology
        .exponents
        .iter()
        .filter_map(|e| {
            let other = e.alternant.as_ref()?;
            Some([e.gloss(), edge(e, &e.form), edge(e, other)])
        })
        .take(HARMONY_EXAMPLES)
        .collect();
    if harmony.is_none() && affixes.is_empty() {
        return None;
    }
    let words = &lang.lexicon.lexemes;
    let second = |l: &&Lexeme| morphology.takes_second(harmony, l);
    // The words with the most vowels show it best.
    let examples = |want: bool| {
        let telling = |l: &&Lexeme| {
            harmony.is_none_or(|h| {
                let segs = l.form.segments();
                segs.iter().filter(|s| h.side(**s).is_some()).count() > 1
            })
        };
        let of_side = words.iter().filter(|l| second(l) == want);
        of_side
            .filter(telling)
            .take(HARMONY_EXAMPLES)
            .map(|l| [l.form.to_string(), glosses(record, &l.concepts)])
            .collect()
    };
    let names = |set: fn(&Harmony) -> &Vec<Segment>| -> Vec<String> {
        let vowels = harmony.map(|h| set(h).iter().map(ToString::to_string).collect());
        vowels.unwrap_or_default()
    };
    let neutral_word = |h: &&Harmony| {
        words
            .iter()
            .any(|l| l.form.segments().iter().all(|s| h.side(*s).is_none()))
    };
    Some(HarmonyView {
        alive: harmony.is_some(),
        feature: match harmony.map(|h| h.feature) {
            Some(HarmonyFeature::Backness) => "backness",
            Some(HarmonyFeature::Rounding) => "rounding",
            Some(HarmonyFeature::TongueRoot) => "tongue_root",
            None => "",
        },
        first: names(|h| &h.first),
        second: names(|h| &h.second),
        neutral: names(|h| &h.neutral),
        default: harmony.filter(neutral_word).map(|h| match h.default {
            Side::First => "first",
            Side::Second => "second",
        }),
        examples: [examples(false), examples(true)],
        affixes,
        second_words: words.iter().filter(|l| second(l)).count(),
        words: words.len(),
    })
}

fn place_order(p: Place) -> usize {
    Place::ALL.iter().position(|x| *x == p).unwrap_or(0)
}

/// The most clusters that are given as a list in the text.
const LISTED: usize = 12;

/// The clusters of a syllable margin.
#[derive(Debug, Serialize)]
pub struct ClustersView {
    pub count: usize,
    /// Those of two consonants by the first, in the rows, and the second, if
    /// they are too many for a list. A cell is filled if there is such a
    /// cluster.
    pub table: Option<Table>,
    /// The others, or all of them.
    pub listed: Vec<String>,
}

/// Lays out the clusters among some syllable margins.
pub fn clusters(margins: &[Vec<Segment>]) -> ClustersView {
    let all: Vec<&[Segment]> = (margins.iter().map(Vec::as_slice))
        .filter(|c| c.len() > 1)
        .collect();
    let pairs: BTreeSet<(Segment, Segment)> = (all.iter())
        .filter_map(|c| match c {
            [first, second] => Some((*first, *second)),
            _ => None,
        })
        .collect();
    let tabulated = pairs.len() > LISTED;
    let table = tabulated.then(|| {
        let firsts: BTreeSet<Segment> = pairs.iter().map(|p| p.0).collect();
        let seconds: BTreeSet<Segment> = pairs.iter().map(|p| p.1).collect();
        let cell = |first, second| {
            let there = pairs.contains(&(first, second));
            if there { "+" } else { "" }.to_owned()
        };
        Table {
            header: seconds.iter().map(ToString::to_string).collect(),
            rows: (firsts.iter())
                .map(|&first| Row {
                    label: first.to_string(),
                    cells: seconds.iter().map(|&s| cell(first, s)).collect(),
                })
                .collect(),
        }
    });
    let spelled = |c: &&[Segment]| c.iter().map(ToString::to_string).collect::<String>();
    ClustersView {
        count: all.len(),
        table,
        listed: (all.iter())
            .filter(|c| !tabulated || c.len() > 2)
            .map(spelled)
            .collect(),
    }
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

/// The vowels by height and backness, the long and the nasal ones too: some
/// have no short oral partner that could stand for them.
pub fn vowel_chart(lang: &Language) -> Table {
    let qualities: Vec<_> = lang
        .phonology
        .inventory
        .vowels
        .iter()
        .filter_map(|s| s.vowel())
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
                    vs.sort_by_key(|v| (v.rounded, v.nasal, v.long));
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

/// The secondary stress, with a word that shows it.
#[derive(Debug, Serialize)]
pub struct RhythmView {
    pub text: String,
    pub example: String,
    pub gloss: String,
}

/// A tone rule, with a word that shows it.
#[derive(Debug, Serialize)]
pub struct ToneRuleView {
    pub name: String,
    pub rule: String,
    /// A word that this rule changes and no other does, if there is one: its
    /// gloss, and its phonemic and phonetic form.
    pub example: Option<[String; 3]>,
}

pub fn tone_rules(record: &FamilyRecord, lang: &Language) -> Vec<ToneRuleView> {
    let rules = &lang.phonology.prosody.tone_rules;
    let example = |rule: &ToneRule| {
        let shows = |form: &Word| {
            let tones = tones_of(form);
            let said = rules.iter().fold(tones.clone(), |t, r| r.rule.apply(&t));
            said != tones && said == rule.apply(&tones)
        };
        let l = lang.lexicon.lexemes.iter().find(|l| shows(&l.form))?;
        let said = lang.renderings.get(&l.id.0)?.surface.as_ref()?;
        Some([
            gloss_of(record, lang, l.id),
            l.form.to_string(),
            said.to_string(),
        ])
    };
    let view = |r: &NamedToneRule| ToneRuleView {
        name: r.name.clone(),
        rule: notation::tone_rule(r.rule),
        example: example(&r.rule),
    };
    rules.iter().map(view).collect()
}

/// Where a rhythm puts secondary stress, as the end of a sentence.
pub fn rhythm_text(r: Rhythm) -> String {
    let count = match (r.from, r.spares_final) {
        (RhythmOrigin::Main, _) => "counting from the main stress",
        (RhythmOrigin::Start, _) => "counting from the first, except next to the main stress",
        (RhythmOrigin::End, false) => "counting back from the last, except next to the main stress",
        (RhythmOrigin::End, true) => {
            "counting back from the last but one, except next to the main stress"
        }
    };
    let spared = r.spares_final && r.from != RhythmOrigin::End;
    let end = if spared {
        ", but never on the last"
    } else {
        ""
    };
    format!("every second syllable, {count}{end}")
}

pub fn rhythm(record: &FamilyRecord, lang: &Language) -> Option<RhythmView> {
    let r = lang.phonology.prosody.secondary?;
    // The word that shows it best: the first with the most of it.
    let words = lang.lexicon.lexemes.iter();
    let (id, said) = words
        .filter_map(|l| Some((l.id, lang.renderings.get(&l.id.0)?.surface.as_ref()?)))
        .rev()
        .max_by_key(|(_, w)| w.secondary.len())?;
    Some(RhythmView {
        text: rhythm_text(r),
        example: said.to_string(),
        gloss: gloss_of(record, lang, id),
    })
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
