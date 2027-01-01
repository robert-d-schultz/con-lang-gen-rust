# Words

`engine/src/lexicon/` and, for change, `engine/src/history/`.

## Concepts

`data/concepts.toml` has 606 meanings: the Swadesh list and about 400 more, none later than the Bronze Age. Each has a field, a class of stability, a class of frequency and, for many, the usual ways to build a word for it (`made`). Several concepts may share a word, by pairs from CLICS, by the stage of the colour terms (Berlin and Kay), or by the pattern of the kin terms (`data/colexification.toml`).

A language may lack a word for something its people doesn't know. Sentences allow for that. Some words only languages of a certain grammar have: two words for 'we', and verbs such as 'burn (something)' where that is another word than 'burn'.

## Built words

`formation.rs`, `data/word_formation.toml`. A proto-language has five to eight derivational affixes and a side for the head of compounds. A usual way of building, such as `agent: hunt` or `eye water` for a tear, becomes a word by the language's own affix or words, with harmony, repair and stress.

- `Lexeme.built` names the parts and whose words they were: `12.agent@proto`, or `12+45*@a` with a star at the head.
- A built word is one lexeme and goes through the laws as a whole, so it drifts away from its parts. `formation.obscured` lists the words whose making can no longer be heard.
- An affix may stop making words or be worn away. A new one grows out of a word that is the head of compounds the language has. The causative may also come from *make*, *give* or *send* said beside another verb, and then stands where that verb stood. This is how most languages get one, and without it the living languages came to say *burn* for both the house and who sets fire to it.
- In the proto-language the parts are always roots.

## Numerals

`numerals.rs`, `data/numerals.toml`. The kind of system follows WALS 131A. The record has the numbers that are single words, the order of the parts and the linking word, and `Numerals::compose` gives the rest. If two numbers would be said with the same words, there is always a linking word. Where the laws of a branch make two number words sound alike, one of them is replaced: a teen or a ten is put together again from its parts, and any other gets a new word. Which ones do is known only when the laws have run, so the branch is then run again.

On a branch the teens or tens may grow together, sums turn round, linkers come and go, and one system gives way to another.

## Kin terms

`kinship.rs`. Siblings, parents with their siblings, and grandparents each follow a pattern of sharing a word. Relatives that share a term change it together. One pattern may give way to another at the end of a branch.

## Replacement

`lexical.rs`, `data/lexical_change.toml`. In each epoch a concept's word may be replaced, at a rate set by its stability. Over the Swadesh list that is about 19% in a thousand years, the figure of glottochronology.

The successor is the word of a related concept, one built from the language's own words, or a new root of unknown origin. Extension and building are each twice as likely as a new root, if there is a way to do them.

- Shifts of meaning have a direction and mostly an attested example ("head" to "chief"). They cover pronouns, question words and conjunctions too.
- A word is never replaced by one made of it, and stops taking on meanings at `most_meanings`.
- A word is of the part of speech of its meanings. A noun "friend" that has come to mean only "with" is an adposition, with the gender and class that the rules give it as that, and the log says so (`History.conversions`).
- A new word enters at the start of the branch and goes through all its laws, as if it had been in marginal use until then. That keeps new words regular.
- The colour terms and the words of the sample paradigms are never replaced.

## Loans

`loans.rs`, `[loans]` in `data/world.toml`. Who meets whom is a matter of the [world](world.md). How likely a word is borrowed depends on its field, in the order of the World Loanword Database, and is higher for what the lender's people knows best and under a dominant lender.

- The word is taken in the form it had in the lender's language nearest the date of contact. It is fitted to the borrower's sounds, syllables, stress and tone of that moment, and goes through the laws still to come. A sound that the borrower lacks becomes the nearest it has, and a liquid is heard as a liquid (`segment.rs`).
- Each loan lists the laws that would have changed it had it been there in time. About a third have one (survey, December 2026), and the book uses them to date layers of loans.
