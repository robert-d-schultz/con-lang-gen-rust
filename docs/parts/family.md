# The family

## The tree

`engine/src/tree.rs`, `data/family.toml`. The proto-language is 3,000 to 4,500 years old. Four to seven languages are living, two or three splits below it. Most languages split in two, some in three. Zero to two extinct languages end at the date of their texts, 200 years ago at the latest. Such a language is a side branch of an ancestor, or it splits off on the way to a living language (`sole_survivor`). That makes a new ancestor with a single survivor, as only Modern Greek is left of Ancient Greek. No branch is shorter than 500 years.

A node's id is its path of letters from the root (`a`, `ab`); the root is `proto`. A law applies at most once on a lineage, so each stage has changes of its own. Sister branches may share a law, as parallel developments.

## Names

`engine/src/names.rs`, `[naming]`. Names are given last, once all languages exist.

- A language with no descendants has its own word for "person", "man", "we" and so on: the first that is unlike every name taken. Unlike means three letters apart, accents left aside, since Pjẹ́npū̀ñ and Pjẹ́npų̈̄̀ look the same in running text.
- The family is named by the proto-language's own word, as Bantu is.
- An ancestor of a branch gets its name from its students, since nobody could know what its speakers called it. Only the proto-language is *Proto-X* in print (`names::printed`). The ways and their weights are in `[ancestor_names]`:
  - One with a single living descendant is an older stage of it, like Ancient Greek or Old English: *Ancient X* if it is 1000 years old or more, else *Old X*. If nothing written is left of it, it is *Pre-X*, like Pre-Germanic. If the older of two such ancestors would get the same name, it is named in another way.
  - One with several is named after the realm its speakers ruled or the land where it was spoken, with "coast language" in its own words if its speakers had moved to a new kind of land, or with the beginnings of the names of two descendants (Khoisan), or with both names joined, the first in a combining form (Indo-European). The last is open only if that language makes adjectives with a suffix and puts the modifier first in compounds. After a realm or a land it has the genitive of that name ("of X") in the language the name is from, or, if that marks no genitive on nouns, "Common" before it (Common Slavic). A language known from writing is never "Common", and without a genitive it is named in one of the other ways. What English adds to a name is always a word of its own ("Ancient", "Old", "Common") or a familiar prefix ("Pre-", "Proto-"), never a suffix, so that whatever else is in a name belongs to the invented languages. If none of these is open, it has its own word for "person" and so on.
  - The introduction of the book says where each name comes from.
- No name is that of a real language, or one letter from it, be it of a language, a land, a state or a realm.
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
