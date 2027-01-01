//! Typological survey over many seeds: prints how often each parameter
//! value comes out, in the proto-languages and in the living languages, to
//! compare against the weights in `data/`.
//! `cargo run -p conlang-engine --example survey -- 300`

use std::collections::{BTreeMap, BTreeSet};
use std::ops::AddAssign;

use conlang_engine::grammar::construction::{Construction, Linker};
use conlang_engine::grammar::functions::ModalRange;
use conlang_engine::grammar::terms::{Category, Host, INCLUSIVE};
use conlang_engine::grammar::{Lever, Process};
use conlang_engine::history::{
    ChangeKind, FormationChange, GrammarEvent, History, ProsodyChange, Successor, possible_laws,
};
use conlang_engine::lexicon::catalogue::Gram;
use conlang_engine::phonology::segment::{Backness, Height, Manner, Phonation, Place, is_geminate};
use conlang_engine::record::Language;
use conlang_engine::writing::{Change, NumberSystem};
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

#[path = "support/tally.rs"]
mod tally;
#[path = "../tests/support/threads.rs"]
mod threads;

use tally::Tally;
use threads::side_by_side;

fn measure(cat: &Catalogue, l: &Language, tally: &mut Tally) {
    let mut add = tally.adder();
    measure_inflection(l, &mut add);
    measure_constructions(l, &mut add);
    measure_universals(l, &mut add);
    measure_marked_sounds(l, &mut add);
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
        format!("{:02}", possible_laws(cat, &l.grown()) / 5 * 5),
    );
    let pairs = &l.statistics.pairs;
    let exact = pairs.iter().filter(|x| x.exact).count();
    add(
        "exact minimal pairs %",
        format!("{:03}", exact * 100 / pairs.len().max(1) / 10 * 10),
    );
}

/// What tends to go together in the world's languages, to compare with the
/// chapters of WALS named beside each line.
fn measure_universals(l: &Language, mut add: impl FnMut(&str, String)) {
    let (s, m) = (&l.grammar.syntax, &l.grammar.morphology);
    let has = |c: Category| m.system(c).is_some();
    let yes = |b: bool| if b { "yes" } else { "no" }.to_owned();
    let side = |lever, first: &str, last: &str| if s.is(lever) { first } else { last }.to_owned();
    // 87A by 88A and 89A.
    let adjective = side(Lever::AdjectiveFirst, "adjective-noun", "noun-adjective");
    add(
        &format!("demonstrative, if {adjective}"),
        side(Lever::DemonstrativeFirst, "before", "after"),
    );
    add(
        &format!("numeral, if {adjective}"),
        side(Lever::NumeralFirst, "before", "after"),
    );
    // 81A by 49A, and 83A by 51A.
    let order = format!("{:?}", s.order());
    add(&format!("case, if {order}"), yes(has(Category::Case)));
    let marks = m.exponents.iter().filter(|e| {
        e.categories.contains(&Category::Case) && !(e.form.0.is_empty() && e.process.is_none())
    });
    let placed: BTreeSet<String> = marks.map(|e| format!("{:?}", e.placement)).collect();
    if !placed.is_empty() {
        let placed: Vec<String> = placed.into_iter().collect();
        add("case is marked by", placed.join(" + "));
    }
    // Greenberg's universals 30 and 36.
    if has(Category::Agreement) || has(Category::VerbGender) {
        let any = [Category::Tense, Category::Aspect, Category::Mood];
        add(
            "agreeing verb has tense, aspect or mood",
            yes(any.into_iter().any(has)),
        );
    }
    if has(Category::Gender) || has(Category::VerbGender) {
        add("gender language has number", yes(has(Category::Number)));
    }
    // 30A by 44A, 39A and 40A, 34A by 35A, and 45A.
    if m.sorts_nouns() {
        add(
            "gender language has gender in pronouns",
            yes(has(Category::PronounGender)),
        );
    } else {
        add(
            "language without gender has it in pronouns",
            yes(has(Category::PronounGender)),
        );
    }
    let values = |c: Category| m.system(c).map(|s| &s.values[..]).unwrap_or_default();
    let list = |c: Category| {
        let all: Vec<&str> = values(c).iter().map(|g| g.0.as_str()).collect();
        if all.is_empty() {
            "none".to_owned()
        } else {
            all.join("/")
        }
    };
    add("numbers of pronouns", list(Category::PronounNumber));
    let dual = |c: Category| {
        let all = values(c).iter();
        all.into_iter()
            .any(|g| g.0.trim_start_matches(char::is_numeric).starts_with("DU"))
    };
    if dual(Category::Number) {
        add(
            "dual of nouns is in pronouns",
            yes(dual(Category::PronounNumber)),
        );
    }
    if dual(Category::PronounNumber) && has(Category::Agreement) {
        add(
            "dual of pronouns is on the verb",
            yes(dual(Category::Agreement)),
        );
    }
    if has(Category::Agreement) {
        let objects = has(Category::ObjectAgreement);
        add("agreeing verb agrees with the object (102A)", yes(objects));
    }
    if has(Category::ObjectAgreement) {
        let which = l.grammar.syntax.pattern(Construction::ObjectIndexing);
        add("objects that the verb marks", format!("{which:?}"));
        let heard = |v: &str| m.is_heard(Category::ObjectAgreement, &Gram(v.to_owned()));
        add("third person object is marked", yes(heard("3SG.OBJ")));
    }
    let inclusive = l.lexicon.for_concept(INCLUSIVE).is_some();
    let agrees = if has(Category::Agreement) {
        "with"
    } else {
        "without"
    };
    add(
        &format!("inclusive 'we', {agrees} agreement"),
        yes(inclusive),
    );
    if inclusive && has(Category::Agreement) {
        add(
            "inclusive 'we' is on the verb",
            yes(l.grammar.has_clusivity()),
        );
    }
    for (name, c) in [("tense", Category::Tense), ("aspect", Category::Aspect)] {
        let values = m.system(c).map(|s| {
            let glosses: Vec<&str> = s.values.iter().map(|g| g.0.as_str()).collect();
            glosses.join("/")
        });
        add(name, values.unwrap_or_else(|| "none".to_owned()));
    }
}

