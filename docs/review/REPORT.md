# Code review of con-lang-gen-rust at 583e68b, 31 December 2026

Counts are over seeds 1-100 unless stated. "Checked" says what the coordinator confirmed; where it is missing, the finding rests on the reviewer's own run.

## High

### SENTENCE-01: The book says the complementizer stands before its clause, but in verb-final languages every example has it after the clause

*Sentences and grammar, bug, certain*  
Where: `publisher/templates/syntax.tex:389`, `publisher/templates/syntax.tex:394`, `engine/src/sentence/build.rs:1087-1092`

build.rs puts the complementizer on the side of the verb (`!verb_final`), so in OV languages it closes the clause, which is the usual typology. Two of the phrasings in syntax.tex say 'before it' whatever the order. Statement and example, printed together, contradict each other.

Evidence: Seed 1 bb: 'chief DEF enemy DEF flee-PFV.3SG COMP say-PFV.3SG' (The chief said that the enemy fled) under a sentence saying that the complementizer stands before the clause.

How common: 55 of 100 books; 109 of the 231 languages whose text makes the claim, 105 of them with the contradicting example printed

Fix: Give the template the side (a `complementizer_last` key taken from the tree, as `conjunction_last` is) and say 'after it' there.

Checked: seen in record and book, seed 1 bb

### SENTENCE-02: Two verbs of one subject agree in different genders: the second always takes the gender of males (or humans)

*Sentences and grammar, bug, certain*  
Where: `engine/src/sentence/build.rs:375-389`, `engine/src/sentence/build.rs:1054-1057`, `engine/src/sentence/reference.rs:87`

`gender` gives every pronoun the gender of the group 'male', else 'human', although `same = true` in the data says that the pronoun stands for the subject of the clause before. The verb agrees with that made-up gender even where the pronoun is dropped. So a feminine, neuter or inanimate subject is right on the first verb and wrong on the second. In languages where the masculine has no ending, the mark simply vanishes. The book states that 'the verb has the gender of its subject'.

Evidence: Seed 9 proto, 'The woman returned and filled the pot': 'DEF-woman F-PST.3SG-PFV-return and PST.3SG-PFV-fill DEF-pot'. Seed 9 a, 'The hunter took the bow and killed the deer': N-…-take, then no N on 'kill'. In all 95 mismatches the noun's gender differs from that of the males/humans.

How common: Counted in coordination, chain and new_and_known: 95 sentences in 9 of the 100 families; 77 are printed. 69 of 1004 languages have gender on the verb, so nearly every one is hit. Texts not counted.

Fix: Pass the subject's gender on to a clause whose subject is `same` (as `Modified` does for a gap), and use the default only for a pronoun without antecedent.

Checked: seen in record, seed 9 proto

### SENTENCE-03: 'By a bare verb' is illustrated with a verb inflected for tense, person or polarity

*Sentences and grammar, bug, certain*  
Where: `engine/src/sentence/reword.rs:221-232`, `engine/src/sentence/build.rs:903-950`, `publisher/src/construction_view.rs:61`, `publisher/templates/syntax.tex:334-335`

For Pattern::BareVerb `dependent` only marks the subject unsaid and sets `bare`; no form is set, so `verb_spec` inflects the verb as a finite one, in the present even under a past main verb. The book says the complement of 'want', or purpose, is expressed 'by a bare verb'. The doc comment of the pattern says the same. `modality` uses the same path for auxiliaries wherever wanting is not by verbal noun. A related claim fails likewise: 'a command uses the plain verb' stands over verbs with 2SG or IPFV endings.

Evidence: Seed 3 ba: 'farmer want-3SG.AFF buy-3SG.AFF field' (The farmer wants to buy the field). Seed 2 proto: 'ACC-DEF-warrior PRS-heal DEF-healer PST-come' (The healer came to heal the warrior). Command, seed 7 proto: 'open-2SG door-ACC'.

How common: Wanting: 68 of the 267 languages that claim it, 23 books. Purpose: 40 of 183, 17 books. Command: 87 languages, 36 books.

Fix: Leave the affixes off (or use the unmarked value of each category without agreement) when `bare` is set by BareVerb; or call the pattern 'a second finite verb without a subject'. Word the command as 'a finite form without a subject' where it has endings.

Checked: seen in record, seed 3 ba

### MINER-RECORDS-01: Example sentences say the noun twice and lose the case particle when a language has a case particle before the noun and a pronoun case (or older case ending) with the same gloss

*Record audit, bug, certain*  
Where: `engine/src/sentence/build.rs:285`, `engine/src/sentence/build.rs:289-294`, `engine/src/sentence/build.rs:319-324`

`split` divides a cell among its words. It counts the particles that stand before the noun by looking up each morpheme's exponent by gloss: `morphology.exponents.iter().find(|e| e.gloss() == gloss)`. The first exponent with that gloss may be another one, e.g. the ACC suffix of `pronoun_case`, which is listed before the noun's ACC particle. Its placement is `suffix`, so `before` is 0 and the particle is taken for the inflected word. As that 'word' has only the stem as morpheme, it is then replaced by the citation form, and the real noun is glossed as the particle.

Evidence: Seed 7, b, 'The sailor filled the boat.': words `ˈɔj.ɲe.ni ˈɲe.te.nɔ.is ˈɔ.sɛ.sɛ.hu ˈɔ.sɛ.sɛ.hu`, glossed sailor fill-PFV-PST boat ACC. The ACC particle is `naːcu` (placement particle_before; the paradigm has correctly `naː.cu ˈɔ.ja`). Printed in books/seed-7/pamphlet.tex:20203-20204: `\gla {ọyńeni} {ńetenọis} {ọsẹsẹhu} {ọsẹsẹhu} //` over `{ɔsɛsɛhu} {naːcu}`. With an inflected noun the two only change places: 'three dogs' has `naː.cu` glossed dog-PL and `ˈhat.ɲɔ.ku` glossed ACC. Exponents of 7 b: pronoun_case ACC 'ja' suffix comes before case ACC 'naːcu' particle_before.

How common: 9 languages in 8 of 100 records (7 b, 7 bb, 12 b, 20 ad, 26 aab, 49 cb, 50 a, 71 bab, 75 bb), 181 sentences; in five of them nearly every sentence with an object

Fix: Look the exponent up with its host and category (the cell's spec), or let `Cell` carry the index of the main word instead of recomputing it from glosses. A check that a word whose only morph is a particle is never the form of another word in the cell would have caught it.

Checked: recounted: 174 sentences, 8 languages, 7 families (narrower test than the reviewer's)

### SOUNDCHANGE-01: Four laws delete stressed vowels, and the word then counts as unstressed until its branch ends, so its only vowel can be reduced as "unstressed"

*Sound change, linguistics, certain*  
Where: `data/sound_changes.toml (laws "loss of final high vowels", "loss of final i, with fronting", "loss of final i, with palatalization", "elision of vowels in hiatus")`, `engine/src/history/evolve.rs:1087`, `engine/src/history/form.rs:68`

Apocope and syncope ask for -stress, but these four laws do not. In a language with final stress "loss of final high vowels" therefore drops the stressed vowel of nearly every word it touches, where real languages lose the weak vowels (its own examples, Slavic and Old English, are losses of weak or unstressed vowels). Elision in hiatus also takes the stressed vowel, and its stress does not go to the vowel left. Stress is given back only once, at the end of the branch (state.restress(), after run_epochs), so in all laws until then the word has no stress at all: every vowel matches -stress and none +main. A later "reduction of unstressed final vowels" then reduces the only vowel of a monosyllable.

Evidence: Counted from the logged before/after forms of seeds 1-100. Seed 20 bb (final stress), laws 11 and 12 of epoch 5: /ɸa.ˈcu/ > ɸac > ɸəc, /te.ˈcu/ > tec > təc, /t͡ʃi.ˈtu/ > t͡ʃit > t͡ʃət: 138 words lose a vowel, then 138 are "reduced", 76 of them monosyllables. Seed 10 ba: lul > ləl, pjuf > pjəf. Seed 1 a: be.ˈka.o > be.ko.

How common: 4,195 logged word changes lose the stressed vowel, on 118 branches of 904, in 56 of 100 families; for "loss of final high vowels" 49 of its 102 branches with stress, in 18 of them most of the words it changed. 568 later changes by the three laws that ask for -stress hit such stressless words, on 19 branches in 14 families; reduction hit stressless monosyllables on 12 branches.

Fix: Give the three final-vowel laws -stress, and restress words without stress after each law (or pass the stress to the neighbouring vowel in elision), in evolve and replay alike.

Checked: seen in the log, seed 20 bb

### LINGUIST-GRAMMAR-01: WRONG: front rounded vowels in 46% of living languages, against about 7% of the world's

*Linguist, linguistics, certain*  
Where: `data/sound_changes.toml:377`, `data/sound_changes.toml:683`, `data/sound_changes.toml:842`, `data/sound_changes.toml:1145`, `data/sound_changes.toml:995`, `data/sound_changes.toml:85`

WRONG. Four laws make y/ø (i-umlaut w4, loss of final i with fronting w4, fronting of u w4, back chain shift w3) and only one takes them away (unrounding of front rounded vowels, w4). The [[pressures]] resist crowded systems by the number of vowels only, so nothing resists marked vowels as such. Dental fricatives grow the same way. Almost every family therefore looks like Germanic or Turkic.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). Front rounded vowels: 4 of 100 proto-languages, 101 of 361 intermediate, 252 of 543 living (46%). WALS 11A: 37 of 562 (6.6%). Back or central unrounded u-type/o-type vowels: 3 roots, 115 living (21%). Dental fricatives: 4 roots, 139 living (26%); WALS 19A: 43 of 567 (7.6%). Branches that got them: final-i loss 87, fronting of u 86, i-umlaut 77, chain shift 59.

How common: 91 of 100 families have a front rounded vowel somewhere below the root

Fix: Raise the weight of the undoing laws when their target is present (a pressure by markedness: 'marked vowels' and 'dental fricatives' beside the vowel and consonant loads), and lower the four feeding laws. Tune with the survey example against WALS 11A and 19A as is already done for 1A, 2A and 12A.

Checked: recounted: 252 of 543 living languages, 4 of 100 proto-languages

### LINGUIST-GRAMMAR-02: MISSING: the verb never agrees with its object

*Linguist, missing, certain*  
Where: `data/grammar.toml:128`, `engine/src/sentence/build.rs:341`

MISSING. A language's verb agrees with the subject or with nothing. Agreement with both subject and object, the commonest type in the world (Bantu, Basque, Georgian, Nahuatl, Quechua), cannot occur, nor can object markers grow out of object pronouns. ISSUES.md lists polysynthesis as a gap, which is a much rarer thing.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). 354 living languages have person agreement, all with the subject alone. WALS 102A: both A and P 193 of 378 (51%), A only 73 (19%), P only 24, A or P 6, none 82 (22%).

How common: 0 of 543 living languages

Fix: Add an object slot to verb agreement (person and number, perhaps only for definite or animate objects), drawn by WALS 102A and universal-safe (object agreement implies subject agreement nearly always); let it arise from reduced object pronouns.

### LINGUIST-GRAMMAR-03: MISSING: every language needs a copula verb for qualities and for nouns

*Linguist, missing, certain*  
Where: `publisher/templates/syntax.tex:113`

MISSING. 'The water is cold' and 'he is a chief' are built with a separate verb 'be' in every language, and adjectives never inflect or behave as verbs. The world is evenly split, and which way a language goes is among the first things a grammar reports. Languages without a present-tense copula (Russian, Arabic, Hungarian in the third person, Turkish suffixes) are likewise impossible, so the whole collection reads as calqued from English.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). All 543 have a copula verb. WALS 118A, predicative adjectives: verbal 151, mixed 103, nonverbal 132 of 386. WALS 120A, zero copula for predicate nominals: possible 175, impossible 211.

