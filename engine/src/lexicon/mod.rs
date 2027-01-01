//! The lexicon: which words a language has, and their forms.

pub mod catalogue;
pub mod formation;
pub mod forms;
pub mod kinship;
pub mod numerals;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::phonology::word::Word;
use crate::rng::Stream;
use catalogue::Gram;
use catalogue::{Concept, ConceptId, LexiconData, PartOfSpeech};
use catalogue::{KinPart, KinPattern};
use formation::Built;
use forms::FormMaker;

/// A lexeme's identifier, unique within the family. A daughter's inherited
/// lexeme keeps its parent's id, so the id follows one word down the tree,
/// and lexemes with the same id in two languages are cognate.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct LexemeId(pub u32);

/// Where a lexeme comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Origin {
    /// A root of the proto-language, with no further etymology.
    ProtoRoot,
    /// Made of the language's own words; [`Lexeme::built`] says of which.
    Coined,
    /// Inherited from the parent language's lexeme with the same id.
    Inherited,
    /// A word of unknown origin that replaced an older one on the branch
    /// from the parent; the branch's lexical changes say when.
    NewWord,
    /// A word borrowed from another language on the branch from the parent.
    Loan {
        /// The lender's node id.
        from: String,
    },
}

/// One word of the lexicon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Lexeme {
    pub id: LexemeId,
    /// The concepts it expresses; more than one when it colexifies.
    pub concepts: Vec<ConceptId>,
    pub pos: PartOfSpeech,
    /// The citation (underlying) form.
    pub form: Word,
    pub origin: Origin,
    /// What it was made of, if not a root: kept when it is inherited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<Built>,
    /// The gender of a noun, in a language that has them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gender: Option<Gram>,
    /// Its inflection class, if not the main one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<u8>,
}

impl Lexeme {
    /// Whether it expresses this concept.
    #[must_use]
    pub fn has(&self, concept: &str) -> bool {
        self.concepts.iter().any(|c| c.0 == concept)
    }
}

/// A language's lexicon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Lexicon {
    pub lexemes: Vec<Lexeme>,
    /// The Berlin–Kay stage of the colour vocabulary.
    pub colour_stage: String,
    /// Which relatives share a term: the name of the pattern of each part.
    pub kinship: BTreeMap<KinPart, String>,
}

impl Lexicon {
    /// The lexeme expressing `concept`, if any.
    #[must_use]
    pub fn for_concept(&self, concept: &str) -> Option<&Lexeme> {
        self.lexemes.iter().find(|l| l.has(concept))
    }

    /// Looks up a lexeme.
    #[must_use]
    pub fn get(&self, id: LexemeId) -> Option<&Lexeme> {
        self.lexemes.iter().find(|l| l.id == id)
    }

    /// Which lexeme expresses each concept.
    #[must_use]
    pub fn owners(&self) -> BTreeMap<ConceptId, LexemeId> {
        let of = |l: &Lexeme| l.concepts.clone().into_iter().map(|c| (c, l.id)).collect();
        self.lexemes.iter().flat_map::<Vec<_>, _>(of).collect()
    }

    /// How its words sound, without stress and tone: what a new word must not
    /// sound like.
    #[must_use]
    pub fn forms_in_use(&self) -> BTreeSet<String> {
        self.lexemes.iter().map(|l| l.form.phonemes()).collect()
    }

    /// Adds a word, after the last one of its class.
    pub fn add(
        &mut self,
        concept: &Concept,
        form: Word,
        origin: Origin,
        built: Option<Built>,
    ) -> LexemeId {
        let id = self.lexemes.iter().map(|l| l.id.0 + 1).max();
        let id = LexemeId(id.unwrap_or(0));
        let last = self.lexemes.iter().rposition(|l| l.pos == concept.pos);
        let lexeme = Lexeme {
            id,
            concepts: vec![concept.id.clone()],
            pos: concept.pos,
            form,
            origin,
            built,
            gender: None,
            class: None,
        };
        let at = last.map_or(self.lexemes.len(), |i| i + 1);
        self.lexemes.insert(at, lexeme);
        id
    }
}

