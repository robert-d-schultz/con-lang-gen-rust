//! The guide to the romanization, one for the whole family.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::phonology::ipa::vowel_base;
use conlang_engine::phonology::orthography::{Romanization, base};
use conlang_engine::phonology::segment::{
    Airstream, Consonant, Manner, Phonation, Secondary, Segment, is_geminate,
};
use conlang_engine::phonology::word::Tone;
use conlang_engine::record::FamilyRecord;
use conlang_engine::writing::Writing;
use serde::Serialize;

use crate::shared::display_name;

/// A sound of at most this many languages has them named beside it.
const FEW: usize = 2;

/// A letter that does not have the value of the same letter of the IPA.
#[derive(Debug, Serialize)]
pub struct LetterRow {
    pub letter: String,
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
    pub ipa: String,
}

/// An accent on a vowel.
#[derive(Debug, Serialize)]
pub struct ToneRow {
    pub letter: String,
    pub name: &'static str,
    pub chao: &'static str,
}

#[derive(Debug, Serialize)]
pub struct RomanizationView {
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
fn marks(scheme: &Romanization, sounds: &BTreeSet<Segment>) -> Vec<MarkRow> {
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
                ipa: s.to_string(),
            })
        })
        .collect()
}

pub fn build(record: &FamilyRecord) -> RomanizationView {
    let scheme = &record.romanization;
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
        same: Vec::new(),
        consonants: Vec::new(),
        vowels: Vec::new(),
        marks: marks(scheme, &sounds),
        tones: Vec::new(),
    };
    for s in sounds.iter().copied().map(base).collect::<BTreeSet<_>>() {
        let (letter, ipa) = (scheme.spell(s), s.to_string());
        let (names, is_old) = match (spoken.remove(&s), old.remove(&s)) {
            (Some(names), _) => (names, false),
            (None, names) => (names.unwrap_or_default(), true),
        };
        // The IPA has a letter of its own for g.
        if letter == ipa.replace('ɡ', "g") && names.len() > FEW && !is_old {
            view.same.push(letter);
            continue;
        }
        let row = LetterRow {
            letter,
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
