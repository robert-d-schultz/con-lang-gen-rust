# con-lang-gen: design document

Last updated: 2026-12-23

## Purpose and goals

con-lang-gen turns one seed into a fictional language family and a typeset PDF describing it, written as if by an English-speaking linguist who studied that family. The family has a proto-language, its daughters, and their daughters. Every form in the pamphlet comes from a mechanical, logged simulation, so the history it tells can be checked against the data.

**Principles**

- **Mechanical, not decorative.** Languages change only through explicit rules: sound laws, analogy, grammaticalization, borrowing. Every change is recorded with its conditions and examples.
- **Explainable.** Every claim in the pamphlet traces back to a fact in the generated data. Prose may vary; facts may not.
- **Reproducible.** The same seed and version produce the same family and the same pamphlet. The optional LLM polish is the one exception, and it is clearly marked.
- **Plausible over exhaustive.** Choices follow typological frequencies, so the output looks like real languages, not a catalogue of every possibility.
- **An academic voice in English.** The pamphlet reads like a grammar sketch or a historical-linguistics monograph, with tables, glossed examples, trees, and a bibliography.

**Non-goals**

- Rich worldbuilding. The world exists only to motivate splits, contact, and rates of change.
- Perfect typological coverage. Rare phenomena can come later.
- An editor. A read-only viewer for exploring the generated data is in scope; changing languages by hand is not.

## The pamphlet

The deliverable is a LaTeX monograph of any length its contents need, about 330 pages for seed 42 (40–120 was the first aim), titled something like *The Varn Languages: A Comparative and Historical Sketch*. Its structure is fixed and its contents are generated. Language names and section titles here are placeholders.

1. **Front matter.** Title page, fictional author and affiliation, preface, abbreviations list (Leipzig glossing abbreviations), conventions (IPA, the asterisk for reconstructed forms), and a guide to the romanization, which is one for the whole family.
2. **Introduction.**
   1. The speakers and their world: a one-page summary with a map.
   2. The family tree, with dates of the splits.
   3. Sources and prior scholarship (fictional, cited).
   4. The plan of the book.
3. **Part: the living languages**, one chapter each:
   1. A full synchronic sketch:
      1. Phonology: consonant and vowel charts, allophony, stress and tone.
      2. Phonotactics: syllable templates, permitted clusters.
      3. Morphology: inflectional paradigms, derivation, compounding.
      4. Syntax: word order, parameters, glossed examples, and a syntax tree only where word order hides the structure.
   2. Its writing system, set in its own generated font.
   3. Its history since its parent: the ordered sound laws with environment, examples and relative chronology, chain-shift diagrams, then the changes in grammar and vocabulary, with loans.
   4. Lexicon by semantic field.
4. **Parts: the written languages**, one for each era, the latest first. Extinct languages and ancestors with writing, in chapters of the same form.
5. **Part: the reconstructed languages.**
   1. The languages compared, which is the evidence for what follows: a Swadesh-list comparison, a grammatical profile (types, pronouns, low numerals, markers), sound correspondences, cognate sets, the descent of the scripts.
   2. The ancestors that were never written, the latest first.
   3. **Proto-Varn**, last: how much of it can be recovered, then a sketch and a lexicon like the others.
6. **Appendix.** One parallel text, in every attested language and the proto-language.
7. **Back matter.** Bibliography, indexes of forms and subjects.

**Artifacts and how they are typeset**

| Artifact | Example | LaTeX approach |
| --- | --- | --- |
| Phoneme charts | IPA consonant grid, vowel trapezoid | `tabularray`; TikZ for the vowel space |
| Paradigm tables | Noun case × number | `tabularray`, with romanization and IPA; `longtable` for tables that run over pages |
| Glossed examples | Three-line interlinear gloss with translation | `expex` |
| Syntax trees | Rare, one to three per pamphlet: an ambiguity, a displaced verb or question word, a reanalysis. Descriptive grammars rely on glossed examples | `forest` |
| Family tree | A circular tree: the proto-language at the centre, time running outwards, an arc at each split | TikZ |
| Kin terms | Triangles and circles, *ego* in the middle of the youngest generation | TikZ |
| Sound laws | \*p > f / V\_V, with examples | Custom macro; `tabularray` for the chronology |
| Chain shifts | Arrows across the vowel space | TikZ over the vowel chart |
| Charts | Inventory sizes, lexical retention by branch | `pgfplots` |
| Maps | The land; the spread of the family at several dates; the area of each language; the extent of each state. One subject to a map | TikZ from world-seed coordinates |
| Native script | Running text and glyph charts | Generated OTF fonts through `fontspec` |

It is built with a `fontspec` engine (Tectonic, or LuaLaTeX), because it needs Unicode IPA and generated fonts.

## System overview

One seed drives a pure simulation, the engine, that writes everything it decides into a single JSON family record. A separate publisher turns that record into the PDF, and a read-only viewer lets you explore it. Nothing in the publisher makes a linguistic decision.

```mermaid
flowchart LR
  subgraph Engine["Engine (Rust)"]
    W["World seed<br/>regions, peoples, dated events"] --> P["Proto-language<br/>phonology, grammar, lexicon, syntax"]
    P --> D["Diachronic engine<br/>sound laws, grammar, lexical change;<br/>one run per edge"]
    D --> A["Analysis<br/>cognate sets, correspondences,<br/>reconstruction check"]
  end
  A --> R[("Family record (JSON)<br/>versioned schema, the only contract")]
  subgraph Publisher["Publisher (Rust)"]
    T["Templates<br/>prose, tables, glosses, trees"] -.-> L["LLM polish (optional)<br/>facts must survive"]
    L -.-> X["LuaLaTeX build<br/>fontspec, forest, expex"]
    T --> X
    F["Font builder<br/>fontations: one OTF per script"] --> X
    X --> PDF["PDF pamphlet<br/>plus the record and build log"]
  end
  R --> T
  R --> F
  R --> V["Viewer (read-only)<br/>static web page"]
```

The diachronic engine runs once per edge of the family tree, epoch by epoch, so a three-generation family runs it once for every parent–daughter pair. The dashed path is optional.

## World seed

The world is a small event timeline over a region graph. Its only job is to tell the diachronic engine when languages split, who meets whom, and how fast each one changes. It holds about a page of facts, enough for the introduction and the map.

**What is generated**

- **Land.** A fine grid with coasts, mountains and rivers, which falls into regions.
- **Regions.** 21–26 nodes, each with a terrain (coast, steppe, forest, mountain, river valley, island) and adjacency edges marked as easy or hard to cross.
- **Peoples.** One people speaks each language node. Each has a home region, other lands that it gains and loses, a territory whose boundaries move, a size class (band, tribe, chiefdom, state) and a subsistence mode (forager, herder, farmer, trader).
- **Events.** A dated list: migration, split, land taken, raid, contact, conquest or prestige shift, isolation, literacy adopted. All land is settled at every date.
- **Realms.** States that take the lands around them, rule them for some generations and lose them; the larger ones are empires.
- **Eras.** Absolute dates in years before the present, used to space the family tree and to set how many change steps each branch gets. The default is 3–4 generations, loosely Bronze Age, Iron Age, medieval and modern, ending in about 5 living languages. Some branches die out along the way, and the pamphlet describes them as extinct languages known from old texts.

**How events drive the language simulation**

| World event | Effect on languages |
| --- | --- |
| Migration and split | A new daughter node, with change steps proportional to elapsed time |
| Long isolation (island, mountain valley) | Higher rate of internal change; archaisms more likely to survive |
| Contact between neighbours | Loanwords in culturally weighted semantic fields; areal features may spread (for example tone or a word order) |
| Conquest or prestige | Heavy borrowing from the prestige language; possible simplification of the dominated language's morphology |
| Foreign rule | Still heavier borrowing, most of all of the words of government, war and religion, the longer the more; the rulers' script; some of the ruled give up their language |
| An empire of one's own | Writing; faster simplification of the inflection, as many learn the language as adults; when the empire breaks up, so does its language |
| Literacy | A writing system is created or borrowed; its spelling then freezes while pronunciation keeps changing |
| New terrain or subsistence | Vocabulary gains and losses, such as words for sea and boats, or herding terms |

**Culture, lightly.** Subsistence mode and terrain weight the lexicon: herders get rich livestock terms, coastal peoples get fish and boat words. Culture also supplies flavour for example sentences and the parallel text. States and empires are the one part of culture that goes deeper, since they decide so much about languages (see "States and empires, as built"). The pamphlet treats culture as background, the way a real historical grammar does.

## Proto-language generation

The proto-language is generated once, layer by layer, and each layer is constrained by the ones before it. The current code's biggest weakness is inventories far larger than real languages have. The fix is to weight every choice by typological frequency, so a typical language has 15–30 consonants and 5–7 vowels.

**Phonology**

- Segments are bundles of distinctive features (place, manner, voicing, airstream, height, backness, rounding, length, nasality). Every segment and every rule works on features, never on symbols.
- Inventories grow from a core (stops at three places, two nasals, five vowels) by adding contrasts with frequency weights. One example: voicing on stops 0.6, ejectives 0.05.
- Symmetry rules fill gaps: a series is adopted at most places of articulation, not just one.
- Suprasegmentals: a stress rule (fixed, weight-sensitive or lexical) or a tone system, rarely both.
- Allophony is an ordered rule set mapping underlying to surface forms, such as intervocalic lenition or vowel reduction in unstressed syllables. These are the same rule type the diachronic engine uses.

**Phonotactics**

- Syllable templates (such as (C)(C)V(C)), plus a sonority scale and a minimum sonority distance, decide which clusters are allowed.
- Every generated form must pass these checks. The check is reused to repair forms after sound change.

**Morphology**

- Morphological type (isolating, agglutinating, fusional, templatic) is a top-level parameter. It drives how grammatical categories are expressed, and is then re-derived from the categories actually expressed (see "M1 as built").
- Categories and their values come from the existing `raw/grammatical categories/` data: case, number, gender, tense, aspect, mood, evidentiality and so on.
- Exponents are affixes, particles, stem changes, tone or reduplication. Paradigms are generated in full, with optional irregular forms for the most frequent stems.
- Derivation and compounding are rule sets with English glosses, such as AGENT-of-verb or DIMINUTIVE.

**Lexicon**

- Meanings come from a concept list grouped by semantic field. The core is the Swadesh 207 list, then an extended list of about 1,000 concepts.
- Roots are generated with a Zipf-weighted choice of syllable shapes, so frequent words are shorter.
- Some meanings are expressed by derivation or compounding instead of a root. The choice is recorded, because it is good material for the pamphlet's etymologies.
- Colour terms and number systems follow typological hierarchies: Berlin–Kay stages, and number bases of 10, 20, 5+20 and so on.

**Syntax**

- A set of levers over a small phrase-structure core (see "M4 as built") covers basic word order, head direction per phrase type, alignment (accusative, ergative, split), pro-drop, adjective and genitive order, relative-clause strategy, question formation, and the position of negation.
- Example sentences are built from semantic templates (agent, action, patient, plus modifiers) through a phrase-structure generator. The output is a tree, a surface string, an interlinear gloss and an English translation, all from the same structure.
- Complex sentences (relative clauses, embedded clauses, questions, coordination) are templates too, so the pamphlet can show the interesting syntax deliberately rather than by chance.

## Diachronic engine

The diachronic engine is the heart of the program. It turns a parent language into a daughter by applying an ordered series of change events, and it logs every event with enough detail to write the history chapters from the log alone. Each tree edge is a sequence of epochs, and each epoch applies a handful of changes drawn from weighted catalogues.

**Sound change**