How common: 100% of languages

Fix: Two drawn traits: adjectives predicated as verbs or with a copula (118A), and copula obligatory, absent in the present, or absent (120A). Copulas can then arise from demonstratives, pronouns or posture verbs (Heine & Kuteva 2002).

### LINGUIST-GRAMMAR-05: WRONG: pronouns never show gender, even in gender languages; no dual, no politeness

*Linguist, linguistics, certain*  
Where: `engine/src/grammar/mod.rs:1282`, `data/concepts.toml:34`, `data/concepts.toml:36`, `engine/src/grammar/mod.rs:762`, `engine/src/sentence/build.rs:341`

WRONG and MISSING. Pronouns are inflected for case only. (1) Greenberg's Universal 43: a language with gender in the noun has gender in the pronoun; here none does, and the one third-person pronoun is glossed 'he, she, it'. (2) A dual, trial or paucal is found on nouns but never on pronouns or verb agreement, the reverse of the animacy hierarchy (Corbett 2000). (3) Inclusive and exclusive 'we' exist only where the verb agrees, though the two are unrelated. (4) No language has a polite 'you'. (5) Languages with a dual do not use it after 'two'.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). (1) 0 of 191 living gender languages have gender in pronouns; WALS 30A x 44A: 59 of 74 (80%). (2) 92 living languages have dual, trial or paucal nouns, 0 have such pronouns. (3) A separate inclusive 'we': 89 living languages, only 12 of them without agreement, at the root 0; WALS 39A: 18 of 48 languages without verb agreement have it. (4) WALS 45A: 71 of 207 mark politeness in pronouns. (5) In the 7 living languages with a dual that have the 'two' example, the noun is plural twice, singular or unmarked 5 times, dual never (small sample).

How common: every gender language (35% of living) and every language with a dual (17%)

Fix: Give the pronoun paradigm its own features: third-person gender whenever nouns have gender, every number the nouns have (and allow a dual in pronouns alone), clusivity drawn independently, and an optional polite second person, usually from the plural.

### PUBLISHER-CONTENT-01: MUST ADD: the proto-language's lexicon gives reconstructions without the reflexes they rest on

*Publisher, missing, certain*  
Where: `publisher/templates/lexicon.tex:6`, `publisher/templates/comparative.tex:104-132`

The entries of a reconstructed root language print form, class and gloss only. The cognate tables (section Cognate sets) cover only core vocabulary, so for most reconstructed words the book never shows the reflexes in one place; the reader must collect them from the lexicons of the daughters, which are ordered by field and by language. Model: etymological dictionaries (Pokorny, LIV, STEDT, the Austronesian Comparative Dictionary), where the reflexes are the entry.

Evidence: Seed 45, section 10.9: "yéḱǔs /ˈje˥.cus˩˥/ n. CL1 'man (adult male); person'", with no reflex. 454 entries in that lexicon against 144 rows in Table 8.7.

How common: All 100 books: 49,041 entries in the proto lexicons, 15,886 rows in the tables of sets going back to the proto-language

Fix: Under each entry of the root lexicon print its reflexes (language abbreviation, form, gloss if shifted). The record already links each daughter word to its etymon.

### PUBLISHER-CONTENT-02: MUST ADD: grammatical categories are tabulated but their meaning and use are not described

*Publisher, missing, certain*  
Where: `publisher/templates/language.tex:305-321`, `publisher/templates/syntax.tex:552`

Each grammar names tense, aspect, mood, evidentiality and so on in a table of values and a table of affixes, then goes on. No passage says what an unfamiliar value contrasts with or when it is used, and for evidentiality often no example shows it. A reference grammar gives each category a short section with a use statement and one or two examples. Model: Mouton Grammar Library grammars. The chapter on the verb is their core.

Evidence: Seed 45, Mïmli: Tables 2.6 and 2.7 list 'evidentiality DIR, REP' (Ø and -rə); the later mentions are a slot in the word template, the two sentences on its history and an index entry. Only the list of abbreviations expands REP as 'reportative'; nothing says when it is used.

How common: Grammars printed in full, 100 books: evidentiality in the table of 141, neither value glossed in any example in 99; mood 224, none in 54; aspect 289, the word 'aspect' in the text of the syntax section of 5; tense 446, in 4. The counts match words and glosses, so a description without the word would be missed.

Fix: Add for each verbal and nominal category one sentence per marked value (its meaning, from data/) and one example that contains it.

### PUBLISHER-CONTENT-03: MUST ADD: there is no English finder list, so a word cannot be looked up across the languages

*Publisher, missing, certain*  
Where: `publisher/templates/lexicon.tex:1-14`, `publisher/templates/apparatus.tex:19-30`

Every lexicon is ordered by semantic field, the cognate table leaves a blank where a language replaced a word, and the index of forms holds only words discussed in the history sections. So no page gives the words for one meaning in all the languages, replacements and loans included. Model: the comparative vocabularies of family handbooks, and the English index of STEDT or of Buck's dictionary of synonyms.

Evidence: Seed 45, Table 8.7: 'where' is blank for Mïmli and Lép̄p̄ó; 'some' has three of six languages. The index of forms says 'The lexicon at the end of each language's chapter gives the others'.

How common: All 100 books, by construction of the templates

Fix: Add an appendix: the basic word list, one row per meaning, one column per language, loans and replacements marked; or an alphabetical English list with the forms.

### PUBLISHER-CONTENT-04: REWORD and MUST ADD: the imprint says every work cited is invented, but the text names real works and never lists them

*Publisher, publishing, certain*  
Where: `publisher/templates/pamphlet.tex:174`, `publisher/templates/apparatus.tex:6`, `publisher/templates/language.tex:251`, `publisher/templates/lexicon.tex:58`

The text applies the World Atlas of Language Structures and Berlin and Kay's scale, and names Swadesh's list and the Leipzig Glossing Rules. The imprint nevertheless says 'every scholar and every work cited in this book are invented', which is false of these, and none is in the References. A publisher would not pass a false statement on the copyright page or a named source without a reference. Model: Generic Style Rules for Linguistics (every work named is in the list).

Evidence: Seed 45, imprint, and section 10.9: 'In Berlin and Kay's scale of colour terms, the language stands at stage V+.'

How common: WALS and Berlin and Kay named in 100 of 100 books, 1,004 places each; Swadesh and the Leipzig rules in 100 of 100; found in References, indexes or colophon in 0

Fix: Reword the imprint ('...every work listed in the References...') and add a short list 'Works named that are real' with the four or five standard references.

