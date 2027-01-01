# Sound change

`engine/src/history/`, `data/sound_changes.toml`.

## Laws

A law is one or more rules `A > B / X _ Y`, applied in order. The catalogue has about 120, each with a kind, a weight, the phonemes it requires and those it forbids. The head of the data file explains the notation.

- A law is drawn only if it changes at least four words. Laws are drawn one at a time, so each is checked against the language that the last one left.
- A chain shift lists its steps so that no step merges into a sound that has yet to move.
- Rules act on all places of a word at once, but losses run from left to right, each seeing the last. Syncope therefore takes every other vowel, as in Old Irish.
- A rule with `…` between a sound and its surroundings acts at a distance. It passes over whatever it neither changes nor asks for, and goes from sound to sound, each seeing what became of the last.
- A stressed vowel that is lost, as in hiatus, leaves its stress to the nearest vowel left, and the next rule finds it there. So no word is without stress between two laws. The losses at the end of a word spare stressed vowels.
- Like consonants that a rule brings together inside a morpheme become one: a long one between vowels if the parent has long consonants, and otherwise a short one, since no language contrasts [tː] with [t.t] there (Hayes 1986; Schein and Steriade 1986). The two of a compound, or of a stem and its affix, stay two.
- A law never takes a word's last vowel. Laws that would leave unpronounceable words prevent it by their own conditions, not by a repair afterwards.
- Laws act on whole inflected words, so they make irregular paradigms across the boundaries of morphemes.
- In metathesis a sound takes over the morpheme of the place it moves to, so that an affix stays an affix.

**Losses that leave a trace.** Compensatory lengthening, tonogenesis and umlaut need no mechanism of their own. The law first marks the neighbour and then loses the sound beside the mark. A law that makes tones gives every syllable one and removes the condition in the same step, so no tones are left that could be predicted from the consonants.

**Believable inventories.** `keep` lists the classes that nearly every language has, such as a voiceless coronal stop or /i/. A law that would empty one is drawn again, unless it is marked `drastic`, like Hawaiian *t* > *k*. `partners` pairs sounds that seldom occur alone, such as /ɣ/ with /x/; a law that parts them only passes sometimes.

**Pressure.** A crowded system resists what would crowd it more. `[[pressures]]` sets how many vowels, how many consonants and how many words with hard clusters cost nothing. A law that goes beyond is often drawn again, and one that `eases` the load is likelier the higher it is. Some sounds weigh by themselves, however few sounds there are beside them: front rounded vowels, back unrounded ones, dental fricatives, [f], and [ɸ], above all beside [f]. So does a first syllable that is more than a consonant and a vowel, or else no language would keep to such syllables. Laws that make them are mostly turned away, and laws that undo them, by unrounding, fronting, stopping or a merger with [f] or [h], soon follow. A law that would end vowel harmony mostly fails too. Without this, living languages had far bigger inventories and more complex syllables than the languages of the world.

**Harmony that arises.** A language without harmony, but with the vowels for it, may come to have it at the end of a branch (`harmony_arises`). The laws with `harmony` in the catalogue do it: the first vowel of a word that belongs to a set pulls the others over to its own. Affixes, before the stem as after it, then go with the stem and get a shape for each set (the event `harmony_arose`). It is the last thing on a branch, so that nothing has to follow it there, and it happens only if every word, paradigm and affix can obey. If allophones that go back to their phonemes undo that, the branch is run again without it.

## Phoneme or allophone

`split.rs`. The laws act on pronunciation, the parent's allophones included. Whether a new sound is a phoneme is settled as an analyst would settle it:

- It is an **allophone** as long as it can be predicted: mapped back to its source and run through the change again, it gives exactly the forms there are. The change is then a rule of the daughter.
- It becomes a **phoneme** when a later law removes its condition or makes new sources in the same surroundings. This is secondary split (Hock 1991, ch. 4; Campbell 2013, ch. 2). The log says which law did it.
- Each source is judged by itself: when [d͡z] of /d/ has lost its condition, [t͡s] of /t/ may be as predictable as ever. The daughter then keeps the law as a rule for /t/ alone.
- A rule that lives on takes in the sounds that came up after it. Where vowels are nasal after a nasal and the stressed ones then became long, [ãː] came from [ã], but it is an allophone of /aː/ by the same rule. Where nasal vowels contrast elsewhere in the language, the rule is dead and [ãː] is a phoneme, even if it only stands beside nasals.
- The words at the end of the branch decide. A sound that one law made unpredictable is an allophone again if another brings the order back.
- If a new sound could come from several sources, as when every final vowel becomes ə, it is a phoneme with a restricted distribution.

There are therefore no laws of phonologization. The basic variant is always the historical one.

## Order

`interactions.rs` records for each pair of laws the words that show feeding or bleeding, or that would have shown it in the other order (Kiparsky 1968). The book argues the order from these words. It also names the runs of laws where nothing decides, in which the order given is only the engine's.

`causes.rs` keeps track of which rule changed each sound of each word. The conditions in the tables of correspondences come from it. It is not in the record.

## Changes that are no laws

- **Sporadic changes** (`sporadic.rs`): dissimilation, the exchange of two liquids, haplology and anaptyxis strike single words after an epoch's laws. They are the honest exceptions in a table of correspondences. They have a list of their own, and such a word is no evidence for the order of laws or for phonemes. A word with a sample paradigm is never struck, except by anaptyxis: where only a few words have a hard cluster (more than stop and liquid), nearly all of them get a vowel into it.
- **Stress** may come to fall by another rule at the end of a branch, by the weight of syllables among others, so that a law conditioned by the old stress loses its reason, as with Verner's law. What a syllable weighs is known only when the daughter's phonemes are. If some words turn out not to follow the rule by weight, the branch is run again without it.
- **Clusters in inflection.** In a language without hard clusters in its lexicon, inflected words get a vowel wherever an affix would make one, as in *buses*. This follows from the forms and is not logged.
- **Levelled stress.** Where laws have left some words out of line with a stress rule that most still follow, these are mostly brought back to it. The log says how many.
- **Rhythm and tone rules** are lost, move, arise or freeze once per branch, without an epoch (`prosody_changes`).
