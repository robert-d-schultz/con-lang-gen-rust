//! The scholarly apparatus: the author, the works cited, who found which
//! law, the arguments for the order of the laws, and the disputes. Every
//! fact is the record's; the only thing settled here is where it is printed.

use conlang_engine::history::InteractionKind;
use conlang_engine::reconstruction::Reconstruction;
use conlang_engine::record::{FamilyRecord, LanguageNode};
use conlang_engine::scholarship::{
    LawRef, Objection, Publication, Scholar, ScholarId, Subject, WorkId, shows,
};
use serde::Serialize;

use crate::history_view::{Derivation, Tracer};
use crate::shared::{display_name, law_label, percent};

/// How many of the affixes a law changed are named.
const WORN_NAMED: usize = 3;
/// How many kinds of mistake of the reconstruction are named.
const MISTAKES: usize = 3;

/// A work as cited in the text.
#[derive(Clone, Debug, Serialize)]
pub struct Cite {
    /// The target of the link, unique in the bibliography.
    pub key: String,
    /// The surnames.
    pub authors: String,
    pub year: u32,
    pub title: String,
}

/// A person as the preface names them.
#[derive(Debug, Serialize)]
pub struct Person {
    pub name: String,
    pub affiliation: String,
}

/// An entry of the bibliography.
#[derive(Debug, Serialize)]
pub struct Entry {
    pub key: String,
    /// "Surname, Given and Given Surname".
    pub authors: String,
    pub year: u32,
    pub title: String,
    pub book: Option<Book>,
    pub article: Option<Article>,
}

#[derive(Debug, Serialize)]
pub struct Book {
    pub place: String,
    pub press: String,
}

#[derive(Debug, Serialize)]
pub struct Article {
    pub journal: String,
    pub volume: u32,
    pub pages: String,
}

/// Who described an attested language.
#[derive(Debug, Serialize)]
pub struct Description {
    pub language: String,
    pub cite: Cite,
}

/// The living language the author worked on, and where it is spoken.
#[derive(Debug, Serialize)]
pub struct Fieldwork {
    pub language: String,
    pub region: Option<String>,
}

/// A law in the text: its label, number and name.
#[derive(Debug, Serialize)]
pub struct LawLink {
    pub label: String,
    pub name: String,
}

/// A law that two branches each underwent, with its places in both.
#[derive(Debug, Serialize)]
pub struct SharedView {
    pub name: String,
    pub in_a: String,
    pub in_b: String,
}

/// A fact against a grouping. Fields that do not bear on its `kind` are
/// empty.
#[derive(Debug, Default, Serialize)]
pub struct ObjectionView {
    pub kind: &'static str,
    /// The language with closer relatives, the other one, and the ancestor
    /// of the relatives.
    pub language: String,
    pub other: String,
    pub ancestor: String,
    pub laws: Vec<LawLink>,
    /// The laws in question, by name.
    pub first: String,
    pub second: String,
    pub years: u32,
}

#[derive(Debug, Serialize)]
pub struct DisputeView {
    pub label: String,
    pub a: String,
    pub b: String,
    /// Their node ids.
    pub a_key: String,
    pub b_key: String,
    pub claim: Cite,
    pub reply: Cite,
    pub shared: Vec<SharedView>,
    pub objections: Vec<ObjectionView>,
}

/// How much of the proto-language can be recovered.
#[derive(Debug, Serialize)]
pub struct RecoveryView {
    pub words: usize,
    pub proto_words: u32,
    pub exact: u32,
    pub percent_exact: u32,
    pub percent_sounds: u32,
    pub phonemes: u32,
    pub phonemes_found: u32,
    pub phonemes_wrong: usize,
    pub mistakes: Vec<MistakeView>,
}

#[derive(Debug, Serialize)]
pub struct MistakeView {
    pub proto: Option<String>,
    pub taken_for: Option<String>,
    pub count: u32,
}

#[derive(Debug, Serialize)]
pub struct ApparatusView {
    pub author: Person,
    pub manner: String,
    pub year: u32,
    pub place: String,
    pub fieldwork: Option<Fieldwork>,
    pub thanks: Vec<Person>,
    pub family: Option<Cite>,
    pub proto: Option<Cite>,
    pub vocabulary: Option<Cite>,
    pub writing: Option<Cite>,
    pub living: Vec<Description>,
    pub extinct: Vec<Description>,
    pub disputes: Vec<DisputeView>,
    pub recovery: RecoveryView,
    /// By author and year.
    pub bibliography: Vec<Entry>,
}

