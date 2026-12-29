# Open issues

What is wrong, missing or only guessed at. Delete an entry when it is dealt with; if it was worth remembering, HISTORY.md or a part's page should say so.

For a **bug**, give the seed, the language's id, where it shows, what is wrong, and how common it is over many seeds if you counted. For a **gap**, say what is missing and what it would take, if known.

## Bugs

None recorded.

## Not believable

Seen in `survey` over 200 families, December 2026. These are drifts between proto-languages, which are drawn to the frequencies of the world, and living languages, which the laws have been at. The causes have not been looked into; those given are guesses.

- **Syllables only grow more complex.** 91% of living languages have complex syllables, against 30% of proto-languages and about 31% in WALS 12A. None has simple ones. Vowels may be lost more easily than clusters are.
- **Vowel systems grow.** 29% of living languages have 15 vowel phonemes or more, long and nasal ones counted, against 3% of proto-languages.
- **Consonant systems grow** too: 13% have 33 or more, against 3%.
- **Stress rules decay into lexical stress:** from 14% to 32%. Weight-sensitive stress goes from 11% to 0.1%. A daughter keeps a rule only if it predicts every word (`derive_stress`), so one exception makes stress lexical, and a stress shift never chooses the weight-sensitive rule (`shift_stress`).
- **Harmony hardly survives:** 14% of proto-languages, 2% of living languages. It can be lost but never arises.

## Missing

### What the author knows

- The chapter on the proto-language still gives forms, meanings and grammar that nobody could have recovered. Only its lexicon is cut down. A **loss filter** would mark what is unrecoverable and leave honest gaps, and the viewer would go on showing everything.
- Mismatches between the mechanical reconstruction and the truth are only counted, never discussed word by word.
- An ancestor with writing has short inscriptions only, never a literature like that of Latin.

### Phonology and sound change

- Harmony by height, consonants that take part in harmony or block it, harmony that arises on a branch.
- Tone rules across words. A tone that moves to the next syllable when its vowel is lost.
- Stress that becomes weight-sensitive by a change of rule.
- Assimilation at a distance, contamination and taboo among the sporadic changes. A word with a sample paradigm can't be irregular in this way.
- Laws that spread word by word. Clicks. Intonation.

### Words

- Conditions on the base of an affix beyond its word class, and affixes that compete for one use.
- Linking vowels in compounds.
- A branch builds words from the parent's words and affixes, not from those of the epoch.
- Words that a lender lost later on its branch can't be borrowed.
- Idioms and registers. Bases other than 5, 10 and 20.

### Grammar

- Root-and-pattern morphology, and with it a real reason for abjads. Polysynthesis. Switch reference.
- Gender and inflection classes that arise on a branch. Case agreement of adjectives.
- Passives never name who did it, and classifiers don't go with demonstratives.
- Sample paradigms are all of frequent words, so the faster levelling of rare ones hardly shows.

### World

- Minorities and mixed settlement: a cell has one holder. Climate.
- Religion. Words that rulers take from their subjects. A standard language kept alive after its empire.
- Wars and changes of borders between modern states.
- Names of languages that change with time or are given by neighbours.
- Mixed languages, creoles, dialects.

### Writing

- Columns, and lines in alternate directions. Kerning.
- Scripts turn cursive in one step. Signs lose and join strokes over time, but no faster in a cursive hand or one written with ink than in one that is carved.
- Systems of numbers that multiply or subtract. Quotation marks.
- The scripts of other families never change.
- The gaps of an inscription can always be filled, since the text is known from related languages.

### Book

- Works are cited but not discussed, apart from the disputes. A dispute always goes the way of the true tree.
- The index has no pages for the lexicons, and there is no index of scholars.
- Some sections (numerals, kinship, the introductions to inflection tables) have only one or two phrasings.
- The polish pass rewrites each paragraph by itself, up to ten in a request, and no request knows what the others said, so a turn of phrase can recur.

### Project

- Comments in six files of `data/` (`family`, `grammar_change`, `numerals`, `sentences`, `word_formation`, `world`) still cite sections of the old DESIGN.md. Editing them changes the fingerprint and so every golden snapshot; point them to `docs/parts/` along with the next real change to the data.
- No CI. Nothing checks by itself that the golden books compile without missing glyphs or undefined references.

## Guesses

`data/` marks each guess where it stands; search for `guess`. The files that have no source at all are `word_formation.toml` and `scholarship.toml`, and `world.toml` has next to none. The guesses that would be most worth replacing by figures:

- the rates of grammatical change;
- how common geminates, harmony, tone rules and inflection classes are;
- the loan rates by field, which follow the order of the World Loanword Database but not its figures;
- the shifts of meaning, many of which have no attested example.
