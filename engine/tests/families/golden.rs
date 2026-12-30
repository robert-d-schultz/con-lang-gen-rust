//! Golden records: a digest of the record of each seed in
//! `golden/seeds.txt`, part by part, is kept in `golden/records.snap`. Any
//! change to the engine's output fails here, and the lines that differ say
//! in which parts of which languages it is. See `golden/README.md`.

use conlang_engine::FamilyRecord;
use conlang_engine::record::LanguageNode;
use serde::Serialize;
use serde_json::Value;

use crate::seeds::{check_golden, digest, golden_seeds};
use crate::threads::side_by_side;
use crate::with_record;

/// A line for each field of `value`, except those in `apart`.
fn fields(seed: u64, of: &str, value: &impl Serialize, apart: &[&str]) -> String {
    let Value::Object(fields) = serde_json::to_value(value).expect("serializes") else {
        panic!("{of} has no fields");
    };
    let told = fields.iter().filter(|(k, _)| !apart.contains(&k.as_str()));
    told.map(|(k, v)| digest(seed, format!("{of} {k}"), &v.to_string()))
        .collect()
}

fn node_digest(seed: u64, node: &LanguageNode) -> String {
    let l = &node.language;
    let (inventory, history) = (&l.phonology.inventory, node.history.as_ref());
    let counts = format!(
        "{seed} {}: {}, {} consonants, {} vowels, {} lexemes, {} exponents, \
         {} laws, {} lexical and {} grammatical changes\n",
        node.id,
        l.name,
        inventory.consonants.len(),
        inventory.vowels.len(),
        l.lexicon.lexemes.len(),
        l.grammar.morphology.exponents.len(),
        history.map_or(0, |h| h.sound_changes.len()),
        history.map_or(0, |h| h.lexical_changes.len()),
        history.map_or(0, |h| h.grammar_changes.len()),
    );
    let own = fields(seed, &node.id, node, &["id", "language", "children"]);
    counts + &own + &fields(seed, &node.id, l, &["name"])
}

fn record_digest(seed: u64, record: &FamilyRecord, json: &str) -> String {
    let mut out = digest(seed, "record", json);
    out += &fields(seed, "family", record, &["root"]);
    out.extend(record.root.nodes().iter().map(|n| node_digest(seed, n)));
    out
}

#[test]
fn golden_records() {
    let (digests, files): (Vec<String>, Vec<_>) = side_by_side(&golden_seeds(), |&seed| {
        with_record(seed, |record| {
            let json = record.to_json().expect("serializes");
            let digest = record_digest(seed, record, &json);
            (digest, (format!("seed-{seed}.json"), json))
        })
    })
    .into_iter()
    .unzip();
    check_golden("records", &digests.concat(), &files);
}
