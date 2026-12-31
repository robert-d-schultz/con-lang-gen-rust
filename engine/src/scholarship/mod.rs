//! The book's author and the scholars before them (docs/parts/book.md):
//! who wrote what and when, who found which sound law, what was
//! disputed, and what the evidence for the order of the laws is.
//!
//! It is composed when the family is finished, on random streams of its
//! own, and changes nothing in it. People, dates and titles are drawn;
//! everything said about the languages is read out of the family
//! ([`evidence`]), so that no claim and no dispute is without a fact behind
//! it. All the people and works are invented.

pub mod catalogue;
mod evidence;

pub use evidence::shows;

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::data::Catalogue;
use crate::family::{Each, Node};
use crate::grammar::Placement;
use crate::history::{History, Successor};
use crate::lexicon::LexemeId;
use crate::names::{self, LanguageName};
use crate::phonology::orthography::{Orthography, Romanization};
use crate::phonology::word::Morph;
use crate::rng::{Seed, Stream};
use crate::world::World;
use crate::writing::Writing;
use catalogue::{ArticleData, PlaceData, ScholarshipData, Titles};

/// A scholar, by place in [`Scholarship::scholars`].
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct ScholarId(pub usize);

/// A work, by place in [`Scholarship::works`].
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct WorkId(pub usize);

/// An invented scholar. No two of a family share a surname.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Scholar {
    pub given: String,
    pub surname: String,
    pub affiliation: String,
}

/// How the author writes. It weighs the wording, never the facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Manner {
    Cautious,
    Brisk,
}

/// What a work is about, which says where it is cited.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Subject {
    /// The first to say that the languages are related.
    Family,
    /// The reconstruction of the proto-language.
    Proto,
    /// The words of the family compared.
    Vocabulary,
    /// A description of an attested language, or an edition of its texts.
    Language { language: String },
    /// The sound laws of the branch that leads to a language.
    Laws { branch: String },
    /// Words borrowed into a language.
    Loans { borrower: String },
    /// The scripts of the family.
    Writing,
    /// A way to write the languages in Latin letters, from before they were
    /// known to be related.
    EarlierRomanization,
    /// The romanization that the book uses.
    Romanization,
    /// The claim that two branches are one subgroup, by place in
    /// [`Scholarship::disputes`].
    Claim { dispute: usize },
    /// The answer to it.
    Reply { dispute: usize },
}

/// Where a work appeared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Publication {
    Book {
        place: String,
        press: String,
    },
    Article {
        journal: String,
        volume: u32,
        first_page: u32,
        last_page: u32,
    },
}

/// An invented work.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Work {
    /// One or two. No two works have the same authors and year.
    pub authors: Vec<ScholarId>,
    pub year: u32,
    pub title: String,
    pub publication: Publication,
    pub subject: Subject,
}

/// A sound law in the log.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct LawRef {
    /// The language whose history has it.
    pub branch: String,
    /// Its place among the branch's sound laws, counted from 1.
    pub law: usize,
}

/// Who first identified a sound law.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Finding {
    pub law: LawRef,
    pub work: WorkId,
    /// The scholar it is named after, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eponym: Option<ScholarId>,
}

/// A law that two branches underwent, each by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SharedLaw {
    pub name: String,
    pub in_a: LawRef,
    pub in_b: LawRef,
}

/// A fact that tells against a subgroup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Objection {
    /// One of the two shares laws with closer relatives, the other
    /// descendants of `ancestor`, that the other of the two never had.
    CloserKin {
        language: String,
        ancestor: String,
        laws: Vec<LawRef>,
    },
    /// Two of the shared laws, by place, came in this order in the first
    /// branch and in the opposite one in the second.
    OppositeOrders { first: usize, second: usize },
    /// A shared law, by place, came to the two so many years apart.
    ApartInTime { shared: usize, years: u32 },
}

/// A grouping that was claimed and is wrong.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Dispute {
    /// The two languages, attested or ancestors, taken for one subgroup.
    pub a: String,
    pub b: String,
    /// The laws that made it look so, in the order `a` had them.
    pub shared: Vec<SharedLaw>,
    /// At least one.
    pub objections: Vec<Objection>,
    pub claim: WorkId,
    pub reply: WorkId,
}

