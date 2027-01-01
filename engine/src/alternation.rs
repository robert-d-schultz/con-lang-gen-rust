//! Alternations: how morphemes change where they meet.
//!
//! Nothing here is drawn. A language's repairs, allophonic rules, harmony and
//! irregular paradigms already say what its inflected words are; this finds
//! words that show each at work, by comparing them with their parts.

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::data::Catalogue;
use crate::grammar::terms::{Category, Host};
use crate::grammar::{Cell, Exponent, Morpheme, Placement};
use crate::language::Language;
use crate::lexicon::catalogue::Gram;
use crate::lexicon::catalogue::PartOfSpeech;
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{Lexeme, LexemeId};
use crate::phonology::allophony::{AllophonicRule, surface};
use crate::phonology::segment::Segment;
use crate::phonology::word::{Morph, Word};

/// How many words show one alternation.
const EXAMPLES: usize = 2;
/// How many words of each host are searched.
const WORDS: usize = 60;
/// How many affixed forms of each word are searched.
const FORMS: usize = 6;

/// What makes a morpheme change its shape.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AlternationKind {
    /// Where two vowels meet, one is dropped.
    Elision,
    /// A vowel breaks up consonants that cannot stand together.
    Epenthesis,
    /// An allophonic rule (counted from 1) applies to a stem with an affix
    /// and not without, or the other way round.
    Allophonic { rule: usize },
    /// An affix has a shape for each set of vowels.
    Harmony,
    /// An affix still has two shapes, though nothing in the stem says which.
    FrozenHarmony,
    /// The stem of an irregular paradigm is not the word's citation form.
    StemChange,
}

/// A word that shows an alternation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AlternationExample {
    pub lexeme: LexemeId,
    /// Its parts, before they change one another.
    pub morphemes: Vec<Morpheme>,
    /// The word they make.
    pub word: Word,
    /// For an allophonic rule: how the word alone is pronounced, and how
    /// with its affixes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surfaces: Option<[Word; 2]>,
}

/// One kind of alternation, with words that show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Alternation {
    pub kind: AlternationKind,
    pub examples: Vec<AlternationExample>,
}

/// An inflected word and what it was made of.
struct Made<'a> {
    stem: &'a Lexeme,
    cell: Cell,
    /// The affixes, and where the stem stands among the morphemes.
    affixes: Vec<&'a Exponent>,
    at: usize,
}

impl Made<'_> {
    fn word(&self) -> &Word {
        &self.cell.words[0]
    }

    fn joined(&self) -> Vec<Segment> {
        let morphs = self.cell.morphemes.iter();
        morphs.flat_map(|m| m.form.0.iter().copied()).collect()
    }

    fn example(&self) -> AlternationExample {
        AlternationExample {
            lexeme: self.stem.id,
            morphemes: self.cell.morphemes.clone(),
            word: self.word().clone(),
            surfaces: None,
        }
    }
}

/// Every alternation the language's words show, in the order of the kinds.
pub(crate) fn find(lang: &Language, cat: &Catalogue) -> Vec<Alternation> {
    let mut out: Vec<Alternation> = Vec::new();
    let mut add = |kind: AlternationKind, example: AlternationExample| match out
        .iter_mut()
        .find(|a| a.kind == kind)
    {
        Some(a) if a.examples.iter().any(|e| e.lexeme == example.lexeme) => {}
        Some(a) if a.examples.len() < EXAMPLES => a.examples.push(example),
        Some(_) => {}
        None => out.push(Alternation {
            kind,
            examples: vec![example],
        }),
    };
    let made = inflected(lang, cat);
    for m in &made {
        match vowel_changed(&m.joined(), &m.word().segments()) {
            Some(Change::Dropped) => add(AlternationKind::Elision, m.example()),
            Some(Change::Inserted) => add(AlternationKind::Epenthesis, m.example()),
            None => {}
        }
        for (rule, surfaces) in allophonic(lang, m) {
            add(
                AlternationKind::Allophonic { rule },
                AlternationExample {
                    surfaces: Some(surfaces),
                    ..m.example()
                },
            );
        }
    }
    for (kind, example) in two_shapes(lang, &made) {
        add(kind, example);
    }
    for example in stem_changes(lang, cat) {
        add(AlternationKind::StemChange, example);
    }
    out.sort_by(|a, b| a.kind.cmp(&b.kind));
    out
}

/// A value for each category of a host.
type Spec = Vec<(Category, Gram)>;

