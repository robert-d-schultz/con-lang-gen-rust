# Reviewing the books

The tests see that a book agrees with its record. They don't see that it reads badly, or that a colleague would not believe it. For that somebody has to read it, as a referee reads a manuscript. Five such readings have been done, and most of the checks below come from what they found.

## How

1. **Build two or three books,** seed 42 and others that nobody has looked at. Read at least one chapter of each kind closely: a living language, a written one, an ancestor, the comparison.
2. **Take a side.** An *editor* asks whether the text is clear, needed and said once. A *linguist* asks whether the languages can be believed and whether the conventions of the field are kept. They find different things.
3. **Count before you blame.** One book shows that something happened, not that it is a habit. Count it over the living and extinct languages of seeds 1–40, and compare the result with the world: a rare thing is welcome at its true frequency.
4. **Find the cause.** A sentence that is wrong once mostly comes from a template or a weight that is wrong everywhere.
5. **Fix it, count again,** and note the figures below. Whatever is left goes in [ISSUES.md](ISSUES.md), or in [IDEAS.md](IDEAS.md) if it is something not built yet. If the finding is a rule, add it to the checks, and to the tests if a program can check it.

## Checks

### Is it true?

- Text and tables agree: if there are eleven vowels, the tables show eleven.
- A list has only what its heading says, and affixes are compared within one inflection class.
- The introduction and the chapters tell the same story.
- Nobody knows what they could not know: words without descendants, the name an unwritten people gave itself, how much of a reconstruction is "right".
- A translation says what the sentence says.
- What one section says, no other denies. If no word joins clauses, no chain of actions is "joined with *and*".
- No text is lost. An overfull `\vbox` of more than a line or two in the log means that a page ran off the paper.
- What was so and what is so are told apart: an ancestor's script *was* written with a brush, and a loan that was lost again is counted nowhere.

### Would a linguist believe it?

- No inventory lacks what nearly all languages have. No phoneme is one that hardly any has, such as /ɱ/.
- The unmarked value (singular, present, affirmative, the first case) seldom has the ending.
- Case stands outside definiteness. Combinations that hardly occur, such as VO with the relative clause first, stay rare.
- Restricted marking is restricted: "what" is neither definite nor animate.
- Replaced words have sources, most of all pronouns and question words.
- A change can go both ways, or what it leads to is made anew somewhere else. Something that only ever gets commoner, or only rarer, ends far from the world in a few thousand years. `survey` shows it: compare proto-languages with living ones.
- What English does by chance is not done everywhere: *burn* with and without an object, *be* for everything, two objects after *give*.
- The basic order is the one used most. A language does not give a pattern up and take it back within a thousand years.
- A word is of the part of speech of its meaning: "with" is no noun, though it was "friend" once.
- Sounds in loans become what a speaker would hear: an unknown rhotic a liquid, not a stop.
- Tools suit the date. Nobody presses clay today.
- No name is that of a real language.

### Are the conventions kept?

- Rules, abbreviations and the order of diacritics are those of the journals, not of the program.
- Labels have only values that the form has. Persons go 1, 2, 3. Affixes have hyphens and tones.
- Asterisks are on all forms of a reconstructed language or on none.
- The standard term is used where there is one: feeding, pro-drop, action noun.
- Every example is under the statement it shows.
- A law has the name that the textbooks give it, or one that says what it does, and shows only the rules that changed something.

### Can the reader follow?

- Languages are told apart by name, without their accents.
- A law says which sounds it changed, not only which features.
- What is described has an example, or a remark that there is none.

### Is it said once?

- No run of sentences in the same frame. Things of one kind are told together.
- Few sentences come back word for word in a book, captions aside. Count them with a script over `pamphlet.tex`, the forms and numbers blanked: reading one chapter doesn't show it.
- No table that repeats another with one addition, and few blank cells. A grid filled only along two edges is two lists.
- One example for one point.
- Every sentence says something about this family (see [the book](parts/book.md)).

Length is not a fault.

## Suspicions that did not hold

- *Pronouns replaced too fast.* One language replaced four in 2,000 years. Over 354 branches the most stable class loses 5% in a thousand years, as intended. It was chance.
- *Languages without a labial stop.* The 23 found belong to two families whose proto-languages lack /p/, as in Aleut and in WALS 5A.
- *Overt present and imperfective.* Both are common in the world.
- *Rules for a stress that the language lacks,* and *allophones that are phonemes as well.* Of 394 languages none has the first and one the second, a glide after /u/ in seed 15.

## Past readings

The first four were in December 2026. Counts are over seeds 1–40 unless it says otherwise.

**First, an editor.** Seeds 42 and 7. The order of the laws and the dating of loans were found convincing. The faults were false statements, languages with almost the same name, laws nobody could read, and repetition.

