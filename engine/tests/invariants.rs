//! Invariants from DESIGN.md "Testing and validation", checked over many
//! seeds.

use std::collections::BTreeSet;

use conlang_engine::generate::occurring_segments;
use conlang_engine::history::replay;
use conlang_engine::record::LanguageNode;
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

/// Every node of the tree, parent before children.
fn nodes(node: &LanguageNode) -> Vec<&LanguageNode> {
    let mut out = vec![node];
    for c in &node.children {
        out.extend(nodes(c));
    }
    out
}

#[test]
fn every_form_satisfies_phonotactics() {
    let cat = catalogue();
    for seed in 0..60 {
        let record = generate(Seed(seed), &cat);
        for node in nodes(&record.root) {
            let id = &node.id;
            let lang = &node.language;
            let pt = &lang.phonology.phonotactics;
            for l in &lang.lexicon.lexemes {
                assert!(
                    pt.word_ok(&l.form),
                    "seed {seed} {id}: /{}/ ({:?})",
                    l.form,
                    l.concepts
                );
            }
            for p in &lang.grammar.paradigms {
                for c in &p.cells {
                    for w in &c.words {
                        assert!(pt.word_ok(w), "seed {seed} {id}: paradigm form /{w}/");
                    }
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
        for node in nodes(&record.root) {
            let id = &node.id;
            let lang = &node.language;
            let inventory: BTreeSet<_> = lang.phonology.inventory.all().collect();
            let occurring = occurring_segments(&lang.lexicon, &lang.grammar);
            assert_eq!(inventory, occurring, "seed {seed} {id}");
            let pt = &lang.phonology.phonotactics;
            assert!(
                inventory.contains(&pt.epenthetic_vowel),
                "seed {seed} {id}: epenthetic vowel"
            );
        }
    }
}

/// Replaying a node's change log from its parent reproduces the node, and
/// the log's last form of each lexeme is the node's form.
#[test]
fn replaying_the_log_reproduces_the_daughter() {
    let cat = catalogue();
    for seed in 0..60 {
        let record = generate(Seed(seed), &cat);
        for parent in nodes(&record.root) {
            for child in &parent.children {
                let id = &child.id;
                let history = child.history.as_ref().expect("a child has a history");
                let lang = &child.language;
                let replayed = replay(
                    &parent.language,
                    history,
                    &lang.phonology.phonotactics,
                    &lang.phonology.prosody,
                );
                assert_eq!(replayed.len(), lang.lexicon.lexemes.len());
                for ((rid, form), l) in replayed.iter().zip(&lang.lexicon.lexemes) {
                    assert_eq!(*rid, l.id, "seed {seed} {id}");
                    assert_eq!(form.as_ref(), Some(&l.form), "seed {seed} {id}");
                }
                let mut last = std::collections::BTreeMap::new();
                for change in &history.sound_changes {
                    assert!(!change.affected.is_empty(), "seed {seed} {id}: idle law");
                    for a in &change.affected {
                        assert_ne!(a.before.phonemes(), a.after.phonemes());
                        // The laws' output, with sounds that are still
                        // allophones mapped back to their phonemes.
                        last.insert(a.lexeme, history.phonemic(&a.after.segments()));
                    }
                }
                for l in &lang.lexicon.lexemes {
                    if let Some(p) = last.get(&l.id) {
                        assert_eq!(*p, l.form.segments(), "seed {seed} {id}: {:?}", l.id);
                    }
                }
                let names: BTreeSet<&str> = history
                    .sound_changes
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect();
                assert_eq!(names.len(), history.sound_changes.len(), "a law repeats");
            }
        }
    }
}

#[test]
fn allophones_are_not_phonemes() {
    use conlang_engine::history::SplitOutcome;
    let cat = catalogue();
    for seed in 0..60 {
        let record = generate(Seed(seed), &cat);
        for parent in nodes(&record.root) {
            for child in &parent.children {
                let history = child.history.as_ref().expect("a child has a history");
                let inventory: BTreeSet<_> = child.language.phonology.inventory.all().collect();
                let splits = history
                    .sound_changes
                    .iter()
                    .filter_map(|c| c.split.as_ref())
                    .chain(history.inherited.iter().map(|i| &i.split));
                for s in splits {
                    for p in &s.sounds {
                        if s.outcome == SplitOutcome::Allophonic {
                            assert!(
                                !inventory.contains(&p.to),
                                "seed {seed} {}: [{}] is an allophone",
                                child.id,
                                p.to
                            );
                            assert!(inventory.contains(&p.from), "seed {seed}: /{}/", p.from);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn every_seed_has_a_daughter_with_sound_changes() {
    let cat = catalogue();
    for seed in 0..60 {
        let record = generate(Seed(seed), &cat);
        let daughter = record.root.children.first().expect("one daughter");
        let history = daughter.history.as_ref().expect("history");
        assert!(
            history.sound_changes.len() >= 2,
            "seed {seed}: only {} laws",
            history.sound_changes.len()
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
