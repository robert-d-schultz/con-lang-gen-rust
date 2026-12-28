# Design

con-lang-gen turns one seed into a fictional language family and a typeset book about it, written as if by an English-speaking linguist who studied that family. The family has a proto-language, its daughters, and their daughters. Every form in the book comes from a mechanical, logged simulation, so the history it tells can be checked against the data.

This page has the aims and the decisions. How each part works is described in the pages listed in [README.md](README.md).

## Principles

- **Mechanical, not decorative.** Languages change only by explicit rules: sound laws, analogy, grammaticalization, borrowing. Every change is recorded with its conditions and examples.
- **Explainable.** Every claim in the book goes back to a fact in the record. Prose may vary; facts may not.
- **Reproducible.** The same seed, version and data give the same record and the same book, byte for byte, on every platform. The optional polish by a language model is the one exception, and is marked as such.
- **Plausible over exhaustive.** Choices follow typological frequencies, so that the output looks like real languages and not like a catalogue of every possibility. Rare things stay rare.
- **An academic voice.** The book reads like a monograph in historical linguistics, with tables, glossed examples, trees and a bibliography.

## Not aimed at

- **Rich worldbuilding.** The world is there to motivate splits, contact and rates of change. States and empires go deeper than the rest, since they decide so much about languages.
- **Complete typological coverage.**
- **An editor.** The viewer shows a record; nobody changes a language by hand.
- **A short book.** It may be as long as its contents need, over 300 pages for a typical family. Repetition is a fault; length is not.

## How it works

```mermaid
flowchart LR
  subgraph Engine
    T["Tree and world"] --> P["Proto-language"]
    P --> D["Diachronic engine,<br/>one run per branch"]
    D --> S["Sentences, names,<br/>romanization, writing"]
    S --> A["Comparison,<br/>scholarship"]
  end
  A --> R[("Family record<br/>(JSON)")]
  R --> B["Publisher:<br/>templates, fonts, TeX"] --> PDF
  R --> V["Viewer"]
```

The engine simulates the family and writes everything it decides into one JSON record. The publisher turns a record into LaTeX, fonts and a PDF. The viewer shows a record in the browser. The record is the only contract between them, and the publisher and viewer make no linguistic decision.

The engine draws the tree and the world first, then the proto-language, and then evolves each language from its parent. A branch is a run of epochs of 500 years. In each epoch sound laws, grammatical changes, replaced words and loans act on the forms the language has by then. What depends on the finished family (sentences, names, romanization, writing, the book's author and literature) comes afterwards.

## Decisions

Those that shape the code, with the reason for each.

**Every feature must be able to change.** It is generated in the proto-language, altered or lost on the branches, logged, and replayed from the log. A feature that only the proto-language can have is half done.

**The world is laid over the tree.** The tree's shape and dates are drawn first, and the world then gives each split a reason and a place. The other way round, every change to the world would disturb the tree's tuned distributions.

**The log is complete.** Replaying a branch's log on the parent gives the daughter exactly. The history chapters are therefore written from the log and never re-derived.

**Phonemes are found as an analyst would find them.** Sound laws act on pronunciation and don't decide what is a phoneme. A new sound is an allophone for as long as it can be predicted.

**A new layer gets random streams of its own.** Turning on one feature then doesn't reshuffle the rest of the family.

**True frequencies.** Harmony, gender or tonogenesis occur about as often as in the world, even if a given seed then shows little of a feature. Golden seeds are chosen so that the features turn up in some of them.

**Sources, or an admission.** A frequency comes from WALS or a named handbook. Where there is none, the data file calls it a guess.

**Tunable numbers live in `data/`,** as TOML read at run time, so that tuning needs no rebuild.

**The book goes from the known to the unknown:** from the living languages, through those known from writing, to the reconstructed ones. The forms it gives for the proto-language are the true ones. A simple comparative reconstruction is run as a check, and the book reports how far it agrees. What a scholar could not have known is only partly hidden; see [ISSUES.md](ISSUES.md).

**Say it only when it is so.** A language without harmony gets no sentence about harmony. Rare features should make languages differ, not make every chapter longer.

**Rust throughout.** Algebraic types suit features and rules, it is fast enough to simulate hundreds of families, and there is one toolchain. Rattle was considered for the engine and set aside, since it runs only on Linux and is unmaintained.

**The viewer is a static page** with no server and no engine code.

**Output is CC0.** Generated books and fonts are probably not copyrightable; CC0 removes the doubt. The code is MIT.

**Concepts come from a curated list,** not WordNet: about 600 meanings, nothing later than the Bronze Age.
