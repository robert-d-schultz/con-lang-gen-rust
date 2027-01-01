//! Grammar: syntax parameters, morphology and paradigms.

pub mod catalogue;
pub mod construction;
pub mod copula;
pub mod degree;
pub mod functions;
pub mod inflection;
pub mod reflexive;
pub mod syntax;
pub mod terms;
pub mod uses;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lexicon::Lexicon;
use crate::lexicon::catalogue::Gram;
use crate::lexicon::catalogue::{ConceptId, LexiconData};
use crate::lexicon::formation::WordFormation;
use crate::lexicon::forms::{AffixShape, FormMaker};
use crate::lexicon::{Lexeme, LexemeId};
use crate::phonology::catalogue::Side;
use crate::phonology::catalogue::{Weighted, pick};
use crate::phonology::harmony::Harmony;
use crate::phonology::segment::Segment;
use crate::phonology::word::{Morph, Tone, Word};
use crate::rng::{Probability, Stream};
use catalogue::{GrammarData, PronounData, Traits};
use functions::{Auxiliary, FunctionData, Means, Modal, Range, Reference};
pub use inflection::{
    Ending, EndingRule, GenderRules, InflectionClass, MeaningRule, Process, SoundPair, StemPlace,
    Suppletion,
};
use inflection::{draw_classes, draw_gender, draw_reduplication};
pub use syntax::{Lever, Niche, Rival, Role, Setting, Syntax};
use terms::{
    Alignment, BasicOrder, Category, Host, INCLUSIVE, MorphType, OF_OBJECT, Person, PolarQuestion,
};

/// How a category is expressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Expression {
    /// Bound affixes on the host.
    Affix,
    /// Free particles next to the host.
    Particle,
    /// Some values by affixes and others by particles.
    Mixed,
}

/// A category a language has, with its values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CategorySystem {
    pub category: Category,
    pub host: Host,
    /// The values, unmarked first.
    pub values: Vec<Gram>,
    pub expression: Expression,
    /// Order outwards from the stem.
    pub rank: u8,
}

/// Where an exponent attaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    Prefix,
    Suffix,
    ParticleBefore,
    ParticleAfter,
}

impl Placement {
    /// Whether the exponent is a word of its own.
    #[must_use]
    pub const fn is_particle(self) -> bool {
        matches!(self, Self::ParticleBefore | Self::ParticleAfter)
    }
}

/// The word an exponent was made from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Source {
    pub lexeme: LexemeId,
    /// The meaning it was taken in.
    pub concept: ConceptId,
}

/// One exponent: the form expressing a combination of values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Exponent {
    /// The categories it expresses (two or more for a portmanteau).
    pub categories: Vec<Category>,
    /// The values, one per category.
    pub grams: Vec<Gram>,
    /// Its form; empty for a zero exponent. Where harmony gives an affix two
    /// shapes, or once did, this is the one with vowels of the first set.
    pub form: Morph,
    /// Its other shape, taken by the stems of the second set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alternant: Option<Morph>,
    /// The tones of its syllables, in both shapes, where they are not all the
    /// language's default tone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tones: Vec<Tone>,
    pub placement: Placement,
    /// Order outwards from the stem.
    pub rank: u8,
    /// Its etymology, where it was made from a word within the family's
    /// history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    /// What it does to the stem, where it is not an affix; its form is then
    /// empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process: Option<Process>,
    /// The inflection class whose words have it in place of the main
    /// class's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<u8>,
}

impl Exponent {
    /// Whether this is the marker that `other` was, or became, in a parent
    /// or daughter language: of the same values, in the same place, of the
    /// same origin, and for words of the same class. Its form may differ.
    #[must_use]
    pub fn continues(&self, other: &Self) -> bool {
        (
            &self.categories,
            &self.grams,
            self.placement,
            &self.source,
            self.class,
        ) == (
            &other.categories,
            &other.grams,
            other.placement,
            &other.source,
            other.class,
        )
    }

    /// An affix or particle that expresses one value.
    pub(crate) const fn new(
        categories: Vec<Category>,
        grams: Vec<Gram>,
        form: Morph,
        placement: Placement,
        rank: u8,
    ) -> Self {
        Self {
            categories,
            grams,
            form,
            alternant: None,
            tones: Vec::new(),
            placement,
            rank,
            source: None,
            process: None,
            class: None,
        }
    }

    /// Whether it can be heard, at least in some words.
    #[must_use]
    pub const fn is_overt(&self) -> bool {
        !self.form.0.is_empty() || self.process.is_some()
    }

    /// The sounds it adds to a stem.
    fn on(&self, stem: &[Segment], second: bool) -> Morph {
        match &self.process {
            Some(Process::Reduplication { whole }) => {
                Morph(stem[..inflection::copied(*whole, stem)].to_vec())
            }
            _ => self.shape(second).clone(),
        }
    }

    /// Its gloss: its values, joined as in "PST.3SG".
    #[must_use]
    pub fn gloss(&self) -> String {
        joined(&self.grams)
    }

    /// The shape taken by a stem, which may be one that takes second shapes.
    #[must_use]
    pub fn shape(&self, second: bool) -> &Morph {
        let other = self.alternant.as_ref().filter(|_| second);
        other.unwrap_or(&self.form)
    }

    /// Its form, and its other shape if it has one.
    pub fn shapes(&self) -> impl Iterator<Item = &Morph> {
        std::iter::once(&self.form).chain(&self.alternant)
    }

    /// A tone for each vowel of one of its shapes; `None` is the default.
    fn tones_of(&self, shape: &Morph) -> Vec<Option<Tone>> {
        let vowels = shape.0.iter().filter(|s| s.is_vowel()).enumerate();
        vowels.map(|(i, _)| self.tones.get(i).copied()).collect()
    }
}

/// Values joined by full stops, as one morpheme's are in a gloss.
#[must_use]
pub fn joined(grams: &[Gram]) -> String {
    let grams: Vec<&str> = grams.iter().map(|g| g.0.as_str()).collect();
    grams.join(".")
}

/// The morphology of a language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Morphology {
    pub kind: MorphType,
    pub suffixing: bool,
    pub categories: Vec<CategorySystem>,
    pub exponents: Vec<Exponent>,
    /// Where affixes still have the two shapes of a harmony that has gone,
    /// the words that take the second, in lexicon order: nothing in their
    /// sound says so any more.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub second_shape: Vec<LexemeId>,
    /// How nouns get their gender, if they have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gender: Option<GenderRules>,
    /// The inflection classes other than the main one of each word class.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<InflectionClass>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suppletive: Vec<Suppletion>,
}

/// One morph in an inflected form, with its gloss.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Morpheme {
    pub form: Morph,
    pub gloss: String,
}

/// One cell of a paradigm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Cell {
    /// The value of every category of the word, in the order of
    /// [`Morphology::categories_of`].
    pub grams: Vec<Gram>,
    /// The surface words (more than one when particles are used).
    pub words: Vec<Word>,
    /// The underlying morphs in order, with glosses.
    pub morphemes: Vec<Morpheme>,
}

/// A sample inflectional paradigm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Paradigm {
    pub lexeme: LexemeId,
    pub host: Host,
    /// The person, if it is a personal pronoun: it says which categories the
    /// word shows ([`Category::is_of`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<Person>,
    pub cells: Vec<Cell>,
}

/// A language's grammar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Grammar {
    pub syntax: Syntax,
    pub morphology: Morphology,
    pub paradigms: Vec<Paradigm>,
}

fn given(rng: &mut Stream, ov: bool, if_ov: Probability, if_vo: Probability) -> bool {
    rng.chance(if ov { if_ov } else { if_vo })
}

