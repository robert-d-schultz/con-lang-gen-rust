//! What words bring to their own inflection (DESIGN.md "M12 as built"): the
//! gender of nouns, inflection classes, stems of other origin, and exponents
//! that are something done to the stem.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{Category, Gram, GrammarData, Host, MorphType};
use super::{Exponent, Morphology, Placement};
use crate::lexicon::catalogue::{Concept, ConceptId, LexiconData, PartOfSpeech};
use crate::lexicon::forms::FormMaker;
use crate::lexicon::{Lexeme, LexemeId, Lexicon};
use crate::phonology::catalogue::{Weighted, pick};
use crate::phonology::segment::{Backness, Height, Segment};
use crate::phonology::word::{Morph, Word};
use crate::rng::{Probability, Stream};

/// How a word ends, as far as gender and class go by it.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    Consonant,
    LowVowel,
    FrontVowel,
    BackVowel,
}

impl Ending {
    pub const ALL: [Self; 4] = [
        Self::Consonant,
        Self::LowVowel,
        Self::FrontVowel,
        Self::BackVowel,
    ];

    /// The ending of a word.
    #[must_use]
    pub fn of(segs: &[Segment]) -> Self {
        match segs.last() {
            Some(Segment::Vowel(v)) => {
                if matches!(v.height, Height::Open | Height::NearOpen) {
                    Self::LowVowel
                } else if v.backness == Backness::Front {
                    Self::FrontVowel
                } else {
                    Self::BackVowel
                }
            }
            _ => Self::Consonant,
        }
    }
}

/// The gender that the nouns of a group of meanings have.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MeaningRule {
    /// The group, as named in `data/grammar.toml`.
    pub group: String,
    pub gender: Gram,
}

/// The gender that nouns with an ending have, if their meaning gives none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EndingRule {
    pub ending: Ending,
    pub gender: Gram,
}

/// How a language gives its nouns their gender (WALS 32A): by meaning, and
/// in some languages by form where the meaning says nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GenderRules {
    /// The first rule that fits holds.
    pub meanings: Vec<MeaningRule>,
    /// Empty where form does not count.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endings: Vec<EndingRule>,
    /// The gender of the nouns that no rule covers.
    pub otherwise: Gram,
}

/// Nouns whose meanings go together, as a gender or a classifier has them.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeaningGroup {
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub concepts: Vec<ConceptId>,
}

impl MeaningGroup {
    #[must_use]
    pub fn has(&self, concept: &Concept) -> bool {
        self.concepts.contains(&concept.id) || self.fields.contains(&concept.field)
    }
}

/// One gender of a system in the data.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenderValue {
    pub gram: Gram,
    /// The groups of meanings whose nouns have it.
    #[serde(default)]
    pub groups: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenderSystem {
    pub weight: u32,
    pub values: Vec<GenderValue>,
    pub otherwise: Gram,
}

/// `[gender]` in `data/grammar.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GenderData {
    pub p: Probability,
    pub by_ending: Probability,
    pub stray: Probability,
    pub verb_agrees: Probability,
    pub number_agrees: Probability,
    pub systems: Vec<GenderSystem>,
}

/// `[classes]` in `data/grammar.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassData {
    pub fusional: Probability,
    pub agglutinating: Probability,
    pub third: Probability,
    pub by_ending: Probability,
    /// The part of the words that each class must get by its endings; if one
    /// gets fewer, no ending tells the classes.
    pub least_percent: usize,
    pub share: Vec<Weighted<Probability>>,
    pub own_exponent: Probability,
}

/// Words that may take a stem of another origin for some of their forms.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuppletionData {
    pub host: Host,
    /// The chance that a language has such words.
    pub p: Probability,
    /// How many of them it then has.
    pub words: Vec<Weighted<u32>>,
    /// The words, likeliest first.
    pub concepts: Vec<ConceptId>,
    /// The values the other stem may stand for.
    pub values: Vec<(Category, Gram)>,
}

