# Writing

`engine/src/writing/`, `data/writing.toml`; the fonts are made in `publisher/src/font/`. Writing is simulated once the family and its sentences exist, all branches together in order of date, so that a script is borrowed as it was at the time. It changes nothing in the languages.

## Who writes, and with what

Languages come to be written from 1500 BCE on. Extinct ones always are, since they are known from their texts, and most living ones are. An ancestor may be, but only a few inscriptions are left. The proto-language never is.

A people inherits its parent's script, borrows one, mostly from a people in reach, or invents one. Half of the peoples of other families write.

The kinds are alphabets, abjads, abugidas and syllabaries, the last with or without signs for words. The kind suits the language: an abjad needs enough consonants and few vowels, a syllabary few enough syllables. An abjad may become an alphabet when it is borrowed, as with the Greeks.

## How signs are made

Signs come from the movements of a pen, so that a set looks like one script.

- A **component** (`component.rs`) is a list of movements on a grid: across, down, falling, hooked, bowed, round, a dot. It is grown from one to three of 29 **motifs**, some plain (box, cross, comb), some odd (ring, spiral, loop). Every script draws its own share of odd shapes and its own likings, so two scripts of one tool still differ.
- The **hand** (`hand.rs`) draws components with the corners, curves and rise of its tool: knife, wedge-shaped reed, broad pen, brush or stylus.
- **Told apart** (`likeness.rs`): signs are compared by where their strokes run and which way, and by their movements. One too like another first gets a dot or a stroke, as a writer would do it, and only then is another drawn.
- **Legible** (`ink.rs`): the strokes are swept with the pen's width, and a shape with filled loops, gaps too narrow or blots is refused. This holds after changes too. A sign that can't be both clear and unlike the others is rather unlike them.
- **Signs for words** (`compound.rs`) are drawn whole, or put together from a part for the field of meaning and often one for the sound the word had when the sign was made. They are called by the first word of the gloss in capitals, or by the whole gloss where two would be called the same (FATHER'S.BROTHER).
- **Joined letters** (`joining.rs`): alphabets and abjads written in ink may be cursive. A letter with no stroke to be reached on one side is not joined there, like Arabic *alif*.

A sign that happens to look like a Latin letter is no fault.

## Spelling

A word is spelled as it was said when the language was first written or its spelling last reformed. Silent letters, homophones spelled apart and letters with several values all follow from the laws since. In sentences the stem keeps its dictionary spelling, and endings are spelled by sound. A word that came into the language after the date that the spelling follows is spelled as it sounded when it came (`Written.since_bp`), and is no evidence of the older sounds. The values of a letter (`Spelling.values`) are counted over all its uses, those with a mark on it among them, whose value is the sound without what the mark shows.

When a script is fitted to a language, by borrowing or reform, idle letters go to new sounds. A sound that none can serve gets a new letter or a digraph; no two sounds share a digraph. What is given up is in the log as what it was: a letter (`Dropped`), a pair of letters, each of which stays (`PairDropped`), or a mark that stands on nothing any more (`MarkDropped`). The short vowels of an abjad have marks, which the dictionary prints and ordinary text leaves out.

A word borrowed between two languages whose scripts are related may keep the lender's spelling (`Written.foreign`).

## Use

`usage.rs`: the direction, what divides words and sentences, silent determinatives and ligatures. `names.rs`: letters are named by words that begin with their sounds. Those words go through the laws, so names go out of step. Letters may be called by their sounds instead, with a vowel to say a consonant by. Where the language has merged the sounds of two letters, the second gets another vowel, or a consonant to close it, as *te* and *tā* are two letters of Persian: no two have one name. New letters come last in the order.

`numbers.rs`: numbers are added up, written with letters in their order, or written by place with a sign for nothing. The base follows the language's own numerals.

`inscription.rs`: each extinct written language has an inscription, two or three sentences of the parallel text with gaps, at most 35 percent of the signs. What it stands on suits the tool: clay is for the reed alone.

## Change

Signs are redrawn one at a time, and now and then the whole hand changes. Strokes are left out and joined more often where ink runs fast, most of all in a cursive hand. From about 500 BCE leaf, hide and paper drive out clay, wood and stone: scripts that are cut or pressed go over to a pen or brush, new ones are made for ink, and none takes up the knife again (`ink` and `ink_since_bp`). Every change is in the script's log with its date. `steps.rs` reads the shapes a sign went through out of the logs.

## Fonts

One TrueType font per written language, not per script, since each language draws the signs its own way.

- The pen is swept along the strokes of the record; each stretch is a contour of its own, and they overlap. Only arithmetic and square roots are used, and the dates in the file are fixed, so a font is the same everywhere.
- The features are compiled with `fea-rs`: `mark` and `mkmk` place marks, `liga` makes ligatures, `calt` and `rclt` give shapes by place in the word and join letters, and `hist` has the older shapes.
- Signs are in the Private Use Area from U+E000, and in plane 15 when that is full. The steps shown in figures start at U+100000.
- Such characters have no direction, so the publisher sets words that run to the left in reverse, each sign followed by its marks.