/// Generates syntax parameters, all but whether pronouns drop, which waits
/// for the verb's agreement to be known.
fn syntax(data: &GrammarData, rng: &mut Stream) -> Syntax {
    let d = &data.syntax;
    let order = pick(rng, &d.order).unwrap_or(BasicOrder::Sov);
    let ov = order.is_ov();
    let polar_question = pick(rng, &d.polar_questions).unwrap_or(PolarQuestion::Intonation);
    // The alignment is drawn after the noun phrase's levers.
    let mut syntax = Syntax::new(order, Alignment::Accusative, polar_question);
    let mut draw = |syntax: &mut Syntax, lever: Lever| {
        let value = rng.chance(d.share_on(lever, Traits::drawn(syntax, false)));
        syntax.set(lever, value);
    };
    if polar_question == PolarQuestion::Particle {
        draw(&mut syntax, Lever::QuestionParticleFinal);
    }
    draw(&mut syntax, Lever::Postpositions);
    draw(&mut syntax, Lever::GenitiveFirst);
    draw(&mut syntax, Lever::AdjectiveFirst);
    draw(&mut syntax, Lever::RelativeFirst);
    if given(rng, ov, d.ergative_given_ov, d.ergative_given_vo) {
        syntax.alignment = Alignment::Ergative;
    }
    for lever in [Lever::WhInitial, Lever::NegationBeforeVerb] {
        let value = rng.chance(d.share_on(lever, Traits::drawn(&syntax, false)));
        syntax.set(lever, value);
    }
    syntax
}

/// Categories that an isolating language expresses with particles; the
/// rest it leaves to syntax and the lexicon (adpositions for case).
const fn particle_category(c: Category) -> bool {
    matches!(
        c,
        Category::Tense
            | Category::Aspect
            | Category::Mood
            | Category::Evidentiality
            | Category::Negation
    )
}

fn categories(
    data: &[catalogue::CategoryData],
    kind: MorphType,
    syntax: &Syntax,
    rng: &mut Stream,
) -> Vec<CategorySystem> {
    let draw = |c: &catalogue::CategoryData, rng: &mut Stream| system_of(c, kind, syntax, rng);
    let ov = syntax.order().is_ov();
    let mut out = Vec::new();
    for c in data {
        if rng.chance(c.p.given(ov)) {
            out.extend(draw(c, rng));
        }
    }
    // What another category rests on is there with it.
    let resting = data.iter().filter(|c| !c.name.rests_on().is_empty());
    for c in resting {
        let bases = c.name.rests_on();
        let has = |of: &dyn Fn(Category) -> bool| out.iter().any(|s| of(s.category));
        if has(&|x| x == c.name) && !has(&|x| bases.contains(&x)) {
            let bases = data.iter().filter(|b| bases.contains(&b.name));
            let bases: Vec<_> = bases.collect();
            if let Some(base) = rng.choose_weighted(&bases, |b| b.p.given(ov).ppm()) {
                out.extend(draw(base, rng));
            }
        }
    }
    out
}

/// Draws the values of a category that a language has.
fn system_of(
    c: &catalogue::CategoryData,
    kind: MorphType,
    syntax: &Syntax,
    rng: &mut Stream,
) -> Option<CategorySystem> {
    let systems: Vec<_> = c
        .systems
        .iter()
        .filter(|s| s.alignment.is_none_or(|a| a == syntax.alignment))
        .collect();
    let system = rng.choose_weighted(&systems, |s| s.weight)?;
    let expression = match kind {
        MorphType::Isolating if particle_category(c.name) => Expression::Particle,
        MorphType::Isolating => return None,
        _ => Expression::Affix,
    };
    Some(CategorySystem {
        category: c.name,
        host: c.pos,
        values: system.values.clone(),
        expression,
        rank: c.rank,
    })
}

/// The morphological type the chosen categories actually show. A language
/// that ends up with no inflectional affix is isolating whatever type was
/// drawn, and fusion (cumulative exponence, WALS 21A) needs two affixal
/// categories on one kind of word to fuse.
fn effective_kind(drawn: MorphType, categories: &[CategorySystem]) -> MorphType {
    let affixal = categories
        .iter()
        .filter(|c| c.expression == Expression::Affix);
    let hosts: Vec<Host> = affixal.map(|c| c.host).collect();
    let meet = |(k, h): (usize, &Host)| hosts[..k].contains(h);
    match drawn {
        _ if hosts.is_empty() => MorphType::Isolating,
        MorphType::Fusional if !hosts.iter().enumerate().any(meet) => MorphType::Agglutinating,
        _ => drawn,
    }
}

/// The side of the stem that the affixes of a category are on, in a language
/// that mostly suffixes or not. Each category has a stream of its own, so the
/// answer is always the same.
fn affix_side(
    data: &GrammarData,
    (suffixing, syntax): (bool, &Syntax),
    category: Category,
    stream: &dyn Fn(&str) -> Stream,
) -> Placement {
    let share = data.morphology.suffixes(category, suffixing, syntax);
    if stream(&format!("grammar/sides/{category:?}")).chance(share) {
        Placement::Suffix
    } else {
        Placement::Prefix
    }
}

/// Whether most of these exponents that are affixes stand after the stem;
/// `None` if there are as many before it.
pub(crate) fn mostly_suffixes<'a>(exponents: impl Iterator<Item = &'a Exponent>) -> Option<bool> {
    let affixes = exponents.filter(|e| e.is_overt() && e.process.is_none());
    let affixes = affixes.filter(|e| !e.placement.is_particle());
    let (after, before): (Vec<_>, Vec<_>) = affixes.partition(|e| e.placement == Placement::Suffix);
    (after.len() != before.len()).then_some(after.len() > before.len())
}

/// A fresh morph not already used by `taken`.
fn fresh_morph(
    maker: &FormMaker<'_>,
    shapes: &[crate::phonology::catalogue::Weighted<AffixShape>],
    taken: &mut BTreeSet<Morph>,
    rng: &mut Stream,
) -> Morph {
    let mut last = Morph(Vec::new());
    for _ in 0..20 {
        let shape = pick(rng, shapes).unwrap_or(AffixShape::CV);
        let m = Morph(maker.affix(shape, rng));
        if !m.0.is_empty() && !taken.contains(&m) {
            taken.insert(m.clone());
            return m;
        }
        last = m;
    }
    last
}

/// Cartesian product of value lists.
fn product(lists: &[&[Gram]]) -> Vec<Vec<Gram>> {
    lists.iter().fold(vec![Vec::new()], |acc, list| {
        acc.iter()
            .flat_map(|prefix| {
                list.iter().map(move |g| {
                    let mut v = prefix.clone();
                    v.push(g.clone());
                    v
                })
            })
            .collect()
    })
}

fn exponents(
    data: &GrammarData,
    morph: &Morphology,
    syntax: &Syntax,
    hosts: &[Host],
    maker: &FormMaker<'_>,
    (rng, stream): (&mut Stream, &dyn Fn(&str) -> Stream),
) -> Vec<Exponent> {
    let d = &data.morphology;
    let mut taken: BTreeSet<Morph> = morph.exponents.iter().map(|e| e.form.clone()).collect();
    let mut out = Vec::new();
    let side = |c: Category| affix_side(data, (morph.suffixing, syntax), c, stream);
    // Head-initial (VO) languages put particles before the head.
    let particle_placement = if syntax.order().is_ov() {
        Placement::ParticleAfter
    } else {
        Placement::ParticleBefore
    };

    let zero_unmarked = |category: Category| {
        let mut all = data.categories.iter().chain(&data.inflections);
        let own = all.find(|c| c.name == category);
        own.and_then(|c| c.zero_unmarked).unwrap_or(d.zero_unmarked)
    };

    for &host in hosts {
        let mut systems: Vec<&CategorySystem> =
            morph.categories.iter().filter(|c| c.host == host).collect();
        systems.sort_by_key(|c| c.rank);
        let affixal: Vec<&CategorySystem> = systems
            .iter()
            .copied()
            .filter(|c| c.expression == Expression::Affix)
            .collect();
        // Fusional languages fuse the two outermost affixal categories into
        // portmanteau exponents (Latin noun number+case, verb person+tense).
        let fused: Vec<&CategorySystem> = if morph.kind == MorphType::Fusional && affixal.len() >= 2
        {
            affixal[affixal.len() - 2..].to_vec()
        } else {
            Vec::new()
        };
        for sys in &systems {
            if fused.iter().any(|f| f.category == sys.category) {
                continue;
            }
            let (shapes, placement) = match sys.expression {
                Expression::Affix | Expression::Mixed => (&d.affix_shapes, side(sys.category)),
                Expression::Particle => (&d.particle_shapes, particle_placement),
            };
            for (i, value) in sys.values.iter().enumerate() {
                let zero = i == 0 && rng.chance(zero_unmarked(sys.category));
                let form = if zero {
                    Morph(Vec::new())
                } else {
                    fresh_morph(maker, shapes, &mut taken, rng)
                };
                let (categories, grams) = (vec![sys.category], vec![value.clone()]);
                out.push(Exponent::new(categories, grams, form, placement, sys.rank));
            }
        }
        if !fused.is_empty() {
            let lists: Vec<&[Gram]> = fused.iter().map(|c| c.values.as_slice()).collect();
            let all = fused.iter().map(|c| zero_unmarked(c.category));
            // The outer of the two decides.
            let outer = fused.iter().max_by_key(|c| c.rank);
            let placement = outer.map_or(Placement::Suffix, |c| side(c.category));
            let zero_all = rng.chance(all.min().unwrap_or(d.zero_unmarked));
            for (i, grams) in product(&lists).into_iter().enumerate() {
                let form = if i == 0 && zero_all {
                    Morph(Vec::new())
                } else {
                    fresh_morph(maker, &d.affix_shapes, &mut taken, rng)
                };
                let categories = fused.iter().map(|c| c.category).collect();
                let rank = fused.iter().map(|c| c.rank).max().unwrap_or(0);
                out.push(Exponent::new(categories, grams, form, placement, rank));
            }
        }
    }
    out
}