/// A class of words with some exponents of its own. A word is in the main
/// class, which has no entry, unless it says otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InflectionClass {
    /// Its number, from 2: the main class is the first.
    pub id: u8,
    pub host: Host,
    /// The ending that its words have, if the ending tells. New words with
    /// it join the class.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub endings: Vec<Ending>,
}

/// A stem that a word has for one value only, and that is of another origin
/// than the word, as *went* is to *go*.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Suppletion {
    pub lexeme: LexemeId,
    pub host: Host,
    pub category: Category,
    pub gram: Gram,
    pub stem: Word,
}

/// A sound for a sound.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub struct SoundPair {
    pub from: Segment,
    pub to: Segment,
}

/// The sound of a stem that a stem change concerns.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum StemPlace {
    FirstVowel,
    LastVowel,
    FirstConsonant,
    LastConsonant,
}

impl StemPlace {
    pub const ALL: [Self; 4] = [
        Self::LastVowel,
        Self::FirstVowel,
        Self::LastConsonant,
        Self::FirstConsonant,
    ];

    /// Where the place is in a stem. A consonant counts only at the edge.
    #[must_use]
    pub fn of(self, segs: &[Segment]) -> Option<usize> {
        match self {
            Self::FirstVowel => segs.iter().position(|s| s.is_vowel()),
            Self::LastVowel => segs.iter().rposition(|s| s.is_vowel()),
            Self::FirstConsonant => segs.first().filter(|s| !s.is_vowel()).map(|_| 0),
            Self::LastConsonant => {
                let last = segs.last().filter(|s| !s.is_vowel());
                last.map(|_| segs.len() - 1)
            }
        }
    }
}

/// Something done to the stem that expresses a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Process {
    /// The stem said twice, or its beginning, up to the first vowel (WALS
    /// 27A).
    Reduplication { whole: bool },
    /// Another sound in the stem, as in *foot* and *feet*: what an affix
    /// that has worn away left behind.
    StemChange {
        place: StemPlace,
        pairs: Vec<SoundPair>,
    },
}

/// The part of a stem that reduplication repeats.
#[must_use]
pub fn copied(whole: bool, stem: &[Segment]) -> usize {
    let to_vowel = stem.iter().position(|s| s.is_vowel()).map(|i| i + 1);
    match to_vowel {
        Some(n) if !whole => n,
        _ => stem.len(),
    }
}

/// The place in a stem and the sound that it has instead under these pairs.
#[must_use]
pub fn changed(
    place: StemPlace,
    pairs: &[SoundPair],
    stem: &[Segment],
) -> Option<(usize, Segment)> {
    let at = place.of(stem)?;
    let pair = pairs.iter().find(|p| p.from == stem[at])?;
    Some((at, pair.to))
}

impl GenderRules {
    /// The gender of a noun by the rules. `groups` are those of the data.
    #[must_use]
    pub fn of(
        &self,
        groups: &BTreeMap<String, MeaningGroup>,
        concept: Option<&Concept>,
        form: &[Segment],
    ) -> Gram {
        self.by_meaning(groups, concept)
            .or_else(|| {
                let ending = Ending::of(form);
                let rule = self.endings.iter().find(|r| r.ending == ending);
                rule.map(|r| r.gender.clone())
            })
            .unwrap_or_else(|| self.otherwise.clone())
    }

    /// The gender that a noun has by its meaning alone.
    #[must_use]
    pub fn by_meaning(
        &self,
        groups: &BTreeMap<String, MeaningGroup>,
        concept: Option<&Concept>,
    ) -> Option<Gram> {
        let concept = concept?;
        let mut rules = self.meanings.iter();
        let rule = rules.find(|r| groups.get(&r.group).is_some_and(|g| g.has(concept)))?;
        Some(rule.gender.clone())
    }

    /// The genders that some rule gives.
    pub fn genders(&self) -> impl Iterator<Item = &Gram> {
        let meanings = self.meanings.iter().map(|r| &r.gender);
        let endings = self.endings.iter().map(|r| &r.gender);
        meanings.chain(endings).chain([&self.otherwise])
    }

