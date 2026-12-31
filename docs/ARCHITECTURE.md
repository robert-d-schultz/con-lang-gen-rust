# Architecture

| Folder | What |
| --- | --- |
| `engine/` | `conlang-engine`: the simulation. A library and a small program |
| `publisher/` | `conlang-publisher`: record to LaTeX, fonts and PDF |
| `viewer/` | One static web page |
| `data/` | Catalogues and weights, read by the engine at run time |
| `schema/` | The record's JSON Schema, generated from the Rust types |
| `golden/` | Golden seeds and their expected output |

The programs' options are in the comments at the top of `engine/src/main.rs` and `publisher/src/main.rs`; the usual commands are in the [main README](../README.md).

## The family record

`FamilyRecord` in `engine/src/record.rs` is one JSON document of about 6 to 13 MB, and up to 20 for the largest families. It holds:

- the seed, the engine's version, the fingerprint of the data files and the schema version;
- the `world`, and the `outsiders`: languages of other families, as far as their neighbours borrowed from them;
- `root`, the tree of `LanguageNode`s, each with its date, its `Language`, the `History` that made it from its parent, and its children. A `Language` holds its sounds, words and grammar, what follows from them (`statistics`, `renderings`, `alternations`) and what was made for it (its name, `orthography`, `sentences`, `writing`);
- the family's `romanization`, and the meanings of concepts and gloss abbreviations;
- `analysis` (cognates, correspondences, retention), `reconstruction` and `scholarship`.

**Forms are strings.** Segments, words, morphs and rules are written in IPA and rule notation (`ˈka˥.tu˩`, `[+nasal -syllabic] > [place=@next] / _ [-sonorant]`). They parse back without loss, and a diff stays readable. The record has every spelling and phonetic form ready-made, so that its readers never apply a rule.

**Versions.** `RECORD_SCHEMA_VERSION` in `engine/src/lib.rs` goes up when the shape changes incompatibly. The publisher refuses a record of another version. When you raise it, regenerate the schema (see [schema/README.md](../schema/README.md)), update the viewer (a test compares the two), and add a line to [HISTORY.md](HISTORY.md).

**The fingerprint** covers the text of the data files, comments included. The same seed with other data is another family.

## Stages

A family is made in stages, and the record is no part of any of them.

1. `grow` draws the tree and the world and grows the languages. The result is a `Family`: a tree of `family::Node`s and the languages of the neighbours, each a plain `language::Language` of sounds, words and grammar. Nothing changes them after this.
2. Every later stage reads the family and what the stages before it returned, and returns its own part, for each language by node id: the romanization, the names, the sentences, the writing, and last the names of the ancestors, which depend on whether they were written. The comparison, the reconstruction and the scholarship are of the whole family.
3. `generate` puts the parts together as the `FamilyRecord`, and adds what follows from each language alone.

So a stage's parameters say all that it needs, and none can use what has not been made yet. Two stages also fill in a field of what an earlier one made: the names of lands and states go into the `World`, and the written form of each word into the `Sentences`.

`record::Language` repeats the fields of `language::Language`, so that a reader of the record finds a language in one place. `record::Language::grown` gives the plain language back, for asking the engine about a language of a record, as the tests do.

## Randomness

`engine/src/rng.rs`. A stream is a ChaCha12 generator whose id is the FNV-1a hash of a name such as `world/outsiders` or `ab/grammar/change`. Changing how one part draws numbers never reshuffles another.

- The samplers (bounded integers, weighted choice, shuffling, Zipf, triangular) are the engine's own, since those of `rand` have changed between versions.
- Probabilities are decimals in the data and become integer parts per million when loaded. No float decides a choice. Weights are integers.
- Geometry that reaches the output, such as maps, vowel charts and glyphs, uses integers, or at most operations that give the same result everywhere.
- No `HashMap` or `HashSet` order may reach the output or a stream.

## A branch and its log

`history::evolve` turns a parent into a daughter:

1. The words that will be replaced are drawn, with the changes in numerals and kin terms and the epoch of each. New words join the forms at once, so that all laws shape them.
2. The parent's allophones are put into its forms, since laws act on what people said.
3. In each epoch, borrowed words come in, one to three sound laws apply, fewer if the epoch is short, fewer if the epoch is short, sporadic changes strike a few single words, and grammatical events follow, in that order.
4. At the end of the branch, stress and rhythm may shift.
5. The analysis decides which new sounds are phonemes, and inventory, phonotactics and grammar are rebuilt from the forms.