/// Gives polar questions the form they are said to have: a particle, or an
/// interrogative affix on the verb. A language that otherwise has no
/// affixes uses a particle in place of the affix.
fn mark_questions(
    data: &GrammarData,
    syntax: &mut Syntax,
    morph: &mut Morphology,
    maker: &FormMaker<'_>,
    (rng, stream): (&mut Stream, &dyn Fn(&str) -> Stream),
) {
    let mut taken: BTreeSet<Morph> = morph.exponents.iter().map(|e| e.form.clone()).collect();
    if syntax.polar_question == PolarQuestion::VerbMorphology && morph.kind == MorphType::Isolating
    {
        syntax.polar_question = PolarQuestion::Particle;
        let like = Traits::drawn(syntax, false);
        let share = data.syntax.share_on(Lever::QuestionParticleFinal, like);
        syntax.set(Lever::QuestionParticleFinal, rng.chance(share));
    }
    match syntax.polar_question {
        PolarQuestion::Particle => {
            let form = fresh_morph(maker, &data.morphology.particle_shapes, &mut taken, rng);
            let mut word = maker.finish(&form.0, &[], None);
            word.stress = None;
            syntax.question_particle = Some(word);
        }
        PolarQuestion::VerbMorphology => {
            let rank = 1 + morph.categories.iter().map(|c| c.rank).max().unwrap_or(0);
            let values = vec![Gram("DECL".to_owned()), Gram("Q".to_owned())];
            let asking = fresh_morph(maker, &data.morphology.affix_shapes, &mut taken, rng);
            let of = (morph.suffixing, &*syntax);
            let placement = affix_side(data, of, Category::Interrogative, stream);
            // Declaratives are the unmarked kind of clause.
            for (gram, form) in values.iter().zip([Morph(Vec::new()), asking]) {
                let (categories, grams) = (vec![Category::Interrogative], vec![gram.clone()]);
                let new = Exponent::new(categories, grams, form, placement, rank);
                morph.exponents.push(new);
            }
            morph.categories.push(CategorySystem {
                category: Category::Interrogative,
                host: Host::Verb,
                values,
                expression: Expression::Affix,
                rank,
            });
        }
        PolarQuestion::Intonation | PolarQuestion::WordOrder => {}
    }
}

/// The alignment that case and agreement show. Case follows the alignment
/// it was drawn for; agreement alone is with the subject, transitive or
/// not, which is accusative; with neither, nothing shows it.
fn shown_alignment(drawn: Alignment, categories: &[CategorySystem]) -> Alignment {
    let has = |c: Category| categories.iter().any(|s| s.category == c);
    if has(Category::Case) {
        drawn
    } else if has(Category::Agreement) {
        Alignment::Accusative
    } else {
        Alignment::Neutral
    }
}

/// Draws the words that introduce relative and complement clauses.
pub fn draw_linkers(data: &GrammarData, syntax: &mut Syntax, rng: &mut Stream) {
    let d = &data.syntax;
    let share = if syntax.is(Lever::RelativeFirst) {
        d.relativizer_given_relative_first
    } else {
        d.relativizer_otherwise
    };
    if rng.chance(share) {
        syntax.relativizer = pick_ref(rng, &d.relativizers);
    }
    if rng.chance(d.complementizer) {
        syntax.complementizer = pick_ref(rng, &d.complementizers);
    }
    syntax.purpose = pick_ref(rng, &d.purposes);
    syntax.temporal = pick_ref(rng, &d.temporals);
}

/// Where a new marker stands, among words or, if it is an affix, on the side
/// `affix`.
fn free_or_bound(
    morph: &Morphology,
    syntax: &Syntax,
    affix: Option<Placement>,
    host: Host,
    inner: u8,
) -> (Placement, u8) {
    let placement = affix.unwrap_or(if syntax.order().is_ov() {
        Placement::ParticleAfter
    } else {
        Placement::ParticleBefore
    });
    // It cannot come between values that share an ending.
    let of_host = |c: &Category| morph.system(*c).is_some_and(|s| s.host == host);
    let fused = morph.exponents.iter().filter(|e| e.categories.len() > 1);
    let fused = fused.filter(|e| e.categories.iter().any(of_host));
    let outside = fused.map(|e| e.rank + 1).max().unwrap_or(0);
    (placement, inner.max(outside))
}

/// Adds a category whose values are ranges, with the marker of each.
fn add_ranges(morph: &mut Morphology, category: Category, host: Host, markers: Vec<Exponent>) {
    let Some(unmarked) = Range::unmarked(category).filter(|_| !markers.is_empty()) else {
        return;
    };
    let unmarked = Gram(unmarked.to_owned());
    let of = |particle: bool| {
        markers
            .iter()
            .any(|e| e.placement.is_particle() == particle)
    };
    let expression = match (of(false), of(true)) {
        (true, true) => Expression::Mixed,
        (true, false) => Expression::Affix,
        _ => Expression::Particle,
    };
    let (placement, rank) = (markers[0].placement, markers[0].rank);
    let values = markers.iter().flat_map(|e| e.grams.clone());
    let values = std::iter::once(unmarked.clone()).chain(values).collect();
    let (nothing, own) = (Morph(Vec::new()), vec![unmarked]);
    let bare = Exponent::new(vec![category], own, nothing, placement, rank);
    morph.exponents.push(bare);
    morph.exponents.extend(markers);
    morph.categories.push(CategorySystem {
        category,
        host,
        values,
        expression,
        rank,
    });
}

