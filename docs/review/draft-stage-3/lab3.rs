//! Scratch measurements; not to be committed.
use std::collections::BTreeMap;
use std::ops::AddAssign;

use conlang_engine::history::form::{law_applied, units_of};
use conlang_engine::history::SplitOutcome;
use conlang_engine::phonology::rule::Rule;
use conlang_engine::phonology::segment::{Backness, Manner, Place, Segment};
use conlang_engine::record::{Language, LanguageNode};
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

#[path = "support/tally.rs"]
mod tally;
#[path = "../tests/support/threads.rs"]
mod threads;
use tally::Tally;

fn classes(l: &Language) -> Vec<&'static str> {
    let inv = &l.phonology.inventory;
    let mut out = Vec::new();
    let v = || inv.vowels.iter().filter_map(|s| s.vowel());
    if v().any(|v| v.rounded && v.backness == Backness::Front) { out.push("front rounded"); }
    if v().any(|v| !v.rounded && v.backness == Backness::Back && !l.phonology.inventory.vowels.is_empty() && format!("{:?}", v.height) != "Open" && format!("{:?}", v.height) != "NearOpen") { out.push("back unrounded"); }
    let c = || inv.consonants.iter().filter_map(|s| s.consonant());
    if c().any(|c| c.place == Place::Dental && c.manner == Manner::Fricative && !c.lateral && !c.is_sibilant()) { out.push("dental fricative"); }
    if c().any(|c| c.place == Place::Bilabial && c.manner == Manner::Fricative && !c.phonation.is_voiced()) { out.push("phi"); }
    if c().any(|c| c.place == Place::Bilabial && c.manner == Manner::Fricative && c.phonation.is_voiced()) { out.push("beta"); }
    if c().any(|c| c.place == Place::Velar && c.manner == Manner::Fricative && !c.phonation.is_voiced()) { out.push("x"); }
    if c().any(|c| c.place == Place::Velar && c.manner == Manner::Fricative && c.phonation.is_voiced()) { out.push("gamma"); }
    if c().any(|c| c.place == Place::Labiodental) { out.push("f or v"); }
    if c().any(|c| c.long) { out.push("long consonant"); }
    if v().any(|v| v.long) { out.push("long vowel"); }
    if v().any(|v| v.nasal) { out.push("nasal vowel"); }
    out
}

fn like(segs: &[Segment]) -> bool {
    segs.windows(2).any(|w| w[0] == w[1] && w[0].consonant().is_some())
}

