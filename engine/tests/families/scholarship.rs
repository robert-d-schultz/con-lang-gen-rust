//! The author, the literature and the reconstruction check, over many
//! seeds: whatever a scholar says of the family must be so.

use std::collections::BTreeSet;

use conlang_engine::family::Node;
use conlang_engine::history::SoundChange;
use conlang_engine::reconstruction;
use conlang_engine::record::LanguageNode;
use conlang_engine::scholarship::{
    LawRef, Objection, RomanizationHistory, ScholarId, Subject, Work, shows,
};
use conlang_engine::{Catalogue, FamilyRecord};

use crate::records::few;
use crate::{catalogue, for_each_record, records};

const SEEDS: u64 = 40;

fn law<'a>(record: &'a FamilyRecord, at: &LawRef) -> &'a SoundChange {
    let node = record.root.find(&at.branch).expect("the branch exists");
    let history = node.history.as_ref().expect("a branch has a history");
    &history.sound_changes[at.law - 1]
}

/// The branches from the root down to a language, without the root.
fn lineage<'a>(node: &'a LanguageNode, id: &str) -> Vec<&'a LanguageNode> {
    let below = node.children.iter().find(|c| c.find(id).is_some());
    below.map_or_else(Vec::new, |c| {
        let mut out = vec![c];
        out.extend(lineage(c, id));
        out
    })
}

fn literature(seed: u64, cat: &Catalogue, r: &FamilyRecord) {
    let s = &r.scholarship;
    let limits = &cat.scholarship.works;
    let n = s.works.len();
    assert!((limits.min..=limits.max).contains(&n), "seed {seed}: {n}");
    // Only the earlier romanization is older than the study of the family.
    let mut on_family = s.works.iter().map(|w| &w.subject);
    let first = on_family.find(|x| **x != Subject::EarlierRomanization);
    assert_eq!(first, Some(&Subject::Family), "seed {seed}");
    assert!(s.works.is_sorted_by_key(|w| w.year), "seed {seed}");
    let mut citations: BTreeSet<(&[ScholarId], u32)> = BTreeSet::new();
    for w in &s.works {
        assert!(w.year < s.year, "seed {seed}: {}", w.title);
        assert!((1..=2).contains(&w.authors.len()), "seed {seed}");
        assert!(w.authors.iter().all(|a| a.0 < s.scholars.len()));
        assert!(citations.insert((&w.authors, w.year)), "seed {seed}");
        assert!(!w.title.contains(['{', '}']), "seed {seed}: {}", w.title);
    }
    let surnames: BTreeSet<&str> = s.scholars.iter().map(|p| p.surname.as_str()).collect();
    assert_eq!(surnames.len(), s.scholars.len(), "seed {seed}");
    // Nobody publishes for longer than a career.
    for i in 0..s.scholars.len() {
        let own: Vec<&Work> = s
            .works
            .iter()
            .filter(|w| w.authors.contains(&ScholarId(i)))
            .collect();
        if let (Some(first), Some(last)) = (own.first(), own.last()) {
            let span = last.year - first.year;
            assert!(span <= cat.scholarship.people.career_years, "seed {seed}");
        }
    }
    assert!(!s.thanks.contains(&s.author), "seed {seed}");
}

fn findings(seed: u64, r: &FamilyRecord) {
    let s = &r.scholarship;
    let mut found = BTreeSet::new();
    let mut names = BTreeSet::new();
    for f in &s.findings {
        law(r, &f.law);
        assert!(found.insert(&f.law), "seed {seed}: found twice");
        let work = &s.works[f.work.0];
        let about = match &work.subject {
            Subject::Laws { branch } => branch,
            Subject::Language { language } => language,
            other => panic!("seed {seed}: a law found in a work on {other:?}"),
        };
        assert_eq!(*about, f.law.branch, "seed {seed}");
        if let Some(e) = f.eponym {
            assert!(work.authors.contains(&e), "seed {seed}");
            assert!(names.insert(e), "seed {seed}: two laws of one name");
        }
    }
    for (i, w) in s.works.iter().enumerate() {
        if matches!(w.subject, Subject::Laws { .. }) {
            let any = s.findings.iter().any(|f| f.work.0 == i);
            assert!(any, "seed {seed}: {} finds nothing", w.title);
        }
    }
}

