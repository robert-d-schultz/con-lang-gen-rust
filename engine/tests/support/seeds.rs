//! The golden seeds, for the tests of both crates.

/// The seeds in `golden/seeds.txt`, and whether each has a full snapshot.
pub fn golden_seeds() -> Vec<(u64, bool)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../golden/seeds.txt");
    std::fs::read_to_string(path)
        .expect("golden/seeds.txt exists")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let (seed, full) = l
                .split_once(' ')
                .map_or((l, false), |(s, w)| (s, w == "full"));
            (seed.parse().expect("a seed per line"), full)
        })
        .collect()
}