Checked: read in the template

### FIRST-01: False rules about inflection classes: words that neither have the ending nor are in the class count as evidence

Where: `publisher/src/inflection_view.rs:442`

Seed 14 Ṣiyi: "Most of the noun stems in a consonant belong to class 2" when no noun stem ends in one. Fix: measure only words that have the ending.

Checked: code read

### FIRST-02: "The guard is obliged to fight" uses the verb guard as a noun; validate() checks only that a concept exists

Where: `data/sentences.toml:809, engine/src/sentence/catalogue.rs:796`

84 of 100 books. Fix: another noun, and compare part of speech with the slot.

Checked: recounted

## Medium

### SENTENCE-04: The book says a possessive affix replaces the possessive pronoun, but the example below it has the pronoun; and it calls the possessor 'known by its position alone' where that affix marks it

*Sentences and grammar, bug, certain*  
Where: `publisher/templates/syntax.tex:166-172`, `engine/src/sentence/build.rs:646-650`

build.rs drops the possessive pronoun only if the language is also pro-drop (`marked.is_some() && self.set(Lever::ProDrop, &[])`), whereas the template claims the replacement for every language with the category. Without a genitive the paragraph opens with 'known by its position alone' and goes on that the noun also has a person affix, which marks the relation (head marking, WALS 24A).

Evidence: Pronoun: seed 4 baa, '1SG-GEN mother-DEF weep' (My mother wept). Position alone: seed 2 bb, 'DEF-goose DEF-thief 3SG.POSS-foot bite'.

How common: Pronoun kept against the text: 77 of 287 languages, 32 books. 'Position alone' over an example with POSS: 158 of 499 languages, 53 books

Fix: Make the claim depend on pro_drop ('…is used together with the pronoun'); say 'marked on the noun possessed' in place of 'position alone' if `possessor_marked`.

### SENTENCE-05: Ergative on the subject of intransitive verbs after 'begin' and modal auxiliaries, against the book's own rule

*Sentences and grammar, linguistics, likely*  
Where: `engine/src/sentence/build.rs:1041-1042`, `engine/src/sentence/reword.rs:199-217`, `publisher/templates/syntax.tex:24-26`

`transitive` is true whenever the clause has a `that`, and rewording gives 'begin' and every auxiliary a `that`. So 'The slave began to work' and 'The son is obliged to fight' have an ergative subject though there is no object, while the book states that the ergative is only for subjects of transitive verbs. Raising verbs and auxiliaries normally leave the case to the lexical verb (Basque hasi 'begin' and ahal 'can' do). With an affix or particle for the same modality the engine itself uses the absolutive.

Evidence: Seed 4 aa: 'child-SG.ERG-DEF weep-VN begin-PFV'. Seed 18 aa: 'slave-ERG marry-3SG PSB.DEON-3SG'. Ergative in 168 of 186 intransitive examples with an auxiliary, in 0 of 150 where the modality is an affix or particle.

How common: 231 printed examples in 11 books (all in ergative families)

Fix: For an auxiliary and for 'begin', take the subject's case from the inner clause's transitivity. 'Want' may stay ergative, but the text should then say so.

### SENTENCE-06: 'A noun keeps its article beside a demonstrative' stands over examples without one: the anaphoric reference meant for demonstratives never applies

*Sentences and grammar, bug, certain*  
Where: `engine/src/sentence/build.rs:499-506`, `engine/src/sentence/reference.rs:102-107`, `publisher/templates/syntax.tex:250-251`, `publisher/src/function_view.rs:339`

`article` intends Reference::Anaphoric for a noun with a demonstrative, but only through `np.reference.unwrap_or(usual)`, and Discourse::phrase has always filled `reference` for a noun before that, with Unique at first mention. The branch is dead. In a language whose only definite article is anaphoric (ANA, the likeliest kind in the data) 'this girl' therefore gets no article although `article_stacks` is on.

Evidence: Seed 5 proto: 'this girl find-PFV that-CL2 cloak' (This girl found that cloak) under the claim. All 56 stacking languages with ANA and no UNIQ article show none.

How common: 37 languages in 12 books make the claim and print an example without the article

Fix: In Discourse::phrase use Anaphoric when `np.demonstrative.is_some()`, and say in the book that possessors take it only on second mention.

### MINER-RECORDS-02: Sound change makes numbers identical (4 = 5 = 7, 10 = 11 = 19 = 100) and no branch ever repairs it

*Record audit, linguistics, certain*  
Where: `engine/src/lexicon/numerals.rs:300-340`, `engine/src/history/counting.rs:120`, `docs/parts/words.md:22`

Distinctness of number words is checked only when they are made (`fuse`) and through the linking word ('If two numbers would sound alike, there is always a linking word'). After that the laws may merge simple numerals, or wear a fused teen down until it is the word for ten, and nothing renews them. The grammar does have such a repair (docs/parts/grammar.md, 'Erosion': a branch renews, merges or waits). Languages do not leave their counting ambiguous: they renew or remodel one of the words (e.g. Mandarin telephone yao for yi beside qi, German zwo beside zwei to keep it from drei), and a language with one word for 4, 5 and 7, or for 10 and 100, is not known.

Evidence: From numerals.examples and the lexicon: seed 33 ab (living) `ˈi` = 4, 5 and 7, so also 14 = 15 = 17 and 40 = 50 = 70; seed 43 cb (living) `ŋu˩` = 10, 11, 19 and 100, 200 = 20, 400 = 40; seed 6 bb `nɛ˩` = 10 and 100; seed 13 ba `ˈi` = 5 and 10; seed 23 bb `ˈɸo.ca` = 10, 11, 13 and 20; seed 50 ab `ˈmi` = 2 and 100. All are entries of the printed numeral tables.

How common: 58 languages (44 of 543 living, 14 of 361 extinct) in 26 of 100 records

Fix: At the end of each epoch look for number words that sound alike and renew one of them: rebuild the fused one from its living parts (the ordinary compound), or replace a simple one by a new word or loan, as a logged lexical change. At the least, correct the sentence in words.md.

Checked: recounted: 58 languages, 26 families; the test numbers_are_told_apart compares word ids, not sounds

### SOUNDCHANGE-02: A last epoch of 100 years gets as many sound laws as a full one of 500

*Sound change, bug, likely*  
Where: `engine/src/history/evolve.rs:349`

run_laws draws 1-3 laws per epoch whatever the length of the epoch, while sporadic, grammatical and prosodic changes are all scaled by epoch_length. So the rate of sound change jumps at the end of most branches, and in the book two or three laws share a last period of a century. No comment or page says that this is meant; docs/ARCHITECTURE.md only says "one to three sound laws apply" in each epoch.

Evidence: Mean number of laws by length of epoch, over all 904 branches of seeds 1-100: 100 years 2.01, 200 years 2.13, 300 years 2.04, 400 years 1.95, 500 years 2.01. That is 20 laws per thousand years in a last century against 4 elsewhere.

How common: 734 of 904 branches end in a short epoch, 198 of them in one of 100 years. Over whole branches the effect is milder: 5.2 laws per thousand years on branches under 1,000 years, 4.4 on the longest.

Fix: Scale the draw by branch.epoch_length(epoch), for example let each law of a short epoch through with the chance years/epoch_years (keeping at least one for the branch, which a test asks for).

### SOUNDCHANGE-03: Sounds in perfect complementary distribution are declared phonemes, because a split is judged as a whole and only once

*Sound change, linguistics, certain*  
Where: `engine/src/history/split.rs:154`, `engine/src/history/split.rs:200`, `engine/src/history/phonemicize.rs:91`

docs/DESIGN.md says "Phonemes are found as an analyst would find them ... an allophone for as long as it can be predicted". Two shortcuts break that. (1) A law that makes several new sounds has one outcome for all: if [d͡z] of /d/ loses its condition, [t͡s] of /t/ becomes a phoneme with it. (2) `follow` stops at the first stage where the prediction fails, and a later law that restores it is not looked at (settle only re-checks splits that are still Allophonic).

Evidence: Test in the lab: for each split with outcome phonemic, map each new sound still in the daughter back to its source in all words and inflected forms and run the law again; if exactly the same forms come out, it is an allophone. Seed 28 a (Šìn): [ʃ] stands only before i (15 times), /s/ never does, yet the book says "law 9 (i-umlaut) made it unpredictable, and it is a phoneme of Šìn". Seed 16 a: t͡ʃ only before i, e; k never there. Seed 7 ad: ɡ only after nasals, k never. Seed 92 aa: t͡s only before i, t never.

How common: Seeds 1-300: 102 cases in 1,008 phonemic splits (79 single sounds of larger splits, 23 whole splits). Seeds 1-100: 26 cases on 22 branches in 18 families.

