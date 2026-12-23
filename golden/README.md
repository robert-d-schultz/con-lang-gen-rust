Golden seeds and their expected output.

- `seeds.txt`: the seeds.
- `records/`: the family record for each seed, as an insta snapshot
  (`engine/tests/golden.rs`).
- `tex/`: the pamphlet's LaTeX source for each seed, as an insta snapshot
  (`publisher/tests/golden.rs`).
- `fonts/`: the size and hash of every generated font, as one insta snapshot
  (`publisher/tests/fonts.rs`).

Any change to the output makes `cargo test` fail until the new snapshots are
reviewed with `cargo insta review`. Accept a change only when it is intended,
and say in the commit which snapshots changed and why. A change in `tex/`
or `fonts/` with no change in `records/` is a publisher change.
