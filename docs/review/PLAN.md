# Plan for the review of 31 December 2026

How the 83 findings of [REPORT.md](REPORT.md) get fixed, in what order, and how each stage is known to be done. Both files are temporary: the last stage deletes them, and [HISTORY.md](../HISTORY.md) names the commit that still has them.

Starting point: commit 583e68b, where the whole test suite passes (370 tests).

## Rules for the whole work

1. **One branch per stage,** one commit per finding or per group with one cause, the finding's number in the message. A stage is merged into `master` locally when its check passes. Nothing is pushed.
2. **See the fault first.** Before a fix, reproduce the finding with its seed. One that does not hold is struck out here with the reason, not "fixed". This matters most for findings without a "Checked" line.
3. **A test or a count for each.** What a program can check gets a test that fails before the fix. What is a matter of frequency gets a line in `survey`. Pure wording gets neither.
4. **Golden digests** are accepted once per commit that changes output, after reading the difference for a seed or two, and the commit says which parts changed.
5. **Every feature must be able to change** (DESIGN.md). A new one in stage 6 is done only when it is drawn, changes or is lost on a branch, is logged and replayed, has an example sentence, a passage in the book, a place in the viewer, a line in `survey`, and its page in `docs/parts/` says so.
6. **No figure from memory.** The report's joint figures (case by word order, adjective by demonstrative and the like) are recomputed from the WALS data set before they go into `data/`, with the chapter numbers beside them.
7. **Target for a frequency:** the share among living languages is between half and twice the world's, and proto-languages stay where they are now.
8. No subagents.

## Order, and why

Text faults come first, since they are cheap, touch every book and change no language. Sound change comes before anything tuned by counting, since it reshuffles every family. Grammar frequencies come before new grammar, which builds on them. The book's new parts come last, so that they describe the finished grammar.

| Stage | What | Findings | Changes the languages? | Record version |
| --- | --- | --- | --- | --- |
| 0 | Safe ground | 1 | no | – |
| 1 | Text, viewer, polish, docs | 24 | no | – |
| 2 | Example sentences | 9 | no, only their sentences | – |
| 3 | Sound change and numbers | 10 | yes, all | – |
| 4 | World, writing, names | 16 | yes, where a word was missing | 34 |
| 5 | Grammar: frequencies and universals | 6 | yes, all | 35 |
| 6 | Grammar: what is missing | 6 | yes, all | 36 and up |
| 7 | The book: new parts and layout | 11 | no | – |
| 8 | Close | – | no | – |

## Stage 0: safe ground

- Branch, report and plan in the repository.
- `survey` gets the lines that the later stages are judged by, and its output at the starting commit is kept for comparison: front rounded vowels, dental fricatives, /ɸ/ beside /f/, like consonants in a row, numbers that sound alike, orders of adjective, demonstrative and numeral, case by word order, prefixed case, agreement without tense, gender without number, patterns of each construction, tenses gained.
- Fetch the WALS data set into the scratchpad and compute the joint figures for stages 3, 5 and 6.
- **FIRST-19** The stop hook's fingerprint takes in snapshots and proptest regressions.

**Done when** the golden digests are unchanged and the "before" figures match the report's.

## Stage 1: text, viewer, polish, docs

Nothing here changes a record, so any change in `records.snap` is a mistake.

*Wrong or broken sentences*

- **PUBLISHER-CONTENT-06** The missing space after the passage on society. New test over whole books: no `[a-z]\.[A-Z]` in running text.
- **FIRST-05** One filter for *a* and *an*, used by templates and `scholarship.toml` alike. Same test: no "a" before a name in a vowel.
- **SENTENCE-01** The template learns on which side the complementizer stands. Test: statement and example agree.
- **SENTENCE-04** The claim about the possessive affix depends on whether the pronoun is dropped; "position alone" only where nothing marks the possessor.
- **FIRST-01** Rules for inflection classes are measured on the words that have the ending. Test on seed 14.
- **FIRST-13** Three kinds of vowel together are "a vowel".
- **PUBLISHER-CONTENT-11** The earlier form is glossed without the value that did not exist yet.
- **WRITING-01** A language that exchanged its script says what it gave up, for what and when.

*Conventions*

- **PUBLISHER-CONTENT-04** The imprint speaks of the works in the References; a short list names the real standards used (WALS, Berlin and Kay, Swadesh, the Leipzig rules). The passage in `docs/parts/book.md` that says everything is invented changes too.
- **PUBLISHER-CONTENT-05** Hyphens and asterisks in the table of reshaped affixes.
- **PUBLISHER-CONTENT-13** The abbreviations no longer use up "Table 1".
- **FIRST-21** Finish the check that was stopped, in a cheaper way: put a marked string with LaTeX characters into every name and gloss at once and render one book, not one book per field. Escape what shows up. The same test stays in the suite.

*Polish pass*