/// What shows the order of a branch's sound laws.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Chronology {
    pub branch: String,
    /// The interactions that together show all that single words can show,
    /// by place in the history's `interactions`. Any other that a word shows
    /// follows from them.
    pub arguments: Vec<usize>,
    /// The laws, counted from 1, that no word shows to have come before the
    /// next one.
    pub open: Vec<usize>,
}

/// What a sound law did to an affix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Wear {
    pub law: LawRef,
    /// The affix's values, as in a gloss.
    pub gloss: String,
    pub placement: Placement,
    /// Its form just before the law and just after.
    pub before: Morph,
    pub after: Morph,
}

/// Two words that a romanization writes alike, though they differ.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Confusion {
    pub language: String,
    pub words: [LexemeId; 2],
    pub spelling: String,
}

/// A romanization that was found wanting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EarlierRomanization {
    pub work: WorkId,
    pub scheme: Romanization,
    /// Words that show its faults: at least one pair.
    pub confusions: Vec<Confusion>,
}

/// How the romanization of the book came to be.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RomanizationHistory {
    /// There has only been the one.
    Standard { work: WorkId },
    /// It took the place of an earlier one.
    Revised {
        earlier: EarlierRomanization,
        work: WorkId,
    },
    /// The author proposes it in place of an earlier one.
    Proposed { earlier: EarlierRomanization },
}

impl RomanizationHistory {
    #[must_use]
    pub const fn earlier(&self) -> Option<&EarlierRomanization> {
        match self {
            Self::Standard { .. } => None,
            Self::Revised { earlier, .. } | Self::Proposed { earlier } => Some(earlier),
        }
    }

    /// The work that set out the romanization of the book, unless that is the
    /// book itself.
    #[must_use]
    pub const fn work(&self) -> Option<WorkId> {
        match self {
            Self::Standard { work } | Self::Revised { work, .. } => Some(*work),
            Self::Proposed { .. } => None,
        }
    }
}

/// The author, the literature and the arguments of the book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Scholarship {
    pub author: ScholarId,
    pub manner: Manner,
    /// The year of the book, and where its preface was signed.
    pub year: u32,
    pub place: String,
    /// The living language whose speakers the author worked with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fieldwork: Option<String>,
    /// Colleagues still at work whom the preface thanks.
    pub thanks: Vec<ScholarId>,
    pub scholars: Vec<Scholar>,
    /// In order of date.
    pub works: Vec<Work>,
    pub romanization: RomanizationHistory,
    pub findings: Vec<Finding>,
    pub disputes: Vec<Dispute>,
    /// One for each branch, in tree order.
    pub chronologies: Vec<Chronology>,
    /// Every change of an affix by a law, by branch and law.
    pub wear: Vec<Wear>,
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A law's name without what is in parentheses.
fn short(law: &str) -> &str {
    law.split(" (").next().unwrap_or(law)
}

fn upfirst(s: &str) -> String {
    let mut chars = s.chars();
    let first = chars.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(chars).collect()
}

/// Puts the values in the `{name}` places of a pattern.
fn fill(pattern: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(pattern.to_owned(), |s, (k, v)| {
        s.replace(&format!("{{{k}}}"), v)
    })
}

/// The scholars while the works are being given out.
struct People<'a> {
    data: &'a ScholarshipData,
    rng: Stream,
    scholars: Vec<Scholar>,
    /// The year of each one's first work.
    since: Vec<u32>,
    /// Surnames that are taken, and words no surname may be like.
    taken: BTreeSet<String>,
}

