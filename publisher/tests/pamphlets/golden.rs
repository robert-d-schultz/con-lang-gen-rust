//! Golden pamphlets: the LaTeX source for each seed in `golden/seeds.txt` is
//! snapshotted under `golden/tex/`, in full for those marked `full` and as a
//! hash for the others. The records themselves are guarded by
//! the engine's golden test; a change here with no change there is a
//! publisher change. Review with `cargo insta review`, one snapshot at a time.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use conlang_engine::record::LanguageNode;
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};
use conlang_publisher::history_view::build;
use conlang_publisher::view;

/// The golden seeds, and whether each has a full snapshot.
fn seeds() -> Vec<(u64, bool)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../golden/seeds.txt");
    std::fs::read_to_string(path)
        .expect("golden/seeds.txt exists")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (seed, full) = l
                .split_once(' ')
                .map_or((l, false), |(s, w)| (s, w == "full"));
            (seed.parse().expect("a seed per line"), full)
        })
        .collect()
}

/// FNV-1a.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// The record as the publisher sees it: through its JSON.
fn record(seed: u64, cat: &Catalogue) -> FamilyRecord {
    let json = generate(Seed(seed), cat).to_json().expect("serializes");
    serde_json::from_str(&json).expect("the record parses")
}

/// Makes something of each seed, on a thread each: there are only ten.
fn for_seeds<T: Send>(make: impl Fn(u64) -> T + Sync) -> Vec<(u64, bool, T)> {
    std::thread::scope(|scope| {
        let make = &make;
        let handles: Vec<_> = seeds()
            .into_iter()
            .map(|(seed, full)| (seed, full, scope.spawn(move || make(seed))))
            .collect();
        handles
            .into_iter()
            .map(|(seed, full, h)| (seed, full, h.join().expect("generation does not panic")))
            .collect()
    })
}

#[test]
fn golden_pamphlets() {
    let cat = Catalogue::load_default().expect("data loads");
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("../../../golden/tex");
    settings.set_prepend_module_to_snapshot(false);
    let mut changed = Vec::new();
    let pamphlets =
        for_seeds(|seed| conlang_publisher::pamphlet_tex(&record(seed, &cat)).expect("renders"));
    let mut summaries = String::new();
    for (seed, full, tex) in pamphlets {
        if !full {
            let (n, h) = (tex.len(), hash(tex.as_bytes()));
            let count = |what: &str| tex.matches(what).count();
            writeln!(
                summaries,
                "seed {seed}: {n} bytes {h:016x}, {} sections, {} tables, {} figures, {} examples",
                count("\\section"),
                count("\\begin{table}") + count("\\begin{longtable}"),
                count("\\begin{figure}"),
                count("\\begingl"),
            )
            .expect("writing to a string");
            continue;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            settings.bind(|| insta::assert_snapshot!(format!("seed-{seed}"), tex));
        }));
        if result.is_err() {
            changed.push(seed);
        }
    }
    settings.bind(|| insta::assert_snapshot!("summaries", summaries));
    assert!(
        changed.is_empty(),
        "golden pamphlets changed for seeds {changed:?}; review with `cargo insta review`"
    );
}

