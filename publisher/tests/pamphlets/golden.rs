//! Golden pamphlets: a digest of the LaTeX source for each seed in
//! `golden/seeds.txt`, section by section, is kept in `golden/tex.snap`. The
//! records are guarded by the engine's golden test; a change here with no
//! change there is a publisher change. See `golden/README.md`.

use std::collections::BTreeSet;

use conlang_engine::FamilyRecord;
use conlang_engine::grammar::terms::{Category, Host};
use conlang_engine::history::GrammarEvent;
use conlang_engine::phonology::word::Word;
use conlang_engine::record::LanguageNode;
use conlang_publisher::history_view::build;
use conlang_publisher::past_form::PastForms;

use crate::records::all_seeds;
use crate::seeds::{check_golden, digest, golden_seeds};
use crate::threads::side_by_side;
use crate::{Family, each_family, families};

/// What a chapter or section that begins with this line is called: its
/// label, or its title if it has none.
fn heading(line: &str) -> Option<&str> {
    let rest = ["\\chapter", "\\section"]
        .iter()
        .find_map(|c| line.strip_prefix(c))?;
    let named = match rest.split_once("\\label{") {
        Some((_, label)) => label,
        None => rest.split_once('{')?.1,
    };
    named.split('}').next()
}

/// A line for each section of a book, and for what comes before the first.
fn tex_digest(seed: u64, tex: &str) -> String {
    let (mut out, mut name, mut start, mut at) = (String::new(), "front", 0, 0);
    for line in tex.split_inclusive('\n') {
        if let Some(next) = heading(line) {
            out += &digest(seed, name, &tex[start..at]);
            (name, start) = (next, at);
        }
        at += line.len();
    }
    out + &digest(seed, name, &tex[start..])
}

#[test]
fn golden_pamphlets() {
    let (digests, files): (Vec<String>, Vec<_>) = each_family(&golden_seeds(), |f| {
        let (seed, tex) = (f.record.seed.0, f.tex());
        let file = (format!("seed-{seed}.tex"), tex.to_owned());
        (tex_digest(seed, tex), file)
    })
    .into_iter()
    .unzip();
    check_golden("tex", &digests.concat(), &files);
}

