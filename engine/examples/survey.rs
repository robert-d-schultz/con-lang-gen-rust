//! Typological survey over many seeds: prints how often each parameter
//! value comes out, in the proto-languages and in the living languages, to
//! compare against the weights in `data/`.
//! `cargo run -p conlang-engine --example survey -- 300`

use std::collections::BTreeMap;

use conlang_engine::phonology::segment::is_geminate;
use conlang_engine::record::Language;
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

/// Parameter, then value, then how many languages have it.
type Tally = BTreeMap<String, BTreeMap<String, u64>>;

fn measure(l: &Language, tally: &mut Tally) {
    let mut add =
        |k: &str, v: String| *tally.entry(k.to_owned()).or_default().entry(v).or_default() += 1;
    let p = &l.phonology;
    add("stress", format!("{:?}", p.prosody.stress));
    let rhythm = p.prosody.secondary.map(|r| r.from);
    add("secondary stress", format!("{rhythm:?}"));
    let kinds = l.alternations.len();
    add("alternations", format!("{kinds:02}"));
    let alternates = l
        .grammar
        .morphology
        .exponents
        .iter()
        .any(|e| e.alternant.is_some());
    let harmony = match (&p.harmony, alternates) {
        (Some(h), _) => format!("{:?}", h.feature),
        (None, true) => "frozen".to_owned(),
        (None, false) => "none".to_owned(),
    };
    add("harmony", harmony);
    add("tone", format!("{:?}", p.prosody.tone_system));
    if !p.prosody.tones.is_empty() {
        add("tone rules", format!("{}", p.prosody.tone_rules.len()));
        for r in &p.prosody.tone_rules {
            add("tone rule", r.rule.to_string());
        }
    }
    add("syllables", format!("{:?}", p.phonotactics.complexity));
    add(
        "consonants",
        format!("{:02}", p.inventory.consonants.len() / 3 * 3),
    );
    add("vowels", format!("{:02}", p.inventory.vowels.len()));
    add("order", format!("{:?}", l.grammar.syntax.order()));
    add("morph type", format!("{:?}", l.grammar.morphology.kind));
    add("allophony rules", format!("{:02}", p.allophony.len()));
    add("colour stage", l.lexicon.colour_stage.clone());
    add("lexemes", format!("{:03}", l.lexicon.lexemes.len() / 5 * 5));
    let syllables: usize = l.lexicon.lexemes.iter().map(|x| x.form.len()).sum();
    let mean = syllables * 10 / l.lexicon.lexemes.len().max(1);
    add("mean syllables x10", format!("{mean}"));
    let geminates = p.inventory.consonants.iter().filter(|s| is_geminate(**s));
    add("geminates", format!("{:02}", geminates.count()));
    let pairs = &p.statistics.pairs;
    let exact = pairs.iter().filter(|x| x.exact).count();
    add(
        "exact minimal pairs %",
        format!("{:03}", exact * 100 / pairs.len().max(1) / 10 * 10),
    );
}

/// How many seeds are listed for a feature.
const SHOWN: usize = 12;

/// The rarer features a proto-language has.
fn features(l: &Language) -> Vec<&'static str> {
    let p = &l.phonology;
    let mut out = Vec::new();
    if p.inventory.consonants.iter().any(|s| is_geminate(*s)) {
        out.push("geminates");
    }
    if p.harmony.is_some() {
        out.push("harmony");
    }
    if p.prosody.secondary.is_some() {
        out.push("secondary stress");
    }
    if !p.prosody.tone_rules.is_empty() {
        out.push("tone rules");
    }
    out
}

/// The book: its literature, and how far the comparative method gets.
fn measure_book(r: &FamilyRecord, tally: &mut Tally) {
    let mut add =
        |k: &str, v: String| *tally.entry(k.to_owned()).or_default().entry(v).or_default() += 1;
    let percent = |n: usize, of: usize| format!("{:02}", 100 * n / of.max(1) / 10 * 10);
    let (s, c) = (&r.scholarship, &r.reconstruction);
    add("works", format!("{:02}", s.works.len() / 3 * 3));
    add(
        "laws with finders",
        format!("{:02}", s.findings.len() / 3 * 3),
    );
    add("disputes", format!("{}", s.disputes.len()));
    for d in &s.disputes {
        add("laws shared by accident", format!("{}", d.shared.len()));
    }
    add(
        "sounds recovered %",
        percent(c.right as usize, c.segments as usize),
    );
    add(
        "words recovered %",
        percent(c.exact as usize, c.words.len()),
    );
    add(
        "words reconstructed %",
        percent(c.words.len(), c.proto_words as usize),
    );
}

fn main() {
    let n: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    let cat = Catalogue::load_default().expect("data loads");
    let (mut proto, mut living, mut book) = (Tally::new(), Tally::new(), Tally::new());
    let mut shown: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for seed in 0..n {
        let r = generate(Seed(seed), &cat);
        for feature in features(&r.root.language) {
            let seeds = shown.entry(feature).or_default();
            if seeds.len() < SHOWN {
                seeds.push(seed);
            }
        }
        measure(&r.root.language, &mut proto);
        for node in r.root.nodes() {
            if node.children.is_empty() && node.id != r.root.id {
                measure(&node.language, &mut living);
            }
        }
        measure_book(&r, &mut book);
    }
    println!("== seeds to look at");
    for (feature, seeds) in &shown {
        let seeds: Vec<String> = seeds.iter().map(ToString::to_string).collect();
        println!("{feature:22} {}", seeds.join(" "));
    }
    for (title, tally) in [
        ("proto-languages", proto),
        ("leaf languages", living),
        ("the book", book),
    ] {
        println!("== {title}");
        for (k, m) in tally {
            let total: u64 = m.values().sum();
            let parts: Vec<String> = m
                .iter()
                .map(|(v, c)| format!("{v}: {}%", c * 100 / total))
                .collect();
            println!("{k:22} {}", parts.join(", "));
        }
    }
}
