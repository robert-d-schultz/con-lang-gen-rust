//! The typed contents of `data/concepts.toml` and `data/colexification.toml`.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::rng::Probability;

/// A concept's identifier, such as `hand` or `you_sg`.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct ConceptId(pub String);

impl std::fmt::Display for ConceptId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Part of speech.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PartOfSpeech {
    Noun,
    Verb,
    Adjective,
    Pronoun,
    Numeral,
    Adverb,
    Adposition,
    Conjunction,
    Particle,
    Determiner,
    Question,
}

impl PartOfSpeech {
    /// Whether words of this class take inflection.
    #[must_use]
    pub const fn is_open_class(self) -> bool {
        matches!(self, Self::Noun | Self::Verb | Self::Adjective)
    }
}

/// Whether something that happens to a thing is thought of as coming from the
/// thing itself, like freezing, or from someone, like breaking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComesFrom {
    Inside,
    Outside,
}

/// One concept.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Concept {
    pub id: ConceptId,
    pub gloss: String,
    pub pos: PartOfSpeech,
    pub field: String,
    /// 1 (most stable) to 5.
    pub stability: u8,
    /// 1 (most frequent) to 5.
    pub frequency: u8,
    #[serde(default)]
    pub swadesh: bool,
    /// Only languages that tell an inclusive from an exclusive 'we' have a
    /// word for it.
    #[serde(default)]
    pub only_with_clusivity: bool,
    /// Only languages that say `self` with a word of its own have it.
    #[serde(default)]
    pub only_as_reflexive: bool,
    /// Its gloss in such a language, where that differs.
    #[serde(default)]
    pub clusivity_gloss: Option<String>,
    /// Usual ways to make a word for it out of others.
    #[serde(default)]
    pub made: Vec<Way>,
    /// For a verb said both of what happens to a thing and of who brings it
    /// about, where that is thought to come from.
    #[serde(default)]
    pub comes_from: Option<ComesFrom>,
    /// The verb whose use with an object this one takes over. Only a language
    /// with two roots for such pairs has it.
    #[serde(default)]
    pub with_object: Option<ConceptId>,
    /// For a number, which one. Above five it has a word only where the
    /// language's way of counting gives it one.
    #[serde(default)]
    pub value: Option<u32>,
}

impl Concept {
    /// Whether every language has a word for it.
    #[must_use]
    pub fn is_universal(&self) -> bool {
        let special =
            self.only_with_clusivity || self.only_as_reflexive || self.with_object.is_some();
        !special && self.value.is_none_or(|v| v <= 5)
    }

    /// The first word of the gloss, as Leipzig glosses use one word.
    #[must_use]
    pub fn short_gloss(&self) -> &str {
        self.gloss
            .split([',', ' ', '('])
            .next()
            .unwrap_or(&self.gloss)
    }

    /// All the words of the gloss as one, for where the first would not do:
    /// `father's.brother`.
    fn whole_gloss(&self) -> String {
        let words = self
            .gloss
            .split(|c: char| !c.is_alphanumeric() && c != '\'');
        let words: Vec<&str> = words.filter(|w| !w.is_empty()).collect();
        words.join(".")
    }

    /// The English gloss, in a family that does or does not tell an
    /// inclusive from an exclusive 'we'.
    #[must_use]
    pub fn gloss_in(&self, clusivity: bool) -> &str {
        match &self.clusivity_gloss {
            Some(g) if clusivity => g,
            _ => &self.gloss,
        }
    }
}

/// `data/concepts.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConceptFile {
    pub concepts: Vec<Concept>,
}

/// A colexification and its probability.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColexPair {
    pub concepts: [ConceptId; 2],
    pub p: Probability,
}

/// One Berlin–Kay stage: which colour concepts share a word.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColourStage {
    pub stage: String,
    pub weight: u32,
    pub groups: Vec<Vec<ConceptId>>,
}

/// `data/colexification.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColexFile {
    pub pairs: Vec<ColexPair>,
    pub colour_stages: Vec<ColourStage>,
    /// The chance within a thousand years that a part of the kin terms is
    /// arranged anew.
    pub kinship_change: Probability,
    pub kinship: Vec<KinPattern>,
    pub covering: Vec<Covering>,
}

/// The lexicon catalogues, cross-checked.
#[derive(Clone, Debug)]
pub struct LexiconData {
    /// Not to be changed, since `places` says where each is.
    pub concepts: Vec<Concept>,
    pub colex: ColexFile,
    places: BTreeMap<ConceptId, usize>,
}

impl LexiconData {
    /// The concept that takes over the use of this one with an object, where a
    /// language has two roots for such pairs.
    #[must_use]
    pub fn partner(&self, id: &str) -> Option<&Concept> {
        let of = |c: &&Concept| c.with_object.as_ref().is_some_and(|x| x.0 == id);
        self.concepts.iter().find(of)
    }

    /// The concepts that some languages use one word for with this one.
    pub fn related<'a>(&'a self, id: &'a ConceptId) -> impl Iterator<Item = &'a ConceptId> {
        self.colex
            .pairs
            .iter()
            .filter_map(move |p| match &p.concepts {
                [a, b] if a == id => Some(b),
                [a, b] if b == id => Some(a),
                _ => None,
            })
    }