Each kind of change has a list of its own in `History`: `sound_changes`, `sporadic_changes`, `prosody_changes`, `grammar_changes`, `lexical_changes`, `lexical_losses`, `conversions`, `formation_changes`, `numeral_changes`, `kinship_changes`. An entry has its date, its cause or trigger, and everything that was drawn. The engine changes a grammar only by applying such an event, and `history::replay` does so again from the log.

A language is grown after its parent and after every language it borrows from. Such an order always exists, because contacts that would make it impossible leave no words.

## Modules

Modules use each other in one direction only.

- A type goes in the lowest module that needs it, apart from the code that draws it. That is why `history/events.rs` (what can happen on a branch) and `grammar/terms.rs` (the terms of grammar) exist.
- A data file's shape is in the `catalogue.rs` of its part, or in a module that this one uses.
- A submodule may use the types of the module it is part of. There should be no other circles.

In the diagrams an arrow means "uses", and one that follows from others is left out.

### Engine

Not drawn: `data.rs`, which gathers all catalogues into one `Catalogue`, `rng.rs`, and `text.rs`, a macro for the types that stand in the record as strings. Many modules read the `Catalogue`, but none of the `catalogue.rs` files that it is made of does. Only `generate` and the programs outside the engine use `record`.

```mermaid
flowchart TD
  generate --> record & grow
  record --> scholarship & alternation & statistics
  grow --> proto & family & world
  scholarship --> reconstruction & writing & names
  reconstruction --> analysis --> family
  writing --> sentence
  sentence & names --> family & world
  family["family<br/>the tree of languages"] --> history --> language
  proto --> language
  alternation --> language
  language["language<br/>sounds, words, grammar"] --> grammar
  world --> tree --> lexicon
  grammar --> lexicon
  statistics --> lexicon
  lexicon --> phonology
```

Inside `history`, `mod.rs` has the types of the record other than the events:

```mermaid
flowchart TD
  evolve --> kin & counting & grammatical & phonemicize & interactions & causes & derivational & prosodic & shifts & sporadic
  replay --> lexical & sporadic & prosodic
  kin --> lexical --> loans
  counting --> loans
  grammatical --> state & catalogue
  phonemicize --> state
  state["state<br/>every form, as the<br/>changes run on it"] --> loans & harmonic & split
  loans --> events
  harmonic & split & interactions & causes & derivational & shifts --> form
  prosodic --> catalogue
  sporadic --> state & catalogue
```

Inside `writing`, `mod.rs` follows the scripts through the family:

```mermaid
flowchart TD
  mod --> usage & names & numbers & inscription
  usage --> making --> compound & change
  names & numbers & steps --> change
  compound & change --> hand --> catalogue --> ink & script
  inscription --> catalogue
  script["script<br/>what a script is"] --> component & joining & likeness
  component --> shape
  ink & joining & likeness --> stroke
```

### Publisher

`view.rs` puts the book together from one module per part, and `render.rs` runs the templates in `publisher/templates/`. `shared.rs` has what several parts need and is not drawn.

```mermaid
flowchart TD
  main --> polish & font & render
  render --> view
  view --> language_view & index_view & world_view & comparative & tree_view & romanization_view
  index_view & romanization_view --> apparatus_view --> history_view
  language_view --> syntax_view & syncretism_view & kinship_view & numerals_view & writing_view
  syntax_view --> history_view
  history_view --> formation_view & grammar_view & outcome_view & phonology_view & settlement_view & vowel_chart
  phonology_view --> notation
  world_view --> contact_view & writing_view & culture_view & realm_view & state_view
  culture_view & realm_view & state_view --> territory_view --> map_view & settlement_view
  contact_view --> grammar_view --> function_view & paradigm_view
  function_view --> construction_view
  construction_view & paradigm_view --> inflection_view
  syncretism_view --> inflection_view
  font --> writing_view --> sentence_view
  comparative --> environment & profile
  profile --> syntax_view
  polish & sentence_view & comparative --> tex
```
