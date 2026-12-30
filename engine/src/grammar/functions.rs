//! What function words can mean: an ontology of articles, of words for
//! possibility and necessity, and of the uses of classifiers
//! (docs/parts/grammar.md).
//!
//! Each domain is a map of meanings, some of them neighbours. A marker covers
//! a region of the map that hangs together, no two markers of a language
//! cover the same meaning, and what none covers goes unmarked. Every set of
//! regions that do not meet is a possible language, and nothing else is;
//! `data/functions.toml` says how likely each region is.
//!
//! A region has a gloss of its own (`DEF`, `NEC.EPIS`), and the gloss tells
//! the region. So the values of a category say all there is to say about
//! what its markers mean.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::terms::Category;
use crate::lexicon::catalogue::{ConceptId, Gram, LexiconData};
use crate::phonology::catalogue::{Weighted, pick};
use crate::rng::{Probability, Stream};

/// What a noun phrase does in the talk: the steps of the reference hierarchy
/// (Dryer 2014), each the neighbour of the next.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Reference {
    /// Something mentioned before.
    Anaphoric,
    /// Something the hearer can tell without that: the sun, the door.
    Unique,
    /// Something new, of which more will be said.
    Introduced,
    /// Some certain thing that does not matter further.
    Incidental,
    /// No certain thing: she wants a horse, any horse.
    Nonspecific,
}

impl Reference {
    pub const ALL: [Self; 5] = [
        Self::Anaphoric,
        Self::Unique,
        Self::Introduced,
        Self::Incidental,
        Self::Nonspecific,
    ];
}

/// Whether something is possible or necessary.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Force {
    Possibility,
    Necessity,
}

impl Force {
    pub const ALL: [Self; 2] = [Self::Possibility, Self::Necessity];
}

/// What makes it so.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Flavour {
    /// The powers and needs of the one concerned.
    Ability,
    /// How things are.
    Circumstance,
    /// What is allowed and required: the deontic.
    Duty,
    /// What is known: the epistemic.
    Knowledge,
}

impl Flavour {
    pub const ALL: [Self; 4] = [
        Self::Ability,
        Self::Circumstance,
        Self::Duty,
        Self::Knowledge,
    ];

    /// The flavours a marker of this one spreads to, after the map of van der
    /// Auwera and Plungian (1998), where change runs from within the one
    /// concerned outwards. Neighbours are neighbours both ways.
    const fn onwards(self) -> &'static [Self] {
        match self {
            Self::Ability => &[Self::Circumstance],
            Self::Circumstance => &[Self::Duty, Self::Knowledge],
            Self::Duty => &[Self::Knowledge],
            Self::Knowledge => &[],
        }
    }
}

/// What a classifier stands with.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ClassifierUse {
    /// A number.
    Counted,
    /// A demonstrative.
    Pointed,
    /// Nothing else, where it does the work of a definite article.
    Definite,
    /// A possessor.
    Possessed,
}

impl ClassifierUse {
    pub const ALL: [Self; 4] = [
        Self::Counted,
        Self::Pointed,
        Self::Definite,
        Self::Possessed,
    ];

    const fn neighbours(self) -> &'static [Self] {
        match self {
            Self::Counted => &[Self::Pointed],
            Self::Pointed => &[Self::Counted, Self::Definite, Self::Possessed],
            Self::Definite => &[Self::Pointed, Self::Possessed],
            Self::Possessed => &[Self::Pointed, Self::Definite],
        }
    }
}

/// Whether a set hangs together on a map.
fn hangs_together<T: Copy + Ord>(set: &BTreeSet<T>, near: impl Fn(T, T) -> bool) -> bool {
    let Some(&first) = set.first() else {
        return false;
    };
    let mut reached = BTreeSet::from([first]);
    let mut open = vec![first];
    while let Some(x) = open.pop() {
        for &y in set {
            if near(x, y) && reached.insert(y) {
                open.push(y);
            }
        }
    }
    reached.len() == set.len()
}

