//! Word formation (DESIGN.md "M11 as built"): words made of a language's
//! own words, by an affix or as compounds.
//!
//! Such a word is one lexeme. Its form follows from its parts by the rules
//! of the language that made it, and from then on it changes as a whole, so
//! that it drifts away from them. `Built` is the link back.

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::catalogue::{Concept, ConceptId, LexiconData, PartOfSpeech};
use super::forms::{AffixShape, FormMaker};
use super::{LexemeId, Lexicon, Origin};
use crate::edit::edit_distance;
use crate::phonology::harmony::{Harmony, Side};
use crate::phonology::segment::Segment;
use crate::phonology::word::{Morph, Word};
use crate::rng::{Probability, Seed, Stream};

/// What a derivational affix makes.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum AffixUse {
    /// One who does it.
    Agent,
    /// What it is done with.
    Instrument,
    /// Where it is done, or where the thing is.
    Place,
    /// The doing of it, or what comes of it.
    Action,
    /// The quality of being so.
    Quality,
    /// A small or young one.
    Diminutive,
    /// To make someone do it, or something be so.
    Causative,
    /// Having it.
    Having,
    /// Lacking it.
    Lacking,
}

impl AffixUse {
    pub const ALL: [Self; 9] = [
        Self::Agent,
        Self::Instrument,
        Self::Place,
        Self::Action,
        Self::Quality,
        Self::Diminutive,
        Self::Causative,
        Self::Having,
        Self::Lacking,
    ];

    /// Its name, as in the record and the data.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Instrument => "instrument",
            Self::Place => "place",
            Self::Action => "action",
            Self::Quality => "quality",
            Self::Diminutive => "diminutive",
            Self::Causative => "causative",
            Self::Having => "having",
            Self::Lacking => "lacking",
        }
    }

    /// The word class of what it makes.
    #[must_use]
    pub const fn makes(self) -> PartOfSpeech {
        match self {
            Self::Agent
            | Self::Instrument
            | Self::Place
            | Self::Action
            | Self::Quality
            | Self::Diminutive => PartOfSpeech::Noun,
            Self::Causative => PartOfSpeech::Verb,
            Self::Having | Self::Lacking => PartOfSpeech::Adjective,
        }
    }

    /// Whether it goes on words of this class.
    #[must_use]
    pub const fn takes(self, pos: PartOfSpeech) -> bool {
        use PartOfSpeech::{Adjective, Noun, Verb};
        match self {
            Self::Agent | Self::Action => matches!(pos, Verb),
            Self::Instrument | Self::Place => matches!(pos, Verb | Noun),
            Self::Quality => matches!(pos, Adjective),
            Self::Diminutive | Self::Having | Self::Lacking => matches!(pos, Noun),
            Self::Causative => matches!(pos, Verb | Adjective),
        }
    }
}

/// A usual way to express a concept with other words (`made` in
/// concepts.toml): `agent: hunt`, or `eye water`, the head last.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum Way {
    Derived {
        by: AffixUse,
        base: ConceptId,
    },
    Compound {
        modifier: ConceptId,
        head: ConceptId,
    },
}

impl TryFrom<String> for Way {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        let concept = |c: &str| ConceptId(c.to_owned());
        if let Some((by, base)) = s.split_once(": ") {
            let by = AffixUse::ALL.into_iter().find(|u| u.name() == by);
            return Ok(Self::Derived {
                by: by.ok_or_else(|| format!("no affix is for {s:?}"))?,
                base: concept(base),
            });
        }
        match s.split(' ').collect::<Vec<_>>()[..] {
            [modifier, head] => Ok(Self::Compound {
                modifier: concept(modifier),
                head: concept(head),
            }),
            _ => Err(format!("{s:?} is neither `use: word` nor two words")),
        }
    }
}

impl Way {
    /// The concepts whose words it uses.
    #[must_use]
    pub fn parts(&self) -> Vec<&ConceptId> {
        match self {
            Self::Derived { base, .. } => vec![base],
            Self::Compound { modifier, head } => vec![modifier, head],
        }
    }

