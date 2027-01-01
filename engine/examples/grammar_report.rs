//! How fast grammars change: counts, over many families, the grammatical
//! events per thousand years of branch, and compares the proto-languages
//! with their living descendants. For tuning `data/grammar_change.toml`.
//! `cargo run --release -p conlang-engine --example grammar_report -- 200`

use std::collections::BTreeSet;
use std::ops::AddAssign;

use conlang_engine::grammar::Lever;
use conlang_engine::history::GrammarEvent;
use conlang_engine::record::{Language, LanguageNode};
use conlang_engine::{Catalogue, Seed, generate};

#[path = "support/tally.rs"]
mod tally;
#[path = "../tests/support/threads.rs"]
mod threads;

use tally::Tally;
use threads::side_by_side;

/// The headings of the tally: what happened on the branches, and the traits
/// of the proto-languages and of the living ones.
const EVENTS: &str = "events";
const PROTO: &str = "proto";
const LIVING: &str = "living";

/// What one family gives, or many.
#[derive(Default)]
struct Report {
    years: u64,
    branches: u64,
    /// How many living languages there are.
    living: u64,
    tally: Tally,
}

impl AddAssign for Report {
    fn add_assign(&mut self, other: Self) {
        self.years += other.years;
        self.branches += other.branches;
        self.living += other.living;
        self.tally += other.tally;
    }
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
        GrammarEvent::HarmonyArose { .. } => "harmony arose".into(),
        GrammarEvent::HarmonyLost { .. } => "harmony lost".into(),
        GrammarEvent::AffixesLevelled { .. } => "affixes levelled".into(),
        GrammarEvent::StemChanged { .. } => "stem change".into(),
        GrammarEvent::SuppletionArose { .. } => "suppletion".into(),
        GrammarEvent::SuppletionLost { .. } => "suppletion lost".into(),
        GrammarEvent::ClassEmptied { .. } => "class emptied".into(),
        GrammarEvent::PatternChanged { construction, .. } => format!("pattern: {construction:?}"),
        GrammarEvent::LinkerChanged { linker, .. } => format!("linker: {linker:?}"),
        GrammarEvent::ReflexiveChanged { .. } => "reflexive".into(),
        GrammarEvent::DegreeWordChanged { .. } => "degree word".into(),
        GrammarEvent::CopulaChanged { .. } => "copula".into(),
        GrammarEvent::ClassifierArose { .. } => "classifier arose".into(),
        GrammarEvent::ClassifierLost { .. } => "classifier lost".into(),
        GrammarEvent::ClassifierUseGained { usage } => format!("classifier used: {usage:?}"),
        GrammarEvent::ClassifierUseLost { usage } => format!("classifier not used: {usage:?}"),
        GrammarEvent::InclusiveArose { .. } => "inclusive 'we' arose".to_owned(),
        GrammarEvent::InclusiveLost { .. } => "inclusive 'we' lost".to_owned(),
        GrammarEvent::AgreementNumberLost { number } => format!("agreement lost {number}"),
        GrammarEvent::PronounsShowGender { .. } => "pronouns show gender".to_owned(),
        GrammarEvent::RangeChanged { category, .. } => format!("range changed: {category:?}"),
        GrammarEvent::ValueShifted { from, to, .. } => format!("value shifted: {from} > {to}"),
        GrammarEvent::NegationDoubled { .. } => "negation doubled".into(),
        GrammarEvent::NegatorDropped => "older negator dropped".into(),
        GrammarEvent::AuxiliaryArose { .. } => "auxiliary arose".into(),
        GrammarEvent::AuxiliaryLost { .. } => "auxiliary lost".into(),
    }
}

fn traits(l: &Language, heading: &str, tally: &mut Tally) {
    let mut count = tally.adder();
    let mut add = |k: String| count(heading, k);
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

fn report(root: &LanguageNode) -> Report {
    let mut r = Report::default();
    traits(&root.language, PROTO, &mut r.tally);
    for node in root.nodes() {
        if let Some(h) = &node.history {
            r.branches += 1;
            r.years += u64::from(h.start_bp - h.end_bp);
            let mut add = r.tally.adder();
            for c in &h.grammar_changes {
                add(EVENTS, event_name(&c.event));
            }
        }
        if node.children.is_empty() && node.date_bp == 0 {
            r.living += 1;
            traits(&node.language, LIVING, &mut r.tally);
        }
    }
    r
}

fn main() {
    let arg = std::env::args().nth(1).and_then(|s| s.parse().ok());
    let n: u64 = arg.unwrap_or(200);
    let cat = Catalogue::load_default().expect("data loads");
    let seeds: Vec<u64> = (0..n).collect();
    let mut total = Report::default();
    for r in side_by_side(&seeds, |s| report(&generate(Seed(*s), &cat).root)) {
        total += r;
    }
    println!(
        "{n} families, {} branches, {} years of change",
        total.branches, total.years
    );
    let mut counts = total.tally.0;
    let mut take = |heading: &str| counts.remove(heading).unwrap_or_default();
    println!("\nevents per 1,000 years of branch");
    for (k, v) in take(EVENTS) {
        let milli = v * 1_000_000 / total.years.max(1);
        println!("  {k:36} {}.{:03}  ({v})", milli / 1000, milli % 1000);
    }
    println!("\nshare of languages: proto, living");
    let (proto, living) = (take(PROTO), take(LIVING));
    let keys: BTreeSet<&String> = proto.keys().chain(living.keys()).collect();
    for k in keys {
        let share = |n: Option<&u64>, of: u64| n.unwrap_or(&0) * 100 / of.max(1);
        println!(
            "  {k:36} {:3}% {:3}%",
            share(proto.get(k), n),
            share(living.get(k), total.living)
        );
    }
}
