//! The records that the tests of both crates read. `check.sh` sets what is
//! in the environment here (docs/TESTING.md); without it, every family is
//! generated and every seed is looked at.

use std::path::PathBuf;

use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

/// The number in an environment variable, if it is set.
fn number(name: &str) -> Option<u64> {
    let text = std::env::var(name).ok()?;
    Some(
        text.parse()
            .unwrap_or_else(|_| panic!("{name} is a number")),
    )
}

/// How many of the first `n` seeds to look at: no more than `CHECK_SEEDS`.
pub fn few(n: u64) -> u64 {
    number("CHECK_SEEDS").map_or(n, |most| n.min(most))
}

/// Whether the seeds are all there, so that even what is rare must have
/// turned up in one of them.
pub fn all_seeds() -> bool {
    number("CHECK_SEEDS").is_none()
}

/// The record of a seed, which is the same for the same sources. They are
/// kept in the folder `RECORDS`, whose name must say what the engine and its
/// data were. With `RECORDS_FRESH` they are only written there.
pub fn record(seed: u64, cat: &Catalogue) -> FamilyRecord {
    let Some(folder) = std::env::var_os("RECORDS").map(PathBuf::from) else {
        return generate(Seed(seed), cat);
    };
    let file = folder.join(format!("{seed}.json"));
    if std::env::var_os("RECORDS_FRESH").is_none()
        && let Ok(json) = std::fs::read_to_string(&file)
    {
        return serde_json::from_str(&json).expect("a kept record parses");
    }
    let record = generate(Seed(seed), cat);
    let json = record.to_json().expect("serializes");
    // Another test may be writing the same record: each writes its own file,
    // and moves it into its place when it is whole.
    let thread = format!("{:?}", std::thread::current().id());
    let thread = thread.replace(|c: char| !c.is_ascii_digit(), "");
    let part = folder.join(format!("{seed}.{}.{thread}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder for the records");
    std::fs::write(&part, json).expect("written");
    if std::fs::rename(&part, &file).is_err() {
        let _ = std::fs::remove_file(&part);
    }
    record
}