/// Checks that braces balance and that every `\begin{x}` has its `\end{x}`.
/// LaTeX is not installed everywhere tests run, so this is the cheap check
/// that catches most template mistakes.
fn structure_ok(tex: &str) -> Result<(), String> {
    let mut depth: i64 = 0;
    let mut prev = '\0';
    for (i, c) in tex.chars().enumerate() {
        if prev != '\\' {
            match c {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        if depth < 0 {
            return Err(format!("unbalanced '}}' at char {i}"));
        }
        // A backslash escapes only the next character, so `\\{` opens a group.
        prev = if prev == '\\' && c == '\\' { '\0' } else { c };
    }
    if depth != 0 {
        return Err(format!("{depth} unclosed '{{'"));
    }
    let mut envs = Vec::new();
    for (pos, _) in tex
        .match_indices("\\begin{")
        .chain(tex.match_indices("\\end{"))
    {
        envs.push(pos);
    }
    envs.sort_unstable();
    let mut stack: Vec<&str> = Vec::new();
    for pos in envs {
        let rest = &tex[pos..];
        let open = rest.starts_with("\\begin{");
        let start = if open { 7 } else { 5 };
        let name = &rest[start
            ..start
                + rest[start..]
                    .find('}')
                    .ok_or("unterminated environment name")?];
        if open {
            stack.push(name);
        } else if stack.pop() != Some(name) {
            return Err(format!("\\end{{{name}}} does not match"));
        }
    }
    if let Some(name) = stack.pop() {
        return Err(format!("\\begin{{{name}}} is never closed"));
    }
    // Every quoted gloss has a meaning in it.
    if let Some(pos) = tex.find("`'") {
        return Err(format!("empty gloss at byte {pos}"));
    }
    Ok(())
}

/// What stands in braces after each `command` in the source.
fn arguments<'a>(tex: &'a str, command: &str) -> Vec<&'a str> {
    let opening = format!("\\{command}{{");
    tex.match_indices(&opening)
        .filter_map(|(at, _)| {
            let rest = &tex[at + opening.len()..];
            rest.find('}').map(|end| &rest[..end])
        })
        // In the preamble the commands are defined.
        .filter(|a| !a.starts_with(['\\', '#']))
        .collect()
}

/// Checks that every reference has its one label, and that every work in
/// the bibliography is cited and every work cited is there.
fn links_ok(tex: &str, r: &FamilyRecord) -> Result<(), String> {
    let mut labels = BTreeSet::new();
    for l in arguments(tex, "label") {
        if !labels.insert(l) {
            return Err(format!("two places are labelled {l}"));
        }
    }
    if let Some(l) = arguments(tex, "ref").iter().find(|l| !labels.contains(*l)) {
        return Err(format!("nothing is labelled {l}"));
    }
    let index = view::build(r).index;
    let forms = index
        .forms
        .iter()
        .flat_map(|g| &g.entries)
        .map(|e| &e.labels);
    for entry in forms.chain(index.subjects.iter().map(|e| &e.labels)) {
        if entry.is_empty() {
            return Err("an index entry leads nowhere".to_owned());
        }
        if let Some(l) = entry.iter().find(|l| !labels.contains(l.as_str())) {
            return Err(format!("the index sends to {l}, which is not there"));
        }
        if !tex.contains(&format!("{{{}}}", entry.join(","))) {
            return Err(format!("{entry:?} is not printed"));
        }
    }
    let entries: BTreeSet<&str> = arguments(tex, "bibentry").into_iter().collect();
    let cited: BTreeSet<&str> = arguments(tex, "citework").into_iter().collect();
    if entries.len() != r.scholarship.works.len() || entries != cited {
        return Err(format!(
            "the bibliography has {entries:?}, but cited are {cited:?}"
        ));
    }
    Ok(())
}

/// The records of seeds `0..n`, up to 60, each through its JSON. They are
/// generated once for all the tests, on as many threads as there are cores.
fn records(n: usize) -> &'static [FamilyRecord] {
    static RECORDS: OnceLock<Vec<FamilyRecord>> = OnceLock::new();
    let all = RECORDS.get_or_init(|| {
        let cat = Catalogue::load_default().expect("data loads");
        side_by_side(60, |seed| record(seed as u64, &cat))
    });
    &all[..n]
}

/// Makes something of each number below `n`, on as many threads as there are
/// cores.
fn side_by_side<T: Send>(n: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut out: Vec<(usize, T)> = std::thread::scope(|scope| {
        let work = || {
            let mut done = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    return done;
                }
                done.push((i, make(i)));
            }
        };
        let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        let done = handles.into_iter().map(|h| h.join().expect("no panic"));
        done.flatten().collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, t)| t).collect()
}

