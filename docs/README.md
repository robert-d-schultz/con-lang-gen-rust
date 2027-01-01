# Documentation

| Read this | For |
| --- | --- |
| [DESIGN.md](DESIGN.md) | What the program is for, its principles, and the decisions behind it |
| [ARCHITECTURE.md](ARCHITECTURE.md) | The crates, the family record, random streams, the change log, which module uses which |
| [TESTING.md](TESTING.md) | The tests and their invariants, golden snapshots, the survey tools |
| [ISSUES.md](ISSUES.md) | What comes out wrong: bugs, and results that are not believable |
| [IDEAS.md](IDEAS.md) | What is not built yet, and numbers that are only guessed at |
| [PLAN.md](PLAN.md) | The order in which the ideas are to be built, and which to leave out |
| [REVIEWING.md](REVIEWING.md) | How to read a generated book critically, and the standards it is held to |
| [HISTORY.md](HISTORY.md) | What was built when, and the versions of the record |

How each part works, and why:

| Part | Covers | Code |
| --- | --- | --- |
| [Family](parts/family.md) | The tree, names, romanization, comparison and reconstruction | `tree.rs`, `grow.rs`, `family.rs`, `names.rs`, `analysis.rs`, `reconstruction/` |
| [Phonology](parts/phonology.md) | Sounds, syllables, stress, tone, harmony, allophones | `phonology/`, `statistics.rs`, `alternation.rs` |
| [Sound change](parts/sound-change.md) | Laws, splits, sporadic changes | `history/` |
| [Words](parts/words.md) | The lexicon, word formation, numerals, kin terms, replacement, loans | `lexicon/`, `history/` |
| [Grammar](parts/grammar.md) | Inflection, syntax, sentences, and how they change | `grammar/`, `sentence/`, `history/grammatical.rs` |
| [World](parts/world.md) | The land, peoples, contact, realms and states | `world/` |
| [Writing](parts/writing.md) | Scripts, spelling, inscriptions, fonts | `writing/`, publisher `font/` |
| [Book](parts/book.md) | The pamphlet's plan, prose, scholarship, figures and typesetting | `scholarship/`, publisher |
| [Polish](parts/polish.md) | The optional language-model pass | publisher `polish/` |

The folders [data](../data/README.md), [schema](../schema/README.md), [golden](../golden/README.md) and [viewer](../viewer/README.md) have a README each.

## Keeping it in order

- **Describe the program as it is,** in the present tense. When something changes, rewrite the passage; don't add a section about the change below it. Git has the old text.
- **One place for each fact.** What is wrong goes in ISSUES.md and what is left out in IDEAS.md, not at the end of a part's page. A finished entry is deleted there. A milestone or a new record version gets a line in HISTORY.md.
- **Say why.** The code shows what it does. These pages are for the reasons, the invariants, and what is surprising.
- **Leave numbers in `data/`.** Quote one only if the text makes no sense without it, and give the date of anything measured.
- **From code, refer to a file** (`docs/parts/grammar.md`), not to a heading, since headings change. Comments in `data/*.toml` count towards the record's fingerprint, so editing one changes the golden snapshots.
