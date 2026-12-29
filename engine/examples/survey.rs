//! Typological survey over many seeds: prints how often each parameter
//! value comes out, in the proto-languages and in the living languages, to
//! compare against the weights in `data/`.
//! `cargo run -p conlang-engine --example survey -- 300`

use std::collections::BTreeMap;

use conlang_engine::grammar::construction::Linker;
use conlang_engine::grammar::functions::ModalRange;
use conlang_engine::grammar::terms::{Category, Host};
use conlang_engine::grammar::{Lever, Process};
use conlang_engine::history::{
    ChangeKind, FormationChange, GrammarEvent, History, ProsodyChange, Successor, possible_laws,
};
use conlang_engine::phonology::segment::is_geminate;
use conlang_engine::record::Language;
use conlang_engine::writing::{Change, NumberSystem};
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

/// Parameter, then value, then how many languages have it.
type Tally = BTreeMap<String, BTreeMap<String, u64>>;

fn measure(cat: &Catalogue, l: &Language, tally: &mut Tally) {
    let mut add =
        |k: &str, v: String| *tally.entry(k.to_owned()).or_default().entry(v).or_default() += 1;
    measure_inflection(l, &mut add);
    measure_constructions(l, &mut add);
    let third = l.lexicon.for_concept(&cat.grammar.distance.third.0);
    let degrees = if third.is_some() { "three" } else { "two" };
    add("degrees of distance", degrees.to_owned());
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
    let tones: Vec<&str> = p.prosody.tones.iter().map(|t| t.label()).collect();
    add("tones", tones.join(" "));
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
    for (part, name) in &l.lexicon.kinship {
        add(&format!("kin terms: {part:?}"), name.clone());
    }
    add("affixes", format!("{}", l.formation.affixes.len()));
    let built = l.lexicon.lexemes.iter().filter(|x| x.built.is_some());
    add("built words", format!("{:03}", built.count() / 10 * 10));
    add(
        "hidden built words",
        format!("{:03}", l.formation.obscured.len() / 10 * 10),
    );
    add("numerals", format!("{:?}", l.numerals.system));
    add("counts to", format!("{:04}", l.numerals.limit));
    add("fused numbers", format!("{:02}", l.numerals.fused.len()));
    add("lexemes", format!("{:03}", l.lexicon.lexemes.len() / 5 * 5));
    let syllables: usize = l.lexicon.lexemes.iter().map(|x| x.form.len()).sum();
    let mean = syllables * 10 / l.lexicon.lexemes.len().max(1);
    add("mean syllables x10", format!("{mean}"));
    let geminates = p.inventory.consonants.iter().filter(|s| is_geminate(**s));
    add("geminates", format!("{:02}", geminates.count()));
    add(
        "possible laws",
        format!("{:02}", possible_laws(cat, l) / 5 * 5),
    );
    let pairs = &p.statistics.pairs;
    let exact = pairs.iter().filter(|x| x.exact).count();
    add(
        "exact minimal pairs %",
        format!("{:03}", exact * 100 / pairs.len().max(1) / 10 * 10),
    );
}

/// What happened on a branch, by the names of its features.
fn events(h: &History) -> Vec<&'static str> {
    let of_prosody = |c: &ProsodyChange| match c {
        ProsodyChange::StressShifted { to: None, .. } => Some("stress given up"),
        ProsodyChange::StressShifted { from: None, .. } => Some("stress arose"),
        ProsodyChange::StressShifted { .. } => Some("stress shifted"),
        ProsodyChange::StressLevelled { .. } => Some("stress levelled"),
        ProsodyChange::TonesArose { .. } => Some("tones arose"),
        ProsodyChange::TonesLost { .. } => Some("tones lost"),
        ProsodyChange::TonesChanged { .. } => Some("tones changed"),
        _ => None,
    };
    let mut out: Vec<_> = h.prosody_changes.iter().filter_map(of_prosody).collect();
    if h.sound_changes
        .iter()
        .any(|c| c.kind == ChangeKind::Metathesis)
    {
        out.push("metathesis");
    }
    let kinds = h.sporadic_changes.iter().map(|c| c.change.label());
    out.extend(kinds.collect::<std::collections::BTreeSet<_>>());
    out.extend(inflection_events(h));
    out
}