- A sound law is a feature-matrix rewrite, `A → B / X _ Y`. A, X and Y are partial feature bundles or boundaries (#, σ), and B is a feature delta, so assimilation ("take the place of the following consonant") can be expressed. The current rule type, `Rule` in `src/Data/Soundchange.hs`, already has this shape but can't refer to its environment's features.
- Supported operations: feature change (lenition, fortition, voicing, palatalization, assimilation, umlaut), deletion (apocope, syncope, cluster simplification), insertion (epenthesis, prothesis), metathesis, merger, split (phonologized allophony), and tonogenesis from lost codas or voicing.
- Laws are drawn from a catalogue of attested change types with weights and preconditions. For example, palatalization of velars before front vowels only fires if the language has front vowels and velars. This keeps the output natural, unlike the current random feature swaps.
- **Chain shifts** are a compound event. A push or pull chain moves several vowels or consonants in one direction across the vowel or consonant space, avoiding mergers. The existing `Morph/VowelShift.hs` idea becomes a proper event type.
- Laws apply in order, and the order is the relative chronology. The engine records feeding and bleeding between laws, so the pamphlet can say "\*k > c before \*i must precede the loss of final \*-i".
- After each epoch, a repair step rebuilds the inventory, phonotactics and syllabification from the actual forms.

**Grammatical change**

- **Grammaticalization paths.** For example, a verb "go" becomes a future marker, a demonstrative becomes a definite article, a noun "back" becomes an adposition and then a case suffix. They run from a catalogue of known clines, using the lexicon's own words.
- **Erosion.** Sound change wears down affixes. When case endings merge, the engine can shift to fixed word order or adpositions to keep contrasts.
- **Analogical levelling** of irregular paradigms, more often in less frequent words.
- **Word-order drift**, constrained by harmonic correlations: OV goes with postpositions, VO with prepositions.

**Lexical change**

- Replacement at a rate weighted by meaning stability. Core vocabulary changes slowly, which produces realistic cognate-retention curves.
- Semantic shift along attested paths: "to grasp" becomes "to understand", "dog" becomes "animal".
- Borrowing from contact languages, adapted to the borrower's phonology, so a loanword is visibly different from the inherited word.
- New coinages by the language's own derivation rules.

**The change log**

Every event is a record: its type, the rule, epoch and date, the trigger (internal or a world event), every affected lexeme with its before and after forms, and any interactions with other laws. The history chapters, correspondence tables and etymologies are written from these records, never by re-deriving them.

**Invariants (tested as properties)**

- Sound-law application is total and deterministic over every well-formed word.
- The inventory after an epoch is exactly the set of segments that occur in the forms.
- Every lexeme's history is a complete chain from the proto form to the modern form, and replaying the log reproduces the daughter exactly.

## Writing systems and fonts

Each literate language gets a generated script, built into a real OpenType font, so native text typesets in LaTeX like any other font. Scripts descend along the family tree the way languages do.

**Script design**

- Script type is chosen to fit the phonology and morphology. Examples: an abjad for a templatic (root-and-pattern) language, a syllabary for a language with few syllable types, an abugida, an alphabet, or a logographic system for an isolating language with few affixes. Mixed systems are allowed too, as in Japanese: logograms for roots and a syllabary for inflections and loanwords.
- Glyphs come from the movements of a pen. A script has a "hand": a tool, a weight, and what those who write it like to draw. A sign is grown from a few motifs, such as a box, a comb, a ring or a loop, each a few movements in the order a writer makes them, so the set looks like one script. Signs for words are put together from simpler ones.
- Two signs are compared by where their strokes run and which way, and by the movements they are made of. One too like another is told apart from it by a small addition or change, as a writer would.
- Spelling rules map phonemes to graphemes, including digraphs, diacritics for features like length or tone, and abugida vowel marks.

**Font build**

- Glyph outlines are produced as vector paths and assembled into an OTF font with the Rust fontations crates: write-fonts for the font tables, fea-rs to compile the OpenType features.
- Codepoints come from the Unicode Private Use Area, one block per script.
- OpenType features: GSUB for ligatures and contextual forms, GPOS mark positioning for diacritics and abugida vowel signs. Kerning is optional.
- Each font is licensed the same way as the pamphlet and embedded in the PDF.

**Script evolution**

When a daughter inherits writing, its script mutates along the edge: glyphs simplify, strokes merge, letters split for new phonemes, and unused letters drop. A daughter may instead borrow a neighbour's script. Spelling freezes at the moment of literacy, so later sound changes produce historical spellings, which the pamphlet can discuss.

**In the pamphlet**

- A glyph chart per script, with romanization and IPA.
- Example sentences shown in native script above the transliteration.
- A figure of the script family tree showing how glyphs evolved.

## Document generation

The publisher turns the family record into LaTeX in two layers. Deterministic templates always produce a complete, correct pamphlet; an optional LLM pass can then polish the prose without touching any fact.

**Templates**

- The document skeleton and every table, gloss and tree are Jinja-syntax templates, rendered with minijinja. LaTeX-safe delimiters (`((* *))` and `((( )))`) avoid clashes with braces.
- Prose comes from sentence templates with variants, chosen by the seed so the pamphlet doesn't repeat itself. For example: "Proto-Varn \*p became *f* between vowels in all Eastern languages" or "Intervocalic \*p is uniformly reflected as *f* in the Eastern branch".
- **Every sentence reports something about this family.** Common knowledge of history, anthropology or linguistics ("nomads give way to newcomers", "neighbours grow alike", "morphemes change where they meet") never stands as a statement of its own. It may only support a finding from the record, in the same sentence: "As often happens when a mobile people loses its land, they took that of a neighbour, X". The register is that of a monograph: no scenes, no rhetorical questions, and no details that the record does not have.
- Templates use academic conventions: hedging ("probably", "the evidence suggests") where the data is ambiguous, cross-references to sections and examples, and footnotes citing the fictional literature.
- A fictional scholarly apparatus (prior researchers, competing hypotheses about a subgroup, a bibliography) is generated from the change log. For example, an unusual sound law can be presented as "first identified by" a fictional author.

**The optional LLM polish pass**

- Off by default. When on, an LLM rewrites prose paragraph by paragraph for flow and variety. The pass is model-agnostic: a small adapter per provider, with the provider, model and API key set in the user's config. Tables, glosses, trees and forms are never sent for rewriting.
- **Facts are frozen.** Every form, number, gloss and reference in a paragraph is replaced by a numbered marker before rewriting. After rewriting, the publisher checks that each marker survived, once and in its old order, puts the facts back, and falls back to the template paragraph if not.
- Results are cached by a hash of the input paragraph, so rebuilding is cheap and repeatable once polished. The budget is a spending cap in the config: the publisher estimates the cost before starting, shows it, and stops polishing when the cap is reached, keeping template prose for the rest.
- The colophon states that the prose was machine-polished, and which model did it.

**Point of view**

The program works forwards, but the pamphlet is written by someone in the present who works backwards: from the living languages, whose speakers can be asked, through those known from writing, to the ancestors and the proto-language, which are only reconstructed (see "The book goes back in time, as built"). Proto forms carry asterisks, and the comparative chapter presents correspondences as evidence for them.

What is said of the reconstructed languages is still the truth as generated. A later step would give what the author could know instead. A simple comparative reconstruction over the daughters shows where the "author" would have got the proto-language wrong, and those mismatches become footnotes about uncertain reconstructions.

**Lost information.** That step would also deliberately throw information away, because real scholars never see everything. Proto-language words with no surviving descendant, grammar that left no trace, and extinct branches known only from fragments are marked unrecoverable by a loss filter in the analysis step. The pamphlet presents only what survives, with honest gaps such as "the original meaning is unknown". The viewer still shows everything.

**Build**

The publisher writes `.tex` files, fonts and figures into one build folder, runs Tectonic or LuaLaTeX, and produces the PDF. The bibliography and the indexes are written straight into the LaTeX. The family record and the build log are kept beside it.

## Data model and architecture

The program splits into an **engine**, which simulates the family and writes one JSON family record, and a **publisher**, which reads that record and builds the PDF. The record is the only contract between them, so each side can be rewritten, or written in a different language, without touching the other. For now both are Rust crates in one Cargo workspace.

**Core types (engine)**

| Type | Holds |
| --- | --- |
| `FeatureBundle` | A partial map from feature to value; used for segments, rule targets and environments |
| `Segment` | A full feature bundle, plus its IPA (its romanization belongs to a language's orthography) |
| `Syllable`, `Word` | Onset, nucleus and coda; tone and stress; morpheme boundaries |
| `Morpheme`, `Lexeme` | Form, meaning, category, etymology pointer (inherited, derived, borrowed, coined) |
| `Paradigm` | Category values × forms for one lexeme |
| `Grammar` | Morphological type, syntax parameters, category inventory, exponence |
| `SoundLaw` | `A → B / X _ Y`, plus its catalogue type and conditions |
| `ChangeEvent` | One logged change: kind, rule, epoch, trigger, affected forms, interactions |
| `Language` | Inventory, phonotactics, grammar, lexicon, script; built from records with named fields, not the current 23-field positional constructor |
| `LanguageNode` | A language, its parent edge (the list of `ChangeEvent`s), and its children |
| `World` | Regions, peoples, events, eras |
| `FamilyRecord` | The seed, engine version, world, root node, and analysis results (cognate sets, correspondences) |

**Family record.** Versioned JSON with a published JSON Schema. Small families (about 1–5 MB) stay readable in a diff, which makes golden tests practical.

**Randomness.** One seed, split into independent streams per subsystem (phonology, lexicon, sound change for each edge, and so on) by hashing the seed with the subsystem's name. Changing one generator then doesn't reshuffle every other result. Every random choice goes through a small helper library (weighted choice, sampling without replacement, Zipf), with tests for each distribution. Those are the functions the recent LLM migration got wrong.

**Configuration.** Weights, catalogues (sound changes, grammaticalization paths, semantic shifts) and concept lists live in TOML or plain data files under `data/`, so tuning needs no recompiling.

**Viewer.** A read-only app for exploring a family record: browse the tree, open any language's inventory, paradigms and lexicon, follow one word through every sound law, and compare cognates side by side. It shows everything the engine knows, including facts the pamphlet deliberately leaves out. That makes it the main tool for judging what was generated and deciding what to build next. It grows milestone by milestone, starting at M1.

**Repository layout**

- `engine/`: the simulation crate.
- `publisher/`: the publisher crate: templates, font builder, LLM pass, build driver.
- `viewer/`: the read-only web viewer.
- `data/`: catalogues, concept lists, grammatical categories (moved from `raw/`).
- `schema/`: the family-record JSON Schema.
- `docs/`: this document.
- `golden/`: seeds and expected outputs.

**Modules**

Modules depend on each other in one direction only. Two rules keep it so:

- A type goes in the lowest module that needs it, apart from the code that draws it. What can happen on a branch is in `history/events.rs`, so that the modules that draw events and the one that applies them both build on it; the terms of grammar are in `grammar/terms.rs`; a data file's shape is in its `catalogue.rs`, or in a module that this one uses.
- A submodule may use the types of the module it is part of (`sentence/build.rs` those of `sentence/mod.rs`). No other circle is meant to be there, but for the one below.

The engine runs top to bottom. An arrow means "uses"; one that follows from others is left out. Not drawn are `data.rs`, which gathers every module's catalogue into one `Catalogue`, `record.rs`, which gathers their results into one `FamilyRecord`, and `rng.rs`. Modules read the first and fill the second, so both point to and from almost everything; that is the price of one contract. `phonology`, `lexicon`, `grammar`, `tree`, `world` and `statistics`, at the bottom, use neither of the two.

```mermaid
flowchart TD
  generate --> proto & names & writing & scholarship
  proto --> language
  scholarship --> reconstruction & world
  reconstruction --> analysis --> history
  writing --> history & sentence
  history --> language
  language["language<br/>what follows from<br/>sounds, words, grammar"] --> alternation & statistics & sentence
  sentence --> world & grammar
  alternation --> grammar
  names --> world
  world --> tree --> lexicon
  grammar --> lexicon
  statistics --> lexicon
  lexicon --> phonology
```

`language` uses only the empty `Sentences` that a language starts with; `generate` has the sentences made once the whole family exists.

Inside `history`, `mod.rs` has the types of the record but for the events. `evolve` runs a branch, and `replay` plays its log back:

```mermaid
flowchart TD
  evolve --> kin & counting & grammatical & sporadic & phonemicize & interactions & causes & derivational & prosodic & shifts
  replay --> lexical & sporadic & prosodic
  kin --> lexical --> loans
  counting --> loans
  grammatical --> state & catalogue
  sporadic --> state
  phonemicize --> state
  state["state<br/>every form, as the<br/>changes run on it"] --> loans & harmonic & split
  loans --> events
  harmonic & split & interactions & causes & derivational & shifts --> form
  prosodic --> catalogue --> sporadic
```

Inside `writing`, `mod.rs` follows the scripts through the family, and `names`, `numbers` and `usage` are parts of that work:

```mermaid
flowchart TD
  mod --> usage & names & numbers & inscription
  usage --> making
  making --> change
  names & numbers & steps --> change
  making --> compound --> hand
  change --> hand --> catalogue --> ink --> stroke
  hand --> likeness & joining --> stroke
  catalogue --> component --> shape
  catalogue --> script["script<br/>what a script is"] --> stroke
  inscription --> catalogue
```

In the publisher, `view.rs` puts the whole pamphlet together from one module per part. What several parts need is in `shared.rs`, which uses none of them; almost every part uses it, so it is not drawn.

```mermaid
flowchart TD
  main --> polish & font & render
  render --> view
  view --> language_view & index_view & world_view & comparative & tree_view
  index_view --> apparatus_view --> history_view
  language_view --> syntax_view & paradigm_view & kinship_view & numerals_view & writing_view
  syntax_view --> history_view
  history_view --> formation_view & grammar_view & phonology_view & vowel_chart
  world_view --> contact_view & writing_view & settlement_view
  history_view --> settlement_view --> map_view
  contact_view --> grammar_view --> construction_view --> inflection_view
  paradigm_view --> inflection_view
  kinship_view --> formation_view
  font --> writing_view --> sentence_view
  comparative --> environment & profile
  profile --> syntax_view & inflection_view
  phonology_view & history_view & language_view --> notation
  grammar_view --> paradigm_view
  render & polish & sentence_view & comparative --> tex
```

**Implementation languages**

- **Engine: Rust.** Algebraic data types and pattern matching suit feature bundles and rewrite rules, and it runs fast enough to simulate many seeds. `serde` handles the record, `rand_chacha` gives seedable random streams that are the same on every platform, and `proptest` and `insta` cover property and snapshot tests.
- **Publisher: Rust too,** so the project has one toolchain. minijinja renders the templates, the fontations crates build the fonts, an HTTP client talks to each LLM provider, and std::process runs the TeX engine. Python's fontTools is more mature than the Rust font crates; if they fall short, a small fontTools script is the fallback for that one step.
- **Viewer: a static web page** that loads the record JSON. No server, no engine code.

[Rattle](https://github.com/anthropics/rattle) was considered for the engine and set aside: it runs only on Linux, takes hours to bootstrap, and is an unmaintained research preview.

## Testing and validation

Three kinds of tests guard the project: golden seeds catch any unintended change, property tests catch broken logic, and linguistic sanity checks catch output that is valid but implausible. The recent migration slipped in silent logic changes, and these tests exist so that can't happen again.

- **Golden seeds.** Ten fixed seeds, with their family records and rendered `.tex` checked in under `golden/`: in full for four of them, as a hash and a summary for the rest. Any diff fails the test until it is reviewed and accepted. Intended changes update the snapshots in the same commit.
- **Distribution tests.** Each random helper (weighted choice, sampling without replacement, Zipf, triangular) is sampled many times and compared against its expected distribution.
- **Property tests.**
  - Every generated and every evolved form satisfies its language's phonotactics.
  - Replaying a node's change log from its parent reproduces the node exactly.
  - Every segment in the inventory occurs in some form, and every occurring segment is in the inventory.
  - Applying a sound law is deterministic, and applying it twice changes nothing more unless the law can feed itself.
  - Every written word uses only its script's signs, signs stay distinct, and replaying a script's log gives its present signs.
  - Every font holds the signs of the text set in it.
  - The record validates against its JSON Schema.
- **Linguistic sanity checks.** Run over a batch of seeds and reported, not failed:
  - Inventory sizes compared with typological norms (WALS ranges).
  - Cognate retention per millennium in the expected range.
  - Correspondence tables that recover the sound laws: a simple comparative reconstruction should get most proto-segments right.
- **Build check.** The golden pamphlets compile with LuaLaTeX in CI, with no undefined references and no missing glyphs.
- **Tooling.** Property tests use proptest, golden snapshots use insta, and the distribution tests are plain Rust tests run with cargo test.
- **Speed.** The integration tests of each crate are one binary (`engine/tests/families`, `publisher/tests/pamphlets`), since each more is a slow link, and those that need many families share one batch of them. `engine/examples/bench.rs` times the generation of families and prints a hash of each record, so that work on speed can show it changed nothing.

## Relationship to current code

The current Haskell program (about 6,400 lines) already generates a family tree with phonology, inflection, roots, parse trees, glyphs and a rough LaTeX report, so the overhaul reuses its ideas and data far more than its structure.

| Current code | Decision | Why |
| --- | --- | --- |
| `src/Data/Phoneme.hs`, `src/Out/IPA.hs` | Port | The feature types and IPA mapping are sound; they become `FeatureBundle` and `Segment` |
| `raw/grammatical categories/`, `raw/meanings/` | Keep, move to `data/` | Curated category systems and about 900 meanings; converted from Haskell `Read` syntax to TOML |
| `src/Data/Grammar.hs` | Port and extend | Its parameters become part of the syntax parameter set |
| `src/Data/Soundchange.hs`, `src/Morph/Phonology.hs` | Rewrite | Keep the rule notation; replace random feature swaps with the weighted catalogue, and add environment-referencing changes |
| `src/Gen/Phonology.hs`, `src/Gen/Phonotactics.hs` | Rewrite | Keep the sonority approach; add typological weights so inventories shrink to realistic sizes |
| `src/Gen/Inflection.hs`, `src/Gen/Morpheme.hs` | Port | The fusional/agglutinative choice and the exponent systems carry over |
| `src/Gen/ParseTree.hs`, `src/Latex/Sentence.hs` | Rewrite | The README already calls the parse tree generator a mess; keep the gloss/romanization/IPA lines idea |
| `src/Gen/Grapheme.hs` | Port the idea | Radical-based glyph composition becomes the stroke grammar for fonts |
| `src/Latex/` | Replace | Its structure ideas move into Jinja templates in the publisher |
| `src/Out/` (HTML output) | Drop | The PDF is the product |
| `src/MinProg.hs`, `src/Gen/Meaning.hs`, `src/Morph/VowelShift.hs` | Drop or fold in | Dead code outside the build; the vowel-shift and colour/number-system ideas move into the new engine |
| `src/Data/Language.hs` | Replace | The 23-field positional records become named, nested records |

"Port" means rewriting the module in Rust with the same design. The current program stays on master until the new engine's milestone M2 produces a better pamphlet.

## Phase two: the next level of detail

Phase one (M0–M8, below) built every part of the program once, most of them in a first, simple version. Phase two goes through the same parts again and takes each one level deeper. It adds no new kind of output: the result is still one record and one pamphlet, but the languages in it hold more that is worth describing.

| | Milestone | Today | After |
| --- | --- | --- | --- |
| M9 | Phonology (done) | An inventory, syllable shapes, up to 3 allophonic rules | Harmony, geminates, secondary stress, alternations, phoneme statistics |
| M10 | Sound change (done) | 48 laws; no metathesis, tonogenesis or compensatory lengthening | About 80 laws, those three included, and sporadic changes |
| M11 | Words (done) | 253 concepts, every word a bare root | About 600 concepts, derivation, compounds, numerals, directed shifts of meaning |
| M12 | Inflection (done) | One regular pattern per category, affixes and particles only | Gender, inflection classes, irregular words, stem change, voice, inflected pronouns |
| M13 | Syntax (done) | 22 examples of basic clauses, 3 short texts | About 40 examples, more clause types, linkers that change, longer texts |
| M14 | World and contact (done) | Loans only as a branch begins, only within the family | Outside peoples, contact at any date, spreading features, words for new lands |
| M15 | Writing (done) | Letters and marks, left to right | Numerals, punctuation, digraphs, ligatures, letter names, direction, inscriptions |
| M16 | The book (done) | Accurate but anonymous | An author, sources, a bibliography, arguments for the order of changes, an index |

**The order follows the dependencies.** Sounds come first because every form is made of them, and words come before inflection because gender and inflection classes belong to words. Writing waits for numerals (M11) and for outside peoples to borrow from (M14). The book comes last, when there is most to write about. M14 and M15 could swap if foreign scripts were left out.

### Rules for every milestone

- **A feature must be able to change.** It is generated in the proto-language, altered or lost on the branches, logged, and replayed exactly. A feature that only the proto-language can have is half done. This is what makes phase two more than a longer list of options.
- **New layers get random streams of their own,** so that turning on one feature does not reshuffle the rest. Golden snapshots will still change in every milestone, since new sounds or words show up everywhere; the commit says which part of the change is which.
- **Frequencies come from a source** (a WALS chapter, or a named handbook), and are marked as guesses where there is none. `examples/survey.rs` gains a line for each new parameter, for the living languages as well as the proto-language.
- **Engine, record, pamphlet and viewer move together.** A milestone ends when the feature shows in all four, seed 42 has been rebuilt and read through, and an "as built" section is written here.
- **Say it only when it is so.** A language without harmony gets no sentence about harmony. Rare features should make languages differ, not make every chapter longer.
- **Length** is no longer a target. A daughter's feature is still described in full only where it differs from the parent's, since repetition tires the reader.

### M9 Phonology

The sketch of a sound system stops at what there is. This milestone adds how the sounds behave together.

- **Phoneme statistics, first, since they need no new simulation.** How often each phoneme occurs, which ones never stand at the start or end of a word, and a minimal pair for each important contrast, or a near-minimal pair where there is none. All are counted from the lexicon by the engine.
- **Geminates** as a contrast in the proto-language, between vowels. So far they arise only by sound law.
- **Vowel harmony** (backness, rounding or tongue root), within roots and from root to affix, so that an affix has two shapes. It needs a rule that looks past any number of consonants and applies from vowel to vowel. This is the largest item of the milestone.
- **Secondary stress** on alternate syllables, counted from the main stress or a word edge. It is predictable, so it is a rule of the language and not part of each form. Laws that mention stress may then tell the three degrees apart.
- **Tone rules:** one or two per tonal language, such as spreading, or a change before a like tone.
- **Alternations.** A new pamphlet section collects what happens where morphemes meet: elision, epenthesis, assimilation and harmony, each with a stem and an affix before and after.
- **More allophony:** from 15 to about 30 rules in the catalogue, and up to 5 in a language.

*On the branches:* a law can make harmony unpredictable, after which it survives only as frozen pairs of affix shapes, or is levelled away.

*Tests:* every root and every affixed form obeys harmony where the language has it; each minimal pair differs in exactly one segment, tone or stress.

*Not in this phase:* phrase-level intonation, clicks, sign languages.

### M10 Sound change

A law is used once per lineage, and a long lineage can use nearly twenty, so 48 laws make families resemble one another. Three famous types of change are also still missing.

- **Losses that leave a trace.** One mechanism covers three: a lost coda lengthens the vowel before it (compensatory lengthening), a lost coda or a lost voicing contrast leaves a tone (tonogenesis), and a lost vowel leaves its quality on its neighbour. Tonogenesis turns a toneless language into a tonal one, which touches prosody, romanization and spelling.
- **Metathesis,** of liquids and vowels, and of stop and *s*.
- **Diphthongs,** written as a vowel and a glide: long and stressed vowels break, and diphthongs become plain vowels again.
- **About 30 more laws** of the existing kinds, chosen where the survey shows that few laws can apply: languages with small inventories, open syllables or tone.
- **Sporadic changes:** dissimilation, haplology and the like strike a few single words, not all. They are logged as such, and are the honest exceptions a real correspondence table has.
- **Stress shifts,** as a change of rule and not only a result of lost vowels.

*Pamphlet:* the correspondence tables gain the condition of each split reflex ("*f* between vowels, *p* elsewhere"), taken from the log.

*Tests:* replay, as now, with tone and length included; a sporadic change touches no more than its share of the lexicon. The phonemic analysis (`split.rs`) needs special care, since a tone born from a consonant is a split conditioned by something that has gone.

*Not in this phase:* laws conditioned by word class, or spreading word by word.

### M11 Words

Every word of a language is now an unanalysable root. Real dictionaries are mostly made of smaller words, and those families of words are what etymology is about.

- **Derivation.** Each language gets 5 to 8 affixes from a catalogue: agent, instrument, place, action, abstract quality, diminutive, causative, "having" and "lacking".
- **Compounds,** with the head on the side where the language puts it in phrases, unless an older order is frozen in them.
- **About 600 concepts,** picked from `basic-english.toml` and from what the world needs (herding, sailing, farming, trade, ritual), without modern objects. A concept can list how languages often express it, such as "tear" as "eye-water". The Swadesh words mostly stay roots.
- **Numerals.** A base (10, 20, 5 and 20, or a restricted system; WALS 131A), words for the powers, and rules that build the numbers between. The pamphlet lists the numbers to 20, the tens, and some large ones.
- **Directed shifts of meaning,** along about 60 attested paths ("head" to "chief", "grasp" to "understand"), beside today's extension to a neighbouring concept. A lost word can also be replaced by a new derivation or compound of the language's own.
- **Kinship systems** as patterns of sharing a word, like the colour stages: elder and younger siblings, mother's and father's side.

*On the branches:* a derived word changes as a whole, so its parts drift away from the words they came from. The record keeps the link, and the pamphlet can point to a compound that no speaker would recognize any more. Affixes stop being productive, and new ones come from second members of compounds.

*Pamphlet:* a section on word formation, a numeral table, and etymologies in the lexicon. The lexicon is set in two columns, with derived words under their root.

*Tests:* every derived or compound word follows from its parts by the rules of the language that made it; every number up to the system's limit has exactly one form.

*Not in this phase:* the full list of 1,000 concepts, idioms, registers.

### M12 Inflection

Every noun now inflects like every other, and so does every verb, apart from what sound laws do to them.

- **Gender or noun class** (WALS 30A–32A): two or three by sex or animacy, or a larger set of classes. A word gets its gender from its meaning, its form, or both, and adjectives, demonstratives and verbs agree. Some languages without gender get numeral classifiers instead.
- **Inflection classes:** two or three declensions or conjugations in some languages, by the shape of the stem or arbitrarily.
- **Irregular words:** a few very frequent ones with suppletive forms (WALS 79A), like *go* and *went*. They arise on the branches too, when two words' paradigms are joined.
- **More kinds of exponent.** Reduplication (WALS 27A) is generated outright. Stem change comes from history: where a law has worn off an ending and only its effect on the stem still marks the value, as in *foot* and *feet*, the engine records the stem change as the exponent. This is the best item of the milestone, since the grammar then visibly grows out of the sound laws.
- **Pronouns and demonstratives inflect.** Pronouns take case where nouns do, possession may be marked on the noun (WALS 57A), and demonstratives have two or three degrees of distance (WALS 41A).
- **Verb forms:** imperative and prohibitive, passive or antipassive, causative, a participle and a verbal noun.

*On the branches:* genders merge, inflection classes empty into the largest one, and dying ones survive in a few words. Pronouns keep cases that nouns have lost. These join today's levelling, renewal and loss.

*Pamphlet:* a paradigm for each class and gender and one for each irregular word, a pronoun table, and a list of principal parts. Classes are shown side by side in one table to save room.

*Tests:* agreement is right in every generated sentence; every lexeme belongs to one class and inflects without gaps; replay covers all new events.

*Not in this phase:* root-and-pattern morphology, polysynthesis, switch reference.

### M13 Syntax

M12 gives the forms; this milestone gives them something to do, and lets complex sentences have a history.

- **The noun phrase:** demonstratives, numerals (with classifiers) and quantifiers, with their order as new levers (WALS 88A, 89A).
- **More clause types:** commands and prohibitions, passives, causatives, comparison (WALS 121A), existence ("there is"), possession by verb, case or existence (WALS 117A), "want to" and "begin to", clauses of time and purpose.
- **One strategy for chains of actions** per language: coordination, converbs, or serial verbs.
- **Differential object marking,** where only definite or animate objects take the case.
- **Focus:** a fronted, clefted or marked phrase as the answer to a question.
- **Linkers with a history.** Relativizers and complementizers arise from demonstratives, question words and "say", and are renewed, by the machinery that makes case and tense.
- **An example for every exception** of a lever, which closes a gap left by M5.
- **Texts:** eight in place of three, of about 12 sentences, with some parts filled by the world (the animal, the place, the people's work).

*Pamphlet:* about 40 examples in the proto-language and wherever a construction has changed. A daughter that agrees with its parent on a point gets one example and a reference, not the whole set again.

*Tests:* every example is composed without a fallback in every language of 300 seeds; no word lacks a gloss.

*Not in this phase:* binding, scope, a full account of information structure.

### M14 World and contact

The world explains why languages part, but does little to them afterwards.

- **Contact at any date.** Loans may enter between any two epochs. This means the analysis of allophones must accept words that join halfway through, which is the hard part and comes first.
- **Outside peoples:** one to three languages unrelated to the family, each with sounds, a lexicon and a name but no grammar, chapter or change over time. They lend words, and in M15 scripts, and give the first daughters someone to meet.
- **Features spread.** A neighbour's setting makes the same rival likelier to arise, and its recent sound laws likelier to be drawn. The log names the neighbour as the trigger.
- **Isolation and dominance act.** Isolated peoples change more slowly in some respects and keep odd features; a dominated language simplifies its inflection faster.
- **New lands need new words.** A people that reaches the sea gets words for it, by loan, coinage or shift of meaning; one that leaves loses them. Languages may then lack a word for a concept, which the sentences must allow for.
- **Names:** persons and places named from the languages' own words, with their meanings, for use in texts and on the map.

*Pamphlet:* a section on contact that sets the layers of loans side by side, with the sound laws each layer missed as evidence for its date. An areal map shows a feature that has spread.

*Tests:* loans still replay; with contact off, languages are as before; no loan comes from a language not yet known or no longer spoken.

*Not in this phase:* mixed languages, creoles, dialects, wars told in detail.

### M15 Writing

- **Numerals:** signs for the numbers in the language's own base, by addition or by place, some of them made from letters or tallies.
- **Punctuation:** a divider between words, or none, and marks for the end of a sentence or text.
- **Digraphs and ligatures:** two letters for one new sound, as an alternative to inventing a letter, and joined shapes for frequent pairs.
- **Letter names and order.** Letters are named by words that begin with their sound, so names go out of step with sounds as spelling does. The order is inherited, with new letters at the end.
- **Direction:** right to left as well as left to right. The publisher sets the signs in reverse, since Private Use characters have no direction of their own. Columns wait.
- **Determinatives:** in scripts with word signs, silent signs for the kind of meaning.
- **Foreign scripts,** borrowed from the outside peoples of M14.
- **Loans in spelling:** a borrowed word may keep its spelling from the lender.

*Pamphlet:* a figure of a few signs changing step by step, which the record already holds, the signs for numbers, and for each extinct language an inscription with gaps, transliterated, glossed and translated.

*Tests:* the present ones, and that a number read back from its signs is the same number.

*Not in this phase:* cursive joining, columns, separate printed and written hands.

### M16 The book

The pamphlet still lacks what makes a monograph read like one. Most of this was planned in "Document generation" and never built.

- **An author with a voice:** a name, an affiliation, a preface, and a manner (cautious, brisk) that weighs the prose variants.
- **Scholarship:** 10 to 25 fictional works with authors, dates and titles that fit the family, cited where they apply. Sound laws get names, "first identified by" someone. The bibliography is written directly into the LaTeX, so Biber is not needed.
- **Arguments for the order of sound laws,** from the feeding and bleeding already in the record.
- **Disagreement grounded in data.** Where two branches share laws by accident, a scholar is said to have grouped them wrongly, and the pamphlet says why. No dispute is made up without a fact behind it.
- **An index** of forms and one of subjects, and cross-references between a law, the words it changed and the grammar it wore down.
- **Better variety:** more variants for the sentences that recur in every chapter, picked so that neighbours differ.
- **A reconstruction check** in the engine: a simple comparative method run over the attested languages, reported as a figure for how much of the proto-language could be recovered. It is a sanity check now and the groundwork for the reconstruction view later.

*Tests:* every citation has its entry and every entry is cited; every claim about a law refers to one in the log.

*Not in this phase:* the pamphlet written backwards from the modern languages (since built, see below), and the loss filter. They are the natural start of phase three.

### To settle on the way

Each has a default, so that none holds up the work.

- [x] **Golden snapshots.** They took 44 MB, and M11 will at least double the lexicon in them. **Decided:** full snapshots for four seeds (5, 8, 21 and 42), and a hash with a short summary for the other six.
- [ ] **How rare is rare?** At true frequencies, many families will have no gender, harmony or tonogenesis, and seed 42 may show little of a milestone's work. *Default:* keep true frequencies, and choose golden seeds so that every feature occurs in at least one.
- [x] **Size of the lexicon.** **Decided:** 605 concepts, printed in full only for the proto-language and the living languages; other chapters list the words that are new or have changed in meaning.

## Phase one roadmap (done)

The work ran in nine milestones, M0 to M8, all of them built. Every one ended with a buildable pamphlet, so the project was useful at each step. What each left open is listed under its "as built" section; most of it is taken up in phase two.

```mermaid
flowchart LR
  M0["M0 Foundations<br/>Rust workspace,<br/>record schema,<br/>tested RNG helpers"] --> M1["M1 Proto-language<br/>engine core, record,<br/>skeleton pamphlet,<br/>first viewer"]
  M1 --> M2["M2 Sound change<br/>laws, change log,<br/>one daughter, history chapter"]
  M2 --> M3["M3 Family tree<br/>multi-generation, cognate sets,<br/>correspondences"]
  M3 --> M4["M4 Grammatical change<br/>levelling, grammaticalization,<br/>word-order drift"]
  M4 --> M5["M5 Syntax<br/>glossed examples,<br/>complex sentences"]
  M5 --> M6["M6 Scripts<br/>stroke grammar, OTF fonts,<br/>script evolution"]
  M6 --> M7["M7 World seed<br/>events drive splits,<br/>contact and loans, map"]
  M7 --> M8["M8 LLM polish<br/>optional prose pass,<br/>fact checks, cache"]
```

M1–M3 build the core claim of the project: a proto-language, mechanical change, and a family whose history can be read back out of its data. M4 completes it: the grammar answers when sound change wears its endings down, and shifts of its own accord. M5–M8 add depth and polish, and can be reordered, but M4 comes before M5, so that example sentences show grammars that have changed.

### Editorial revision, as built

The generated books were read as an editor would read a manuscript; the report is in [EDITORIAL-NOTES.md](EDITORIAL-NOTES.md). What came of it:

- **Names are told apart without their accents.** The distance between two names counts letters only, since Pjẹ́npū̀ñ and Pjẹ́npų̈̄̀ look the same in running text. Names shorter than `min_distance` must differ in every letter, and a word of fewer than `min_letters` letters is taken only if no other will do. `[naming]` has more concepts to draw on, so that a numeral (*Ma II*) is hardly ever needed. The engine uses the `unicode-normalization` crate for this.
- **Fewer words come from nowhere.** A new root now has a weight of 2 against 4 each for an extension and a coinage, and the shifts of meaning cover the words of the grammar ('that' > 'he', 'thing' > 'what', 'when' > 'if'). Over 40 families 57% of the replaced words are of unknown origin, where it was 66%. About half of those are for the 256 of 606 concepts that have no source in the data at all.
- **No circles, no pile-ups.** A word is not replaced by one that was made of it, and a word takes on no further meaning by extension once it has `most_meanings`.
- **The proto-language has the words there is evidence for.** Its lexicon leaves out the words that no attested language continues, says how many there are, and marks those that only one branch has. The example sentences still use them, and the chapter says so.
- **A law says which sounds it changed.** Under its rules stand the outcomes, read off the words it changed (`outcome_view`), and its examples are chosen to show as many of them as they can. Sample derivations prefer words that are not compounds.
- **Affixes are compared within their class.** An affix's counterpart in the daughter must be of the same inflection class (`Exponent::continues`).
- **Vowel tables have all the vowels,** the long and the nasal ones too.
- **Less is said twice.** Paradigms levelled in one period are told together, and a paradigm table that only adds a particle to another is given as a sentence. The columns of a paradigm are the category that takes the least room, and columns with no form are left out.

### Editorial revision, second round, as built

- **Example sentences.** A slot of a choice in `data/sentences.toml` may list several concepts or name a group, and `SentenceData::expand` writes out every combination. A language takes a choice that no other of its family has, whose concepts are told apart by its words. Of those it takes the one with the least against it: words already used in its own examples and the family's count against a choice, and words its speakers know best count for it (`[variety]`). The examples are thus chosen in order, and a new one may change those after it. Comparable sentences are what the parallel text is for.
- **Migrations.** `world.tex` has several frames for a split, a taking and the land that was reached, and goes round them in turn. The fate of the losers is a predicate that fits into each. Stories in which the family has no part (`Story::aside`) run on in one paragraph, and the meaning of a name that the newcomers gave the land is told now and then.
- **Syncretism.** `syncretism_view` finds the values of case, number and tense that share a form in the sample paradigms, whether throughout, with certain values of another category or only in places, and whether the parent had them apart. The persons of the verb stay with the omission of pronouns.
- **Sources of words.** About 290 more shifts of meaning and 70 more ways of making a word. Most of the shifts are guesses, marked so. Those left without a source are the numerals (which have ways of their own above ten), 'not', the inclusive 'we', 'fish' and the verb 'sacrifice'. The new ways of making words are open to the proto-language too, so some of its roots are now built words.

### Editorial revision, third round, as built

The books were read once more, as a linguist would read them.

- **A sound law may not leave an unbelievable inventory.** `keep` in `data/sound_changes.toml` lists the classes that nearly every language has: a coronal, a voiceless coronal, a labial and a voiceless dorsal stop, /m/ and /n/, a low vowel, /i/ and a rounded back vowel. `run_laws` draws again if a law would empty one of them (`SoundChangeData::believable`). A class that the language lacked beforehand is no obstacle. Laws marked `drastic`, such as Hawaiian *t* > *k*, are exempt and rare. A nasal that takes over a labiodental's place becomes bilabial.
- **Unmarked values have no ending,** nearly always. The chance of a zero is given by category (`zero_unmarked` in `data/grammar.toml`), since an overt present is common and an overt singular is not. Definiteness is marked closer to the noun than case.
- **Word orders that hardly occur do not last** (`untenable` in `data/grammar_change.toml`); see "How a lever shifts" below.
- **'What' is neither definite nor animate** and gets no object case where only such objects do.
- **No language is called by the name of a real one** (`real` under `[naming]` in `data/family.toml`).
- **Rules are in the notation of the textbooks.** `notation` writes a `Rule` with abbreviated features, commas, minus signs and αplace, with `>` for a law and `→` for a living rule. The record keeps the plain form. The conventions explain it.
- **Forms are labelled by what they are.** `telling` in `paradigm_view` drops values that go without saying, and the tense and person of forms that are not finite, which are listed after the tables of the finite ones. The persons stand in the order 1, 2, 3; affixes have hyphens; the order of affixes is given as a template; the case endings of the pronouns are listed only if they differ from the nouns'.
- **The grammars are compared.** `profile` sets the attested languages beside the proto-language in four tables.
- **A chart of kin** stands beside the list of kin terms, the lexicon gives word classes, and a chapter opens with where and by whom the language is spoken.
- **The recovery section speaks as its author could.** It says how far a mechanical comparison agrees with "our reconstruction", not how much of it is right.
- **Sounds seldom lose their plainer partner.** `[[partners]]` in `data/sound_changes.toml` pairs voiced fricatives with voiceless ones and long vowels with short ones. A law that would leave one without its partner is let through only with the chance `tolerated` (a guess); otherwise another is drawn.
- **Literal translations.** `engine/src/sentence/literal.rs` renders a meaning in English twice, as it is and as the language's constructions reword it. Where the two differ, the second is the sentence's `literal`, and is printed after the free translation as *lit.* Order and marking alone, which the glosses show, give none, except for a focus that English puts in a cleft.
- **Ancestors are named after lands.** The proto-language has its own word for its name, which names the family, as Bantu is named by a reconstructed word for 'people'. The ancestor of a branch has the name of the region where it was spoken (`named_after`), or its own word if an older ancestor has that name. `LanguageNode::printed_name` gives it the prefix "Proto-", or "Old" if there are inscriptions in it. Its forms are starred either way, since the inscriptions are too short to describe it from. Names that change with time, or that neighbours give, are left for later work on culture.
- **The record** is at schema version 22: `named_after` and `literal`. The secondary articulation now comes before the aspiration or ejection, *kʲʰ* and *kʷʼ*.

### M14 as built

- **Contact at any date.** A people may meet a neighbour as its branch begins and at the start of every later epoch, up to three on one branch (`[contact]` in `data/world.toml`). A word that comes in the middle of a branch has no form until then. When it enters (`welcome` in `history/evolve.rs`), it is fitted to the sounds, syllables and stress the language has at that moment, allophones included, so the analysis of allophones sees a word like any other. It is left out of the evidence for how laws bear on each other, since laws before it never touched it.
- **What a loan missed.** Each loan lists the laws that would have changed it if it had been there in time: earlier ones of the branch, or for a loan at the start of a branch, those of the parent's. About a third of all loans have such a law. The pamphlet uses one as evidence for the age of each layer.
- **Outside peoples.** One to three, with ids `x1`, `x2`, `x3`. Each is a proto-language from a seed derived from the family's, of which the record keeps the sounds, spelling, words and name (`outsiders`). They lend and never borrow, and do not change, so a word lent early and one lent late have the same model.
- **Spread.** A sound law that a neighbour had in the last thousand years is four times likelier to be drawn, and its `trigger` names the neighbour. A setting of the syntax that a neighbour has arises three times as often as a rival, and the change names the neighbour. Outside peoples have neither laws nor a grammar to give. In a survey of 200 families 7% of laws and 17% of new rivals had a neighbour behind them.
- **Pace.** Inflection is simplified at 60% of the usual rate where a people has met nobody, and at 160% under a dominant neighbour. Nothing else changes more slowly in isolation.
- **Lands and words.** `[[lands]]` says which things are known only near which kinds of land: the sea and its trade, mountains, marshes, forests. A people knows its own region and those next to it. A new word is a loan if a neighbour has one, or else built, extended from something like it, or new. A word for what was left behind is forgotten in time (`lexical_losses`). An example is made only of words the language has, and the family's text only of words that all of its languages have.
- **A third demonstrative** (WALS 41A) is a word of its own, `yonder`. A proto-language has it in 40% of cases, and branches gain and lose it.
- **Names.** A land is named by the first people of the family to live there, with one word or a compound such as "white river". Personal names are made of one or two parts. They are handed down by meaning and said in each language's own words of the day, so they are not worn down as real names are. The pamphlet gives them in the section on word formation and names those who told the parallel text.
- **Pamphlet:** outside peoples and the meanings of names in the section on the world, a table of all contacts, loans by layer, words gained and lost with the land, the neighbour behind a law or an order of words, and a map of the law, or else the setting, that was passed on most often. Seed 42 has 288 pages.
- **Guesses:** all factors of spread and pace, how often names are of two parts and how fast they go out of use, and which things belong to which land.

**Done simply:** a law spreads only with the wording it has in the catalogue, and only within the family; names of people do not occur inside the sentences.

### M13 as built

- **Constructions.** What languages say in different ways is a `Construction`, and each follows a `Pattern` (`engine/src/grammar/construction.rs`): comparison, possession, existence, chains of actions, which objects take the accusative, focus, prohibition, wanting, purpose, and the noun after a number. The patterns, their weights, the forms they need and what they turn into are in `[[constructions]]` of `data/grammar.toml`. On a branch a pattern gives way to one that it can become, or to any when the form it needs has been lost (cause `forms`).
- **Sentences are written once, as meanings.** A template says "the bear is bigger than the wolf", and `engine/src/sentence/reword.rs` turns that into the clause the language would use, with a verb "exceed", a second, negated clause, or whatever its pattern is, before the clause is built. So a new pattern needs no new templates.
- **The noun phrase** has demonstratives, numbers, quantifiers and classifiers. Demonstratives and numbers have levers of their own, which drift like the others. Classifiers are chosen by groups of meanings, occur only in languages without gender when they arise, and come and go one kind at a time.
- **Linkers.** Relativizers, complementizers and the words for clauses of purpose and time arise and are renewed from the words that `data/grammar.toml` lists for each. They are chosen by concept, so they go through the sound laws with their source, and there is no reduced form of them.
- **Examples:** 49 templates. Those for exceptions name the niche and the lever, and only a language with that exception shows them; `needs` does the same for a form such as the antipassive. `is_called_for` decides, and a test checks over 300 seeds that every example called for can be composed.
- **Texts:** eight, of twelve sentences each. The animal, place, food, tool and work in them come from the proto-language's land and livelihood.
- **The pamphlet** compares each statement of a daughter's syntax section with what it would say of the parent, and prints it only if the two differ. An example is printed if it is built otherwise than the parent's, by the classes of its words and what their affixes mark, agreement left aside. Seed 42 has 36 examples for the proto-language and from 6 to 37 for the others, and 284 pages.
- **Guesses:** the weights of focus, chaining, prohibition, wanting and purpose, the sources of the linkers of purpose and time, and all rates of change. The data file marks them.

**Done simply:** a passive never names who did it; numbers above ten do not occur in sentences; classifiers are not used with demonstratives; an embedded question differs from a main one only by its niche.

### M12 as built

- **Code.** `engine/src/grammar/inflection.rs` holds what a word brings to its inflection: `GenderRules`, `InflectionClass`, `Suppletion`, and the two kinds of exponent that are not affixes, `Process::Reduplication` and `Process::StemChange`. A lexeme has a `gender` and a `class`; no class means the main one. Everything is drawn after the older categories, from streams of its own, so the sounds, words and older affixes of a seed are what they were.
- **Three hosts became four.** Beside nouns and verbs, `Host::Adjective` covers adjectives and demonstratives, and `Host::Pronoun` the personal pronouns, which take the noun's case endings when a language is made and go their own way afterwards. New categories: gender and number of adjectives, gender of verbs, the possessor marked on the noun, the case of pronouns, voice, and the forms of the verb (finite, imperative, prohibitive, participle, verbal noun). A non-finite form shows no tense, mood or person.
- **Gender** goes by groups of meanings (`[groups]` in `data/grammar.toml`), then by the ending of the stem where the language has such rules, and a few nouns break the rules. New words get their gender by the rules as they stand. Gender and inflection classes arise only in the proto-language; branches merge and lose them. Adjectives do not agree in case.
- **Inflection classes** have affixes of their own for some values and share the rest with the main class. An ending tells the class only if each class then gets at least 8% of the words; otherwise the class must be learnt.
- **Stem change comes only from history.** When a law has worn an affix away, the engine looks at what is left: if the stem still differs, always at the same place and by the same pairs of sounds, and at least half the sample words show it, the change is recorded as the exponent of the value. It is rare, in about 4% of living languages, because most laws that wear off an ending leave no trace in the stem.
- **Suppletion** is drawn for a few very frequent words, and arises on the branches when a word takes a form from the paradigm of a neighbour in meaning (`[suppletion]` in `data/grammar_change.toml`). It is levelled at a quarter of the rate of other irregularities.
- **New events:** `stem_changed`, `suppletion_arose`, `suppletion_lost`, `class_emptied`. Lost genders use the older merger of values. Agreement can also fall out of use by itself (`[[neglect]]`).
- **Sample paradigms** gained words: two adjectives, the pronouns, one word for each inflection class and every word with a second stem. The pamphlet prints full tables only for the two nouns, verbs and adjectives, one table for all pronouns, and the affixes of the classes side by side. A daughter with its parent's genders gets a sentence, not the list again.
- **Numeral classifiers** belong to the noun phrase and came with M13. A third degree of distance came with M14.
- **Guesses,** marked so in the data: how common inflection classes are, how often verbs and adjectives agree in gender and number, and all rates of change. `examples/survey.rs` reports what comes out.
- **Golden seeds:** seed 16 was added as a full snapshot. It has gender with verb agreement, three conjugations, reduplication and suppletion; seeds 1 and 3 have a stem change.

### M11 as built

A language makes words out of its own, counts, and names its relatives by a system, and all three change on the branches.

**The lexicon in print** came first, since the word list was to double. It is set in two columns, with derived words under the word they come from. The proto-language and the living languages list every word, an extinct language the words of its texts and those that are new or changed in meaning, and an ancestor only the latter. The tables of cognates in the comparative chapter show the core vocabulary only, and give the number of all sets. Seed 42 went from 285 pages to 213 by that alone, and stands at 266 with all of M10 and M11, against 289 with M10 only.

**The concept list** has 605 entries. Stability outside the Swadesh list is a guess, as the file says, and so are the loan rates of the fields that are new. Nothing in it is later than the Bronze Age. Retention, the core tables and glottochronology stay on the Swadesh list.

**Built words.** `made` in `concepts.toml` lists the usual ways to express a concept with others: `agent: hunt`, or `eye water` for a tear. `engine/src/lexicon/formation.rs` turns a way into a word by the rules of the language: its affix or its two words, harmony, repair of syllables, stress. In the proto-language the chance of a built word depends on how frequent the concept is; the Swadesh list mostly keeps its roots. The parts are always roots there, so nothing is built on a built word. `Lexeme.built` is the link to the parts, written `12.agent@proto`, or `12+45*@a` with a star at the head; after the `@` stands the node whose words were used. It stays with the word when a daughter inherits it.

**A built word is one lexeme** and goes through the sound laws as a whole. `formation.obscured` lists those whose making can no longer be heard: a part has been lost, or more than about a third of the sounds differ from what the parts would give now. The pamphlet shows some of them with that form.

**Affixes change** like any affix, by the laws, on their own (`engine/src/history/derivational.rs`). One may stop making words, or be worn away. A new one grows only out of a word that is the head of compounds the language has, and keeps the first syllable of it. The head of new compounds may change sides after the order of the genitive has.

**Numerals** (`engine/src/lexicon/numerals.rs`). The kind of system is drawn with the weights of WALS 131A. `numerals` in the record has the kind, the limit, the numbers that are single words with their lexemes, which of these have grown together, the order of multiplier and base and of the parts of a sum, and the linking word. `Numerals::compose` gives the words of any number from that, which is what number signs (M15) need. Where the orders of sums and multiples would make two numbers sound alike there is always a linking word, and a test says every number up to the limit. On a branch (`engine/src/history/counting.rs`) the teens or the tens grow together, a higher power gets a word, sums turn round, linkers come and go, or one system gives way to another, which borrows its words from a neighbour, builds them or makes them up.

**Replacement** of a word has a third way beside a new word and a neighbouring concept's word: a derivation or compound of the parent's words, made as the branch begins and taken through all its laws, like every new word. Eighty-one directed shifts of meaning in `lexical_change.toml` add to the colexification partners. Their examples are given from memory, and those without one are marked as guesses.

**Kin terms** (`engine/src/lexicon/kinship.rs`) come in three parts: siblings, parents with their siblings, and grandparents. Each has patterns of sharing a word, in `colexification.toml`, with guessed weights. Relatives that share a term change it together, and a shared term is not borrowed for one of them. A pattern may give way to another at the end of a branch, by merging terms or by new ones. `covering` in the record says that a word for an elder and a younger brother is glossed `brother`.

**The record** is at schema version 13. New are `formation`, `numerals`, `lexicon.kinship`, `Lexeme.built`, the origin `coined`, the successor `coined`, `covering`, and `formation_changes`, `numeral_changes` and `kinship_changes` in a history. A lexical change has no `old` where a number had no word before. The record of seed 42 went from 3.7 MB to 6.0 MB.

**Not done, or done simply:**

- Affixes have no conditions on the base beyond its word class, and no two of them compete for the same use.
- A compound is always two words, and what stands between them, such as a linking vowel, is not modelled.
- A branch builds its new words with the parent's words and affixes, not with those of the epoch.
- How often languages build words, lose affixes, or change their kin terms is guessed throughout. The loan rates by field could not be checked against the World Loanword Database, whose figures were not at hand.
- Number words above five are found only in the numerals section and the lexicon; the example sentences do not count.
- No body-part counting, and no bases beside 5, 10 and 20.

### M10 as built

The catalogue has 111 laws, from 50, and a language can undergo about 47 of them at a time instead of about 22. The record is at schema version 12.

**Metathesis** is a new kind of rule, `V r > 2 1 / C _ C`: two neighbours change places. A sound that moves takes over the morpheme of the place it moves to, so that an affix stays an affix.

**Losses that leave a trace** need no new mechanism. A law is several rules in order, so it marks the neighbour first and then loses the sound beside the mark. Where the neighbour cannot take the mark (a vowel that is already long), nothing is lost. The mark is length, a vowel's quality, palatalization or a tone.

**Tonogenesis.** A rule can ask for a tone (`tone=high`, `tone=none`) and set one. Tones are phonemes as soon as they are born, since the analysis into phonemes goes by segments alone. So a law gives every syllable its tone and removes what conditioned it in one step, and no language is left with tones that can be predicted from its consonants. A law is not drawn if it would leave a single tone or one that hardly any word has. Tones also split, level out, merge and disappear.

- `History.prosody_changes` says which law made, changed or lost the tones.
- An affix has the tones that the sample paradigms show (`Exponent.tones`).
- Of the living languages 46% have tone, against 43% of the proto-languages (300 seeds). The weights were set for a balance like that.

**Diphthongs** are a vowel and a glide. Three laws break vowels and two level diphthongs.

**Sporadic changes** (`history/sporadic.rs`): dissimilation, the exchange of two liquids, and haplology strike single words at the end of an epoch. They have a list of their own, `History.sporadic_changes`, so that `sound_changes` still holds only laws. Such a word is no evidence for how the laws bear on one another, or for what is a phoneme. Words that have a sample paradigm are never struck. Only sounds that the parent had as phonemes trade places or stand in for others, since an allophone put elsewhere would be taken for another sound.

**Stress shifts** are drawn once for a branch, like the changes of rhythm, and come after its laws. The new rule is one that counts syllables; weight-sensitive and lexical stress come about only as they did before. A language with tone may give stress up, and one that loses its tones and has no stress gets it.

**Conditions of the correspondences.** The branches keep track of which rule changed each sound of each word (`history/causes.rs`, not in the record). A reflex gets a condition (`Reflex.condition`) if one law explains at least 75% of its words and touches at most 15% of the others; the one common reflex left over is "elsewhere". The table names the surroundings if they can be put in a few words, and otherwise the law.

**Harmony seldom lives on.** In 300 seeds 13% of the proto-languages have it and 2% of the living languages; in another 3% it is frozen in the affixes. More laws give it more ways to be hidden, and no law was made to spare it.

**Guesses.** The weights of the laws, and every rate of sporadic change and stress shift. Sources were checked for the tones of Vietnamese and Kammu and for Latin compensatory lengthening. Most of the other examples in `data/sound_changes.toml` are from memory.

**Not yet done:** a tone does not move to the next syllable when its vowel is lost; tones arise in roots and affixes alike, never from intonation; stress never becomes weight-sensitive by a change of rule; sporadic changes include no assimilation at a distance, contamination or taboo; a word with a paradigm cannot be irregular in this way.

**Length.** Seed 42 went from 285 pages to 289.

### One romanization for the family, as built

Before this each language drew its own spellings from shared conventions. In 13 of 41 families a sound was spelled differently from language to language, and three languages in four gave one spelling to two phonemes (*kh* for /kʰ/, /x/ and /χ/).

- **One scheme.** A family has one romanization (`Romanization`, at the top of the record), and the neighbours whose words it borrows are written in it too. A sound has the same letter in every language, and no two sounds share one. It covers every sound the engine knows, so that transliterations of old spellings use it as well. A language's `orthography` is what it uses of the scheme.
- **Drawn last.** The letters are given out when all the languages have grown and before they are named, since who needs a letter depends on all of them. Sounds listed as `plain` in `data/romanization.toml` come first, then the others, those of the most languages first; each takes the first free letter of its row. The rows run from a plain letter through letters with diacritics to a letter of the sound's own, so special letters are left for the sounds of a language or two.
- **Marks.** Length is a macron, nasality an ogonek or a tilde, ejectives a comma above; aspiration and secondary articulation are raised letters; long consonants are double. Tone is always written, with accents above the other marks. A family with tones uses the ogonek, and no vowel letter uses the accents or the macron.
- **The guide** is a chapter of the front matter, after the conventions: the letters with their IPA values, a table of the others with the languages named where only one or two have the sound, the marks, and the tones.

Only spellings, and the names made of them, changed in existing seeds. The record is at schema version 18.

**Where it comes from.** The romanization has an invented history (`scholarship.romanization`), one of three, by the weights in `data/scholarship.toml`: it is a scholar's and the only one there is; it is a modern one that took the place of an old one, as Pinyin did of Wade–Giles, and the book uses it; or the author proposes it in place of the old one. The old one is about 200 years old, older than the study of the family. It is drawn from `[earlier]` in `data/romanization.toml`, which spells by the habits of English, French or German, gives one letter to several sounds and never writes tone. As with the disputes, the faults are real: the engine looks for words of the attested languages that differ and that the old system writes alike, and if it finds none, the family has only the one system. The guide shows those words, and the old spellings beside the new. The record is at schema version 19.

### Maps of peoples, as built

The pamphlet's maps used to show the regions with their names, and the areas of peoples with the exact boundaries of the cells, in two greys. Now they show coasts, lakes, large rivers and mountains, and on these only the extent of the peoples in question. The regions still drive the simulation and are still named in the prose, but no map draws them.

- **Soft lines** (`publisher/src/map_view.rs`). The area of an attested language has a dotted line that is smoothed over a few cells; that of a reconstructed one is an ellipse, one for each large piece. All of it is integer arithmetic.
- **The homeland** has a section of its own, with a map that calls it reconstructed.
- **An archaeological culture** (`engine/src/world/culture.rs`, `[culture]`) is the evidence for it: some two dozen sites, most of them in the homeland, dated from before the first split to about its time. Its name is mechanical: after the first site, in the language spoken there today ("Hamburg culture"), after its place and finds ("Western Stemmed Tradition"), or after its finds. The finds suit the livelihood of the first people, and the book cites the reconstructed words for them. It is drawn last, on a random stream of its own, so nothing else in a record depends on it.
- **The spread of the family** is one map: the front that its languages had reached at each of up to four dates, as a dotted line with the date and a shade for what lies within it, and a numbered arrow for each migration (`map_view::fronts`). The fronts count lands that were lost again, so each lies within the next. They are smoothed much more than the areas of languages, and each later one is drawn a little wider, so that every front is a whole line: where one did not move, the lines run side by side. Gaps that the family left behind it are not shown.
- **The languages at four dates**, each with a hatching and a key under the map. A daughter spoken where its parent was keeps the parent's hatching. Other known families are filled with dots.
- **Other maps:** the area of one language at its date, with the dated limit it had at first if that was different; a state, with its rulers' language and its other lands hatched; and a feature that spread, with numbered languages.
- **Where a land is:** the table of peoples says in which part of the area each lived, since the maps do not name the lands.
- **Guesses:** all numbers of `[culture]`.

The record is at schema version 24: `World.culture`.

### Lands and territories, as built

A people used to be a name in a square: it had one region for as long as its language lived, and the map was a grid of 5 by 4 squares. Now the land has a shape, a people holds several lands and gains and loses them, and its territory has boundaries that move over time.

- **The land** (`engine/src/world/land.rs`, `[map]`). A grid of 44 by 32 hexagons whose shared corners are moved about a little, so that any line along the sides of cells looks drawn by hand. Land is raised from noise that slopes to the sea on one side or two; mountain ranges are folded into it, water runs down to make rivers with plains, and forest grows. All of it is integer arithmetic. The grid is larger than what the maps show (`Land::frame`), so that land runs on beyond their edges.
- **Regions** are 21 to 26 groups of cells about a `seat`. They grow over the cheapest ground first, so their borders come to lie in the mountains. The terrain of a region is that of its cells. There are always more regions than peoples of the family at one time.
- **Lands over time** (`expansion.rs`, `[expansion]`). The first people has a homeland of several lands in the middle of the map. A people takes lands beside its own, by the size of its society, and may lose all but its home. When a language splits, most daughters arise in lands that its speakers held already (`Event::Split.parted`), and only the others migrate. If all arose in place the motive is `Distance`: the language was spoken too widely to stay one.
- **Boundaries** (`boundaries.rs`, `[boundaries]`). Who holds a region is who holds its seat. Every other cell but those nearest the seat goes to the neighbour with the best claim, by strength, livelihood, distance and what it holds around it. So boundaries creep between the dated events and rest in mountains. `World::territories` lists the cells that came to each people at each date.
- **What the languages depend on.** The lands held at the date, those of other known families too, decide who is in reach for contact, and all the lands a people ever held decide which things it has words for. So the settlement of the land now bears on the loans. The boundaries within regions change no language.
- **Maps:** see "Maps of peoples, as built". The viewer draws the cells themselves, with a slider for the date.
- **Realms** count all the lands of their own people now, so an empire needs six lands, not five, and more realms last until their language splits (0.85, not 0.75). Over 1500 families that leaves 558 empires where there were 560, and 151 realms that broke up with their language where there were 153.
- **Guesses:** all numbers of `[expansion]` and `[boundaries]`. Those of `[map]` were tuned by eye.

The record is at schema version 23: `land`, `territories`, `Region.seat` and `cells`, `parted`. `width`, `height`, `sea` and the coordinates of regions are gone. *Left open:* minorities and areas of mixed settlement, since a cell has one owner; empty land; climate.

### States and empires, as built

A people used to have a size of society that did little: a larger neighbour was sometimes "dominant". Now peoples found states that rule others (`World::realms`), played by `engine/src/world/realms.rs`.

- **Rise and fall.** A chiefdom or a state that does not live by foraging may found a realm, once in its language's branch; so may the known other families, by the era. It takes neighbouring lands one by one while it is young, may take them from another realm, or that realm's capital and so end it, and loses the farthest when it is old. With six lands, those of its own people among them, it is called an empire. It ends with its language's split (`Divided`), by conquest, revolt or strife, or with the last texts of its language. The first people founds none: it is known only from reconstruction.
- **Before everything else.** Realms are drawn over the finished tree and its migrations, before the settlement of the rest of the land. A family people that moves into a province frees it; nobody else takes ruled land. Realms do not move the splits. But one founded near enough to the split of its language mostly lasts until then, and is more likely to take the lands where the daughters are spoken later, so that daughters live on in its provinces as the Romance languages do in those of Rome.
- **Words.** Rule is a contact (`Relation::Rule`) from the epoch of the conquest on. Borrowing grows with the years of rule, and is heaviest in the fields of `[realms.fields]`. This is why a borrower's branch may now be older than its lender's: the languages are grown in an order in which rulers come before their subjects (`know_order`). Rule that would make that impossible stands in the record, but leaves no words.
- **Grammar.** The inflection of a language that rules an empire is simplified faster (`[pace] ruling`), and under foreign rule as under any dominant neighbour.
- **Writing.** Rulers nearly always come to write, their subjects more often than others, and mostly in the rulers' script.
- **Language death.** The land of a language that ends under foreign rule goes over to its rulers' language, and unrecorded peoples in the provinces may take it over (`Fate::Assimilated`).
- **Names.** The rulers' own words for people, king, law and the like, with one that praises them (`[realm_names]`).
- **Pamphlet:** a section with a table, maps at the greatest extent, and an account of each realm and its subjects; in each chapter who ruled its speakers or whom they ruled, and which words came of it. The viewer has a table.
- **Guesses:** all numbers of `[realms]`. About four families in five have a realm, and four in ten an empire.

The record is at schema version 21. *Left open:* a standard language kept alive after its empire, like Latin; words that rulers take from their subjects; religions; realms in the parallel text.

### The modern states, as built

Realms are few and pass, so most land was under no state at any time, today included. Now all land comes under a state in the last 500 years (`World::states`, `engine/src/world/states.rs`, `[states]`). The model is the Caucasus: states of one people, states with minorities, and powers whose centre is far away.

- **Before 500 BP** realms rise and fall as before. No realm is founded later. One that still stands is one of the states of today.
- **Who has a state.** Each people of today may have one, the likelier the larger its society has become. Up to two or so states have their capital beyond the map. They then divide the rest of the land, over easy ground first, so that a people without a state comes to live in one or more of the others'. A land of a people that has a state may also lie outside it.
- **Old and young.** About half the states were founded in the last 200 years. Most of their land belonged to one of the older states before, so a language with a state of its own today may have words from its former rulers.
- **What the languages depend on.** Rule by a state whose language is known counts as rule by a realm does (`World::rules_over`): for loans, for the pace of inflection, and for writing. The language of a state nearly always comes to be written. States whose language is unknown leave no trace.
- **Settlement.** Peoples outside the family no longer stir in this time, and the family loses no land to them.
- **Names.** In the language of the state; if that is unknown, after the land of its capital; if the capital is beyond the map, in the language of the nearest known people.
- **Pamphlet:** a section with a map of the borders over the languages, a table with the minorities, and what state each living language belongs to; the same in its chapter. The viewer has a table.
- **Guesses:** all numbers of `[states]`. They give about nine states to a map.

The record is at schema version 25: `World.states`. *Left open:* wars and changes of borders between modern states; what the language of a state does to those of its minorities beyond loans; states in the parallel text.

### All land is settled, as built

There used to be empty land for a people to move to, and one to three neighbours that sat in one place for thousands of years. Now every region has a holder at every date (`World::holdings`), and `engine/src/world/settlement.rs` plays how land changes hands.

- **Who.** A `Folk` is a people of the family, one of a known other family, or one whose language is unknown. An outside language now stands for a whole family with one to four regions at first. Its words do not change over time: the book says that they are cited in one conventional form, since it is unclear which language of the family lent them and when. Each such family keeps the one region that contact is reckoned from.
- **Giving way and fighting.** Livelihood decides how a people is tied to its land (`[peoples] mobility`). Foragers and herders give way, and may push the next people out in turn, or go beyond the map, or break on settled neighbours. Farmers and traders fight: they are conquered, flee, are destroyed or, seldom, merge with the newcomers (`Fate`).
- **What sets it off.** Splits of the family, the end of a language that died out, and stirs among the others: a people from beyond the map, or one that falls on its neighbour. On a people of the family that is a raid, which takes no land. A split for war follows a raid if there is anyone to make one.
- **The tree does not depend on it.** It is played over the finished tree with random streams of its own. It used to change no words either; now it decides which other families are near enough to borrow from. A people of the family is never driven from its home while its language lives. The other lands it holds come and go before the settlement is played (see "Lands and territories, as built"), and do bear on its language.
- **Unknown languages** are only hinted at: where a branch has words of unknown origin, its chapter names the people that had the land before, or an unknown neighbour, as a possible source. No word is marked as theirs in the record.
- **Pamphlet:** a sketch of the lands, a summary in figures (`Turnover`: how often land changed hands, what became of settled and of mobile peoples, who took up another livelihood), a story for each migration, and up to six maps in time, two to a page, with the dates grouped so that no map covers too long a span. All regions have names, those outside the family's reach from its nearest neighbours. The viewer's map has a slider for the date.
- **Guesses:** all numbers of `[settlement]`.

This brought the record to schema version 20. The maps have been redone since (see "Maps of peoples, as built").

### The book goes back in time, as built

The pamphlet used to give the proto-language, then a chapter with the sound laws of every branch, then the descendants. Now it leads from what is known best to what is known least, and ends with the proto-language. This is a change of the publisher only: records are as before.

**Parts.** `view.rs` sorts the languages by how they are known (`Evidence`: speech, writing, descendants) and then by date, the latest first; living languages keep the order of the tree. Every language therefore comes before the one it descends from. Languages known from writing are divided by the eras of the record. They are the extinct ones and the ancestors that have writing, which a family may lack: seed 42 has neither. An ancestor with writing is still called "Proto-", as Proto-Norse is, and has no more than short inscriptions; to treat it as fully attested, like Latin, would need changes in the engine too.

**Each chapter has its own history**, between the sketch and the lexicon: sound laws, their order, what came of them, and the changes in grammar and vocabulary.

**Nothing leans on a chapter to come.** The syntax of a daughter used to be told by its differences from the parent. Attested languages now have it in full, and so has the proto-language. An ancestor is compared with the daughter that builds its examples most like it, which the reader has met. Genders are always described in full. Etymologies and histories still name the parent, with a reference forward.

**The comparison comes before the reconstructions**, since it is their evidence, and the check of what can be recovered opens the last chapter. Only the parallel text is left in the appendix, with the proto-language's version at the end.

*Left open:* the loss filter. The chapter on the proto-language still gives all its words, also those that no descendant kept and nobody could reconstruct.

### M16 as built, second part

This is *Better variety*. The sentences that recur in every chapter have three phrasings or more, and neighbours differ.

**Neighbours differ.** A key has the form `<language>/<kind>`, and `kind` is what follows the last slash, without a trailing number. The publisher remembers the last pick for each kind and leaves it out of the next draw, so two languages in a row, or two laws in a row, are not told in the same words. The exception is a kind that has only one fitting phrasing left in the author's manner: a cautious author would rather repeat themself than turn brisk. A key asked for twice gives the same answer both times. The picks depend on the order of the text, which is fixed, so the pamphlet is still a function of the record.

**`say(key, plain=[...], cautious=[...], brisk=[...])`** is the new template function. It holds the phrasings of one sentence by tone and draws one with the weights of `toned`. The chapters on history, order, languages, syntax and writing use it for most of their recurring sentences.

**Only the pamphlet's text changed.** The record, its schema and the fonts are as before.

**Not done, or done simply:**

- The kinds are told apart by key only. Two different kinds of sentence that happen to be worded alike may still meet.
- Numerals, kinship, the introductions to the inflection tables and some descriptions of scripts have one or two phrasings.
- Captions, table headings and the glossed examples are the same everywhere, on purpose.
- With three phrasings a sentence still comes back every few chapters: in seed 42, up to four times, where it was up to eight.

### M16 as built, first part

The book has an author, a literature, arguments for the order of its laws, disputes, and indexes. *Better variety* is the second part, below.

**Who decides what.** The engine composes everything that is claimed (`engine/src/scholarship/`) once the family is finished, on random streams of its own (`scholarship/<what>`). It changes nothing in the family: the languages of existing seeds are the same as before. People, dates and titles are drawn. What is said about the languages is not: `evidence.rs` reads it out of the log and uses no randomness. The publisher only phrases it.

**All of it is invented,** and the book says so on the back of its title page, above the bibliography and in the colophon. Surnames are put together from parts in `data/scholarship.toml`, and so are places, journals and publishers. A test keeps the names of some well-known linguists out. No number in that file has a source, and it says so.

**The author** has a name, an affiliation, a preface and a manner, cautious or brisk. The templates' `toned(key, tones)` picks among phrasings by tone: the author's own manner is likeliest, a plain phrasing is possible, and the other manner is rare. The second part brought the older sentences under it.

**The literature** has 10 to 25 works: one that founded the study of the family, a reconstruction, a word list, a description of each attested language, and works on scripts, loans, single sound laws and disputes. Dates agree with one another: scholars have careers, a reply comes after its claim, and nobody answers themselves. Citations are links to a bibliography that the publisher sorts and writes into the LaTeX.

**Sound laws have finders.** An article on a branch identifies one to three of its laws, and the first may carry the finder's name. Laws that changed many words, or are rare in the catalogue, are likelier to be picked. The others have no finder, and nothing is said.

**The order is argued.** Each branch has a section *The order of the laws*, from the feeding, bleeding, counterfeeding and counterbleeding in `history.interactions`. An argument that follows from two others is left out, so the table holds exactly the arguments that are needed. Each is shown on a word, taken through the two laws and those between. An interaction may say what the later law would have done had it come first; it counts only if the later law did change a word that nothing had changed since the earlier one, since otherwise the word does not show it. The section also names the runs of laws in which no word decides between neighbours. There are many of these, and the order given there is only the engine's.

**Disputes.** Two branches that are no subgroup, but underwent the same laws by themselves, are said to have been grouped by one scholar and separated by another. Only laws of the two branches themselves count, at least two, since an older law would also be found in their relatives. A dispute needs a fact against it as well: laws that one of the two shares with its true relatives, shared laws in opposite orders, or a shared law at very different dates. With 48 laws in the catalogue, branches share so many that nearly every family has two disputes, the most there may be. More laws (M10) should make them rarer.

**Cross-references.** A law names the affixes it wore down, and the *Origins* section of the language refers back to those laws. This holds only for affixes still in the same use in the daughter, whose whole history the laws explain.

**The indexes** need no outside program. The publisher sorts the entries, and each lists the labels of its places; a small LaTeX macro turns them into page numbers, each page once. The index of forms covers the words discussed in the history chapter, for the proto-language and the attested languages. A word in a lexicon only is not in it.

**The reconstruction check** (`engine/src/reconstruction.rs`) is a simple comparative method. It aligns cognates sound by sound, and reconstructs in each place the sound from which the cheapest changes lead down the tree to all the reflexes (Sankoff's algorithm). Changes known to the catalogue of laws are cheap, and loss is cheaper than insertion. It never sees the words of the proto-language or of any other ancestor; a test empties them and gets the same result. It is told which words are cognate and how the family divides, which a real scholar would have to find out, so its figure is an upper bound for a method this simple. For most families it gets 60 to 90 percent of the sounds right, in the words found in two or more of the first branches. Those are 30 to 80 percent of the proto-language's words. The comparative chapter reports the figures, and `examples/survey.rs` counts them.

**The polish pass** freezes a citation as one fact.

**The record** is at schema version 11: `scholarship` and `reconstruction`. The viewer's family page shows both, and its history tab the arguments, the finders and the worn affixes.

**Not done, or done simply:**

- Works are cited where they belong, but the text never quotes or discusses them, apart from the disputes.
- The reconstruction ignores stress and tone, does not look at the surroundings of a sound, and does not weed out sounds that turn up in a word or two.
- A dispute is always settled in favour of the true tree.
- The indexes give no pages for the lexicons, and there is no index of scholars.

### M15 as built, second part

The three things that waited for numerals (M11) and outside peoples (M14). Like the rest of writing they run last and on streams of their own, so nothing but the writing of existing seeds changed. The record is at schema version 17. All rates are guesses, and marked so in `data/writing.toml`.

**Signs for numbers** (`writing/numbers.rs`) are of three kinds:

- *Additive.* Signs for one, the base and its powers, and in most scripts for the fives, each repeated as often as needed. One is a single stroke where that is unlike every letter. Some scripts take a sign from the word for the number: its first letter, or its word sign.
- *Alphabetic.* The letters in the order of recital are the units, the tens and the hundreds. This needs 18 letters and a language that counts by tens. A letter whose sound is lost stays on as a number, as Greek *koppa* did.
- *By place.* Digits and a sign for nothing. The digits up to three, and all of those of a base of twenty, are made of strokes, as with the Maya.

The base follows the language's own numerals, ten or twenty; a language that hardly counts has no signs, and gives up those of a script it borrows. A branch may gain signs, or change to digits by place. Those are learned from a neighbour who has them, with their shapes, or, less often and only from 2500 BP on, invented. Both are in the log with their date and teacher. A property test writes numbers and reads them back.

Of 200 families' attested written languages, 46 percent add signs up, 11 percent use letters, 26 percent digits by place, and 17 percent write numbers in words.

**Scripts from outside.** Half of the peoples of other families write, since some date between 4000 and 2000 BP, with a script of their own or one borrowed. It does not change after that. Languages of the family borrow from them as from one another, and do so for a quarter of the scripts now in use. The record keeps their writing in `outsiders`.

**Loans in the lender's spelling.** Where a word is borrowed between two written languages whose alphabets or abjads come of one, it keeps the lender's spelling half of the time, letter for letter by descent. The segments of the borrowed form are aligned with those letters, so the spelling goes through the branch, and into daughters, like any other until a reform. `Written.foreign` names the lender. This is rare: one written language in twenty has any such word.

**The pamphlet** has a table of the number signs with a few numbers written out, names borrowed words that keep a foreign spelling, and draws outside scripts at the root of the figures of descent. Their fonts are made like the others.

**Not done, or done simply:** numbers are not used in the sentences, which have words for them; no system multiplies, as the Chinese one does, or subtracts, as the Roman one can; outside peoples' scripts never change, so a late borrower gets the first shapes.

### M15 as built, first part

Everything in M15 that needs nothing from later milestones. The rest is in the second part above.

All of it lives in `engine/src/writing/`, on random streams of its own (`<language>/writing/<epoch>/<what>`), so the letters of existing seeds kept their shapes, but for scripts that now turn round. It is drawn when a script is made, since the proto-language has no writing, and is inherited, borrowed and changed from there. Every change is in the script's log. No survey counts these things, so all the rates in `data/writing.toml` are guesses informed by the history of real scripts, and are marked so.

**Use of a script** (`usage.rs`):

- *Direction.* A quarter of new scripts run from right to left, and four in five new abjads. Borrowers may turn a script round, and so, rarely, may its users. The signs are then mirrored, as the Greek ones were, but for marks and for signs that would become like another.
- *Punctuation.* Words are divided by a sign, a space or nothing; spaces win out in time. The ends of sentences and of texts may each have a mark. Punctuation is redrawn only when the whole hand changes.
- *Determinatives.* A script with word signs may have silent signs for four to eight semantic fields, before or after the word. A word gets one unless its own sign has the shared element of its field, which says the same. They are transliterated in braces.
- *Ligatures.* In alphabets and abjads, the pairs of letters that meet in the most words may be joined. The shape follows from the two letters, so it changes with them. A letter with a final form is never the second of a pair.

**Digraphs** (`making.rs`). When a script is fitted to a language, by borrowing or reform, a sound that no idle letter can serve may be written with two letters instead of a new one: that of the likest sound, and *h*, *y* or *w* if there is one, or else the next likest. Pairs that already meet in the words are avoided. A later reform may replace a pair by a letter. Only alphabets and abjads have them, and an abjad only for consonants.

**Names and order** (`names.rs`). The letters of an alphabet or abjad are mostly named by words that begin with their sounds, preferably nouns. Such a name is the word itself, so it goes through the sound laws and may cease to begin with the letter's sound. Borrowers fit the names to their own sounds, where they mean nothing, or call the letters by their sounds. Names of the second kind always follow the sounds the letters were last given. An abugida's letters are always named by sound, and are usually recited in an order by place in the mouth; other orders are arbitrary. New letters come last. A syllabary has neither names nor an order.

**Steps** (`steps.rs`) reads the shapes a sign went through out of the logs, back to where the script was made or borrowed. It adds nothing to the record.

**Inscriptions** (`inscription.rs`). Each extinct language that is written has one: two or three sentences of its own telling of the parallel text, set in lines on some object, with gaps and sometimes a broken corner. The record keeps each sign with its reading and whether it is lost, at most 35 percent of them.

**Right to left in print.** Private-use characters have no direction, so the publisher sets the signs of a word in reverse, each followed by its marks. `mark` and `mkmk` then work as they do from left to right, and the font has its `liga` and `calt` rules written for the reversed order. In glossed examples the words follow the order of the transcription, and each is read from its right end; whole lines run to the left only in inscriptions.

**The pamphlet** tells in each writing section how lines run and what divides them, and has a table of the letters in order with their names, a figure of up to four signs step by step, and for an extinct language a drawing of its inscription with an edition of it. The shapes of the figure are in the font at code points of the publisher's own, from U+100000.

**The record** is at schema version 9: `direction`, `division`, `determinatives`, `digraphs`, `ligatures` and `abecedary` on the script, `inscription` on the writing, and new roles and changes. The viewer shows all of it but the steps, which it has as a table of changes.

**Not done, or done simply:**

- A letter name whose word has died out is only fitted to the sounds of the language, and does not go through its laws.
- The gaps of an inscription can always be restored, since the text is known from the related languages. A gap that leaves the meaning in doubt would need sentences that no one else tells.
- Texts carved in alternate directions, columns, and quotation marks and the like.
- Only leaves of the tree have letter names, steps and inscriptions in print; the names of an ancestor's letters are in the record.

### Signs from pen movements

This replaces the stroke grammar of M6 (a frame with strokes attached, drawn again until nothing was too like it) for every kind of script. The record is at schema version 26. The writing of all existing seeds changed, and nothing else in them did.

**Components** (`component.rs`). A component is a list of pen movements on a grid of 12 by 12: across, down, falling left or right, hooked, turning, bowed, round, a dot. It is grown from *motifs*, one to three of them set on, in or beside each other. Of 29 motifs, some are the plain stock of most scripts (box, cross, comb, roof), and others are odd (ring, spiral, loop, wave, eye). Every script draws its own share of odd shapes, within the bounds of its tool, and its own likings among the motifs, so that two scripts written with one tool still differ. The weights are in `[[hand]]` in `data/writing.toml`.

**The hand** (`hand.rs`) draws a component into a space, with the corners, curves and rise of its tool. There are five: a knife on wood or stone, a reed pressed into clay, a broad pen, a brush and a stylus. The first two only make straight lines.

**Telling signs apart** (`likeness.rs`). A coarse picture of each sign says which places its strokes run through and in which of eight directions. Strokes match only those that run the same way nearby. Components are also compared movement by movement. A sign too like another first gets an addition, a dot or a short stroke, or has a movement changed, and only then is another drawn. So a script of a thousand signs takes few attempts.

**Signs for words** (`compound.rs`) are drawn whole or put together in a frame, such as side by side or one above the other. One part stands for the field of meaning. The other may be the sign of the syllable the word began with when the sign was made; the record names it in `sound`, and it stays when the word's sound moves on.

**Joined letters** (`joining.rs`). Alphabets and abjads written with ink may be cursive: half of the new alphabets and four in five new abjads. A letter has a place on either side where a stroke along the line reaches it. One without such a place on one side is not joined there, like Arabic *alif*. The font has forms of each letter for its place in the word. A hand may become cursive or cease to be. Words of a cursive script are always divided, and it has no line along the top.

**Marks.** They are drawn small, with a finer pen, compared at three times their size, and are never wider than the narrowest letter, so those of neighbouring letters do not meet. The short vowels of an abjad have marks on the consonants, as in Arabic and Hebrew. Ordinary text leaves them out. The record has the full spelling of a word in `pointed`, and the dictionary prints it. An alphabet made from an abjad does not take them over.

**Changes along a branch** work on the drawn strokes as before. One that no reader would see is not made.

**Not done, or done simply:**

- Strokes are not simplified by speed of writing; a script turns cursive in one step.
- Letters of a cursive script take a joining stroke but do not otherwise change shape by their place, beyond the forms at the end of a word.

### M9 as built

A language's sounds now act on one another, and what they do can change. The record is at schema version 10.

**Phoneme statistics** (`statistics.rs`) are counted from the lexicon when a language is complete, so nothing is drawn. The engine looks for a minimal pair for each kind of contrast, and takes a near-minimal one, marked ≈, only where there is no exact one.

**Geminates.** A tenth of proto-languages have long partners for some consonants, only between vowels. They close the syllable before them for stress, and resist lenition. New laws make them (stop clusters assimilate, consonants lengthen before *j*).

**More allophony.** 37 rules in the catalogue, up to 5 in a proto-language.

**Secondary stress** is a rhythm: every second syllable from the main stress or a word edge, never next to the main stress, and sometimes sparing the last syllable. It is predictable, so only phonetic forms mark it. A rule can tell the degrees apart: `+stress` is any stress, `+main` the main one.

**Tone rules** (`phonology/tone.rs`) are written like `low > high / high _`, and all syllables change at once.

**Rhythm and tone rules change without an epoch.** Such a change is drawn once for a branch and logged in `History.prosody_changes`: a rule is lost, moves or, if the daughter's words can show it, arises. A tone rule can also freeze: the tones it gave become the words' own. Replay applies that where the branch begins.

**Vowel harmony** (`phonology/harmony.rs`) is not a rewrite rule, though the plan asked for one. It says which words there can be as much as how affixes change, and its two sets must be known to tell whether a branch still has it. It is two sets of vowels, a list of pairs and a default, by which roots are made and affixes given two shapes. Loans and inserted vowels are fitted to it.

- **Each vowel knows which vowel of the parent it comes from,** and so its set (`history/harmonic.rs`). A daughter's vowel belongs to a set if every instance goes back to that set, and is neutral if it goes back to both.
- **Harmony lives on only if it is exact:** every root, sample paradigm and affix has to show it. Otherwise it is logged as lost, with the law that hid it where one can be named.
- **Lost harmony leaves its affixes behind.** Each word keeps the shape it took (`Morphology.second_shape`), until analogy levels the affixes to one shape.
- No branch gains harmony, so it can only be inherited.

**Alternations** (`alternation.rs`) are found, not drawn: regular inflected words are compared with their parts, and the sample paradigms with the regular pattern. An example is therefore always a word the language has or would form.

**Repairs changed.** The repair of consonant clusters could give a whole cluster before a vowel to the coda, a form the phonotactics forbid. It now leaves one consonant for the next syllable.

**Guesses.** No source was at hand for how common geminates, tone rules or harmony are, nor for the rates of change of rhythm, tone rules and frozen harmony. `data/` marks each. The share of languages with rhythmic stress is from WALS 17A.

**Not yet done:** harmony does not arise on a branch, or spread from a suffix to a root; consonants neither block it nor take part; there is no harmony by height. Tone rules work within a word only.

**Length.** Seed 42 went from 244 pages to 267.

### M8 as built

The polish pass is on when the publisher is given `--polish polish.toml`; `polish.example.toml` explains the settings. Without it nothing has changed: the golden pamphlets are the same to the byte. The code is in `publisher/src/polish/`.

**It works on the finished LaTeX** (`prose.rs`), so the templates need no markup for it. A line is prose when it stands in the main matter outside every environment, group and example, begins with a letter, and has no command but the inline ones (`\ipa`, `\ref` and the like). Runs of such lines are the paragraphs. One with fewer than 12 words of its own is left alone. Captions, tables, examples, translations and the colophon are never sent.

**What the model sees** is English with numbered markers: "[1] split into [2] and [3]." Frozen are all commands, quoted glosses, digits, number words, names from the record, capitalized words inside a sentence and everything not ASCII. A list under the paragraph says what each marker stands for, but the model never writes a fact out, so it can't misspell one.

**What is checked.** The markers are all there, once each and in their old order. The rest holds only plain English, no number, no new name, no more or fewer negatives, no new word from a list of loaded ones ("usually", "before", "voiced"), a similar length and the same closing punctuation. This is strict on purpose, since a good rewrite refused costs little. It is not proof: a word list can't catch every changed claim, which is one more reason the pass is off by default.

**Providers** (`provider.rs`): Anthropic's API; OpenAI's, which local servers such as Ollama also offer; and any program that reads a prompt and writes a reply, such as `claude -p`. A provider that fails stops the polishing, never the pamphlet.

**Cost.** Paragraphs go ten to a request, four requests at a time. `--estimate` shows the price and sends nothing. A request is only sent if the most it could cost still fits under the cap. The prices come from the settings, so the cap is as right as they are, and for a program, which reports no token counts, it is an estimate. By that estimate, seed 42 costs about $0.46 with Claude Opus 5.6 and has 218 paragraphs, 166 of them different.

**Cache.** One JSON file per paragraph, named by a hash of the instructions' version, the model, the effort and the paragraph, and holding the reply as it came. Replies are checked again each time they are used. Refused ones are kept too, so they are not paid for again; delete the file to have another go.

**Marking.** Each polished paragraph has a comment above it in the LaTeX, and the colophon says how many there are, which model polished them and that its wording does not follow from the seed.

**Not yet done:** captions are not polished, and paragraphs are polished without seeing their neighbours, so the same turn of phrase can recur across a chapter.

### M7 as built

The family now lives somewhere. A small world gives its languages speakers, lands and neighbours, and neighbours lend words. This is a first, simple version; what was left out is listed at the end.

**The world is laid over the tree.** This departs from "events drive splits" above. `engine/src/tree.rs` still draws the shape and dates of the tree, whose numbers are tuned, and `engine/src/world/` then gives each split a reason and a place. The order is that way round so that the tree's distributions stay as they were. With contact switched off, the ten golden seeds gave the same languages and histories as under M6.

**The map,** since replaced (see "Lands and territories, as built"). 12 to 18 regions on a grid of 5 by 4 cells, grown cell by cell from the side the sea is on, so the land is in one piece. Each has a terrain, and borders are easy or hard to cross. A region is named by a word of the first people of the family to live there.

**Peoples.** Each language has one, with a home, a livelihood that suits the land, and a society whose size depends on the era. When a language splits, one daughter's people stays and the others move to free land, near and suitable land being likelier. Peoples of one time never share a region. The motive of a split (crowding, drought, war, pasture, trade) is told in the pamphlet and has no other effect.

**Contact and loans.** When a branch begins, its people may borrow from one people in reach whose own branch began earlier.

- Because the lender's branch is always the older, there is an order in which every lender's language is known first. `generate.rs` grows the languages in that order.
- The chance that a word is borrowed depends on its semantic field, in the order of the World Loanword Database (Haspelmath and Tadmor 2009). It is higher for what the lender's people knows best, and 2.5 times as high where the lender was dominant.
- A word is taken in the lender's form at the end of whichever of its epochs is nearest the contact. Its sounds are replaced by the likest the borrower has, and its syllables, stress and tone are made to fit. It then goes through all the branch's laws, but has missed the borrower's earlier ones.
- A loan is a new lexeme, so it is not counted as a cognate of its model or of an inherited word from the same root. The log keeps the lender, its word, the model and the adapted form, and replaying a branch reproduces its loans.

**Culture elsewhere.** Scripts are borrowed from peoples in reach more often than from others. The parallel text is likelier to be one that suits the first people's livelihood and land.

**The pamphlet** has a section *The speakers and their world*, with an account of each split and contact, a map (TikZ, integer coordinates) and a table of peoples. A language that borrowed has a table of its loans, from the lender's form to the present one. Lexicons name the lender of a borrowed word.

**The record** is at schema version 8: `world`, the `loan` successor and the `loan` origin. The viewer's family page has the map, the peoples and the events.

**Not yet done at the time:** later contact, spreading features, peoples of other families and words for new lands, all of which came with M14. Still so:

- Words the lender itself lost later on its branch are never borrowed, since their forms are not kept.

### M6 as built

Languages now come to be written, and every script has a font.

**Writing runs last.** `engine/src/writing/` simulates it once the family and its sentences exist, on random streams of its own. The sound laws, words and grammar of existing seeds did not move. All branches are run together in order of date, so a script is borrowed as it was at the time.

**Who writes.** Languages come to be written from 3500 BP on. Extinct ones always are, since they are known from their texts, and most living ones are. Ancestors may be: the pamphlet then speaks of a few short inscriptions and goes on citing the language as reconstructed. The proto-language never is. A people invents a script, inherits its parent's, or borrows one from another language of the family.

**Kinds of script** (`data/writing.toml` has the weights, tuned by eye):

- Alphabets, abjads, abugidas and syllabaries, the last with or without signs for whole words. An abjad needs enough consonants and few vowels, a syllabary few enough syllables, and word signs favour isolating languages.
- Length, nasality, tone and the like are each written by letters of their own, by a mark, by doubling, or not at all.
- An abjad may become an alphabet when it is borrowed, as the Greeks did with the Phoenician one.

**Glyphs** are made as in [Signs from pen movements](#signs-from-pen-movements) above. A sign is stored as an SVG path of centre lines, in whole font units.

A sign must be clear under the pen that draws it (`ink.rs`): the strokes are swept with a round pen of the hand's thickness on a fine grid, and loops filled with ink, gaps too narrow to see and blots much thicker than the pen are measured. A shape with too much of any is drawn again. The limits are under `[shapes.legible]` in `data/writing.toml`. They hold after changes too: a redrawing that would make a clear sign unclear, or let it come apart, does not happen, a change to curves or corners spares such signs, and a new pen is no thicker than the signs can bear. A sign that cannot be both clear and unlike the others is rather unlike them.

**Change along a branch.** Signs are redrawn one at a time (a stroke dropped, joined, bent, moved, lengthened or shortened, or the sign turned round), and now and then the whole hand changes: the pen, the slant, corners or curves, a line along the top. A script is fitted to its language when it is borrowed and when spelling is reformed: idle letters go to new sounds, new letters are made from similar ones, and unused ones are dropped. Every change is in the record with its date. A test replays the log and gets the present signs.

**Spelling is historical.** A word is spelled as it was said when the language was first written or its spelling last reformed. Silent letters, homophones spelled apart and letters with several values all follow from the sound laws since. In sentences the stem keeps its dictionary spelling and endings are spelled by sound.

**Fonts** (`publisher/src/font/`):

- One per written language, not per script, since each language draws the signs its own way. The outlines are TrueType (`.ttf`), which is as much OpenType as `.otf` is.
- The pen is swept along the strokes: round, broad and slanted, a brush that swells downwards, a knife whose lines come to a point, or a reed that presses wedges into clay. Every stretch and joint is a contour of its own, and the contours overlap. Marks are drawn with a finer pen. Only arithmetic and square roots are used, and the dates in the file are fixed, so a font is the same to the byte everywhere.
- Features are written as a feature file and compiled with `fea-rs`: `mark` and `mkmk` place marks, `calt` gives the shapes at the end of a word, `hist` the shapes signs had when they came into the language, and `rclt` joins the letters of a cursive script.
- Code points are in the Private Use Area from U+E000, in one block per language's script, and in plane 15 when that is full.
- `golden/fonts/` snapshots each font's size and hash.

**The pamphlet.** The chapter of a written language ends with its writing system: the kind and origin of the script, charts of its letters, syllables, marks and word signs, its historical spellings, and its changes with signs then and now. Glossed examples of attested languages begin with a line in their script, and their lexicons have a column for it. The appendix draws the descent of each script that has more than one user, with the same five signs in every language.

**The record** is at schema version 7: `Language.writing`, and `written` on the words of sentences. The viewer draws native text from the strokes, without fonts.

**Not yet done:**

- Kerning. (Ligatures, digraphs and writing from right to left came with M15.)
- Scripts from outside the family (these came with M15).
- Abjads are not tied to templatic morphology, which is not generated.

### M5 as built

After M4 a language had word order, but nothing to say with it. M5 gives every language of the family sentences: up to 22 examples in its syntax section, and a short text.

**Meanings are data.** `data/sentences.toml` says who does what to whom, with slots filled from sets of concepts that make sense together, and an English pattern. It says nothing about order, case, agreement or what is left out: each language's own grammar decides those. Two of the examples are given only where a language treats topics or common adjectives as exceptions. The examples cover intransitive and transitive clauses, pronouns, topics, place, instrument, recipient, nominal and adjectival predicates, possession, negation, yes–no and content questions, relative clauses on the subject and the object, complement clauses, coordination, and clauses of cause and condition. A family tells one of three texts, the same in every language.

**One structure for everything.** The levers give the order of the clause, exceptions in their niches included, and the sentence code (`engine/src/sentence/`) puts phrases in the place of its words. The result is a tree whose words, read off in order, are the sentence. The gloss, spelling and translation hang on the same words. What has moved is numbered with its trace.

**How words are formed:**

- A word with a sample paradigm has the forms given there. Any other word is inflected regularly, from its citation form and the usual shape of each affix, as if it had been levelled. Irregular forms therefore show only in the sample words.
- A role such as place or instrument is marked by case where the language has one that is still distinct from the object's form, and by an adposition otherwise. An adposition thus visibly takes over when the case is lost.
- Subject pronouns are dropped where the grammar allows it.

**Linkers.** Two new facts of the grammar are the words that introduce relative clauses ('that', 'who') and complement clauses ('that', 'say'), or their absence. They are drawn for the proto-language with shares in `data/grammar.toml` that are rough guesses, and are inherited unchanged.

**Randomness.** Sentences are composed after the whole family exists, on streams of their own, so no sound, word or change of an existing seed moved.

**The pamphlet.** The syntax section states each fact and follows it with an example, set with `expex`. Trees are set with `forest`: one for the first language whose verb leaves its phrase and one for the first other language whose question word moves, or, if there is neither, one for the proto-language's relative clause. A pamphlet thus has one or two. The parallel text, glossed, stands in the comparative appendix, told by the proto-language and every attested language in turn. Seed 42 grew from 192 pages to about 220.

**The record** is at schema version 6. Each language holds its `sentences`, with trees and glosses, and a family record is now 2–4 MB. The viewer has a *Sentences* tab that shows them with their structure.

**Not yet done:**

- Linkers never change, and nothing is grammaticalized into one after the proto-language.
- There are no numerals, demonstratives, imperatives, passives or clause chains in the examples.
- Exceptions of a lever under emphasis, in prohibitions, with new or old adpositions and with long relative clauses are stated but have no example.
- All three texts are fixed plots. Since M7 the culture of the first people weighs which one is told.

### M4 as built

After M3, every daughter had exactly the proto-language's syntax and categories, however much its endings had eroded. M4 gives the grammar a history of its own.

**The mechanism.** Syntax is a small generative core (`engine/src/grammar/syntax.rs`): a clause is a phrase-structure tree, and a handful of two-way *levers* decide how the tree is spelled out. Four of them (verb-final phrase, verb fronting, final subject, object fronting) yield the six basic orders, so SOV or VSO is derived. The record carries the derived order too, for readers that have no engine, and it is kept in step with the levers. The other levers order adpositions, genitives, adjectives, relative clauses, question words, negation and question particles, and allow subject pronouns to be dropped. This is deliberately less than the Minimalist Program, whose feature checking no reader would see. The trees are the engine's own representation; the pamphlet rarely prints one (see "The pamphlet"). The core covers the plain clause; M5 hangs whole phrases on it (see "M5 as built").

**How a lever shifts** (after Kroch's competing grammars):

- A lever has a setting, and may have *niches* where it is set the other way: subordinate clauses, questions, pronoun objects, topics.
- A *rival* setting arises in one niche. Epoch by epoch it spreads along an S-curve, fades, or settles as a permanent exception in its niche. When it wins, the old setting may survive as a relic in a conservative niche, and relics are lost in time.
- A rival still competing when a language splits is inherited by every daughter, and each settles it in its own way.
- A rival arises at a rate proportional to how common the target setting is among the world's languages, given the order of verb and object (`data/grammar.toml`), so drift by itself keeps to the typological frequencies. A lever at odds with that order attracts rivals several times faster, and the order itself shifts more slowly. Loss of core case adds pressure from SOV towards SVO. A setting outside the clause whose share, given that order, is below `1 - untenable` (a relative clause before the noun in a VO language) is not kept: a rival wins over it at once.
- Only one lever of the clause has a rival at a time, and only shifts that lead straight to another basic order are open.

**How forms change.** Grammatical events run in the epochs, after the sound laws of each, and act on the forms as they are then (`engine/src/history/grammatical.rs` draws them, `state.rs` applies them):

- **Erosion calls for a response.** When two values of a category have the same form throughout the paradigms, a branch may renew one from a word of its own, merge the two, or wait. Nominative and accusative (or absolutive and ergative) merge into a *common case*. A category left with one value is lost. Persons are only lost all together, since agreement often has syncretisms.
- **Disuse.** Marked values such as the dual, and whole categories, also fall out of use while they still have forms. Categories arise and are lost at rates that balance at their typological frequencies.
- **Grammaticalization.** New values and categories come from the language's own words along attested clines (`data/grammar_change.toml`). A word becomes a particle, and later an affix worn down to a syllable. Pronouns become agreement, and the negator a negative affix, at once. The exponent keeps the word as its etymology. A category that shares its exponents with another gains no values.
- **Levelling.** A paradigm that sound change made irregular is remade from its citation form and the usual shape of each affix, rare words sooner than frequent ones. An alternation that is still predictable is allophony, not irregularity: a remade form is given the allophones its sounds have in their new surroundings.
- Alignment, expression, morphological type and the side of negation follow from what is left.

**The log.** Every event is recorded in the branch's `history` (`grammar_changes`) with its epoch, date, cause and everything that was drawn, and the engine changes the grammar only by applying such events. Replaying laws and events from the parent reproduces the daughter's grammar, forms included; this is tested over 300 seeds.

**The pamphlet** gives each branch's grammatical changes in its *Origins* section, with the steps of a word-order change told as one, and the syntax section mentions exceptions and competing settings.

**Rates.** They are tuned, not measured. `cargo run --release -p conlang-engine --example grammar_report` counts events per millennium and compares proto-languages with their living descendants.

**Not yet done:**

- When a case is lost, the pull on SOV is all that follows in the grammar. Since M5 the example sentences use an adposition in its place.
- An affix wears down only by sound law and by the reduction when it is bound.
- Sample paradigms cover two nouns and two verbs, all frequent words, so rare words' faster levelling hardly shows.

### M1 as built

M0 and M1 are in place. Where the code departs from the plan above, or settles something the plan left open, it is noted here.

- **Inventory pruning.** After the lexicon and affixes exist, the inventory is cut down to the segments that actually occur, and the clusters, epenthetic vowel and onset filler are re-chosen from what is left. The invariant "every inventory segment occurs, and every occurring segment is in the inventory" therefore holds by construction.
- **Morphological type is derived.** The type is drawn first, but the recorded type follows the categories actually expressed: a language with no inflectional affix is isolating, and a fusional draw with fewer than two affixal categories is recorded as agglutinating, since there is nothing to fuse (cumulative exponence, WALS 21A). Fusional languages fuse their two outermost affixal categories into portmanteau exponents. Isolating languages express tense, aspect, definiteness and negation as particles and drop the other categories.
- **Deferred morphology.** Templatic morphology, gender, exponence by stem change, tone or reduplication, irregular forms, and derivation and compounding are not generated yet. Verb paradigms cross agreement with tense and add each other value in the third person singular; noun paradigms are complete.
- **Lexicon size.** The concept list is the Swadesh 207 plus about 45 extra concepts. The roughly 1,000-concept list is converted to `data/basic-english.toml` but not read yet. Colexification pairs (after CLICS) and Berlin–Kay colour stages can merge several concepts into one root. Number systems are not generated yet.
- **Syntax** was a parameter set only. Example sentences and trees came with M5.
- **Orthography.** Each language gets a romanization, drawn from `data/romanization.toml` (since changed: see "One romanization for the family, as built"). The record stores every lexeme's spelling and, where allophony changes it, its phonetic form (`renderings`), so the publisher and viewer never apply rules themselves.
- **Allophony** is drawn from a catalogue of common processes (`data/allophony.toml`). A rule is kept only if it affects enough words to be visible.
- **Record encoding.** Segments, words, morphs and rules are serialized as IPA strings and rule notation (`ˈka˥.tu˩`, `[+nasal -syllabic] > [place=@next] / _ [-sonorant]`), not as feature bundles. They parse back losslessly, and the record stays readable in a diff. The code's names for the feature types are `FeatureSpec` and `NaturalClass`. A segment's romanization lives in the language's orthography, not in the segment.
- **Random helpers.** The engine uses `rand_chacha` (ChaCha12) streams but its own samplers (bounded integers, weighted choice, shuffling, sampling without replacement, Zipf, triangular), not `rand`'s distributions, so a `rand` upgrade cannot change any output. Stream ids are FNV-1a hashes of the subsystem name.
- **Command lines.** The engine crate also has a small binary: `conlang-engine generate --seed N [--out FILE]` and `conlang-engine schema`. The publisher runs as `conlang-publisher --record FILE [--out DIR] [--pdf]`.
- **Publisher.** Templates are compiled into the binary. Output is LaTeX-escaped by default through a custom minijinja formatter, and templates mark trusted markup explicitly. Prose variants are picked by `variant(key, n)` from a stream named by the seed and the key, and differ from the last pick of the same kind of sentence (see *M16 as built, second part*). Adding a variant to one kind of sentence never reshuffles another kind. The skeleton pamphlet has front matter (abbreviations and conventions), the proto-language chapter and a colophon. Oral vowels are also drawn on the IPA vowel trapezoid (TikZ, integer coordinates computed in the view model). The introduction came with M3, and the fictional apparatus and the bibliography with M16. Golden `.tex` files live in `golden/tex/`.
- **TeX engine: Tectonic first.** `--pdf` builds with [Tectonic](https://tectonic-typesetting.github.io/), a single self-contained executable, packaged with Rust and built on XeTeX, that fetches only the LaTeX packages it needs and caches them. It falls back to LuaLaTeX when Tectonic is not installed. The templates use only `fontspec`-level features, so both engines build them. Charis SIL, which ships with both, is loaded by file name. All ten golden pamphlets compile with no errors, overfull boxes or missing glyphs. Biber is not bundled with Tectonic, so the bibliography (M16) does without it. The publisher's tests check the `.tex` only structurally (balanced braces and environments), so that `cargo test` needs no TeX install.
- **Viewer.** `viewer/index.html` is a single static page. It shows inventories as lists rather than charts, because the record holds IPA strings rather than features, and the viewer contains no engine logic.
- **Vowel space.** The engine gives each oral vowel quality a mean place on the IPA trapezoid (height and backness in thousandths), F1 and F2 in Hz, and the token spread of each (`vowel_space` in the record). Places start at the cardinal positions and repel one another, after dispersion theory (Liljencrants and Lindblom 1972), so the /e/ of a five-vowel system settles lower than cardinal [e]. Seeded jitter follows. Everything is integer arithmetic, and the tunables are in `data/phonology.toml` `[vowel_space]`. The pamphlet draws each vowel's dot at its mean, with dashed boundaries between the Voronoi cells of the means, clipped to the trapezoid. The vowels of a rounding pair share one dot, at the mean of the two. With equal spread these are the best classification boundaries, and they are always convex. A rounding pair shares one region, since the chart has no rounding axis. The formant table waits for attested languages: nobody can record a proto-language.
- **Vowel allophones.** For each allophonic rule, the engine traces vowel-quality changes back to the original phoneme and records each allophone with a place: the phoneme's mean, moved as far as the rule moves the cardinal vowels (`vowel_allophones`). The publisher draws a small chart for each rule that moves a vowel, laid out like those of the vowel shifts (see "M2 as built"), so it shows which vowels move but not the measured places. Rules that change only nasality or length draw nothing. `data/allophony.toml` gained four vowel processes, each forbidden where its output would merge with an existing phoneme.

### M2 as built

The engine now evolves the proto-language into one daughter (node id `a`) by sound change alone. Where the code departs from the plan above, or settles something it left open:

- **One daughter, dated.** The proto-language is 1,500–3,500 years old (rounded to a century) and the daughter is modern. The branch is cut into 500-year epochs, and each epoch draws one to three laws. The tunables are in `data/sound_changes.toml` `[timing]`. Without a world seed, every change is triggered internally.
- **The catalogue.** About 45 attested laws in `data/sound_changes.toml`, each with a kind (lenition, palatalization, loss and so on), its rules, a weight and `requires`/`forbids` patterns checked against the current phonemes. A chain shift is a law whose rules apply in drag-chain order, so no step merges into a sound that has yet to move. A law is drawn only if it changes at least four words, and no law applies twice on a branch. Laws are drawn one at a time, so eligibility is checked against the phonemes as they stand after the previous law, not once per epoch.
- **Rule notation.** Classes may say `±stress` (the vowel's syllable is or is not stressed); a law that mentions stress applies only to languages with stress. Each end of a string is a word edge or open: an affix evolving on its own has an open edge on its stem side, which nothing matches, not even `#`. `σ` is the edge of a syllable, with clusters divided by the onsets the branch's parent allows. Only losses may use it, which the catalogue's validation checks: a change that leaves allophones becomes a rule of the daughter, which may divide its clusters differently.
- **Losses run from left to right.** Each deletion sees what the ones before it left, so syncope takes every other vowel, as in Old Irish, and not a whole run of them. All other changes are simultaneous. Three laws keep the words they make pronounceable by their own conditions, with no repair step afterwards: apocope spares the vowel after a cluster that could not end a word (Old French *pedre* beside *pont*), syncope needs a single consonant on each side, and cluster simplification takes only a consonant that closes a syllable, never part of an onset.
- **Forms carry their prosody.** Laws apply to strings of segments that carry stress, tone and morpheme membership through every change. Stress stays on its historical vowel; when that vowel is lost, the word is stressed by the daughter's rule. A law never removes a word's last vowel (a minimal-word constraint).
- **Laws act on pronunciation.** A branch begins with the parent's allophones in its forms: each of the parent's allophonic rules whose new sounds map back to one source each is applied first, and the laws then act on what speakers said. There are no phonologization laws. An allophone becomes a phoneme when a law makes it unpredictable, as below.
- **Allophones and phonemes.** A sound law describes the regular outcome of change that spreads through speakers' pronunciations; it does not decide phonemic status. That is settled as an analyst would settle it (`engine/src/history/split.rs`). A change that made new sounds in some surroundings while the old sound survived elsewhere (u > y before i) is a split, and its new sounds are tracked through the later stages. They stay allophones while they are predictable: mapping them back to their sources and running the change again gives exactly the forms there are. They become phonemes when a later law makes them unpredictable, by removing or altering their conditioning, making new sources in those surroundings, or changing every remaining source. Hock (1991, ch. 4) and Campbell (2013, ch. 2) describe this as secondary split. The log records each split's sounds and outcome: allophonic, phonemic after law *n*, or lost when a later law changed the sounds again before that; `history.inherited` does the same for the parent's rules, judged by the words that survive the branch. A split that made phonemes also lists the sounds the daughter no longer has, with the law that removed each (`lost`). Sounds still allophonic are mapped back in the daughter's forms, and the changes that made them become its allophonic rules, in order: the parent's first, then the laws', under the law's name. Allophonic rules are stress-aware, since some began as laws conditioned on stress. A change whose new sound could come from several sources (every final vowel reduced to ə) is a neutralization. Nothing in a word says which sound the ə stands for, so it is a phoneme with a restricted distribution, as English and Russian reduced vowels are usually treated. A change to a sound that already existed is a partial merger. The basic allophone is always the historical source. Where a conditioned change reaches most of a sound's occurrences, an analyst might choose the other variant as basic; the catalogue's conditioned laws reach about a third at most, so this does not arise yet.
- **Rebuilding the phonology.** After the last law and the phonemic analysis, the inventory is the set of segments that occur, and the phonotactics are rebuilt from the forms: the clusters and codas that occur, and the WALS complexity and coda class they amount to. Forms are not repaired back into the parent's syllable shapes. The daughter's stress rule is the parent's if it still predicts every stressed word, else the first fixed rule that does, else lexical. A word whose stressed vowel the laws removed is stressed again by that rule before the phonemic analysis, since stress may be what makes a sound predictable; the log keeps the rule (`history.restressed_by`). Particles stay unstressed. The parent's allophonic rules that were not in the starting forms (those whose sounds cannot be mapped back, such as neutralizing rules) are inherited when they are still allowed by the inventory and still change enough words. The romanization is shared by the whole family.
- **Morphology.** Laws apply to whole inflected words, so sound change can create allomorphy across morpheme boundaries. An affix's new form is its most frequent realization in the paradigms, and a paradigm cell's morphemes are read off its evolved word. Grammatical and lexical change (grammaticalization, analogy, replacement, borrowing) were not modelled in M2: the daughter keeps every lexeme, as `inherited`, under the parent's lexeme id.
- **The change log.** The design's `ChangeEvent` is, for now, a `SoundChange` in the daughter node's `history`: name, kind, rules, epoch and date, trigger, and every changed lexeme with its form just before and after (syllabified loosely against the parent's clusters). `history.interactions` records, for each pair of laws, the lexemes showing that the earlier one feeds or bleeds the later one, or that the later one would have fed or bled the earlier had they applied in the other order (Kiparsky 1968). Replaying the log on the parent (starting from its allophones, and mapping back the sounds still allophonic at the end) reproduces the daughter's lexicon exactly. A test checks this for 60 seeds, and another checks that no recorded allophone is in a daughter's inventory.
- **Vowel shifts.** `history.vowel_shifts` records, for each quality change a law made to a parent vowel, the law, the quality reached, and how many of the vowel's occurrences the law changed out of how many it could have. The quality reached is placed at the daughter's measured position for it, where the daughter has it. The pamphlet does not draw these: crediting each change to the parent's vowel makes one jump of two steps (o > u > y looks like o > y), and all laws on one chart were a tangle. Instead `publisher/src/vowel_chart.rs` reads each law's own steps from the log and draws a small chart for each law, two to a row, under its number and name. Vowels stand at their cardinal places, not the measured ones, and a rounding pair has two places side by side, so that an arrow from [u] to [y] does not seem to point at [i]. Arrows run from symbol to symbol and bend round any symbol in the way; vowels the law left alone are grey. Changes that are still allophonic are left out, as the daughter's own charts show them. An arrow is solid if the law has no conditions and dashed if it applies in some surroundings only.
- **The pamphlet.** After the proto-language's chapter, a *Historical phonology* chapter has one section per daughter. Each section gives a chronology table (law, period, words affected), the numbered laws in the rule notation with an example and, for a split, what became of its new sounds, the vowel-shift chart, and sample derivations that mark each step with its law's number and asterisk every unattested stage. The last step is the daughter's own form, in brackets where a sound is still an allophone; a word the daughter has lost has only starred forms. Each daughter then has its own chapter. It opens with *Origins* (phonemes lost and gained, changes to stress and syllable structure, and a table of affixes reshaped by sound change), then follows the proto-language's chapter layout. Its vowel chart is drawn "as measured" with a formant table, and its lexicon gives each word's etymon.
- **The order is told, and since M16 also argued.** The pamphlet presents the laws in the order they applied, as fact, like the rest of the family. The interactions in the record (feeding, bleeding and so on) then show how much of that order the words themselves prove, and where they prove nothing (see "M16 as built, first part").
- **Not yet.** Metathesis, tonogenesis and compensatory lengthening are not in the catalogue (they came with M10). The record's schema version is now 1.

### M3 as built

The engine now grows a whole family tree, replaces words as well as sounds, and compares the attested languages. Where the code departs from the plan above, or settles something it left open:

- **The tree is drawn, not motivated.** `engine/src/tree.rs` draws the tree from `data/family.toml`. The proto-language is 3,000–4,500 years old. The family ends with four to seven living languages (a triangular draw peaking at five), no deeper than two or three splits below the proto-language (three or four generations). Languages split into two daughters, sometimes three; when every leaf is as deep as allowed, an existing split gains a daughter instead. Each ancestor splits at an even share of the time left along its lineage, moved by up to 15%, and no branch is shorter than 500 years. Zero to two extinct languages are then added as side branches off ancestors, each ending at the date of the texts it is known from, no later than 500 BP. Node ids are paths of letters (`a`, `ab`), and each node records its date (`date_bp`).
- **Every edge runs the M2 engine.** `history::evolve` takes the branch's dates and runs its epochs from the parent's date to the daughter's, so an internal node is a dated ancestor (a reconstructed intermediate proto-language) and its daughters evolve from it. A law applies at most once along a lineage, so each stage of a language's history has changes of its own; sister branches may share a law, as parallel developments do. A check run while building M3 confirmed that with M2's dates and no lexical change, the new code reproduces every M2 golden daughter exactly.
- **Names are distinct.** Every language is still named by its own word for 'person', but parents are named before daughters, and a name must differ from every name already taken by at least three letters (**since changed:** accents no longer count, see the editorial revision). Otherwise the next concept in `[naming]` is tried ('man', 'we', 'earth' and so on). Cognate self-names like *Piémpun* and *Piémpyn* are too alike to read.
- **Lexical replacement.** Each epoch, each concept's word is replaced with a chance set by the concept's stability class (`data/lexical_change.toml`) and the epoch's length, since a branch's last epoch may be cut short. The rates average a 19% loss per millennium over the Swadesh list, as in glottochronology, from 4% for the most stable class to 40% for the least. A successor is either a new word of unknown origin or, when a colexification partner has a word of its own, that word extended to the concept too (as a word for 'tree' comes to mean 'wood'). The words of the sample paradigms and the colour terms (which follow the Berlin–Kay stage) are never replaced. A lexeme that loses its last concept is lost. Derivation and borrowing wait for later milestones.
- **New words are regular.** A new word is generated in the parent's phonology at the start of the branch and goes through every sound law of the branch with the inherited words, as if it had been in marginal use until it displaced the old word in its epoch. The log (`history.lexical_changes`) records each change's concept, epoch, old and new lexeme, and for a new word its starting form, so replaying a branch reproduces new words too. Sound laws are drawn, and their examples logged, by the words in use in their epoch. The phonological analysis after the laws uses only the words that survive.
- **Lexeme ids are unique across the family.** New words count on from the proto-language's ids in tree order. A word keeps its id down the tree, so two words are cognate exactly when their ids match.
- **Analysis.** The record's `analysis` compares the attested languages: the leaves, living or extinct. *Cognate sets* are lexemes held by two or more of them, each with the node it goes back to (the proto-language, or the ancestor where it entered as a new word). *Correspondences* give, for each proto-language segment, its reflexes in each attested language's inherited words, with counts and examples. They come from an exact record of which segment each segment descends from, kept through every branch and composed down each lineage, not from aligning forms after the fact. *Retention* counts the Swadesh concepts each language still expresses with the proto-language's word, and *shared* counts the cognates each pair of languages shares in the Swadesh list. With no reconstruction yet, nothing is hidden: the loss filter waits for the reconstruction view.
- **Allophones of allophones.** On longer branches a law can split a sound that is itself still an allophone, such as [yː] from [y] from /u/. The daughter's allophonic rules derive it in order, and the invariant is that each allophone maps back to a phoneme through the later changes, not that its immediate source is a phoneme.
- **The grammar states only what it has forms for.** Case and agreement decide the recorded alignment: case shows the alignment it was drawn for, agreement alone is with the subject and so accusative, and a language with neither is `neutral` (WALS 98A). A question particle has a form (`syntax.question_particle`), and "interrogative verb morphology" is a category of the verb with an affix; both go through the sound laws, and a language with no other affix uses a particle. A negative particle is the word for 'not', which is then never replaced. Where verbs tell an inclusive from an exclusive 'we', the lexicon has both pronouns. The pamphlet's sentences on case and on dropped pronouns are checked against the sample paradigms, and name the persons whose forms have fallen together.
- The record's schema version is now 4 (3 added each inherited rule's notation, `lost` and `restressed_by`; 4 added `question_particle`, the `interrogative` category and `neutral` alignment). A family record is 1.4–2.7 MB.
- **The pamphlet follows the tree.** A new *Introduction* chapter tells the family's history in prose (each split and its date) and shows the family tree as a circle: the proto-language at the centre, time running outwards to the present on the outer circle, dashed rings at each millennium, and each language that split drawn as an arc at its date joining the radial lines to its daughters. Extinct languages end inside the circle at the date of their texts, marked †. An ancestor is placed between the leaves of two neighbouring daughters, where no line runs further out, so its name covers nothing; the dates of the rings have a gap of their own at the bottom. The figure is TikZ in integer polar coordinates (tenths of a degree, tenths of a millimetre), so TikZ does the trigonometry and no floating-point result in the publisher depends on the platform. A table lists every language with its status, date and parent. *Historical phonology* has one section per branch, in tree order, and every language below the proto-language gets a chapter, parents before daughters.
- **Ancestors are proto-languages.** An ancestor of a branch is printed with the prefix "Proto-", like the root, or "Old" if there are inscriptions in it (see "Editorial revision, third round, as built"), and is described in the hedged terms of reconstruction. Only living languages get a measured vowel chart and formant table: nobody recorded an extinct language either.
- **Vocabulary.** Each language's *Origins* section gains a *Vocabulary* subsection: how many words were replaced, by new words or by extension, how many of the parent's words went out of use, how much of the Swadesh list it keeps, and a table of the core-vocabulary replacements with their dates. The lexicon marks new words as *new*, and gives the parent's meaning where a word's meaning has shifted.
- **Comparative appendix.** The appendix sets the attested languages side by side: a table of shared core vocabulary (percentages between each pair, and each language's retention from the proto-language), the reflexes of every proto-language phoneme in each language (commonest first; rare ones in parentheses), the cognate sets going back to the proto-language, and the words that entered an ancestor of a branch and survive in several of its daughters (the shared innovations that are the evidence for a branch), in one table per branch with columns for that branch's languages only. The reflex table and the proto-language's cognate sets are set in landscape, and a branch's table too when it has more than three languages. In table cells a transcription may break after a syllable boundary, so long forms wrap instead of running into the next column. The parallel text came with M5.
- **Long tables use `longtable`.** tabularray measures every row of a long table several times, and a family pamphlet has hundreds of long tables (the lexicons alone are about 30 per language), which took a build past half an hour. Lexicons, chronologies, derivations and the appendix now use `longtable` with `booktabs` rules; small floating tables stay in tabularray.
- **Viewer.** A *Family* page draws the same circular tree in SVG, whose languages open their pages, with the comparative tables below it. Each language has a *History* tab with its sound laws (each with every word it changed) and its replaced words. The tree navigation shows each language's date and marks extinct ones.

## Decisions and open questions

- [x] **Engine language.** Rattle, Haskell or something else?

  **Decided:** Rust for the engine. Rattle is set aside, so there is no M0 spike.
- [x] **Reconstruction depth.** Should the "author" only present the true proto-language, or run a real comparative reconstruction and discuss where it differs from the truth?

  **Decided:** the objective view comes first: the proto-language as generated, then the descendants in historical order, with no reconstruction. A reconstruction view may come later. **Since changed:** the book goes from the living languages back to the proto-language. The forms it gives are still the true ones.
- [x] **Concept list source.** A curated list of about 1,000 concepts (simpler), or WordNet, with hypernyms filling gaps (as the README proposes)?

  **Decided:** a curated list of about 1,000 concepts for now, behind a pluggable concept source so WordNet can be added later.
- [x] **Pamphlet size.** How many descendants and generations by default?

  **Decided:** 3–4 generations, loosely Bronze Age, Iron Age, medieval and modern, ending in about 5 living languages, with some branches dying out along the way.
- [x] **Licensing of output.** What licence do generated pamphlets and fonts carry?

  **Decided:** generated pamphlets and fonts are released under CC0, a public-domain dedication. Purely generated output is probably not copyrightable anyway; CC0 removes any doubt.
- [x] **The LLM pass.** Which model, and what budget per pamphlet?

  **Decided:** model-agnostic. The user's config holds the provider, model, API key and a spending cap.

**Second round**

- [x] **Publisher language.** With the engine in Rust, should the publisher stay in Python (Jinja2, fontTools) or move to Rust too (minijinja, the fontations crates), so there is one toolchain?

  **Decided:** Rust for the publisher too, so engine and publisher share one Cargo workspace.
- [x] **Viewer form.** A static web page that loads the record JSON, or a desktop app?

  **Decided:** a static web page that loads the record JSON.
