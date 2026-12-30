//! The tests over whole families: the golden seeds, the invariants, the
//! scholarship and the writing. They are one program, so that the families
//! are generated once for all of them.

use std::sync::OnceLock;

use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};

mod golden;
mod invariants;
mod scholarship;
#[path = "../support/seeds.rs"]
mod seeds;
#[path = "../support/threads.rs"]
mod threads;
mod writing;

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

/// The records of the first `n` seeds, of those that are kept.
fn records(n: u64) -> &'static [FamilyRecord] {
    static RECORDS: OnceLock<Vec<FamilyRecord>> = OnceLock::new();
    let all = RECORDS.get_or_init(|| each_seed(0..KEPT, |s| generate(Seed(s), catalogue())));
    let n = usize::try_from(n).expect("few seeds");
    assert!(n <= all.len(), "only {KEPT} families are kept");
    &all[..n]
}

/// Gives each seed's record to `check`, without keeping more records than
/// are kept already.
fn for_each_record(seeds: std::ops::Range<u64>, check: impl Fn(u64, &FamilyRecord) + Sync) {
    let kept = records(KEPT);
    each_seed(seeds, |seed| {
        let at = usize::try_from(seed).expect("a small seed");
        match kept.get(at) {
            Some(r) => check(seed, r),
            None => check(seed, &generate(Seed(seed), catalogue())),
        }
    });
}