fn walk(seed: u64, n: &LanguageNode, t: &mut Tally, notes: &mut Vec<String>) {
    let mut add = t.adder();
    let level = |n: &LanguageNode, root: bool| if root { "proto" } else if n.children.is_empty() { "leaf" } else { "mid" };
    let here = classes(&n.language);
    let lv = level(n, n.history.is_none());
    add("count", lv.to_owned());
    for c in &here { add(&format!("{lv}: has"), (*c).to_owned()); }
    {
        let roots = n.language.lexicon.lexemes.iter().filter(|x| x.built.is_none());
        let mut seqs = 0; let mut both = false;
        let long: Vec<Segment> = n.language.phonology.inventory.consonants.iter().copied().filter(|s| s.consonant().is_some_and(|c| c.long)).collect();
        for r in roots {
            let s = r.form.segments();
            if like(&s) { seqs += 1;
              for w in s.windows(2) { if w[0]==w[1] && let Some(c) = w[0].consonant() {
                let l = Segment::Consonant(conlang_engine::phonology::segment::Consonant { long: true, ..c });
                if long.contains(&l) { both = true; } } } }
        }
        add(&format!("{lv}: roots with C.C"), if seqs == 0 { "0".into() } else if seqs < 5 { "1-4".into() } else { "5+".to_owned() });
        if both { add(&format!("{lv}: both kinds"), "yes".into()); }
        let edge = n.language.lexicon.lexemes.iter().filter(|x| { let s = x.form.segments(); (0..s.len()).any(|i| s[i].consonant().is_some_and(|c| c.long) && !(i>0 && s[i-1].is_vowel() && s.get(i+1).is_some_and(|x| x.is_vowel()))) }).count();
        if edge > 0 { add(&format!("{lv}: long C not between vowels"), format!("{:03}+", edge/10*10)); }
        if n.language.phonology.prosody.stress.is_some() { add(&format!("{lv}: restressed"), format!("{:?}", n.history.as_ref().and_then(|h| h.restressed_by).is_some())); }
        if n.language.numerals.words.len() != n.language.numerals.words.values().map(|id| n.language.lexicon.get(*id).map(|l| l.form.to_string())).collect::<std::collections::BTreeSet<_>>().len() { add(&format!("{lv}: numbers alike"), "yes".into()); notes.push(format!("numbers alike {seed} {}", n.id)); }
    }
    for child in &n.children {
        let h = child.history.as_ref().expect("h");
        let span = h.start_bp - h.end_bp;
        let ne = span.div_ceil(h.epoch_years);
        for e in 1..=ne {
            let years = if e < ne { h.epoch_years } else { span - (ne - 1) * h.epoch_years };
            let k = h.sound_changes.iter().filter(|c| c.epoch == e).count();
            add("epochs of years", format!("{years}"));
            for _ in 0..k { add("laws in epochs of years", format!("{years}")); }
        }
        let was = classes(&n.language);
        let now = classes(&child.language);
        for c in &now { if !was.contains(c) { add("branch gained", (*c).to_owned()); } }
        for c in &was { if !now.contains(c) { add("branch lost", (*c).to_owned()); } }
        let stressed = n.language.phonology.prosody.stress.is_some();
        for c in &h.sound_changes {
            add("laws", c.name.clone());
            for c2 in &now { if !was.contains(c2) { add(&format!("laws of branch that gained {c2}"), c.name.clone()); } }
            if stressed { for a in &c.affected {
                if a.before.stress.is_some() && a.after.stress.is_none() { add("stressed vowel lost", c.name.clone()); }
                if a.before.stress.is_none() { add("changed without stress", c.name.clone()); }
            } }
            for a in &c.affected {
                if like(&a.after.segments()) && !like(&a.before.segments()) { add("made C.C", c.name.clone()); }
                if a.after.segments().iter().any(|s| s.consonant().is_some_and(|c| c.long)) && !a.before.segments().iter().any(|s| s.consonant().is_some_and(|c| c.long)) { add("made long C", c.name.clone()); }
            }
        }
        // Splits: is a phoneme predictable in the daughter?
        let lang = &child.language;
        let frame = lang.phonology.word_frame();
        let mut words: Vec<_> = lang.lexicon.lexemes.iter().map(|l| units_of(&l.form, 0)).collect();
        words.extend(lang.grammar.paradigms.iter().flat_map(|p| &p.cells).flat_map(|c| &c.words).map(|w| units_of(w, 0)));
        let changes: Vec<(&str, Vec<Rule>, _)> = h.inherited.iter().map(|i| (i.name.as_str(), vec![i.rule.clone()], Some(&i.split))).chain(h.sound_changes.iter().map(|c| (c.name.as_str(), c.rules.clone(), c.split.as_ref()))).collect();
        for (name, rules, split) in changes {
            let Some(s) = split else { continue };
            add("splits", match s.outcome { SplitOutcome::Allophonic => "allophonic", SplitOutcome::Phonemic{..} => "phonemic", SplitOutcome::Lost{..} => "lost" }.to_owned());
            if !matches!(s.outcome, SplitOutcome::Phonemic{..}) { continue; }
            for p in &s.sounds {
                if s.lost.iter().any(|l| l.sound == p.to) { continue; }
                add("phonemic pairs", "all".into());
                let source = words.iter().flatten().any(|u| u.seg == p.from);
                let fits = words.iter().all(|w| {
                    let mut r = w.clone();
                    for u in &mut r { if u.seg == p.to { u.seg = p.from; } }
                    let mut after = law_applied(&rules, &r, frame, true).unwrap_or_else(|| r.clone());
                    // Only this pair is judged.
                    if after.len() == r.len() { for (a, b) in after.iter_mut().zip(&r) { if !(b.seg == p.from && a.seg == p.to) { a.seg = b.seg; } } }
                    after.len() == w.len() && after.iter().zip(w).all(|(a, b)| a.seg == b.seg)
                });
                if fits && source { add("phonemic pairs", "but predictable".into()); if notes.len() < 60 { notes.push(format!("predictable {seed} {} {name}: {}>{}", child.id, p.from, p.to)); } }
            }
        }
        walk_child(seed, child, &mut add);
    }
    drop(add);
    for child in &n.children { walk(seed, child, t, notes); }
}

fn walk_child(_: u64, _: &LanguageNode, _: &mut impl FnMut(&str, String)) {}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(100);
    let first: u64 = std::env::args().nth(2).and_then(|a| a.parse().ok()).unwrap_or(0);
    let cat = Catalogue::load_default().expect("data");
    let seeds: Vec<u64> = (first..first + n).collect();
    let all = threads::side_by_side(&seeds, |s| {
        let r: FamilyRecord = generate(Seed(*s), &cat);
        let mut t = Tally::default();
        let mut notes = Vec::new();
        walk(*s, &r.root, &mut t, &mut notes);
        (t, notes)
    });
    let mut sum = Tally::default();
    let mut notes = Vec::new();
    for (t, x) in all { sum.add_assign(t); notes.extend(x); }
    for (h, v) in &sum.0 {
        let mut v: Vec<_> = v.iter().collect();
        if v.len() > 12 { v.sort_by_key(|(_, n)| std::cmp::Reverse(**n)); }
        let total: u64 = v.iter().map(|(_, n)| **n).sum();
        println!("{h} [{total}]: {}", v.iter().take(130).map(|(k, n)| format!("{k}: {n}")).collect::<Vec<_>>().join(", "));
    }
    for x in notes.iter().take(80) { println!("{x}"); }
    let _: BTreeMap<u8, u8> = BTreeMap::new();
}
