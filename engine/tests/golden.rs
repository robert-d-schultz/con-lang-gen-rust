//! Golden seeds: the full record for each seed in `golden/seeds.txt` is
//! snapshotted under `golden/records/`. Any change to the engine's output
//! fails here until it is reviewed (`cargo insta review`). Accept only
//! intended changes, one snapshot at a time.

use conlang_engine::{Catalogue, Seed, generate};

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

/// Makes something of each seed, on a thread each: there are only ten.
fn for_seeds<T: Send>(make: impl Fn(u64) -> T + Sync) -> Vec<(u64, T)> {
    std::thread::scope(|scope| {
        let make = &make;
        let handles: Vec<_> = seeds()
            .into_iter()
            .map(|seed| (seed, scope.spawn(move || make(seed))))
            .collect();
        handles
            .into_iter()
            .map(|(seed, h)| (seed, h.join().expect("generation does not panic")))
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
    let records = for_seeds(|seed| generate(Seed(seed), &cat).to_json().expect("serializes"));
    for (seed, json) in records {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            settings.bind(|| insta::assert_snapshot!(format!("seed-{seed}"), json));
        }));
        if result.is_err() {
            changed.push(seed);
        }
    }
    assert!(
        changed.is_empty(),
        "golden records changed for seeds {changed:?}; review with `cargo insta review`"
    );
}
