//! The golden seeds, for the tests of both crates: which they are, how their
//! output is digested, and where it is left in full for comparison.

use std::fmt::Display;
use std::path::{Path, PathBuf};

use conlang_engine::rng::fnv1a64;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The seeds in `golden/seeds.txt`.
pub fn golden_seeds() -> Vec<u64> {
    std::fs::read_to_string(root().join("golden/seeds.txt"))
        .expect("golden/seeds.txt exists")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.parse().expect("a seed per line"))
        .collect()
}

/// One line of a digest: which part of a seed's output it is, a hash of its
/// content, and its size. It names the seed and the part in full, so that a
/// line of a diff can be read alone.
pub fn digest(seed: u64, part: impl Display, content: &str) -> String {
    let (hash, size) = (fnv1a64(content.as_bytes()), content.len());
    format!("{seed} {part}: {hash:016x} {size}\n")
}

/// Compares the digest of all golden seeds with `golden/<name>.snap`.
///
/// `files` is the output itself, which is too large to keep in git. It is
/// left in `target/golden/new/<name>`, and moves to `target/golden/accepted`
/// when the digest agrees: after a change the two can be compared.
pub fn check_golden(name: &str, digest: &str, files: &[(String, String)]) {
    let folder = root().join("target/golden");
    let (new, accepted) = (folder.join("new").join(name), folder.join("accepted"));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).expect("a folder in target");
    for (file, content) in files {
        std::fs::write(new.join(file), content).expect("written");
    }
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("../../../golden");
    settings.set_prepend_module_to_snapshot(false);
    settings.set_omit_expression(true);
    settings.bind(|| insta::assert_snapshot!(name, digest));
    std::fs::create_dir_all(&accepted).expect("a folder in target");
    let accepted = accepted.join(name);
    let _ = std::fs::remove_dir_all(&accepted);
    std::fs::rename(&new, &accepted).expect("moved");
}
