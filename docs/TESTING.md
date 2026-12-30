# Testing

`cargo test --workspace` runs everything and needs no TeX. It takes several minutes, most of them for the tests over whole families. A hook runs format, clippy and only the fast unit tests before a turn of Claude Code ends (`.claude/hooks/`); the full suite is run before each commit. There is no CI.

Four kinds of check guard the project:

| Kind | Catches |
| --- | --- |
| Golden snapshots | Any change of output, intended or not |
| Invariants over many families | Broken logic |
| Tests of the random helpers | Wrong distributions |
| Surveys, read by eye | Output that is valid but not believable |

The first exist because the Haskell version once changed its behaviour without anyone noticing.

## Golden snapshots

`golden/seeds.txt` lists eleven seeds. Five have their record and LaTeX in full (5, 8, 16, 21, 42), and the others a hash and a few counts. Fonts are kept as hashes. See [golden/README.md](../golden/README.md).

When a snapshot changes, find out why before accepting it, and say in the commit which changed and for what reason. A change in `tex/` or `fonts/` without one in `records/` comes from the publisher.

To review, use `cargo insta review` (needs `cargo install cargo-insta`). Without it, run the golden tests with `INSTA_UPDATE=always` and read the result with `git diff golden/`.

## Invariants

The integration tests of each crate are one binary, since each further one is a slow link, and a family is generated only once in each: the first test that asks for a seed makes it, and the others share it (`kept` in each `main.rs`). So a new test over families should take the first seeds, which are there already, and costs little more than its own checks. What the tests of both crates need, such as the golden seeds and the thread pool, is in `engine/tests/support/`. When you add a transformation, add its invariant here.

`engine/tests/families/invariants.rs`:

- The same seed gives the same bytes; a record survives a round trip through JSON; the schema file and the viewer are up to date.
- Every form fits its language's phonotactics. The inventory is exactly the set of segments that occur, and no allophone is in it.
- Replaying a branch's log gives the daughter exactly: words, tones and grammar.
- No law empties a class of sounds that nearly all languages have, unless marked `drastic`.
- Harmony holds in every word or is logged as lost. Stress follows its rule. A minimal pair differs in one thing only.
- Sporadic changes strike few words.
- Every statement of the grammar has forms to show it, and every example that is called for can be composed and is glossed. No two languages of a family repeat an example.
- Articles, modals and uses of classifiers are regions of their maps, and no two markers of a language cover one meaning.
- A built word follows from its parts. No two numbers sound alike.
- A loan comes from a neighbour that was met, and what spreads comes from one met before. With contact switched off nothing is borrowed.
- Languages are told apart by name, and a family has one romanization.

`engine/tests/families/writing.rs`:

- A text uses only its script's signs, which are told apart from each other and legible.
- The log gives the present signs and their use.
- Numbers read back from their signs are the same numbers.
- Digraphs, ligatures, letter names, determinatives and inscriptions follow from the script and the language.

`engine/tests/families/scholarship.rs`:

- Every citation has its work and every work is cited. Scholars' dates agree.
- Every claim about laws can be found in the log.
- The reconstruction gives the same result when the words of all ancestors have been emptied.

`publisher/tests/pamphlets/`:

- The LaTeX is balanced, and its links lead somewhere.
- Attested forms have no asterisk.
- Fonts hold the text set in them and are the same every time.
- The polish pass changes no fact, keeps under its cap, and survives a provider that fails.

Unit tests are in the modules. A new random helper gets a test of its distribution (`rng.rs`).

## Tools

All are examples of the engine crate: `cargo run --release -p conlang-engine --example NAME -- ARGS`.

| Name | Use |
| --- | --- |
| `survey [N]` | How often each feature comes out, in proto-languages and living languages, and the first seeds that have it. A new parameter gets a line here |
| `grammar_report [N]` | Grammatical events per thousand years, for tuning `data/grammar_change.toml` |
| `scripts N` or `scripts --sheet SEED` | Counts of kinds of script, or a family's scripts as an SVG sheet |
| `sentences SEED [NODE]` | The glossed examples and the text of a family |
| `function_words SEED...` | The articles, modals and classifiers of a family, with the sentences and events that show them |
| `bench [FIRST] [COUNT]` | Time per family, and a hash of each record. Work on speed must not change the hashes |

The first three use every core. They count each family by itself (`examples/support/tally.rs`) on the threads that the tests use too (`tests/support/threads.rs`), and add the counts up in the order of the seeds.

## Checking a book

Build seed 42 as in the [main README](../README.md) and look at the log for undefined references, overfull boxes and missing glyphs; the tests can't see them. Look at the pages if a figure or table has changed. For reading the text, see [REVIEWING.md](REVIEWING.md).
