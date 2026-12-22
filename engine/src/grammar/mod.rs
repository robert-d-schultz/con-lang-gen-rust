//! Grammar: syntax parameters, morphology and paradigms.

pub mod catalogue;

use std::collections::BTreeSet;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::lexicon::Lexicon;
use crate::lexicon::catalogue::PartOfSpeech;
use crate::lexicon::forms::{AffixShape, FormMaker};
use crate::lexicon::{Lexeme, LexemeId};
use crate::phonology::catalogue::pick;
use crate::phonology::word::{Morph, Word};
use crate::rng::{Probability, Stream};
use catalogue::{
    Alignment, BasicOrder, Category, Gram, GrammarData, Host, MorphType, PolarQuestion,
};

/// Word-order and clause-structure parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Syntax {
    pub order: BasicOrder,
    pub postpositions: bool,
    pub genitive_first: bool,
    pub adjective_first: bool,
    pub relative_first: bool,
    pub alignment: Alignment,
    pub pro_drop: bool,
    pub polar_question: PolarQuestion,
    /// Where a question particle goes, if questions use one.
    pub question_particle_final: Option<bool>,
    pub wh_initial: bool,
    pub negation_before_verb: bool,
}

/// How a category is expressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Expression {
    /// Bound affixes on the host.
    Affix,
    /// Free particles next to the host.
    Particle,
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

/// One exponent: the form expressing a combination of values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Exponent {
    /// The categories it expresses (two or more for a portmanteau).
    pub categories: Vec<Category>,
    /// The values, one per category.
    pub grams: Vec<Gram>,
    /// Its form; empty for a zero exponent.
    pub form: Morph,
    pub placement: Placement,
    /// Order outwards from the stem.
    pub rank: u8,
}

/// The morphology of a language.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Morphology {
    pub kind: MorphType,
    pub suffixing: bool,
    pub categories: Vec<CategorySystem>,
    pub exponents: Vec<Exponent>,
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
    /// The value of every category of the host.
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

/// Generates syntax parameters. `agreement` says whether verbs agree with
/// their subject (for pro-drop), so it is drawn first by the caller.
fn syntax(data: &GrammarData, rng: &mut Stream) -> Syntax {
    let d = &data.syntax;
    let order = pick(rng, &d.order).unwrap_or(BasicOrder::Sov);
    let ov = order.is_ov();
    let polar_question = pick(rng, &d.polar_questions).unwrap_or(PolarQuestion::Intonation);
    let question_particle_final = (polar_question == PolarQuestion::Particle).then(|| {
        given(
            rng,
            ov,
            d.question_particle_final_given_ov,
            d.question_particle_final_given_vo,
        )
    });
    Syntax {
        order,
        postpositions: given(rng, ov, d.postpositions_given_ov, d.postpositions_given_vo),
        genitive_first: given(
            rng,
            ov,
            d.genitive_first_given_ov,
            d.genitive_first_given_vo,
        ),
        adjective_first: given(
            rng,
            ov,
            d.adjective_first_given_ov,
            d.adjective_first_given_vo,
        ),
        relative_first: given(
            rng,
            ov,
            d.relative_first_given_ov,
            d.relative_first_given_vo,
        ),
        alignment: if given(rng, ov, d.ergative_given_ov, d.ergative_given_vo) {
            Alignment::Ergative
        } else {
            Alignment::Accusative
        },
        // Fixed below, once agreement is known.
        pro_drop: false,
        polar_question,
        question_particle_final,
        wh_initial: given(rng, ov, d.wh_initial_given_ov, d.wh_initial_given_vo),
        negation_before_verb: rng.chance(d.negation_before_verb),
    }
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
            | Category::Definiteness
            | Category::Negation
    )
}

fn categories(
    data: &GrammarData,
    kind: MorphType,
    syntax: &Syntax,
    rng: &mut Stream,
) -> Vec<CategorySystem> {
    let mut out = Vec::new();
    for c in &data.categories {
        if !rng.chance(c.p) {
            continue;
        }
        let systems: Vec<_> = c
            .systems
            .iter()
            .filter(|s| s.alignment.is_none_or(|a| a == syntax.alignment))
            .collect();
        let Some(system) = rng.choose_weighted(&systems, |s| s.weight) else {
            continue;
        };
        let expression = match kind {
            MorphType::Isolating if particle_category(c.name) => Expression::Particle,
            MorphType::Isolating => continue,
            _ => Expression::Affix,
        };
        out.push(CategorySystem {
            category: c.name,
            host: c.pos,
            values: system.values.clone(),
            expression,
            rank: c.rank,
        });
    }
    out
}