/// Checks that braces balance and that every `\begin{x}` has its `\end{x}`.
/// LaTeX is not installed everywhere tests run, so this is the cheap check
/// that catches most template mistakes.
pub fn structure_ok(tex: &str) -> Result<(), String> {
    // TeX reads the letters after a command as part of its name.
    for command in ["\\into", "\\from", "\\textdegree"] {
        let mut after = tex.split(command).skip(1);
        if let Some(rest) = after.find(|r| r.starts_with(char::is_alphabetic)) {
            let word: String = rest.chars().take(20).collect();
            return Err(format!("{command} runs into {word}"));
        }
    }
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
fn links_ok(f: &Family) -> Result<(), String> {
    let (tex, r) = (f.tex(), &f.record);
    let mut labels = BTreeSet::new();
    let examples = arguments(tex, "exlabel").into_iter();
    for l in arguments(tex, "label").into_iter().chain(examples) {
        if !labels.insert(l) {
            return Err(format!("two places are labelled {l}"));
        }
    }
    if let Some(l) = arguments(tex, "ref").iter().find(|l| !labels.contains(*l)) {
        return Err(format!("nothing is labelled {l}"));
    }
    let index = &f.view().index;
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

/// The records of the first `n` seeds.
fn records(n: u64) -> Vec<&'static FamilyRecord> {
    families(n).into_iter().map(|f| &f.record).collect()
}

#[test]
fn pamphlets_are_well_formed_and_deterministic() {
    side_by_side(&families(60), |f| {
        let (r, tex) = (&f.record, f.tex());
        let seed = r.seed.0;
        if let Err(e) = structure_ok(tex) {
            panic!("seed {seed}: {e}");
        }
        if let Err(e) = links_ok(f) {
            panic!("seed {seed}: {e}");
        }
        assert!(
            !tex.contains("((("),
            "seed {seed}: unrendered template syntax"
        );
        // A backslash is printed only in a gloss, before the label of what a
        // change of the stem marks (`carry\PSB`). Any other is markup that was
        // escaped as if it were text.
        for line in tex.lines() {
            for after in line.split("\\textbackslash{}").skip(1) {
                let label =
                    after.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit());
                assert!(label, "seed {seed}: markup in the text: {line}");
            }
        }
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
    for (seed, f) in families(60).into_iter().enumerate() {
        let (r, tex) = (&f.record, f.tex());
        let at = |label: String| {
            let place = tex.find(&format!("\\label{{{label}}}"));
            place.unwrap_or_else(|| panic!("seed {seed}: no {label}"))
        };
        let view = f.view();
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
    for (seed, f) in families(20).iter().enumerate() {
        for node in f.view().nodes() {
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
    for (seed, f) in families(20).iter().enumerate() {
        let c = &f.view().comparative;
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
            let overt = row.cells.iter().filter(|c| !c.is_empty() && *c != "Ø");
            assert!(overt.count() >= 2, "seed {seed}: {}", row.label);
        }
    }
}

/// A command or a verbal noun is not a form of a person or a tense, and
/// stands beside the tables of those and not in them.
#[test]
fn forms_that_are_not_finite_stand_outside_the_tables() {
    let mut listed = 0;
    for (seed, f) in families(20).iter().enumerate() {
        for node in f.view().nodes() {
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
    for (seed, f) in families(20).iter().enumerate() {
        for node in f.view().nodes() {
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

/// The forms that the histories cite are those that the engine noted when
/// the change happened. A word that no law of the log changed may differ, as
/// one does that was lost later or whose stress or tone shifted.
#[test]
fn words_are_cited_as_they_were() {
    let (mut same, mut told) = (0, 0);
    for f in families(40) {
        for (parent, child) in branches(&f.record) {
            let Some(history) = &child.history else {
                continue;
            };
            let past = PastForms::new(&parent.language, &child.language, history);
            for c in &history.grammar_changes {
                let GrammarEvent::Grammaticalized { innovations, .. } = &c.event else {
                    continue;
                };
                for i in innovations {
                    let (Some(source), Some(word)) = (&i.source, &i.word) else {
                        continue;
                    };
                    told += 1;
                    let cited = past.of(source.lexeme, c.epoch);
                    // The engine notes a word as it was said, allophones and
                    // all.
                    let sounds = |w: &str| w.parse::<Word>().expect("a word").segments();
                    let phonemes = history.phonemic(&word.segments());
                    if cited == Some(word.to_string())
                        || cited.as_deref().map(sounds) == Some(phonemes)
                    {
                        same += 1;
                        continue;
                    }
                    let mut laws = history.sound_changes.iter().flat_map(|l| &l.affected);
                    assert!(
                        laws.all(|a| a.lexeme != source.lexeme),
                        "seed {} {}: {cited:?} for {word}",
                        f.record.seed.0,
                        child.id
                    );
                }
            }
        }
    }
    assert!(
        !all_seeds() || (told > 100 && same * 100 > told * 97),
        "{same} of {told}"
    );
}

/// Every language but the first, with its parent.
fn branches(r: &FamilyRecord) -> Vec<(&LanguageNode, &LanguageNode)> {
    let nodes = r.root.nodes().into_iter();
    nodes
        .flat_map(|parent| parent.children.iter().map(move |c| (parent, c)))
        .collect()
}

/// Where nouns have cases and numbers, their first table has the cases in
/// the rows and the numbers in the columns, and no other has the forms for a
/// possessor among them.
#[test]
fn nouns_have_cases_by_numbers() {
    let mut seen = 0;
    for f in families(20) {
        let languages = f.record.root.nodes();
        for node in f.view().nodes() {
            let node_of = languages
                .iter()
                .find(|n| n.id == node.key || (n.id == "proto" && node.language.root));
            let Some(node_of) = node_of else { continue };
            let systems = &node_of.language.grammar.morphology;
            let values = |category| {
                let mut all = systems.host_categories(Host::Noun).into_iter();
                let found = all.find(|s| s.category == category);
                found.map(|s| s.values.iter().map(|g| g.0.as_str()).collect::<Vec<_>>())
            };
            let (Some(cases), Some(numbers)) = (values(Category::Case), values(Category::Number))
            else {
                continue;
            };
            for p in node.language.paradigms.iter().filter(|p| p.host == "noun") {
                let Some(first) = p.tables.first() else {
                    continue;
                };
                let at = format!("seed {} {}: {first:?}", f.record.seed.0, node.key);
                let head = &first.table.header;
                assert!(head.iter().all(|h| numbers.contains(&h.as_str())), "{at}");
                let mut rows = first.table.rows.iter();
                assert!(rows.all(|r| cases.contains(&r.label.as_str())), "{at}");
                seen += 1;
            }
        }
    }
    assert!(seen > 30, "{seen}");
}

/// Many clusters are a table, which with the list of the longer ones has
/// each cluster once.
#[test]
fn clusters_are_listed_or_tabulated() {
    let mut tables = 0;
    for f in families(20) {
        for node in f.view().nodes() {
            for all in [&node.language.onset_clusters, &node.language.coda_clusters] {
                let rows = all.table.iter().flat_map(|t| &t.rows);
                let filled = rows.map(|r| r.cells.iter().filter(|c| !c.is_empty()).count());
                let pairs: usize = filled.sum();
                assert_eq!(pairs + all.listed.len(), all.count, "{}", node.key);
                assert!(all.table.is_none() || pairs > 12, "{}: {pairs}", node.key);
                tables += usize::from(all.table.is_some());
            }
        }
    }
    assert!(tables > 10, "{tables}");
}

/// What the book tells of the time before the first texts names evidence
/// from the record, and leaves out the attacks that took no land.
#[test]
fn early_events_name_their_evidence() {
    let (mut early, mut late) = (0, 0);
    for f in families(40) {
        let world = &f.view().world;
        let texts = world.first_texts.as_ref().map_or(0, |t| t.date_bp);
        for s in &world.stories {
            assert_eq!(s.inferred, s.date_bp > texts, "seed {}", f.record.seed.0);
            if s.inferred {
                assert!(s.raid.is_none(), "seed {}: {s:?}", f.record.seed.0);
                let mut arrivals = s.arrivals.iter();
                assert!(arrivals.all(|a| !a.evidence.is_empty() && a.ended.is_none()));
                early += 1;
            } else {
                late += 1;
            }
        }
    }
    assert!(
        !all_seeds() || (early > 40 && late > 40),
        "{early} and {late}"
    );
}