    /// Checks that it makes a word of the concept's class from words of
    /// classes it can take.
    pub(super) fn validate(&self, concept: &Concept, all: &[Concept]) -> Result<(), String> {
        let find = |id: &ConceptId| {
            let found = all.iter().find(|c| c.id == *id);
            found.ok_or_else(|| format!("{}: made of an unknown concept {id}", concept.id))
        };
        for part in self.parts() {
            if find(part)?.id == concept.id {
                return Err(format!("{}: made of itself", concept.id));
            }
        }
        if let Self::Derived { by, base } = self
            && (!by.takes(find(base)?.pos) || by.makes() != concept.pos)
        {
            return Err(format!("{}: {} of {base}", concept.id, by.name()));
        }
        Ok(())
    }
}

/// What a word was made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parts {
    Derived {
        base: LexemeId,
        by: AffixUse,
    },
    Compound {
        first: LexemeId,
        second: LexemeId,
        /// Whether the second is the head, which the first modifies.
        head_last: bool,
    },
}

/// How a word was made, for good: its parts may since have changed or died
/// out. Written `12.agent@proto`, or `12+45*@a` with a star at the head.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Built {
    pub parts: Parts,
    /// The node whose words and affixes were used. For a word that arose on
    /// a branch this is the parent, whose words the branch began with.
    pub with: String,
}

impl fmt::Display for Built {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.parts {
            Parts::Derived { base, by } => write!(f, "{}.{}", base.0, by.name())?,
            Parts::Compound {
                first,
                second,
                head_last,
            } => {
                let star = |head: bool| if head { "*" } else { "" };
                write!(
                    f,
                    "{}{}+{}{}",
                    first.0,
                    star(!head_last),
                    second.0,
                    star(head_last)
                )?;
            }
        }
        write!(f, "@{}", self.with)
    }
}

impl From<Built> for String {
    fn from(b: Built) -> Self {
        b.to_string()
    }
}

impl TryFrom<String> for Built {
    type Error = String;

    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl FromStr for Built {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("{s:?} does not say how a word was made");
        let id = |t: &str| t.parse().map(LexemeId).map_err(|_| bad());
        let (parts, with) = s.split_once('@').ok_or_else(bad)?;
        let parts = if let Some((first, second)) = parts.split_once('+') {
            Parts::Compound {
                first: id(first.trim_end_matches('*'))?,
                second: id(second.trim_end_matches('*'))?,
                head_last: second.ends_with('*'),
            }
        } else {
            let (base, by) = parts.split_once('.').ok_or_else(bad)?;
            let by = AffixUse::ALL.into_iter().find(|u| u.name() == by);
            Parts::Derived {
                base: id(base)?,
                by: by.ok_or_else(bad)?,
            }
        };
        Ok(Self {
            parts,
            with: with.to_owned(),
        })
    }
}

impl JsonSchema for Built {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Built".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": "string",
            "description": "How a word was made, from which words of which node: `12.agent@proto` for a derived word, `12+45*@a` for a compound with a star at its head.",
        })
    }
}

/// A derivational affix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Affix {
    #[serde(rename = "use")]
    pub by: AffixUse,
    /// Where the language has harmony, its shape in words of the first set.
    pub form: Morph,
    /// Whether it follows the base.
    pub suffix: bool,
    /// The word it once was, if that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<LexemeId>,
}

/// A built word that no longer looks like what it was made of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Obscured {
    pub lexeme: LexemeId,
    /// What the language would make of the same parts today; `None` if it
    /// has lost one of them, or the affix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remade: Option<Word>,
}

/// How a language makes new words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WordFormation {
    /// The affixes that still make new words.
    pub affixes: Vec<Affix>,
    /// Whether the head of a compound comes last.
    pub head_last: bool,
    /// Built words whose making can no longer be heard.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub obscured: Vec<Obscured>,
}