/// Draws the articles of a language and its words and endings for
/// possibility and necessity: first what each means, then what it is.
/// Articles and modals have a stream each.
pub fn draw_function_words(
    (data, words): (&GrammarData, &FunctionData),
    grammar: &mut Grammar,
    (lexicon, maker): (&Lexicon, &FormMaker<'_>),
    stream: &dyn Fn(&str) -> Stream,
) {
    let shapes = &data.morphology;
    let morph = &mut grammar.morphology;
    let syntax = &mut grammar.syntax;
    let affixes = morph.kind != MorphType::Isolating;
    let mut taken: BTreeSet<Morph> = morph.exponents.iter().map(|e| e.form.clone()).collect();
    let shifted = |e: Exponent| {
        let other = maker
            .harmony
            .map(|h| Morph(h.shifted(&e.form.0, Side::Second)));
        let other = other.filter(|o| !e.placement.is_particle() && *o != e.form);
        Exponent {
            alternant: other,
            ..e
        }
    };

    let side = {
        let (suffixing, syntax) = (morph.suffixing, syntax.clone());
        move |affix: bool, c| affix.then(|| affix_side(data, (suffixing, &syntax), c, stream))
    };

    let rng = &mut stream("grammar/articles");
    let articles = words.articles.draw(rng);
    let affix = affixes && rng.chance(words.articles.affix);
    let category = Category::Definiteness;
    let mut markers = Vec::new();
    for range in articles {
        // An article that is a word may be the word for 'that' or 'one'.
        let model = if range.covers(Reference::Anaphoric) {
            ("that", words.articles.as_demonstrative)
        } else {
            ("one", words.articles.as_one)
        };
        let same = rng.chance(model.1);
        let model = lexicon.for_concept(model.0).filter(|_| same && !affix);
        let form = match model.map(|l| Morph(l.form.segments())) {
            Some(form) if taken.insert(form.clone()) => form,
            _ => {
                let shapes = if affix {
                    &shapes.affix_shapes
                } else {
                    &shapes.particle_shapes
                };
                fresh_morph(maker, shapes, &mut taken, rng)
            }
        };
        let (placement, rank) = free_or_bound(morph, syntax, side(affix, category), Host::Noun, 3);
        let grams = vec![Range::Article(range).gram()];
        let new = Exponent::new(vec![category], grams, form, placement, rank);
        markers.push(shifted(new));
    }
    syntax.article_stacks = !markers.is_empty() && rng.chance(words.articles.stacks);
    add_ranges(morph, category, Host::Noun, markers);

    let rng = &mut stream("grammar/modality");
    let category = Category::Modality;
    let mut markers = Vec::new();
    for range in words.modality.draw(rng) {
        let mut means = words.modality.draw_means(&range, affixes, rng);
        let grams = vec![Gram(range.gloss())];
        if means == Means::Verb {
            // Each auxiliary is a word of its own.
            let used: Vec<LexemeId> = syntax
                .modals
                .iter()
                .filter_map(|m: &Auxiliary| lexicon.for_concept(&m.concept.0))
                .map(|l| l.id)
                .collect();
            let mut free = words.modality.words(&range);
            free.retain(|(c, _)| {
                let word = lexicon.for_concept(&c.0);
                word.is_some_and(|l| !used.contains(&l.id))
            });
            if let Some((concept, _)) = rng.choose_weighted(&free, |(_, w)| *w) {
                syntax.modals.push(Auxiliary {
                    gram: grams[0].clone(),
                    concept: (*concept).clone(),
                });
                continue;
            }
            means = Means::Particle;
        }
        let affix = means == Means::Affix;
        let shapes = if affix {
            &shapes.affix_shapes
        } else {
            &shapes.particle_shapes
        };
        let form = fresh_morph(maker, shapes, &mut taken, rng);
        let (placement, rank) = free_or_bound(morph, syntax, side(affix, category), Host::Verb, 3);
        let new = Exponent::new(vec![category], grams, form, placement, rank);
        markers.push(shifted(new));
    }
    add_ranges(morph, category, Host::Verb, markers);
    if let Some(suffixing) = mostly_suffixes(morph.exponents.iter()) {
        morph.suffixing = suffixing;
    }
}

/// Draws what else the noun phrase and the clause have: the places of
/// demonstratives and numbers, the pattern of each construction, and the
/// classifiers. Each has a stream of its own.
pub fn draw_constructions(
    (data, words): (&GrammarData, &FunctionData),
    grammar: &mut Grammar,
    formation: &WordFormation,
    stream: &dyn Fn(&str) -> Stream,
) {
    let mut rng = stream("grammar/noun_phrase");
    for lever in [Lever::DemonstrativeFirst, Lever::NumeralFirst] {
        let like = Traits::drawn(&grammar.syntax, false);
        let value = rng.chance(data.syntax.share_on(lever, like));
        grammar.syntax.set(lever, value);
    }
    let morphology = &grammar.morphology;
    let means = construction::Available {
        has: &|c, g| morphology.has(c, g),
        heard: &|c, g| morphology.is_heard(c, g),
        affix: &|u| formation.affix(u).is_some(),
        // They are added when the grammar turns out to need them.
        words: true,
    };
    let patterns = construction::draw_constructions(&data.constructions, &means, stream);
    let identity = patterns.get(&construction::Construction::Identity).copied();
    let degree = patterns.get(&construction::Construction::Degree);
    if degree == Some(&construction::Pattern::DegreeWord) {
        let mut rng = stream("grammar/degree");
        grammar.syntax.degree = data.degree.draw(&|_| false, &mut rng);
    }
    let reflexive = patterns
        .get(&construction::Construction::Reflexive)
        .copied();
    if reflexive::takes_noun(reflexive) {
        let mut rng = stream("grammar/reflexive");
        grammar.syntax.reflexive = data.reflexive.draw(&|_| true, &mut rng);
    }
    grammar.syntax.constructions = patterns;
    grammar.syntax.copula = data.copula.first(identity, &mut stream("grammar/copula"));
    let mut rng = stream("grammar/negation");
    if rng.chance(data.syntax.double_negation) {
        grammar.syntax.second_negator = pick_ref(&mut rng, &data.syntax.second_negators);
    }
    if morphology.gender.is_none() {
        let mut rng = stream("grammar/classifiers");
        let classifiers = construction::draw_classifiers(&data.classifiers, &mut rng);
        if !classifiers.is_empty() {
            let definite = grammar.has_definite_article();
            let mut rng = stream("grammar/classifier_uses");
            grammar.syntax.classifier_uses = words.draw_uses(definite, &mut rng);
        }
        grammar.syntax.classifiers = classifiers;
    }
}

fn pick_ref(rng: &mut Stream, items: &[Weighted<ConceptId>]) -> Option<ConceptId> {
    rng.choose_weighted(items, |w| w.weight)
        .map(|w| w.value.clone())
}

impl Grammar {
    /// Whether verbs tell an inclusive from an exclusive 'we' in agreement.
    #[must_use]
    pub fn has_clusivity(&self) -> bool {
        self.morphology
            .categories
            .iter()
            .filter(|c| c.category == Category::Agreement)
            .flat_map(|c| &c.values)
            .any(|g| g.0.split('.').any(|part| part == "INCL"))
    }

    /// The gloss of the marker, a verb or a value of the verb, that says just
    /// this about what is possible or necessary.
    #[must_use]
    pub fn modal(&self, m: Modal) -> Option<&Gram> {
        let bound = self.morphology.system(Category::Modality);
        let bound = bound.into_iter().flat_map(|s| &s.values);
        let verbs = self.syntax.modals.iter().map(|a| &a.gram);
        let says = |g: &&Gram| functions::ModalRange::of(g).is_some_and(|r| m.is_said_by(&r));
        verbs.chain(bound).find(says)
    }

    /// Whether an article says that the hearer can tell what is meant, and so
    /// leaves classifiers nothing of that to say.
    #[must_use]
    pub fn has_definite_article(&self) -> bool {
        let known = [Reference::Anaphoric, Reference::Unique];
        known
            .iter()
            .any(|r| self.morphology.article_for(*r).is_some())
    }

    /// Whether negation is a particle, which is the word for 'not'.
    #[must_use]
    pub fn negates_by_particle(&self) -> bool {
        self.morphology
            .categories
            .iter()
            .any(|c| c.category == Category::Negation && c.expression == Expression::Particle)
    }

    /// The forms of a category's values in the sample paradigms, one map
    /// for each setting of the other categories.
    fn contrasts(&self, category: Category) -> Vec<BTreeMap<&Gram, &[Word]>> {
        let mut out = Vec::new();
        for p in &self.paradigms {
            let systems = self.morphology.categories_of(p.host, p.person);
            let Some(at) = systems.iter().position(|s| s.category == category) else {
                continue;
            };
            let mut slots: BTreeMap<Vec<&Gram>, BTreeMap<&Gram, &[Word]>> = BTreeMap::new();
            for cell in &p.cells {
                let Some(value) = cell.grams.get(at) else {
                    continue;
                };
                let mut rest: Vec<&Gram> = cell.grams.iter().collect();
                rest.remove(at);
                slots.entry(rest).or_default().insert(value, &cell.words);
            }
            out.extend(slots.into_values());
        }
        out
    }

    /// The sets of a category's values that share a form somewhere in the
    /// sample paradigms, all else being equal. A set within a larger one is
    /// left out.
    #[must_use]
    pub fn syncretisms(&self, category: Category) -> Vec<BTreeSet<Gram>> {
        let mut sets: BTreeSet<BTreeSet<Gram>> = BTreeSet::new();
        for slot in self.contrasts(category) {
            let mut by_form: Vec<(&[Word], BTreeSet<Gram>)> = Vec::new();
            for (gram, words) in slot {
                match by_form.iter_mut().find(|(w, _)| *w == words) {
                    Some((_, set)) => {
                        set.insert(gram.clone());
                    }
                    None => by_form.push((words, BTreeSet::from([gram.clone()]))),
                }
            }
            sets.extend(by_form.into_iter().map(|(_, s)| s).filter(|s| s.len() > 1));
        }
        sets.iter()
            .filter(|s| !sets.iter().any(|t| t != *s && s.is_subset(t)))
            .cloned()
            .collect()
    }

    /// Whether these values of a category have the same form wherever the
    /// sample paradigms show them, all else being equal.
    #[must_use]
    pub fn always_alike(&self, category: Category, values: &[Gram]) -> bool {
        let contrasts = self.contrasts(category);
        let mut shown = contrasts
            .iter()
            .map(|slot| -> Vec<&[Word]> {
                values.iter().filter_map(|g| slot.get(g).copied()).collect()
            })
            .filter(|forms| forms.len() > 1)
            .peekable();
        shown.peek().is_some() && shown.all(|forms| forms.windows(2).all(|w| w[0] == w[1]))
    }
}

/// The concepts whose words are shown as sample paradigms, by preference:
/// for each word class, as many as the number says of these frequent
/// concepts that a language has separate words for.
pub const PARADIGM_CONCEPTS: [(Host, usize, &[&str]); 4] = [
    (Host::Noun, 2, &["person", "water", "eye", "dog"]),
    (Host::Verb, 2, &["see", "eat", "give", "come"]),
    (Host::Adjective, 2, &["big", "that", "good"]),
    (
        Host::Pronoun,
        7,
        &["i", "you_sg", "he", "we_incl", "we", "you_pl", "they"],
    ),
];

/// The lexemes shown as sample paradigms: the preferred ones, one for each
/// inflection class, and the words with a stem of another origin.
fn paradigm_lexemes<'a>(
    lexicon: &'a Lexicon,
    concepts: &LexiconData,
    morphology: &Morphology,
) -> Vec<(&'a Lexeme, Host)> {
    let mut out: Vec<(&Lexeme, Host)> = Vec::new();
    for (host, wanted, preferred) in PARADIGM_CONCEPTS {
        let mut picked = 0;
        let add = |l: &'a Lexeme, out: &mut Vec<(&'a Lexeme, Host)>| {
            let new = !out.iter().any(|(x, _)| x.id == l.id);
            if new {
                out.push((l, host));
            }
            new
        };
        let of_host = |l: &&Lexeme| inflection::host_of(l.pos) == Some(host);
        for concept in preferred {
            if picked == wanted {
                break;
            }
            if let Some(l) = lexicon.for_concept(concept).filter(of_host)
                && add(l, &mut out)
            {
                picked += 1;
            }
        }
        for c in morphology.classes.iter().filter(|c| c.host == host) {
            let shown = |(l, _): &(&Lexeme, Host)| of_host(l) && l.class == Some(c.id);
            if out.iter().any(shown) {
                continue;
            }
            let frequency = |l: &&Lexeme| {
                let first = l.concepts.first().and_then(|c| concepts.concept(c));
                (first.map_or(u8::MAX, |c| c.frequency), l.id)
            };
            let members = lexicon.lexemes.iter().filter(of_host);
            let members = members.filter(|l| l.class == Some(c.id));
            if let Some(l) = members.min_by_key(frequency) {
                add(l, &mut out);
            }
        }
        for s in morphology.suppletive.iter().filter(|s| s.host == host) {
            if let Some(l) = lexicon.get(s.lexeme) {
                add(l, &mut out);
            }
        }
    }
    out.retain(|(_, host)| !morphology.host_categories(*host).is_empty());
    out
}

