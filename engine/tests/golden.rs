//! Golden seeds: the record for each seed in `golden/seeds.txt` is
//! snapshotted under `golden/records/`, in full for those marked `full` and
//! as a hash and a summary for the others. Any change to the engine's output
//! fails here until it is reviewed (`cargo insta review`). Accept only
//! intended changes, one snapshot at a time.

use std::fmt::Write as _;

use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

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

/// The size and hash of a record, and what each of its languages has.
fn summary(seed: u64, record: &FamilyRecord, json: &str) -> String {
    let (n, h) = (json.len(), hash(json.as_bytes()));
    let mut out = format!("seed {seed}: {n} bytes {h:016x}\n");
    for node in record.root.nodes() {
        let l = &node.language;
        let inventory = &l.phonology.inventory;
        let history = node.history.as_ref();
        writeln!(
            out,
            "  {:5} {}: {} consonants, {} vowels, {} lexemes, {} exponents, \
             {} laws, {} lexical and {} grammatical changes",
            node.id,
            l.name,
            inventory.consonants.len(),
            inventory.vowels.len(),
            l.lexicon.lexemes.len(),
            l.grammar.morphology.exponents.len(),
            history.map_or(0, |h| h.sound_changes.len()),
            history.map_or(0, |h| h.lexical_changes.len()),
            history.map_or(0, |h| h.grammar_changes.len()),
        )
        .expect("writing to a string");
    }
    out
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
fn golden_records() {
    let cat = Catalogue::load_default().expect("data loads");
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("../../golden/records");
    settings.set_prepend_module_to_snapshot(false);
    // Check every seed before failing, so a review sees all changes at once.
    let mut changed = Vec::new();
    let records = for_seeds(|seed| {
        let record = generate(Seed(seed), &cat);
        let json = record.to_json().expect("serializes");
        (summary(seed, &record, &json), json)
    });
    let mut summaries = String::new();
    for (seed, full, (summary, json)) in records {
        if !full {
            summaries.push_str(&summary);
            continue;
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            settings.bind(|| insta::assert_snapshot!(format!("seed-{seed}"), json));
        }));
        if result.is_err() {
            changed.push(seed);
        }
    }
    settings.bind(|| insta::assert_snapshot!("summaries", summaries));
    assert!(
        changed.is_empty(),
        "golden records changed for seeds {changed:?}; review with `cargo insta review`"
    );
}