impl WordFormation {
    #[must_use]
    pub fn affix(&self, by: AffixUse) -> Option<&Affix> {
        self.affixes.iter().find(|a| a.by == by)
    }
}

/// `[[affixes]]` of `data/word_formation.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AffixData {
    #[serde(rename = "use")]
    pub by: AffixUse,
    pub weight: u32,
    /// The words it may grow out of.
    pub sources: Vec<ConceptId>,
}

/// `data/word_formation.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormationData {
    pub follows_genitive: Probability,
    pub affixes_min: u32,
    pub affixes_max: u32,
    pub suffix_with_suffixes: Probability,
    pub suffix_with_prefixes: Probability,
    pub shapes: std::collections::BTreeMap<AffixShape, u32>,
    pub longest: usize,
    /// By frequency class, 1 to 5.
    pub built: [Probability; 5],
    pub core: Probability,
    pub lost_per_millennium: Probability,
    pub arises_per_millennium: Probability,
    pub turned_per_millennium: Probability,
    pub affixes: Vec<AffixData>,
}

impl FormationData {
    /// Checks that each use has its one entry and that the sources exist.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        for by in AffixUse::ALL {
            if self.affixes.iter().filter(|a| a.by == by).count() != 1 {
                return Err(format!("one entry is needed for {}", by.name()));
            }
        }
        if self.affixes_min > self.affixes_max || self.affixes_max as usize > self.affixes.len() {
            return Err("affixes_min and affixes_max do not fit the affixes".to_owned());
        }
        let mut sources = self.affixes.iter().flat_map(|a| &a.sources);
        match sources.find(|c| lexicon.concept(c).is_none()) {
            Some(c) => Err(format!("unknown concept {c}")),
            None => Ok(()),
        }
    }
}

/// Draws the affixes and the order of compounds of a proto-language.
/// `suffixing` is the side of its inflection, `head_last` the order of its
/// genitive and noun.
pub fn generate(
    data: &FormationData,
    maker: &FormMaker<'_>,
    (suffixing, head_last): (bool, bool),
    rng: &mut Stream,
) -> WordFormation {
    let n = rng.range_inclusive(data.affixes_min, data.affixes_max);
    let weights: Vec<u32> = data.affixes.iter().map(|a| a.weight).collect();
    let mut chosen = rng.weighted_sample_indices(&weights, n as usize);
    chosen.sort_unstable();
    let suffix = if suffixing {
        data.suffix_with_suffixes
    } else {
        data.suffix_with_prefixes
    };
    let shapes: Vec<(AffixShape, u32)> = data.shapes.iter().map(|(s, w)| (*s, *w)).collect();
    let mut affixes: Vec<Affix> = Vec::new();
    for i in chosen {
        let suffix = rng.chance(suffix);
        // Two affixes on one side that sound alike would be one.
        for _ in 0..20 {
            let Some((shape, _)) = rng.choose_weighted(&shapes, |s| s.1) else {
                break;
            };
            let form = Morph(maker.affix(*shape, rng));
            let taken = |a: &Affix| a.form == form && a.suffix == suffix;
            if form.0.is_empty() || affixes.iter().any(taken) {
                continue;
            }
            affixes.push(Affix {
                by: data.affixes[i].by,
                form,
                suffix,
                source: None,
            });
            break;
        }
    }
    WordFormation {
        affixes,
        head_last,
        obscured: Vec::new(),
    }
}

/// Joins two stretches of sound into a word: `anchor` is the word whose
/// stress, where stress is lexical, the whole keeps, and whose vowels decide
/// the set where there is harmony.
fn join(
    maker: &FormMaker<'_>,
    anchor: &Word,
    other: &[Segment],
    anchor_first: bool,
) -> Vec<Segment> {
    let own = anchor.segments();
    let other = match maker.harmony {
        Some(h) => h.shifted(other, h.class(&own)),
        None => other.to_vec(),
    };
    if anchor_first {
        [own, other].concat()
    } else {
        [other, own].concat()
    }
}

