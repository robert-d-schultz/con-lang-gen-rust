# con-lang-gen-rust

Generates a fictional language family from one seed and typesets it as a LaTeX pamphlet. Rust rewrite of the Haskell `con-lang-gen`. The documentation starts at [docs/README.md](docs/README.md): principles in `docs/DESIGN.md`, structure in `docs/ARCHITECTURE.md`, and a page for each part in `docs/parts/`. Read the page of a part before working on it, and keep the two in line: if the code departs from it, say so and rewrite the passage in the same change. Pages describe the program as it is, so add no "as built" sections. What comes out wrong goes in `docs/ISSUES.md`; what is not built yet, and guesses to replace by figures, in `docs/IDEAS.md`. Entries are deleted when done.

## Layout

- `engine/` (`conlang-engine`, lib): the seeded simulation; writes the JSON family record.
- `publisher/` (`conlang-publisher`, bin): reads the record and writes LaTeX and fonts.
- `viewer/`: static web page for browsing a record. No engine code.
- `data/`: TOML catalogues and concept lists, loaded at runtime, never compiled in.
- `schema/`: the family-record JSON Schema. `golden/`: golden seeds and expected outputs.

## Commands

```
cargo build
cargo test --release --workspace --lib --tests -- golden_   # is the output the same?
cargo test --release --workspace --lib --tests              # everything: rarely needed
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
# to review and accept changed output, see golden/README.md
```

Platform: Windows 10. Shell commands run in Git Bash or PowerShell. Toolchain: stable, edition 2024 (`rust-toolchain.toml`).

## Automatic checks (hooks in `.claude/settings.json`)

- After every edit to a `.rs` file, `cargo fmt --all` and `cargo clippy` run, and their errors and warnings come back to you. Fix errors right away. Warnings may be fine mid-change.
- Before a turn ends, the gate runs `cargo fmt --check`, `cargo clippy -D warnings` and the fast unit tests, unless the files are as they were when it last passed. If it fails, you are sent back to fix it. If you can't fix it, tell the user what is failing and why; never weaken a test, add `#[allow]`, or `#[ignore]` a test just to get past the gate.
- The gate leaves out the tests over whole families and the golden digests. Before a commit, run those that fit the change, by the table "What to run" in `docs/TESTING.md`: nothing for docs, only `golden_` for a refactoring, the whole suite only for changes that reach everything and before a merge. If a turn ends with changes untested by that table, say so.

## Rules

**Reproducibility is the core promise.** The same seed and version must give a byte-identical record and pamphlet on every platform.
- All randomness comes from `rand_chacha` streams derived from the seed. Never use `thread_rng`, `rand::random`, the system clock, or OS entropy in the engine.
- Never let `HashMap`/`HashSet` iteration order reach output or the RNG. Use `BTreeMap`/`BTreeSet`, or `IndexMap`, or sort first.
- Don't let floating-point results decide discrete choices where platforms could differ. Prefer integer weights.
- The only nondeterministic step is the optional LLM polish, and it must be clearly marked.

**Golden snapshots guard against silent logic changes.** That is why they exist: the Haskell port once changed behaviour without anyone noticing. If a snapshot changes, work out why. Accept it only when the change is intended, and tell the user which parts changed and why. Read the difference in `target/golden/` for a seed or two before accepting.

**Errors.**
- Library code (`engine`) returns typed errors and doesn't panic on bad input.
- `unwrap()` triggers a clippy warning (allowed in tests). Use `?`, or `expect("why this cannot fail")` when the invariant is real.
- The `publisher` binary may use `anyhow`-style errors at the top level.

**Dependencies.**
- Prefer the crates already in use: serde, rand_chacha, proptest, insta, minijinja, fontations.
- Tell the user when you add a dependency.
- Look up the real API of the version in `Cargo.lock` on docs.rs instead of writing it from memory. Crate APIs change between versions.

**Code style.**
- Model linguistic data with enums and newtypes rather than strings and bare integers. The old Haskell code's 23-field positional records are what to avoid: use named, nested structs.
- Keep `data/` files as the source of tunable weights. Don't hard-code them.
- Use `rust-analyzer` (the LSP tool) for definitions, references and types before guessing.

**Testing.**
- A new random helper gets a distribution test.
- A new transformation (sound law, analogy, and so on) gets property tests. `docs/TESTING.md` lists the invariants.