/// The person of a word, if it is a personal pronoun.
pub(crate) fn person_of(host: Host, concepts: &[ConceptId]) -> Option<Person> {
    Person::of(concepts).filter(|_| host == Host::Pronoun)
}

/// Fills in the sample paradigms, once every word has its form, its gender
/// and its class.
pub fn show(
    grammar: &mut Grammar,
    lexicon: &Lexicon,
    concepts: &LexiconData,
    maker: &FormMaker<'_>,
) {
    let morphology = &grammar.morphology;
    let shown = paradigm_lexemes(lexicon, concepts, morphology).into_iter();
    grammar.paradigms = shown
        .map(|(lexeme, host)| {
            let concept = lexeme.concepts.first().and_then(|c| concepts.concept(c));
            let gloss = concept.map_or("?", |c| c.short_gloss());
            let person = person_of(host, &lexeme.concepts);
            let cells = morphology
                .cell_specs(host, person)
                .iter()
                .map(|spec| morphology.inflect(maker, lexeme, gloss, host, spec))
                .collect();
            Paradigm {
                lexeme: lexeme.id,
                host,
                person,
                cells,
            }
        })
        .collect();
}

impl Morphology {
    /// Whether every noun has a gender, which other words show. Without it,
    /// pronouns may still have the gender of what they mean.
    #[must_use]
    pub fn sorts_nouns(&self) -> bool {
        let shown = [Category::Gender, Category::VerbGender];
        shown.iter().any(|c| self.system(*c).is_some())
    }

    /// The value of definiteness that marks this, if one does.
    #[must_use]
    pub fn article_for(&self, r: Reference) -> Option<&Gram> {
        let values = &self.system(Category::Definiteness)?.values;
        let covers = |g: &&Gram| functions::ArticleRange::of(g).is_some_and(|a| a.covers(r));
        values.iter().find(covers)
    }

    /// Whether some exponent of a value can be heard.
    #[must_use]
    pub fn is_heard(&self, category: Category, gram: &Gram) -> bool {
        let mut own = self.exponents.iter().filter(|e| e.is_overt());
        own.any(|e| {
            let mut values = e.categories.iter().zip(&e.grams);
            values.any(|(c, g)| (*c, g) == (category, gram))
        })
    }

    /// The word that a particle is.
    #[must_use]
    pub fn particle(maker: &FormMaker<'_>, e: &Exponent) -> Word {
        let mut w = maker.finish(&e.form.0, &e.tones_of(&e.form), None);
        w.stress = None;
        w
    }

    /// The categories of a host, inner first.
    pub fn host_categories(&self, host: Host) -> Vec<&CategorySystem> {
        let mut v: Vec<&CategorySystem> =
            self.categories.iter().filter(|c| c.host == host).collect();
        v.sort_by_key(|c| c.rank);
        v
    }

    /// The categories that a word of a host shows, inner first: all of the
    /// host's, but for pronouns only those of their `person`.
    #[must_use]
    pub fn categories_of(&self, host: Host, person: Option<Person>) -> Vec<&CategorySystem> {
        let mut systems = self.host_categories(host);
        systems.retain(|s| s.category.is_of(person));
        systems
    }

    /// Whether negation is marked before the verb's stem, where it is a
    /// category of the verb: the place of its overt exponents.
    #[must_use]
    pub fn negates_before(&self) -> Option<bool> {
        self.exponents
            .iter()
            .find(|e| e.categories.contains(&Category::Negation) && e.is_overt())
            .map(|e| matches!(e.placement, Placement::Prefix | Placement::ParticleBefore))
    }

    /// The exponents realizing `grams` (one value per category of the
    /// host), inner first.
    pub(crate) fn exponents_for(
        &self,
        host: Host,
        class: Option<u8>,
        grams: &[(Category, Gram)],
    ) -> Vec<&Exponent> {
        let systems = self.host_categories(host);
        let of_host = |c: &Category| systems.iter().any(|s| s.category == *c);
        let exponents = self.exponents.iter();
        let exponents = exponents.filter(|e| e.categories.iter().all(of_host));
        inflection::fitting(exponents.map(|e| (e, e)), class, grams)
    }

    /// Whether a stem takes the second shapes of affixes that have two: by
    /// its vowels where the language has harmony, else as it must be learnt.
    #[must_use]
    pub fn takes_second(&self, harmony: Option<&Harmony>, stem: &Lexeme) -> bool {
        harmony.map_or_else(
            || self.second_shape.contains(&stem.id),
            |h| h.class(&stem.form.segments()) == Side::Second,
        )
    }