/// A base with an affix; `None` if the affix would leave no trace.
#[must_use]
pub fn derive(maker: &FormMaker<'_>, affix: &Affix, base: &Word) -> Option<Word> {
    let segs = join(maker, base, &affix.form.0, affix.suffix);
    let before = if affix.suffix {
        0
    } else {
        affix.form.0.iter().filter(|s| s.is_vowel()).count()
    };
    let mut tones = vec![None; before];
    tones.extend(base.syllables.iter().map(|s| s.tone));
    let word = maker.finish(&segs, &tones, base.stress.map(|s| s + before));
    (word.phonemes() != base.phonemes()).then_some(word)
}

/// Two words as one, the first keeping its stress and its set of vowels.
#[must_use]
pub fn compound(maker: &FormMaker<'_>, first: &Word, second: &Word) -> Option<Word> {
    let segs = join(maker, first, &second.segments(), true);
    let syllables = first.syllables.iter().chain(&second.syllables);
    let tones: Vec<_> = syllables.map(|s| s.tone).collect();
    let word = maker.finish(&segs, &tones, first.stress);
    let same = |w: &Word| w.phonemes() == word.phonemes();
    (!same(first) && !same(second)).then_some(word)
}

/// The form that parts give in a language; `None` if it lacks one of them
/// or its affix, or if they give nothing new.
#[must_use]
pub fn compose(
    maker: &FormMaker<'_>,
    formation: &WordFormation,
    lexicon: &Lexicon,
    parts: Parts,
) -> Option<Word> {
    match parts {
        Parts::Derived { base, by } => {
            derive(maker, formation.affix(by)?, &lexicon.get(base)?.form)
        }
        Parts::Compound { first, second, .. } => {
            compound(maker, &lexicon.get(first)?.form, &lexicon.get(second)?.form)
        }
    }
}

/// A language as far as it makes words.
pub struct Workshop<'a> {
    pub maker: FormMaker<'a>,
    pub formation: &'a WordFormation,
    pub lexicon: &'a Lexicon,
    pub longest: usize,
    /// Its node id.
    pub id: &'a str,
}

impl Workshop<'_> {
    /// The words that the usual ways of expressing `concept` give, each with
    /// its making. `word` finds the lexeme for a part, or refuses it, and
    /// `used` holds the forms that are taken.
    pub fn options(
        &self,
        concept: &Concept,
        word: &dyn Fn(&ConceptId) -> Option<LexemeId>,
        used: &BTreeSet<String>,
    ) -> Vec<(Built, Word)> {
        let option = |way: &Way| {
            let parts = match way {
                Way::Derived { by, base } => Parts::Derived {
                    base: word(base)?,
                    by: *by,
                },
                Way::Compound { modifier, head } => {
                    let (modifier, head) = (word(modifier)?, word(head)?);
                    let head_last = self.formation.head_last;
                    let (first, second) = if head_last {
                        (modifier, head)
                    } else {
                        (head, modifier)
                    };
                    Parts::Compound {
                        first,
                        second,
                        head_last,
                    }
                }
            };
            let form = compose(&self.maker, self.formation, self.lexicon, parts)?;
            let fits = form.len() <= self.longest && !used.contains(&form.phonemes());
            let built = Built {
                parts,
                with: self.id.to_owned(),
            };
            fits.then_some((built, form))
        };
        concept.made.iter().filter_map(option).collect()
    }
}