fn disputes(seed: u64, r: &FamilyRecord) {
    let s = &r.scholarship;
    for d in &s.disputes {
        let (up_a, up_b) = (lineage(&r.root, &d.a), lineage(&r.root, &d.b));
        let common = up_a.iter().zip(&up_b);
        let common = common.take_while(|(x, y)| x.id == y.id).count();
        let (up_a, up_b) = (&up_a[common..], &up_b[common..]);
        assert!(!up_a.is_empty() && !up_b.is_empty(), "seed {seed}: kin");
        assert!(d.shared.len() >= 2, "seed {seed}");
        for x in &d.shared {
            assert_eq!((&x.in_a.branch, &x.in_b.branch), (&d.a, &d.b));
            assert_eq!(law(r, &x.in_a).name, x.name, "seed {seed}");
            assert_eq!(law(r, &x.in_b).name, x.name, "seed {seed}");
        }
        assert!(!d.objections.is_empty(), "seed {seed}");
        for o in &d.objections {
            match o {
                Objection::CloserKin {
                    language,
                    ancestor,
                    laws,
                } => {
                    let (own, other) = if *language == d.a {
                        (up_a, up_b)
                    } else {
                        (up_b, up_a)
                    };
                    let above = &own[..own.len() - 1];
                    assert_eq!(above.last().map(|n| &n.id), Some(ancestor));
                    assert!(!laws.is_empty());
                    for l in laws {
                        assert!(above.iter().any(|n| n.id == l.branch), "seed {seed}");
                        let had = other
                            .iter()
                            .flat_map(|n| &n.history)
                            .flat_map(|h| &h.sound_changes)
                            .any(|c| c.name == law(r, l).name);
                        assert!(!had, "seed {seed}: {} is shared", law(r, l).name);
                    }
                }
                Objection::OppositeOrders { first, second } => {
                    let (x, y) = (&d.shared[*first], &d.shared[*second]);
                    assert!(x.in_a.law < y.in_a.law, "seed {seed}");
                    assert!(x.in_b.law > y.in_b.law, "seed {seed}");
                }
                Objection::ApartInTime { shared, years } => {
                    let x = &d.shared[*shared];
                    let apart = law(r, &x.in_a).date_bp.abs_diff(law(r, &x.in_b).date_bp);
                    assert_eq!(apart, *years, "seed {seed}");
                }
            }
        }
        let (claim, reply) = (&s.works[d.claim.0], &s.works[d.reply.0]);
        assert!(claim.year < reply.year, "seed {seed}");
        let same = claim.authors.iter().any(|a| reply.authors.contains(a));
        assert!(!same, "seed {seed}: answered their own claim");
        assert!(!claim.authors.contains(&s.author), "seed {seed}");
    }
}

/// Everything that follows from pairs of laws, each before the other.
fn closure(n: usize, pairs: impl Iterator<Item = (usize, usize)>) -> BTreeSet<(usize, usize)> {
    let mut out: BTreeSet<(usize, usize)> = pairs.collect();
    for k in 0..n {
        for i in 0..n {
            for j in 0..n {
                if out.contains(&(i, k)) && out.contains(&(k, j)) {
                    out.insert((i, j));
                }
            }
        }
    }
    out
}

fn chronologies(seed: u64, r: &FamilyRecord) {
    let branches = r.root.nodes().len() - 1;
    assert_eq!(r.scholarship.chronologies.len(), branches, "seed {seed}");
    for c in &r.scholarship.chronologies {
        let node = r.root.find(&c.branch).expect("the branch exists");
        let h = node.history.as_ref().expect("a history");
        let n = h.sound_changes.len();
        let pair = |k: &usize| (h.interactions[*k].earlier, h.interactions[*k].later);
        let argued = closure(n, c.arguments.iter().map(pair));
        // They come to all that some word shows.
        let shown = |k: &usize| {
            let x = &h.interactions[*k];
            x.lexemes.iter().any(|&w| shows(h, x, w))
        };
        let all: Vec<usize> = (0..h.interactions.len()).collect();
        let by_words = all.iter().filter(|k| shown(k)).map(pair);
        assert_eq!(argued, closure(n, by_words), "seed {seed}");
        // Nothing lies between neighbours, so there every interaction counts.
        for (i, j) in all.iter().map(pair).filter(|(i, j)| i + 1 == *j) {
            assert!(argued.contains(&(i, j)), "seed {seed}");
        }
        // No argument could be left out.
        for k in &c.arguments {
            let others = c.arguments.iter().filter(|o| *o != k).map(pair);
            assert!(!closure(n, others).contains(&pair(k)), "seed {seed}");
        }
        let open: Vec<usize> = (1..n).filter(|&i| !argued.contains(&(i - 1, i))).collect();
        assert_eq!(c.open, open, "seed {seed}");
    }
}