/// The kinds of grammatical event on a branch that a word brings about.
fn inflection_events(h: &History) -> std::collections::BTreeSet<&'static str> {
    let of = |e: &GrammarEvent| match e {
        GrammarEvent::ValuesMerged {
            category: Category::Gender,
            ..
        } => Some("genders merged"),
        GrammarEvent::CategoryLost {
            category: Category::Gender,
        } => Some("gender lost"),
        GrammarEvent::CategoryLost {
            category: Category::PronounCase,
        } => Some("case of pronouns lost"),
        GrammarEvent::StemChanged { .. } => Some("stem change arose"),
        GrammarEvent::SuppletionArose { .. } => Some("suppletion arose"),
        GrammarEvent::SuppletionLost { .. } => Some("suppletion lost"),
        GrammarEvent::ClassEmptied { kept, .. } if kept.is_empty() => Some("class lost"),
        GrammarEvent::ClassEmptied { .. } => Some("class shrank"),
        GrammarEvent::PatternChanged { .. } => Some("construction changed"),
        GrammarEvent::LinkerChanged { from: None, .. } => Some("linker arose"),
        GrammarEvent::LinkerChanged { .. } => Some("linker renewed"),
        GrammarEvent::ClassifierArose { .. } => Some("classifier arose"),
        GrammarEvent::ClassifierLost { .. } => Some("classifier lost"),
        GrammarEvent::ClassifierUseGained { .. } => Some("classifiers used with more"),
        GrammarEvent::ClassifierUseLost { .. } => Some("classifiers used with less"),
        GrammarEvent::Grammaticalized {
            category: Category::Definiteness,
            ..
        } => Some("article arose"),
        GrammarEvent::CategoryLost {
            category: Category::Definiteness,
        } => Some("articles lost"),
        GrammarEvent::RangeChanged {
            category: Category::Definiteness,
            ..
        } => Some("article changed its range"),
        GrammarEvent::RangeChanged { .. } => Some("modal changed its range"),
        GrammarEvent::Grammaticalized {
            category: Category::Modality,
            ..
        } => Some("auxiliary became a particle"),
        GrammarEvent::AuxiliaryArose { .. } => Some("auxiliary arose"),
        GrammarEvent::AuxiliaryLost { .. } => Some("auxiliary lost"),
        _ => None,
    };
    h.grammar_changes
        .iter()
        .filter_map(|c| of(&c.event))
        .collect()
}

/// How a language inflects its words.
fn measure_inflection(l: &Language, mut add: impl FnMut(&str, String)) {
    let m = &l.grammar.morphology;
    let values = |c: Category| m.system(c).map_or(0, |s| s.values.len());
    let yes = |b: bool| if b { "yes" } else { "no" }.to_owned();
    add("genders", values(Category::Gender).to_string());
    if let Some(g) = &m.gender {
        add("gender by form", yes(!g.endings.is_empty()));
    }
    for (name, c) in [
        ("verb agrees in gender", Category::VerbGender),
        ("possessor on the noun", Category::Possessor),
        ("voice", Category::Voice),
        ("case of nouns", Category::Case),
        ("case of pronouns", Category::PronounCase),
        ("verb forms", Category::Form),
    ] {
        add(name, yes(values(c) > 0));
    }
    let classes = |h: Host| m.classes.iter().filter(|c| c.host == h).count() + 1;
    add("classes of nouns", classes(Host::Noun).to_string());
    add("classes of verbs", classes(Host::Verb).to_string());
    let verbs = m.suppletive.iter().filter(|s| s.host == Host::Verb).count();
    add("suppletive verbs", verbs.to_string());
    let process = |p: &dyn Fn(&Process) -> bool| {
        let mut all = m.exponents.iter().filter_map(|e| e.process.as_ref());
        yes(all.any(p))
    };
    add(
        "reduplication",
        process(&|p| matches!(p, Process::Reduplication { .. })),
    );
    add(
        "stem change",
        process(&|p| matches!(p, Process::StemChange { .. })),
    );
}