    /// Puts one gender in the place of others.
    pub fn rename(&mut self, from: &[&Gram], to: &Gram) {
        let meanings = self.meanings.iter_mut().map(|r| &mut r.gender);
        let endings = self.endings.iter_mut().map(|r| &mut r.gender);
        for g in meanings.chain(endings).chain([&mut self.otherwise]) {
            if from.contains(&&*g) {
                *g = to.clone();
            }
        }
    }
}

/// The word class whose words are inflected as a host's are.
#[must_use]
pub const fn host_of(pos: PartOfSpeech) -> Option<Host> {
    match pos {
        PartOfSpeech::Noun => Some(Host::Noun),
        PartOfSpeech::Verb => Some(Host::Verb),
        PartOfSpeech::Adjective | PartOfSpeech::Determiner => Some(Host::Adjective),
        PartOfSpeech::Pronoun => Some(Host::Pronoun),
        _ => None,
    }
}

/// Draws a gender system: its values, and the rules that give them.
pub(super) fn draw_gender(data: &GenderData, rng: &mut Stream) -> Option<(Vec<Gram>, GenderRules)> {
    if !rng.chance(data.p) {
        return None;
    }
    let system = rng.choose_weighted(&data.systems, |s| s.weight)?;
    let values: Vec<Gram> = system.values.iter().map(|v| v.gram.clone()).collect();
    let meanings = system.values.iter().flat_map(|v| {
        v.groups.iter().map(|g| MeaningRule {
            group: g.clone(),
            gender: v.gram.clone(),
        })
    });
    let mut rules = GenderRules {
        meanings: meanings.collect(),
        endings: Vec::new(),
        otherwise: system.otherwise.clone(),
    };
    if rng.chance(data.by_ending) {
        // Every ending has a gender, and not all the same one.
        let first = rng.index(values.len());
        let mut genders: Vec<Gram> = (0..Ending::ALL.len())
            .map(|i| values[(first + i) % values.len()].clone())
            .collect();
        rng.shuffle(&mut genders);
        let pairs = Ending::ALL.into_iter().zip(genders);
        rules.endings = pairs
            .map(|(ending, gender)| EndingRule { ending, gender })
            .collect();
    }
    Some((values, rules))
}

/// Draws the inflection classes of a word class that has affixes. They have
/// no numbers yet.
pub(super) fn draw_classes(
    data: &ClassData,
    kind: MorphType,
    (host, lexicon): (Host, &Lexicon),
    rng: &mut Stream,
) -> Vec<InflectionClass> {
    let p = match kind {
        MorphType::Fusional => data.fusional,
        MorphType::Agglutinating => data.agglutinating,
        MorphType::Isolating => return Vec::new(),
    };
    if !rng.chance(p) {
        return Vec::new();
    }
    let n = 1 + usize::from(rng.chance(data.third));
    let mut endings: Vec<Vec<Ending>> = vec![Vec::new(); n];
    if rng.chance(data.by_ending) {
        let vowels = vec![Ending::LowVowel, Ending::FrontVowel, Ending::BackVowel];
        endings = if n == 2 {
            vec![vec![Ending::Consonant], vec![Ending::FrontVowel]]
        } else if rng.chance(Probability::percent(50)) {
            vec![vec![Ending::Consonant]]
        } else {
            vec![vowels]
        };
    }
    // An ending tells the classes only if each of them, the main one too,
    // gets a fair number of words by it.
    let words = lexicon.lexemes.iter();
    let ours: Vec<Ending> = words
        .filter(|l| host_of(l.pos) == Some(host))
        .map(|l| Ending::of(&l.form.segments()))
        .collect();
    let all: Vec<Ending> = endings.concat();
    let few = |n: usize| n * 100 < ours.len() * data.least_percent;
    let count = |of: &dyn Fn(&Ending) -> bool| ours.iter().filter(|e| of(e)).count();
    let sparse = |c: &Vec<Ending>| few(count(&|e| c.contains(e)));
    if endings.iter().any(sparse) || few(count(&|e| !all.contains(e))) {
        endings = vec![Vec::new(); n];
    }
    let class = |endings| InflectionClass {
        id: 0,
        host,
        endings,
    };
    endings.into_iter().map(class).collect()
}

