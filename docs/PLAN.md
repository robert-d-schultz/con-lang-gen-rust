# Plan for the ideas

How to work through [IDEAS.md](IDEAS.md): what to build, in what order, and what to leave out. Delete a phase here when it is merged, and this page when the last one is.

## Questions to settle first

| # | Question | Recommended | Needed before |
| --- | --- | --- | --- |
| 1 | Where the evidence for a proto-form is incomplete, does the book print the true form with gaps, or what the mechanical reconstruction found, mistakes and all? | The true form with gaps. `DESIGN.md` says that the book's forms are the true ones, and a wrong form would spread into every etymology. | Phase 2 |
| 2 | Does the proto-language keep its version of the parallel text? | Yes, as an experiment in the manner of Schleicher's fable, with one sentence that says so, and gaps where the words have them. | Phase 2 |
| 3 | May CI run on GitHub? | Yes, for every push to `master`. | Phase 1 |
| 4 | Are the ideas under [Leave out](#leave-out) to be dropped? | Yes. They would move from IDEAS.md to "Not aimed at" in DESIGN.md, with the reason. | Phase 10 |
| 5 | Which of the [large ones](#large-ones-each-by-itself) are wanted? | Ancestors with a literature first. Mixed settlement second. | Phase 10 |

## Order

| Phase | What | Size | Record |
| --- | --- | --- | --- |
| 0 | Faster testing | medium | same |
| 1 | Checks that run by themselves | small | same |
| 2 | What the author can know | large | new version |
| 3 | Figures for guesses | medium | data only |
| 4 | Persons on the verb, and pronouns | medium | new version |
| 5 | Nouns, voice and the rest of grammar | large | new version |
| 6 | Sound change | medium | new version |
| 7 | Words | medium | new version |
| 8 | World | medium | new version |
| 9 | Writing | small | new version |
| 10 | Book, and what is left over | medium | new version |

Why this order:

- **Faster testing before anything,** since every later phase pays for it many times over.
- **Then the checks,** since every later phase changes the output of every seed.
- **The loss filter before new grammar.** It is the largest fault of the book, and each feature built after it can say from the start what evidence it leaves. Built last, it would have to go back over all of them.
- **Figures before grammar,** so that the rates of change are tuned once, against better targets.
- **Sound change after grammar** and **words after sound change,** since each rests on the forms the other leaves.
- Phases 4 to 9 don't need one another. They can be put in another order, or dropped, without loss.

## How each phase goes

1. A branch from `master`, with a commit for each item.
2. For each feature: generated in the proto-language, altered or lost on a branch, logged, replayed. One that only the proto-language can have is half done.
3. It gets a random stream of its own, weights in `data/` with a source or the word "guess", a line in `survey`, an invariant, and a place in the book and the viewer.
4. One run of `check` for each item, not for each edit (phase 0). Golden changes are read for a seed or two before they are accepted, and explained in the commit.
5. Once in the phase, at its end, `survey` over 200 families: living languages against the proto-languages and the world. A feature that drifts is mended in the same phase.
6. The part's page is rewritten, the entry in IDEAS.md deleted, and the new record version gets its line in HISTORY.md.
7. Before the merge `check merge`, and seed 42 built and read.

Each phase can be the last one: after the merge nothing is left half done.

## Phase 0: faster testing

**Where the time goes.** Measured on 1 January 2027, on this machine with 4 cores and nothing else running, after an edit to one function of the engine:

| Step | Seconds |
| --- | --- |
| clippy | 9 |
| Building the unit tests | 30 |
| Running those that the gate runs | 11 |
| Building the tests over families | 7 |
| All unit tests | 18 |
| Golden digests | 10 |
| `families` | 47 |
| `pamphlets` | 46 |

So the gate takes about 50 seconds and the whole suite some two and a half minutes. In the long session that fixed the review, both took far longer:

- The gate took 136 minutes in 52 runs. Nine runs reached the limit of ten minutes and were cut off, having checked nothing. Several worktrees were building on the same four cores at that time.
- Tests started by hand took another 86 minutes in 44 runs, about two minutes each, many of them over code that the gate then tested again.

Four faults, then: the same thing is tested twice, too much is run for a small change, builds get in each other's way, and a family takes 1.1 seconds to generate, which is most of what the tests over families wait for.

**What to do,** in this order, measuring after each:

1. **One command, `check`,** in place of the table in TESTING.md, which has to be read and obeyed. It sees from the changed files what could be affected and runs that:

   | Level | When | Runs |
   | --- | --- | --- |
   | `check` | Once an item is finished | Format, clippy, and the tests that the changed files call for, over few seeds |
   | `check merge` | Before a merge | Everything, over all seeds, with the long replay if `history/` changed |

   It prints one line for each step that passes, and only the failures of one that doesn't.
2. **Nothing is tested twice.** `check` notes the contents of the files that each step passed for. A step whose files are unchanged is skipped.
3. **The gate only asks.** When a turn ends it runs format and clippy, and looks whether `check` has passed for the files as they are. If not, it runs the unit tests and no more. If it is cut off, it says that nothing was checked.
4. **No clippy after each edit.** The hook runs `cargo fmt` alone, and clippy runs in `check`. An item often takes a dozen edits, and the errors in the middle of it are no news.
5. **One build at a time.** `check` and the gate take a lock that all worktrees share, and wait for it. Work with several agents shares one target folder or is done in turn.
6. **A family is generated once.** Records are kept in `target/`, under a hash of the engine's sources, the data and `Cargo.lock`. The tests of both crates, the golden digests and the survey read them from there, so a change to the publisher generates nothing. The test that a seed gives the same bytes twice never reads them, nor does `check merge`.
7. **Fewer seeds while working.** The invariants go over the first 16 families in `check`, and over as many as today in `check merge`. No invariant is dropped or loosened.
8. **Families that are made faster.** Profile the generator and take the largest costs out. The hashes of `bench` must not change. The aim is half the time; whether that can be had is not known before the profile.
9. **Shorter builds.** Try the `rust-lld` linker, and other settings of the profile that the tests are built with. Keep only what the clock confirms. Empty `target/`, which has grown to 28 GB.
10. **Unit tests that make whole families** (in `world` and `history::grammatical`) move to `families`, where the families are there already. The gate then needs no list of exceptions.

**Aims:** the gate under 15 seconds when `check` has passed, `check` under a minute after a change to the engine and under 30 seconds after one to the publisher, and no gate that is cut off. If a step misses its aim, TESTING.md says so, with the figure.

**What is given up:** a mistake that shows in one family out of fifty may be found at the merge, and not at the item that made it. With a commit for each item, finding the culprit is then a short search.

TESTING.md and CLAUDE.md are rewritten to match: what to run becomes one line.

## Phase 1: checks that run by themselves

- **Books that build.** A program that builds the PDF of the golden seeds with Tectonic and fails on a missing glyph, an undefined reference, an overfull `\vbox`, or an `\hbox` too wide by more than a set amount. The log of today's seed 42 has five overfull boxes: mend them first, so that the limit can be strict. It stays out of the gate, since it needs TeX and is slow.
- **CI.** A GitHub workflow with format, clippy and the whole suite, on Windows and on Linux. The golden digests on Linux test the promise that a seed gives the same bytes on every platform, which nothing tests now. They may turn up a real bug. The books are built on demand. Once it runs on branches too, it can take `check merge` off this machine.

## Phase 2: what the author can know

The loss filter. The engine decides what is known and the publisher prints it, since the publisher makes no linguistic decision.

**The evidence.** A new stage, after the reconstruction, goes over each reconstructed language and gives every fact about it a standing, by the attested languages below it:

| Standing | When | In print |
| --- | --- | --- |
| Secure | Continued in two or more of its branches | As now |
| Doubtful | Continued in one branch only | Marked, and said with a hedge |
| Lost | Continued in none | Left out, or a gap |

What it goes over, and what it can go by:

- *Sounds in a word.* The engine already records which segment descends from which (`analysis.rs`). A sound with no descendant anywhere is a gap. One whose descendants can't tell it from another becomes a cover symbol, as in *\*kaT-*.
- *Affixes.* `Exponent::continues` already says whether a marker of a daughter is that of its parent. Its form is cut like that of a word.
- *Categories, constructions, settings of the syntax, numerals, kin terms.* Continued if a descendant has the same value and its log shows no loss and return on the way.
- *Stress, tone, allophones.* Secure only if a descendant still has the rule or a law depended on it.
- *Sample paradigms and examples.* Cell by cell, from the above. An example with a gap in its grammar is not printed.

**Steps**

1. The standing of sounds and words, with the lexicon and the etymologies that cite them.
2. Affixes and paradigms.
3. Syntax and constructions. Each section of the chapter closes with what can't be known, where there is something to say.
4. The same for the reconstructed ancestors.
5. *Mismatches word by word:* in "What can be recovered", three to five words where the mechanical result differs from ours, with the reflexes that misled it.
6. *Inscriptions:* some gaps can't be filled. The engine marks a word as unrestorable where no related text has it, and the edition prints the gap.

**Watch for:** the other chapters cite proto-forms too, so the cut belongs in the one place where a form is made ready for print. Without that, a chapter would print the vowel that another calls unknown. The viewer goes on showing everything, with the standing beside it.

**Test:** nothing lost is printed anywhere in the book, and emptying the ancestors' words changes no standing but by the links that the analysis gives.

## Phase 3: figures for guesses

Look up, in the order that IDEAS.md gives. Candidates for sources are WALS, Grambank, PHOIBLE, CLICS and the World Loanword Database; look at the licence of each before any of its data goes into the repository.

1. Loan rates by field: the real figures of the World Loanword Database.
2. How common geminates, harmony, tone rules and inflection classes are.
3. Modals and articles: how many, and which kinds.
4. Shares of the patterns of constructions, where WALS or Grambank counts them.
5. Rates of grammatical change: from studies of how stable features are. They give an order more than a rate, so many will remain guesses.
6. Shifts of meaning. `lexical_change.toml` has most of the guesses, more than 300 lines. Go through those with the largest weight and drop any shift for which nothing attested can be found.

`scholarship.toml`, `family.toml` and `world.toml` stay guesses: most of their numbers describe an invented world, and no source has them. Say so in IDEAS.md and stop listing them.

Put all changes to the data in few commits: even a comment changes the record's fingerprint and so every digest.

## Phase 4: persons on the verb, and pronouns

All of it in `grammar/mod.rs`, `grammar/terms.rs` and `history/grammatical.rs`. They are among the largest files, so split the part on agreement out of `grammatical.rs` first, as a refactoring that leaves the digests alone.

1. Agreement with the object alone. This lifts the rule that object agreement rests on subject agreement, which has an invariant of its own: rewrite it to what is true of the world, don't delete it.
2. One mark for subject and object together. `Exponent` already holds several categories.
3. Order of the marks by person.
4. New agreement and possessors on the noun with a dual, made from the pronoun and the marker of the dual.
5. An inclusive *we* without an exclusive one, and a *we* that is *I*.
6. Gender in *they*, and in the first two persons, which is rare.
7. Sample paradigms with more than one subject for the persons of the object. They would grow large, so print the full grid for one verb only.

## Phase 5: nouns, voice and the rest of grammar

Most useful first. Each is done by itself, so the phase can stop anywhere.

**Common in the world and missing**

1. Indefinite pronouns (*somebody*, *anything*, *nobody*): a map of meanings, as for the articles.
2. Possessor marking that differs by what is owned, without a genitive case to leave out, and classes of possession with affixes of their own.
3. The reflexive of the verb goes on to a middle and then a passive, along `[[shifts]]`. The emphatic *himself* is told apart from it or not.
4. Passives that name who did it, by an adposition or a case.
5. Articles that may be left out, two that compete, and classifiers that are optional. The book must say "may", and the examples show both.
6. Indefinite articles with plural and mass nouns.
7. Case agreement of adjectives.

**Arising on a branch**

8. Gender, from classifiers or demonstratives. Today it can only be lost: see in `survey` how far the living languages have fallen behind.
9. Inflection classes, from a law that splits an affix by the end of the stem. They come from history alone, like stem change.
10. A second root for a verb pair, made from another verb.

**Smaller**

11. A copula with a negative form of its own, and another for places.
12. Applicatives, from the verbs and adpositions that the languages have.
13. Markers of topic, from demonstratives or *as for*.
14. Interjections and ideophones: a list in the lexicon and a paragraph. Ideophones may break the phonotactics, so they need an exception from that invariant that names them.
15. Sample paradigms of two rare words, so that the levelling of rare words shows.

## Phase 6: sound change

1. A tone that moves to the next syllable when its vowel is lost. Today it goes with the vowel. Tones mostly outlive their vowels, so this is nearer to a fault than an idea.
2. Tone rules across words. They act when a sentence is put together, so the examples need a line for what is said beside what is written.
3. Harmony by height; harmony that arises by rounding or takes in high vowels; consonants that block it or take part. `Harmony` is two sets of vowels, and blocking consonants need a third list, which every function that asks for the set of a stem must heed.
4. Sporadic changes: assimilation at a distance, contamination (a word pulled towards another of its field, as in counting), and taboo. The last two need a partner or a reason in the log.
5. A word with a sample paradigm may be struck too. The change then has to run over every cell.

## Phase 7: words

1. Branches build words from what the epoch has, not the parent. Today new words are all made at the start of a branch so that every law shapes them. To change this, words are made in their epoch and go through only the laws still to come, as loans do already.
2. A word that the lender lost later can be borrowed. Loans already read the lender's form at the date of contact; the lender must also hand on the words it had by then.
3. Affixes with conditions on their base beyond its class (its meaning, its last sound, its length), and two that compete for one use, one of which wins over time.
4. Linking vowels in compounds, drawn or left over from an old genitive.
5. Numerals: bases other than 5, 10 and 20, and numbers above a low limit that are given up.

Items 1 and 2 change the order in which a branch is made. Do them first, with `replay` over 300 seeds.

## Phase 8: world

1. Words that rulers take from their subjects. A contact in the other direction, with other fields: land, plants, food.
2. A standard language kept alive after its empire: a source of loans that no longer changes, as Latin was. It needs the forms of a language at a date, which loans have already.
3. Names of languages given by neighbours, and names that change. The scholars' older works could use the older name.
4. Changes of borders between modern states, with a reason for each.
5. Religion, as far as it touches language: whose script, whose loanwords, whose names. No more than that, since rich worldbuilding is not an aim.

## Phase 9: writing

1. Columns, and lines in alternate directions. The engine draws the direction, and the publisher has to set it. Columns for the inscription and the sample of text only, not for words in running prose.
2. Cursive in steps: first some letters join, then most.
3. Numbers that multiply or subtract. The invariant that numbers read back the same covers them.
4. Quotation marks, in the scripts young enough to have them.
5. Scripts of other families change like those of the family.
6. Kerning, for pairs with a large gap. Last, since hardly a reader would see it.

## Phase 10: the book, and what is left over

1. Index of scholars, and page numbers in the English finder and the lexicons.
2. More phrasings for numerals, kinship and the introductions to inflection tables.
3. Disputes that stay open, or in which most scholars hold what the tree says is wrong. The author may follow the evidence and be mistaken, and the viewer shows it. This needs what phase 2 builds.
4. Works that are discussed: a paragraph on two or three of them, by the claims they already have in the record.
5. The polish pass: each request gets the openings and turns of phrase used so far, as a list to avoid. The list must go into the cache's key, and requests then depend on those before them.
6. The pages and IDEAS.md are gone over, and the ideas left out move to DESIGN.md.

## Large ones, each by itself

Each changes what other parts take for granted. None belongs in a phase, and each needs a plan of its own.

- **An ancestor with a literature,** like Latin. The analysis, the reconstruction and the order of the chapters all take the attested languages to be the leaves of the tree. In return the book gets what makes Indo-European and Romance studies what they are: a reconstruction that can be checked against texts.
- **Mixed settlement:** a region with two peoples. Every function of `world/` that asks who holds a region gets one answer now.
- **Root-and-pattern morphology.** Words are strings of segments with affixes at their ends, and laws, harmony and paradigms all rely on it.
- **Polysynthesis,** most of which is noun incorporation and long agreement. Phase 4 builds half of it. Look again after that.
- **Switch reference.** Rare over the whole world, but common in some parts of it. It fits the construction for chains of actions, so it is the smallest of these.
- **Dialects.** A language is one grammar and one lexicon. They would be short-lived branches that meet again, which the tree can't hold.

## Leave out

- **Clicks.** As a regular part of the inventory they are native to one part of Africa, so at their true frequency hardly any family would have them.
- **Intonation.** Nothing in the simulation would act on it, and the book would have only drawn statements about it.
- **Laws that spread word by word.** Correspondences, the order of laws and the test for phonemes all rest on laws without exceptions. Sporadic changes give the exceptions that a reader sees.
- **Mixed languages and creoles.** They have no single parent, and the book is about a family tree.
- **Idioms and registers.** The example sentences are built from meanings, and there is no text long enough to show a register.
- **Climate.** It would only give another reason for migrations, which have enough.