Fix: Judge each pair of a split by itself, and decide the outcome on the last stage (restoring it if the daughter's forms are predictable again), keeping "after" for what is phonemic in the end.

### SOUNDCHANGE-04: Two identical consonants in a row (t.t) and a geminate (tː) are different things to the program, so laws and the book miss most long consonants

*Sound change, linguistics, likely*  
Where: `engine/src/phonology/rule.rs:932`, `data/sound_changes.toml (degemination; every law with +long or -long)`, `engine/src/history/evolve.rs:499`

When syncope, metathesis, a merger or an assimilation brings two like consonants together, nothing makes them one long consonant. Inside a morpheme such a sequence is a geminate (Hayes 1986, Schein and Steriade 1986), and no language contrasts the two there. Here "degemination" leaves them alone, laws that spare or change long consonants do not see them, the inventory has no long consonant, and the book does not say that the language has geminates; a few languages even contrast both inside a root.

Evidence: Laws that newly make such sequences, by words changed in seeds 1-100: syncope 643, metathesis of vowels and liquids 167, merger of ŋ with n 139, regressive voicing assimilation 103. After degemination: seed 3 b keeps /ko.ˈpat.taː/, /jak.ˈkɨ/; seed 7 aa /tyn.ˈny/, /koɾ.ɾi.ˈɲi/. Both kinds in roots of one language: seed 1 ba /ˈtʼik.ki/ and /ˈʔo.kːu/.

How common: Seeds 1-30, words that are not compounds or derived: 166 of 190 living languages have such sequences, 8 have the same consonant both ways. Seeds 1-100: 38 of the 44 branches with degemination still have them in their lexicon (these may include compounds).

Fix: After each law, fuse two like short consonants of one morpheme into the long one where that is a valid segment between vowels (and simplify it elsewhere), in State::apply so that replay does the same.

### LINGUIST-GRAMMAR-04: WRONG: the recipient of 'give' never takes an adposition, and 70% of languages have double objects

*Linguist, linguistics, certain*  
Where: `data/sentences.toml:188`, `engine/src/sentence/build.rs:811`, `engine/src/sentence/catalogue.rs:274`

WRONG. A recipient is marked by a dative or allative case, or, failing that, is left like a second object. No language says 'to the child' with an adposition, though the same languages have adpositions for goals. English, French, Mandarin and most caseless languages are thus impossible in this respect.

Evidence: Over all chapters the book says the recipient 'has no marking of its own' 419 times, 'in the accusative' 107, 'in the dative case' 228: 526 of 754 (70%) are double-object. WALS 105A: indirect-object construction 189, double-object 84 (22%), secondary-object 65, mixed 40, of 378.

How common: about 7 of 10 language chapters

Fix: Draw the ditransitive type by 105A. Where the type is indirect-object and there is no dative, mark the recipient with the goal adposition (or a 'give' serial verb), which is also the usual source of datives.

### LINGUIST-GRAMMAR-06: WRONG: demonstrative and numeral placed without regard to the adjective (Greenberg 18)

*Linguist, linguistics, certain*  
Where: `data/grammar.toml:341`, `data/grammar.toml:400`, `engine/src/grammar/mod.rs:732`, `engine/src/grammar/catalogue.rs:92`

WRONG. Greenberg's Universal 18: when the adjective comes before the noun, the demonstrative and the numeral, with much more than chance frequency, do too. The program draws the orders independently of each other, and changes them one at a time, so more than half of adjective-first languages break it.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). Of 197 living adjective-noun languages, 108 (55%) have noun-demonstrative and 113 (57%) noun-numeral. Roots 17 and 27 of 39. WALS 87A x 88A: 25 of 291 (9%); 87A x 89A: 37 of 288 (13%).

How common: 108-113 of 197 living adjective-noun languages

Fix: Condition the demonstrative and numeral orders on the adjective's, and make a change to adjective-noun wait for (or carry along) the other two.

### LINGUIST-GRAMMAR-07: WRONG: case does not depend on word order, and prefixed case is far too common

*Linguist, linguistics, certain*  
Where: `data/grammar.toml:61`, `data/grammar.toml:18`, `engine/src/grammar/mod.rs:411`

WRONG. Case is drawn with p=0.62 whatever the order, so verb-final languages have too little of it and SVO languages too much (Greenberg's Universal 41). Case prefixes come from one prefix-or-suffix choice for the whole language, though case is the category most strongly suffixed (Greenberg 1963, Hawkins & Gilligan 1988, Dryer 2013).

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). Case in living languages: SOV 155 of 250 (62%), world about 82%; SVO 120 of 246 (49%), world 30%. Of living languages with case affixes, 73 of 255 (29%) prefix them; WALS 51A x 83A: 36 of 413 (9%). In VO languages 60 prefix and 53 suffix; world 32 and 91.

How common: 73 of 255 living case languages prefix; about 50 SVO languages too many have case

Fix: Make the probability of case depend on the order (figures from WALS 98A x 81A), and draw affix placement for each category, with case prefixes only in VO, prepositional languages and rare there.

### LINGUIST-GRAMMAR-08: WRONG: comparison, possession and other constructions drift one way and never back

*Linguist, linguistics, certain*  
Where: `data/grammar.toml:416`

WRONG. Some constructions list what they become, others are dead ends (`than_word`, `have`). Over a family's life they swallow the rest, so living languages converge on the English way. docs/parts/grammar.md promises that change keeps to the frequencies.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). Comparison with a 'than' word: roots 13%, living 195 of 543 (36%), world 22 of 167 (13%, WALS 121A). A verb 'have': roots 22%, living 254 (47%), world 63 of 240 (26%, 117A). Verb 'exceed': roots 17%, living 53 (10%), world 20%.

How common: about 110 living languages too many with a have-verb, 125 with a than-word

Fix: Give every construction an exit (have < hold/take, but also genitive 'my X exists' and 'be with' replacing have; than < ablative or locative renewed), with rates balanced so the steady state is the WALS distribution. A test can compute that steady state.

### LINGUIST-GRAMMAR-09: MISSING: a lost past tense can never come back, though it is the best known grammaticalization

*Linguist, missing, certain*  
Where: `data/grammar_change.toml:247`, `data/grammar_change.toml:343`

MISSING. The clines make future, perfective, passive and participles, but nothing makes a past tense. Its usual sources are 'finish', 'come from' and above all the perfect or resultative (Bybee, Perkins & Pagliuca 1994; Heine & Kuteva 2002; French and German spoken past). There are also none for genitive, ablative, ergative, subjunctive or inferential. Negation comes only from 'not': no Jespersen cycle (ne ... pas), no negative from 'not exist' (Croft 1991).

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). 0 past-tense markers arise on 904 branches. Languages with only a future/non-future tense rise from 5 of 62 at the root (8%) to 85 of 325 living (26%).

How common: all families; 85 living languages with future as the only tense

Fix: Add clines finish > perfect > past or perfective, come from > recent past, perfect > past; ablative or possessor > genitive; ablative > ergative or passive agent; doubled negation as a two-stage change.

### LINGUIST-GRAMMAR-11: MISSING: reflexives, reciprocals and several standard chapters of a grammar

*Linguist, missing, likely*  
Where: `publisher/templates/syntax.tex:1`, `data/sentences.toml:188`

MISSING. 'He washed himself' and 'they saw each other' are said in no language, neither by pronoun nor by verb marker, although every reference grammar treats them (Lingua Descriptive Studies questionnaire; Payne 1997, ch. 8; WALS 47A, 106A). Also absent, by weight: alienable against inalienable possession (WALS 59A: 118 of 243 languages have possessive classes); one word for 'and' between nouns and between clauses everywhere (64A: 125 of 301 differ); applicatives; degree words, interjections and ideophones; topic and focus.

Evidence: No reflexive, reciprocal, possessive-class or topic entry in data/grammar.toml, data/grammar_change.toml, data/functions.toml or data/sentences.toml, and none in the templates. Checked against docs/ISSUES.md, which lists none of these.

How common: every language

Fix: Reflexive first: a form drawn as pronoun ('head', 'body', 'self') or verb affix, with one example sentence each for reflexive and reciprocal. It also gives a natural source for middles and passives (Latin se, Russian -sja).

### LINGUIST-GRAMMAR-13: WRONG: existence is said with 'have' in languages that have no verb 'have' for possession

*Linguist, linguistics, certain*  
Where: `data/grammar.toml:441`, `data/grammar.toml:421`, `data/grammar.toml:446`

WRONG. The existence and possession constructions are drawn and changed independently. 'There is a mouse' as 'it has a mouse' exists only where 'have' is the possessive verb: the existential is an extension of it (French il y a, Greek echei, Mandarin you, Bulgarian ima; Creissels 2014, Heine 1997). The book prints the two side by side, exactly crossed over.

Evidence: Seed 57, chapter 4, section 4.7.1, examples 8 and 9 (read in $PACK/pdf/seed-57/book.txt): 'The daughter has a knife' is literally 'As for the daughter, a knife exists', with the copula; the next line, 'There is a mouse in the tent', is literally 'It has a mouse in the tent', with the verb 'have'. Counted: of 76 living languages whose existence pattern is `have`, 22 do not possess with `have`; of 76 older ones, 31.

How common: 22 of 76 living languages with existential 'have' (29%)

Fix: Allow existence `have` only when possession is `have`, at the draw and on the branches: when possession gives up `have`, existence does too.

### PUBLISHER-CONTENT-05: SHOW DIFFERENTLY: the table of reshaped affixes prints reconstructed affixes without asterisk or hyphen

*Publisher, publishing, certain*  
Where: `publisher/templates/chapter.tex:182`, `publisher/templates/chapter.tex:162`