/// Every set of these that hangs together, in a fixed order.
fn regions<T: Copy + Ord>(all: &[T], near: impl Fn(T, T) -> bool + Copy) -> Vec<BTreeSet<T>> {
    let mut sets = vec![BTreeSet::new()];
    for &x in all {
        let with = sets.iter().map(|s: &BTreeSet<T>| {
            let mut s = s.clone();
            s.insert(x);
            s
        });
        let with: Vec<_> = with.collect();
        sets.extend(with);
    }
    sets.retain(|s| hangs_together(s, near));
    sets
}

fn near_flavours(a: Flavour, b: Flavour) -> bool {
    a.onwards().contains(&b) || b.onwards().contains(&a)
}

/// Every set of uses that classifiers can have.
#[must_use]
pub fn classifier_regions() -> Vec<BTreeSet<ClassifierUse>> {
    regions(&ClassifierUse::ALL, |a, b| a.neighbours().contains(&b))
}

/// The uses that classifiers could take up next.
#[must_use]
pub fn next_uses(now: &BTreeSet<ClassifierUse>) -> Vec<ClassifierUse> {
    let near = |u: &ClassifierUse| u.neighbours().iter().any(|n| now.contains(n));
    let free = ClassifierUse::ALL.into_iter().filter(|u| !now.contains(u));
    free.filter(near).collect()
}

/// The uses that classifiers could give up and still have uses that hang
/// together.
#[must_use]
pub fn loose_uses(now: &BTreeSet<ClassifierUse>) -> Vec<ClassifierUse> {
    let without = |u: &ClassifierUse| {
        let left: BTreeSet<_> = now.iter().copied().filter(|x| x != u).collect();
        hangs_together(&left, |a, b| a.neighbours().contains(&b))
    };
    now.iter().copied().filter(without).collect()
}

/// The name of a set of uses in the data, as `counted_pointed`.
fn uses_name(uses: &BTreeSet<ClassifierUse>) -> String {
    let names = uses.iter().map(|u| match u {
        ClassifierUse::Counted => "counted",
        ClassifierUse::Pointed => "pointed",
        ClassifierUse::Definite => "definite",
        ClassifierUse::Possessed => "possessed",
    });
    names.collect::<Vec<_>>().join("_")
}

/// What an article covers: some steps of the hierarchy, one after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ArticleRange {
    first: Reference,
    last: Reference,
}

impl ArticleRange {
    /// Every range there is.
    #[must_use]
    pub fn all() -> Vec<Self> {
        let all = Reference::ALL;
        let from = |first: Reference| {
            let last = all.into_iter().filter(move |l| *l >= first);
            last.map(move |last| Self { first, last })
        };
        all.into_iter().flat_map(from).collect()
    }

    #[must_use]
    pub const fn gloss(self) -> &'static str {
        use Reference as R;
        match (self.first, self.last) {
            (R::Anaphoric, R::Unique) => "DEF",
            (R::Anaphoric, R::Introduced) => "DEF.PRST",
            (R::Anaphoric, R::Incidental) => "SPEC",
            (R::Anaphoric, R::Nonspecific) => "REF",
            (R::Anaphoric, _) => "ANA",
            (R::Unique, R::Introduced) => "UNIQ.PRST",
            (R::Unique, R::Incidental) => "UNIQ.INDF.SPEC",
            (R::Unique, R::Nonspecific) => "NANA",
            (R::Unique, _) => "UNIQ",
            (R::Introduced, R::Incidental) => "INDF.SPEC",
            (R::Introduced, R::Nonspecific) => "INDF",
            (R::Introduced, _) => "PRST",
            (R::Incidental, R::Nonspecific) => "INDF.NPRST",
            (R::Incidental, _) => "SPEC.NPRST",
            (R::Nonspecific, _) => "NSPEC",
        }
    }

    /// The range that a gloss stands for.
    #[must_use]
    pub fn of(gram: &Gram) -> Option<Self> {
        Self::all().into_iter().find(|r| r.gloss() == gram.0)
    }

    #[must_use]
    pub fn covers(self, r: Reference) -> bool {
        self.first <= r && r <= self.last
    }

    /// Whether it says that the hearer cannot tell which one is meant.
    #[must_use]
    pub fn is_indefinite(self) -> bool {
        self.first >= Reference::Introduced
    }

    /// Whether it says that the hearer can.
    #[must_use]
    pub fn is_definite(self) -> bool {
        self.last <= Reference::Unique
    }

    fn of_steps(steps: &BTreeSet<Reference>) -> Option<Self> {
        let (&first, &last) = (steps.first()?, steps.last()?);
        let whole = Self { first, last };
        (whole.steps() == *steps).then_some(whole)
    }

    /// The steps it covers.
    #[must_use]
    pub fn steps(self) -> BTreeSet<Reference> {
        let all = Reference::ALL.into_iter();
        all.filter(|r| self.covers(*r)).collect()
    }
}

