//! Golden pamphlets: the LaTeX source for each seed in `golden/seeds.txt` is
//! snapshotted under `golden/tex/`. The records themselves are guarded by
//! the engine's golden test; a change here with no change there is a
//! publisher change. Review with `cargo insta review`, one snapshot at a time.

use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

fn seeds() -> Vec<u64> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../golden/seeds.txt");
    std::fs::read_to_string(path)
        .expect("golden/seeds.txt exists")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.parse().expect("a seed per line"))
        .collect()
}

/// The record as the publisher sees it: through its JSON.
fn record(seed: u64, cat: &Catalogue) -> FamilyRecord {
    let json = generate(Seed(seed), cat).to_json().expect("serializes");
    serde_json::from_str(&json).expect("the record parses")
}

#[test]
fn golden_pamphlets() {
    let cat = Catalogue::load_default().expect("data loads");
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("../../golden/tex");
    settings.set_prepend_module_to_snapshot(false);
    let mut changed = Vec::new();
    for seed in seeds() {
        let tex = conlang_publisher::pamphlet_tex(&record(seed, &cat)).expect("renders");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            settings.bind(|| insta::assert_snapshot!(format!("seed-{seed}"), tex));
        }));
        if result.is_err() {
            changed.push(seed);
        }
    }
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

/// The records of seeds `0..n`, each through its JSON, generated on as
/// many threads as there are cores.
fn records(n: u64, cat: &Catalogue) -> Vec<FamilyRecord> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get() as u64);
    let mut out: Vec<(u64, FamilyRecord)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    (t..n)
                        .step_by(threads as usize)
                        .map(|seed| (seed, record(seed, cat)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("generation does not panic"))
            .collect()
    });
    out.sort_by_key(|(seed, _)| *seed);
    out.into_iter().map(|(_, r)| r).collect()
}

#[test]
fn pamphlets_are_well_formed_and_deterministic() {
    let cat = Catalogue::load_default().expect("data loads");
    for (seed, r) in records(60, &cat).iter().enumerate() {
        let tex = conlang_publisher::pamphlet_tex(r).expect("renders");
        if let Err(e) = structure_ok(&tex) {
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
    }
}