#[test]
fn pamphlets_are_well_formed_and_deterministic() {
    let records = records(60);
    side_by_side(records.len(), |seed| {
        let r = &records[seed];
        let tex = conlang_publisher::pamphlet_tex(r).expect("renders");
        if let Err(e) = structure_ok(&tex) {
            panic!("seed {seed}: {e}");
        }
        if let Err(e) = links_ok(&tex, r) {
            panic!("seed {seed}: {e}");
        }
        assert!(
            !tex.contains("((("),
            "seed {seed}: unrendered template syntax"
        );
        assert_eq!(
            tex,
            conlang_publisher::pamphlet_tex(r).expect("renders"),
            "seed {seed}"
        );
    });
}

/// The book goes back in time: the living languages, then those known from
/// writing, then the reconstructed ones, each before the language it comes
/// from and the proto-language last. The history of each is in its chapter.
#[test]
fn the_book_goes_back_in_time() {
    let mut kinds = BTreeSet::new();
    for (seed, r) in records(60).iter().enumerate() {
        let tex = conlang_publisher::pamphlet_tex(r).expect("renders");
        let at = |label: String| {
            let place = tex.find(&format!("\\label{{{label}}}"));
            place.unwrap_or_else(|| panic!("seed {seed}: no {label}"))
        };
        let view = view::build(r);
        let nodes: Vec<_> = view.nodes().collect();
        assert_eq!(nodes.len() + 1, r.root.nodes().len(), "seed {seed}");
        let mut chapters: Vec<usize> = Vec::new();
        for n in &nodes {
            let chapter = at(format!("ch:{}", n.key));
            assert!(chapter < at(format!("ch:{}", n.parent_key)), "seed {seed}");
            chapters.push(chapter);
        }
        chapters.push(at("ch:proto".to_owned()));
        assert!(chapters.is_sorted(), "seed {seed}");
        for (n, bounds) in nodes.iter().zip(chapters.windows(2)) {
            let history = at(format!("sec:{}-history", n.key));
            assert!((bounds[0]..bounds[1]).contains(&history), "seed {seed}");
            // Only a language that comes after another leans on it.
            if let Some(c) = &n.language.compared {
                assert_eq!(n.status, "ancestor", "seed {seed}");
                assert!(at(format!("ch:{}", c.key)) < bounds[0], "seed {seed}");
            }
        }
        // The evidence for the reconstructions stands before them.
        let last = view.parts.last().expect("there are parts");
        let compared = at("ch:comparative".to_owned());
        assert!(chapters[chapters.len() - 1 - last.nodes.len()] > compared);
        let order: Vec<u8> = view.parts.iter().map(|p| p.evidence as u8).collect();
        assert!(order.is_sorted(), "seed {seed}");
        kinds.extend(order);
    }
    assert_eq!(kinds.len(), 3, "every kind of evidence occurs");
}

/// Unstarred forms in a history are forms of the daughter: its own phonemic
/// ones, or bracketed pronunciations. An ancestor of a branch is reconstructed,
/// and has none.
#[test]
fn unstarred_forms_are_the_daughters() {
    fn check(seed: usize, r: &FamilyRecord, parent: &LanguageNode, seen: &mut [usize; 2]) {
        for node in &parent.children {
            let history = node.history.as_ref().expect("history");
            let view = build(r, &parent.language, node, history, &str::to_owned);
            let lexemes = &node.language.lexicon.lexemes;
            let forms: BTreeSet<String> = lexemes.iter().map(|l| l.form.to_string()).collect();
            let steps = view.laws.iter().flat_map(|l| &l.examples);
            for s in steps.chain(&view.derivations).flat_map(|d| &d.steps) {
                let bracketed = s.form.starts_with('[');
                if s.attested && !bracketed {
                    assert!(
                        forms.contains(&s.form),
                        "seed {seed} {}: {}",
                        node.id,
                        s.form
                    );
                }
                let reconstructed = !node.children.is_empty();
                assert!(
                    if reconstructed {
                        !s.attested
                    } else {
                        s.attested || !bracketed
                    },
                    "seed {seed} {}: {}",
                    node.id,
                    s.form
                );
                seen[usize::from(bracketed)] += usize::from(s.attested);
            }
            check(seed, r, node, seen);
        }
    }
    let mut seen = [0; 2];
    for (seed, r) in records(20).iter().enumerate() {
        check(seed, r, &r.root, &mut seen);
    }
    assert!(seen.iter().all(|&n| n > 0), "both kinds occur: {seen:?}");
}