/// What a marker of possibility and necessity covers: every pair of one of
/// its forces and one of its flavours. That it is such a product, and never
/// possibility of one flavour with necessity of another, is the independence
/// of force and flavour (Steinert-Threlkeld, Imel and Guo 2023). One that
/// leaves the force open says only what kind of matter it is; English *can*
/// is the opposite.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModalRange {
    pub forces: BTreeSet<Force>,
    pub flavours: BTreeSet<Flavour>,
}

impl ModalRange {
    /// Every range there is.
    #[must_use]
    pub fn all() -> Vec<Self> {
        let forces = regions(&Force::ALL, |_, _| true);
        let flavours = regions(&Flavour::ALL, near_flavours);
        let with = |f: &BTreeSet<Force>| -> Vec<Self> {
            let one = |flavours: &BTreeSet<Flavour>| Self {
                forces: f.clone(),
                flavours: flavours.clone(),
            };
            flavours.iter().map(one).collect()
        };
        forces.iter().flat_map(with).collect()
    }

    /// The gloss of its flavours; `ANY` for all of them.
    #[must_use]
    pub fn flavour_gloss(&self) -> &'static str {
        use Flavour as F;
        let has = Flavour::ALL.map(|f| self.flavours.contains(&f));
        debug_assert_eq!(Flavour::ALL[3], F::Knowledge);
        match has {
            [true, false, false, false] => "ABIL",
            [false, true, false, false] => "CIRC",
            [false, false, true, false] => "DEON",
            [false, false, false, true] => "EPIS",
            [true, true, false, false] => "DYN",
            [false, true, true, false] => "EXT",
            [false, true, false, true] => "CIRC.EPIS",
            [false, false, true, true] => "DEON.EPIS",
            [true, true, true, false] => "ROOT",
            [true, true, false, true] => "DYN.EPIS",
            [false, true, true, true] => "NINT",
            // The other sets do not hang together.
            _ => "ANY",
        }
    }

    #[must_use]
    pub fn gloss(&self) -> String {
        let force = match (self.force(), self.flavour_gloss()) {
            (None, "ANY") => return "MOD".to_owned(),
            (None, flavour) => return flavour.to_owned(),
            (Some(Force::Possibility), _) => "PSB",
            (Some(Force::Necessity), _) => "NEC",
        };
        match self.flavour_gloss() {
            "ANY" => force.to_owned(),
            flavour => format!("{force}.{flavour}"),
        }
    }

    /// The range that a gloss stands for.
    #[must_use]
    pub fn of(gram: &Gram) -> Option<Self> {
        Self::all().into_iter().find(|r| r.gloss() == gram.0)
    }

    /// Its force, unless it leaves that open.
    #[must_use]
    pub fn force(&self) -> Option<Force> {
        let mut all = self.forces.iter();
        all.next().copied().filter(|_| all.next().is_none())
    }

    #[must_use]
    pub fn covers(&self, force: Force, flavour: Flavour) -> bool {
        self.forces.contains(&force) && self.flavours.contains(&flavour)
    }

    /// Whether it says how things are, not only what is known of them.
    #[must_use]
    pub fn is_situational(&self) -> bool {
        self.flavours.iter().any(|f| *f != Flavour::Knowledge)
    }
}

