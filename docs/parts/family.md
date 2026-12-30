# The family

## The tree

`engine/src/tree.rs`, `data/family.toml`. The proto-language is 3,000 to 4,500 years old. Four to seven languages are living, two or three splits below it. Most languages split in two, some in three. Zero to two extinct languages are side branches that end at the date of their texts, 500 BP at the latest. No branch is shorter than 500 years.

A node's id is its path of letters from the root (`a`, `ab`); the root is `proto`. A law applies at most once on a lineage, so each stage has changes of its own. Sister branches may share a law, as parallel developments.

## Names

`engine/src/names.rs`, `[naming]`. Names are given last, once all languages exist.

- A language with no descendants has its own word for "person", "man", "we" and so on: the first that is unlike every name taken. Unlike means three letters apart, accents left aside, since Pjẹ́npū̀ñ and Pjẹ́npų̈̄̀ look the same in running text.
- The family is named by the proto-language's own word, as Bantu is.
- An ancestor of a branch is named after the land where it was spoken, since nobody could know its word before reconstructing it. It is printed as *Old X* if there are inscriptions in it, and as *Proto-X* if not (`LanguageNode::printed_name`).
- No name is that of a real language, or one letter from it.
- Lands are named by the first people of the family to live there. Names of persons are handed down by meaning and said in each language's words of the day.

## The romanization

`engine/src/phonology/orthography.rs`, `data/romanization.toml`. A family has one scheme. A sound has the same letter in every language, and no two sounds share one; the neighbours' words are written in it too. A language's `orthography` is the part of the scheme it uses.

The letters are given out when all languages have grown, since who needs a letter depends on all of them. The commonest sounds choose first, from rows that run from a plain letter through diacritics to a special letter. Length, nasality, ejection, aspiration and tone have marks of their own, chosen so that no two get in each other's way. Tone is always written.

The scheme has an invented past (`scholarship.romanization`). It is a scholar's, a modern one that replaced an old one, or the author's own proposal. The old one's faults are real: the engine looks for words that it would write alike, and if there are none, the family has never had another scheme.

## Comparison

`engine/src/analysis.rs`. The attested languages are the leaves of the tree, living or extinct.

- **Cognates** are words with the same lexeme id. Ids are unique in the family, and a word keeps its id down the tree. A loan is a new lexeme and no cognate of its model.
- **Correspondences** say what each proto-language sound became. They come from an exact record of which segment descends from which, not from aligning forms afterwards. Where one law explains a reflex, the reflex gets its condition ("between vowels").
- **Retention** and the percentages of shared words are counted on the Swadesh list.

## Reconstruction

`engine/src/reconstruction/mod.rs` runs a simple comparative method, to see how much of the proto-language could be recovered. It aligns cognates and picks for each place the sound from which the cheapest changes lead to all the reflexes (Sankoff's algorithm). It never sees an ancestor's words.

It is told which words are cognate and how the family divides, which a scholar would have to find out, so its figure is an upper bound for so simple a method. It mostly gets 60 to 90 percent of the sounds right in the words it can reconstruct. The book speaks of agreement with "our reconstruction", not of right and wrong, since its author doesn't know the truth.