The table 'Inflectional affixes whose form has changed' gives the parent's form and the daughter's as bare strings. The Conventions say that forms of a reconstructed language cited in a daughter's chapter carry an asterisk, and everywhere else affixes have hyphens, so prefix and suffix cannot be told apart here. The list of laws two pages earlier prints the same affixes rightly. Model: Leipzig Glossing Rules and usual historical practice (*-i > -ə).

Evidence: Seed 45, Table 2.28: 'number DU i ə'; the laws of the same chapter: 'DU (*-i > -ə)'.

How common: 730 tables with 6,853 rows over 100 books: 0 rows with an asterisk on the parent's form, 0 with a hyphen. Some parents are attested and need no asterisk.

Fix: Use the hyphened form that the laws use, and \rec for a parent without attestation, in the table and in the one-affix sentence at line 162.

### PUBLISHER-CONTENT-06: REWORD: two sentences in chapter openings are printed without a space between them

*Publisher, bug, certain*  
Where: `publisher/templates/chapter.tex:36`

The block on the society ends in '((* endif *))' without a space, and the next sentence is set directly after its full stop.

Evidence: Seed 45: 'metal.It later spread to', 'towns.From there it spread', 'ruler.For a time'.

How common: At least 793 places (sentences beginning It, From, For, Its), in 100 of 100 books

Fix: Emit a space after the society block, as line 31 does before it; add a check that no rendered text has [a-z]\.[A-Z].

Checked: recounted: 793 places, 100 of 100 books

### PUBLISHER-CONTENT-07: LEAVE OUT or REWORD: the migrations section reports what unwritten peoples did, with causes and outcomes, as plain fact

*Publisher, publishing, likely*  
Where: `publisher/templates/world.tex:60`

The section tells raids, conquests and resettlements millennia before any text, often among peoples outside the family, without a word on how this is known. Failed raids and the reasons for leaving leave no trace. docs/REVIEWING.md:20 asks that nobody know what they could not know. A handbook gives such events as inference from loans, place names, sites and later tradition, and leaves most of them out. Model: the prehistory chapters of Routledge's family series, Anthony, Mallory.

Evidence: Seed 45, 1.2.2: 'About 2400 BCE the farmers of Ítṅàslì raided Ápráškróy, the land of the Proto-Yéḱǔs people, but did not occupy it.' 'About 2100 BCE the Mïmli people took Čǐëèn from nomadic herders, who broke up as a people after a failed attempt to take Ṅòyë.'

How common: 100 books: 2,191 dated statements in these sections, 847 of them BCE; 853 words on average, 1,309 at most. How many precede the first text of the area was not counted.

Fix: For events before writing, keep only those that moved a language of the family, and word them as inferences with their evidence (loans, names, sites, all in the record); tell the rest from the first texts on.

### PUBLISHER-CONTENT-08: SHOW DIFFERENTLY: words are named by their English gloss without the form

*Publisher, publishing, certain*  
Where: `publisher/templates/grammar.tex:31-59`, `publisher/templates/chapter.tex:209-251`

'The word for X' stands in the history sections without the word, although form changes and replacements are the subject. Linguistic prose cites the form and then the gloss. Model: Generic Style Rules for Linguistics; Leipzig practice.

Evidence: Seed 45: "The word for 'who' took the place of the word for 'that'"; "Good candidates are the new words for 'wolf'...".

How common: 7,552 of 9,574 phrases 'the word for X' have no form right after them, in 100 of 100 books (a form later in the sentence is not recognised)

Fix: Pass the form with the gloss into these sentences: '*ˈtxe˩ 'who' replaced ...'.

### PUBLISHER-CONTENT-09: SHOW DIFFERENTLY: a noun's paradigm is split by number, and dual and plural shrink to one-row tables

*Publisher, publishing, certain*  
Where: `publisher/templates/language.tex:397-402`, `publisher/src/paradigm_view.rs:340-350`, `publisher/templates/macros.tex:8`

When a noun has three axes, singular is set as two lists and each other number as a separate one-row table squeezed to the line width in much smaller type. Case against number, the first thing a reader looks for, is nowhere in one view. The caption gives the whole gloss but not the citation form. Model: any reference grammar: cases as rows, numbers as columns, possession in a table of its own.

Evidence: Seed 45, Tables 2.9-2.11 (book page 23): 'The noun 'man (adult male); person; husband', DU', one row UNPOSS by seven cases.

How common: 315 one-row paradigm tables of 5,239, in 34 of 100 books

Fix: If every second-axis table has one row, merge them into one case x number table; put the citation form in the caption.

### PUBLISHER-CONTENT-10: SHOW DIFFERENTLY: forms are cited in IPA in one place and in romanization in another, so the index and the cognate tables do not lead to the lexicons

*Publisher, publishing, certain*  
Where: `publisher/templates/apparatus.tex:19-30`, `publisher/templates/comparative.tex:128`

The lexicons and examples head words by romanization. The index of forms and the cognate tables give only syllabified IPA with tone letters. A reader who has met a word in a sentence cannot look it up in the index without converting it. Model: comparative handbooks, which use one practical orthography throughout and IPA only in the phonology.

Evidence: Seed 45: lexicon 'yéḱǔs /ˈje˥.cus˩˥/'; Table 8.7 '*ˈpu˥ 'I''; index 'a˩˥.t͡ʃə˧ 'what; because; how''.

How common: By template, in all 100 books

Fix: Print the romanized form first in the index and in the cognate tables, or both forms in the index.

### PUBLISHER-CONTENT-11: REWORD: the 'Compare' examples label the earlier form with a category that did not exist yet

*Publisher, linguistics, certain*  
Where: `publisher/templates/grammar.tex:23`, `publisher/templates/grammar.tex:65`

After 'A new category, X, arose' the example gives one gloss, with the new value in it, and then 'before, later after'. The earlier form is thus said to be a reportative, although the sentence says there was none.

Evidence: Seed 45, Mïmli: 'A new category, evidentiality, arose ... Compare 'see' IPFV.3SG.REP *ˈji˩.eɲ˩˥.cə˧, later *ˈji˩.eɲ˩˥.cə˧ ri˧.ka˥.'

How common: 697 passages in 99 of 100 books

Fix: For new_category, gloss the earlier form without the new value: ''see' IPFV.3SG ..., later IPFV.3SG.REP ...'.

### PUBLISHER-CONTENT-12: SHOW DIFFERENTLY: numbered examples are never referred to in the text

*Publisher, publishing, certain*  
Where: `publisher/templates/macros.tex:196`, `publisher/templates/syntax.tex:552`

Examples carry numbers but no sentence cites one. Where several statements are made first and several examples follow, the reader must guess which example proves which. Model: Generic Style Rules and all LangSci grammars: 'as in (21)'.

Evidence: Seed 45, 'Possibility and necessity' in Mïmli: all statements first, then examples (21)-(28).

How common: 42,797 examples in 100 books, 0 references to them

Fix: Label each example and end the statement it illustrates with '(n)', or set each example right after its statement.

### WRITING-01: A language that exchanged its inherited script for a borrowed one is said to have been written only since the exchange.

*Scripts and fonts, bug, certain*  
Where: `publisher/templates/writing.tex:37`, `engine/src/writing/mod.rs:1057`

Plan::replaces gives such a language origin Borrowed at the date of the exchange. The template then prints "has been written since about ...", as for a language that was unwritten before. The parent was written, so this one was too. The book nowhere mentions the script that was given up, one of the largest events a script can have.

Evidence: Seed 20 ab: "Buntëñc has been written since about 1200 CE, in a script taken over from Menźli", but its parent a is written. Also seed 23 aa, 27 ab, 27 bb.

How common: 18 languages in 15 of 100 books: every one with a borrowed script and a written parent

Fix: Give the view the parent's script when the origin is Borrowed and the parent is written, and print "gave up the script it had from X for that of Y about ...".

### WRITING-02: Marks that no word of the language bears are shown in its table of marks.

*Scripts and fonts, bug, certain*  
Where: `publisher/src/writing_view.rs:589`, `engine/src/writing/making.rs:261`, `engine/src/writing/mod.rs:723`

add_marks only ever adds marks, and settle drops unused letters but not unused marks. A script borrowed from a tonal language keeps its tone marks, and marks for length, nasality or aspiration stay when no word is spelled with them. The table then lists them as "The marks of X", while the text correctly says nothing of the feature, since conventions are filtered by has().

Evidence: Searched all words, pointed forms, examples and the text for each mark. Seed 11 ba, bb and c have no tones and no text with a tone mark, yet their books show one for high tone; seed 2 ba shows nasality and aspiration, used nowhere.

How common: 142 of 493 living or attested languages with marks, in 53 of 100 books (feature marks and tone marks only)

Fix: In settle, drop FeatureMark and ToneMark signs that no spelling and no phoneme of the language uses.

### WRITING-03: "The names have changed ... and no longer all begin with the sound that the letter writes" is printed for names that do begin with their letter.

*Scripts and fonts, bug, certain*  
Where: `publisher/src/writing_view.rs:551`, `engine/src/writing/mod.rs:797`, `publisher/templates/writing.tex:157`

