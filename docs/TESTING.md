# Testing

No test needs TeX. Whether the books can be built and read is a check of its own ([below](#checking-a-book)).

## What to run

| Command | When | What it does |
| --- | --- | --- |
| `./check.sh` | Once an item is finished, before its commit | Format, clippy, unit tests, golden digests, and the tests over families with the first 16 seeds |
| `./check.sh accept` | When a golden digest has changed as intended | Takes the digests as they now come out |
| `./check.sh merge` | Before a merge | The same with every seed. All records are made anew, and if anything that changes languages was touched, 300 families are replayed |
| `./check.sh books` | Before a merge that changes the book | Builds the PDF of every golden seed and fails on what its log tells |

Don't run it after each edit. While working, run a single test by its name, with `cargo test --release --workspace --lib --tests -- NAME`. Give `--workspace` and not `-p`, with which cargo compiles the dependencies again for other features, and always `--release`, so that nothing is built twice.

**Nothing is checked twice.** Each step has a fingerprint of the files that it depends on, and is skipped (`same`) if it has passed for them. So after a change to the docs there is nothing to run, and after one to the publisher the engine's tests are left out. If the golden digests have not changed, neither has the output, and the tests over families are skipped too, whatever became of the sources. What the output does not show, replaying a log and the polish pass, counts as part of the tests there. `target/check/` has the fingerprints, and `target/check/log` what the last step said.

**The first 16 seeds find a mistake that is common,** and the merge one that is rare. What must turn up *somewhere*, such as every way to name an ancestor, is asked only of all seeds (`all_seeds` in `engine/tests/support/records.rs`).

**Records are kept** in `target/records/`, under a hash of the engine's sources and the data, for the tests of both crates. A test that asks whether a seed gives the same bytes twice always generates.

**One at a time.** The check holds a lock for all worktrees of the repository, since builds side by side on a few cores take far longer than one after the other.

A hook runs `./check.sh gate` before a turn of Claude Code ends (`.claude/hooks/`): format, clippy and the unit tests, and so nothing if the check has passed. It says so if it was cut off or never got its turn.

How long it takes on a machine with 4 cores (January 2027):

| After | Seconds |
| --- | --- |
| Nothing: everything is the same | 3 |
| A change to the engine that leaves the output alone | 55 |
| A change to the engine's output | 90 |
| A change to a template or the publisher | 30 to 40 |
| `merge`, with the long replay | 180 |
| `books` | 105 |

Most of what is left is building the engine (15 s), which cargo does twice, with its unit tests and without, and generating families at about a second each. That second is spread thinly over the whole engine.

**On GitHub** each push runs `./check.sh merge` on Linux, Windows and macOS (`.github/workflows/check.yml`). That is the only test of the promise that a seed gives the same bytes on every platform. If a digest fails on one of them only, the output of that machine is kept with the run, under `golden-` and its name, to compare with `target/golden/`. The workflow `books`, started by hand (`gh workflow run books`), builds the PDFs and keeps them for two weeks.

Four kinds of check guard the project:

| Kind | Catches |
| --- | --- |
| Golden snapshots | Any change of output, intended or not |
| Invariants over many families | Broken logic |
| Tests of the random helpers | Wrong distributions |
| Surveys, read by eye | Output that is valid but not believable |

The first exist because the Haskell version once changed its behaviour without anyone noticing.

## Golden snapshots

For each of the eleven seeds in `golden/seeds.txt`, git has a digest of the record, the LaTeX and the fonts: a line with a hash and a size for each part of each language, each section of the book and each font. The lines that differ say where the output changed. The output itself stays in `target/golden/`, where the last accepted version and the new one can be compared. [golden/README.md](../golden/README.md) has the commands.

When a digest changes, find out why before accepting it: read the difference for one or two seeds. If parts changed that should not have, that is the bug these files are for. Say in the commit which parts changed and for what reason. A change in `tex` or `fonts` without one in `records` comes from the publisher.

## Invariants

The integration tests of each crate are one binary, since each further one is a slow link, and a family is generated only once in each: the first test that asks for a seed makes it, and the others share it (`kept` in each `main.rs`). So a new test over families should take the first seeds, which are there already, and costs little more than its own checks. What the tests of both crates need, such as the golden seeds and the thread pool, is in `engine/tests/support/`. When you add a transformation, add its invariant here.

`engine/tests/families/invariants.rs`:

- The same seed gives the same bytes; a record survives a round trip through JSON; the schema file and the viewer are up to date.
- Every form fits its language's phonotactics. The inventory is exactly the set of segments that occur, and no allophone is in it, nor a sound that a living rule would make.
- Replaying a branch's log gives the daughter exactly: words, tones, parts of speech, genders, classes and grammar. `REPLAY_SEEDS` sets over how many seeds.
- No law empties a class of sounds that nearly all languages have, unless marked `drastic`.
- Harmony holds in every word or is logged as lost, and where there was none it is logged as arisen, by the last law. Stress follows its rule. A minimal pair differs in one thing only.
- Sporadic changes strike few words.
- A rival setting is never used more than the basic one, and no branch takes back a pattern that it gave up.
- Every statement of the grammar has forms to show it, and every example that is called for can be composed and is glossed. No two languages of a family repeat an example.
- In the examples, a word that is all marker sounds as that marker does. Clauses heed each other: a verb agrees with the noun that a pronoun stands for, a verb that is not finite shows no person or tense, and only the subject of a verb with an object is ergative.
- Pronouns have the genders of the nouns, and the verb agrees in no number and no kind of *we* that they lack.
- A verb marks its object only if it can mark its subject, and only the objects that the language's pattern takes in.
- A verb agrees only where it has tense, aspect or mood, and only a language with number has gender.
- Two negators stand on two sides of the verb. A marker that went over to another value has left the one it had.
- Articles, modals and uses of classifiers are regions of their maps, and no two markers of a language cover one meaning.
- A built word follows from its parts. No two numbers sound alike.
- A loan comes from a neighbour that was met, and what spreads comes from one met before. With contact switched off nothing is borrowed.
- Languages are told apart by name, and a family has one romanization. No language, land, state or realm has the name of a real language.

`engine/tests/families/writing.rs`:

- A text uses only its script's signs, which are told apart from each other and legible.
- The log gives the present signs and their use. No mark stands on nothing, and no letter in use is without a value.
- A word younger than the spelling of the others says since when it is spelled, and only such a word does.
- Hardly any living language is cut in wood or pressed in clay, and none takes that up after 500 BCE.
- Numbers read back from their signs are the same numbers.
- Digraphs, ligatures, letter names, determinatives and inscriptions follow from the script and the language. No two letters called by their sounds have one name, no two signs for words are called the same, and only a reed writes on clay.

`engine/tests/families/scholarship.rs`:

- Every citation has its work and every work is cited. Scholars' dates agree.
- Every claim about laws can be found in the log.
- The reconstruction gives the same result when the words of all ancestors have been emptied.

`publisher/tests/pamphlets/`:

- The LaTeX is balanced, and its links lead somewhere.
- Attested forms have no asterisk.
- Nearly every example is referred to by the statement that it shows.
- What the book tells of the time before the first texts names its evidence.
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

What runs into the margin or is missing from a font is known only to TeX. `./check.sh books` builds the golden seeds with Tectonic, four at a time on four cores, leaves them in `target/books/` and lists the faults in each log with the line of the source: missing glyphs, undefined references, warnings of LaTeX and its packages, lines more than two points too wide, pages and columns too long. It also fails if a size of type got out of its group. `publisher/src/pdf.rs` says what counts as a fault, and `--pdf` of the publisher reports the same.

The golden seeds are few, and names are longer elsewhere. After a change to the tables or the layout, try some others:

```
cargo run --release -p conlang-publisher --example books -- $(seq 100 130)
```

No log tells whether a page looks right. Look at the pages if a figure or table has changed. For reading the text, see [REVIEWING.md](REVIEWING.md).