/// Regular words of one to a few affixes, without particles.
fn inflected<'a>(lang: &'a Language, cat: &Catalogue) -> Vec<Made<'a>> {
    let maker = FormMaker::of(cat, lang);
    let morphology = &lang.grammar.morphology;
    let mut out = Vec::new();
    for (host, pos) in [
        (Host::Noun, PartOfSpeech::Noun),
        (Host::Verb, PartOfSpeech::Verb),
    ] {
        let mut specs: Vec<(Vec<&Exponent>, Spec)> = Vec::new();
        for spec in morphology.cell_specs(host, None) {
            let overt: Vec<&Exponent> = morphology
                .exponents_for(host, None, &spec)
                .into_iter()
                .filter(|e| e.is_overt())
                .collect();
            let bound = overt.iter().all(|e| !e.placement.is_particle());
            if bound && !overt.is_empty() && !specs.iter().any(|(o, _)| *o == overt) {
                specs.push((overt, spec));
            }
        }
        // One affix shows more clearly than several what it does.
        specs.sort_by_key(|(affixes, _)| affixes.len());
        specs.truncate(FORMS);
        let words = lang.lexicon.lexemes.iter().filter(|l| l.pos == pos);
        let words = words.filter(|l| l.class.is_none());
        for stem in words.take(WORDS) {
            for (affixes, spec) in &specs {
                let cell = morphology.inflect(&maker, stem, STEM, host, spec);
                let of_word = |m: &Morpheme| m.gloss == STEM && m.form.0 == stem.form.segments();
                let at = cell.morphemes.iter().position(of_word);
                if let (1, Some(at)) = (cell.words.len(), at)
                    && !irregular(lang, stem, host, &cell)
                {
                    out.push(Made {
                        stem,
                        cell,
                        affixes: affixes.clone(),
                        at,
                    });
                }
            }
        }
    }
    out
}

/// The gloss of the stem among an example's morphemes: the lexeme says what
/// it means.
const STEM: &str = "";

/// Whether a sample paradigm has another form than the regular one.
fn irregular(lang: &Language, stem: &Lexeme, host: Host, cell: &Cell) -> bool {
    let mut own = lang
        .grammar
        .paradigms
        .iter()
        .filter(|p| p.lexeme == stem.id && p.host == host)
        .flat_map(|p| &p.cells);
    own.any(|c| c.grams == cell.grams && c.words != cell.words)
}

enum Change {
    Dropped,
    Inserted,
}

/// Whether the word is its parts with one vowel dropped beside another, or
/// one put in between consonants.
fn vowel_changed(joined: &[Segment], word: &[Segment]) -> Option<Change> {
    let without = |segs: &[Segment], i: usize| -> Vec<Segment> {
        let (before, after) = segs.split_at(i);
        before.iter().chain(&after[1..]).copied().collect()
    };
    let vowel = |segs: &[Segment], i: Option<usize>| {
        i.and_then(|i| segs.get(i)).is_some_and(|s| s.is_vowel())
    };
    let vowels = |segs: &[Segment]| -> Vec<usize> {
        let at = segs.iter().enumerate().filter(|(_, s)| s.is_vowel());
        at.map(|(i, _)| i).collect()
    };
    if word.len() + 1 == joined.len() {
        let dropped = |i: usize| {
            let meets = vowel(joined, i.checked_sub(1)) || vowel(joined, Some(i + 1));
            meets && without(joined, i) == word
        };
        return vowels(joined)
            .into_iter()
            .any(dropped)
            .then_some(Change::Dropped);
    }
    if word.len() == joined.len() + 1 {
        let inserted = |i: usize| {
            let meets = vowel(word, i.checked_sub(1)) || vowel(word, Some(i + 1));
            !meets && without(word, i) == joined
        };
        return vowels(word)
            .into_iter()
            .any(inserted)
            .then_some(Change::Inserted);
    }
    None
}

/// The rules (counted from 1) that treat the stem another way with its
/// affixes than without, with both pronunciations.
fn allophonic(lang: &Language, m: &Made<'_>) -> Vec<(usize, [Word; 2])> {
    let ph = &lang.phonology;
    let stem = m.stem.form.segments();
    let word = m.word().segments();
    if m.joined() != word {
        return Vec::new();
    }
    let before: usize = m.cell.morphemes[..m.at]
        .iter()
        .map(|x| x.form.0.len())
        .sum();
    // Which sounds of the stem a set of rules changes, and into what.
    let within = |rules: &[AllophonicRule]| -> Option<[Vec<Segment>; 2]> {
        let say = |w: &Word| surface(rules, &ph.phonotactics, &ph.prosody, w).segments();
        let (alone, affixed) = (say(&m.stem.form), say(m.word()));
        (alone.len() == stem.len() && affixed.len() == word.len())
            .then(|| [alone, affixed[before..before + stem.len()].to_vec()])
    };
    let Some([alone, affixed]) = within(&ph.allophony) else {
        return Vec::new();
    };
    let differ = |a: &[Segment], b: &[Segment]| -> BTreeSet<usize> {
        let pairs = a.iter().zip(b).enumerate();
        pairs.filter(|(_, (x, y))| x != y).map(|(i, _)| i).collect()
    };
    let shown = differ(&alone, &affixed);
    if shown.is_empty() {
        return Vec::new();
    }
    let say = |w: &Word| surface(&ph.allophony, &ph.phonotactics, &ph.prosody, w);
    let mut out = Vec::new();
    for (i, r) in ph.allophony.iter().enumerate() {
        let own = within(std::slice::from_ref(r));
        if own.is_some_and(|[a, b]| !differ(&a, &b).is_disjoint(&shown)) {
            out.push((i + 1, [say(&m.stem.form), say(m.word())]));
        }
    }
    out
}

