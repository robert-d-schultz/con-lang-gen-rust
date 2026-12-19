//! Invariants from DESIGN.md "Testing and validation", checked over many
//! seeds.

use std::collections::BTreeSet;

use conlang_engine::generate::occurring_segments;
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

fn catalogue() -> Catalogue {
    Catalogue::load_default().expect("data loads")
}

#[test]
fn same_seed_gives_byte_identical_records() {
    let cat = catalogue();
    for seed in [0, 1, 99, u64::MAX] {
        let a = generate(Seed(seed), &cat).to_json().unwrap();
        let b = generate(Seed(seed), &cat).to_json().unwrap();
        assert_eq!(a, b, "seed {seed}");
    }
}

#[test]
fn different_seeds_give_different_records() {
    let cat = catalogue();
    let a = generate(Seed(1), &cat).to_json().unwrap();
    let b = generate(Seed(2), &cat).to_json().unwrap();
    assert_ne!(a, b);
}

#[test]
fn every_form_satisfies_phonotactics() {
    let cat = catalogue();
    for seed in 0..60 {
        let record = generate(Seed(seed), &cat);
        let lang = &record.root.language;
        let pt = &lang.phonology.phonotactics;
        for l in &lang.lexicon.lexemes {
            assert!(
                pt.word_ok(&l.form),
                "seed {seed}: /{}/ ({:?})",
                l.form,
                l.concepts
            );
        }
        for p in &lang.grammar.paradigms {
            for c in &p.cells {
                for w in &c.words {
                    assert!(pt.word_ok(w), "seed {seed}: paradigm form /{w}/");
                }
            }
        }
    }
}

#[test]
fn inventory_is_exactly_the_occurring_segments() {
    let cat = catalogue();
    for seed in 0..60 {
        let record = generate(Seed(seed), &cat);
        let lang = &record.root.language;
        let inventory: BTreeSet<_> = lang.phonology.inventory.all().collect();
        let occurring = occurring_segments(&lang.lexicon, &lang.grammar);
        assert_eq!(inventory, occurring, "seed {seed}");
        let pt = &lang.phonology.phonotactics;
        assert!(
            inventory.contains(&pt.epenthetic_vowel),
            "seed {seed}: epenthetic vowel"
        );
    }
}

#[test]
fn records_round_trip_through_json() {
    let cat = catalogue();
    for seed in 0..10 {
        let record = generate(Seed(seed), &cat);
        let json = record.to_json().unwrap();
        let back: FamilyRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(back, record, "seed {seed}");
        assert_eq!(back.to_json().unwrap(), json);
    }
}

/// The checked-in schema must match the record types. Regenerate it with
/// `cargo run -p conlang-engine -- schema --out schema/family-record.schema.json`.
#[test]
fn schema_file_is_current() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../schema/family-record.schema.json");
    let on_disk = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let generated = FamilyRecord::schema_json().unwrap();
    assert!(
        on_disk == generated,
        "schema/family-record.schema.json is out of date; regenerate it with\n  cargo run -p conlang-engine -- schema --out schema/family-record.schema.json"
    );
}