    /// Inflects a stem for the given values.
    pub fn inflect(
        &self,
        maker: &FormMaker<'_>,
        stem: &Lexeme,
        gloss: &str,
        host: Host,
        grams: &[(Category, Gram)],
    ) -> Cell {
        let exps = self.exponents_for(host, stem.class, grams);
        let second = self.takes_second(maker.harmony, stem);
        let stem_word = self
            .other_stem(stem.id, grams)
            .map_or(&stem.form, |s| &s.stem);
        let mut stem_segs = stem_word.segments();
        let mut gloss = gloss.to_owned();
        for e in &exps {
            if let Some(Process::StemChange { place, pairs }) = &e.process
                && let Some((at, seg)) = inflection::changed(*place, pairs, &stem_segs)
            {
                stem_segs[at] = seg;
                gloss = format!("{gloss}\\{}", e.gloss());
            }
        }
        let mut prefixes: Vec<&Exponent> = exps
            .iter()
            .copied()
            .filter(|e| e.placement == Placement::Prefix)
            .collect();
        // Outermost prefix first.
        prefixes.reverse();
        let suffixes: Vec<&Exponent> = exps
            .iter()
            .copied()
            .filter(|e| e.placement == Placement::Suffix)
            .collect();
        let before: Vec<&Exponent> = exps
            .iter()
            .copied()
            .filter(|e| e.placement == Placement::ParticleBefore)
            .rev()
            .collect();
        let after: Vec<&Exponent> = exps
            .iter()
            .copied()
            .filter(|e| e.placement == Placement::ParticleAfter)
            .collect();

        let mut morphemes = Vec::new();
        let mut segs = Vec::new();
        // Stem tones keep their syllables, and so do those of affixes that
        // have some; other syllables get the default.
        let mut tones: Vec<Option<Tone>> = Vec::new();
        for e in &prefixes {
            let form = e.on(&stem_segs, second);
            if !form.0.is_empty() {
                tones.extend(e.tones_of(&form));
                segs.extend(form.0.iter().copied());
                morphemes.push(Morpheme {
                    form,
                    gloss: e.gloss(),
                });
            }
        }
        let prefix_vowels = tones.len();
        tones.extend(stem_word.syllables.iter().map(|s| s.tone));
        segs.extend(stem_segs.iter().copied());
        morphemes.push(Morpheme {
            form: Morph(stem_segs.clone()),
            gloss,
        });
        for e in &suffixes {
            let form = e.on(&stem_segs, second);
            if !form.0.is_empty() {
                tones.extend(e.tones_of(&form));
                segs.extend(form.0.iter().copied());
                morphemes.push(Morpheme {
                    form,
                    gloss: e.gloss(),
                });
            }
        }
        let lexical = stem_word.stress.map(|s| s + prefix_vowels);
        let word = maker.finish(&segs, &tones, lexical);

        let particle = |e: &Exponent| Self::particle(maker, e);
        let mut words: Vec<Word> = before
            .iter()
            .filter(|e| !e.form.0.is_empty())
            .map(|e| particle(e))
            .collect();
        words.push(word);
        words.extend(
            after
                .iter()
                .filter(|e| !e.form.0.is_empty())
                .map(|e| particle(e)),
        );
        for e in before.iter().chain(&after).filter(|e| !e.form.0.is_empty()) {
            morphemes.push(Morpheme {
                form: e.form.clone(),
                gloss: e.gloss(),
            });
        }
        Cell {
            grams: grams.iter().map(|(_, g)| g.clone()).collect(),
            words,
            morphemes,
        }
    }

    /// Every cell to show for a word of a host: the full product of the categories that
    /// are crossed, such as case and number or person and tense, and each
    /// other value once, with the unmarked values of the rest.
    pub(crate) fn cell_specs(
        &self,
        host: Host,
        person: Option<Person>,
    ) -> Vec<Vec<(Category, Gram)>> {
        let systems = self.categories_of(host, person);
        let defaults: Vec<(Category, Gram)> = systems
            .iter()
            .filter_map(|s| s.values.first().map(|g| (s.category, g.clone())))
            .collect();
        let crossed: Vec<&CategorySystem> = systems
            .iter()
            .copied()
            .filter(|s| s.category.is_crossed())
            .collect();
        let lists: Vec<&[Gram]> = crossed.iter().map(|s| s.values.as_slice()).collect();
        let mut specs = Vec::new();
        for combo in product(&lists) {
            let mut spec = defaults.clone();
            for (sys, g) in crossed.iter().zip(combo) {
                if let Some(slot) = spec.iter_mut().find(|(c, _)| *c == sys.category) {
                    slot.1 = g;
                }
            }
            specs.push(spec);
        }
        for sys in systems.iter().filter(|s| !s.category.is_crossed()) {
            for g in sys.values.iter().skip(1) {
                let mut spec = defaults.clone();
                if let Some(slot) = spec.iter_mut().find(|(c, _)| *c == sys.category) {
                    slot.1 = g.clone();
                }
                specs.push(spec);
            }
        }
        specs
    }
}

/// Generates a grammar for a language whose lexicon and phonology exist, all
/// but the sample paradigms: see [`show`]. `stream` gives the language's
/// random streams by name.
pub fn generate(
    data: &GrammarData,
    lexicon: &Lexicon,
    maker: &FormMaker<'_>,
    stream: &dyn Fn(&str) -> Stream,
) -> Grammar {
    let rng = &mut stream("grammar");
    let mut syntax = syntax(data, rng);
    let kind = pick(rng, &data.morphology.types).unwrap_or(MorphType::Agglutinating);
    let suffixing = given(
        rng,
        syntax.order().is_ov(),
        data.morphology.suffixing_given_ov,
        data.morphology.suffixing_given_vo,
    );
    let mut categories = categories(&data.categories, kind, &syntax, rng);
    let numbers = pronoun_numbers(&data.pronouns, kind, &categories, stream);
    let inclusive = lexicon.for_concept(INCLUSIVE).is_some();
    agree_with_pronouns(
        &data.pronouns,
        &mut categories,
        (&numbers, inclusive),
        stream,
    );
    let kind = effective_kind(kind, &categories);
    syntax.alignment = shown_alignment(syntax.alignment, &categories);
    let agreement = categories.iter().any(|c| c.category == Category::Agreement);
    let like = Traits::drawn(&syntax, agreement);
    let share = data.syntax.share_on(Lever::ProDrop, like);
    syntax.set(Lever::ProDrop, rng.chance(share));
    let mut morphology = Morphology {
        kind,
        suffixing,
        categories,
        exponents: Vec::new(),
        second_shape: Vec::new(),
        gender: None,
        classes: Vec::new(),
        suppletive: Vec::new(),
    };
    morphology.exponents = exponents(
        data,
        &morphology,
        &syntax,
        &[Host::Noun, Host::Verb],
        maker,
        (rng, stream),
    );
    // A negative particle is the word for 'not', not a word of its own.
    if let Some(not) = lexicon.for_concept("not") {
        for e in &mut morphology.exponents {
            let particle = matches!(
                e.placement,
                Placement::ParticleBefore | Placement::ParticleAfter
            );
            if particle && e.categories == [Category::Negation] && e.grams == [Gram("NEG".into())] {
                e.form = Morph(not.form.segments());
            }
        }
    }
    let questions = &mut stream("grammar/questions");
    let streams = (questions, stream);
    mark_questions(data, &mut syntax, &mut morphology, maker, streams);
    if morphology.kind != MorphType::Isolating {
        inflect_further(data, &mut morphology, &syntax, (lexicon, maker), stream);
        number_pronouns(data, &mut morphology, numbers, maker, stream);
    }
    if let Some(h) = maker.harmony {
        for e in &mut morphology.exponents {
            let other = Morph(h.shifted(&e.form.0, Side::Second));
            if !e.placement.is_particle() && other != e.form {
                e.alternant = Some(other);
            }
        }
    }
    if let Some(before) = morphology.negates_before() {
        syntax.set(Lever::NegationBeforeVerb, before);
    }
    if let Some(suffixing) = mostly_suffixes(morphology.exponents.iter()) {
        morphology.suffixing = suffixing;
    }
    Grammar {
        syntax,
        morphology,
        paradigms: Vec::new(),
    }
}

