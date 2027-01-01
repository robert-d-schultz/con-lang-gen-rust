//! Builds whole books and reads their logs, which no test does: what runs
//! into the margin or is missing from a font is seen only there.
//!
//! ```text
//! cargo run --release -p conlang-publisher --example books [-- SEED...]
//! ```
//!
//! Without seeds it takes the golden ones. It leaves each book in
//! `target/books/`, and fails if one does not build or has a fault.

use std::path::Path;
use std::process::ExitCode;

use anyhow::{Context, bail};
use conlang_engine::{Catalogue, Seed, generate};
use conlang_publisher::pdf;

#[path = "../../engine/tests/support/threads.rs"]
mod threads;

/// How much of a line of the source is shown with a fault.
const SHOWN: usize = 160;

/// Builds the book of a seed, and tells what is wrong with it.
fn book(seed: u64, catalogue: &Catalogue, root: &Path) -> anyhow::Result<Vec<String>> {
    let record = generate(Seed(seed), catalogue);
    // The reader of a record prepares it for print.
    let record = conlang_publisher::read_record(&serde_json::to_string(&record)?)?;
    let tex = conlang_publisher::pamphlet_tex(&record).context("rendering the templates")?;
    let out = root.join(format!("target/books/seed-{seed}"));
    if out.exists() {
        std::fs::remove_dir_all(&out).context("clearing the last book")?;
    }
    conlang_publisher::write(&record, &tex, &out)?;
    let source: Vec<&str> = tex.lines().collect();
    let faults = pdf::build(&out)?;
    let told = faults.iter().map(|f| {
        let line = f.lines.and_then(|(first, _)| source.get(first - 1));
        match line {
            Some(l) => format!("{f}\n      {}", l.chars().take(SHOWN).collect::<String>()),
            None => f.to_string(),
        }
    });
    Ok(told.collect())
}

fn seeds(root: &Path) -> anyhow::Result<Vec<u64>> {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let golden = std::fs::read_to_string(root.join("golden/seeds.txt"))
        .context("reading golden/seeds.txt")?;
    let listed = golden.lines().map(str::trim);
    let listed = listed.filter(|l| !l.is_empty() && !l.starts_with('#'));
    let chosen: Vec<&str> = if asked.is_empty() {
        listed.collect()
    } else {
        asked.iter().map(String::as_str).collect()
    };
    let parsed = chosen.iter().map(|s| {
        s.parse()
            .with_context(|| format!("{s:?} is not a seed: it must be a whole number"))
    });
    parsed.collect()
}

fn main() -> anyhow::Result<ExitCode> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    if !pdf::available("tectonic") && !pdf::available("lualatex") {
        bail!("neither tectonic nor lualatex is on PATH");
    }
    let catalogue = Catalogue::load(&root.join("data"))?;
    let seeds = seeds(&root)?;
    let books = threads::side_by_side(&seeds, |s| book(*s, &catalogue, &root));
    let mut sound = true;
    for (seed, book) in seeds.iter().zip(books) {
        let told = book.unwrap_or_else(|e| vec![format!("NOT BUILT: {e:#}")]);
        sound &= told.is_empty();
        println!("seed {seed}: {} faults", told.len());
        for t in told {
            println!("    {t}");
        }
    }
    Ok(if sound {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