/// What a law did to an affix.
#[derive(Debug, Serialize)]
pub struct WornView {
    pub gloss: String,
    pub before: String,
    pub after: String,
    /// Whether `after` is the daughter's own form.
    pub attested: bool,
}

/// What is said of one law beside its rule and examples.
#[derive(Debug, Serialize)]
pub struct LawNotes {
    pub label: String,
    pub found: Option<Cite>,
    /// The surname the law goes by.
    pub eponym: Option<String>,
    pub worn: Vec<WornView>,
    /// How many more affixes it changed.
    pub worn_more: usize,
}

/// One argument for the order of two laws.
#[derive(Debug, Serialize)]
pub struct ArgumentView {
    pub label: String,
    pub earlier: usize,
    pub later: usize,
    /// `feeds`, `bleeds`, `counterfeeds` or `counterbleeds`.
    pub kind: &'static str,
    /// A word that shows it, through the two laws and those between.
    pub word: Option<Derivation>,
}

/// The apparatus of one branch.
#[derive(Debug, Serialize)]
pub struct BranchNotes {
    /// The description of the language, if it is attested.
    pub description: Option<Cite>,
    /// The work on its loanwords.
    pub loans: Option<Cite>,
    pub laws: Vec<LawNotes>,
    pub arguments: Vec<ArgumentView>,
    /// Runs of laws, first and last, in which nothing shows the order of any
    /// two neighbours.
    pub open: Vec<(usize, usize)>,
    /// The laws that changed an affix the daughter still has.
    pub wearing: Vec<LawLink>,
}

fn scholar(record: &FamilyRecord, id: ScholarId) -> Option<&Scholar> {
    record.scholarship.scholars.get(id.0)
}

fn person(record: &FamilyRecord, id: ScholarId) -> Person {
    scholar(record, id).map_or_else(
        || Person {
            name: String::new(),
            affiliation: String::new(),
        },
        |s| Person {
            name: format!("{} {}", s.given, s.surname),
            affiliation: s.affiliation.clone(),
        },
    )
}

pub(crate) fn cite(record: &FamilyRecord, id: WorkId) -> Option<Cite> {
    let work = record.scholarship.works.get(id.0)?;
    let authors: Vec<&str> = work
        .authors
        .iter()
        .filter_map(|a| scholar(record, *a))
        .map(|s| s.surname.as_str())
        .collect();
    Some(Cite {
        key: format!("w{}", id.0 + 1),
        authors: authors.join(" and "),
        year: work.year,
        title: work.title.clone(),
    })
}

/// The work on a subject.
fn on(record: &FamilyRecord, subject: &Subject) -> Option<Cite> {
    let works = &record.scholarship.works;
    let at = works.iter().position(|w| w.subject == *subject)?;
    cite(record, WorkId(at))
}

fn recovery(r: &Reconstruction) -> RecoveryView {
    RecoveryView {
        words: r.words.len(),
        proto_words: r.proto_words,
        exact: r.exact,
        percent_exact: percent(r.exact, u32::try_from(r.words.len()).unwrap_or(u32::MAX))
            .unwrap_or(0),
        percent_sounds: percent(r.right, r.segments).unwrap_or(0),
        phonemes: r.phonemes,
        phonemes_found: r.phonemes_found,
        phonemes_wrong: r.phonemes_wrong.len(),
        mistakes: r
            .mistakes
            .iter()
            .take(MISTAKES)
            .map(|m| MistakeView {
                proto: m.proto.map(|s| s.to_string()),
                taken_for: m.reconstructed.map(|s| s.to_string()),
                count: m.count,
            })
            .collect(),
    }
}

fn bibliography(record: &FamilyRecord) -> Vec<Entry> {
    let mut out: Vec<Entry> = (0..record.scholarship.works.len())
        .filter_map(|i| {
            let work = record.scholarship.works.get(i)?;
            let mut people = work.authors.iter().filter_map(|a| scholar(record, *a));
            let first = people.next()?;
            let mut authors = format!("{}, {}", first.surname, first.given);
            for s in people {
                authors.push_str(&format!(" and {} {}", s.given, s.surname));
            }
            let (book, article) = match &work.publication {
                Publication::Book { place, press } => (
                    Some(Book {
                        place: place.clone(),
                        press: press.clone(),
                    }),
                    None,
                ),
                Publication::Article {
                    journal,
                    volume,
                    first_page,
                    last_page,
                } => (
                    None,
                    Some(Article {
                        journal: journal.clone(),
                        volume: *volume,
                        pages: format!("{first_page}–{last_page}"),
                    }),
                ),
            };
            Some(Entry {
                key: cite(record, WorkId(i))?.key,
                authors,
                year: work.year,
                title: work.title.clone(),
                book,
                article,
            })
        })
        .collect();
    out.sort_by(|a, b| (&a.authors, a.year).cmp(&(&b.authors, b.year)));
    out
}

