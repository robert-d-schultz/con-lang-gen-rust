Catalogues, concept lists and grammatical categories, as TOML. The engine
reads them at run time (`--data DIR` overrides the folder), so tuning needs
no recompiling. Their fingerprint goes into every family record.

| File | What |
| --- | --- |
| `phonology.toml` | Inventory weights by series and place, vowel systems, syllable complexity, clusters, prosody, word length, segment frequencies |
| `allophony.toml` | Catalogue of allophonic rules, with conditions |
| `concepts.toml` | The concept list: Swadesh 207 and about 400 more, with field, stability, frequency and usual ways to build a word for them |
| `colexification.toml` | Colexification pairs and Berlin–Kay colour stages |
| `grammar.toml` | Morphological types, grammatical categories and their value systems, syntax parameters, gloss abbreviations |
| `functions.toml` | How often articles, words of possibility and necessity, and classifiers have each use |
| `numerals.toml` | Kinds of counting system, which numbers have a word, and how the rest are put together |
| `word_formation.toml` | The affixes that make words out of words, what they grow out of, and how fast they come and go |
| `sound_changes.toml` | Catalogue of sound laws, with conditions and weights, and the timing of epochs |
| `lexical_change.toml` | Rates of lexical replacement by concept stability, and where new words come from |
| `grammar_change.toml` | Rates of grammatical change, where rival word orders arise, and the clines from words to grammatical markers |
| `sentences.toml` | Example sentences and parallel texts, as meanings with English translations |
| `writing.toml` | Writing systems: when languages come to be written, kinds of script, hands and their strokes, and how scripts change |
| `family.toml` | The family tree's shape and dates, and how languages are named |
| `world.toml` | The map, the peoples and their societies, contact, and which words are borrowed |
| `scholarship.toml` | The invented author, scholars and works, disputes over subgrouping, and the costs of the reconstruction check |
| `romanization.toml` | The letters and marks a family's romanization is drawn from |
| `basic-english.toml` | The larger concept list from the Haskell `raw/meanings`, from which concepts were picked; not read |

Weights are commented with their typological sources where they have one (WALS
chapters, UPSID and so on). Probabilities are decimals and are converted once to
integer parts per million, so no float decides a discrete choice.