/// Sounds that few languages have (WALS 11A and 19A), and what sound change
/// leaves behind in the words.
fn measure_marked_sounds(l: &Language, mut add: impl FnMut(&str, String)) {
    let yes = |b: bool| if b { "yes" } else { "no" }.to_owned();
    let inventory = &l.phonology.inventory;
    let vowels = || inventory.vowels.iter().filter_map(|s| s.vowel());
    let front_rounded = vowels().any(|v| v.rounded && v.backness == Backness::Front);
    add("front rounded vowels", yes(front_rounded));
    let back_unrounded =
        vowels().any(|v| !v.rounded && v.backness == Backness::Back && v.height < Height::NearOpen);
    add("back unrounded vowels", yes(back_unrounded));
    let fricative = |place: Place| {
        let mut all = inventory.consonants.iter().filter_map(|s| s.consonant());
        all.any(|c| {
            c.place == place
                && c.manner == Manner::Fricative
                && !c.lateral
                && !c.is_sibilant()
                && (place == Place::Dental || c.phonation == Phonation::Voiceless)
        })
    };
    add("dental fricatives", yes(fricative(Place::Dental)));
    let labial = match (fricative(Place::Bilabial), fricative(Place::Labiodental)) {
        (true, true) => "both",
        (true, false) => "bilabial",
        (false, true) => "labiodental",
        (false, false) => "none",
    };
    add("voiceless labial fricative", labial.to_owned());
    // Within a root: a compound may well have two like sounds at its seam.
    let roots = (l.lexicon.lexemes.iter()).filter(|x| x.built.is_none());
    let twice = roots
        .filter(|x| {
            let sounds = x.form.segments();
            (sounds.windows(2)).any(|w| w[0] == w[1] && w[0].consonant().is_some())
        })
        .count();
    add(
        "roots with a consonant twice in a row",
        format!("{:03}", twice.div_ceil(10) * 10),
    );
    let mut heard = BTreeSet::new();
    let alike = (l.numerals.words.values())
        .filter_map(|id| l.lexicon.lexemes.iter().find(|x| x.id == *id))
        .any(|x| !heard.insert(x.form.to_string()));
    add("numbers that sound alike", yes(alike));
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
    for c in &h.grammar_changes {
        match c.event {
            GrammarEvent::HarmonyArose { .. } => out.push("harmony arose"),
            GrammarEvent::HarmonyLost { .. } => out.push("harmony lost"),
            _ => {}
        }
    }
    let kinds = h.sporadic_changes.iter().map(|c| c.change.label());
    out.extend(kinds.collect::<BTreeSet<_>>());
    out.extend(inflection_events(h));
    out
}

