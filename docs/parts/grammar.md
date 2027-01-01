# Grammar

`engine/src/grammar/` for what a grammar is, `engine/src/sentence/` for its sentences, `engine/src/history/grammatical.rs` for change. The data are in `data/grammar.toml`, `data/functions.toml`, `data/grammar_change.toml` and `data/sentences.toml`.

One rule runs through all of it: **the grammar states only what it has forms for.** Alignment, morphological type and negation are derived from the forms there are, not stored as drawn. A language without inflectional affixes is isolating, whatever type was drawn first.

## Inflection

Four hosts inflect: nouns, verbs, adjectives with demonstratives, and personal pronouns. An exponent is an affix, a particle, reduplication or a change of the stem.

- **Unmarked values** nearly always have no ending; the chance is set for each category (`zero_unmarked`). Their names say what the marked ones leave over: `PRS` beside a past and a future, `NPST` beside a past alone, `NFUT` beside a future alone; `NREP` where only hearsay is marked, and `DIR` where inference is too. Definiteness is marked closer to the noun than case.
- **Gender** goes by groups of meanings, then by the ending of the stem, with a few exceptions. Some languages without gender have classifiers.
- **What rests on what** (`rests_on`): verbs agree only where they have tense, aspect or mood, and only a language with number has gender (Greenberg's Universals 30 and 36).
- **Tense** may tell degrees of the past apart: a recent past, or a remote one.
- **Pronouns** (`[pronouns]` in the data) tell apart what nouns do. Where nouns have gender, the third person singular mostly has it too, with the affixes of the adjectives, and plural pronouns have every number that nouns have, or now and then a dual of their own. A category belongs only to the persons it fits (`Category::is_of`), so *I* has no gender. An inclusive *we* is a word, drawn by itself in a third of all languages. The verb agrees in the numbers of the pronouns, and mostly tells the two kinds of *we* apart.
- **Agreement with the object** goes only with agreement with the subject, and is there in three of four such languages. Where verbs come to agree with their subjects on a branch, they mostly come to agree with objects at once. It has its persons and numbers, with `.OBJ` after them, and a value `INTR` for a verb that marks no object. In some languages the third person has no mark. The construction `object_indexing` says whether every object is marked or only those that are definite, or people and animals. Where pronouns may be dropped, an object pronoun that the verb marks is left out, unless it tells a gender that the verb does not. Of two bare objects the verb marks the recipient.
- **Case** is far commoner where the object comes before the verb; `p` in the data may be one share for each order.
- **Prefix or suffix** is drawn for each category, by whether the language mostly suffixes and by its order (`suffixed`). Case has prefixes only beside prepositions, and rarely.
- **Inflection classes** share part of their affixes with the main class. An ending tells the class only if each class then gets enough words.
- **Suppletion** affects a few very frequent words.
- **Stem change comes only from history.** When a law has worn an ending off and only its effect on the stem still marks the value, as in *foot* and *feet*, that change becomes the exponent. It is rare, since most laws leave no such trace.
- A form that is not finite shows no tense, mood or person.

Two nouns, two verbs, two adjectives, the pronouns, a word of each class and every suppletive word have a **sample paradigm**, whose forms the laws act on. Any other word is inflected regularly from its citation form, so irregular forms show only in the sample words.

## Syntax

`syntax.rs`. A clause is a tree, and two-way **levers** decide how it is spelled out. Four of them (verb-final phrase, verb fronting, final subject, object fronting) give the six basic orders, so SOV or VSO is derived. The others order adpositions, genitives, adjectives, relative clauses, demonstratives, numbers, question words and negation, and let pronouns be dropped. This is less than current syntactic theory has, on purpose: no reader would see the difference.

`construction.rs`. What languages say in different ways is a **construction** with one of several **patterns**: comparison, possession, existence, chains of actions, object marking, focus, prohibition, wanting, purpose, giving, pairs of verbs such as 'the house burned' and 'he burned the house', what something is like, what it is, acting on oneself and on each other, the possessor of kin and parts of the body, *and*, *very*, *too*, the noun after a number, and the *you* that shows respect, which is mostly the plural. A pattern may need a form, such as a verbal noun, that not every language has, or an affix for causatives, or the pattern of another construction: only a language that possesses with *have* says 'it has' for 'there is'.

The **copula** (`copula.rs`) is the word that links a subject to a noun. It is the verb *be*, another verb (*sit*, *stand*) or a word that is no verb (*this*, *that*, *he*), or there is none, in the present or at all. A copula that is no verb has no endings, so where verbs have a past, only the present uses it, and *be* serves in the other tenses. The verb *be* goes on saying that something exists or is somewhere, whatever the copula is.

An adjective as predicate is a verb, or is linked as a noun is, or only the few common ones are. Verbs are far commoner in languages without a past tense, so the weights of the patterns go by that.

**Negation** is an affix, a particle, or the word for 'not'. In a tenth of the languages it has two parts, one on each side of the verb, as in French *ne … pas*. The second is an ordinary word (`second_negator`), and `negator` names the word that negates where that is no longer the word for 'not'.

What somebody does to **themselves** is a form of the verb, if there is one, and otherwise takes a noun such as *body* or *head* (`reflexive.rs`): with a possessor, or without one once it does the work of a pronoun. The word *self* has no known origin, so it is only ever inherited from the proto-language. What two do to **each other** has a form of the verb or the word *other*, is said like the reflexive, or takes two clauses.

Nouns for **kin and parts of the body** (`owned` in the data, which also lists exceptions such as *orphan*) are like others, or have their possessor without the genitive, or must have one: where the meaning names none, they get the pronoun of the third person. **Nouns and clauses** are joined by one word, nouns by *with* and clauses by *and*, or both by nothing. **Very** is a use of a word such as *big* or *true* (`degree.rs`), which stands where adjectives do and is often renewed, or the adjective is said twice; **too** is the same or is said with *exceed*.

## Function words

`functions.rs`. Articles, markers of possibility and necessity, and the uses of classifiers are chosen from **maps of meanings**. A marker covers a region of its map that hangs together, no two markers of a language cover the same meaning, and what none covers goes unmarked. Any such set is a possible language. The engine derives the regions from the maps, and `data/functions.toml` only says how likely each is.

- **Articles** cover a run of five steps: mentioned before, known without mention, new and to be talked of further, new and passing, no certain thing. That makes fifteen kinds, among them the definite, the indefinite, the specific and the anaphoric.
- **Modality** has two dimensions: force (possible, necessary) and flavour (ability, circumstance, duty, knowledge). A marker covers some forces times some neighbouring flavours. It can leave the flavour open, like English *can*, or the force: `DEON` says that a thing is permitted or required, but not which.
- **Classifiers** stand with numbers, demonstratives, possessors, or the noun alone, where they do the work of a definite article.

A marker is a word, an affix or, for modality, a verb. Each region has one gloss, and the gloss tells the region, so nothing else about its meaning is stored.

## What the values are for

`uses.rs`, `[uses]` in `data/grammar.toml`. The data list what the values of number, case, tense, aspect, mood and evidentiality are said of, such as what has only just happened or what the speaker concludes from traces, and for each use the values that say it, best first. The best that a language has says it, and otherwise the unmarked value or, for most cases, an adposition. So a past without rivals is the whole past, and beside a recent past it is not.

The engine picks the values of its sentences by this table, and the record carries it, so the book (`uses_view.rs`, `uses.tex`) and the viewer explain the values as the sentences use them. Uses that have one name together (`uses.whole`) are told of by that name. Each value of the verb has an example of its own, and so have the dual, the trial and the paucal.

## Sentences

`data/sentences.toml` writes each sentence once, as a meaning: who does what to whom, with slots filled from sets of concepts that make sense together. It says nothing about order, case, agreement or what is left out. `reword.rs` turns the meaning into the clause that the language's pattern asks for, so a new pattern needs no new sentences.

- The tree, the words, the gloss and the translation come from one structure.
- A role such as place is marked by a case where there is one that is still distinct, and otherwise by an adposition. An adposition thus takes over when a case is lost.
- The recipient of a gift follows the pattern of giving. It is marked by the dative or, without one, by the adposition of a goal; or it is a second object; or it is the only object, and the gift is marked like an instrument. A language with a dative always uses it.
- A verb such as 'burn' or 'break' has `comes_from` in `data/concepts.toml`: it is said of what happens to a thing and of who brings it about. By the pattern of verb pairs the use with an object has the causative affix, or the use without one the ending of the passive, or both are the same, or they are two words (`with_object`). What is thought of as coming from the thing itself, such as freezing, never has the passive: there the causative marks the other use.
- A clause knows what was said before it. A pronoun has the gender of the noun it stands for, in the clause before or, where the data name it (`stands_for`), in an earlier sentence, and the verb agrees with that. The two parts of a coordination each have their own subject.
- A noun after *two* is in the dual where there is one, and so are two people joined by *and* for the verb. A pronoun that says more than its person, such as how many, is not left out.
- A verb that depends on another and is not finite shows negation and voice only, or is bare where the language has no form for it. The subject of "begin" or "must" is marked as the inner verb asks, so it is ergative only if that verb has an object.
- A demonstrative refers back, and so takes an article only in a language that stacks the two.
- `literal.rs` puts the meaning in English twice, as it is and as the language builds it. If they differ, the second is printed as *lit.*
- No two languages of a family use the same example. The parallel text is there to be compared, so all of them tell the same one.
- Every slot must be filled by a concept of the part of speech that it asks for. The catalogue is not loaded otherwise.
- An example for an exception or a special form is given only by a language that has it (`is_called_for`).

## Change

All of it happens in the epochs, on the forms as they are by then.

**Levers shift by competition** (after Kroch). A lever may have niches, such as questions or subordinate clauses, where it is set the other way. A rival setting arises in one niche, spreads along an S-curve, and wins, fades or settles there as an exception. It wins once it would be used more than the old setting, so that the basic order is always the commoner one. The old setting may live on as a relic, and the new one gets no rival for a thousand years. If a language splits meanwhile, each daughter settles the matter for itself.

- A rival arises in proportion to how common its setting is in the world, given the order of verb and object. Drift therefore keeps to the frequencies.
- Adjective, demonstrative and number go by one another in the same way: where the adjective stands before the noun, the other two nearly always do (Greenberg's Universal 18). An adjective moves there only once one of them has.
- A lever at odds with that order attracts rivals faster. Loss of case pushes SOV towards SVO.
- What a branch gives up by drift, a pattern of a construction or a word that introduces clauses, does not come back on it.
- A construction can go back from each pattern to the one before, on another branch, and does either as often as the weights in the data say. In the long run the patterns thus stay as common as in the world.
- Where a branch loses the causative affix, a language that marked pairs of verbs by it marks the other member by the passive or, without one, has one verb for both.
- A combination that hardly occurs, such as VO with the relative clause first, does not last (`untenable`).

**Forms** change in answer to one another:

- *Erosion.* When two values have come to sound alike, a branch renews one from a word of its own, merges them, or waits. A category with one value left is lost.
- *Disuse.* Categories and values such as the dual also go while they still have forms. Rates of gain and loss balance at the typological frequencies. A category that another rests on waits for that one to go. If its forms are worn away, it is renewed, or takes the other with it.
- *Grammaticalization.* New markers come from the language's own words, along attested clines. A word becomes a particle and later an affix, and keeps the word as its etymology. Words that introduce clauses arise and are renewed the same way.
- *Copulas* arise from demonstratives, pronouns and verbs of posture or existence, are renewed from them, and go out of use, often in the present alone.
- *From value to value.* A marker goes on to another value along `[[shifts]]`: a perfective becomes a past, a recent past the general one, an ablative a genitive. Where there is a passive, the case of its agent may become an ergative: the passive is then the plain way to say who does what, and the accusative goes. It is the same affix or particle with another meaning. The value it had is gone, and with it a category left without a contrast; one that the marker is the first of begins with it. An older marker of the new value gives way, and may go over to a third, as an old past to the remote past. Only a marker that shares its form with no other category can do this.
- *Negation in a cycle* (Jespersen). A word joins the negator to strengthen it and is then always said, and later the older negator is dropped. So negation changes sides, and what negates is another word. While there are two, neither moves.
- *Reflexives.* The noun that stands for oneself is renewed, and is the only one that becomes the reflexive of the verb. A language uses that form as soon as it has it, and finds another noun when it is lost. The reciprocal of the verb comes from *other*.
- *Ranges.* An article spreads down its steps, as from definite to specific. A modal takes in a neighbouring flavour, from ability outwards to knowledge, or stops telling its force. Classifiers gain and lose uses one neighbour at a time.
- *Levelling.* An irregular paradigm is remade from its citation form, rare words sooner than frequent ones. A predictable alternation is allophony, not irregularity.
- *Persons on the verb and the noun.* Worn pronouns become marks of the subject, of the object where the subject is marked already, or of a possessor. Marks of the object go when those of the subject do.
- *Pronouns.* A dual or a case that nouns gain joins the pronouns as well, and pronouns give a number up only after nouns have. The verb then gives it up too. The third person gains gender from the adjectives. It may keep it when nouns lose theirs, and then has it by meaning, as in English. The inclusive *we* comes up as *you and I* or as a new word, and is lost again (`[inclusive]` in `data/lexical_change.toml`), once on a branch at most.
- Genders merge, small inflection classes empty into the largest, and suppletion arises and is lost.

A people that has met nobody simplifies its inflection more slowly; one under a dominant neighbour, or that rules an empire, faster (`[pace]` in `data/world.toml`).

The rates are tuned with `grammar_report`, not measured.