/// The numbers that plural pronouns tell apart, the plural first; none if
/// they tell only one from more. They are those of the nouns, since what a
/// language tells of things it tells of persons too (Corbett 2000), and now
/// and then a dual that nouns lack.
fn pronoun_numbers(
    data: &PronounData,
    kind: MorphType,
    categories: &[CategorySystem],
    stream: &dyn Fn(&str) -> Stream,
) -> Vec<Gram> {
    let number = categories.iter().find(|c| c.category == Category::Number);
    let of_nouns = number.into_iter().flat_map(|s| &s.values);
    let more = of_nouns.filter(|g| !["SG", "PL"].contains(&g.0.as_str()));
    let mut more: Vec<Gram> = more.cloned().collect();
    let alone = stream("grammar/pronouns/dual").chance(data.dual_alone);
    if more.is_empty() && alone && kind != MorphType::Isolating {
        more.push(Gram("DU".to_owned()));
    }
    if !more.is_empty() {
        more.insert(0, Gram("PL".to_owned()));
    }
    more
}

/// Lets the verb tell apart in agreement what the pronouns do: every number,
/// and mostly the two kinds of 'we'.
fn agree_with_pronouns(
    data: &PronounData,
    categories: &mut [CategorySystem],
    (numbers, inclusive): (&[Gram], bool),
    stream: &dyn Fn(&str) -> Stream,
) {
    let agreement = categories
        .iter_mut()
        .find(|c| c.category == Category::Agreement);
    let Some(agreement) = agreement else { return };
    let inclusive = stream("grammar/pronouns/verb").chance(data.inclusive_on_verb) && inclusive;
    let plural = |g: &Gram| g.0.ends_with("PL");
    let (plurals, mut values): (Vec<Gram>, Vec<Gram>) =
        agreement.values.iter().cloned().partition(plural);
    let others = numbers.iter().skip(1).map(|g| g.0.as_str());
    for number in others.chain(["PL"]) {
        for g in &plurals {
            let person = g.0.trim_end_matches("PL");
            let kinds: &[&str] = if person == "1" && inclusive {
                &[".INCL", ".EXCL"]
            } else {
                &[""]
            };
            let new = kinds.iter().map(|k| Gram(format!("{person}{number}{k}")));
            values.extend(new);
        }
    }
    agreement.values = values;
}

/// Lets the verb tell the persons of the object that it tells of the subject,
/// but for a third person that goes unmarked, and puts the marks beside those
/// of the subject, before or after them.
fn agree_with_objects(
    data: &GrammarData,
    morph: &Morphology,
    (new, side): (&mut CategorySystem, Placement),
    rng: &mut Stream,
) {
    let Some(subject) = morph.system(Category::Agreement) else {
        return;
    };
    let marked = |g: &Gram| new.values.contains(&Gram(format!("{g}{OF_OBJECT}")));
    let number = |g: &Gram| if g.0 == "3SG" { "3SG" } else { "3PL" };
    let told = subject
        .values
        .iter()
        .filter(|g| !g.0.starts_with('3') || marked(&Gram(number(g).to_owned())));
    let told: Vec<Gram> = told.map(|g| Gram(format!("{g}{OF_OBJECT}"))).collect();
    new.values.truncate(1);
    new.values.extend(told);
    let mut own = morph.exponents.iter();
    let of_subject = own.find(|e| e.categories.contains(&Category::Agreement));
    let rank = of_subject.map_or(subject.rank, |e| e.rank);
    // Of two suffixes the outer comes second, and of two prefixes first.
    let first = rng.chance(data.pronouns.subject_before_object);
    let outer = first == (side == Placement::Suffix);
    new.rank = if outer { rank } else { rank.saturating_sub(1) };
}

/// Gives plural pronouns their numbers, marked as nouns mark them.
fn number_pronouns(
    data: &GrammarData,
    morph: &mut Morphology,
    numbers: Vec<Gram>,
    maker: &FormMaker<'_>,
    stream: &dyn Fn(&str) -> Stream,
) {
    let of_nouns = numbers
        .get(1)
        .is_some_and(|g| morph.has(Category::Number, g));
    let new = CategorySystem {
        category: Category::PronounNumber,
        host: Host::Pronoun,
        values: numbers,
        expression: Expression::Affix,
        rank: 0,
    };
    if new.values.is_empty() {
        return;
    }
    if of_nouns {
        // The pronoun means more than one as it is.
        let (plural, more) = new.values.split_at(1);
        let bare = Exponent::new(
            vec![new.category],
            plural.to_vec(),
            Morph(Vec::new()),
            Placement::Suffix,
            new.rank,
        );
        morph.exponents.push(bare);
        copy_to_pronouns(morph, Category::Number, more, (new.category, new.rank));
    } else {
        let side = if morph.suffixing {
            Placement::Suffix
        } else {
            Placement::Prefix
        };
        let mut rng = stream("grammar/pronouns/number");
        simple_exponents(data, morph, (&new, side), maker, &mut rng);
    }
    morph.categories.push(new);
}

/// Gives pronouns the affixes that other words have for the values of a
/// category, as a category of their own.
fn copy_to_pronouns(
    morph: &mut Morphology,
    from: Category,
    values: &[Gram],
    (to, rank): (Category, u8),
) {
    for value in values {
        // Beside other categories, the affix of their unmarked values.
        let own = |e: &&Exponent| {
            let mut parts = e.categories.iter().zip(&e.grams);
            let unmarked = |c: Category, g: &Gram| {
                morph.system(c).is_some_and(|s| s.values.first() == Some(g))
            };
            let fits = parts.all(|(c, g)| {
                if *c == from {
                    g == value
                } else {
                    unmarked(*c, g)
                }
            });
            fits && e.categories.contains(&from) && e.process.is_none() && e.class.is_none()
        };
        let form = morph.exponents.iter().find(own).cloned();
        let (form, placement) = form.map_or_else(
            || (Morph(Vec::new()), Placement::Suffix),
            |e| (e.form, e.placement),
        );
        let new = Exponent::new(vec![to], vec![value.clone()], form, placement, rank);
        morph.exponents.push(new);
    }
}

