//! The guide to the romanization, one for the whole family.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::phonology::ipa::vowel_base;
use conlang_engine::phonology::orthography::{Romanization, base};
use conlang_engine::phonology::segment::{
    Airstream, Consonant, Manner, Phonation, Secondary, Segment, is_geminate,
};
use conlang_engine::phonology::word::Tone;
use conlang_engine::record::FamilyRecord;
use conlang_engine::scholarship::RomanizationHistory;
use conlang_engine::writing::Writing;
use serde::Serialize;

use crate::apparatus_view::{Cite, cite};
use crate::shared::{display_name, gloss_of};

/// A sound of at most this many languages has them named beside it.
const FEW: usize = 2;
/// How many letters with several values an earlier romanization is blamed for.
const MERGERS: usize = 4;

/// A letter that does not have the value of the same letter of the IPA.
#[derive(Debug, Serialize)]
pub struct LetterRow {
    pub letter: String,
    /// What the earlier romanization wrote, if there was one.
    pub earlier: Option<String>,
    pub ipa: String,
    /// The sound in words, as "voiceless velar fricative".
    pub sound: String,
    /// The languages that have it, if they are few.
    pub only: Vec<String>,
    /// Whether no language has it any more, and `only` are those whose
    /// spelling still shows it.
    pub old: bool,
}

/// A mark, shown on a letter of the family.
#[derive(Debug, Serialize)]
pub struct MarkRow {
    pub meaning: &'static str,
    pub letter: String,
    pub earlier: Option<String>,
    pub ipa: String,
}

/// An accent on a vowel.
#[derive(Debug, Serialize)]
pub struct ToneRow {
    pub letter: String,
    pub name: &'static str,
    pub chao: &'static str,
}

/// A word as each romanization writes it.
#[derive(Debug, Serialize)]
pub struct WordView {
    pub ipa: String,
    pub gloss: String,
    pub letters: String,
}

/// Two words that the earlier romanization wrote alike.
#[derive(Debug, Serialize)]
pub struct ConfusionView {
    pub language: String,
    pub spelling: String,
    pub words: Vec<WordView>,
}

/// A letter that stood for several sounds of the family.
#[derive(Debug, Serialize)]
pub struct Merger {
    pub letter: String,
    pub sounds: Vec<String>,
}

/// The romanization that was in use before, and what was wrong with it.
#[derive(Debug, Serialize)]
pub struct EarlierView {
    pub cite: Option<Cite>,
    /// Its age in years, rounded.
    pub age: u32,
    pub mergers: Vec<Merger>,
    /// What it did not write.
    pub unwritten: Vec<&'static str>,
    pub confusions: Vec<ConfusionView>,
}

#[derive(Debug, Serialize)]
pub struct RomanizationView {
    /// `standard`, `revised` or `proposed`.
    pub history: &'static str,
    /// Who set out the romanization of the book, if not its author.
    pub cite: Option<Cite>,
    pub earlier: Option<EarlierView>,
    /// Letters written as in the IPA.
    pub same: Vec<String>,
    pub consonants: Vec<LetterRow>,
    pub vowels: Vec<LetterRow>,
    pub marks: Vec<MarkRow>,
    pub tones: Vec<ToneRow>,
}

/// The sounds that a language's spelling shows, or once did.
fn written(w: &Writing) -> impl Iterator<Item = Segment> {
    let words = w.words.values().flat_map(|x| {
        let foreign = x.foreign.iter().flat_map(|f| f.letters.0.iter());
        x.once.iter().flat_map(|m| m.0.iter()).chain(foreign)
    });
    w.script.letters().into_iter().chain(words.copied())
}

/// A sound in words. What the marks of the scheme add is left out.
fn describe(seg: Segment) -> String {
    match seg {
        Segment::Vowel(v) => {
            let rounding = if v.rounded { "rounded" } else { "unrounded" };
            let (height, backness) = (v.height.label(), v.backness.label());
            format!("{height} {backness} {rounding} vowel")
        }
        Segment::Consonant(c) => {
            let mut words = Vec::new();
            if c.manner.is_obstruent() && c.airstream != Airstream::Implosive {
                let voiced = c.phonation.is_voiced();
                words.push(if voiced { "voiced" } else { "voiceless" });
            }
            words.push(c.place.label());
            if c.lateral {
                words.push("lateral");
            }
            words.push(match c.airstream {
                Airstream::Implosive => "implosive",
                _ => c.manner.label(),
            });
            words.join(" ")
        }
    }
}