- **POLISH-01** Keep the reply in memory first; a failed write of the cache is reported and the book is written.
- **POLISH-02** Pass the token limit to the program in an environment variable, and say in the example file, the docs and the estimate that the cap is approximate for `command`.
- **POLISH-03** Errors give the line number and the kind of mistake, never the text.
- **POLISH-04** No redirects.
- **POLISH-05** Opposites join the guarded words, refused when they vanish as well as when they appear, and a rewrite must keep about half of its source's content words. The threshold is set by giving neighbouring paragraphs as answers, as the reviewer did, and by harmless rewrites, which must still pass.
- **FIRST-07** Names of states, realms, outside families and people are protected.

*Viewer and docs*

- **POLISH-06** Changes in numerals and kin terms on the history page. **FIRST-18** No "from: null". **FIRST-11** Short glosses for names. **POLISH-07** The seed as written, not as a rounded number.
- **FIRST-12** The outdated figures and missing files. **FIRST-20** The misplaced comment and the typo.

**Done when** `publisher` passes, `records.snap` is untouched, and seed 42 builds to a PDF with a clean log.

## Stage 2: example sentences

- **MINER-RECORDS-01** `split` finds an exponent by its category and host, not by its gloss alone. Test: a particle's word is never the noun's.
- **SENTENCE-02** A pronoun for the subject of the clause before takes that subject's gender; the default stays for one without an antecedent.
- **SENTENCE-03** A bare verb is the stem with the unmarked value of each category and no agreement. Commands are called "the plain verb" only where they have no ending.
- **SENTENCE-05** With an auxiliary or *begin*, the inner clause decides whether the subject is ergative. *Want* keeps the ergative, and the text says so.
- **SENTENCE-06** A noun with a demonstrative counts as mentioned before.
- **FIRST-02** Another noun than *guard*; loading the data checks the part of speech of every slot, which will show any others.
- **FIRST-10** Herders eat something that is eaten.
- **FIRST-03**, **FIRST-04** Literal translations: *his* and *her* are looked for as well; the second verb is inflected by its subject.

**Done when** the new tests pass and the counts of the report for these nine come out at zero.

## Stage 3: sound change and numbers

The order matters: first how laws work, then how often they strike.

1. **SOUNDCHANGE-01** The three losses of final vowels spare stressed ones. Where a law still removes a stressed vowel, as in hiatus, its stress goes to the nearest vowel left, inside the function that applies a law. This differs from the report's proposal to restress afterwards: the trial of laws, their interactions, the splits and the replay all call that one function, so they cannot disagree. Test: no word with a vowel is ever without stress between two laws.
2. **SOUNDCHANGE-04** Two like short consonants of one morpheme become one long one where a long one may stand, and one short one elsewhere, in the same function.
3. **SOUNDCHANGE-02** Laws per epoch in proportion to its length, at least one for a branch.
4. **SOUNDCHANGE-03** Each pair of a split is judged by itself, and by the last stage. The reviewer's check, mapping back and running again, becomes a test.
5. **LINGUIST-GRAMMAR-15** Metathesis only after an obstruent, a nasal or a word edge.
6. **FIRST-16**, **FIRST-17** The search for a second sound, and rules with a pair as target.
7. **MINER-RECORDS-02** After a branch is run, number words that sound alike are found; the later one gets a new word or is built again from its living parts, and the branch is run again with that change in its log. `evolve` already runs a branch twice for stress. `numbers_are_told_apart` compares sounds from then on, not word ids.
8. **LINGUIST-GRAMMAR-01**, **LINGUIST-GRAMMAR-14** Last, with everything above in place: a pressure for marked sounds beside those for crowded systems, so that front rounded vowels, dental fricatives and /ɸ/ beside /f/ are resisted and undone. Only then the weights of single laws.

**Done when** `engine` and `replay` pass over 300 seeds, the shares of these sounds meet the target, and none of the entries under "Not believable" in ISSUES.md has got worse.

**Risk:** items 1 and 2 touch the function that everything rests on. They go in one at a time, each with its own run of `replay`.

## Stage 4: world, writing, names

*World*

- **WORLD-01** A people knows the sea or the mountains if the cells of its land show them.
- **WORLD-02** Nobody conquers, and nobody loses land, once the modern states begin.
- **WORLD-03** The table gives the date of the conquest, and the first influence is told as what it is.
- **WORLD-04** The size of a realm is counted from the finished holdings.

*Writing*

- **WRITING-02** Marks that nothing uses are dropped with unused letters.
- **WRITING-03**, **WRITING-04** One cause: the uses of a letter leave out those with a mark. They are counted under the sound without the mark.
- **WRITING-05** A pair of letters that already writes a sound is passed over. **WRITING-06** The log tells a pair from a letter (record version 34).
- **WRITING-07** Loans later than the spelling have no older form in it. **WRITING-08** Supports weighted by tool. **WRITING-09** Letters with one name get another vowel or an epithet.
- **FIRST-14** The chances fixed in code move to `data/`.

*Names*

- **FIRST-08** Lands and states are checked against real languages, as languages are. **FIRST-09** Word signs that would share a name keep more of their gloss.
- **FIRST-15** *Fusional* only where an affix has two meanings.