/// The force of what a clause says is possible or necessary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaidForce {
    Possibility,
    Necessity,
    /// Left open, as only a marker of both leaves it.
    Either,
}

/// That what a clause says is possible or necessary, and in what way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modal {
    pub force: SaidForce,
    pub flavour: Flavour,
}

impl Modal {
    /// Whether a marker with this range says just that: one of both forces
    /// leaves the force open, and any other does not.
    #[must_use]
    pub fn is_said_by(self, r: &ModalRange) -> bool {
        let force = match self.force {
            SaidForce::Possibility => Some(Force::Possibility),
            SaidForce::Necessity => Some(Force::Necessity),
            SaidForce::Either => None,
        };
        r.flavours.contains(&self.flavour) && r.force() == force
    }
}

/// What a marker covers, in either domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Range {
    Article(ArticleRange),
    Modal(ModalRange),
}

impl Range {
    /// The unmarked value of a category whose values are ranges.
    #[must_use]
    pub const fn unmarked(category: Category) -> Option<&'static str> {
        match category {
            Category::Definiteness => Some("BARE"),
            Category::Modality => Some("NMOD"),
            _ => None,
        }
    }

    /// The range of a category's value; `None` for the unmarked one, and for
    /// the values of other categories.
    #[must_use]
    pub fn of(category: Category, gram: &Gram) -> Option<Self> {
        match category {
            Category::Definiteness => ArticleRange::of(gram).map(Self::Article),
            Category::Modality => ModalRange::of(gram).map(Self::Modal),
            _ => None,
        }
    }

    #[must_use]
    pub fn gram(&self) -> Gram {
        Gram(match self {
            Self::Article(r) => r.gloss().to_owned(),
            Self::Modal(r) => r.gloss(),
        })
    }

    /// Whether some meaning is covered by both.
    #[must_use]
    pub fn meets(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Article(a), Self::Article(b)) => a.first <= b.last && b.first <= a.last,
            (Self::Modal(a), Self::Modal(b)) => {
                !a.forces.is_disjoint(&b.forces) && !a.flavours.is_disjoint(&b.flavours)
            }
            _ => false,
        }
    }

    /// The range of a marker that took over the meanings of both, if one can
    /// cover just those.
    #[must_use]
    pub fn joined(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Article(a), Self::Article(b)) => {
                let steps = a.steps().union(&b.steps()).copied().collect();
                ArticleRange::of_steps(&steps).map(Self::Article)
            }
            (Self::Modal(a), Self::Modal(b)) => {
                let both = ModalRange {
                    forces: a.forces.union(&b.forces).copied().collect(),
                    flavours: a.flavours.union(&b.flavours).copied().collect(),
                };
                let product = a.forces == b.forces || a.flavours == b.flavours;
                (product && hangs_together(&both.flavours, near_flavours))
                    .then_some(Self::Modal(both))
            }
            _ => None,
        }
    }

    /// What is left of it once another marker has taken its share, if
    /// anything is and one marker can cover that.
    #[must_use]
    pub fn without(&self, other: &Self) -> Option<Self> {
        match (self, other) {
            (Self::Article(a), Self::Article(b)) => {
                let steps = a.steps().difference(&b.steps()).copied().collect();
                ArticleRange::of_steps(&steps).map(Self::Article)
            }
            _ => None,
        }
    }

    /// The ranges a marker comes to have by taking in one meaning more.
    #[must_use]
    pub fn spread(&self) -> Vec<Self> {
        match self {
            Self::Article(a) => {
                let next = Reference::ALL.into_iter().find(|r| *r > a.last);
                let wider = next.map(|last| ArticleRange { last, ..*a });
                wider.into_iter().map(Self::Article).collect()
            }
            Self::Modal(m) => {
                let next = m.flavours.iter().flat_map(|f| f.onwards());
                let next: BTreeSet<Flavour> =
                    next.copied().filter(|f| !m.flavours.contains(f)).collect();
                let wider = next.into_iter().map(|f| {
                    let mut wider = m.clone();
                    wider.flavours.insert(f);
                    Self::Modal(wider)
                });
                wider.collect()
            }
        }
    }

    /// The range of a modal that no longer says which force it has.
    #[must_use]
    pub fn blurred(&self) -> Option<Self> {
        let Self::Modal(m) = self else { return None };
        m.force()?;
        Some(Self::Modal(ModalRange {
            forces: Force::ALL.into_iter().collect(),
            flavours: m.flavours.clone(),
        }))
    }
}

