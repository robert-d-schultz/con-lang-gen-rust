# Open issues

What is wrong, missing or only guessed at. Delete an entry when it is dealt with; if it was worth remembering, HISTORY.md or a part's page should say so.

For a **bug**, give the seed, the language's id, where it shows, what is wrong, and how common it is over many seeds if you counted. For a **gap**, say what is missing and what it would take, if known.

## Bugs

- **Vowels that are predictable, but counted as phonemes:** in 12 of 405 languages of seeds 1–40, some nasal vowels occur only beside nasal consonants and are phonemes all the same. Seed 905, `a`: [ãː] is /aː/ after a nasal, yet stands in the chart. Two allophonic rules work on one sound there, and `split.rs` tests each by itself; it would have to try them together.

## Not believable

Seen in `survey` over 300 families, December 2026, as differences between proto-languages, which are drawn to the frequencies of the world, and living languages, which the laws have been at.

- **Simple syllables hardly survive:** 12% of proto-languages, 1% of living languages. Complex ones are still somewhat too common, 41% against 30%: a language that has them seldom loses them all.
- **The sound *f*** is in 65% of living languages, against 44% in the world: laws make it more often than they lose it, and what had [ɸ] now mostly has [f] or [h].
- **Weight-sensitive stress** falls from 9% to 4%, since a stress shift never chooses it (`shift_stress`).
- **Harmony** falls from 13% to 5%, since it never arises on a branch.
- **Isolating languages** halve, from 17% to 8%.
- **Changes of the stem** that mark a value by themselves are down to 1% of living languages, since final vowels are lost less often than before December 2026.
- **`DIR` covers inference** where a language marks only what is known from others. The unmarked value is then whatever was not reported, and wants a name of its own.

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

- Applicatives, markers of topic, interjections and ideophones, which full grammars describe.
- The reflexive of the verb doesn't go on to mark a middle or a passive, as in Latin and Russian, and no pronoun for emphasis (*the king himself*) is told apart from it (WALS 47A).
- What can be owned and what is part of its owner differ only in whether the possessor is marked or must be there. Classes of possession with affixes of their own, as in Oceania and the Americas, are missing, and the possessor can only be unmarked where there is a genitive case: one language in nine has that, against some two in five with such a split in the world (WALS 59A).
- A copula has no negative form of its own, and is the same for nouns and places.
- Root-and-pattern morphology, and with it a real reason for abjads. Polysynthesis. Switch reference.
- Gender in *they* and in the first two persons. An inclusive *we* without an exclusive one, and a *we* that is *I*. New agreement and possessors on the noun are made from the plain pronouns and so have no dual.
- Agreement with the object alone, which 24 of 378 languages have (WALS 102A), one mark for subject and object together, and marks whose order changes with the person (WALS 104A). The sample paradigms show the persons of the object with one subject only.
- Gender and inflection classes that arise on a branch. Case agreement of adjectives.
- Passives never name who did it.
- No meaning has two competing articles or modals, classifiers are never optional, and there are no indefinite pronouns. Plural and mass nouns take no indefinite article.
- Articles are said wherever their meaning and the grammar allow. In most languages they are not obligatory even there (Dryer 2014).
- Sample paradigms are all of frequent words, so the faster levelling of rare ones hardly shows.
- Two roots for a pair such as 'burn' with and without an object come down from the proto-language only. A branch can give them up and take them back while it has the words, but none makes a second root out of another verb.

### World

- Minorities and mixed settlement: a cell has one holder. Climate.
- Religion. Words that rulers take from their subjects. A standard language kept alive after its empire.
- Wars and changes of borders between modern states.
- Names of languages that change with time or are given by neighbours.
- Mixed languages, creoles, dialects.

### Writing

- Columns, and lines in alternate directions. Kerning.
- Scripts turn cursive in one step.
- Systems of numbers that multiply or subtract. Quotation marks.
- The scripts of other families never change.
- The gaps of an inscription can always be filled, since the text is known from related languages.

### Book

- Works are cited but not discussed, apart from the disputes. A dispute always goes the way of the true tree.
- The index has no pages for the lexicons, and there is no index of scholars.
- Some sections (numerals, kinship, the introductions to inflection tables) have only one or two phrasings.
- The polish pass sends ten paragraphs in a request and asks for no repetition among them, but no request knows what the others said, so a turn of phrase can still recur.

### Project

- With LuaLaTeX, `--pdf` makes two passes. Tectonic finds that it needs three before the page numbers in the table of contents settle.
- No CI. Nothing checks by itself that the golden books compile without missing glyphs or undefined references.

## Guesses

`data/` marks each guess where it stands; search for `guess`. The files that have no source at all are `word_formation.toml` and `scholarship.toml`, and `world.toml` has next to none. The guesses that would be most worth replacing by figures:

- the rates of grammatical change;
- how many modals a language has and how often one leaves its force or flavour open, and the rarer kinds of article;
- how common geminates, harmony, tone rules and inflection classes are;
- the loan rates by field, which follow the order of the World Loanword Database but not its figures;
- the shifts of meaning, many of which have no attested example.