    /// What the sign for the word of each concept is called: the first word
    /// of its gloss, or all of them where another concept has that name.
    #[must_use]
    pub fn sign_names(&self) -> BTreeMap<&ConceptId, String> {
        let mut same: BTreeMap<&str, usize> = BTreeMap::new();
        for c in &self.concepts {
            *same.entry(c.short_gloss()).or_default() += 1;
        }
        let name = |c: &Concept| {
            let short = c.short_gloss();
            let name = if same[short] > 1 {
                c.whole_gloss()
            } else {
                short.to_owned()
            };
            name.to_uppercase()
        };
        self.concepts.iter().map(|c| (&c.id, name(c))).collect()
    }

    /// Combines the two files, checking that every concept they mention
    /// exists and that ids are unique.
    pub fn from_parts(concepts: ConceptFile, colex: ColexFile) -> Result<Self, String> {
        let mut ids = BTreeSet::new();
        for c in &concepts.concepts {
            if !ids.insert(&c.id) {
                return Err(format!("duplicate concept id {}", c.id));
            }
            if !(1..=5).contains(&c.stability) || !(1..=5).contains(&c.frequency) {
                return Err(format!(
                    "concept {}: stability and frequency are 1 to 5",
                    c.id
                ));
            }
        }
        for c in &concepts.concepts {
            for way in &c.made {
                way.validate(c, &concepts.concepts)?;
            }
        }
        let mentioned = colex.pairs.iter().flat_map(|p| p.concepts.iter()).chain(
            colex
                .colour_stages
                .iter()
                .flat_map(|s| s.groups.iter().flatten()),
        );
        for id in mentioned {
            if !ids.contains(id) {
                return Err(format!("colexification.toml mentions unknown concept {id}"));
            }
        }
        let places = concepts.concepts.iter().enumerate();
        let data = Self {
            places: places.map(|(i, c)| (c.id.clone(), i)).collect(),
            concepts: concepts.concepts,
            colex,
        };
        validate_kinship(&data)?;
        Ok(data)
    }

    /// The concept of a number.
    #[must_use]
    pub fn number(&self, value: u32) -> Option<&Concept> {
        self.concepts.iter().find(|c| c.value == Some(value))
    }

    /// Looks up a concept.
    #[must_use]
    pub fn concept(&self, id: &ConceptId) -> Option<&Concept> {
        self.concepts.get(*self.places.get(id)?)
    }
}

/// A grammatical value, glossed with its Leipzig abbreviation (`PL`, `ACC`).
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct Gram(pub String);

impl std::fmt::Display for Gram {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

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
    fn validate(&self, concept: &Concept, all: &[Concept]) -> Result<(), String> {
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

/// A part of the kin terms that is arranged on its own.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum KinPart {
    Siblings,
    /// Parents with their brothers and sisters.
    Parents,
    Grandparents,
}

impl KinPart {
    pub const ALL: [Self; 3] = [Self::Siblings, Self::Parents, Self::Grandparents];
}

/// `[[kinship]]` of `data/colexification.toml`: one way to arrange a part.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KinPattern {
    pub part: KinPart,
    pub name: String,
    pub weight: u32,
    /// The relatives that share a term: every relative of the part is in one
    /// group.
    pub groups: Vec<Vec<ConceptId>>,
}

/// `[[covering]]`: the gloss of a word that covers these concepts, and
/// perhaps more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Covering {
    pub concepts: Vec<ConceptId>,
    pub gloss: String,
}

impl LexiconData {
    /// The pattern of a part with this name.
    #[must_use]
    pub fn kin_pattern(&self, part: KinPart, name: &str) -> Option<&KinPattern> {
        let mut patterns = self.colex.kinship.iter();
        patterns.find(|p| p.part == part && p.name == name)
    }

    /// The relatives whose terms the patterns arrange.
    #[must_use]
    pub fn kin(&self) -> BTreeSet<&ConceptId> {
        let patterns = self.colex.kinship.iter();
        patterns.flat_map(|p| p.groups.iter().flatten()).collect()
    }
}

/// Checks that each part has a pattern and that its patterns arrange the
/// same known concepts, each once.
fn validate_kinship(data: &LexiconData) -> Result<(), String> {
    for part in KinPart::ALL {
        let mut seen: Option<BTreeSet<&ConceptId>> = None;
        for p in data.colex.kinship.iter().filter(|p| p.part == part) {
            let all: Vec<&ConceptId> = p.groups.iter().flatten().collect();
            let set: BTreeSet<&ConceptId> = all.iter().copied().collect();
            if set.len() != all.len() || seen.as_ref().is_some_and(|s| *s != set) {
                return Err(format!("the pattern {} does not fit {part:?}", p.name));
            }
            seen = Some(set);
        }
        let known = |c: &&ConceptId| data.concept(c).is_none();
        match seen {
            None => return Err(format!("{part:?} has no pattern")),
            Some(set) => {
                if let Some(c) = set.into_iter().find(known) {
                    return Err(format!("unknown concept {c}"));
                }
            }
        }
    }
    let mut covered = data.colex.covering.iter().flat_map(|c| &c.concepts);
    match covered.find(|c| data.concept(c).is_none()) {
        Some(c) => Err(format!("unknown concept {c}")),
        None => Ok(()),
    }
}
