//! Example sentences (docs/parts/grammar.md): a meaning from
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
mod literal;
mod reference;
mod reword;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::data::Catalogue;
use crate::family::{Each, Node};
use crate::grammar::Niche;
use crate::grammar::functions::Reference;
use crate::grammar::terms::Category;
use crate::language::Language;
use crate::lexicon::LexemeId;
use crate::lexicon::catalogue::{ConceptId, Gram};
use crate::phonology::orthography::Orthography;
use crate::phonology::word::{Morph, Word};
use crate::rng::{Seed, Stream};
use crate::world::World;
use build::Speaker;
use catalogue::{Choice, Evidence};
use reference::Discourse;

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
    /// A subject pronoun, or a copula, left out.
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
    /// What it says word for word, where the language puts the matter in
    /// another way than English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub literal: Option<String>,
    pub words: Vec<Token>,
    pub tree: Tree,
}

/// A language's example sentences and its telling of the parallel text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Sentences {
    pub examples: Vec<Sentence>,
    pub text: Vec<Sentence>,
}

impl Sentences {
    /// Every sentence, the examples first.
    pub fn all(&self) -> impl Iterator<Item = &Sentence> {
        self.examples.iter().chain(&self.text)
    }

    pub(crate) fn all_mut(&mut self) -> impl Iterator<Item = &mut Sentence> {
        self.examples.iter_mut().chain(&mut self.text)
    }
}

/// Whether the language calls for an example: the lever, or some lever, is
/// set apart in its niche, and the grammar has the value it shows. It may
/// lack the words, for what its speakers have never seen.
#[must_use]
pub fn is_called_for(lang: &Language, t: &catalogue::Template) -> bool {
    let known = |c: &str| lang.lexicon.for_concept(c).is_some();
    let mut all = t.fillings.iter();
    has_use_for(lang, t) && all.any(|c| catalogue::is_sayable(&t.clause, c, &known))
}

/// Whether the grammar has what an example shows.
fn has_use_for(lang: &Language, t: &catalogue::Template) -> bool {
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
    // A marker that has worn away shows nothing.
    let marks = |m| {
        lang.grammar.modal(m).is_some_and(|g| {
            let mut verbs = lang.grammar.syntax.modals.iter();
            verbs.any(|a| a.gram == *g) || morphology.is_heard(Category::Modality, g)
        })
    };
    let refers = |r: &Reference| {
        let article = morphology.article_for(*r);
        article.is_some_and(|g| morphology.is_heard(Category::Definiteness, g))
    };
    let grammar = &lang.grammar;
    let follows = |(c, p)| grammar.syntax.pattern(c) == Some(p);
    t.niche.is_none_or(apart)
        && t.pattern.is_none_or(follows)
        && (!t.past_copula || grammar.copula(true) != grammar.copula(false))
        && t.needs.as_ref().is_none_or(|(c, g)| morphology.has(*c, g))
        && t.category.is_none_or(|c| morphology.system(c).is_some())
        && (t.word.as_ref()).is_none_or(|w| lang.lexicon.for_concept(&w.0).is_some())
        && (t.patterns.as_ref()).is_none_or(|(c, all)| {
            let own = lang.grammar.syntax.pattern(*c);
            own.is_some_and(|p| all.contains(&p))
        })
        && t.clause.modal.is_none_or(marks)
        && (t.article.is_empty() || t.article.iter().any(refers))
        && (t.classifier).is_none_or(|u| lang.grammar.syntax.classifies(u))
}

/// Which word a language has for each concept, as
/// [`Lexicon::for_concept`](crate::lexicon::Lexicon::for_concept) finds it.
/// The examples ask for thousands.
struct Dictionary<'a>(BTreeMap<&'a str, LexemeId>);

impl<'a> Dictionary<'a> {
    fn of(lang: &'a Language) -> Self {
        let mut out = BTreeMap::new();
        for l in &lang.lexicon.lexemes {
            for c in &l.concepts {
                out.entry(c.0.as_str()).or_insert(l.id);
            }
        }
        Self(out)
    }