**Done when** `all` passes and the report's counts for these are zero.

## Stage 5: grammar, frequencies and universals

- **LINGUIST-GRAMMAR-06** The orders of demonstrative and numeral are drawn by that of the adjective, and rivals keep to it.
- **LINGUIST-GRAMMAR-07** Case by word order; the side of the affix drawn for each category, case prefixes rare and only with prepositions.
- **LINGUIST-GRAMMAR-08** Every pattern of a construction can be left as well as reached. A test computes where the rates lead and compares that with the weights. The rule that a branch does not take back what it gave up stays.
- **LINGUIST-GRAMMAR-13** Existence with *have* only where possession has it, at the draw and after.
- **LINGUIST-GRAMMAR-10** No agreement without tense, aspect or mood; no gender without number; at the draw and before a loss.
- **LINGUIST-GRAMMAR-04** Giving becomes a construction like the others: recipient marked, two objects, or the recipient marked as object. Marked without a dative, it takes the adposition of the goal.
- **SENTENCE-04** is looked at once more, since the possessor's marking depends on case.

**Done when** `engine` and `replay` pass and `survey` meets the target for each.

## Stage 6: grammar, what is missing

The largest stage. Each item is a merge of its own and a point to stop at.

1. **LINGUIST-GRAMMAR-05 Pronouns.** Gender on the third person and the numbers of the noun are copied to pronouns as case is now; agreement gets the same numbers; inclusive *we* is drawn by itself; a polite *you*, mostly the plural. First, since items 2 and 5 grow out of pronouns.
2. **LINGUIST-GRAMMAR-02 Objects on the verb.** A category of its own, nearly always beside agreement with the subject, for all objects or only for definite or animate ones, arising from worn object pronouns. Agreement with the object alone (6% of languages) is left out and noted in ISSUES.md.
3. **LINGUIST-GRAMMAR-03 The copula.** Two constructions: qualities with a copula or as verbs, and nouns with a copula always, not in the present, or never. New copulas from demonstratives and posture verbs.
4. **LINGUIST-GRAMMAR-09 Where tense and case come from.** *Finish* to perfective to past, *come from* to recent past, ablative to genitive and ergative, and negation in two stages (Jespersen's cycle). Needs changes from one value to another, not only from word to value.
5. **LINGUIST-GRAMMAR-11 Reflexives and reciprocals,** as constructions: a word from *head*, *body* or *self*, or an affix on the verb. Then nouns that must have a possessor, a separate *and* for clauses, and words of degree.
6. **LINGUIST-GRAMMAR-12 Pairs like *burn* and *burn*.** Such verbs get a valency, and each language a habit: causative, anticausative, one verb for both, or two roots. The sense of *sink* is mended.
7. For stage 7: example sentences that show each value of evidentiality, mood, aspect and tense.

**Done when,** for each item, rule 5 is met, `all` passes, and the golden seeds show the feature somewhere.

**Left out on purpose:** applicatives, topic marking, and interjections and ideophones, which LINGUIST-GRAMMAR-11 names in passing. They go into ISSUES.md as gaps.

## Stage 7: the book

- **PUBLISHER-CONTENT-02** A short section for each category: what each marked value means and when it is used, from `data/`, with an example. First, since it uses the sentences of stage 6.
- **PUBLISHER-CONTENT-12** Examples get labels and statements refer to them. To be tried in Tectonic first: `expex` has a way of its own to refer to examples.
- **PUBLISHER-CONTENT-01** The descendants under each entry of the proto-language's lexicon.
- **PUBLISHER-CONTENT-03** An English finder, as a list of entries and not a grid, so that it works for any number of languages. Loans and replaced words are marked.
- **PUBLISHER-CONTENT-10**, **FIRST-06** Romanized forms first in the index and the cognate tables, IPA after; sorted without regard to accents.
- **PUBLISHER-CONTENT-08** The form before the gloss in the sections on history.
- **PUBLISHER-CONTENT-09** Cases as rows and numbers as columns wherever a noun's paradigm allows it.
- **PUBLISHER-CONTENT-14** More than twelve clusters are a table of first by second consonant.
- **PUBLISHER-CONTENT-15** A scale and a north arrow on the maps, and a list of the lands with position and meaning of the name. No list of their holders, which `docs/parts/book.md` rules out.
- **PUBLISHER-CONTENT-07** Events before the first texts are worded as inferences and name their evidence: loans, names, sites. Failed raids from that time are left out; everything stays in the record and the viewer.

**Done when** `publisher` passes, the PDFs of seeds 42, 45 and one other have clean logs, and I have looked at the changed pages as images.

## Stage 8: close

- `all`, and `replay` over 300 seeds. `survey` before and after side by side.
- Read one chapter of each kind in two new books, by the checks in REVIEWING.md, for what the changes broke.
- REVIEWING.md gets the fifth reading with its table of before and after, and new checks where a finding is a rule. HISTORY.md gets the record versions. ISSUES.md gets what is left.
- Wipe `build/` and build seed 42 there. Delete `docs/review/`.