/// A verb that marks possibility or necessity, with the verb of what is
/// possible or necessary beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Auxiliary {
    /// What it means, by its gloss.
    pub gram: Gram,
    /// The concept whose word it is.
    pub concept: ConceptId,
}

// -------------------------------------------------------------------- data

/// How likely each expression of a modal is.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeansWeights {
    pub verb: u32,
    pub affix: u32,
    pub particle: u32,
}

/// How a modal is expressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Means {
    Verb,
    Affix,
    Particle,
}

/// `[articles]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleData {
    pub count: Vec<Weighted<u32>>,
    pub affix: Probability,
    pub as_demonstrative: Probability,
    pub as_one: Probability,
    pub stacks: Probability,
    pub ranges: BTreeMap<String, u32>,
}

/// Words that become markers of one meaning.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModalSource {
    pub force: Force,
    pub flavour: Flavour,
    pub concepts: Vec<ConceptId>,
    pub weight: u32,
}

impl ModalSource {
    /// The range of a marker newly made from such a word.
    #[must_use]
    pub fn range(&self) -> ModalRange {
        ModalRange {
            forces: BTreeSet::from([self.force]),
            flavours: BTreeSet::from([self.flavour]),
        }
    }
}

/// `[modality]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModalityData {
    pub count: Vec<Weighted<u32>>,
    pub possibility: u32,
    pub necessity: u32,
    pub either: u32,
    pub both_open_percent: u32,
    pub situational: MeansWeights,
    pub epistemic: MeansWeights,
    pub flavours: BTreeMap<String, u32>,
    pub sources: Vec<ModalSource>,
}

/// A word that becomes an article on a branch.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticleSource {
    pub range: Gram,
    pub sources: Vec<ConceptId>,
    pub weight: u32,
}

/// `[change]`: chances within a thousand years.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionChange {
    pub article_arises: Probability,
    pub article_lost: Probability,
    pub article_splits: Probability,
    pub article_spreads: Probability,
    pub article_of_all_lost: Probability,
    pub modal_arises: Probability,
    pub modal_lost: Probability,
    pub modal_spreads: Probability,
    pub force_blurs: Probability,
    pub auxiliary_worn: Probability,
    pub binds: Probability,
    pub classifiers_spread: Probability,
    pub classifiers_retreat: Probability,
    pub articles: Vec<ArticleSource>,
}

/// `data/functions.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionData {
    pub articles: ArticleData,
    pub modality: ModalityData,
    pub classifier_uses: BTreeMap<String, u32>,
    pub change: FunctionChange,
}

/// Checks that a table of weights has each region once and nothing else.
fn complete(
    what: &str,
    table: &BTreeMap<String, u32>,
    names: impl IntoIterator<Item = String>,
) -> Result<(), String> {
    let names: BTreeSet<String> = names.into_iter().collect();
    let listed: BTreeSet<String> = table.keys().cloned().collect();
    match names.symmetric_difference(&listed).next() {
        Some(odd) if names.contains(odd) => Err(format!("{what}: no weight for {odd}")),
        Some(odd) => Err(format!("{what}: there is no {odd}")),
        None => Ok(()),
    }
}