/// A word with each shape of the same affix, if any has two.
fn two_shapes(lang: &Language, made: &[Made<'_>]) -> Vec<(AlternationKind, AlternationExample)> {
    let kind = if lang.phonology.harmony.is_some() {
        AlternationKind::Harmony
    } else {
        AlternationKind::FrozenHarmony
    };
    let second = |m: &Made<'_>| {
        let harmony = lang.phonology.harmony.as_ref();
        lang.grammar.morphology.takes_second(harmony, m.stem)
    };
    let plain = |m: &&Made<'_>| m.joined() == m.word().segments();
    for m in made.iter().filter(plain).filter(|m| !second(m)) {
        if m.affixes.iter().all(|e| e.alternant.is_none()) {
            continue;
        }
        let same = |x: &&Made<'_>| second(x) && x.affixes == m.affixes;
        if let Some(other) = made.iter().filter(plain).find(same) {
            return vec![(kind.clone(), m.example()), (kind, other.example())];
        }
    }
    Vec::new()
}

/// Cells of the sample paradigms with a stem that is not the citation form,
/// where the regular pattern would give another word.
fn stem_changes(lang: &Language, cat: &Catalogue) -> Vec<AlternationExample> {
    let maker = FormMaker::of(cat, lang);
    let morphology = &lang.grammar.morphology;
    let mut out = Vec::new();
    for p in &lang.grammar.paradigms {
        let Some(stem) = lang.lexicon.get(p.lexeme) else {
            continue;
        };
        let affix = |m: &Morpheme| morphology.exponents.iter().any(|e| e.gloss() == m.gloss);
        let changed = p.cells.iter().find_map(|c| {
            let particles = c.words.len().saturating_sub(1);
            let inside = &c.morphemes[..c.morphemes.len().saturating_sub(particles)];
            let own = inside.iter().find(|m| !affix(m))?;
            let categories = morphology.categories_of(p.host, p.person);
            let grams = categories
                .iter()
                .map(|s| s.category)
                .zip(c.grams.iter().cloned());
            let spec: Spec = grams.collect();
            let before = c.morphemes[inside.len()..].iter().filter(|m| {
                let mut same = morphology.exponents.iter().filter(|e| e.gloss() == m.gloss);
                same.any(|e| e.placement == Placement::ParticleBefore)
            });
            let word = c.words.get(before.count())?;
            let citation = stem.form.segments();
            let regular = morphology.inflect(&maker, stem, STEM, p.host, &spec);
            let parts: Vec<Segment> = inside.iter().flat_map(|m| m.form.0.clone()).collect();
            let shows = !own.form.0.is_empty()
                && own.form.0 != citation
                && inside.iter().any(|m| affix(m) && !m.form.0.is_empty())
                && parts == word.segments()
                && !regular.words.iter().any(|w| w.segments() == parts);
            shows.then(|| AlternationExample {
                lexeme: stem.id,
                morphemes: inside
                    .iter()
                    .filter(|m| !m.form.0.is_empty())
                    .map(|m| Morpheme {
                        form: Morph(m.form.0.clone()),
                        gloss: if affix(m) {
                            m.gloss.clone()
                        } else {
                            STEM.to_owned()
                        },
                    })
                    .collect(),
                word: word.clone(),
                surfaces: None,
            })
        });
        out.extend(changed);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Change, vowel_changed};
    use crate::phonology::ipa::parse_segments;

    #[test]
    fn only_a_vowel_dropped_by_another_or_put_between_consonants_counts() {
        let segs = |s: &str| parse_segments(s).expect("parses");
        let changed = |parts: &str, word: &str| vowel_changed(&segs(parts), &segs(word));
        assert!(matches!(changed("takaa", "taka"), Some(Change::Dropped)));
        assert!(matches!(changed("takein", "takin"), Some(Change::Dropped)));
        assert!(matches!(
            changed("taktne", "taktine"),
            Some(Change::Inserted)
        ));
        assert!(changed("takte", "tkte").is_none());
        assert!(changed("takat", "takat").is_none());
        assert!(changed("takt", "tak").is_none());
    }
}
