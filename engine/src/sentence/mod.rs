//! Example sentences (DESIGN.md "M5 as built"): a meaning from
//! `data/sentences.toml`, put into words by a language's own grammar.
//!
//! The order of the clause is that of [`Syntax::clause_among`]: this module
//! replaces the subject, object and verb of that tree with phrases, and
//! never orders them itself. Everything a sentence shows is in its tree,
//! whose words, read off in order, are the sentence.
//!
//! [`Syntax::clause_among`]: crate::grammar::Syntax::clause_among

mod build;
pub mod catalogue;
mod reword;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::data::Catalogue;
use crate::grammar::Niche;
use crate::lexicon::LexemeId;
use crate::phonology::word::{Morph, Word};
use crate::record::{Language, LanguageNode};
use crate::rng::{Seed, Stream};
use crate::world::World;
use build::Speaker;
use catalogue::Choice;

/// One morph of a word in a sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GlossedMorph {
    pub form: Morph,
    pub gloss: String,
    /// Whether the gloss is an abbreviation (`PST`) rather than an English
    /// word.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grammatical: bool,
}

/// One word of a sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Token {
    pub word: Word,
    pub spelling: String,
    /// Its morphs in order, before any repair where they meet.
    pub morphs: Vec<GlossedMorph>,
    /// The word of the lexicon it is a form of; `None` for a particle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lexeme: Option<LexemeId>,
    /// The word in the language's own script, in private-use characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
}

/// The kind of a phrase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhraseLabel {
    Sentence,
    /// A clause with the word that introduces it, or with something moved to
    /// its front.
    Complementizer,
    Verb,
    /// A verb and the particles beside it.
    VerbGroup,
    Noun,
    Adposition,
}

/// The class of a word in a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WordClass {
    Noun,
    Pronoun,
    Verb,
    Adjective,
    /// 'This' and 'that', and words such as 'many'.
    Determiner,
    Numeral,
    /// What stands with a number.
    Classifier,
    Adposition,
    Conjunction,
    /// A word that introduces a clause.
    Complementizer,
    Particle,
}

/// A sentence's phrase-structure tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tree {
    Phrase {
        label: PhraseLabel,
        children: Vec<Tree>,
    },
    /// A word, by its place in the sentence, counted from 0.
    Word {
        class: WordClass,
        index: usize,
    },
    /// A constituent moved to the front from where its trace is.
    Moved {
        id: u8,
        tree: Box<Tree>,
    },
    Trace {
        id: u8,
    },
    /// A subject pronoun left out.
    Dropped,
    /// The place of the noun that a relative clause modifies.
    Gap,
}

impl Tree {
    /// The places of its words, in the tree's order.
    #[must_use]
    pub fn words(&self) -> Vec<usize> {
        match self {
            Self::Phrase { children, .. } => children.iter().flat_map(Self::words).collect(),
            Self::Word { index, .. } => vec![*index],
            Self::Moved { tree, .. } => tree.words(),
            Self::Trace { .. } | Self::Dropped | Self::Gap => Vec::new(),
        }
    }
}

/// A sentence in one language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sentence {
    /// What it exemplifies, as named in the data; a text's sentences are
    /// numbered.
    pub id: String,
    pub translation: String,
    pub words: Vec<Token>,
    pub tree: Tree,
}

/// A language's example sentences and its telling of the parallel text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sentences {
    pub examples: Vec<Sentence>,
    pub text: Vec<Sentence>,
}

/// Whether the language calls for an example: the lever, or some lever, is
/// set apart in its niche, and the grammar has the value it shows.
#[must_use]
pub fn is_called_for(lang: &Language, t: &catalogue::Template) -> bool {
    let levers = lang.grammar.syntax.levers();
    let apart = |niche: Niche| {
        let of_interest = levers
            .iter()
            .filter(|(l, _)| t.lever.is_none_or(|x| x == **l));
        of_interest.into_iter().any(|(_, s)| {
            s.exceptions.contains(&niche) || s.rival.as_ref().is_some_and(|r| r.niche == niche)
        })
    };
    let morphology = &lang.grammar.morphology;
    t.niche.is_none_or(apart)
        && t.needs.as_ref().is_none_or(|(c, g)| morphology.has(*c, g))
        && choices(lang, t).next().is_some()
}