Spelling.values leaves out every use of a letter that carries a mark or stands for a marked sound (`!marked(letter.seg)`). names() compares the first sound of the name with those values, so a name in /kʼ/, /aː/ or /ũ/, spelled with the very letter plus a mark, counts as out of step.

Evidence: Seed 1 bca: "is called /kʼu.ˈbu.ɲːa/, but writes /k/"; seed 17 bab: "/ˈũk˥.su˥/, but writes /u/"; seed 33 ba: "/aː.ˈra.a/, but writes /a/"; seed 35 bc: "/ˈoː.ɲe/, but writes /o/, /u/". In each the feature is written with a mark, by doubling or not at all, so the letter is the right one.

How common: 18 of the 54 times the sentence is printed, in 16 books

Fix: Compare script.key(first) with the keys of the values, or skip names whose first sound has a feature that is not part of the letter.

### WRITING-05: Two sounds of one language get the same pair of letters.

*Scripts and fonts, linguistics, certain*  
Where: `engine/src/writing/making.rs:602`, `engine/src/writing/making.rs:578`

digraph() picks the likest letter and the best second one without looking whether the pair already writes another sound. Two sounds that the refitted spelling is meant to tell apart come out alike, so a reader cannot recover the word, and the book lists one pair twice in one sentence. One spelling for two sounds does exist (English th), but here a reform that sets out to follow speech creates it by accident.

Evidence: Seed 14 b: "(sh) for /ʃ/ ... (sh) for /ʂ/". Seed 38 abb: "(ṇy) for /ɲ/ and (ṇy) for /ŋ/". Seed 42 ab: "(pj) for /pʲ/, (pj) for /ɸ/".

How common: 11 languages in 8 of 100 books

Fix: Pass over seconds whose pair is already among script.digraphs.values().

### WORLD-01: Peoples whose land on the maps has a sea coast or a mountain range are treated as not knowing the sea or mountains, and their languages have no word for them.

*World, bug, certain*  
Where: `engine/src/world/mod.rs:600`, `engine/src/world/land.rs:623`, `data/world.toml:56`

`World::unknown` asks only whether a land held or a neighbouring one has the terrain class `coast`/`island` (or `mountain`). `terrain()` gives a region ONE class: coast only from 27% shore cells on, mountain only from 40%. A forest region with a quarter of its cells on the open sea is therefore "not near the sea", and sea, shore, island, sail, sailor and harbour are left out or forgotten. The same goes for mountain, cave, eagle. The maps in the same book draw the coast and the range inside that people's territory.

Evidence: Ran work/world/c2.py: territory at each language's date, cells inside the map frame, open sea only (no lakes), then looked for the concept in its lexicon. Seed 95 `ac` (living): 27 of its 128 cells are on the sea shore, no word for sea. Seed 52 Proto: 29 of 178 on the shore, no word. Seed 98 `cd`: 14 of 61. Seed 38 `bb`: 29 of 97 cells are mountain, no word for mountain.

How common: Of 677 languages with 3+ shore cells, 87 have no word for sea (50 living in 34 seeds, 29 other ancestors or extinct in 21, 8 protos). Of 487 with 5+ mountain cells, 56 have no word for mountain. The class rule is the cause in 85 of the 87 and 52 of the 56.

Fix: In `unknown`, take what the cells of these regions show: any cells of open-sea shore count as coast, and a few mountain cells as mountain; keep the single class for society and names.

### WORLD-02: Peoples of the family go on conquering lands up to 1900 CE, inside modern states, though the design stops conquest at 1500 CE.

*World, bug, certain*  
Where: `engine/src/world/settlement.rs:580`, `engine/src/world/expansion.rs:146`, `data/world.toml:401`

world.toml says of `from_bp = 500`: "nobody conquers new homes" from then on, and settlement.rs drops stirs ("states see to it that everybody stays") and losses (`early`) after it. Gains are pushed with no such test (`if s.taken_from.is_some()`), so `Expansion::step` keeps taking land every century to 100 BP. The book then tells of medieval-style conquests in the 19th century, with no word of the states that held the land.

Evidence: Ran c2.py. Seed 100 book: "Taxëlkʰu was occupied by the Pëxeṅpjooš people about 1700 CE. Its earlier inhabitants, shifting cultivators, did not survive the destruction of their villages." By `states`, that land belonged to the state Ošku since 1530 CE. Seed 37 book: "Piswapžaṙp̄ë was held by farmers until about 1900 CE, when the Šižlë people took it. The previous inhabitants took refuge in Uñcuna after their villages had been taken."; it lay in the state of Ūṙëif since 1600 CE.

How common: 148 takings by the family dated after 1500 CE, in 73 of 100 records (24 of them in 1900 CE); 37, in 33 records, are of land that already belonged to a modern state not of the takers.

Fix: Do not let `step` spread at dates <= states.from_bp (and drop losses there too, so that `Lands` and `holdings` agree). Changes golden output.

### WORLD-03: Loans "from the rulers" are dated before the rulers' state existed, and contradict the rule dates printed in the same section.

*World, bug, certain*  
Where: `engine/src/world/mod.rs:888`, `data/world.toml:372`, `publisher/templates/world.tex:395`

`meet_rulers` dates a contact of kind `rule` at the first epoch start at or before conquest + lead_years (250). The lead is documented ("influence comes before armies"), but the event is still stored and printed as `Rule`: the contacts table marks it with two asterisks, "one whose state ruled it", and its date often precedes the conquest and even the founding of the state. The comment on the function ("from the epoch of the conquest on") says otherwise too.

Evidence: Seed 42 book: table row "1 CE, Fòsífé, Tọ́ṅùkló**", while the text above has Fòsífé "under its rule from about 250 CE". Record of seed 2: Ind͡züń borrows from its rulers' language Úrésríṯà at 1500 CE; their state Jǘkną̀ácákkǘ was founded in 1660 CE. Seed 100: Sëla, 1500 CE, state founded 1670 CE.

How common: Of 308 rule contacts, 166 (83 of 100 records) are dated before the rule began, 123 by a century or more, and 91 (61 records) before the ruling state was founded.

Fix: Keep the early start but tell it as it is: say in the caption that the date is that of the first influence, or give the date of the conquest in the table and in the event.

### POLISH-01: A cache file that cannot be written aborts the whole run, so replies already paid for are lost and no book is written.

*Polish pass and viewer, bug, certain*  
Where: `publisher/src/polish/mod.rs:219`, `publisher/src/polish/mod.rs:198`, `publisher/src/main.rs:132`

`take` calls `store(...)?` before it keeps the reply in memory, and `run` and `main` pass the error on. main writes pamphlet.tex only afterwards. docs/parts/polish.md promises that a failure 'stops the polishing, never the book'. A full disk, a read-only folder or a file locked by a virus scanner is enough.

Evidence: Lab x17, seed 42, fake provider, cache path that is a file: Job::run returned Err('creating .../afile ... os error 183') after the first answer, instead of a book. That main then writes nothing was read, not run.

How common: every run in which one cache write fails

Fix: Insert into self.replies first; on a failed store note it in the report (or set report.stopped) and go on.

Checked: code read

### POLISH-02: With the `command` provider the cap is not a limit: the token limit is ignored, and one long reply can cost any amount.

*Polish pass and viewer, bug, certain*  
Where: `publisher/src/polish/provider.rs:188`, `publisher/src/polish/mod.rs:394`

worst_cost relies on max_output, but Program::ask drops `_max_tokens`, and there is no usage, so cost is guessed from the visible text only. Thinking tokens and the program's own prompt are not counted at all. polish.example.toml offers `claude -p` as such a command, with cap_usd as 'the most one run may spend'.

Evidence: Lab x17, seed 42, cap_usd 0.20, parallel 1, fake reply of 200,000 words without usage: the report says $5.01 after 1 request. The HTTP adapters do send the limit.

How common: any run with provider = "command" and prices above 0

Fix: Say in the example file, docs and estimate line that the cap is only approximate for `command`; pass the limit to the program, e.g. in an environment variable.

Checked: code read

### POLISH-03: Mistakes in polish.toml print the API key on the terminal.

*Polish pass and viewer, security, certain*  
Where: `publisher/src/polish/config.rs:74`, `publisher/src/polish/config.rs:99`

Config has no Debug so as to hide the key, but toml's error quotes the offending line, and a key put in api_key_env by mistake is echoed as the variable's name. Such output gets pasted into bug reports and chats.

Evidence: Lab x17 with a dummy key: `api_key = sk-SECRET-123` (no quotes), a missing closing quote, and `api-key = "sk-SECRET-123"` each print the whole line; `api_key_env = "sk-SECRET-123"` prints 'api_key_env names sk-SECRET-123'. Errors on other lines and a key with a line break do not leak.

How common: 4 of 6 mistakes tried

Fix: Report only e.message() and the line number of the toml error, and don't echo the value of api_key_env.

Checked: code read in part (the echoed variable name)

### POLISH-05: The check never compares what a rewrite says with its source, so reversed claims and another paragraph's answer are accepted.

*Polish pass and viewer, design, certain*  
Where: `publisher/src/polish/prose.rs:39`, `publisher/src/polish/prose.rs:388`