    /// Whether each of the concepts that some terms name has a word of its
    /// own. `None` if one has no word.
    fn tells_apart(&self, terms: &[&catalogue::Term], choice: &Choice) -> Option<bool> {
        let named = terms.iter().filter_map(|t| t.concept(choice));
        let mut named: Vec<&str> = named.collect();
        named.sort_unstable();
        named.dedup();
        let words = named.iter().map(|c| self.0.get(c).copied());
        let mut words: Vec<LexemeId> = words.collect::<Option<_>>()?;
        words.sort_unstable();
        words.dedup();
        Some(words.len() == named.len())
    }

    /// The ways to fill an example's slots with words the language has, and
    /// with different ones if it can be.
    fn choices<'t>(&self, t: &'t catalogue::Template) -> Vec<&'t Choice> {
        let terms = catalogue::terms_of(&t.clause);
        let all = t.fillings.iter();
        let all = all.filter_map(|c| Some((c, self.tells_apart(&terms, c)?)));
        let mut all: Vec<(&Choice, bool)> = all.collect();
        prefer(&mut all, |(_, apart)| *apart);
        all.into_iter().map(|(c, _)| c).collect()
    }
}

/// What the examples of a family have said so far.
#[derive(Default)]
struct Said {
    /// The sentences, by their translations.
    sentences: BTreeSet<String>,
    /// How often each concept has filled a slot.
    concepts: BTreeMap<ConceptId, i64>,
}

/// Whether any word has the marker of a value.
fn shows(words: &[Token], gram: &Gram) -> bool {
    let mut morphs = words.iter().flat_map(|w| &w.morphs);
    morphs.any(|m| m.grammatical && m.gloss.split('.').any(|g| g == gram.0))
}

/// Drops what does not pass, unless nothing does.
fn prefer<T>(all: &mut Vec<T>, pass: impl Fn(&T) -> bool) {
    if all.iter().any(&pass) {
        all.retain(pass);
    }
}

fn compose(
    seed: Seed,
    cat: &Catalogue,
    id: &str,
    (lang, orthography): (&Language, &Orthography),
    (text, locals): (Option<&catalogue::Text>, &Choice),
    (said, specialties): (&mut Said, &BTreeSet<ConceptId>),
) -> Sentences {
    let data = &cat.sentences;
    let translate = |english: &str, choice: &Choice| {
        data.translate(&cat.lexicon, english, choice)
            .unwrap_or_else(|_| english.to_owned())
    };
    // How often each concept has filled a slot in this language.
    let mut own: BTreeMap<ConceptId, i64> = BTreeMap::new();
    let dictionary = Dictionary::of(lang);
    let examples = data
        .examples
        .iter()
        .filter(|t| has_use_for(lang, t))
        .filter_map(|t| {
            let mut rng = Stream::derive(seed, &format!("{id}/sentences"), &t.id);
            let all = dictionary.choices(t).into_iter();
            let all = all.map(|c| (c, translate(&t.english, c)));
            let mut all: Vec<(&Choice, String)> = all.collect();
            prefer(&mut all, |(_, english)| !said.sentences.contains(english));
            let against = |c: &Choice| -> i64 {
                let one = |c: &ConceptId| {
                    let uses = |of: &BTreeMap<ConceptId, i64>| of.get(c).copied().unwrap_or(0);
                    data.variety.chapter * uses(&own) + data.variety.family * uses(&said.concepts)
                        - data.variety.specialty * i64::from(specialties.contains(c))
                };
                c.values().map(one).sum()
            };
            let costs: Vec<i64> = all.iter().map(|(c, _)| against(c)).collect();
            let least = *costs.iter().min()?;
            let best: Vec<&(&Choice, String)> = (all.iter().zip(costs))
                .filter(|(_, c)| *c == least)
                .map(|(c, _)| c)
                .collect();
            let (mut choice, mut english) = (*rng.choose(&best)?).clone();
            let speaker_with = |choice| {
                let speaker = Speaker::new(cat, (lang, orthography), choice, t.evidence);
                speaker.emphatic(t.emphatic)
            };
            let clause_with = |choice| Discourse::new(choice).follow(&t.clause, []);
            // The marker that the example is for may be silent in the words
            // of one inflection class: then others show it better.
            if let Some((category, gram)) = &t.needs
                && lang.grammar.morphology.is_heard(*category, gram)
            {
                let shown = |choice| {
                    let said = speaker_with(choice).say(&clause_with(choice));
                    said.is_some_and(|(_, words)| shows(&words, gram))
                };
                if !shown(choice)
                    && let Some(other) = all.iter().find(|(c, _)| shown(c))
                {
                    (choice, english) = other.clone();
                }
            }
            let (speaker, clause) = (speaker_with(choice), clause_with(choice));
            let (tree, words) = speaker.say(&clause)?;
            let literal = speaker.literal(&clause, &english);
            let literal = literal.filter(|_| !t.by_form);
            for c in choice.values() {
                *own.entry(c.clone()).or_default() += 1;
            }
            said.sentences.insert(english.clone());
            Some(Sentence {
                id: t.id.clone(),
                translation: english,
                literal,
                words,
                tree,
            })
        })
        .collect();
    for (c, n) in own {
        *said.concepts.entry(c).or_default() += n;
    }
    let mut talk = Discourse::new(locals);
    let told = text.map_or(&[][..], |t| &t.sentences);
    let text = told
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let speaker = Speaker::new(cat, (lang, orthography), locals, Evidence::Reported);
            let clause = talk.follow(&s.clause, told[i + 1..].iter().map(|s| &s.clause));
            let (tree, words) = speaker.say(&clause)?;
            let translation = translate(&s.english, locals);
            Some(Sentence {
                id: (i + 1).to_string(),
                literal: speaker.literal(&clause, &translation),
                translation,
                words,
                tree,
            })
        })
        .collect();
    Sentences { examples, text }
}