/// How a language builds its phrases and clauses.
fn measure_constructions(l: &Language, mut add: impl FnMut(&str, String)) {
    let s = &l.grammar.syntax;
    for (c, p) in &s.constructions {
        add(&format!("{c:?}"), format!("{p:?}"));
    }
    add("classifiers", s.classifiers.len().to_string());
    let uses: Vec<String> = s.classifier_uses.iter().map(|u| format!("{u:?}")).collect();
    add("classifiers stand with", uses.join(" + "));
    let values = |c: Category| {
        let system = l.grammar.morphology.system(c);
        system.map_or(&[][..], |s| &s.values[1..])
    };
    let articles = values(Category::Definiteness);
    let glosses: Vec<&str> = articles.iter().map(|g| g.0.as_str()).collect();
    add("articles", glosses.join(" + "));
    let of = |c: Category| {
        l.grammar
            .morphology
            .system(c)
            .map(|s| format!("{:?}", s.expression))
    };
    add(
        "articles are",
        of(Category::Definiteness).unwrap_or_default(),
    );
    let bound = values(Category::Modality).iter();
    let ranges: Vec<ModalRange> = (bound.chain(s.modals.iter().map(|a| &a.gram)))
        .filter_map(ModalRange::of)
        .collect();
    add("modals", ranges.len().to_string());
    add("modals that are verbs", s.modals.len().to_string());
    let open = ranges.iter().filter(|r| r.force().is_none()).count();
    add("modals of either force", open.to_string());
    for (name, lever) in [
        ("demonstrative first", Lever::DemonstrativeFirst),
        ("numeral first", Lever::NumeralFirst),
    ] {
        add(name, s.is(lever).to_string());
    }
    for (name, linker) in [
        ("word for purpose", Linker::Purpose),
        ("word for time", Linker::Temporal),
    ] {
        let word = s.linker(linker).map_or("none", |c| c.0.as_str());
        add(name, word.to_owned());
    }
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
    let m = &l.grammar.morphology;
    if m.gender.is_some() {
        out.push("gender");
    }
    if !m.classes.is_empty() {
        out.push("inflection classes");
    }
    if !l.grammar.syntax.classifiers.is_empty() {
        out.push("classifiers");
    }
    let mut processes = m.exponents.iter().filter_map(|e| e.process.as_ref());
    if processes.any(|p| matches!(p, Process::Reduplication { .. })) {
        out.push("reduplication");
    }
    out
}