/// The marks in use, each on the first sound of the family that has it and
/// no other mark, or else on the first that has it.
fn marks(
    scheme: &Romanization,
    earlier: Option<&Romanization>,
    sounds: &BTreeSet<Segment>,
) -> Vec<MarkRow> {
    type Test = fn(Segment) -> bool;
    fn consonant(s: Segment, test: impl Fn(Consonant) -> bool) -> bool {
        matches!(s, Segment::Consonant(c) if test(c))
    }
    let all: [(&'static str, Test); 8] = [
        ("long vowel", |s| matches!(s, Segment::Vowel(v) if v.long)),
        ("nasal vowel", |s| matches!(s, Segment::Vowel(v) if v.nasal)),
        ("long consonant", is_geminate),
        ("aspirated", |s| {
            consonant(s, |c| c.phonation == Phonation::Aspirated)
        }),
        ("breathy voiced", |s| {
            consonant(s, |c| c.phonation == Phonation::Breathy)
        }),
        ("ejective", |s| {
            consonant(s, |c| c.airstream == Airstream::Ejective)
        }),
        ("labialized", |s| {
            consonant(s, |c| c.secondary == Secondary::Labialized)
        }),
        ("palatalized", |s| {
            consonant(s, |c| c.secondary == Secondary::Palatalized)
        }),
    ];
    let count = |s: Segment| all.iter().filter(|(_, test)| test(s)).count();
    // A stop shows a mark best.
    let stop = |s: Segment| consonant(s, |c| c.manner == Manner::Stop);
    all.iter()
        .filter_map(|&(meaning, test)| {
            let having = sounds.iter().copied().filter(|&s| test(s));
            let s = having.min_by_key(|&s| (count(s), !stop(s), s))?;
            Some(MarkRow {
                meaning,
                letter: scheme.spell(s),
                earlier: earlier.map(|e| e.spell(s)),
                ipa: s.to_string(),
            })
        })
        .collect()
}

/// What the earlier romanization did wrong with these sounds.
fn earlier_view(
    record: &FamilyRecord,
    sounds: &BTreeSet<Segment>,
    tonal: bool,
) -> Option<EarlierView> {
    let earlier = record.scholarship.romanization.earlier()?;
    let scheme = &earlier.scheme;
    let mut values: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in sounds.iter().copied().map(base).collect::<BTreeSet<_>>() {
        values
            .entry(scheme.spell(s))
            .or_default()
            .push(s.to_string());
    }
    let mut mergers: Vec<Merger> = values
        .into_iter()
        .filter(|(_, sounds)| sounds.len() > 1)
        .map(|(letter, sounds)| Merger { letter, sounds })
        .collect();
    mergers.sort_by_key(|m| std::cmp::Reverse(m.sounds.len()));
    mergers.truncate(MERGERS);
    let has = |test: fn(Segment) -> bool| sounds.iter().any(|&s| test(s));
    let m = &scheme.marks;
    let unwritten = [
        (
            m.long_vowel.is_empty() && has(|s| matches!(s, Segment::Vowel(v) if v.long)),
            "the length of vowels",
        ),
        (
            m.aspirated.is_empty()
                && has(
                    |s| matches!(s, Segment::Consonant(c) if c.phonation == Phonation::Aspirated),
                ),
            "aspiration",
        ),
        (
            m.ejective.is_empty()
                && has(
                    |s| matches!(s, Segment::Consonant(c) if c.airstream == Airstream::Ejective),
                ),
            "ejectives",
        ),
        (tonal, "tone"),
    ];
    let nodes = record.root.nodes();
    let confusions = earlier.confusions.iter().filter_map(|c| {
        let node = nodes.iter().find(|n| n.id == c.language)?;
        let l = &node.language;
        let word = |id| {
            let x = l.lexicon.get(id)?;
            Some(WordView {
                ipa: x.form.to_string(),
                gloss: gloss_of(record, l, id),
                letters: l.orthography.spell(&x.form),
            })
        };
        Some(ConfusionView {
            language: display_name(node),
            spelling: c.spelling.clone(),
            words: c.words.iter().copied().filter_map(word).collect(),
        })
    });
    let cite = cite(record, earlier.work);
    let year = cite.as_ref().map_or(0, |c| c.year);
    Some(EarlierView {
        age: (record.scholarship.year.saturating_sub(year) + 5) / 10 * 10,
        cite,
        mergers,
        unwritten: unwritten
            .into_iter()
            .filter_map(|(so, what)| so.then_some(what))
            .collect(),
        confusions: confusions.collect(),
    })
}

pub fn build(record: &FamilyRecord) -> RomanizationView {
    let scheme = &record.romanization;
    let history = &record.scholarship.romanization;
    let before = history.earlier().map(|e| &e.scheme);
    let mut spoken: BTreeMap<Segment, Vec<String>> = BTreeMap::new();
    let mut old: BTreeMap<Segment, Vec<String>> = BTreeMap::new();
    let mut sounds: BTreeSet<Segment> = BTreeSet::new();
    let mut tones: BTreeSet<Tone> = BTreeSet::new();
    let nodes = record.root.nodes();
    let family = nodes.iter().map(|n| {
        let l = &n.language;
        tones.extend(&l.phonology.prosody.tones);
        (display_name(n), &l.phonology.inventory, l.writing.as_ref())
    });
    let family: Vec<_> = family.collect();
    let outside = record.outsiders.iter();
    let outside = outside.map(|l| (l.name.clone(), &l.inventory, l.writing.as_ref()));
    for (name, inventory, writing) in family.into_iter().chain(outside) {
        let shown: BTreeSet<Segment> = writing.into_iter().flat_map(written).collect();
        sounds.extend(inventory.all().chain(shown.iter().copied()));
        for s in inventory.all().map(base).collect::<BTreeSet<_>>() {
            spoken.entry(s).or_default().push(name.clone());
        }
        for s in shown.into_iter().map(base).collect::<BTreeSet<_>>() {
            old.entry(s).or_default().push(name.clone());
        }
    }
    let mut view = RomanizationView {
        history: match history {
            RomanizationHistory::Standard { .. } => "standard",
            RomanizationHistory::Revised { .. } => "revised",
            RomanizationHistory::Proposed { .. } => "proposed",
        },
        cite: history.work().and_then(|w| cite(record, w)),
        earlier: earlier_view(record, &sounds, !tones.is_empty()),
        same: Vec::new(),
        consonants: Vec::new(),
        vowels: Vec::new(),
        marks: marks(scheme, before, &sounds),
        tones: Vec::new(),
    };
    for s in sounds.iter().copied().map(base).collect::<BTreeSet<_>>() {
        let (letter, ipa) = (scheme.spell(s), s.to_string());
        let earlier = before.map(|e| e.spell(s));
        let (names, is_old) = match (spoken.remove(&s), old.remove(&s)) {
            (Some(names), _) => (names, false),
            (None, names) => (names.unwrap_or_default(), true),
        };
        // The IPA has a letter of its own for g.
        let as_before = earlier.as_ref().is_none_or(|e| *e == letter);
        if letter == ipa.replace('ɡ', "g") && as_before && names.len() > FEW && !is_old {
            view.same.push(letter);
            continue;
        }
        let row = LetterRow {
            letter,
            earlier,
            ipa,
            sound: describe(s),
            only: if names.len() <= FEW {
                names
            } else {
                Vec::new()
            },
            old: is_old,
        };
        if s.is_vowel() {
            view.vowels.push(row);
        } else {
            view.consonants.push(row);
        }
    }
    view.same.sort();
    // Tones are shown on the family's first plain vowel, /a/ if it has one.
    let vowels = sounds.iter().copied().filter(|s| s.is_vowel()).map(base);
    let bearer = vowels.min_by_key(|&s| match s {
        Segment::Vowel(v) => (vowel_base(v) != Some("a"), s),
        Segment::Consonant(_) => (true, s),
    });
    if let Some(v) = bearer {
        view.tones.extend(tones.into_iter().map(|t| ToneRow {
            letter: scheme.spell(v).chars().chain(t.accent()).collect(),
            name: t.label(),
            chao: t.chao(),
        }));
    }
    view
}
