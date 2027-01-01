# The book

The publisher turns a record into `pamphlet.tex` and builds the PDF. It decides nothing about the languages. `publisher/src/*_view.rs` arrange the facts, and the templates in `publisher/templates/` phrase them.

## Plan

1. **Front matter:** author, preface, abbreviations, conventions, guide to the romanization.
2. **Introduction:** the speakers and their world, the family tree, earlier scholarship, the plan of the book.
3. **The living languages,** a chapter each.
4. **The written languages,** a part for each era, the latest first.
5. **The reconstructed languages:** first the comparison, which is the evidence for the rest; then the ancestors, the latest first; last the proto-language.
6. **Appendices:** one text in every attested language and the proto-language, and an English finder, which lists for each meaning the word of every attested language, where it has that from if it is not the old one, and the proto-language's.
7. **Bibliography, indexes, colophon.**

A chapter has phonology, morphology, syntax with glossed examples, writing, the history since the parent, and a lexicon. `view.rs` sorts the languages by how they are known and then by date, so each comes before the one it descends from.

**Nothing leans on a chapter to come.** Attested languages and the proto-language are described in full. An ancestor is compared with the daughter most like it, which the reader has met.

**Some things are hidden.** The proto-language's lexicon leaves out the words that no attested language continues, and marks those that only one branch has. The living languages have their whole lexicon printed; an extinct language the words of its texts and those that are new; an ancestor only the new ones. Each entry of the proto-language names the words that continue it in the attested languages, with their meaning where it changed (`finder_view.rs`, `language_view.rs`).

## Prose

- **Every sentence reports something about this family.** Common knowledge ("neighbours grow alike") never stands as a statement of its own. It may support a finding in the same sentence: "As often happens when a mobile people loses its land, they took that of a neighbour, X".
- **The register is a monograph's:** no scenes, no rhetorical questions, no detail that the record doesn't have, and the terms of the field instead of paraphrase.
- **Hedge what is reconstructed.** Such forms have an asterisk, in the ancestor's own chapter too.
- **Shares, not counts, of the vocabulary.** The lexicon is a sample of what a language has, so the text says "about 18 percent of its vocabulary was borrowed", never "25 words". The filters `n|share(of)`, `percent` and `rate` (for tables) do this (`shared.rs`). Things that are complete, such as sounds, laws and languages, are counted.
- **Vary the recurring sentences.** `say(key, plain=[...], cautious=[...], brisk=[...])` draws a phrasing by the author's manner; `toned` and `variant` are its simpler forms. A key is `<language>/<kind>`. The last pick of a kind is left out of the next draw, so neighbours differ, and a phrasing added to one kind doesn't reshuffle another. Captions, headings and examples are the same everywhere on purpose.

Text is escaped for LaTeX by default, and templates mark what is markup. The delimiters are `((* *))` and `((( )))`. `sep(loop.revindex)` gives what stands between the items of a list in running text, ", " and " and " unless other words are passed.

## Scholarship

`engine/src/scholarship/`, `data/scholarship.toml`. The engine makes the author, the literature and the arguments once the family is finished. People, dates and titles are drawn. What is said about the languages is not: `evidence.rs` reads it out of the log.

- The author has a manner, cautious or brisk.
- The 10 to 25 works agree in their dates: scholars have careers, replies come after claims, nobody answers themselves.
- An article names a law or two on a branch and may give the first its finder's name.
- A dispute needs facts on both sides: two branches that share laws by accident, and something that speaks against grouping them.
- All of this is invented, and the book says so in three places. A test keeps out the names of well-known linguists. The real standards that the text names, such as WALS or the Leipzig rules, have a short list of their own after the references; one that a template names anew goes in there.

## The world in the introduction