/// Groups concepts into the sets that share one word.
fn concept_groups(
    data: &LexiconData,
    kinship: &[&KinPattern],
    rng: &mut Stream,
) -> (Vec<Vec<ConceptId>>, String) {
    // Union-find over concept indices, in data order.
    let index: BTreeMap<&ConceptId, usize> = data
        .concepts
        .iter()
        .enumerate()
        .map(|(i, c)| (&c.id, i))
        .collect();
    let mut parent: Vec<usize> = (0..data.concepts.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let join = |parent: &mut Vec<usize>, a: &ConceptId, b: &ConceptId| {
        if let (Some(&x), Some(&y)) = (index.get(a), index.get(b)) {
            let (rx, ry) = (root(parent, x), root(parent, y));
            // The earlier concept in the list stays the representative.
            parent[rx.max(ry)] = rx.min(ry);
        }
    };

    let stage = rng.choose_weighted(&data.colex.colour_stages, |s| s.weight);
    let stage_name = stage.map_or_else(|| "V+".to_owned(), |s| s.stage.clone());
    if let Some(stage) = stage {
        for group in &stage.groups {
            for pair in group.windows(2) {
                join(&mut parent, &pair[0], &pair[1]);
            }
        }
    }
    for group in kinship.iter().flat_map(|p| &p.groups) {
        for pair in group.windows(2) {
            join(&mut parent, &pair[0], &pair[1]);
        }
    }
    for pair in &data.colex.pairs {
        if rng.chance(pair.p) {
            join(&mut parent, &pair.concepts[0], &pair.concepts[1]);
        }
    }

    let mut groups: BTreeMap<usize, Vec<ConceptId>> = BTreeMap::new();
    let everywhere = |(_, c): &(usize, &catalogue::Concept)| c.is_universal();
    for (i, c) in data.concepts.iter().enumerate().filter(everywhere) {
        let r = root(&mut parent, i);
        groups.entry(r).or_default().push(c.id.clone());
    }
    (groups.into_values().collect(), stage_name)
}

/// Generates the proto-language's lexicon. Each group of colexified
/// concepts gets one root. `stream` names this language's random streams.
pub fn generate(
    data: &LexiconData,
    maker: &FormMaker<'_>,
    seed: crate::rng::Seed,
    stream: &str,
) -> Lexicon {
    let mut rng = Stream::derive(seed, stream, "concepts");
    let kinship = kinship::draw(data, &mut Stream::derive(seed, stream, "kinship"));
    let (groups, colour_stage) = concept_groups(data, &kinship, &mut rng);
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut lexemes = Vec::with_capacity(groups.len());
    for (i, group) in groups.into_iter().enumerate() {
        let Some(head) = data.concept(&group[0]) else {
            continue;
        };
        // Each lexeme draws from its own stream, so adding a concept to the
        // data does not change every later word.
        let mut word_rng = Stream::derive(seed, stream, &format!("root/{}", head.id));
        let frequency = group
            .iter()
            .filter_map(|c| data.concept(c))
            .map(|c| c.frequency)
            .min()
            .unwrap_or(head.frequency);
        let form = maker.root(frequency, &mut word_rng, &used);
        used.insert(form.phonemes());
        lexemes.push(Lexeme {
            id: LexemeId(u32::try_from(i).unwrap_or(u32::MAX)),
            concepts: group,
            pos: head.pos,
            form,
            origin: Origin::ProtoRoot,
            built: None,
            gender: None,
            class: None,
        });
    }
    Lexicon {
        lexemes,
        colour_stage,
        kinship: kinship.iter().map(|p| (p.part, p.name.clone())).collect(),
    }
}

/// Adds the words that only a language with a certain grammar has, such as an
/// inclusive 'we', each after the word of the concept before it in the list.
/// To be called when the grammar turns out to ask for those that are `called`
/// for.
pub fn add_called_for(
    data: &LexiconData,
    called: &dyn Fn(&Concept) -> bool,
    maker: &FormMaker<'_>,
    seed: crate::rng::Seed,
    stream: &str,
    lexicon: &mut Lexicon,
) {
    let mut used = lexicon.forms_in_use();
    let mut next = lexicon.lexemes.iter().map(|l| l.id.0 + 1).max();
    for (i, c) in data.concepts.iter().enumerate() {
        if !called(c) || lexicon.for_concept(&c.id.0).is_some() {
            continue;
        }
        let mut rng = Stream::derive(seed, stream, &format!("root/{}", c.id));
        let form = maker.root(c.frequency, &mut rng, &used);
        used.insert(form.phonemes());
        let before = i.checked_sub(1).and_then(|j| data.concepts.get(j));
        let at = before
            .and_then(|b| {
                lexicon
                    .lexemes
                    .iter()
                    .position(|l| l.concepts.contains(&b.id))
            })
            .map_or(lexicon.lexemes.len(), |p| p + 1);
        let id = next.unwrap_or(0);
        next = Some(id + 1);
        lexicon.lexemes.insert(
            at,
            Lexeme {
                id: LexemeId(id),
                concepts: vec![c.id.clone()],
                pos: c.pos,
                form,
                origin: Origin::ProtoRoot,
                built: None,
                gender: None,
                class: None,
            },
        );
    }
}
