# Phonology

`engine/src/phonology/`, `data/phonology.toml`, `data/allophony.toml`. Segments are bundles of features, and every rule works on features, never on symbols.

## Sounds and syllables

- An inventory grows from a core by adding contrasts with weights from surveys. A series is adopted at most places of articulation, not at one.
- After the words and affixes exist, the inventory is cut to the segments that occur (`proto.rs`). That each segment occurs, and each that occurs is listed, holds by construction.
- Syllable shapes follow WALS 12A, with a scale of sonority for clusters. Words get their shapes by a Zipf law, so frequent ones are short.
- A tenth of the proto-languages have geminates, only between vowels. They close the syllable before them. No root has two like consonants in a row beside them.
- Between vowels the second syllable takes the longest onset the language has, and an obstruent or nasal with a liquid or glide (but not /tl/) even if no word begins so, rather than leave a cluster in the coda (`coda_share`).
- Clusters that a language doesn't allow are repaired by a vowel or a lost consonant. This is done to made and borrowed words, not after sound laws: a daughter's phonotactics are read off its forms.

## Stress and tone

- Stress is by rule (fixed or weight-sensitive) or lexical. A language mostly has stress or tone, seldom both.
- Secondary stress is a rhythm counted from the main stress or a word edge. It is predictable, so only phonetic forms show it. In rules `+stress` is any stress and `+main` the main one.
- Tone rules (`tone.rs`) are written like `low > high / high _`; all syllables change at once.

## Vowel harmony

`harmony.rs`. Harmony is not a rewrite rule. It is two sets of vowels, a list of pairs and a default, because it says which roots there can be as much as how affixes change, and because a branch must be able to tell whether it still has it.

A daughter's vowel belongs to a set if every instance of it goes back to that set. Harmony lives on only if every root, paradigm and affix shows it. Otherwise it is logged as lost, and its affixes keep two frozen shapes until analogy levels them. How a language comes to have harmony is told under [sound change](sound-change.md).

## Allophones

`allophony.rs`. A proto-language has up to five rules from a catalogue of 37. A rule is kept only if it changes enough words to be seen. A daughter's rules are those of the parent that still hold and the laws whose results are still predictable; see [sound change](sound-change.md).

## Found, not drawn

- **Statistics** (`statistics.rs`): how often each phoneme occurs, where it never stands, and a minimal pair for each kind of contrast. A near-minimal pair, marked ≈, is given only if there is no exact one.
- **Alternations** (`alternation.rs`): what happens where morphemes meet, found by comparing inflected words with their parts. An example is always a word the language has or would form.

## The vowel chart

`vowel_space.rs` gives each vowel a mean place on the IPA trapezoid, formants and a spread, as if measured. The places start at the cardinal positions and repel one another, after dispersion theory (Liljencrants and Lindblom 1972), so the /e/ of a five-vowel system lies lower than cardinal [e]. All of it is integer arithmetic.

The book prints measured charts and formants only for living languages, since nobody recorded the others. The charts for allophones and sound laws use the cardinal places: they show which vowels move, not by how much.