/// Gives the nouns their gender and the words their class: by the rules,
/// apart from the strays and the classes that no ending tells. `seed` names
/// a stream for each word, so that a new word changes no other.
pub fn assign(
    data: &GrammarData,
    concepts: &LexiconData,
    morphology: &Morphology,
    (seed, name): (crate::rng::Seed, &str),
    lexicon: &mut Lexicon,
) {
    let genders: Vec<Gram> = morphology
        .system(Category::Gender)
        .or_else(|| morphology.system(Category::VerbGender))
        .map(|s| s.values.clone())
        .unwrap_or_default();
    let mut stream = Stream::derive(seed, name, "classes");
    let mut shares: BTreeMap<u8, Probability> = BTreeMap::new();
    for c in morphology.classes.iter().filter(|c| c.endings.is_empty()) {
        if let Some(p) = pick(&mut stream, &data.classes.share) {
            shares.insert(c.id, p);
        }
    }
    for l in &mut lexicon.lexemes {
        let concept = l.concepts.first().and_then(|c| concepts.concept(c));
        let id = l.concepts.first().map_or("", |c| c.0.as_str());
        let mut rng = Stream::derive(seed, name, &format!("words/{id}"));
        if l.pos == PartOfSpeech::Noun
            && let Some(rules) = &morphology.gender
        {
            let own = rules.by_meaning(&data.groups, concept);
            let gender = if own.is_none() && rng.chance(data.gender.stray) {
                rng.choose(&genders).cloned()
            } else {
                Some(rules.of(&data.groups, concept, &l.form.segments()))
            };
            l.gender = gender;
        }
        let ending = Ending::of(&l.form.segments());
        l.class = morphology.class_by_ending(l.pos, ending).or_else(|| {
            let arbitrary = morphology
                .classes
                .iter()
                .filter(|c| c.endings.is_empty() && host_of(l.pos) == Some(c.host));
            let mut mine = arbitrary.filter(|c| shares.get(&c.id).is_some_and(|p| rng.chance(*p)));
            mine.next().map(|c| c.id)
        });
    }
}

/// Draws the words that have a stem of another origin, and that stem.
pub fn draw_suppletion(
    data: &GrammarData,
    lexicon: &Lexicon,
    concepts: &LexiconData,
    maker: &FormMaker<'_>,
    morphology: &Morphology,
    rng: &mut Stream,
) -> Vec<Suppletion> {
    let mut used: BTreeSet<String> = lexicon.lexemes.iter().map(|l| l.form.phonemes()).collect();
    let mut out: Vec<Suppletion> = Vec::new();
    for d in &data.suppletion {
        let values: Vec<&(Category, Gram)> = d
            .values
            .iter()
            .filter(|(c, g)| {
                let system = morphology.system(*c).filter(|s| s.host == d.host);
                system.is_some_and(|s| s.values.iter().skip(1).any(|v| v == g))
            })
            .collect();
        let n = if rng.chance(d.p) {
            pick(rng, &d.words).unwrap_or(1)
        } else {
            0
        };
        // The earlier of the list are the likelier.
        let mut pool: Vec<&Lexeme> = Vec::new();
        for l in d.concepts.iter().filter_map(|c| lexicon.for_concept(&c.0)) {
            if host_of(l.pos) == Some(d.host) && !pool.iter().any(|x| x.id == l.id) {
                pool.push(l);
            }
        }
        for _ in 0..n {
            let weights: Vec<u32> = (0..pool.len())
                .map(|i| u32::try_from(pool.len() - i).unwrap_or(1))
                .collect();
            let (Some(at), Some(value)) = (rng.weighted_index(&weights), rng.choose(&values))
            else {
                break;
            };
            let lexeme = pool.remove(at);
            let frequency = lexeme.concepts.first().and_then(|c| concepts.concept(c));
            let stem = maker.root(frequency.map_or(1, |c| c.frequency), rng, &used);
            let stem = maker.harmonized_with(&stem, &lexeme.form);
            used.insert(stem.phonemes());
            out.push(Suppletion {
                lexeme: lexeme.id,
                host: d.host,
                category: value.0,
                gram: value.1.clone(),
                stem,
            });
        }
    }
    out
}

