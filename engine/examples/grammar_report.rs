//! How fast grammars change: counts, over many families, the grammatical
//! events per thousand years of branch, and compares the proto-languages
//! with their living descendants. For tuning `data/grammar_change.toml`.
//! `cargo run --release -p conlang-engine --example grammar_report -- 200`

use std::collections::BTreeMap;

use conlang_engine::grammar::Lever;
use conlang_engine::history::GrammarEvent;
use conlang_engine::record::{Language, LanguageNode};
use conlang_engine::{Catalogue, Seed, generate};

type Tally = BTreeMap<String, u64>;

#[derive(Default)]
struct Report {
    years: u64,
    branches: u64,
    events: Tally,
    /// Traits of the proto-languages, and of the living ones.
    proto: Tally,
    living: Tally,
    /// How many of each.
    languages: [u64; 2],
}

fn event_name(e: &GrammarEvent) -> String {
    match e {
        GrammarEvent::RivalArose { .. } => "rival arose".into(),
        GrammarEvent::RivalSpread { .. } => "rival spread".into(),
        GrammarEvent::RivalFaded { .. } => "rival faded".into(),
        GrammarEvent::RivalSettled { .. } => "rival settled".into(),
        GrammarEvent::RivalWon {
            orders: Some((a, b)),
            ..
        } => format!("won: {} > {}", a.label(), b.label()),
        GrammarEvent::RivalWon { lever, .. } => format!("won: {lever:?}"),
        GrammarEvent::RelicLost { .. } => "relic lost".into(),
        GrammarEvent::ValuesMerged { category, .. } => format!("values merged: {category:?}"),
        GrammarEvent::CategoryLost { category } => format!("category lost: {category:?}"),
        GrammarEvent::Grammaticalized { category, .. } => format!("grammaticalized: {category:?}"),
        GrammarEvent::Bound { category } => format!("bound: {category:?}"),
        GrammarEvent::Levelled { .. } => "levelled".into(),
        GrammarEvent::QuestionParticle { .. } => "question particle".into(),
        GrammarEvent::HarmonyLost { .. } => "harmony lost".into(),
        GrammarEvent::AffixesLevelled { .. } => "affixes levelled".into(),
        GrammarEvent::StemChanged { .. } => "stem change".into(),
        GrammarEvent::SuppletionArose { .. } => "suppletion".into(),
        GrammarEvent::SuppletionLost { .. } => "suppletion lost".into(),
        GrammarEvent::ClassEmptied { .. } => "class emptied".into(),
        GrammarEvent::PatternChanged { construction, .. } => format!("pattern: {construction:?}"),
        GrammarEvent::LinkerChanged { linker, .. } => format!("linker: {linker:?}"),
        GrammarEvent::ClassifierArose { .. } => "classifier arose".into(),
        GrammarEvent::ClassifierLost { .. } => "classifier lost".into(),
        GrammarEvent::ClassifierUseGained { usage } => format!("classifier used: {usage:?}"),
        GrammarEvent::ClassifierUseLost { usage } => format!("classifier not used: {usage:?}"),
        GrammarEvent::RangeChanged { category, .. } => format!("range changed: {category:?}"),
        GrammarEvent::AuxiliaryArose { .. } => "auxiliary arose".into(),
        GrammarEvent::AuxiliaryLost { .. } => "auxiliary lost".into(),
    }
}

fn traits(l: &Language, out: &mut Tally) {
    let mut add = |k: String| *out.entry(k).or_default() += 1;
    let g = &l.grammar;
    let ov = g.syntax.order().is_ov();
    add(format!("order {}", g.syntax.order().label()));
    add(format!("type {:?}", g.morphology.kind));
    add(format!("stress {:?}", l.phonology.prosody.stress));
    add(format!("alignment {:?}", g.syntax.alignment));
    for c in &g.morphology.categories {
        add(format!("has {:?}", c.category));
    }
    if g.syntax.is(Lever::Postpositions) == ov {
        add("harmonic adpositions".into());
    }
    if g.syntax.is(Lever::ProDrop) {
        add("pro-drop".into());
    }
    let settings = g.syntax.levers().values();
    if settings.clone().any(|s| s.rival.is_some()) {
        add("a rival setting".into());
    }
    if settings.clone().any(|s| !s.exceptions.is_empty()) {
        add("an exception".into());
    }
}

fn walk(node: &LanguageNode, r: &mut Report) {
    if let Some(h) = &node.history {
        r.branches += 1;
        r.years += u64::from(h.start_bp - h.end_bp);
        for c in &h.grammar_changes {
            *r.events.entry(event_name(&c.event)).or_default() += 1;
        }
    }
    if node.children.is_empty() && node.date_bp == 0 {
        r.languages[1] += 1;
        traits(&node.language, &mut r.living);
    }
    for c in &node.children {
        walk(c, r);
    }
}

fn main() {
    let arg = std::env::args().nth(1).and_then(|s| s.parse().ok());
    let n: u64 = arg.unwrap_or(200);
    let cat = Catalogue::load_default().expect("data loads");
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut total = Report::default();
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..threads)
            .map(|t| {
                let cat = &cat;
                scope.spawn(move || {
                    let mut r = Report::default();
                    for seed in (0..n).skip(t).step_by(threads) {
                        let record = generate(Seed(seed), cat);
                        r.languages[0] += 1;
                        traits(&record.root.language, &mut r.proto);
                        walk(&record.root, &mut r);
                    }
                    r
                })
            })
            .collect();
        for p in parts {
            let p = p.join().expect("generation does not panic");
            total.years += p.years;
            total.branches += p.branches;
            total.languages[0] += p.languages[0];
            total.languages[1] += p.languages[1];
            for (into, from) in [
                (&mut total.events, p.events),
                (&mut total.proto, p.proto),
                (&mut total.living, p.living),
            ] {
                for (k, v) in from {
                    *into.entry(k).or_default() += v;
                }
            }
        }
    });
    println!(
        "{n} families, {} branches, {} years of change",
        total.branches, total.years
    );
    println!("\nevents per 1,000 years of branch");
    for (k, v) in &total.events {
        let milli = v * 1_000_000 / total.years.max(1);
        println!("  {k:36} {}.{:03}  ({v})", milli / 1000, milli % 1000);
    }
    println!("\nshare of languages: proto, living");
    let mut keys: Vec<&String> = total.proto.keys().chain(total.living.keys()).collect();
    keys.sort();
    keys.dedup();
    for k in keys {
        let share = |t: &Tally, of: u64| t.get(k).unwrap_or(&0) * 100 / of.max(1);
        println!(
            "  {k:36} {:3}% {:3}%",
            share(&total.proto, total.languages[0]),
            share(&total.living, total.languages[1])
        );
    }
}