/// What the languages of a family are heard to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texts {
    /// The title of the parallel text, or nothing if there is none.
    pub title: String,
    pub sentences: Each<Sentences>,
}

/// Gives every language of a family its sentences.
#[must_use]
pub fn compose_family(
    seed: Seed,
    cat: &Catalogue,
    world: &World,
    root: &Node,
    spelling: &Each<Orthography>,
) -> Texts {
    let first = world.people(&root.id);
    let land = first.and_then(|p| world.region(p.home)).map(|r| r.terrain);
    let suits = |t: &catalogue::Text| {
        let living = first.is_some_and(|p| t.suits.subsistence.contains(&p.society.subsistence));
        let there = land.is_some_and(|l| t.suits.terrains.contains(&l));
        1 + 2 * u32::from(living) + 2 * u32::from(there)
    };
    let nodes = root.nodes();
    let known = |c: &str| {
        let mut all = nodes.iter().map(|n| &n.language.lexicon);
        all.all(|l| l.for_concept(c).is_some())
    };
    let data = &cat.sentences;
    let living = first.map(|p| p.society.subsistence);
    let locals = data.locals(living, land, &|c| known(&c.0));
    // A text that every language of the family has the words for.
    let sayable = |t: &&catalogue::Text| {
        let mut all = t.sentences.iter();
        all.all(|s| catalogue::is_sayable(&s.clause, &locals, &known))
    };
    let texts: Vec<&catalogue::Text> = data.texts.iter().filter(sayable).collect();
    let text = Stream::new(seed, "text").choose_weighted(&texts, |t| suits(t));
    let text = text.copied();
    let mut said = Said::default();
    let mut sentences = Each::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        stack.extend(&node.children);
        let Some(orthography) = spelling.get(&node.id) else {
            continue;
        };
        let known = world.specialties(&cat.world, &node.id);
        let own = compose(
            seed,
            cat,
            &node.id,
            (&node.language, orthography),
            (text, &locals),
            (&mut said, &known),
        );
        sentences.insert(node.id.clone(), own);
    }
    let title = text.map(|t| t.title.as_str()).unwrap_or_default();
    let title = (cat.sentences).translate(&cat.lexicon, title, &locals);
    Texts {
        title: title.unwrap_or_default(),
        sentences,
    }
}