/// The morphological type the chosen categories actually show. A language
/// that ends up with no inflectional affix is isolating whatever type was
/// drawn, and fusion (cumulative exponence, WALS 21A) needs at least two
/// affixal categories to fuse.
fn effective_kind(drawn: MorphType, categories: &[CategorySystem]) -> MorphType {
    let affixal = categories
        .iter()
        .filter(|c| c.expression == Expression::Affix)
        .count();
    match (drawn, affixal) {
        (_, 0) => MorphType::Isolating,
        (MorphType::Fusional, 1) => MorphType::Agglutinating,
        _ => drawn,
    }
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
    maker: &FormMaker<'_>,
    rng: &mut Stream,
) -> Vec<Exponent> {
    let d = &data.morphology;
    let mut taken = BTreeSet::new();
    let mut out = Vec::new();
    let affix_placement = if morph.suffixing {
        Placement::Suffix
    } else {
        Placement::Prefix
    };
    // Head-initial (VO) languages put particles before the head.
    let particle_placement = if syntax.order.is_ov() {
        Placement::ParticleAfter
    } else {
        Placement::ParticleBefore
    };

    for host in [Host::Noun, Host::Verb] {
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
                Expression::Affix => (&d.affix_shapes, affix_placement),
                Expression::Particle => (&d.particle_shapes, particle_placement),
            };
            for (i, value) in sys.values.iter().enumerate() {
                let zero = i == 0 && rng.chance(d.zero_unmarked);
                let form = if zero {
                    Morph(Vec::new())
                } else {
                    fresh_morph(maker, shapes, &mut taken, rng)
                };
                out.push(Exponent {
                    categories: vec![sys.category],
                    grams: vec![value.clone()],
                    form,
                    placement,
                    rank: sys.rank,
                });
            }
        }
        if !fused.is_empty() {
            let lists: Vec<&[Gram]> = fused.iter().map(|c| c.values.as_slice()).collect();
            let zero_all = rng.chance(d.zero_unmarked);
            for (i, grams) in product(&lists).into_iter().enumerate() {
                let form = if i == 0 && zero_all {
                    Morph(Vec::new())
                } else {
                    fresh_morph(maker, &d.affix_shapes, &mut taken, rng)
                };
                out.push(Exponent {
                    categories: fused.iter().map(|c| c.category).collect(),
                    grams,
                    form,
                    placement: affix_placement,
                    rank: fused.iter().map(|c| c.rank).max().unwrap_or(0),
                });
            }
        }
    }
    out
}

/// The lexemes shown as sample paradigms: the first available of a few
/// frequent concepts for each word class.
fn paradigm_lexemes(lexicon: &Lexicon) -> Vec<(&Lexeme, Host)> {
    let mut out = Vec::new();
    for (host, pos, preferred) in [
        (
            Host::Noun,
            PartOfSpeech::Noun,
            ["person", "water", "eye", "dog"],
        ),
        (
            Host::Verb,
            PartOfSpeech::Verb,
            ["see", "eat", "give", "come"],
        ),
    ] {
        let mut picked = 0;
        for concept in preferred {
            if picked == 2 {
                break;
            }
            if let Some(l) = lexicon.for_concept(concept).filter(|l| l.pos == pos)
                && !out.iter().any(|(x, _): &(&Lexeme, Host)| x.id == l.id)
            {
                out.push((l, host));
                picked += 1;
            }
        }
    }
    out
}

impl Morphology {
    /// The categories of a host, inner first.
    pub fn host_categories(&self, host: Host) -> Vec<&CategorySystem> {
        let mut v: Vec<&CategorySystem> =
            self.categories.iter().filter(|c| c.host == host).collect();
        v.sort_by_key(|c| c.rank);
        v
    }

    /// Whether negation is marked before the verb's stem, where it is a
    /// category of the verb: the place of its overt exponents.
    #[must_use]
    pub fn negates_before(&self) -> Option<bool> {
        self.exponents
            .iter()
            .find(|e| e.categories.contains(&Category::Negation) && !e.form.0.is_empty())
            .map(|e| matches!(e.placement, Placement::Prefix | Placement::ParticleBefore))
    }

