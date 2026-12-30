Golden seeds and digests of their expected output.

- `seeds.txt`: the seeds.
- `records.snap`: a hash and a size for each part of each language in the
  family record (`engine/tests/families/golden.rs`), and a few counts.
- `tex.snap`: the same for each section of the pamphlet's LaTeX source
  (`publisher/tests/pamphlets/golden.rs`).
- `fonts.snap`: the same for every font (`publisher/tests/pamphlets/fonts.rs`).

Any change to the output makes these tests fail:

    cargo test --release --workspace --lib --tests -- golden_

They leave the full output in `target/golden/new/`, beside the last accepted
in `target/golden/accepted/`. To see what changed:

    git diff --no-index --word-diff target/golden/accepted/tex/seed-42.tex target/golden/new/tex/seed-42.tex

To accept it, run the tests again with `INSTA_UPDATE=always`, after the
comparison, since the new output then takes the place of the accepted one.
A fresh clone has nothing accepted to compare with: run the tests once before
changing anything, or on the commit before the change.

Accept a change only when it is intended, and say in the commit which parts
changed and why. A change in `tex` or `fonts` with none in `records` is a
publisher change.