fn worn_affixes(seed: u64, r: &FamilyRecord) {
    for w in &r.scholarship.wear {
        law(r, &w.law);
        assert_ne!(w.before, w.after, "seed {seed}");
        // The laws lead to the form the affix has in the daughter.
        let node = r.root.find(&w.law.branch).expect("the branch exists");
        let last = r.scholarship.wear.iter().rfind(|x| {
            (&x.law.branch, &x.gloss, x.placement) == (&w.law.branch, &w.gloss, w.placement)
        });
        let last = last.expect("itself at least");
        let h = node.history.as_ref().expect("a history");
        let form = h.phonemic(&last.after.0);
        let mut now = node.language.grammar.morphology.exponents.iter();
        let same = now.any(|e| e.gloss() == w.gloss && e.form.0 == form);
        assert!(same, "seed {seed} {}: {}", w.law.branch, w.gloss);
    }
}

/// Empties the lexicon of every language that is not attested.
fn forget_ancestors(node: &mut Node) {
    if !node.children.is_empty() {
        node.language.lexicon.lexemes.clear();
    }
    node.children.iter_mut().for_each(forget_ancestors);
}

fn reconstructed(seed: u64, cat: &Catalogue, r: &FamilyRecord) {
    let c = &r.reconstruction;
    assert!(c.right <= c.segments, "seed {seed}");
    assert!(c.exact as usize <= c.words.len(), "seed {seed}");
    assert!(c.phonemes_found <= c.phonemes, "seed {seed}");
    assert!(!c.words.is_empty(), "seed {seed}");
    // The method does not peep: without the words of the proto-language and
    // the other ancestors it finds the same.
    let mut root = r.root.clone().map(&mut |_, l| l.grown());
    forget_ancestors(&mut root);
    let data = &cat.scholarship.reconstruction;
    let blind = reconstruction::check(data, &cat.sound_changes, &root, &r.analysis);
    assert_eq!(blind.words, c.words, "seed {seed}");
    assert_eq!(blind.exact, 0, "seed {seed}: nothing to compare with");
}

#[test]
fn what_scholars_say_is_so() {
    let cat = catalogue();
    for_each_record(0..few(SEEDS), |seed, r| {
        literature(seed, cat, r);
        findings(seed, r);
        disputes(seed, r);
        chronologies(seed, r);
        worn_affixes(seed, r);
        romanization(seed, r);
        reconstructed(seed, cat, r);
    });
}

/// The works on the romanization are what its history says, and the words
/// held against the earlier one are different words that it writes alike.
fn romanization(seed: u64, r: &FamilyRecord) {
    let s = &r.scholarship;
    let history = &s.romanization;
    let on = |subject| s.works.iter().filter(|w| w.subject == subject).count();
    let earlier = usize::from(history.earlier().is_some());
    assert_eq!(on(Subject::EarlierRomanization), earlier, "seed {seed}");
    let modern = usize::from(history.work().is_some());
    assert_eq!(on(Subject::Romanization), modern, "seed {seed}");
    if let Some(w) = history.work() {
        assert_eq!(s.works[w.0].subject, Subject::Romanization, "seed {seed}");
        assert!(!s.works[w.0].authors.contains(&s.author), "seed {seed}");
    }
    let Some(e) = history.earlier() else { return };
    assert_eq!(s.works[e.work.0].subject, Subject::EarlierRomanization);
    assert!(!e.confusions.is_empty(), "seed {seed}");
    for c in &e.confusions {
        let nodes = r.root.nodes();
        let l = &nodes
            .iter()
            .find(|n| n.id == c.language)
            .expect("a known language")
            .language;
        let old = e.scheme.orthography(l.phonology.inventory.all(), false);
        let [a, b] = c
            .words
            .map(|w| &l.lexicon.get(w).expect("a known word").form);
        assert_eq!(old.spell(a), c.spelling, "seed {seed}");
        assert_eq!(old.spell(b), c.spelling, "seed {seed}");
        assert_ne!(l.orthography.spell(a), l.orthography.spell(b));
    }
}

/// Every kind of claim occurs somewhere, so that the checks above check it.
#[test]
fn every_kind_of_claim_occurs() {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    for r in records(12) {
        let s = &r.scholarship;
        for o in s.disputes.iter().flat_map(|d| &d.objections) {
            seen.insert(match o {
                Objection::CloserKin { .. } => "kin",
                Objection::OppositeOrders { .. } => "order",
                Objection::ApartInTime { .. } => "time",
            });
        }
        if s.findings.iter().any(|f| f.eponym.is_some()) {
            seen.insert("eponym");
        }
        seen.insert(match s.romanization {
            RomanizationHistory::Standard { .. } => "standard",
            RomanizationHistory::Revised { .. } => "revised",
            RomanizationHistory::Proposed { .. } => "proposed",
        });
        if !s.wear.is_empty() {
            seen.insert("wear");
        }
    }
    assert_eq!(seen.len(), 8, "{seen:?}");
}
