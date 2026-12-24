//! How long families take to generate, one at a time on one thread, with a
//! hash of each record: a change meant only to be faster must keep the hashes.
//!
//! ```text
//! cargo run --release -p conlang-engine --example bench -- [FIRST] [COUNT]
//! ```

use std::time::Instant;

use conlang_engine::{Catalogue, Seed, data::repo_data_dir, generate};

/// FNV-1a.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>());
    let first = args.next().transpose()?.unwrap_or(0);
    let count = args.next().transpose()?.unwrap_or(20);
    let start = Instant::now();
    let cat = Catalogue::load(&repo_data_dir())?;
    eprintln!("catalogue: {:.0?}", start.elapsed());
    let (mut making, mut writing) = (0.0, 0.0);
    for seed in first..first + count {
        let start = Instant::now();
        let record = generate(Seed(seed), &cat);
        making += start.elapsed().as_secs_f64();
        let start = Instant::now();
        let json = record.to_json()?;
        writing += start.elapsed().as_secs_f64();
        println!("{seed} {:016x}", hash(json.as_bytes()));
    }
    let each = |t: f64| t * 1000.0 / count.max(1) as f64;
    eprintln!(
        "a family: {:.0} ms, its JSON: {:.0} ms",
        each(making),
        each(writing)
    );
    Ok(())
}