- How a people lived has a table of its own, by the traits of [world.md](world.md#peoples).
- How many lands a people or a state had, and how often land changed hands, is never printed. The engine counts them, but no scholar could, and a list of them reads like a score.
- A table lists the lands, with the meaning of each name, the part of the area, and the lands next to it. Who had them when is not in it.
- **What was before the first texts is inferred, and says from what.** The first texts are the oldest writing of an attested language or of another family. An event before them is told only with evidence that is in the record (`inference_view.rs`): the name of the land, loanwords from those who had it, sites of the culture there, or a language of the branch that is spoken there later. A split names the sound laws of its branches instead, and its cause is not given. Attacks that took no land, and changes of hands outside the family, are left out for that time. The record and the viewer have them all.

## Notation

- `notation.rs` prints rules as textbooks do: abbreviated features, αplace, `>` for a law and `→` for a living rule. The record keeps the plain form.
- Of a law with several rules only those are printed that changed a word on this branch, and one change in several surroundings is one line, with *or* between them.
- `outcome_view.rs` puts under a law's rule which sounds it changed, read off the words.
- Forms are labelled only with values they have and that don't go without saying. Persons stand in the order 1, 2, 3, affixes have hyphens, and the order of affixes is given as a template.
- A paradigm table that would only repeat another with a particle added is a sentence instead, and a grid of which only one row and one column are filled is printed as two lists side by side. A noun has its cases in the rows and its numbers in the columns, and its forms for a possessor in a table of their own. The cases of pronouns are rows where there are more of them than pronouns. The caption cites the word.
- More than twelve clusters of two consonants are a table of the first by the second, so that its gaps show; longer ones are listed in the text.
- **The romanized form comes first** where a word of any language is cited beside others, in the tables of cognates and the index as in the lexicon, and its transcription after it. Lists are sorted by letters, with accents and capitals counting only between words that are otherwise the same (`index_view.rs`).
- **A word in a history is cited by its form and then its gloss**, *\*taka* 'hand', in the form that it had when the change happened (`past_form.rs`). A gloss alone names no word.
- **The book says what each value of a category is used for.** `uses.tex` tells it after the paradigms, from the `uses` of the record, with an example for each.
- **A statement on the syntax ends with the numbers of the examples that show it.** `syntax.tex` lists them for each statement, `example_numbers` in `render.rs` prints those that the language has, and a compared language refers only to examples printed in its own chapter.
- Dates are years BCE and CE (`dates.rs`), while the record and `data/` count years before the present. They are counted back from 2000, though the book is of the 2020s, so that round dates stay round.
- Something that happened in an epoch has a period, "between about 1000 and 1500 CE", since the log knows no more.
- What varies in the syntax is told with the statement that it varies from.
- When peoples drive one another on, the chain is one sentence under the event that set it off.

## Maps

`map_view.rs`, `territory_view.rs`. A map shows coasts, lakes, large rivers and mountains, and on these only the extent of the peoples it is about.

- Limits are soft, dotted and dated. A reconstructed language gets an ellipse, since nobody could know more. Solid lines are for the borders of modern states.
- Areas are told apart by hatchings with a key, not by names or greys on the map.
- The spread of the family is one map of nested, dated fronts, each a whole line, with a numbered arrow for each migration.
- Regions are never drawn.
- A bar below each map gives the scale, and an arrow the north.

## Other figures

- **The family tree** is a circle: the proto-language in the centre, time running outwards, an arc at each split. Each name links to the language's chapter, as in the table below it.
- **Vowel charts** come with sound laws and allophonic rules, one small chart each. All laws on one chart were a tangle.
- **Syntax trees** are rare, one or two in a book, where word order hides the structure.
- **Kin terms** have the usual chart of triangles and circles around *ego*. Long words wrap, and TeX puts each generation below the lowest word of the one before.
- **Descent of a script** shows the same signs in each language that uses it.

Figures are TikZ with integer coordinates, so that TeX does the trigonometry and no float in the publisher depends on the platform.

## Typesetting

`--pdf` builds with [Tectonic](https://tectonic-typesetting.github.io/), one executable that fetches the packages it needs, or with LuaLaTeX if that is missing, and reports the faults in the log (`pdf.rs`). `./check.sh books` does so for the golden seeds ([TESTING.md](../TESTING.md#checking-a-book)). The templates keep to what both can do.

- Tables are `tabular`, `tabularx` or, over several pages, `longtable`. Don't use `tabularray`: it measures each cell several times, and with only the small tables in it, it took five sixths of the time of the whole book.
- `longtable` forgets the floats at the top of its first page and lets the text run off the foot. The preamble mends that; an overfull `\vbox` in the log means that text is lost. The trials of `multicol`, which would log the same, are silenced.
- Names and forms do not hyphenate, and some are very long. In the narrow cells of a table they go through `\fit`, which sets a word smaller if it is wider than its cell; `\gl` lets a gloss break after a dot. A table that can grow with the language is a `longtable`.
- The bibliography and the indexes are written straight into the LaTeX, so no Biber or index program is needed.
- Glosses use `expex`, trees `forest`. The text font is Charis SIL, loaded by file name.