    /// The exponents realizing `grams` (one value per category of the
    /// host), inner first.
    pub(crate) fn exponents_for(&self, host: Host, grams: &[(Category, Gram)]) -> Vec<&Exponent> {
        let cats: BTreeSet<Category> = self
            .host_categories(host)
            .iter()
            .map(|c| c.category)
            .collect();
        let mut found: Vec<&Exponent> = self
            .exponents
            .iter()
            .filter(|e| e.categories.iter().all(|c| cats.contains(c)))
            .filter(|e| {
                e.categories
                    .iter()
                    .zip(&e.grams)
                    .all(|(c, g)| grams.iter().any(|(gc, gg)| gc == c && gg == g))
            })
            .collect();
        found.sort_by_key(|e| e.rank);
        found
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
        let exps = self.exponents_for(host, grams);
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

        let gloss_of = |e: &Exponent| {
            e.grams
                .iter()
                .map(|g| g.0.as_str())
                .collect::<Vec<_>>()
                .join(".")
        };
        let mut morphemes = Vec::new();
        let mut segs = Vec::new();
        let mut prefix_vowels = 0;
        for e in &prefixes {
            if !e.form.0.is_empty() {
                prefix_vowels += e.form.0.iter().filter(|s| s.is_vowel()).count();
                segs.extend(e.form.0.iter().copied());
                morphemes.push(Morpheme {
                    form: e.form.clone(),
                    gloss: gloss_of(e),
                });
            }
        }
        let stem_segs = stem.form.segments();
        segs.extend(stem_segs.iter().copied());
        morphemes.push(Morpheme {
            form: Morph(stem_segs),
            gloss: gloss.to_owned(),
        });
        for e in &suffixes {
            if !e.form.0.is_empty() {
                segs.extend(e.form.0.iter().copied());
                morphemes.push(Morpheme {
                    form: e.form.clone(),
                    gloss: gloss_of(e),
                });
            }
        }
        // Stem tones keep their syllables; affix syllables get the default.
        let mut tones = vec![None; prefix_vowels];
        tones.extend(stem.form.syllables.iter().map(|s| s.tone));
        let lexical = stem.form.stress.map(|s| s + prefix_vowels);
        let word = maker.finish(&segs, &tones, lexical);

        let particle = |e: &Exponent| {
            let mut w = maker.finish(&e.form.0, &[], None);
            w.stress = None;
            w
        };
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
                gloss: gloss_of(e),
            });
        }
        Cell {
            grams: grams.iter().map(|(_, g)| g.clone()).collect(),
            words,
            morphemes,
        }
    }

    /// Every cell to show for a host: the full product of noun categories;
    /// for verbs, agreement crossed with tense, plus each other value in the
    /// third person singular.
    fn cell_specs(&self, host: Host) -> Vec<Vec<(Category, Gram)>> {
        let systems = self.host_categories(host);
        let defaults: Vec<(Category, Gram)> = systems
            .iter()
            .filter_map(|s| s.values.first().map(|g| (s.category, g.clone())))
            .collect();
        let crossed: Vec<&CategorySystem> = match host {
            Host::Noun => systems.clone(),
            Host::Verb => systems
                .iter()
                .copied()
                .filter(|s| matches!(s.category, Category::Agreement | Category::Tense))
                .collect(),
        };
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
        if host == Host::Verb {
            for sys in systems
                .iter()
                .filter(|s| !crossed.iter().any(|c| c.category == s.category))
            {
                for g in sys.values.iter().skip(1) {
                    let mut spec = defaults.clone();
                    if let Some(slot) = spec.iter_mut().find(|(c, _)| *c == sys.category) {
                        slot.1 = g.clone();
                    }
                    specs.push(spec);
                }
            }
        }
        specs
    }
}

/// Generates a grammar for a language whose lexicon and phonology exist.
pub fn generate(
    data: &GrammarData,
    lexicon: &Lexicon,
    concept_gloss: &dyn Fn(&Lexeme) -> String,
    maker: &FormMaker<'_>,
    rng: &mut Stream,
) -> Grammar {
    let mut syntax = syntax(data, rng);
    let kind = pick(rng, &data.morphology.types).unwrap_or(MorphType::Agglutinating);
    let suffixing = given(
        rng,
        syntax.order.is_ov(),
        data.morphology.suffixing_given_ov,
        data.morphology.suffixing_given_vo,
    );
    let categories = categories(data, kind, &syntax, rng);
    let kind = effective_kind(kind, &categories);
    let agreement = categories.iter().any(|c| c.category == Category::Agreement);
    syntax.pro_drop = rng.chance(if agreement {
        data.syntax.pro_drop_given_agreement
    } else {
        data.syntax.pro_drop_otherwise
    });
    let mut morphology = Morphology {
        kind,
        suffixing,
        categories,
        exponents: Vec::new(),
    };
    morphology.exponents = exponents(data, &morphology, &syntax, maker, rng);
    if let Some(before) = morphology.negates_before() {
        syntax.negation_before_verb = before;
    }

    let paradigms = paradigm_lexemes(lexicon)
        .into_iter()
        .filter(|(_, host)| !morphology.host_categories(*host).is_empty())
        .map(|(lexeme, host)| {
            let gloss = concept_gloss(lexeme);
            let cells = morphology
                .cell_specs(host)
                .iter()
                .map(|spec| morphology.inflect(maker, lexeme, &gloss, host, spec))
                .collect();
            Paradigm {
                lexeme: lexeme.id,
                host,
                cells,
            }
        })
        .collect();
    Grammar {
        syntax,
        morphology,
        paradigms,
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
    fn type_follows_the_categories_expressed() {
        let none: Vec<CategorySystem> = Vec::new();
        let one = vec![system(Category::Number, Expression::Affix)];
        let two = vec![
            system(Category::Number, Expression::Affix),
            system(Category::Case, Expression::Affix),
        ];
        let particles = vec![system(Category::Definiteness, Expression::Particle)];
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
