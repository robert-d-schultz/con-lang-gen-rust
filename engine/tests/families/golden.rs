//! Golden seeds: the record for each seed in `golden/seeds.txt` is
//! snapshotted under `golden/records/`, in full for those marked `full` and
//! as a hash and a summary for the others. Any change to the engine's output
//! fails here until it is reviewed (`cargo insta review`). Accept only
//! intended changes, one snapshot at a time.

use std::fmt::Write as _;

use conlang_engine::{FamilyRecord, Seed, generate};

use conlang_engine::rng::fnv1a64;

use crate::catalogue;
use crate::seeds::golden_seeds;
use crate::threads::side_by_side;

/// The size and hash of a record, and what each of its languages has.
fn summary(seed: u64, record: &FamilyRecord, json: &str) -> String {
    let (n, h) = (json.len(), fnv1a64(json.as_bytes()));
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

#[test]
fn golden_records() {
    let cat = catalogue();
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("../../../golden/records");
    settings.set_prepend_module_to_snapshot(false);
    // Check every seed before failing, so a review sees all changes at once.
    let mut changed = Vec::new();
    let seeds = golden_seeds();
    let records = side_by_side(&seeds, |&(seed, _)| {
        let record = generate(Seed(seed), cat);
        let json = record.to_json().expect("serializes");
        (summary(seed, &record, &json), json)
    });
    let mut summaries = String::new();
    for ((seed, full), (summary, json)) in seeds.into_iter().zip(records) {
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