/// The word given for the order of two laws shows what it is said to: the
/// laws that are said to have changed it did, and the other did not.
#[test]
fn arguments_show_what_they_say() {
    let mut seen = BTreeSet::new();
    for (seed, r) in records(20).iter().enumerate() {
        for node in view::build(r).nodes() {
            for a in &node.notes.arguments {
                let at = format!("seed {seed} {} {} < {}", node.key, a.earlier, a.later);
                assert!(a.earlier < a.later, "{at}");
                let word = a.word.as_ref().unwrap_or_else(|| panic!("{at}: no word"));
                let by: BTreeSet<usize> = word.steps.iter().filter_map(|s| s.law).collect();
                let applied = (by.contains(&a.earlier), by.contains(&a.later));
                let expected = match a.kind {
                    "feeds" | "counterbleeds" => (true, true),
                    "bleeds" => (true, false),
                    _ => (false, true),
                };
                assert_eq!(applied, expected, "{at}: {}", a.kind);
                seen.insert(a.kind);
            }
        }
    }
    assert_eq!(seen.len(), 4, "every kind occurs: {seen:?}");
}

/// The tables that set the grammars side by side have a cell for every
/// language, and list a marker only if two of them have one.
#[test]
fn grammars_are_compared_in_full() {
    for (seed, r) in records(20).iter().enumerate() {
        let c = view::build(r).comparative;
        let width = c.languages.len() + 1;
        let p = &c.profile;
        let tables = [&p.traits, &p.pronouns, &p.numerals, &p.markers];
        for row in tables.into_iter().flatten() {
            assert_eq!(row.cells.len(), width, "seed {seed}: {}", row.label);
        }
        assert!(
            p.traits
                .iter()
                .all(|t| t.cells.iter().all(|c| !c.is_empty()))
        );
        assert!(
            !p.pronouns.is_empty() && p.numerals.len() == 10,
            "seed {seed}"
        );
        for row in &p.markers {
            let overt = row.cells.iter().filter(|c| !c.is_empty() && *c != "∅");
            assert!(overt.count() >= 2, "seed {seed}: {}", row.label);
        }
    }
}

/// A command or a verbal noun is not a form of a person or a tense, and
/// stands beside the tables of those and not in them.
#[test]
fn forms_that_are_not_finite_stand_outside_the_tables() {
    let mut listed = 0;
    for (seed, r) in records(20).iter().enumerate() {
        for node in view::build(r).nodes() {
            for p in &node.language.paradigms {
                for t in &p.tables {
                    let header = &t.table.header;
                    assert!(
                        !header.iter().any(|h| h == "IMP" || h == "VN"),
                        "seed {seed} {}: {header:?}",
                        node.key
                    );
                }
                let commands = p.others.iter().filter(|o| o.grams == ["IMP"]);
                listed += commands.count();
            }
        }
    }
    assert!(listed > 0);
}

/// The template of a word class has each category that affixes mark once.
#[test]
fn affix_templates_name_a_category_once() {
    let mut seen = 0;
    for (seed, r) in records(20).iter().enumerate() {
        for node in view::build(r).nodes() {
            for t in &node.language.inflection.templates {
                let all: Vec<&String> = t.before.iter().chain(&t.after).collect();
                let distinct: BTreeSet<_> = t.after.iter().collect();
                assert!(all.len() >= 2, "seed {seed} {}: {}", node.key, t.host);
                assert_eq!(distinct.len(), t.after.len(), "seed {seed} {}", node.key);
                seen += 1;
            }
        }
    }
    assert!(seen > 0);
}
