//! The tests over whole families: the golden seeds, the invariants, the
//! scholarship and the writing. They are one program, so that the families
//! are generated once for all of them.

use std::sync::OnceLock;

use conlang_engine::{Catalogue, FamilyRecord};

mod golden;
mod invariants;
#[path = "../support/records.rs"]
mod records;
mod scholarship;
#[path = "../support/seeds.rs"]
mod seeds;
#[path = "../support/threads.rs"]
mod threads;
mod writing;

use records::{few, record};
use threads::side_by_side;

/// How many families, from seed 0 on, are kept for all the tests.
const KEPT: u64 = 80;

fn catalogue() -> &'static Catalogue {
    static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| Catalogue::load_default().expect("data loads"))
}

/// Makes something of each seed, on as many threads as there are cores.
fn each_seed<T: Send>(seeds: std::ops::Range<u64>, make: impl Fn(u64) -> T + Sync) -> Vec<T> {
    side_by_side(&seeds.collect::<Vec<_>>(), |s| make(*s))
}

/// The record of a seed below [`KEPT`], made when it is first asked for.
fn kept(seed: u64) -> Option<&'static FamilyRecord> {
    static RECORDS: [OnceLock<FamilyRecord>; KEPT as usize] =
        [const { OnceLock::new() }; KEPT as usize];
    let cell = RECORDS.get(usize::try_from(seed).ok()?)?;
    Some(cell.get_or_init(|| record(seed, catalogue())))
}

/// The records of the first `n` seeds, of those that are kept, or of a few.
fn records(n: u64) -> Vec<&'static FamilyRecord> {
    each_seed(0..few(n), |s| {
        kept(s).expect("only a few families are kept")
    })
}

/// Makes something of a seed's record, which is generated for it alone if it
/// is not one of those kept.
fn with_record<T>(seed: u64, make: impl FnOnce(&FamilyRecord) -> T) -> T {
    match kept(seed) {
        Some(r) => make(r),
        None => make(&record(seed, catalogue())),
    }
}

/// Gives each seed's record to `check`.
fn for_each_record(seeds: std::ops::Range<u64>, check: impl Fn(u64, &FamilyRecord) + Sync) {
    each_seed(seeds, |seed| with_record(seed, |r| check(seed, r)));
}
