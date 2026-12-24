Golden seeds and their expected output.

- `seeds.txt`: the seeds. Those marked `full` have a full snapshot of their
  record and pamphlet; the others share `summaries.snap`, with a hash, a size
  and a few counts for each. When only a hash changed, the full snapshots
  show what kind of change it was.
- `records/`: the family record for each seed, as insta snapshots
  (`engine/tests/families/golden.rs`).
- `tex/`: the pamphlet's LaTeX source for each seed, as insta snapshots
  (`publisher/tests/pamphlets/golden.rs`).
- `fonts/`: the size and hash of every generated font, as one insta snapshot
  (`publisher/tests/pamphlets/fonts.rs`).

Any change to the output makes `cargo test` fail until the new snapshots are
reviewed with `cargo insta review`. Accept a change only when it is intended,
and say in the commit which snapshots changed and why. A change in `tex/`
or `fonts/` with no change in `records/` is a publisher change.
