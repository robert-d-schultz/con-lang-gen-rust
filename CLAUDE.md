# con-lang-gen-rust

Generates a fictional language family from one seed and typesets it as a LaTeX pamphlet. Rust rewrite of the Haskell `con-lang-gen`. The design is in [docs/DESIGN.md](docs/DESIGN.md): read the relevant section before starting a milestone or a new module, and keep the code in line with it. If the code needs to depart from the design, say so and update DESIGN.md in the same change.

## Layout

- `engine/` (`conlang-engine`, lib): the seeded simulation; writes the JSON family record.
- `publisher/` (`conlang-publisher`, bin): reads the record and writes LaTeX and fonts.
- `viewer/`: static web page for browsing a record. No engine code.
- `data/`: TOML catalogues and concept lists, loaded at runtime, never compiled in.
- `schema/`: the family-record JSON Schema. `golden/`: golden seeds and expected outputs.

## Commands

```
cargo build
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo insta review          # once insta is in use: review snapshot changes
```

Platform: Windows 10. Shell commands run in Git Bash or PowerShell. Toolchain: stable, edition 2024 (`rust-toolchain.toml`).

## Automatic checks (hooks in `.claude/settings.json`)

- After every edit to a `.rs` file, `cargo fmt --all` and `cargo clippy` run, and their errors and warnings come back to you. Fix errors right away. Warnings may be fine mid-change.
- Before a turn ends, the gate runs `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test`. If it fails, you are sent back to fix it. If you can't fix it, tell the user what is failing and why; never weaken a test, add `#[allow]`, or `#[ignore]` a test just to get past the gate.

## Rules

**Reproducibility is the core promise.** The same seed and version must give a byte-identical record and pamphlet on every platform.
- All randomness comes from `rand_chacha` streams derived from the seed. Never use `thread_rng`, `rand::random`, the system clock, or OS entropy in the engine.
- Never let `HashMap`/`HashSet` iteration order reach output or the RNG. Use `BTreeMap`/`BTreeSet`, or `IndexMap`, or sort first.
- Don't let floating-point results decide discrete choices where platforms could differ. Prefer integer weights.
- The only nondeterministic step is the optional LLM polish, and it must be clearly marked.

**Golden snapshots guard against silent logic changes.** That is why they exist: the Haskell port once changed behaviour without anyone noticing. If a snapshot changes, work out why. Accept it only when the change is intended, and tell the user which snapshots changed and why. Never bulk-accept.

**Errors.**
- Library code (`engine`) returns typed errors and doesn't panic on bad input.
- `unwrap()` triggers a clippy warning (allowed in tests). Use `?`, or `expect("why this cannot fail")` when the invariant is real.
- The `publisher` binary may use `anyhow`-style errors at the top level.

**Dependencies.**
- Prefer the crates DESIGN.md names: serde, rand_chacha, proptest, insta, minijinja, fontations.
- Tell the user when you add a dependency.
- Look up the real API of the version in `Cargo.lock` on docs.rs instead of writing it from memory. Crate APIs change between versions.

**Code style.**
- Model linguistic data with enums and newtypes rather than strings and bare integers. The old Haskell code's 23-field positional records are what to avoid: use named, nested structs.
- Keep `data/` files as the source of tunable weights. Don't hard-code them.
- Use `rust-analyzer` (the LSP tool) for definitions, references and types before guessing.

**Testing.**
- A new random helper gets a distribution test.
- A new transformation (sound law, analogy, and so on) gets property tests. DESIGN.md "Testing and validation" lists the invariants.