/// The kinds of grammatical event on a branch that a word brings about.
fn inflection_events(h: &History) -> BTreeSet<&'static str> {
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
        GrammarEvent::CategoryLost {
            category: Category::PronounGender,
        } => Some("gender of pronouns lost"),
        GrammarEvent::CategoryLost {
            category: Category::PronounNumber,
        } => Some("number of pronouns lost"),
        GrammarEvent::Grammaticalized {
            category: Category::PronounNumber,
            ..
        } => Some("number of pronouns arose"),
        GrammarEvent::CategoryLost {
            category: Category::ObjectAgreement,
        } => Some("object agreement lost"),
        GrammarEvent::Grammaticalized {
            category: Category::ObjectAgreement,
            ..
        } => Some("object agreement arose"),
        GrammarEvent::PronounsShowGender { .. } => Some("gender of pronouns arose"),
        GrammarEvent::InclusiveArose { .. } => Some("inclusive 'we' arose"),
        GrammarEvent::InclusiveLost { .. } => Some("inclusive 'we' lost"),
        GrammarEvent::StemChanged { .. } => Some("stem change arose"),
        GrammarEvent::SuppletionArose { .. } => Some("suppletion arose"),
        GrammarEvent::SuppletionLost { .. } => Some("suppletion lost"),
        GrammarEvent::ClassEmptied { kept, .. } if kept.is_empty() => Some("class lost"),
        GrammarEvent::ClassEmptied { .. } => Some("class shrank"),
        GrammarEvent::PatternChanged { .. } => Some("construction changed"),
        GrammarEvent::LinkerChanged { from: None, .. } => Some("linker arose"),
        GrammarEvent::LinkerChanged { .. } => Some("linker renewed"),
        GrammarEvent::CopulaChanged { from: None, .. } => Some("copula arose"),
        GrammarEvent::CopulaChanged { .. } => Some("copula renewed"),
        GrammarEvent::ReflexiveChanged { .. } => Some("word for oneself changed"),
        GrammarEvent::DegreeWordChanged { .. } => Some("word for very changed"),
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
        GrammarEvent::ValueShifted { .. } => Some("marker went over to another value"),
        GrammarEvent::NegationDoubled { .. } => Some("negation doubled"),
        GrammarEvent::NegatorDropped => Some("older negator dropped"),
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
    let negation = l.grammar.morphology.system(Category::Negation);
    let mut negation = negation.map_or("word".to_owned(), |s| format!("{:?}", s.expression));
    if s.second_negator.is_some() {
        negation.push_str(" + word");
    }
    add("negation", negation);
    let negator = s.negator.as_ref();
    add("negating word", negator.map_or("not", |c| &c.0).to_owned());
    let case = l.grammar.morphology.system(Category::Case);
    let genitive = case.map(|s| s.values.iter().any(|g| g.0 == "GEN").to_string());
    add(
        "genitive among cases",
        genitive.unwrap_or_else(|| "no cases".to_owned()),
    );
    add("alignment", format!("{:?}", s.alignment));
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
    let copula = s.copula.as_ref().map_or("none", |c| c.concept.0.as_str());
    add("copula", copula.to_owned());
    let past = l
        .grammar
        .morphology
        .has(Category::Tense, &Gram("PST".to_owned()));
    let reflexive = s.reflexive.as_ref().map_or("none", |c| c.0.as_str());
    add("word for oneself", reflexive.to_owned());
    let degree = s.degree.as_ref().map_or("none", |c| c.0.as_str());
    add("word for very", degree.to_owned());
    for gram in ["PASS", "ANTIP", "REFL", "RECP"] {
        let has = l
            .grammar
            .morphology
            .has(Category::Voice, &Gram(gram.to_owned()));
        add(&format!("voice {gram}"), has.to_string());
    }
    let quality = s.pattern(Construction::Quality);
    let with = if past { "with" } else { "without" };
    add(
        &format!("Quality {with} a past tense"),
        format!("{quality:?}"),
    );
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
    if m.sorts_nouns() {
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
    let mut add = tally.adder();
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
    for c in &h.grammar_changes {
        if let GrammarEvent::ValueShifted { from, to, .. } = &c.event {
            add("marker went over", format!("{from} > {to}"));
        }
        if let GrammarEvent::Grammaticalized {
            category,
            innovations,
            ..
        } = &c.event
        {
            for i in innovations {
                add("marker arose", format!("{} {}", category.label(), i.gram));
            }
        }
    }
    let layers: BTreeSet<(u32, &str)> = (h.lexical_changes.iter())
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
    let losses = h.lexical_losses.iter().filter(|l| l.concept.0 != INCLUSIVE);
    add("words lost with a land", losses.count().to_string());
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

/// The counts that one family gives, or many.
#[derive(Default)]
struct Survey {
    proto: Tally,
    living: Tally,
    /// How many branches there are, and on how many each event happened.
    branches: Tally,
    book: Tally,
    writing: Tally,
}

impl AddAssign for Survey {
    fn add_assign(&mut self, other: Self) {
        self.proto += other.proto;
        self.living += other.living;
        self.branches += other.branches;
        self.book += other.book;
        self.writing += other.writing;
    }
}

/// Counts what a family has, and names what it has to show.
fn survey(r: &FamilyRecord, cat: &Catalogue) -> (Survey, BTreeSet<&'static str>) {
    let mut out = Survey::default();
    let mut shown: BTreeSet<&str> = features(&r.root.language).into_iter().collect();
    measure(cat, &r.root.language, &mut out.proto);
    measure_book(r, &mut out.book);
    measure_writing(r, &mut out.writing, &mut shown);
    let others = r.outsiders.len().to_string();
    out.proto.adder()("peoples of other families", others);
    let nodes = r.root.nodes();
    for h in nodes.iter().filter_map(|n| n.history.as_ref()) {
        measure_branch(h, &mut out.branches);
        let mut add = out.branches.adder();
        add("all", "branches".to_owned());
        for event in events(h) {
            shown.insert(event);
            add("had", event.to_owned());
        }
    }
    for node in nodes {
        if node.children.is_empty() && node.id != r.root.id {
            measure(cat, &node.language, &mut out.living);
        }
    }
    (out, shown)
}

/// How the languages of a family write.
fn measure_writing(r: &FamilyRecord, tally: &mut Tally, shown: &mut BTreeSet<&'static str>) {
    let mut add = tally.adder();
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
                shown.insert(match n.system {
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
    let mut add = tally.adder();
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
    let seeds: Vec<u64> = (0..n).collect();
    let families = side_by_side(&seeds, |s| survey(&generate(Seed(*s), &cat), &cat));
    let mut total = Survey::default();
    let mut shown: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for (seed, (part, features)) in seeds.iter().zip(families) {
        total += part;
        for f in features {
            let seeds = shown.entry(f).or_default();
            if seeds.len() < SHOWN {
                seeds.push(*seed);
            }
        }
    }
    println!("== seeds to look at");
    for (feature, seeds) in &shown {
        let seeds: Vec<String> = seeds.iter().map(ToString::to_string).collect();
        println!("{feature:22} {}", seeds.join(" "));
    }
    for (title, tally) in [
        ("proto-languages", total.proto),
        ("leaf languages", total.living),
        ("branches", total.branches),
        ("writing", total.writing),
        ("the book", total.book),
    ] {
        println!("== {title}");
        for (k, m) in tally.0 {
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