/// What happened to the words on a branch.
fn measure_branch(h: &History, tally: &mut Tally) {
    let mut add =
        |k: &str, v: String| *tally.entry(k.to_owned()).or_default().entry(v).or_default() += 1;
    for c in &h.lexical_changes {
        let how = match &c.successor {
            Successor::NewWord { .. } => "new word",
            Successor::Coined { .. } => "made of its own words",
            Successor::Extension { .. } => "another word extended",
            Successor::Loan { .. } => "borrowed",
        };
        add("words replaced or gained", how.to_owned());
    }
    let from_neighbours = h.sound_changes.iter().map(|c| c.trigger.neighbour());
    for lender in from_neighbours {
        let from = lender.map_or("none", |_| "a neighbour");
        add("laws that came from", from.to_owned());
    }
    let rivals = h.grammar_changes.iter();
    for c in rivals.filter(|c| matches!(c.event, GrammarEvent::RivalArose { .. })) {
        let from = c.neighbour.as_ref().map_or("none", |_| "a neighbour");
        add("settings that came from", from.to_owned());
    }
    let layers: std::collections::BTreeSet<(u32, &str)> = (h.lexical_changes.iter())
        .filter_map(|c| match &c.successor {
            Successor::Loan { from, .. } => Some((c.epoch, from.as_str())),
            _ => None,
        })
        .collect();
    add("layers of loans", layers.len().to_string());
    for c in &h.lexical_changes {
        if let Successor::Loan { missed, .. } = &c.successor {
            let shows = if missed.is_empty() { "no" } else { "yes" };
            let kind = if c.enters_late() { "late" } else { "first" };
            add(&format!("{kind} loan shows its age"), shows.to_owned());
        }
    }
    add("words lost with a land", h.lexical_losses.len().to_string());
    for c in &h.formation_changes {
        let what = match c {
            FormationChange::AffixLost { form, .. } if form.0.is_empty() => "affix worn away",
            FormationChange::AffixLost { .. } => "affix lost",
            FormationChange::AffixArose { .. } => "affix arose",
            FormationChange::CompoundsTurned { .. } => "compounds turned",
        };
        add("word formation", what.to_owned());
    }
    for c in &h.numeral_changes {
        let what = format!("{c:?}");
        let what = what.split([' ', '{']).next().unwrap_or_default();
        add("numeral changes", what.to_owned());
    }
    for c in &h.kinship_changes {
        add("kin terms", format!("{:?}: {} > {}", c.part, c.from, c.to));
    }
}

/// What some of the seeds give.
struct Part {
    proto: Tally,
    living: Tally,
    /// How many branches there are, and on how many each event happened.
    branches: Tally,
    shown: BTreeMap<&'static str, Vec<u64>>,
    book: Tally,
    writing: Tally,
}

fn survey(seeds: impl Iterator<Item = u64>, cat: &Catalogue) -> Part {
    let (mut proto, mut living) = (Tally::new(), Tally::new());
    let (mut branches, mut book) = (Tally::new(), Tally::new());
    let mut writing = Tally::new();
    let mut shown: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for seed in seeds {
        let r = generate(Seed(seed), cat);
        for feature in features(&r.root.language) {
            shown.entry(feature).or_default().push(seed);
        }
        measure(cat, &r.root.language, &mut proto);
        measure_book(&r, &mut book);
        let mut written = Vec::new();
        measure_writing(&r, &mut writing, &mut written);
        for what in written {
            let seeds = shown.entry(what).or_default();
            if seeds.last() != Some(&seed) {
                seeds.push(seed);
            }
        }
        let world = proto.entry("peoples of other families".to_owned());
        let count = world.or_default().entry(r.outsiders.len().to_string());
        *count.or_default() += 1;
        let histories = r
            .root
            .nodes()
            .into_iter()
            .filter_map(|n| n.history.as_ref());
        for h in histories {
            measure_branch(h, &mut branches);
            let of_branch = branches.entry("all".to_owned()).or_default();
            *of_branch.entry("branches".to_owned()).or_default() += 1;
            for event in events(h) {
                let seeds = shown.entry(event).or_default();
                if seeds.last() != Some(&seed) {
                    seeds.push(seed);
                }
                let had = branches.entry("had".to_owned()).or_default();
                *had.entry(event.to_owned()).or_default() += 1;
            }
        }
        for node in r.root.nodes() {
            if node.children.is_empty() && node.id != r.root.id {
                measure(cat, &node.language, &mut living);
            }
        }
    }
    Part {
        proto,
        living,
        branches,
        shown,
        book,
        writing,
    }
}