fn disputes(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Vec<DisputeView> {
    let law_name = |at: &LawRef| {
        let node = record.root.find(&at.branch);
        let history = node.and_then(|n| n.history.as_ref());
        let law = history.and_then(|h| h.sound_changes.get(at.law.wrapping_sub(1)));
        law.map(|l| l.name.clone()).unwrap_or_default()
    };
    let disputes = record.scholarship.disputes.iter().enumerate();
    disputes
        .filter_map(|(i, d)| {
            let shared = |k: usize| d.shared.get(k).map(|s| s.name.clone()).unwrap_or_default();
            let objections = d.objections.iter().map(|o| match o {
                Objection::CloserKin {
                    language,
                    ancestor,
                    laws,
                } => ObjectionView {
                    kind: "kin",
                    language: name_of(language),
                    other: name_of(if *language == d.a { &d.b } else { &d.a }),
                    ancestor: name_of(ancestor),
                    laws: laws
                        .iter()
                        .map(|l| LawLink {
                            label: law_label(l),
                            name: law_name(l),
                        })
                        .collect(),
                    ..ObjectionView::default()
                },
                Objection::OppositeOrders { first, second } => ObjectionView {
                    kind: "orders",
                    first: shared(*first),
                    second: shared(*second),
                    ..ObjectionView::default()
                },
                Objection::ApartInTime { shared: k, years } => ObjectionView {
                    kind: "time",
                    first: shared(*k),
                    years: *years,
                    ..ObjectionView::default()
                },
            });
            Some(DisputeView {
                label: format!("sec:dispute-{}", i + 1),
                a: name_of(&d.a),
                b: name_of(&d.b),
                a_key: d.a.clone(),
                b_key: d.b.clone(),
                claim: cite(record, d.claim)?,
                reply: cite(record, d.reply)?,
                shared: d
                    .shared
                    .iter()
                    .map(|s| SharedView {
                        name: s.name.clone(),
                        in_a: law_label(&s.in_a),
                        in_b: law_label(&s.in_b),
                    })
                    .collect(),
                objections: objections.collect(),
            })
        })
        .collect()
}

/// The apparatus of the whole book.
#[must_use]
pub fn build(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> ApparatusView {
    let s = &record.scholarship;
    let described = |living: bool| -> Vec<Description> {
        let leaves = record.root.nodes().into_iter();
        leaves
            .filter(|n| n.children.is_empty() && (n.date_bp == 0) == living)
            .filter_map(|n| {
                let subject = Subject::Language {
                    language: n.id.clone(),
                };
                Some(Description {
                    language: display_name(n),
                    cite: on(record, &subject)?,
                })
            })
            .collect()
    };
    ApparatusView {
        author: person(record, s.author),
        manner: match s.manner {
            conlang_engine::scholarship::Manner::Cautious => "cautious",
            conlang_engine::scholarship::Manner::Brisk => "brisk",
        }
        .to_owned(),
        year: s.year,
        place: s.place.clone(),
        fieldwork: s.fieldwork.as_ref().map(|id| Fieldwork {
            language: name_of(id),
            region: record
                .world
                .people(id)
                .and_then(|p| record.world.region(p.home))
                .and_then(|r| r.name().map(str::to_owned)),
        }),
        thanks: s.thanks.iter().map(|t| person(record, *t)).collect(),
        family: on(record, &Subject::Family),
        proto: on(record, &Subject::Proto),
        vocabulary: on(record, &Subject::Vocabulary),
        writing: on(record, &Subject::Writing),
        living: described(true),
        extinct: described(false),
        disputes: disputes(record, name_of),
        recovery: recovery(&record.reconstruction),
        bibliography: bibliography(record),
    }
}

/// Laws without a known order as runs: 1 and 2 give (1, 3), since each is
/// open with the next.
fn runs(open: &[usize]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for &i in open {
        match out.last_mut() {
            Some((_, last)) if *last == i => *last = i + 1,
            _ => out.push((i, i + 1)),
        }
    }
    out
}

/// The apparatus of the branch from `parent` to `node`.
#[must_use]
pub fn branch(record: &FamilyRecord, parent: &LanguageNode, node: &LanguageNode) -> BranchNotes {
    let s = &record.scholarship;
    let at = |law: usize| LawRef {
        branch: node.id.clone(),
        law,
    };
    let Some(history) = &node.history else {
        return BranchNotes {
            description: None,
            loans: None,
            laws: Vec::new(),
            arguments: Vec::new(),
            open: Vec::new(),
            wearing: Vec::new(),
        };
    };
    let own: Vec<_> = s.wear.iter().filter(|w| w.law.branch == node.id).collect();
    let worn = |law: usize| -> Vec<WornView> {
        let of_law = own.iter().enumerate().filter(|(_, w)| w.law.law == law);
        let views = of_law.map(|(i, w)| {
            let later = own[i + 1..].iter();
            let last = !later
                .into_iter()
                .any(|x| (&x.gloss, x.placement) == (&w.gloss, w.placement));
            let hyphened = |form: &conlang_engine::phonology::word::Morph| {
                if form.0.is_empty() {
                    return "∅".to_owned();
                }
                match w.placement {
                    conlang_engine::grammar::Placement::Prefix => format!("{form}-"),
                    _ => format!("-{form}"),
                }
            };
            let after = hyphened(&w.after);
            // The daughter's own form is in brackets where the law made
            // an allophone, as in the examples of whole words.
            let phonemic = history.phonemic(&w.after.0) == w.after.0;
            WornView {
                gloss: w.gloss.clone(),
                before: hyphened(&w.before),
                after: if last && !phonemic {
                    format!("[{after}]")
                } else {
                    after
                },
                attested: last && node.children.is_empty(),
            }
        });
        // Nouns and pronouns may share an affix, which is then told once.
        let mut out: Vec<WornView> = Vec::new();
        for v in views {
            let bare = |s: &str| s.trim_matches(['[', ']']).to_owned();
            let same = |x: &&mut WornView| {
                (&x.gloss, &x.before, bare(&x.after)) == (&v.gloss, &v.before, bare(&v.after))
            };
            match out.iter_mut().find(same) {
                Some(x) if v.attested => *x = v,
                Some(_) => {}
                None => out.push(v),
            }
        }
        out
    };
    let laws: Vec<LawNotes> = (1..=history.sound_changes.len())
        .map(|law| {
            let found = s.findings.iter().find(|f| f.law == at(law));
            let mut worn = worn(law);
            let all = worn.len();
            worn.truncate(WORN_NAMED);
            LawNotes {
                label: law_label(&at(law)),
                found: found.and_then(|f| cite(record, f.work)),
                eponym: found
                    .and_then(|f| f.eponym)
                    .and_then(|e| scholar(record, e))
                    .map(|s| s.surname.clone()),
                worn_more: all - worn.len(),
                worn,
            }
        })
        .collect();
    let wearing = laws
        .iter()
        .zip(&history.sound_changes)
        .filter(|(l, _)| !l.worn.is_empty())
        .map(|(l, c)| LawLink {
            label: l.label.clone(),
            name: c.name.clone(),
        })
        .collect();
    let chronology = s.chronologies.iter().find(|c| c.branch == node.id);
    let tracer = Tracer::new(record, &parent.language, node, history);
    let arguments = chronology
        .iter()
        .flat_map(|c| &c.arguments)
        .filter_map(|&k| history.interactions.get(k))
        .enumerate()
        .map(|(i, x)| {
            let through: Vec<usize> = (x.earlier..=x.later).collect();
            let shown = x.lexemes.iter().filter(|w| shows(history, x, **w));
            let mut words = shown.map(|id| tracer.derive(*id, &through));
            ArgumentView {
                label: format!("ord:{}-{}", node.id, i + 1),
                earlier: x.earlier + 1,
                later: x.later + 1,
                kind: match x.kind {
                    InteractionKind::Feeds => "feeds",
                    InteractionKind::Bleeds => "bleeds",
                    InteractionKind::Counterfeeds => "counterfeeds",
                    InteractionKind::Counterbleeds => "counterbleeds",
                },
                word: words.find(|w| !w.steps.is_empty() && !w.gloss.is_empty()),
            }
        })
        .collect();
    BranchNotes {
        description: on(
            record,
            &Subject::Language {
                language: node.id.clone(),
            },
        ),
        loans: on(
            record,
            &Subject::Loans {
                borrower: node.id.clone(),
            },
        ),
        laws,
        arguments,
        open: chronology.map_or_else(Vec::new, |c| runs(&c.open)),
        wearing,
    }
}

#[cfg(test)]
mod tests {
    use super::runs;

    #[test]
    fn neighbours_without_an_order_make_runs() {
        assert_eq!(runs(&[1, 2, 5, 7, 8]), [(1, 3), (5, 6), (7, 9)]);
        assert!(runs(&[]).is_empty());
    }
}