/// Adds what only languages with affixes have: gender and the agreement with
/// it, the case of pronouns, voice and the other forms of the verb,
/// reduplication and inflection classes. Each is drawn from a stream of its
/// own.
fn inflect_further(
    data: &GrammarData,
    morph: &mut Morphology,
    syntax: &Syntax,
    (lexicon, maker): (&Lexicon, &FormMaker<'_>),
    stream: &dyn Fn(&str) -> Stream,
) {
    draw_reduplication(
        data,
        &mut morph.exponents,
        &mut stream("grammar/reduplication"),
    );
    let system = |category, host, values, rank| CategorySystem {
        category,
        host,
        values,
        expression: Expression::Affix,
        rank,
    };
    let values = |morph: &Morphology, c: Category| morph.system(c).map(|s| s.values.clone());

    // Pronouns take the noun's case endings.
    if let Some(cases) = values(morph, Category::Case) {
        copy_to_pronouns(morph, Category::Case, &cases, (Category::PronounCase, 1));
        let new = system(Category::PronounCase, Host::Pronoun, cases, 1);
        morph.categories.push(new);
    }

    let mut rng = stream("grammar/gender");
    let number = values(morph, Category::Number);
    let gender = draw_gender(&data.gender, &mut rng).filter(|_| number.is_some());
    if let Some((genders, rules)) = gender {
        morph.gender = Some(rules);
        let gender = system(Category::Gender, Host::Adjective, genders.clone(), 1);
        morph.categories.push(gender);
        if let Some(number) = number.filter(|_| rng.chance(data.gender.number_agrees)) {
            let concord = system(Category::NumberConcord, Host::Adjective, number, 2);
            morph.categories.push(concord);
        }
        let new = exponents(
            data,
            morph,
            syntax,
            &[Host::Adjective],
            maker,
            (&mut rng, stream),
        );
        morph.exponents.extend(new);
        let agrees = morph.system(Category::Agreement).is_some();
        if agrees && rng.chance(data.gender.verb_agrees) {
            let new = system(Category::VerbGender, Host::Verb, genders, 5);
            let side = affix_side(data, (morph.suffixing, syntax), new.category, stream);
            simple_exponents(data, morph, (&new, side), maker, &mut rng);
            morph.categories.push(new);
        }
        // The pronoun that stands for a noun shows the noun's gender as an
        // adjective does (Greenberg's Universal 43).
        if stream("grammar/pronouns/gender").chance(data.pronouns.gender)
            && let Some(genders) = values(morph, Category::Gender)
        {
            let category = Category::PronounGender;
            copy_to_pronouns(morph, Category::Gender, &genders, (category, 0));
            let new = system(category, Host::Pronoun, genders, 0);
            morph.categories.push(new);
        }
    }

    // Those that rest on something come after it, each on its own.
    let all = data.inflections.iter().cloned();
    let (free, resting): (Vec<_>, Vec<_>) = all.partition(|c| c.name.rests_on().is_empty());
    let mut rng = stream("grammar/inflection");
    for new in categories(&free, morph.kind, syntax, &mut rng) {
        let side = affix_side(data, (morph.suffixing, syntax), new.category, stream);
        simple_exponents(data, morph, (&new, side), maker, &mut rng);
        morph.categories.push(new);
    }
    for c in &resting {
        let bases = c.name.rests_on();
        if !bases.iter().any(|b| morph.system(*b).is_some()) {
            continue;
        }
        let mut rng = stream(&format!("grammar/inflection/{:?}", c.name));
        let ov = syntax.order().is_ov();
        if !rng.chance(c.p.given(ov)) {
            continue;
        }
        let Some(mut new) = system_of(c, morph.kind, syntax, &mut rng) else {
            continue;
        };
        let side = affix_side(data, (morph.suffixing, syntax), new.category, stream);
        if new.category == Category::ObjectAgreement {
            agree_with_objects(data, morph, (&mut new, side), &mut rng);
        }
        simple_exponents(data, morph, (&new, side), maker, &mut rng);
        morph.categories.push(new);
    }

    let mut rng = stream("grammar/classes");
    let mut taken: BTreeSet<Morph> = morph.exponents.iter().map(|e| e.form.clone()).collect();
    for host in [Host::Noun, Host::Verb] {
        for mut class in draw_classes(&data.classes, morph.kind, (host, lexicon), &mut rng) {
            // Numbers are not used twice, whatever the word class.
            class.id = u8::try_from(2 + morph.classes.len()).unwrap_or(u8::MAX);
            let ours: Vec<Exponent> = morph
                .exponents
                .iter()
                .filter(|e| {
                    let of_host = |c: &Category| {
                        c.is_crossed() && morph.system(*c).is_some_and(|s| s.host == host)
                    };
                    e.class.is_none()
                        && e.process.is_none()
                        && !e.placement.is_particle()
                        && e.categories.iter().all(of_host)
                })
                .cloned()
                .collect();
            let overt: Vec<&Exponent> = ours.iter().filter(|e| e.is_overt()).collect();
            // One at least is the class's own.
            let sure = rng.index(overt.len().max(1));
            let mut any = false;
            for (i, e) in overt.into_iter().enumerate() {
                if rng.chance(data.classes.own_exponent) || i == sure {
                    let shapes = &data.morphology.affix_shapes;
                    morph.exponents.push(Exponent {
                        form: fresh_morph(maker, shapes, &mut taken, &mut rng),
                        class: Some(class.id),
                        ..e.clone()
                    });
                    any = true;
                }
            }
            if any {
                morph.classes.push(class);
            }
        }
    }
}

/// Gives the values of a category an affix each, on the given side; the first
/// has none.
fn simple_exponents(
    data: &GrammarData,
    morph: &mut Morphology,
    (system, placement): (&CategorySystem, Placement),
    maker: &FormMaker<'_>,
    rng: &mut Stream,
) {
    let mut taken: BTreeSet<Morph> = morph.exponents.iter().map(|e| e.form.clone()).collect();
    for (i, value) in system.values.iter().enumerate() {
        let form = if i == 0 {
            Morph(Vec::new())
        } else {
            fresh_morph(maker, &data.morphology.affix_shapes, &mut taken, rng)
        };
        let (categories, grams) = (vec![system.category], vec![value.clone()]);
        let new = Exponent::new(categories, grams, form, placement, system.rank);
        morph.exponents.push(new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(category: Category, expression: Expression) -> CategorySystem {
        CategorySystem {
            category,
            host: Host::Noun,
            values: vec![Gram("A".into()), Gram("B".into())],
            expression,
            rank: 1,
        }
    }

    #[test]
    fn alignment_is_what_the_marking_shows() {
        use Alignment::{Accusative, Ergative, Neutral};
        let case = system(Category::Case, Expression::Affix);
        let agreement = system(Category::Agreement, Expression::Affix);
        let number = system(Category::Number, Expression::Affix);
        assert_eq!(
            shown_alignment(Ergative, std::slice::from_ref(&case)),
            Ergative
        );
        assert_eq!(
            shown_alignment(Ergative, &[case, agreement.clone()]),
            Ergative
        );
        assert_eq!(shown_alignment(Ergative, &[agreement]), Accusative);
        assert_eq!(shown_alignment(Accusative, &[number]), Neutral);
        assert_eq!(shown_alignment(Ergative, &[]), Neutral);
    }

    #[test]
    fn syncretisms_compare_forms_with_all_else_equal() {
        let gram = |s: &str| Gram(s.to_owned());
        let mut person = system(Category::Agreement, Expression::Affix);
        person.host = Host::Verb;
        person.values = ["3SG", "1SG", "2SG"].map(gram).to_vec();
        let mut tense = system(Category::Tense, Expression::Affix);
        tense.host = Host::Verb;
        tense.values = ["PRS", "PST"].map(gram).to_vec();
        tense.rank = 0;
        let cell = |t: &str, p: &str, form: &str| Cell {
            grams: vec![gram(t), gram(p)],
            words: vec![form.parse().expect("word parses")],
            morphemes: Vec::new(),
        };
        let grammar = |cells: Vec<Cell>| Grammar {
            syntax: Syntax::new(
                BasicOrder::Sov,
                Alignment::Accusative,
                PolarQuestion::Intonation,
            ),
            morphology: Morphology {
                kind: MorphType::Agglutinating,
                suffixing: true,
                categories: vec![tense.clone(), person.clone()],
                exponents: Vec::new(),
                second_shape: Vec::new(),
                gender: None,
                classes: Vec::new(),
                suppletive: Vec::new(),
            },
            paradigms: vec![Paradigm {
                lexeme: LexemeId(0),
                person: None,
                host: Host::Verb,
                cells,
            }],
        };
        let g = grammar(vec![
            cell("PRS", "3SG", "ta"),
            cell("PRS", "1SG", "tan"),
            cell("PRS", "2SG", "ta"),
            cell("PST", "3SG", "tu"),
            // The same as a present form, which is no syncretism of person.
            cell("PST", "1SG", "ta"),
            cell("PST", "2SG", "tus"),
        ]);
        let both = [gram("2SG"), gram("3SG")];
        assert_eq!(
            g.syncretisms(Category::Agreement),
            vec![BTreeSet::from(both.clone())]
        );
        assert!(!g.always_alike(Category::Agreement, &both));
        assert!(g.syncretisms(Category::Case).is_empty());
        assert!(!g.always_alike(Category::Case, &both));
        let worn = grammar(vec![cell("PRS", "3SG", "ta"), cell("PRS", "2SG", "ta")]);
        assert!(worn.always_alike(Category::Agreement, &both));
    }

    #[test]
    fn type_follows_the_categories_expressed() {
        let none: Vec<CategorySystem> = Vec::new();
        let one = vec![system(Category::Number, Expression::Affix)];
        let two = vec![
            system(Category::Number, Expression::Affix),
            system(Category::Case, Expression::Affix),
        ];
        // One on nouns and one on verbs never meet in an affix.
        let mut apart = two.clone();
        apart[1].host = Host::Verb;
        assert_eq!(
            effective_kind(MorphType::Fusional, &apart),
            MorphType::Agglutinating
        );
        let particles = vec![system(Category::Negation, Expression::Particle)];
        assert_eq!(
            effective_kind(MorphType::Agglutinating, &none),
            MorphType::Isolating
        );
        assert_eq!(
            effective_kind(MorphType::Fusional, &particles),
            MorphType::Isolating
        );
        assert_eq!(
            effective_kind(MorphType::Fusional, &one),
            MorphType::Agglutinating
        );
        assert_eq!(
            effective_kind(MorphType::Fusional, &two),
            MorphType::Fusional
        );
        assert_eq!(
            effective_kind(MorphType::Agglutinating, &one),
            MorphType::Agglutinating
        );
        assert_eq!(
            effective_kind(MorphType::Isolating, &particles),
            MorphType::Isolating
        );
    }
}