impl FunctionData {
    /// Checks that every region has a weight and every word exists.
    pub fn validate(&self, lexicon: &LexiconData) -> Result<(), String> {
        let ranges = ArticleRange::all().into_iter();
        let ranges = ranges.map(|r| r.gloss().to_owned());
        complete("articles.ranges", &self.articles.ranges, ranges)?;
        let flavours = ModalRange::all().into_iter();
        let flavours = flavours.map(|r| r.flavour_gloss().to_owned());
        complete("modality.flavours", &self.modality.flavours, flavours)?;
        let uses = classifier_regions();
        let uses = uses.iter().map(uses_name);
        complete("classifier_uses", &self.classifier_uses, uses)?;
        for a in &self.change.articles {
            if ArticleRange::of(&a.range).is_none() {
                return Err(format!("there is no article {}", a.range));
            }
        }
        let words = self.modality.sources.iter().flat_map(|s| &s.concepts);
        let words = words.chain(self.change.articles.iter().flat_map(|a| &a.sources));
        for c in words {
            if lexicon.concept(c).is_none() {
                return Err(format!("unknown concept {c}"));
            }
        }
        Ok(())
    }
}

// ------------------------------------------------------------------- draws

/// Draws up to `count` ranges that do not meet. There may be no room for as
/// many.
fn disjoint<T: Clone>(
    count: u32,
    all: &[T],
    weight: impl Fn(&T) -> u32,
    range: impl Fn(&T) -> Range,
    rng: &mut Stream,
) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for _ in 0..count {
        let free = |x: &&T| out.iter().all(|y| !range(x).meets(&range(y)));
        let free: Vec<&T> = all.iter().filter(free).collect();
        let Some(next) = rng.choose_weighted(&free, |x| weight(x)) else {
            break;
        };
        out.push((*next).clone());
    }
    out
}

impl ArticleData {
    /// The articles of a proto-language, in the order of the hierarchy.
    pub fn draw(&self, rng: &mut Stream) -> Vec<ArticleRange> {
        let count = pick(rng, &self.count).unwrap_or(0);
        let weight = |r: &ArticleRange| self.ranges.get(r.gloss()).copied().unwrap_or(0);
        let all = ArticleRange::all();
        let mut out = disjoint(count, &all, weight, |r| Range::Article(*r), rng);
        out.sort_unstable();
        out
    }
}

impl ModalityData {
    /// How likely a range is, against the others.
    #[must_use]
    pub fn weight(&self, r: &ModalRange) -> u32 {
        let flavour = self.flavours.get(r.flavour_gloss()).copied().unwrap_or(0);
        let force = match r.force() {
            Some(Force::Possibility) => self.possibility,
            Some(Force::Necessity) => self.necessity,
            None => self.either,
        };
        let both = r.force().is_none() && r.flavours.len() > 1;
        let percent = if both { self.both_open_percent } else { 100 };
        flavour * force * percent
    }

    /// The markers of a proto-language.
    pub fn draw(&self, rng: &mut Stream) -> Vec<ModalRange> {
        let count = pick(rng, &self.count).unwrap_or(0);
        let all = ModalRange::all();
        let range = |r: &ModalRange| Range::Modal(r.clone());
        let mut out = disjoint(count, &all, |r| self.weight(r), range, rng);
        out.sort_unstable();
        out
    }

    /// How a marker is expressed, in a language with affixes or without.
    pub fn draw_means(&self, r: &ModalRange, affixes: bool, rng: &mut Stream) -> Means {
        let w = if r.is_situational() {
            self.situational
        } else {
            self.epistemic
        };
        let (affix, particle) = if affixes {
            (w.affix, w.particle)
        } else {
            (0, w.affix + w.particle)
        };
        match rng.weighted_index(&[w.verb, affix, particle]) {
            Some(1) => Means::Affix,
            Some(2) => Means::Particle,
            _ => Means::Verb,
        }
    }