/// Lets reduplication express some value in place of its affix, where the
/// affix expresses nothing else.
pub(super) fn draw_reduplication(data: &GrammarData, exponents: &mut [Exponent], rng: &mut Stream) {
    for r in &data.reduplication {
        let hit = rng.chance(r.p);
        let whole = rng.chance(r.whole);
        let found = exponents.iter_mut().find(|e| {
            e.categories == [r.category]
                && r.grams.contains(&e.grams[0])
                && !e.form.0.is_empty()
                && !e.placement.is_particle()
        });
        if hit && let Some(e) = found {
            e.form = Morph(Vec::new());
            e.placement = Placement::Prefix;
            e.process = Some(Process::Reduplication { whole });
        }
    }
}

/// A value that reduplication may express.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReduplicationData {
    pub category: Category,
    pub grams: Vec<Gram>,
    pub p: Probability,
    /// The chance that it is the whole stem that is said twice.
    pub whole: Probability,
}

impl Morphology {
    /// The system of a category, if the language has it.
    #[must_use]
    pub fn system(&self, category: Category) -> Option<&super::CategorySystem> {
        self.categories.iter().find(|s| s.category == category)
    }

    /// The class that a word of this ending joins; `None` is the main class.
    #[must_use]
    pub fn class_by_ending(&self, pos: PartOfSpeech, ending: Ending) -> Option<u8> {
        let host = host_of(pos)?;
        let mut classes = self.classes.iter();
        let class = classes.find(|c| c.host == host && c.endings.contains(&ending))?;
        Some(class.id)
    }

    /// Whether a category has a value.
    #[must_use]
    pub fn has(&self, category: Category, gram: &Gram) -> bool {
        self.system(category)
            .is_some_and(|s| s.values.contains(gram))
    }

    /// The stem of another origin that a word has for some of these values.
    #[must_use]
    pub fn other_stem(&self, lexeme: LexemeId, grams: &[(Category, Gram)]) -> Option<&Suppletion> {
        self.suppletive.iter().find(|s| {
            s.lexeme == lexeme && grams.iter().any(|(c, g)| *c == s.category && *g == s.gram)
        })
    }
}

/// Of exponents that say the same, one of a word's own class is used before
/// the main class's. `of` gives each its class and what it expresses.
pub(crate) fn by_class<T: Copy>(
    items: Vec<T>,
    class: Option<u8>,
    of: impl Fn(T) -> (Option<u8>, Vec<Category>, Vec<Gram>),
) -> Vec<T> {
    let mine: Vec<T> = items
        .into_iter()
        .filter(|i| of(*i).0.is_none_or(|c| Some(c) == class))
        .collect();
    let own: Vec<_> = mine
        .iter()
        .map(|i| of(*i))
        .filter(|(c, ..)| c.is_some())
        .collect();
    let hidden = |i: &T| {
        let (c, categories, grams) = of(*i);
        c.is_none() && own.iter().any(|(_, x, y)| *x == categories && *y == grams)
    };
    mine.iter().filter(|i| !hidden(i)).copied().collect()
}

/// Whether an exponent shows in a form with these values: a verb form that
/// is not finite says nothing but which it is, and its voice.
pub(crate) fn shows(categories: &[Category], grams: &[(Category, Gram)]) -> bool {
    let bare = grams
        .iter()
        .any(|(c, g)| *c == Category::Form && g.0 != "FIN");
    !bare
        || categories
            .iter()
            .all(|c| matches!(c, Category::Form | Category::Voice))
}