impl People<'_> {
    fn place(&mut self) -> String {
        let places = &self.data.places.names;
        self.rng.choose(places).cloned().unwrap_or_default()
    }

    /// A scholar whose first work appears in `year`.
    fn join(&mut self, year: u32) -> ScholarId {
        let p = &self.data.people;
        let surname = loop {
            let start = self.rng.choose(&p.surname_starts);
            let end = self.rng.choose(&p.surname_ends);
            let name: String = start.into_iter().chain(end).cloned().collect();
            // The catalogue is checked to have more names than are needed.
            if self.taken.insert(name.clone()) {
                break name;
            }
        };
        let given = self.rng.choose(&p.given).cloned().unwrap_or_default();
        let place = self.place();
        let affiliation = self.rng.choose(&self.data.places.affiliations);
        let affiliation = fill(affiliation.map_or("", |a| a), &[("place", &place)]);
        self.scholars.push(Scholar {
            given,
            surname,
            affiliation,
        });
        self.since.push(year);
        ScholarId(self.scholars.len() - 1)
    }

    fn active(&self, s: ScholarId, year: u32) -> bool {
        let since = self.since.get(s.0).copied().unwrap_or(u32::MAX);
        (since..=since.saturating_add(self.data.people.career_years)).contains(&year)
    }

    /// Someone who may publish in `year`: one who has before, or a new one.
    fn one(&mut self, year: u32, not: &BTreeSet<ScholarId>) -> ScholarId {
        let known: Vec<ScholarId> = (0..self.scholars.len())
            .map(ScholarId)
            .filter(|s| self.active(*s, year) && !not.contains(s))
            .collect();
        if self.rng.chance(self.data.people.known_author)
            && let Some(s) = self.rng.choose(&known)
        {
            return *s;
        }
        self.join(year)
    }
}

/// A work before it has an author.
struct Plan {
    subject: Subject,
    year: u32,
}

/// What the scholars know of the family besides its languages themselves.
#[derive(Clone, Copy)]
pub(crate) struct Known<'a> {
    pub names: &'a Each<LanguageName>,
    pub spelling: &'a Each<Orthography>,
    pub writing: &'a Each<Writing>,
    pub world: &'a World,
}

/// The family as the works speak of it.
struct Field<'a> {
    name: &'a str,
    nodes: Vec<&'a Node>,
    known: Known<'a>,
}

impl Field<'_> {
    fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id).copied()
    }

    /// The name of a language in print, of the family or not.
    fn print(&self, id: &str) -> String {
        let name = self.known.names.get(id).map_or("", |n| &n.name);
        names::printed(name, self.node(id).is_some_and(|n| n.history.is_none()))
    }

    /// The language that `borrower` took the most words from.
    fn lender(&self, borrower: &str) -> String {
        let history = self.node(borrower).and_then(|n| n.history.as_ref());
        let lenders = history.map(History::lenders).unwrap_or_default();
        let most = lenders.iter().map(|(_, n)| *n).max();
        let main = lenders.iter().find(|(_, n)| Some(*n) == most);
        main.map_or_else(String::new, |(id, _)| self.print(id))
    }

    /// The name of a law in the log.
    fn law(&self, at: &LawRef) -> Option<&str> {
        let history = self.node(&at.branch)?.history.as_ref()?;
        let law = history.sound_changes.get(at.law.checked_sub(1)?)?;
        Some(&law.name)
    }

    /// The title of a work on `subject`; `first` is the law an article on
    /// sound laws opens with.
    fn title(
        &self,
        titles: &Titles,
        (subject, first): (&Subject, Option<&LawRef>),
        groups: &[evidence::Accident],
        rng: &mut Stream,
    ) -> String {
        let mut values: Vec<(&str, String)> = vec![("family", self.name.to_owned())];
        let patterns = match subject {
            Subject::Family => &titles.family,
            Subject::Proto => &titles.proto,
            Subject::Vocabulary => &titles.vocabulary,
            Subject::Writing => &titles.writing,
            Subject::Romanization => &titles.romanization,
            Subject::EarlierRomanization => &titles.earlier_romanization,
            Subject::Language { language } => {
                values.push(("language", self.print(language)));
                if self.node(language).is_some_and(|n| n.date_bp > 0) {
                    &titles.extinct
                } else {
                    &titles.living
                }
            }
            Subject::Laws { branch } => {
                let law = first.and_then(|l| self.law(l)).map_or("", short);
                values.push(("language", self.print(branch)));
                values.push(("Law", upfirst(law)));
                &titles.law
            }
            Subject::Loans { borrower } => {
                values.push(("language", self.print(borrower)));
                values.push(("lender", self.lender(borrower)));
                &titles.loans
            }
            Subject::Claim { dispute } | Subject::Reply { dispute } => {
                if let Some(x) = groups.get(*dispute) {
                    values.push(("a", self.print(&x.a)));
                    values.push(("b", self.print(&x.b)));
                }
                if matches!(subject, Subject::Claim { .. }) {
                    &titles.claim
                } else {
                    &titles.reply
                }
            }
        };
        let values: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        fill(rng.choose(patterns).map_or("", |p| p), &values)
    }
}