/// How the languages of a family write.
fn measure_writing(r: &FamilyRecord, tally: &mut Tally, shown: &mut Vec<&'static str>) {
    let mut add =
        |k: &str, v: String| *tally.entry(k.to_owned()).or_default().entry(v).or_default() += 1;
    let is_outside = |id: &str| r.outsiders.iter().any(|l| l.id == id);
    for l in &r.outsiders {
        add("other peoples write", l.writing.is_some().to_string());
    }
    for node in r.root.nodes() {
        let Some(w) = &node.language.writing else {
            continue;
        };
        let leaf = node.children.is_empty();
        let numbers = w.script.numbers.as_ref();
        if leaf {
            let system = numbers.map(|n| format!("{:?}, by {}", n.system, n.base));
            add("numbers", system.unwrap_or_else(|| "in words".to_owned()));
            let whose = if is_outside(&w.maker) {
                "another family"
            } else {
                "the family"
            };
            add("script made by", whose.to_owned());
            let foreign = w.words.values().filter(|x| x.foreign.is_some()).count();
            add(
                "words in a foreign spelling",
                format!("{:02}", foreign.div_ceil(5) * 5),
            );
            if let Some(n) = numbers {
                shown.push(match n.system {
                    NumberSystem::Additive => "numbers added up",
                    NumberSystem::Alphabetic => "numbers in letters",
                    NumberSystem::Place => "numbers by place",
                });
            }
            shown.extend((foreign > 4).then_some("foreign spellings"));
            shown.extend(is_outside(&w.maker).then_some("script from outside"));
        }
        for c in &w.changes {
            if let Change::Numbers { system, from, .. } = &c.change {
                let from = if from.is_some() {
                    " from a neighbour"
                } else {
                    ""
                };
                add("numbers changed to", format!("{system:?}{from}"));
            }
        }
    }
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
    // Another set of catalogues can be given, to compare the two.
    let cat = match std::env::args().nth(2) {
        Some(dir) => Catalogue::load(std::path::Path::new(&dir)),
        None => Catalogue::load_default(),
    }
    .expect("data loads");
    let threads = 2;
    let parts: Vec<Part> = std::thread::scope(|scope| {
        let cat = &cat;
        let run = |t: u64| scope.spawn(move || survey((t..n).step_by(threads), cat));
        let handles: Vec<_> = (0..threads as u64).map(run).collect();
        let join = |h: std::thread::ScopedJoinHandle<'_, Part>| h.join().expect("no panic");
        handles.into_iter().map(join).collect()
    });
    let (mut proto, mut living) = (Tally::new(), Tally::new());
    let (mut branches, mut book) = (Tally::new(), Tally::new());
    let mut writing = Tally::new();
    let mut shown: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for part in parts {
        for (all, some) in [
            (&mut proto, part.proto),
            (&mut living, part.living),
            (&mut branches, part.branches),
            (&mut book, part.book),
            (&mut writing, part.writing),
        ] {
            for (k, m) in some {
                for (v, c) in m {
                    *all.entry(k.clone()).or_default().entry(v).or_default() += c;
                }
            }
        }
        for (feature, seeds) in part.shown {
            shown.entry(feature).or_default().extend(seeds);
        }
    }
    for seeds in shown.values_mut() {
        seeds.sort_unstable();
        seeds.truncate(SHOWN);
    }
    println!("== seeds to look at");
    for (feature, seeds) in &shown {
        let seeds: Vec<String> = seeds.iter().map(ToString::to_string).collect();
        println!("{feature:22} {}", seeds.join(" "));
    }
    for (title, tally) in [
        ("proto-languages", proto),
        ("leaf languages", living),
        ("branches", branches),
        ("writing", writing),
        ("the book", book),
    ] {
        println!("== {title}");
        for (k, m) in tally {
            let total: u64 = m.values().sum();
            let parts: Vec<String> = m
                .iter()
                .map(|(v, c)| {
                    let share = c * 1000 / total;
                    format!("{v}: {}.{}%", share / 10, share % 10)
                })
                .collect();
            println!("{k:22} {}", parts.join(", "));
        }
    }
}
