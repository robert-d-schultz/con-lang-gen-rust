# Open issues

What comes out wrong. What is not built yet, or only guessed at, is in [IDEAS.md](IDEAS.md). Delete an entry when it is dealt with; if it was worth remembering, HISTORY.md or a part's page should say so.

For a **bug**, give the seed, the language's id, where it shows, what is wrong, and how common it is over many seeds if you counted.

## Bugs

- **Vowels that are predictable, but counted as phonemes:** in 12 of 405 languages of seeds 1–40, some nasal vowels occur only beside nasal consonants and are phonemes all the same. Seed 905, `a`: [ãː] is /aː/ after a nasal, yet stands in the chart. Two allophonic rules work on one sound there, and `split.rs` tests each by itself; it would have to try them together.
- **Page numbers in the table of contents with LuaLaTeX:** `--pdf` makes two passes, and Tectonic finds that it needs three before they settle.

## Not believable

Seen in `survey` over 300 families, January 2027, mostly as differences between proto-languages, which are drawn to the frequencies of the world, and living languages, which the laws have been at.

- **Simple syllables hardly survive:** 12% of proto-languages, 1% of living languages. Complex ones are still somewhat too common, 41% against 30%: a language that has them seldom loses them all.
- **The sound *f*** is in 65% of living languages, against 44% in the world: laws make it more often than they lose it, and what had [ɸ] now mostly has [f] or [h].
- **Back unrounded vowels** rise from 3% to 15%: the law "unrounding of u" brought them in on all 19 branches of seeds 1–40 that gained them, and no branch lost them. No figure for the world has been looked up.
- **One verb for both** *the house burned* and *he burned the house* is the commonest pattern in living languages, 34% against 15% of proto-languages, though most languages mark one of the two (Haspelmath 1993). The causative falls from 43% to 27%.
- **Restricted numerals** fall from 10% to 2%, against some 10% in the world (WALS 131A), since no shift leads to a restricted system (`data/numerals.toml`).
- **Agreement with the object** falls from 71% of the languages whose verbs agree to 60%, against 73% in the world (WALS 102A).
- **Weight-sensitive stress** falls from 9% to 4%. It arises only where lexical stress is levelled, and a stress shift never chooses it (`shift_stress`).
- **Harmony** falls from 13% to 5%, since it never arises on a branch.
- **Isolating languages** fall from 17% to 7%.
- **Changes of the stem** that mark a value by themselves are down to 1% of living languages, since final vowels are lost less often than before December 2026.
- **Labels that say too little.** `DIR` covers inference where a language marks only what is known from others, as 60 of the 88 with evidentials on seeds 1–40 do; it is then whatever was not reported. `PRS` covers the future where there is no `FUT`, which grammars call a non-past. Both want names of their own.
