//! The tests over whole pamphlets: their source, their fonts and the polish
//! pass. They are one program, which links once.

use std::sync::OnceLock;

use conlang_engine::{Catalogue, FamilyRecord};
use conlang_publisher::view::{self, View};

mod fonts;
mod golden;
mod polish;
mod prose;
#[path = "../../../engine/tests/support/records.rs"]
mod records;
#[path = "../../../engine/tests/support/seeds.rs"]
mod seeds;
#[path = "../../../engine/tests/support/threads.rs"]
mod threads;

use records::few;
use threads::side_by_side;

/// How many families, from seed 0 on, are kept for all the tests.
const KEPT: usize = 60;

/// A family, with its book and the view that is made of once a test has
/// asked for them.
struct Family {
    record: FamilyRecord,
    view: OnceLock<View>,
    tex: OnceLock<String>,
}

impl Family {
    /// The record is as the publisher sees it: through its JSON.
    fn new(seed: u64) -> Self {
        static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
        let cat = CATALOGUE.get_or_init(|| Catalogue::load_default().expect("data loads"));
        let json = records::record(seed, cat).to_json().expect("serializes");
        Self {
            record: serde_json::from_str(&json).expect("the record parses"),
            view: OnceLock::new(),
            tex: OnceLock::new(),
        }
    }

    fn view(&self) -> &View {
        self.view.get_or_init(|| view::build(&self.record))
    }

    fn tex(&self) -> &str {
        let render = || conlang_publisher::pamphlet_tex(&self.record).expect("renders");
        self.tex.get_or_init(render)
    }
}

/// The family of a seed below [`KEPT`], made when it is first asked for.
fn kept(seed: u64) -> Option<&'static Family> {
    static FAMILIES: [OnceLock<Family>; KEPT] = [const { OnceLock::new() }; KEPT];
    let cell = FAMILIES.get(usize::try_from(seed).ok()?)?;
    Some(cell.get_or_init(|| Family::new(seed)))
}

/// The families of the first `n` seeds, of those that are kept, or of a few.
fn families(n: u64) -> Vec<&'static Family> {
    let seeds: Vec<u64> = (0..few(n)).collect();
    side_by_side(&seeds, |s| kept(*s).expect("only a few families are kept"))
}

/// Makes something of each seed's family, on as many threads as there are
/// cores. A family that is not one of those kept is made for it alone.
fn each_family<T: Send>(seeds: &[u64], make: impl Fn(&Family) -> T + Sync) -> Vec<T> {
    side_by_side(seeds, |&seed| match kept(seed) {
        Some(f) => make(f),
        None => make(&Family::new(seed)),
    })
}