/// Where a work of `year` appeared. `journals` holds the year each journal
/// began, so that its volumes are numbered alike throughout.
fn publication(
    (data, articles): (&PlaceData, &ArticleData),
    family: &str,
    (subject, year, founded): (&Subject, u32, u32),
    journals: &mut BTreeMap<String, u32>,
    rng: &mut Stream,
) -> Publication {
    let place = rng.choose(&data.names).cloned().unwrap_or_default();
    let names = [("place", place.as_str()), ("family", family)];
    match subject {
        Subject::Laws { .. }
        | Subject::Loans { .. }
        | Subject::Claim { .. }
        | Subject::Reply { .. } => {
            // A journal of the family's own came after its discovery.
            let own_since = founded + articles.own_journal_after;
            let own = |j: &&String| !j.contains("{family}") || year > own_since;
            let open: Vec<&String> = data.journals.iter().filter(own).collect();
            let pattern = rng.choose(&open).map_or("", |j| j.as_str());
            let journal = fill(pattern, &names);
            let mut within = |[lo, hi]: [u32; 2]| rng.range_inclusive(lo, hi);
            let began = if pattern.contains("{family}") {
                own_since
            } else {
                founded.saturating_sub(within(articles.journal_age))
            };
            let began = *journals.entry(journal.clone()).or_insert(began);
            let first_page = within(articles.first_page);
            Publication::Article {
                journal,
                volume: year.saturating_sub(began) + 1,
                first_page,
                last_page: first_page + within(articles.length),
            }
        }
        _ => {
            let press = rng.choose(&data.presses).map_or("", |p| p);
            Publication::Book {
                press: fill(press, &names),
                place,
            }
        }
    }
}

/// The sound laws nobody has identified yet, by branch, with how likely each
/// is to be written about: a law that changed many words, or a rare one.
type Unfound = BTreeMap<String, Vec<(usize, u32)>>;

/// Takes up to `most` laws of a branch, and says which.
fn find_laws(unfound: &mut Unfound, branch: &str, most: u32, rng: &mut Stream) -> Vec<LawRef> {
    let mut out = Vec::new();
    let Some(laws) = unfound.get_mut(branch) else {
        return out;
    };
    for _ in 0..most {
        let weights: Vec<u32> = laws.iter().map(|(_, w)| *w).collect();
        let Some(i) = rng.weighted_index(&weights) else {
            break;
        };
        let (law, _) = laws.remove(i);
        out.push(LawRef {
            branch: branch.to_owned(),
            law,
        });
    }
    out
}