/// Gives a proto-language built words in place of some of its roots. A part
/// is always a root, and a word that others are made of stays one. `keep`
/// are lexemes that the grammar already uses. Each concept draws from its
/// own stream under `stream`.
pub fn build(
    data: &FormationData,
    concepts: &LexiconData,
    (maker, formation): (FormMaker<'_>, &WordFormation),
    (seed, stream): (Seed, &str),
    keep: &BTreeSet<LexemeId>,
    lexicon: &mut Lexicon,
) {
    let mut used: BTreeSet<String> = lexicon.lexemes.iter().map(|l| l.form.phonemes()).collect();
    let mut parts_so_far: BTreeSet<LexemeId> = BTreeSet::new();
    for i in 0..lexicon.lexemes.len() {
        let lexeme = &lexicon.lexemes[i];
        let id = lexeme.id;
        let concept = lexeme.concepts.first().and_then(|c| concepts.concept(c));
        let Some(concept) = concept.filter(|c| !c.made.is_empty()) else {
            continue;
        };
        let mut rng = Stream::derive(seed, stream, &concept.id.0);
        let p = if concept.swadesh {
            data.core
        } else {
            data.built[usize::from(concept.frequency.clamp(1, 5) - 1)]
        };
        if !rng.chance(p) || keep.contains(&id) || parts_so_far.contains(&id) {
            continue;
        }
        let shop = Workshop {
            maker,
            formation,
            lexicon,
            longest: data.longest,
            id: "proto",
        };
        let root = |c: &ConceptId| {
            let l = lexicon.for_concept(&c.0)?;
            (l.id != id && l.built.is_none()).then_some(l.id)
        };
        let options = shop.options(concept, &root, &used);
        let Some((built, form)) = rng.choose(&options).cloned() else {
            continue;
        };
        match built.parts {
            Parts::Derived { base, .. } => parts_so_far.extend([base]),
            Parts::Compound { first, second, .. } => parts_so_far.extend([first, second]),
        }
        let lexeme = &mut lexicon.lexemes[i];
        used.remove(&lexeme.form.phonemes());
        used.insert(form.phonemes());
        lexeme.form = form;
        lexeme.origin = Origin::Coined;
        lexeme.built = Some(built);
    }
}

/// The share of a word's sounds, in percent, that may differ from what its
/// parts would give today before its making is no longer heard.
const RECOGNIZABLE: usize = 34;

/// The built words of a language whose making can no longer be heard: a part
/// has gone, or the word has drifted too far from what its parts would give
/// now. Where the affix makes no new words any more, the word is compared
/// with its base alone.
#[must_use]
pub fn obscured(
    maker: &FormMaker<'_>,
    formation: &WordFormation,
    lexicon: &Lexicon,
) -> Vec<Obscured> {
    // How many sounds differ, beside those that one has more than the other.
    let far = |a: &Word, b: &Word, extra: usize| {
        let (a, b) = (a.segments(), b.segments());
        let differ = edit_distance(&a, &b).saturating_sub(extra);
        differ * 100 > a.len().max(b.len()) * RECOGNIZABLE
    };
    let judge = |l: &super::Lexeme| {
        let parts = l.built.as_ref()?.parts;
        let remade = compose(maker, formation, lexicon, parts);
        let hidden = match (parts, &remade) {
            (_, Some(w)) => far(w, &l.form, 0),
            (Parts::Derived { base, .. }, None) => lexicon.get(base).is_none_or(|b| {
                let extra = l.form.segments().len().abs_diff(b.form.segments().len());
                far(&b.form, &l.form, extra)
            }),
            (Parts::Compound { .. }, None) => true,
        };
        hidden.then_some(Obscured {
            lexeme: l.id,
            remade,
        })
    };
    lexicon.lexemes.iter().filter_map(judge).collect()
}

/// An affix as it is recorded: where the language has harmony, in its shape
/// for words of the first set.
#[must_use]
pub fn first_shape(harmony: Option<&Harmony>, segs: Vec<Segment>) -> Morph {
    Morph(match harmony {
        Some(h) => h.shifted(&segs, Side::First),
        None => segs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_a_word_was_made_reads_back() {
        for text in ["12.agent@proto", "12+45*@a", "7*+3@ab"] {
            let built = text.parse::<Built>();
            assert_eq!(built.map(|b| b.to_string()), Ok(text.to_owned()));
        }
        for text in ["12.agent", "12.cook@a", "x+4*@a", ""] {
            assert!(text.parse::<Built>().is_err(), "{text}");
        }
    }
}