/// The ways to fill an example's slots with words the language has. It may
/// lack those for what its speakers have never seen.
fn choices<'a>(lang: &'a Language, t: &'a catalogue::Template) -> impl Iterator<Item = &'a Choice> {
    let known = |c: &str| lang.lexicon.for_concept(c).is_some();
    let all = t.choices.iter();
    all.filter(move |c| catalogue::is_sayable(&t.clause, c, &known))
}

fn compose(
    seed: Seed,
    cat: &Catalogue,
    id: &str,
    lang: &Language,
    (text, locals): (Option<&catalogue::Text>, &Choice),
) -> Sentences {
    let data = &cat.sentences;
    let translate = |english: &str, choice: &Choice| {
        data.translate(&cat.lexicon, english, choice)
            .unwrap_or_else(|_| english.to_owned())
    };
    let examples = data
        .examples
        .iter()
        .filter(|t| is_called_for(lang, t))
        .filter_map(|t| {
            // A stream each, so a new example changes no other.
            let mut rng = Stream::derive(seed, &format!("{id}/sentences"), &t.id);
            let choices: Vec<&Choice> = choices(lang, t).collect();
            let choice = *rng.choose(&choices)?;
            let (tree, words) = Speaker::new(cat, lang, choice, false)
                .emphatic(t.emphatic)
                .say(&t.clause)?;
            Some(Sentence {
                id: t.id.clone(),
                translation: translate(&t.english, choice),
                words,
                tree,
            })
        })
        .collect();
    let text = text
        .iter()
        .flat_map(|t| &t.sentences)
        .enumerate()
        .filter_map(|(i, s)| {
            let (tree, words) = Speaker::new(cat, lang, locals, true).say(&s.clause)?;
            Some(Sentence {
                id: (i + 1).to_string(),
                translation: translate(&s.english, locals),
                words,
                tree,
            })
        })
        .collect();
    Sentences { examples, text }
}

/// Gives every language of a family its sentences. Returns the title of the
/// text they all tell, which suits the life of the first people.
pub fn compose_family(
    seed: Seed,
    cat: &Catalogue,
    world: &World,
    root: &mut LanguageNode,
) -> String {
    let first = world.people(&root.id);
    let land = first.and_then(|p| world.region(p.home)).map(|r| r.terrain);
    let suits = |t: &catalogue::Text| {
        let living = first.is_some_and(|p| t.suits.livelihoods.contains(&p.livelihood));
        let there = land.is_some_and(|l| t.suits.terrains.contains(&l));
        1 + 2 * u32::from(living) + 2 * u32::from(there)
    };
    let nodes = root.nodes();
    let known = |c: &str| {
        let mut all = nodes.iter().map(|n| &n.language.lexicon);
        all.all(|l| l.for_concept(c).is_some())
    };
    let data = &cat.sentences;
    let living = first.map(|p| p.livelihood);
    let locals = data.locals(living, land, &|c| known(&c.0));
    // A text that every language of the family has the words for.
    let sayable = |t: &&catalogue::Text| {
        let mut all = t.sentences.iter();
        all.all(|s| catalogue::is_sayable(&s.clause, &locals, &known))
    };
    let texts: Vec<&catalogue::Text> = data.texts.iter().filter(sayable).collect();
    let text = Stream::new(seed, "text").choose_weighted(&texts, |t| suits(t));
    let text = text.copied();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        node.language.sentences = compose(seed, cat, &node.id, &node.language, (text, &locals));
        stack.extend(node.children.iter_mut());
    }
    let title = text.map(|t| t.title.as_str()).unwrap_or_default();
    let title = (cat.sentences).translate(&cat.lexicon, title, &locals);
    title.unwrap_or_default()
}