/// What the works are about, and when each appeared, in order of date.
fn plan(
    data: &ScholarshipData,
    family: &Field<'_>,
    disputes: usize,
    romanizations: Vec<Plan>,
    (founded, year): (u32, u32),
    rng: &mut Stream,
) -> Vec<Plan> {
    let mut subjects = vec![Subject::Proto, Subject::Vocabulary];
    let leaves = || family.nodes.iter().filter(|n| n.children.is_empty());
    subjects.extend(leaves().map(|n| Subject::Language {
        language: n.id.clone(),
    }));
    if leaves().any(|n| family.known.writing.contains_key(&n.id)) {
        subjects.push(Subject::Writing);
    }
    let borrows = |n: &&&Node| {
        let changes = n.history.iter().flat_map(|h| &h.lexical_changes);
        changes
            .into_iter()
            .any(|c| matches!(c.successor, Successor::Loan { .. }))
    };
    let borrowers = family.nodes.iter().filter(borrows);
    subjects.extend(
        borrowers
            .take(data.works.loan_works_max)
            .map(|n| Subject::Loans {
                borrower: n.id.clone(),
            }),
    );
    // The founding work and two for each dispute are still to come.
    let others = subjects.len() + 1 + 2 * disputes + romanizations.len();
    let branches: Vec<(&str, u32)> = family
        .nodes
        .iter()
        .filter_map(|n| {
            let laws = n.history.as_ref()?.sound_changes.len();
            Some((n.id.as_str(), count(laws)))
        })
        .collect();
    let articles = (branches.len() * data.works.law_articles_per_ten_branches)
        .div_ceil(10)
        .max(data.works.min.saturating_sub(others))
        .min(data.works.max.saturating_sub(others));
    let weights: Vec<u32> = branches.iter().map(|(_, laws)| *laws).collect();
    for i in rng.weighted_sample_indices(&weights, articles) {
        subjects.push(Subject::Laws {
            branch: branches[i].0.to_owned(),
        });
    }
    let mut out = vec![Plan {
        subject: Subject::Family,
        year: founded,
    }];
    out.extend(romanizations);
    out.extend(subjects.into_iter().map(|subject| Plan {
        subject,
        year: rng.range_inclusive(founded + 2, year - 1),
    }));
    for dispute in 0..disputes {
        let claim = rng.range_inclusive(founded + data.book.claim_after, year - 4);
        let latest = (claim + data.book.reply_within).min(year - 1);
        out.push(Plan {
            subject: Subject::Claim { dispute },
            year: claim,
        });
        out.push(Plan {
            subject: Subject::Reply { dispute },
            year: rng.range_inclusive(claim + 2, latest),
        });
    }
    out.sort_by_key(|p| p.year);
    out
}

/// What lies behind the romanization of the book: the works on it, still
/// without authors, and the earlier scheme with words that show its faults.
fn romanizations(
    cat: &Catalogue,
    (nodes, spelling): (&[&Node], &Each<Orthography>),
    year: u32,
    rng: &mut Stream,
) -> (Vec<Plan>, Option<(Romanization, Vec<Confusion>)>) {
    let d = &cat.scholarship.romanization;
    let kind = rng.weighted_index(&[d.standard, d.revised, d.proposed]);
    let scheme = Romanization::draw_earlier(&cat.romanization.earlier, rng);
    let earlier_year = year - rng.range_inclusive(d.earlier_min, d.earlier_max);
    let modern_year = year - rng.range_inclusive(d.modern_min, d.modern_max);
    let confusions = evidence::confusions(&scheme, nodes, spelling);
    // Nobody would replace a scheme that does its work.
    let earlier = kind != Some(0) && !confusions.is_empty();
    let mut works = Vec::new();
    if earlier {
        works.push(Plan {
            subject: Subject::EarlierRomanization,
            year: earlier_year,
        });
    }
    if !earlier || kind == Some(1) {
        works.push(Plan {
            subject: Subject::Romanization,
            year: modern_year,
        });
    }
    (works, earlier.then_some((scheme, confusions)))
}