    /// The words that may serve as an auxiliary with this range, those whose
    /// first sense is in it.
    #[must_use]
    pub fn words(&self, r: &ModalRange) -> Vec<(&ConceptId, u32)> {
        let fit = |s: &&ModalSource| r.covers(s.force, s.flavour);
        let sources = self.sources.iter().filter(fit);
        sources
            .flat_map(|s| s.concepts.iter().map(|c| (c, s.weight)))
            .collect()
    }
}

impl FunctionData {
    /// Where the classifiers of a language are used. With an article for
    /// what is known, they do not do its work.
    pub fn draw_uses(&self, definite: bool, rng: &mut Stream) -> BTreeSet<ClassifierUse> {
        let all = classifier_regions();
        let weight = |r: &BTreeSet<ClassifierUse>| {
            if definite && r.contains(&ClassifierUse::Definite) {
                return 0;
            }
            let own = self.classifier_uses.get(&uses_name(r));
            own.copied().unwrap_or(0)
        };
        rng.choose_weighted(&all, weight)
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Catalogue;
    use crate::rng::Seed;

    fn data() -> FunctionData {
        Catalogue::load_default().expect("data loads").functions
    }

    /// Every range of a domain, as the tests go through both.
    fn every_range() -> Vec<(Category, Range)> {
        let articles = ArticleRange::all().into_iter().map(Range::Article);
        let modals = ModalRange::all().into_iter().map(Range::Modal);
        let articles = articles.map(|r| (Category::Definiteness, r));
        let modals = modals.map(|r| (Category::Modality, r));
        articles.chain(modals).collect()
    }

    #[test]
    fn the_maps_have_as_many_regions_as_they_should() {
        // The stretches of a path of five.
        assert_eq!(ArticleRange::all().len(), 15);
        // Twelve sets of flavours, each with one force, the other or both.
        assert_eq!(ModalRange::all().len(), 36);
        assert_eq!(classifier_regions().len(), 12);
    }

    #[test]
    fn a_gloss_tells_its_range() {
        for (category, r) in every_range() {
            assert_eq!(Range::of(category, &r.gram()), Some(r.clone()), "{r:?}");
            let bare = Range::unmarked(category).expect("a domain");
            assert_ne!(r.gram().0, bare);
        }
    }

    /// Each part of a gloss is explained in the list of abbreviations.
    #[test]
    fn glosses_are_explained() {
        let cat = Catalogue::load_default().expect("data loads");
        let bare = [Category::Definiteness, Category::Modality];
        let bare = bare.map(|c| Gram(Range::unmarked(c).expect("a domain").to_owned()));
        let all = every_range().into_iter().map(|(_, r)| r.gram());
        for gram in all.chain(bare) {
            for part in gram.0.split('.') {
                let known = cat.grammar.abbreviations.contains_key(part);
                assert!(known, "{part} of {gram}");
            }
        }
    }

    /// A marker can leave the force open and still say that it speaks of what
    /// is known, not of what is allowed; and the other way round, as *can*.
    #[test]
    fn force_and_flavour_are_independent() {
        let of = |g: &str| ModalRange::of(&Gram(g.to_owned())).expect("a range");
        let known = of("EPIS");
        for f in Force::ALL {
            assert!(known.covers(f, Flavour::Knowledge));
            assert!(!known.covers(f, Flavour::Duty));
        }
        let can = of("PSB.ROOT");
        assert!(can.covers(Force::Possibility, Flavour::Duty));
        assert!(can.covers(Force::Possibility, Flavour::Ability));
        assert!(!can.covers(Force::Necessity, Flavour::Duty));
        assert_eq!(of("MOD").forces.len() * of("MOD").flavours.len(), 8);
    }

    #[test]
    fn joining_and_spreading_stay_on_the_map() {
        let all = every_range();
        for (category, a) in &all {
            for wide in a.spread().iter().chain(&a.blurred()) {
                assert!(wide.meets(a));
                assert_eq!(Range::of(*category, &wide.gram()).as_ref(), Some(wide));
            }
            for (_, b) in all.iter().filter(|(c, _)| c == category) {
                if let Some(both) = a.joined(b) {
                    assert!(all.iter().any(|(_, r)| *r == both), "{a:?} {b:?}");
                    assert!(both.meets(a) && both.meets(b));
                }
                if let Some(rest) = a.without(b) {
                    assert!(!rest.meets(b) && rest.meets(a));
                }
            }
        }
    }

    #[test]
    fn classifier_uses_spread_and_retreat_on_the_map() {
        let all = classifier_regions();
        for now in &all {
            for u in next_uses(now) {
                let mut wider = now.clone();
                assert!(wider.insert(u) && all.contains(&wider));
            }
            for u in loose_uses(now) {
                let mut less = now.clone();
                assert!(less.remove(&u) && all.contains(&less));
            }
        }
    }

    /// The first article drawn, and the first modal, follow the weights, and
    /// no two markers ever meet.
    #[test]
    fn draws_follow_the_weights() {
        const DRAWS: u32 = 40_000;
        let data = data();
        let mut rng = Stream::derive(Seed(1), "test", "functions");
        let mut one = data.articles.clone();
        one.count = vec![Weighted {
            value: 1,
            weight: 1,
        }];
        let mut modal = data.modality.clone();
        modal.count.clone_from(&one.count);
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        for _ in 0..DRAWS {
            let article = one.draw(&mut rng)[0].gloss().to_owned();
            *counts.entry(article).or_default() += 1;
            let gloss = modal.draw(&mut rng)[0].gloss();
            *counts.entry(format!("modal {gloss}")).or_default() += 1;
        }
        let check = |name: &str, weight: u32, total: u32| {
            let got = i64::from(counts.get(name).copied().unwrap_or(0));
            let want = i64::from(DRAWS) * i64::from(weight) / i64::from(total);
            assert!(
                (got - want).abs() < i64::from(DRAWS / 80),
                "{name}: {got}, not {want}"
            );
        };
        let total = one.ranges.values().sum();
        for (gloss, w) in &one.ranges {
            check(gloss, *w, total);
        }
        let all = ModalRange::all();
        let total = all.iter().map(|r| modal.weight(r)).sum();
        for r in &all {
            check(&format!("modal {}", r.gloss()), modal.weight(r), total);
        }
    }

    /// Drawn often enough, every range of both domains turns up, a language
    /// may have none or several, and no meaning has two markers.
    #[test]
    fn every_kind_of_marker_occurs() {
        let data = data();
        let mut rng = Stream::derive(Seed(2), "test", "functions");
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let (mut none, mut open) = (0, 0);
        for _ in 0..20_000 {
            let articles = data.articles.draw(&mut rng);
            let modals = data.modality.draw(&mut rng);
            for r in Reference::ALL {
                assert!(articles.iter().filter(|a| a.covers(r)).count() <= 1);
            }
            for (force, flavour) in Force::ALL
                .into_iter()
                .flat_map(|x| Flavour::ALL.into_iter().map(move |y| (x, y)))
            {
                assert!(modals.iter().filter(|m| m.covers(force, flavour)).count() <= 1);
            }
            none += u32::from(articles.is_empty());
            open += u32::from(modals.iter().any(|m| m.force().is_none()));
            seen.extend(articles.iter().map(|r| r.gloss().to_owned()));
            seen.extend(modals.iter().map(ModalRange::gloss));
        }
        // Every article but those the data rule out, and every modal.
        let weights = data.articles.ranges.iter();
        let articles = weights.filter(|(_, w)| **w > 0).map(|(g, _)| g.clone());
        let modals = ModalRange::all().into_iter().map(|m| m.gloss());
        assert_eq!(seen, articles.chain(modals).collect::<BTreeSet<_>>());
        // WALS 37A and 38A: neither article in about a third.
        assert!((6_300..7_300).contains(&none), "{none}");
        assert!((2_000..9_000).contains(&open), "{open}");
    }
}