| | before | after |
| --- | --- | --- |
| families with languages hard to tell apart by name | 38 | 0 |
| replaced words of unknown origin | 66% | 57% |
| paradigm tables | 2,646 | 2,074 |
| blank cells in them | 60% | 33% |

**Second,** what the first had left over. Examples repeated from another chapter of the same book went from 48% to none, and replaced words of unknown origin from 57% to 40%. Sections on syncretism were added, and the accounts of migrations varied.

**Third, a linguist.** Seeds 42, 7, 101 and 2024. The histories were found better than the languages they end in, since nothing looked at the inventory that a dozen laws leave behind.

| of 394 languages | before | after |
| --- | --- | --- |
| /ɱ/ as a phoneme | 52 | 0 |
| no voiceless coronal stop | 22 | 4 |
| no back vowel | 14 | 0 |
| overt singular | 70 of 228 | 22 of 243 |
| overt first case, of nouns | 33 of 154 | 1 of 147 |
| definiteness outside case | 31 of 35 | 4 of 35 |
| VO with relative clause first | 28 | 3 |
| /ɣ/ without /x/ | 40 | 22 |
| a long vowel without the short one | 81 | 33 |

It also brought textbook notation for rules, the comparison of the grammars, kin charts, literal translations, and *Old X* for ancestors with inscriptions.

**Fourth, both at once.** Seeds 77, 512, 23 and 42, whole chapters in the PDF. What was still wrong was mostly in the seams: between a table and its page, a word and its meanings, a law and the few words it changed.

| | before | after |
| --- | --- | --- |
| rival orders used more than the basic one | 185 of 490 | 0 of 427 |
| words of living languages under a part of speech that they no longer are | 373 | 0 |
| living scripts cut with a knife or pressed in clay | 56 of 217 | 2 of 217 |
| books that lose text off a page (seeds 1–8) | 2 | 0 |
| lines more than 20 pt too long (seeds 1–8) | 25 | 0 |
| the sentence most often repeated in seeds 1–8, captions aside | 71 times | 24 times |

It also brought periods in place of single dates, chains of displacement told in one sentence, standard names for 16 laws, `Ø` for zero, the words that changed their part of speech ("the noun for *friend* is now the adposition for *with*"), and more phrasings for what each chapter says.

**Fifth, the whole program.** On 31 December 2026 the code, the data, the records and the books were reviewed together, which brought 83 findings; all were dealt with by 1 January 2027, in record versions 34 to 44. Most of what was wrong with the languages had drifted there: each step of a branch was believable, but nothing led back. Seeds 314 and 905 were read at the end. Counts are over the living languages of 300 families.

| | before | after |
| --- | --- | --- |
| front rounded vowels (7% in the world) | 44% | 9% |
| dental fricatives (8%) | 28% | 8% |
| [ɸ] beside [f] | 19% | 1% |
| numbers that sound alike | 6% | 0 |
| a verb *have* for possession | 51% | 24% |
| a word for *than* in comparisons | 34% | 13% |
| demonstrative after the noun, where the adjective is before it | 54% | 8% |
| numeral after the noun, where the adjective is before it | 56% | 11% |
| case in SVO languages, against SOV | 53%, 58% | 35%, 67% |
| agreeing verbs without tense, aspect or mood | 15% | 0 |
| gender without number | 13% | 0 |
| verbs that agree with the object, of those that agree | 0 | 60% |
| pronouns with gender, of languages with gender | 0 | 83% |

What still drifted was brought back in version 45. The first column is the proto-languages, the others the living ones before and after:

| | proto | before | after |
| --- | --- | --- | --- |
| syllables of one consonant and a vowel at most | 12% | 1% | 13% |
| [f] (44% in the world) | 49% | 65% | 46% |
| one verb for both *burn*s | 15% | 34% | 22% |
| a causative for such pairs | 43% | 28% | 48% |
| verbs that agree with the object, of those that agree | 71% | 60% | 69% |
| stress by weight | 9% | 4% | 7% |
| vowel harmony | 14% | 5% | 11% |
| isolating languages | 17% | 6% | 15% |

Plurals and tenses marked by a change of the stem alone had looked too rare, at 1% of living languages, but are not: WALS has a changed stem as the main mark of the plural in 6 languages of 1,066 (33A), and tense or aspect by tone in 13 of 1,131 (69A).

The review also brought the patterns for *give*, the copula, reflexives and reciprocals, *and*, *very* and *too*, pairs such as *burn* and *burn something*, possessors that must be named, the inclusive *we* and polite address, a past tense that can come back, a section on what the forms are used for, an English finder list, a gazetteer, and reflexes in the lexicon of the proto-language.