/// Composes the scholarship of a finished family.
pub(crate) fn compose(seed: Seed, cat: &Catalogue, root: &Node, known: Known<'_>) -> Scholarship {
    let data = &cat.scholarship;
    let stream = |name: &str| Stream::derive(seed, "scholarship", name);
    let family = Field {
        name: known.names.get(&root.id).map_or("", |n| &n.name),
        nodes: root.nodes(),
        known,
    };

    let mut book = stream("book");
    let year = book.range_inclusive(data.book.year_min, data.book.year_max);
    let founded = year - book.range_inclusive(data.book.study_min, data.book.study_max);
    let manner = match book.weighted_index(&[data.book.cautious, data.book.brisk]) {
        Some(1) => Manner::Brisk,
        _ => Manner::Cautious,
    };

    let mut taken: BTreeSet<String> = known.names.values().map(|n| n.name.clone()).collect();
    taken.extend(
        known
            .world
            .regions
            .iter()
            .filter_map(|r| r.name().map(str::to_owned)),
    );
    let mut people = People {
        data,
        rng: stream("people"),
        scholars: Vec::new(),
        since: Vec::new(),
        taken,
    };
    // The author has been at work for a while.
    let author = people.join(year - book.range_inclusive(8, data.people.career_years.max(8)));

    let accidents = evidence::accidents(&data.disputes, root);
    let (on_romanization, earlier) = romanizations(
        cat,
        (&family.nodes, known.spelling),
        year,
        &mut stream("romanization"),
    );
    let plans = plan(
        data,
        &family,
        accidents.len(),
        on_romanization,
        (founded, year),
        &mut stream("works"),
    );

    let mut unfound: Unfound = BTreeMap::new();
    for n in &family.nodes {
        let laws = n.history.iter().flat_map(|h| &h.sound_changes);
        let weighed = laws.enumerate().map(|(k, c)| {
            let known = cat.sound_changes.laws.iter().find(|l| l.name == c.name);
            let rarity = 60 / known.map_or(1, |l| l.weight).max(1);
            let words = count(c.affected.len());
            (k + 1, words.saturating_add(rarity).max(1))
        });
        unfound.insert(n.id.clone(), weighed.collect());
    }

    let mut findings: Vec<Finding> = Vec::new();
    let mut journals: BTreeMap<String, u32> = BTreeMap::new();
    let mut print = stream("print");
    let mut laws = stream("laws");
    let mut works: Vec<Work> = Vec::new();
    let mut claimed_by: BTreeMap<usize, Vec<ScholarId>> = BTreeMap::new();
    for p in &plans {
        // Nobody answers their own claim, and the author made none of them, nor
        // the romanization, which the book speaks of as another's.
        let mut not = match &p.subject {
            Subject::Claim { .. } | Subject::Romanization => BTreeSet::from([author]),
            Subject::Reply { dispute } => {
                let claimed = claimed_by.get(dispute).into_iter().flatten();
                claimed.copied().collect()
            }
            _ => BTreeSet::new(),
        };
        let authors = loop {
            let first = people.one(p.year, &not);
            let mut authors = vec![first];
            if people.rng.chance(data.people.second_author) {
                let mut others = not.clone();
                others.insert(first);
                authors.push(people.one(p.year, &others));
            }
            // A citation is the authors and the year.
            let same = |w: &Work| w.year == p.year && w.authors == authors;
            if !works.iter().any(same) {
                break authors;
            }
            not.insert(first);
        };
        if let Subject::Claim { dispute } = &p.subject {
            claimed_by.insert(*dispute, authors.clone());
        }
        let work = WorkId(works.len());
        let found = match &p.subject {
            Subject::Laws { branch } => {
                let most = laws.range_inclusive(1, data.works.laws_per_article_max);
                find_laws(&mut unfound, branch, most, &mut laws)
            }
            Subject::Language { language } => {
                let most = laws.range_inclusive(0, data.works.laws_per_description_max);
                // A later article on the branch needs a law to be about.
                let left = unfound.get(language).map_or(0, Vec::len);
                let most = most.min(count(left.saturating_sub(1)));
                find_laws(&mut unfound, language, most, &mut laws)
            }
            _ => Vec::new(),
        };
        // The law in an article's title may be named after its finder.
        let article = matches!(p.subject, Subject::Laws { .. });
        let named = article && laws.chance(data.works.eponym);
        let free = !findings.iter().any(|f| f.eponym == Some(authors[0]));
        let eponym = (named && free).then_some(authors[0]);
        let titles = (&p.subject, found.first());
        works.push(Work {
            title: family.title(&data.titles, titles, &accidents, &mut print),
            publication: publication(
                (&data.places, &data.articles),
                family.name,
                (&p.subject, p.year, founded),
                &mut journals,
                &mut print,
            ),
            authors,
            year: p.year,
            subject: p.subject.clone(),
        });
        findings.extend(found.into_iter().enumerate().map(|(i, law)| Finding {
            law,
            work,
            eponym: eponym.filter(|_| i == 0),
        }));
    }
    findings.sort_by(|a, b| a.law.cmp(&b.law));

    let work_on = |subject: &Subject| works.iter().position(|w| w.subject == *subject).map(WorkId);
    let modern = work_on(&Subject::Romanization);
    let earlier = earlier.and_then(|(scheme, confusions)| {
        let work = work_on(&Subject::EarlierRomanization)?;
        Some(EarlierRomanization {
            work,
            scheme,
            confusions,
        })
    });
    let romanization = match (earlier, modern) {
        (Some(earlier), Some(work)) => RomanizationHistory::Revised { earlier, work },
        (Some(earlier), None) => RomanizationHistory::Proposed { earlier },
        (None, work) => RomanizationHistory::Standard {
            work: work.expect("without an earlier scheme there is a work on this one"),
        },
    };
    let disputes = accidents
        .into_iter()
        .enumerate()
        .filter_map(|(dispute, x)| {
            Some(Dispute {
                a: x.a,
                b: x.b,
                shared: x.shared,
                objections: x.objections,
                claim: work_on(&Subject::Claim { dispute })?,
                reply: work_on(&Subject::Reply { dispute })?,
            })
        })
        .collect();

    // The preface.
    let living: Vec<&Node> = family
        .nodes
        .iter()
        .copied()
        .filter(|n| n.children.is_empty() && n.date_bp == 0)
        .collect();
    let fieldwork = book.choose(&living).map(|n| n.id.clone());
    let colleagues: Vec<ScholarId> = (0..people.scholars.len())
        .map(ScholarId)
        .filter(|s| *s != author && people.active(*s, year))
        .collect();
    let thanks = book.sample_indices(colleagues.len(), 2);
    let thanks = thanks.into_iter().map(|i| colleagues[i]).collect();
    let place = people.place();

    let mut chronologies = Vec::new();
    let mut wear = Vec::new();
    for parent in &family.nodes {
        for n in &parent.children {
            let Some(h) = &n.history else { continue };
            chronologies.push(evidence::chronology(&n.id, h));
            wear.extend(evidence::wear(&n.id, &parent.language, &n.language, h));
        }
    }
    // In tree order, in which an id is sorted by its letters.
    chronologies.sort_by(|a, b| a.branch.cmp(&b.branch));
    wear.sort_by(|a, b| a.law.cmp(&b.law));

    Scholarship {
        author,
        manner,
        year,
        place,
        fieldwork,
        thanks,
        scholars: people.scholars,
        works,
        romanization,
        findings,
        disputes,
        chronologies,
        wear,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_leave_out_what_is_in_parentheses() {
        assert_eq!(short("loss of h"), "loss of h");
        assert_eq!(
            short("consonant shift (stops to fricatives)"),
            "consonant shift"
        );
        let title = fill(
            "{Law} in {language}",
            &[("Law", &upfirst("apocope")), ("language", "Varn")],
        );
        assert_eq!(title, "Apocope in Varn");
    }

    /// Names that a reader could take for those of real linguists. The parts
    /// must not combine into any of them.
    #[test]
    fn no_surname_is_that_of_a_known_linguist() {
        #[rustfmt::skip]
        const KNOWN: [&str; 40] = [
            "Grimm", "Verner", "Bopp", "Rask", "Schleicher", "Brugmann", "Saussure", "Bloomfield",
            "Sapir", "Meillet", "Trubetzkoy", "Jakobson", "Hockett", "Kiparsky", "Campbell",
            "Labov", "Hock", "Greenberg", "Comrie", "Dixon", "Haspelmath", "Swadesh", "Pedersen",
            "Sturtevant", "Leskien", "Osthoff", "Paul", "Sievers", "Grassmann", "Bartholomae",
            "Holtzmann", "Watkins", "Chomsky", "Halle", "Dempwolff", "Ross", "Blust", "Starostin",
            "Pokorny", "Benveniste",
        ];
        let cat = Catalogue::load_default().expect("data loads");
        let p = &cat.scholarship.people;
        for start in &p.surname_starts {
            for end in &p.surname_ends {
                let name = format!("{start}{end}");
                assert!(!KNOWN.contains(&name.as_str()), "{name}");
            }
        }
    }
}