check_words knows only new LOADED words, numbers and the count of negatives. The opposites that these books turn on are in no list (living/extinct, consonants/vowels, precede/follow, begins/ends, more/less, possessor/possessed, east/west), and nothing asks that a rewrite share words with its source. The docs admit that the check is no proof, but not how easily it is passed: a model that numbers its answers one off puts false statements in the book.

Evidence: Lab x17, seeds 1-30: every one of 25 pairs of such words, swapped once in a paragraph, was accepted each time, e.g. living->extinct 180 of 180, consonants->vowels 399 of 399, precede->follow 183 of 183, more->less 647 of 647. The next paragraph's text given as the answer was accepted in 389 of 14,884 cases, e.g. seed 1 'The object is marked by the accusative only if it is a person or an animal: ...' became 'The language has postpositions, but place and instrument are expressed by case.'

How common: 30 of 30 books tried; 2.6% of neighbours' answers

Fix: Add these words to LOADED and refuse when a listed word disappears as well as when one appears; also refuse a rewrite that keeps fewer than about half of the source's content words.

### POLISH-06: The viewer's history page leaves out changes in numerals and kin terms without saying so.

*Polish pass and viewer, missing, certain*  
Where: `viewer/index.html:734`

History has `numeral_changes` and `kinship_changes` (docs/ARCHITECTURE.md lists both among the kinds of change), but the names occur nowhere in the viewer, and the raw JSON tab gives the Language, not its History. ISSUES.md says the viewer shows everything. (formation_changes are shown, on the page for word formation.)

Evidence: grep finds neither name in viewer/index.html. Seed 1, language a: numeral_changes {'kind':'power','value':1000} and kinship_changes {'part':'grandparents','from':'all alike','to':'by sex'} are shown on no page.

How common: numeral changes: 538 in 94 of 100 records; kinship changes: 553 in 100 of 100

Fix: Two more lists in history(), written like the prosody list.

Checked: names absent from viewer/index.html

### FIRST-03: Literal translations say "Its father" for "His father"

Where: `engine/src/sentence/literal.rs:170`

61 lines in 15 books. Fix: also look for his, him, her, hers.

Checked: recounted

### FIRST-04: Literal translations: "I am strong, exceeds you"

Where: `engine/src/sentence/literal.rs:417`

24 lines in 6 books. Fix: inflect by the subject.

Checked: recounted

### FIRST-05: "a" before names that begin with a vowel

Where: `publisher/templates/world.tex:30, :245, :331, data/scholarship.toml:143`

61 places in 35 books. Fix: one shared a/an filter.

Checked: recounted

### FIRST-06: Index entries that begin with an accented letter stand after everything else

Where: `publisher/src/index_view.rs:290`

Fix: decompose and drop marks before comparing.

Checked: code read

### FIRST-07: Names of states, realms, outside families and people reach the polishing model unprotected

Where: `publisher/src/polish/mod.rs:277`

Fix: add them to names().

Checked: code read

## Low

### LINGUIST-GRAMMAR-10: WRONG: agreement without tense or aspect, and gender without number (Greenberg 30 and 36)

*Linguist, linguistics, likely*  
Where: `data/grammar.toml:128`, `data/grammar.toml:212`

WRONG. Universal 30: a verb with person-number or gender agreement always has tense, aspect or mood. Universal 36: a language with gender always has number. The program states other universals in its design notes but draws these categories, and loses them on the branches, without either check.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). Agreement but no tense, aspect or mood: 53 of 354 living agreeing languages (15%), 7 of 68 roots. Gender but no number: 20 of 191 living gender languages (10%), 6 of 42 roots.

How common: 73 cases in 543 living languages

Fix: Check both when the root is drawn and before a category is lost: loss of tense-aspect-mood waits for loss of agreement; loss of number takes gender along or waits.

### LINGUIST-GRAMMAR-12: WRONG: the same verb is transitive and intransitive in every language, as in English

*Linguist, linguistics, likely*  
Where: `data/concepts.toml:399`, `data/sentences.toml:775`

WRONG. 'The house burned' and 'he burned the house' use the one unmarked verb in every language: burn, break, open, sink are single concepts. Labile pairs are an English habit; most languages mark one member as causative or anticausative, or both (Haspelmath 1993; Nichols, Peterson & Barnes 2004). `sink` is even given as made by 'causative: fall', that is transitive, and is then used intransitively in the example sentences.

Evidence: Both uses of unmarked `burn` are printed in 18 living languages; the data have no field to tell the two apart. concepts.toml:399 against sentences.toml:775, 788-789.

How common: 18 living languages show both uses; possible in all

Fix: Give such concepts a valency and a drawn type (causative, anticausative, labile, two roots) for each language; fix the sense of `sink`.

### LINGUIST-GRAMMAR-14: WRONG: fricatives pile up; the bilabial fricative stands beside /f/ in a fifth of living languages

*Linguist, linguistics, likely*  
Where: `data/sound_changes.toml:181`, `data/sound_changes.toml:1130`

WRONG. Two laws turn p into the bilabial fricative (ɸ) and the later step to f is missing or too rare, so the sound stays, often beside /f/. That contrast is a rarity (Ewe is the textbook case), and languages lose it fast.

Evidence: Counted by script over the 100 records (100 proto-languages, 361 intermediate, 543 living languages). Bilabial voiceless fricative: roots 13%, living 184 of 543 (34%); about 5% in PHOIBLE (figure from memory). Of those 184, 120 have /f/ as well. Also /x/ 33% to 48% and the voiced velar fricative 9% to 26%. The rest of the inventories is sound: /p/ missing 9%, tone 48%, nasal vowels 17%, uvulars 10%, all near WALS.

How common: 120 of 543 living languages contrast the two labial fricatives

Fix: Give the merger of the bilabial fricative with f (or h) a high weight whenever the sound is present, higher when /f/ is there too; treat it in the same markedness pressure as finding 01.

Checked: recounted: 120 of 543

### LINGUIST-GRAMMAR-15: WRONG: metathesis of vowels and liquids makes words begin with ll-, rr-, lr-

*Linguist, linguistics, certain*  
Where: `data/sound_changes.toml:786`, `data/sound_changes.toml:788`

WRONG. The rule swaps vowel and liquid after any consonant. In the Slavic model the liquid moves to join a consonant it can follow. After another liquid or a glide the change would make a cluster that breaks the sonority scale, and it is just there that languages block it.

Evidence: The rule is `[+syllabic] [+sonorant +consonantal -nasal -long] > 2 1 / C _ C`. Seed 75, Lunaʼ, law 5 prints *rer.ˈma > rre.ˈma 'smell'. Over all branches, among the 1745 words it changed, at least 102 come to begin with a liquid and a liquid (ll 56, lr 15, rr 14, lɾ 10, ɾɾ 7), and more with w or j and a liquid.

How common: at least 102 of 1745 words changed (6%), in the 60 branches with the law

Fix: Make the left context an obstruent, a nasal or a word edge: / [-syllabic -liquid -glide] _ C, in the features the rule language has.

### PUBLISHER-CONTENT-13: SHOW DIFFERENTLY: the first numbered table of the book is Table 2

*Publisher, bug, certain*  
Where: `publisher/templates/pamphlet.tex:188`

The list of abbreviations is a longtable without a caption, which still steps the table counter.

Evidence: Seed 45: the first caption is 'Table 2: The letters of the romanization'; there is no Table 1.

How common: The same source is in 100 of 100 books; the printed number was seen in seed 45 only

Fix: Use longtable* (caption package) or \addtocounter{table}{-1} after it.

### PUBLISHER-CONTENT-14: SHOW DIFFERENTLY: permitted onset clusters are a running list of up to 105 items

*Publisher, publishing, certain*  
Where: `publisher/templates/language.tex:261`

Long lists in a sentence hide the pattern (which first consonants, which gaps). Model: phonotactics sections of reference grammars, which use a table of first by second consonant.

Evidence: Seed 45, Mïmli: 45 clusters in one sentence.

How common: 639 lists in 100 books: median 18 clusters, 375 with more than 15, at most 105

Fix: Above some 12 clusters set a C1 x C2 table and list only three-member clusters in the text.

### PUBLISHER-CONTENT-15: MUST ADD: maps have no scale, and the lands named in the text have no gazetteer

*Publisher, missing, likely*  
Where: `publisher/templates/world.tex:39`, `publisher/templates/world.tex:60`

The text names dozens of lands, and the reader has no list telling where each is or who held it when; the maps carry neither scale bar nor north arrow. This does not ask for regions to be drawn. Model: the front matter of family handbooks (map with scale, list of places).

Evidence: Seed 45, page images of the maps (PDF page 22); 1.2.2 names Ápráškróy, Piačë̂, Yǎʼëô̌šî, Tìšìtmàlë̀, Ḱákną̌, Čǐëèn, Ṅòyë and more within a page.

How common: No scale or north mark in the map code (searched templates/world.tex and the map sources); the lands were not counted

Fix: Add a scale bar (data/world.toml gives about 1500 km across) and a table of lands: position in words, peoples in order, meaning of the name.

### WRITING-04: Letters used only with a mark have an empty cell under them, though the caption promises the phonemes each writes.

*Scripts and fonts, bug, certain*  
Where: `engine/src/writing/mod.rs:797`, `publisher/src/writing_view.rs:472`, `publisher/templates/writing.tex:135`

Same exclusion of marked uses as in WRITING-03, seen in the chart: a letter whose every use bears a mark has no entry in Spelling.values, and the chart prints neither a phoneme nor the dash.

Evidence: Seed 21 bb: the letter k is written only with the aspiration mark, and its cell is blank. Seed 14 aab and ac: u, likewise. No such letter is really unused: each occurs in the texts.

How common: 46 languages in 28 of 100 books (abjads left out)

Fix: Tally marked uses too, by the sound without its marked feature, or fall back on them when a letter has no other use.

### WRITING-06: A pair of letters that falls out of use is reported as a letter that went out of use.

*Scripts and fonts, bug, certain*  
Where: `engine/src/writing/making.rs:530`, `engine/src/writing/making.rs:60`, `publisher/src/writing_view.rs:955`, `publisher/templates/writing.tex:359`

Change::Dropped serves both for letters and for digraphs, since Script::letters() includes the digraph keys. The template prints "The letter for /x/ went out of use" for both. No sign was lost with a pair.

Evidence: Seed 6 b: /ɢ/, /qʰ/ and /ʔ/ were written [q j], [q h] and [q h] by the lender, and are listed among the letters dropped. Seed 16 bb: /ɾ/ = [ɹ j].

How common: 45 sounds, in 16 of 100 records

Fix: Give Dropped a flag (or a variant) for pairs, and say "/x/ was no longer written with two letters".

### WRITING-07: Words borrowed after the date a spelling follows are given a pronunciation in that year which they never had.

*Scripts and fonts, bug, certain*  
Where: `engine/src/writing/mod.rs:1125`, `publisher/templates/writing.tex:321`, `publisher/templates/writing.tex:289`

`once` is set whenever the letters differ from the present sounds, also for a loan spelled by the nearest or usual letters. The table of historical spellings prints it, starred, in a column headed with the year of the spelling, and the count behind "later sound laws changed N percent of the words" includes it.

Evidence: Seed 12 acb, "bull": the 3200 BP column has *piɸenit͡ʃemireni, but the word was borrowed in 2700 BP as ˈpiː.ɸe.ni.t͡ʃe.mi.re.ni. Seed 15 aa, "house": *mutuli in 3500 BP, borrowed 2200 BP as mu.du.li.

How common: 32 rows in 20 tables of 15 books, counting only loans later than the year whose form on arrival differs from the starred one

Fix: Leave out of old_spellings (and of `old`) loans that came in after follows_bp and are spelled by the nearest letter.

### WRITING-08: Inscriptions stand on clay tablets though the script is written with pen, brush or knife.

*Scripts and fonts, linguistics, certain*  
Where: `engine/src/writing/inscription.rs:57`, `data/writing.toml:446`, `engine/src/writing/mod.rs:1186`

The support is drawn by weight alone, without the nib. The book describes a brush or a broad pen in one paragraph and shows a clay tablet in the next section, while docs/parts/writing.md says that clay goes with the wedge-shaped reed and gives way to leaf, hide and paper. Ink on clay exists (Aramaic dockets on cuneiform tablets) but is an oddity.

Evidence: Seed 16 ba (broad pen, 1100 BP), seed 20 aa (brush, 800 BP), seed 15 ad (brush, 1500 BP), seed 2 ba (knife).

How common: 20 of 87 inscriptions, in 20 books; no wedge script happens to have an inscription among the 100

Fix: Weight the supports by nib in data/writing.toml: clay for the wedge, and otherwise stone, bronze, wood or potsherd.

### WRITING-09: In almost half of the languages whose letters are called by their sounds, several letters have the same name.

*Scripts and fonts, linguistics, likely*  
Where: `engine/src/writing/names.rs:154`

named_by_sound() adds one vowel to the sound and fits the result to the language, which merges letters whose sounds the language no longer tells apart. The names then fail in their purpose. Real alphabets with such letters tell them apart, as Persian does te and tâ, or Hindi its three letters s by epithets.

Evidence: Seed 1 bb: 8 of 26 letters share a name with another (two each of ka, t͡ʃa, ta, pa); seed 2 ac: 10 of 23.

How common: 157 of 328 such languages, in 69 of 100 books

Fix: When a name is taken, use another vowel, or add an epithet or the example word to the later letter.

### WORLD-04: `Realm::lands`, `height_bp` and `empire` miss lands that the rulers' own people gained between conquests.

*World, bug, likely*  
Where: `engine/src/world/realms.rs:373`, `engine/src/world/realms.rs:380`

The size is updated only in `annex`, and counts own lands from `Lands` (1 for an outside people). Lands the rulers settle afterwards, or get by assimilation or when a language ends, are never counted, so the field documented as "the most lands ... its own among them" is too small and a realm of six lands may not be called an empire.

Evidence: Ran work/world/check.py, recounting from `holdings` and `provinces` at each date. Seed 15 `a` and seed 49 `x1`: recorded 5 lands, no empire; the recount finds 6. Seed 3 `cc`: recorded 4 in 550 BP, 5 in 300 BP.

How common: 29 of 197 realms (27 records) have a wrong size; 4 have the wrong empire flag.

Fix: Recompute lands, height and empire from the finished holdings after `settlement::play`.

### POLISH-04: Anthropic's key is sent on to another host when the server answers with a redirect.

*Polish pass and viewer, security, certain*  
Where: `publisher/src/polish/provider.rs:62`

ureq drops only `authorization` when it follows a redirect to another host; `x-api-key` is a header of our own and stays. A POST API has no use for redirects. It needs a base_url whose server or proxy redirects, so it is unlikely with the default address.

Evidence: Lab x17, two local stub servers: after a 302 from 127.0.0.1 the second host (localhost) received `GET /evil` with `x-api-key: SECRET`. The openai adapter's authorization header was dropped. A 307 was refused.

How common: every 302 to another host, anthropic provider only

Fix: `.max_redirects(0)` in agent(), so that a redirect is reported as a bad status.

Checked: code read (no redirect setting)

### POLISH-07: The viewer shows a wrong seed when it is above 2^53.

*Polish pass and viewer, bug, certain*  
Where: `viewer/index.html:215`, `viewer/index.html:225`

The engine takes any u64 as a seed and writes it as a JSON number; JSON.parse rounds it to a double. Whoever copies the seed from the page gets another family.

Evidence: Node with a DOM stub, record of seed 1 with its seed replaced by 18446744073709551615: the page says 'seed 18446744073709552000'.

How common: every seed above 9007199254740992 that a double can't hold

Fix: Take the seed's digits from the text, e.g. /"seed":\s*(\d+)/, for display.

### FIRST-08: Names of regions and states are not checked against real language names

Where: `engine/src/names.rs:597, :646, :739`

Seed 70: Báñšü. Only the fallback name is checked.

Checked: code read

### FIRST-09: Different word signs get one name (FATHER'S twice, BEAR twice)

Where: `engine/src/writing/mod.rs:1219`

short_gloss() cuts at the first space.

Checked: code read

### FIRST-10: Herders "eat milk"

Where: `data/sentences.toml:90`

6 books.

Checked: recounted

### FIRST-11: The viewer explains names with whole glosses ("new people, tribe")

Where: `viewer/index.html:249`

Checked: code read

### FIRST-12: Docs: 111 laws (there are 117); records "6 to 11 MB" (up to 20); data/README.md lacks functions, numerals, word_formation.toml

Where: `docs/parts/sound-change.md:7, docs/ARCHITECTURE.md:16, data/README.md`

Checked: checked

### FIRST-13: "stems in a low vowel, a front vowel or another vowel" for "a vowel"

Where: `publisher/src/inflection_view.rs:265`

Checked: first pass only

### FIRST-14: Chances fixed in code that belong in data/

Where: `engine/src/grammar/inflection.rs:311, writing/component.rs:1186 and :1193, writing/compound.rs:271, writing/making.rs:223 and :304, lexicon/formation.rs:460, scholarship/mod.rs:490`

Checked: first pass only

### FIRST-15: A language can be called fusional though no affixes share a host

Where: `engine/src/grammar/mod.rs:353`

Not seen in output.

Checked: code read

### FIRST-16: pair() gives up on a first sound if no vowel stands before the nearest second one

Where: `engine/src/history/sporadic.rs:77`

Checked: code read

### FIRST-17: mentions_tone and is_conditioned ignore Target::Pair

Where: `engine/src/phonology/rule.rs:1089, :1100`

Checked: code read

### FIRST-18: The viewer prints "from: null" in prosody changes

Where: `viewer/index.html:728`

Checked: code read

### FIRST-19: The stop hook's fingerprint leaves out snapshots and proptest regressions

Where: `.claude/hooks/rust-gate.sh:25`

Checked: code read

### FIRST-20: A doc comment on the wrong function, and "rooself"

Where: `publisher/src/writing_view.rs:962, engine/src/world/catalogue.rs:73`

Checked: code read

### FIRST-21: A gloss and the family name go into the LaTeX unescaped, so a hostile record could insert commands

Where: `publisher/templates/ (places not traced)`

Partial: the test over all fields was stopped early.

Checked: one partial run
