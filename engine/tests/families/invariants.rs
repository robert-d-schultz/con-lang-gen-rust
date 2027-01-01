//! The invariants of docs/TESTING.md, checked over many seeds.

use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::grammar::Lever;
use conlang_engine::grammar::construction::{Construction, Pattern};
use conlang_engine::grammar::terms::{Category, INCLUSIVE};
use conlang_engine::history::{History, Split, replay};
use conlang_engine::language::occurring_segments;
use conlang_engine::lexicon::LexemeId;
use conlang_engine::lexicon::catalogue::{AffixUse, Gram, PartOfSpeech};
use conlang_engine::names::is_real;
use conlang_engine::phonology::segment::{Segment, is_geminate};
use conlang_engine::phonology::tone::tones_of;
use conlang_engine::phonology::word::Word;
use conlang_engine::record::{Language, LanguageNode};
use conlang_engine::sentence::{GlossedMorph, Sentence, Token, Tree, WordClass, is_called_for};
use conlang_engine::{FamilyRecord, Seed, generate, proto_language};

use crate::records::{all_seeds, few};
use crate::threads::side_by_side;
use crate::{catalogue, each_seed, for_each_record, with_record};

/// How many seeds the invariants are checked over.
const SEEDS: u64 = 60;

/// How many seeds the replay is checked over: those whose families the other
/// tests make anyway. Its failures are rare, about one seed in sixty when
/// there was a fault, so after a change to the history of the languages it is
/// run over more, given in the environment as `REPLAY_SEEDS`.
fn replay_seeds() -> u64 {
    match std::env::var("REPLAY_SEEDS") {
        Ok(n) => n.parse().expect("REPLAY_SEEDS is a number"),
        Err(_) => few(crate::KEPT),
    }
}

fn records() -> Vec<&'static FamilyRecord> {
    crate::records(SEEDS)
}

#[test]
fn same_seed_gives_byte_identical_records() {
    let cat = catalogue();
    side_by_side(&[0, 1, 99, u64::MAX], |&seed| {
        let a = with_record(seed, |r| r.to_json().unwrap());
        let b = generate(Seed(seed), cat).to_json().unwrap();
        assert_eq!(a, b, "seed {seed}");
    });
}

#[test]
fn different_seeds_give_different_records() {
    let [a, b] = [1, 2].map(|seed| with_record(seed, |r| r.to_json().unwrap()));
    assert_ne!(a, b);
}

/// No language loses the last of a class of sounds that next to none is
/// without, except by a law that is meant to do it.
#[test]
fn inventories_stay_believable() {
    let data = &catalogue().sound_changes;
    let drastic = |name: &str| data.laws.iter().any(|l| l.drastic && l.name == name);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let sounds = |n: &LanguageNode| -> BTreeSet<Segment> {
                n.language.phonology.inventory.all().collect()
            };
            let before = sounds(node);
            for child in &node.children {
                let mut laws = child.history.iter().flat_map(|h| &h.sound_changes);
                let excused = laws.any(|c| drastic(&c.name));
                let after = sounds(child);
                let at = format!("seed {seed} {}: {after:?}", child.id);
                assert!(excused || data.believable(&before, &after), "{at}");
            }
        }
    }
}

/// Every alternation is shown by words that have it: their parts, joined,
/// differ from the word as the kind says, or their two pronunciations do.
#[test]
fn alternations_are_shown_by_their_examples() {
    use conlang_engine::alternation::AlternationKind as Kind;
    let mut seen = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            for a in &lang.alternations {
                let at = format!("seed {seed} {} {:?}", node.id, a.kind);
                assert!(!a.examples.is_empty(), "{at}");
                for e in &a.examples {
                    let stem = lang.lexicon.get(e.lexeme).expect("a known word");
                    let own = e.morphemes.iter().find(|m| m.gloss.is_empty());
                    let own = &own.expect("a stem").form.0;
                    let parts: usize = e.morphemes.iter().map(|m| m.form.0.len()).sum();
                    let whole = e.word.segments().len();
                    match a.kind {
                        Kind::Elision => assert_eq!(whole + 1, parts, "{at}"),
                        Kind::Epenthesis => assert_eq!(whole, parts + 1, "{at}"),
                        Kind::Allophonic { rule } => {
                            assert!(rule <= lang.phonology.allophony.len(), "{at}");
                            let [alone, affixed] = e.surfaces.as_ref().expect("surfaces");
                            let (alone, affixed) = (alone.segments(), affixed.segments());
                            let parts = e.morphemes.iter().take_while(|m| !m.gloss.is_empty());
                            let before: usize = parts.map(|m| m.form.0.len()).sum();
                            let kept = affixed[before..].starts_with(&alone);
                            assert!(!kept, "{at}: {alone:?} in {affixed:?}");
                        }
                        Kind::Harmony | Kind::FrozenHarmony => {
                            assert_eq!(a.examples.len(), 2, "{at}");
                            let affixes = |i: usize| -> Vec<_> {
                                let all = a.examples[i].morphemes.iter();
                                all.filter(|m| !m.gloss.is_empty()).collect()
                            };
                            assert_ne!(affixes(0), affixes(1), "{at}");
                        }
                        Kind::StemChange => assert_ne!(*own, stem.form.segments(), "{at}"),
                    }
                }
                let kind = match a.kind {
                    Kind::Allophonic { .. } => "allophonic",
                    Kind::Elision => "elision",
                    Kind::Epenthesis => "epenthesis",
                    Kind::Harmony | Kind::FrozenHarmony => "two shapes",
                    Kind::StemChange => "stem change",
                };
                seen.insert(kind);
            }
        }
    }
    for kind in ["allophonic", "elision", "epenthesis", "stem change"] {
        assert!(seen.contains(kind), "no {kind} in any family");
    }
}

/// Every node of the tree, parent before children.
fn nodes(node: &LanguageNode) -> Vec<&LanguageNode> {
    let mut out = vec![node];
    for c in &node.children {
        out.extend(nodes(c));
    }
    out
}

/// A language's example sentences and its telling of the parallel text.
fn sentences(lang: &Language) -> impl Iterator<Item = &Sentence> {
    lang.sentences.examples.iter().chain(&lang.sentences.text)
}

#[test]
fn every_form_satisfies_phonotactics() {
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let id = &node.id;
            let lang = &node.language;
            let pt = &lang.phonology.phonotactics;
            for l in &lang.lexicon.lexemes {
                assert!(
                    pt.word_ok(&l.form),
                    "seed {seed} {id}: /{}/ ({:?})",
                    l.form,
                    l.concepts
                );
            }
            if let Some(w) = &lang.grammar.syntax.question_particle {
                assert!(pt.word_ok(w), "seed {seed} {id}: question particle /{w}/");
            }
            for p in &lang.grammar.paradigms {
                for c in &p.cells {
                    for w in &c.words {
                        assert!(pt.word_ok(w), "seed {seed} {id}: paradigm form /{w}/");
                    }
                }
            }
            for s in sentences(lang) {
                for w in &s.words {
                    let form = &w.word;
                    assert!(pt.word_ok(form), "seed {seed} {id} {}: /{form}/", s.id);
                }
            }
        }
    }
}

#[test]
fn inventory_is_exactly_the_occurring_segments() {
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let id = &node.id;
            let lang = &node.language;
            let inventory: BTreeSet<_> = lang.phonology.inventory.all().collect();
            let occurring = occurring_segments(&lang.lexicon, &lang.grammar, &lang.formation);
            assert_eq!(inventory, occurring, "seed {seed} {id}");
            let pt = &lang.phonology.phonotactics;
            assert!(
                inventory.contains(&pt.epenthetic_vowel),
                "seed {seed} {id}: epenthetic vowel"
            );
        }
    }
}

/// A geminate of the proto-language stands between vowels, and no affix has
/// one.
#[test]
fn geminates_stand_between_vowels() {
    let mut seen = 0;
    for (seed, r) in records().iter().enumerate() {
        let lang = &r.root.language;
        for l in &lang.lexicon.lexemes {
            let segs = l.form.segments();
            for (i, _) in segs.iter().enumerate().filter(|(_, s)| is_geminate(**s)) {
                seen += 1;
                let vowel = |j: usize| segs.get(j).is_some_and(|s| s.is_vowel());
                assert!(
                    i > 0 && vowel(i - 1) && vowel(i + 1),
                    "seed {seed}: {}",
                    l.form
                );
            }
        }
        for e in &lang.grammar.morphology.exponents {
            assert!(!e.form.0.iter().any(|s| is_geminate(*s)), "seed {seed}");
        }
    }
    assert!(seen > 0, "some seed has geminates");
}

/// The phoneme counts add up, and the two words of each minimal pair differ
/// in exactly the one segment, tone or place of stress it is given for.
#[test]
fn minimal_pairs_differ_in_one_thing() {
    use conlang_engine::statistics::Contrast;
    let mut seen = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let s = &lang.statistics;
            let lengths = lang.lexicon.lexemes.iter().map(|l| l.form.segments().len());
            assert_eq!(s.total as usize, lengths.sum::<usize>(), "seed {seed}");
            for p in &s.pairs {
                let at = format!("seed {seed} {}: {p:?}", node.id);
                let [a, b] = p
                    .words
                    .map(|id| &lang.lexicon.get(id).expect("a word").form);
                let (x, y) = (a.segments(), b.segments());
                let tones = |w: &conlang_engine::phonology::word::Word| {
                    w.syllables.iter().map(|s| s.tone).collect::<Vec<_>>()
                };
                let (s, t) = (tones(a), tones(b));
                if let Some([one, other]) = p.sounds {
                    assert!(x.contains(&one) && y.contains(&other), "{at}");
                }
                if !p.exact {
                    continue;
                }
                seen.insert(p.contrast);
                assert_eq!((x.len(), s.len()), (y.len(), t.len()), "{at}");
                let sounds: Vec<_> = x.iter().zip(&y).filter(|(a, b)| a != b).collect();
                let tones: Vec<_> = s.iter().zip(&t).filter(|(a, b)| a != b).collect();
                let stress = usize::from(a.stress != b.stress);
                assert_eq!(sounds.len() + tones.len() + stress, 1, "{at}");
                match (p.sounds, p.tones) {
                    (Some([one, other]), _) => assert_eq!(sounds, [(&one, &other)], "{at}"),
                    (_, Some([one, other])) => {
                        assert_eq!(tones, [(&Some(one), &Some(other))], "{at}");
                    }
                    _ => assert_eq!((p.contrast, stress), (Contrast::Stress, 1), "{at}"),
                }
            }
        }
    }
    for c in [Contrast::Voicing, Contrast::Tone, Contrast::VowelHeight] {
        assert!(seen.contains(&c), "no minimal pair for {c:?}");
    }
}

/// Each word's form after the last law or sporadic change that touched it.
fn last_forms(history: &History) -> std::collections::BTreeMap<LexemeId, &Word> {
    let steps = history.word_steps().into_iter();
    steps.map(|s| (s.lexeme, s.after)).collect()
}

/// A few words of a language break the laws, each once in its history, and
/// never by a sound the language did not have.
#[test]
fn sporadic_changes_strike_few_words() {
    use conlang_engine::history::SporadicKind;
    let most = catalogue().sound_changes.sporadic.most_per_mille;
    let mut kinds = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        let all = nodes(&record.root).into_iter();
        for (parent, node) in all.flat_map(|p| p.children.iter().map(move |c| (p, c))) {
            let phonemes: BTreeSet<_> = parent.language.phonology.inventory.all().collect();
            let history = node.history.as_ref().expect("history");
            let changes = &history.sporadic_changes;
            let at = format!("seed {seed} {}", node.id);
            let words = node.language.lexicon.lexemes.len() + history.lexical_changes.len();
            let eased = |k: SporadicKind| matches!(k, SporadicKind::Anaptyxis { .. });
            let free = changes.iter().filter(|c| !eased(c.change)).count();
            assert!(free <= words * most / 1000 + 1, "{at}");
            let struck: BTreeSet<LexemeId> = changes.iter().map(|c| c.lexeme).collect();
            assert_eq!(struck.len(), changes.len(), "{at}: a word struck twice");
            for i in &history.interactions {
                assert!(i.lexemes.iter().all(|l| !struck.contains(l)), "{at}");
            }
            for c in changes {
                let (before, after) = (c.before.segments(), c.after.segments());
                match c.change {
                    SporadicKind::Haplology => assert_eq!(before.len(), after.len() + 2, "{at}"),
                    SporadicKind::Anaptyxis { vowel } => {
                        assert!(
                            before.len() < after.len() && phonemes.contains(&vowel),
                            "{at}"
                        );
                    }
                    _ => assert_eq!(before.len(), after.len(), "{at}"),
                }
                // An allophone is not free to turn up elsewhere. (The sound
                // that did move may have an allophone in its new place.)
                if c.change == SporadicKind::Exchange {
                    let liquid = |s: &Segment| s.consonant().is_some_and(|c| c.is_liquid());
                    let moved = before.iter().zip(&after).filter(|(b, a)| b != a);
                    let mut liquids = moved.map(|(b, _)| b).filter(|b| liquid(b));
                    assert!(liquids.all(|b| phonemes.contains(b)), "{at}");
                }
                kinds.insert(c.change.label());
            }
        }
    }
    assert_eq!(kinds.len(), 4, "{kinds:?}");
}

/// Replaying a node's change log from its parent reproduces the node, and
/// the log's last form of each lexeme is the node's form.
fn check_replay(seed: u64, record: &FamilyRecord) {
    for parent in nodes(&record.root) {
        let before = parent.language.grown();
        for child in &parent.children {
            let id = &child.id;
            let history = child.history.as_ref().expect("a child has a history");
            let lang = &child.language;
            let grown = lang.grown();
            for t in &catalogue().sentences.examples {
                let there = lang.sentences.examples.iter().any(|s| s.id == t.id);
                let called_for = is_called_for(&grown, t);
                assert_eq!(there, called_for, "seed {seed} {id}: {}", t.id);
            }
            let replayed = replay(
                &before,
                history,
                &lang.phonology.phonotactics,
                &lang.phonology.prosody,
            );
            assert_eq!(replayed.grammar, lang.grammar, "seed {seed} {id}");
            for l in parent.language.lexicon.lexemes.iter() {
                if let Some(now) = lang.lexicon.get(l.id) {
                    let at = format!("seed {seed} {id}: {}", now.form);
                    assert_eq!(replayed.genders.get(&l.id), now.gender.as_ref(), "{at}");
                    assert_eq!(replayed.classes.get(&l.id), now.class.as_ref(), "{at}");
                    let mut conversions = history.conversions.iter();
                    let converted = conversions.find(|c| c.lexeme == l.id);
                    let pos = converted.map_or(l.pos, |c| c.to);
                    assert_eq!(pos, now.pos, "{at}");
                }
            }
            check_tones(seed, child);
            let replayed = replayed.lexemes;
            assert_eq!(replayed.len(), lang.lexicon.lexemes.len());
            for ((rid, form), l) in replayed.iter().zip(&lang.lexicon.lexemes) {
                assert_eq!(*rid, l.id, "seed {seed} {id}");
                assert_eq!(form.as_ref(), Some(&l.form), "seed {seed} {id}");
            }
            // The words as the changes left them, with sounds that are
            // still allophones mapped back to their phonemes.
            let last = last_forms(history);
            let phonemic = |w: &Word| history.phonemic(&w.segments());
            let has_stress = parent.language.phonology.prosody.stress.is_some();
            for change in &history.sound_changes {
                assert!(!change.affected.is_empty(), "seed {seed} {id}: idle law");
                for a in &change.affected {
                    // Stress outlives the vowel that bore it.
                    for w in [&a.before, &a.after] {
                        assert_eq!(w.stress.is_some(), has_stress, "seed {seed} {id}: {w}");
                    }
                    // A law may change nothing but the tones.
                    assert_ne!(a.before, a.after, "seed {seed} {id}: idle");
                }
            }
            for l in &lang.lexicon.lexemes {
                if let Some(p) = last.get(&l.id) {
                    assert_eq!(
                        phonemic(p),
                        l.form.segments(),
                        "seed {seed} {id}: {:?}",
                        l.id
                    );
                }
                if let Some(w) = last.get(&l.id) {
                    // An inserted vowel gets its tone at the end.
                    for (was, is) in tones_of(w).into_iter().zip(tones_of(&l.form)) {
                        assert!(was.is_none() || was == is, "seed {seed} {id}: {}", l.form);
                    }
                }
            }
            let names: BTreeSet<&str> = history
                .sound_changes
                .iter()
                .map(|c| c.name.as_str())
                .collect();
            assert_eq!(names.len(), history.sound_changes.len(), "a law repeats");
        }
    }
}

#[test]
fn replaying_the_log_reproduces_the_daughter() {
    for_each_record(0..replay_seeds(), check_replay);
}

/// In these a rule of the parent's showed only in words that a sporadic
/// change struck or that came late, and was missing from the log.
#[test]
fn a_rule_that_shows_in_irregular_words_only_is_logged() {
    for_each_record(974..975, check_replay);
    for_each_record(1159..1160, check_replay);
}

/// What became of the new sounds of the laws and of the parent's rules.
fn splits_of(history: &History) -> impl Iterator<Item = &Split> {
    let own = history.sound_changes.iter().flat_map(|c| &c.splits);
    own.chain(history.inherited.iter().flat_map(|i| &i.splits))
}

/// The allophonic rules that the log accounts for turn each daughter form
/// back into exactly the sounds the laws left it with.
#[test]
fn allophony_gives_back_the_laws_output() {
    use conlang_engine::phonology::allophony::surface;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root).into_iter().skip(1) {
            let history = node.history.as_ref().expect("history");
            let phonology = &node.language.phonology;
            let changes = &history.sound_changes;
            let mut rules = phonology.allophony.clone();
            rules.retain(|r| {
                let mut whole = history.inherited.iter().filter(|i| i.is_allophonic());
                let mut laws = changes.iter().filter(|c| c.is_allophonic());
                whole.any(|i| i.rule == r.rule)
                    || laws.any(|c| c.rules.contains(&r.rule))
                    || splits_of(history).any(|s| s.is_allophonic() && s.rules.contains(&r.rule))
            });
            let last = last_forms(history);
            for l in &node.language.lexicon.lexemes {
                if let Some(after) = last.get(&l.id) {
                    let said =
                        surface(&rules, &phonology.phonotactics, &phonology.prosody, &l.form);
                    assert_eq!(
                        said.segments(),
                        after.segments(),
                        "seed {seed} {}: {}",
                        node.id,
                        l.form
                    );
                }
            }
        }
    }
}

/// A rule that lives on as it was takes in the sounds that came up after it:
/// where it made [ã] of /a/, no [ãː] that it would make of /aː/ is a phoneme.
#[test]
fn a_living_rule_takes_in_later_sounds() {
    let of = |record: &FamilyRecord, seed: u64| {
        for node in nodes(&record.root).into_iter().skip(1) {
            let history = node.history.as_ref().expect("history");
            let phonology = &node.language.phonology;
            let frame = phonology.word_frame();
            let inventory = &phonology.inventory;
            let phonemes = || inventory.vowels.iter().chain(&inventory.consonants);
            // Rules that ask for stress would need more than the sounds.
            let alive = (history.inherited.iter()).filter(|i| i.is_allophonic());
            for i in alive.filter(|i| !i.rule.mentions_stress()) {
                for &source in phonemes() {
                    let Some(rule) = i.rule.for_sound(source) else {
                        continue;
                    };
                    let Some(Some(new)) = rule.context_free_effect(source) else {
                        continue;
                    };
                    if new == source || !phonemes().any(|s| *s == new) {
                        continue;
                    }
                    let by_rule = node.language.lexicon.lexemes.iter().all(|l| {
                        let said: Vec<Segment> = l.form.segments();
                        let back = |s: &Segment| if *s == new { source } else { *s };
                        let plain: Vec<Segment> = said.iter().map(back).collect();
                        rule.apply_in(&plain, frame) == said
                    });
                    assert!(
                        !by_rule,
                        "seed {seed} {}: {new:?} is {source:?} by \"{}\"",
                        node.id, i.name
                    );
                }
            }
        }
    };
    for (seed, record) in records().iter().enumerate() {
        of(record, seed as u64);
    }
    // Five long nasal vowels came up so in this one.
    of(&generate(Seed(905), catalogue()), 905);
}

/// The syntax puts negation on the side of the verb where the morphology
/// marks it.
#[test]
fn syntax_and_morphology_agree_on_negation() {
    use conlang_engine::grammar::Lever;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let g = &node.language.grammar;
            if let Some(before) = g.morphology.negates_before() {
                let id = &node.id;
                assert_eq!(
                    g.syntax.is(Lever::NegationBeforeVerb),
                    before,
                    "seed {seed} {id}"
                );
            }
        }
    }
}

/// Of two uses of a verb, with an object and without one, each has the mark
/// that the pattern gives it, and no other.
#[test]
fn pairs_of_verbs_are_marked_by_their_pattern() {
    use conlang_engine::grammar::construction::{Construction, Pattern};
    let mut seen = BTreeMap::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let pattern = lang.grammar.syntax.pattern(Construction::VerbPairs);
            let pattern = pattern.expect("one verb for both is always open");
            let mut all = lang.sentences.examples.iter();
            let Some(s) = all.find(|s| s.id == "verb_pair") else {
                continue;
            };
            let at = format!("seed {seed} {}: {pattern:?}, {}", node.id, s.translation);
            let morphs = || s.words.iter().flat_map(|w| &w.morphs);
            let marks = |gram: &str| {
                // A backslash stands before what a change of the stem marks.
                let shown = morphs().filter(|m| m.gloss.split(['.', '\\']).any(|g| g == gram));
                shown.count()
            };
            let caused = usize::from(pattern == Pattern::Causative);
            assert_eq!(marks("CAUS"), caused, "{at}");
            let passive = pattern == Pattern::Anticausative;
            assert!(marks("PASS") > 0 || !passive, "{at}");
            assert!(marks("PASS") == 0 || passive, "{at}");
            // Two different words, neither of which stands twice.
            if pattern == Pattern::TwoRoots {
                let id = |c: &str| lang.lexicon.for_concept(c).map(|l| l.id);
                let said = |c: &str| s.words.iter().any(|w| w.lexeme == id(c));
                let both = |a: &str, b: &str| id(a).is_some() && said(a) && said(b);
                let two = both("burn", "burn_tr") || both("break", "break_tr");
                assert!(two, "{at}");
            }
            *seen.entry(pattern).or_insert(0) += 1;
        }
    }
    assert!(seen.len() == 4 && seen.values().all(|n| *n > 5), "{seen:?}");
}

/// Each value of tense, aspect, mood and evidentiality that can be heard on
/// most verbs is said in some example.
#[test]
fn examples_show_every_value_of_the_verb() {
    use conlang_engine::grammar::terms::Category;
    use conlang_engine::lexicon::catalogue::Gram;
    let mut seen = BTreeMap::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let m = &lang.grammar.morphology;
            for c in [
                Category::Tense,
                Category::Aspect,
                Category::Mood,
                Category::Evidentiality,
            ] {
                let values = m.system(c).map_or(&[][..], |s| &s.values[1..]);
                let heard = |g: &&Gram| {
                    let mut all = m.exponents.iter().filter(|e| e.class.is_none());
                    all.any(|e| {
                        let own = || e.categories.iter().zip(&e.grams);
                        // Fused with another marked value it may be heard
                        // in that one alone.
                        let plain = |k: Category, v: &Gram| {
                            m.system(k).is_some_and(|s| s.values.first() == Some(v))
                        };
                        e.is_overt()
                            && own().any(|(k, v)| *k == c && v == *g)
                            && own().all(|(k, v)| *k == c || plain(*k, v))
                    })
                };
                for g in values.iter().filter(heard) {
                    let mut all = lang.sentences.examples.iter();
                    let shown = all.any(|s| has_gloss(&s.words, &g.0));
                    assert!(shown, "seed {seed} {}: {g}", node.id);
                    *seen.entry(g.0.clone()).or_insert(0) += 1;
                }
            }
        }
    }
    let all = [
        "PST", "FUT", "REM", "REC", "PFV", "HAB", "PROG", "SBJV", "IRR", "OPT", "REP", "INFR",
        "NVIS",
    ];
    for g in all {
        assert!(seen.contains_key(g), "no language has {g}: {seen:?}");
    }
}

/// Where negation has two parts, one stands on each side of the verb, and the
/// word that negates is the one the grammar names.
#[test]
fn two_negators_stand_around_the_verb() {
    use conlang_engine::grammar::Lever;
    use conlang_engine::grammar::terms::Category;
    let mut seen = 0;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let syntax = &lang.grammar.syntax;
            let Some(second) = &syntax.second_negator else {
                continue;
            };
            let at = format!("seed {seed} {}", node.id);
            let id = |c: &str| lang.lexicon.for_concept(c).map(|l| l.id);
            let mut all = lang.sentences.examples.iter();
            let s = all.find(|s| s.id == "negation").expect("always there");
            let verb = slot(lang, s, "v");
            let place = |c: &str| {
                let is = |w: &Token| {
                    w.lexeme.is_some() && w.lexeme == id(c) && w.morphs[0].gloss == "NEG"
                };
                s.words.iter().position(is)
            };
            let after = place(&second.0).expect("the second negator") > verb;
            assert_eq!(after, syntax.is(Lever::NegationBeforeVerb), "{at}");
            if lang.grammar.morphology.system(Category::Negation).is_none() {
                let first = syntax.negator.as_ref().map_or("not", |c| &c.0);
                let first = place(first).expect("the first negator") > verb;
                assert_ne!(first, after, "{at}");
            }
            seen += 1;
        }
    }
    assert!(seen > 0, "no language negates twice");
}

/// A marker that goes over to another value leaves the old one, and the new
/// one is there with it at least until the grammar changes again.
#[test]
fn a_marker_takes_its_form_to_its_new_value() {
    use conlang_engine::history::GrammarEvent;
    let mut kinds = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let Some(h) = &node.history else { continue };
            let Some((last, before)) = h.grammar_changes.split_last() else {
                continue;
            };
            for c in before.iter().chain([last]) {
                if let GrammarEvent::ValueShifted { from, to, .. } = &c.event {
                    kinds.insert((from.0.clone(), to.0.clone()));
                }
            }
            let GrammarEvent::ValueShifted {
                category,
                from,
                into,
                to,
                unmarked,
                dropped,
            } = &last.event
            else {
                continue;
            };
            let at = format!("seed {seed} {}: {from} > {to}", node.id);
            let morphology = &node.language.grammar.morphology;
            assert!(!morphology.has(*category, from), "{at}");
            let system = morphology.system(*into).expect("the new category");
            assert!(system.values[1..].contains(to), "{at}");
            let given_up = dropped.as_ref().is_some_and(|g| system.values.contains(g));
            assert!(!given_up, "{at}");
            if let Some(name) = unmarked {
                assert_eq!(system.values.first(), Some(name), "{at}");
            }
        }
    }
    let past = kinds.contains(&("PFV".to_owned(), "PST".to_owned()));
    assert!(past, "no perfective became a past: {kinds:?}");
}

/// What the grammar says it marks, it has forms for: question particles
/// and affixes, alignment, a negative particle that is the word for 'not',
/// and both pronouns where verbs tell two kinds of 'we' apart.
#[test]
fn grammatical_statements_have_forms() {
    use conlang_engine::grammar::CategorySystem;
    use conlang_engine::grammar::terms::{Alignment, PolarQuestion};
    for (seed, record) in records().iter().enumerate() {
        let not = |n: &LanguageNode| n.language.lexicon.for_concept("not").map(|l| l.id);
        for node in nodes(&record.root) {
            let at = format!("seed {seed} {}", node.id);
            let g = &node.language.grammar;
            let has = |c: Category| g.morphology.categories.iter().any(|s| s.category == c);
            let question = g.syntax.polar_question;
            assert_eq!(
                g.syntax.question_particle.is_some(),
                question == PolarQuestion::Particle,
                "{at}"
            );
            assert_eq!(
                has(Category::Interrogative),
                question == PolarQuestion::VerbMorphology,
                "{at}"
            );
            let case = has(Category::Case) || has(Category::PronounCase);
            let agreement = has(Category::Agreement);
            match g.syntax.alignment {
                Alignment::Ergative => assert!(case, "{at}"),
                Alignment::Accusative => assert!(case || agreement, "{at}"),
                // Case may be left for other roles, if subject and object
                // have come to share theirs.
                Alignment::Neutral => {
                    let systems = &g.morphology.categories;
                    let case = systems.iter().find(|s| s.category == Category::Case);
                    let tells =
                        |s: &CategorySystem| s.values.iter().any(|v| v.0 == "ERG" || v.0 == "ACC");
                    assert!(!case.is_some_and(tells) && !agreement, "{at}");
                }
            }
            let inclusive = node.language.lexicon.for_concept("we_incl");
            // The pronouns outlive the verb's agreement.
            assert!(inclusive.is_some() || !g.has_clusivity(), "{at}");
            if g.negates_by_particle() {
                assert_eq!(not(node), not(&record.root), "{at}");
            }
        }
        let proto = &record.root.language;
        let inclusive = proto.lexicon.for_concept("we_incl");
        assert!(
            inclusive.is_some() || !proto.grammar.has_clusivity(),
            "seed {seed}"
        );
        if proto.grammar.negates_by_particle() {
            let word = proto.lexicon.for_concept("not").expect("a core concept");
            let exponents = &proto.grammar.morphology.exponents;
            let negative = exponents.iter().find(|e| e.grams[0].0 == "NEG");
            let negative = negative.expect("a negative particle");
            assert_eq!(negative.form.0, word.form.segments(), "seed {seed}");
        }
    }
}

/// However the grammar changes, its parts agree: every category has a
/// contrast, a place for each value in the paradigms and an exponent for
/// each marked one; every exponent belongs to values the language has; and
/// the type and expression are what the exponents show.
#[test]
fn a_changed_grammar_is_still_whole() {
    use conlang_engine::grammar::terms::MorphType;
    use conlang_engine::grammar::{Expression, Role};
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let at = format!("seed {seed} {}", node.id);
            let g = &node.language.grammar;
            let m = &g.morphology;
            let mut names = BTreeSet::new();
            for s in &m.categories {
                let c = s.category;
                assert!(names.insert(c), "{at}: two systems of {c:?}");
                assert!(s.values.len() > 1, "{at}: {c:?} has no contrast");
                let values: BTreeSet<_> = s.values.iter().collect();
                assert_eq!(values.len(), s.values.len(), "{at}: {c:?} repeats a value");
                let own = m.exponents.iter().filter(|e| e.categories.contains(&c));
                let marked: BTreeSet<_> = own
                    .clone()
                    .flat_map(|e| e.categories.iter().zip(&e.grams))
                    .filter(|(x, _)| **x == c)
                    .map(|(_, v)| v)
                    .collect();
                assert!(marked.is_subset(&values), "{at}: {c:?} {marked:?}");
                assert!(
                    s.values[1..].iter().all(|v| marked.contains(v)),
                    "{at}: {c:?} {values:?} but {marked:?}"
                );
                let overt: BTreeSet<bool> = own
                    .filter(|e| !e.form.0.is_empty())
                    .map(|e| e.placement.is_particle())
                    .collect();
                match s.expression {
                    Expression::Affix => assert!(!overt.contains(&true), "{at}: {c:?}"),
                    Expression::Particle => assert!(!overt.contains(&false), "{at}: {c:?}"),
                    Expression::Mixed => assert!(!overt.is_empty(), "{at}: {c:?}"),
                }
                let shown = g.paradigms.iter();
                let shown = shown.filter(|p| p.host == s.host && c.is_of(p.person));
                assert!(shown.clone().count() > 0, "{at}: no paradigm of {c:?}");
                for p in shown {
                    let i = m.categories_of(p.host, p.person);
                    let i = i.iter().position(|x| x.category == c).expect("listed");
                    let cells: BTreeSet<_> = p.cells.iter().map(|c| &c.grams[i]).collect();
                    assert_eq!(cells, values, "{at}: {c:?} of {:?}", p.lexeme);
                }
            }
            for e in &m.exponents {
                assert!(
                    e.categories.iter().all(|c| names.contains(c)),
                    "{at}: {e:?}"
                );
                assert_eq!(e.categories.len(), e.grams.len(), "{at}");
            }
            let affixal = m
                .categories
                .iter()
                .any(|s| s.expression != Expression::Particle);
            assert_eq!(m.kind == MorphType::Isolating, !affixal, "{at}");
            for p in &g.paradigms {
                assert!(node.language.lexicon.get(p.lexeme).is_some(), "{at}");
                let cells: BTreeSet<_> = p.cells.iter().map(|c| &c.grams).collect();
                assert_eq!(cells.len(), p.cells.len(), "{at}: a cell twice");
                let width = m.categories_of(p.host, p.person).len();
                assert!(p.cells.iter().all(|c| c.grams.len() == width), "{at}");
            }
            let words = g.syntax.clause().words();
            let object = words.iter().position(|r| *r == Role::Object);
            let verb = words.iter().position(|r| *r == Role::Verb);
            assert_eq!(g.syntax.order().is_ov(), object < verb, "{at}");
            for (lever, s) in g.syntax.levers() {
                let niches: BTreeSet<_> = s.exceptions.iter().collect();
                assert_eq!(niches.len(), s.exceptions.len(), "{at}: {lever:?}");
                // The commoner of two settings is the one the language has.
                assert!(s.rival.as_ref().is_none_or(|r| r.share <= 50), "{at}");
            }
        }
    }
}

/// A branch does not go to and fro: what it has given up of its own accord
/// does not come back on it, and a new order lasts for a while.
#[test]
fn no_branch_goes_to_and_fro() {
    use conlang_engine::history::{Cause, GrammarEvent};
    let cat = conlang_engine::data::Catalogue::load_default().expect("data loads");
    let rest = cat.grammar_change.drift.rest;
    for (seed, r) in records().iter().enumerate() {
        for node in r.root.nodes() {
            let Some(h) = &node.history else { continue };
            let at = format!("seed {seed}, {}", node.id);
            let log = &h.grammar_changes;
            for (i, c) in log.iter().enumerate() {
                let before = &log[..i];
                match &c.event {
                    GrammarEvent::PatternChanged {
                        construction,
                        to: Some(to),
                        ..
                    } if c.cause == Cause::Drift => {
                        let left = |x: &GrammarEvent| {
                            matches!(x, GrammarEvent::PatternChanged { construction: k, from, .. }
                                if k == construction && from.as_ref() == Some(to))
                        };
                        assert!(!before.iter().any(|x| left(&x.event)), "{at}: {c:?}");
                    }
                    GrammarEvent::RivalWon { lever, .. } => {
                        // One at odds with the verb and object goes when it must.
                        let mut won = before.iter().rev().filter(
                            |x| matches!(&x.event, GrammarEvent::RivalWon { lever: l, .. } if l == lever),
                        );
                        let lasted = won.next().map(|x| x.date_bp - c.date_bp);
                        let forced = c.cause == Cause::Harmony;
                        assert!(forced || lasted.is_none_or(|y| y >= rest), "{at}: {c:?}");
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Every marker made from a word has that word's etymon somewhere above:
/// the word was in use when the marker arose.
#[test]
fn etymologies_name_real_words() {
    fn check(seed: usize, node: &LanguageNode, known: &BTreeSet<u32>) {
        let mut known = known.clone();
        known.extend(node.language.lexicon.lexemes.iter().map(|l| l.id.0));
        if let Some(h) = &node.history {
            known.extend(h.lexical_changes.iter().map(|c| c.new.0));
        }
        for e in &node.language.grammar.morphology.exponents {
            let known = e
                .source
                .as_ref()
                .is_none_or(|s| known.contains(&s.lexeme.0));
            assert!(known, "seed {seed} {}: {:?}", node.id, e.source);
        }
        for c in &node.children {
            check(seed, c, &known);
        }
    }
    for (seed, record) in records().iter().enumerate() {
        check(seed, &record.root, &BTreeSet::new());
    }
}

/// Only surface forms have secondary stress; it is where the language's
/// rhythm puts it, and enough words have it. The log accounts for every
/// difference from the parent.
#[test]
fn secondary_stress_follows_the_rhythm() {
    use conlang_engine::history::ProsodyChange as Change;
    let min = catalogue().phonology.prosody.rhythm.min_words;
    let (mut with, mut without) = (0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let secondary = lang.phonology.prosody.secondary;
            let mut shown = 0;
            for l in &lang.lexicon.lexemes {
                assert!(l.form.secondary.is_empty(), "seed {seed}: {}", l.form);
                let surface = &lang.renderings[&l.id.0].surface;
                let said = surface.as_ref().unwrap_or(&l.form);
                let due = secondary
                    .zip(said.stress)
                    .map(|(r, main)| r.syllables(said.len(), main));
                assert_eq!(
                    said.secondary,
                    due.unwrap_or_default(),
                    "seed {seed}: {said}"
                );
                shown += usize::from(!said.secondary.is_empty());
            }
            match secondary {
                Some(_) => with += 1,
                None => without += 1,
            }
            assert!(
                secondary.is_none() || shown > 0,
                "seed {seed} {}: {shown} of {min}",
                node.id
            );
        }
        for parent in nodes(&record.root) {
            for child in &parent.children {
                let mut now = parent.language.phonology.prosody.secondary;
                let history = child.history.as_ref().expect("history");
                for c in &history.prosody_changes {
                    now = match c {
                        Change::SecondaryStressArose { rhythm } => Some(*rhythm),
                        Change::SecondaryStressLost => None,
                        Change::SecondaryStressShifted { from, to } => {
                            assert_eq!(now, Some(*from));
                            Some(*to)
                        }
                        _ => now,
                    };
                }
                assert_eq!(
                    now, child.language.phonology.prosody.secondary,
                    "seed {seed}"
                );
            }
        }
    }
    assert!(with > 0 && without > 0);
}

/// A tonal language has at most two tone rules, each of which changes some
/// words; a language without tone has none. The log accounts for every
/// difference from the parent.
#[test]
fn tone_rules_act_and_are_logged() {
    use conlang_engine::history::ProsodyChange as Change;
    use conlang_engine::phonology::tone::MAX_RULES;
    let mut fates = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let p = &lang.phonology.prosody;
            assert!(p.tone_rules.len() <= MAX_RULES);
            assert!(!p.tones.is_empty() || p.tone_rules.is_empty());
            let words: Vec<_> = lang
                .lexicon
                .lexemes
                .iter()
                .map(|l| tones_of(&l.form))
                .collect();
            for r in &p.tone_rules {
                assert!(
                    r.rule.words_changed(&words) > 0,
                    "seed {seed} {}: {}",
                    node.id,
                    r.name
                );
            }
            for child in &node.children {
                let mut now = p.tone_rules.clone();
                for c in &child.history.as_ref().expect("history").prosody_changes {
                    match c {
                        Change::ToneRuleArose { rule } => {
                            fates.insert("arose");
                            now.push(rule.clone());
                        }
                        Change::ToneRuleLost { rule } => {
                            fates.insert("lost");
                            now.retain(|r| r != rule);
                        }
                        Change::ToneRuleFrozen { rule } => {
                            fates.insert("frozen");
                            now.retain(|r| r != rule);
                        }
                        _ => {}
                    }
                }
                assert_eq!(
                    now, child.language.phonology.prosody.tone_rules,
                    "seed {seed}"
                );
            }
        }
    }
    assert_eq!(fates.len(), 3, "{fates:?}");
}

/// A tonal language has a tone on every syllable, and exactly the tones its
/// words have; another has none.
fn check_tones(seed: u64, node: &LanguageNode) {
    let lang = &node.language;
    let tones = &lang.phonology.prosody.tones;
    let at = format!("seed {seed} {}", node.id);
    assert_ne!(tones.len(), 1, "{at}: one tone is none");
    let cells = lang.grammar.paradigms.iter().flat_map(|p| &p.cells);
    let words = lang.lexicon.lexemes.iter().map(|l| &l.form);
    let mut met = BTreeSet::new();
    for w in words.chain(cells.flat_map(|c| &c.words)) {
        for s in &w.syllables {
            assert_eq!(s.tone.is_some(), !tones.is_empty(), "{at}: {w}");
            met.extend(s.tone);
        }
    }
    met.extend(
        lang.grammar
            .syntax
            .question_particle
            .iter()
            .flat_map(|w| w.syllables.iter().filter_map(|s| s.tone)),
    );
    assert_eq!(met.into_iter().collect::<Vec<_>>(), *tones, "{at}");
    for e in &lang.grammar.morphology.exponents {
        assert!(e.tones.iter().all(|t| tones.contains(t)), "{at}");
    }
}

/// The log accounts for every difference of the tones from the parent's, and
/// tones are born over the seeds.
#[test]
fn tones_come_and_go_with_the_laws() {
    use conlang_engine::history::ProsodyChange as Change;
    let mut fates = BTreeSet::new();
    for record in records() {
        for parent in nodes(&record.root) {
            for child in &parent.children {
                let history = child.history.as_ref().expect("history");
                let mut now = parent.language.phonology.prosody.tones.clone();
                for c in &history.prosody_changes {
                    match c {
                        Change::TonesArose { tones, .. } => {
                            assert!(now.is_empty());
                            now.clone_from(tones);
                            fates.insert("arose");
                        }
                        Change::TonesLost { .. } => {
                            now.clear();
                            fates.insert("lost");
                        }
                        Change::TonesChanged { from, to, .. } => {
                            assert_eq!(now, *from);
                            now.clone_from(to);
                        }
                        _ => {}
                    }
                }
                assert_eq!(now, child.language.phonology.prosody.tones, "{}", child.id);
            }
        }
    }
    assert!(fates.contains("arose"), "{fates:?}");
}

/// Stress that comes to fall by another rule does so in every word, and a
/// language always has stress or tone.
#[test]
fn stress_shifts_reach_every_word() {
    use conlang_engine::history::ProsodyChange as Change;
    let (mut shifts, mut levelled) = (0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root).into_iter().skip(1) {
            let at = format!("seed {seed} {}", node.id);
            let lang = &node.language;
            let prosody = &lang.phonology.prosody;
            assert!(
                prosody.stress.is_some() || !prosody.tones.is_empty(),
                "{at}"
            );
            let history = node.history.as_ref().expect("history");
            for c in &history.prosody_changes {
                let to = match c {
                    Change::StressShifted { from, to } => {
                        shifts += 1;
                        assert_ne!(from, to, "{at}");
                        *to
                    }
                    Change::StressLevelled { rule, .. } => {
                        levelled += 1;
                        Some(*rule)
                    }
                    _ => continue,
                };
                assert_eq!(to, prosody.stress, "{at}");
                for l in &lang.lexicon.lexemes {
                    let want = prosody.stress_position(&l.form, None);
                    assert_eq!(l.form.stress, want, "{at}: {}", l.form);
                }
            }
        }
    }
    assert!(shifts > 0 && levelled > 0);
}

/// Where a language has vowel harmony, every root and every inflected word
/// has vowels of one set, and an affix the shape for its stem's. A language
/// that lost it or came to have it says so in its log, and one that lost it
/// lists the words that still take second shapes.
#[test]
fn harmony_holds_or_is_logged_as_lost() {
    use conlang_engine::history::{GrammarChange, GrammarEvent as Event};
    use conlang_engine::phonology::catalogue::Side;
    let mut seen = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let morphology = &lang.grammar.morphology;
            let at = format!("seed {seed} {}", node.id);
            let alternates = morphology.exponents.iter().any(|e| e.alternant.is_some());
            for e in &morphology.exponents {
                assert_ne!(Some(&e.form), e.alternant.as_ref(), "{at}: {}", e.gloss());
                assert!(e.alternant.is_none() || !e.placement.is_particle(), "{at}");
            }
            if let Some(h) = &lang.phonology.harmony {
                assert!(morphology.second_shape.is_empty(), "{at}");
                assert!(!h.first.is_empty() && !h.second.is_empty(), "{at}");
                let sets = h.first.iter().chain(&h.second).chain(&h.neutral);
                let sets: Vec<_> = sets.copied().collect();
                assert_eq!(sets.len(), lang.phonology.inventory.vowels.len(), "{at}");
                for l in &lang.lexicon.lexemes {
                    assert!(h.obeys(&l.form.segments()), "{at}: {}", l.form);
                }
                for p in &lang.grammar.paradigms {
                    let stem = lang.lexicon.get(p.lexeme).expect("known");
                    let side = h.class(&stem.form.segments());
                    for c in &p.cells {
                        // Particles are words of their own.
                        let inflected = c.words.iter().max_by_key(|w| w.len());
                        if c.words.len() == 1 {
                            let segs = inflected.expect("a word").segments();
                            assert!(h.fits(&segs, side), "{at}: {:?}", c.words);
                        }
                    }
                }
                for e in &morphology.exponents {
                    if !e.placement.is_particle() {
                        assert!(h.fits(&e.shape(false).0, Side::First), "{at}: {}", e.form);
                        assert!(h.fits(&e.shape(true).0, Side::Second), "{at}: {}", e.form);
                    }
                }
            } else if !alternates {
                assert!(morphology.second_shape.is_empty(), "{at}");
            }
            for child in &node.children {
                let changes = &child.history.as_ref().expect("history").grammar_changes;
                let lost = changes.iter().any(|c| {
                    matches!(
                        c.event,
                        Event::HarmonyLost { .. } | Event::AffixesLevelled { .. }
                    )
                });
                match (&lang.phonology.harmony, &child.language.phonology.harmony) {
                    (Some(_), None) => assert!(lost, "{at}: not logged"),
                    (Some(_), Some(_)) => {
                        assert!(!lost, "{at}: logged");
                        seen.insert("kept");
                    }
                    (None, later) => {
                        let arose =
                            |c: &GrammarChange| matches!(c.event, Event::HarmonyArose { .. });
                        let arose = changes.iter().any(arose);
                        assert_eq!(later.is_some(), arose, "{at}: from nowhere");
                        if arose {
                            let laws = &child.history.as_ref().expect("history").sound_changes;
                            let law = laws.last().expect("the law that set it up");
                            assert!(law.name.starts_with("vowel harmony"), "{at}: {}", law.name);
                            seen.insert("arose");
                        }
                    }
                }
                for c in changes {
                    match c.event {
                        Event::HarmonyLost { .. } => seen.insert("lost"),
                        Event::AffixesLevelled { .. } => seen.insert("levelled"),
                        _ => false,
                    };
                }
                if !child.language.grammar.morphology.second_shape.is_empty() {
                    seen.insert("frozen");
                }
            }
        }
    }
    assert!(!all_seeds() || seen.len() == 5, "{seen:?}");
}

/// Particles stay unstressed down the tree; every other word of a language
/// with stress has it.
#[test]
fn each_word_but_a_particle_is_stressed() {
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let want = usize::from(lang.phonology.prosody.stress.is_some());
            for l in &lang.lexicon.lexemes {
                let got = usize::from(l.form.stress.is_some());
                assert_eq!(got, want, "seed {seed} {}: {}", node.id, l.form);
            }
            for c in lang.grammar.paradigms.iter().flat_map(|p| &p.cells) {
                let got = c.words.iter().filter(|w| w.stress.is_some()).count();
                assert_eq!(got, want, "seed {seed} {}: {:?}", node.id, c.grams);
            }
        }
    }
}

#[test]
fn allophones_are_not_phonemes() {
    use conlang_engine::history::SplitOutcome;
    for (seed, record) in records().iter().enumerate() {
        for parent in nodes(&record.root) {
            for child in &parent.children {
                let history = child.history.as_ref().expect("a child has a history");
                let inventory: BTreeSet<_> = child.language.phonology.inventory.all().collect();
                for s in splits_of(history) {
                    for p in &s.sounds {
                        if let SplitOutcome::Phonemic { .. } = s.outcome {
                            assert_ne!(
                                inventory.contains(&p.to),
                                s.lost.iter().any(|l| l.sound == p.to),
                                "seed {seed} {}: [{}] is a phoneme or was lost",
                                child.id,
                                p.to
                            );
                        }
                        if s.outcome == SplitOutcome::Allophonic {
                            assert!(
                                !inventory.contains(&p.to),
                                "seed {seed} {}: [{}] is an allophone",
                                child.id,
                                p.to
                            );
                            // The source may itself be an allophone, made by
                            // an earlier change ([y] of /u/, then [yː] of
                            // [y]): mapped all the way back, it is a phoneme.
                            let phoneme = history.phonemic(&[p.from]);
                            assert!(
                                phoneme.iter().all(|s| inventory.contains(s)),
                                "seed {seed} {}: [{}] comes from no phoneme",
                                child.id,
                                p.to
                            );
                        }
                    }
                }
            }
        }
    }
}

/// No phoneme that a law made is predictable: mapped back to its source in
/// every word and run through the law again, it does not come out the same.
#[test]
fn split_phonemes_cannot_be_predicted() {
    use conlang_engine::history::SplitOutcome;
    use conlang_engine::phonology::allophony::{AllophonicRule, surface};
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root).into_iter().skip(1) {
            let sounds = &node.language.phonology;
            let lexemes = node.language.lexicon.lexemes.iter().map(|l| &l.form);
            let cells = node.language.grammar.paradigms.iter();
            let cells = cells.flat_map(|p| &p.cells).flat_map(|c| &c.words);
            let words: Vec<&Word> = lexemes.chain(cells).collect();
            let history = node.history.as_ref().expect("history");
            for c in &history.sound_changes {
                let phonemic = |s: &&Split| matches!(s.outcome, SplitOutcome::Phonemic { .. });
                let made = c.splits.iter().filter(phonemic).flat_map(|s| &s.sounds);
                let mut of: BTreeMap<Segment, BTreeSet<Segment>> = BTreeMap::new();
                for p in made {
                    of.entry(p.from).or_default().insert(p.to);
                }
                for (from, to) in of {
                    let rules = c.rules.iter().filter_map(|r| r.for_sound(from));
                    let rules: Vec<AllophonicRule> = rules
                        .map(|rule| AllophonicRule {
                            name: c.name.clone(),
                            rule,
                        })
                        .collect();
                    let again = |w: &&&Word| {
                        let mut back = (**w).clone();
                        for syl in &mut back.syllables {
                            let margins = syl.onset.iter_mut().chain(&mut syl.coda);
                            for s in margins.chain([&mut syl.nucleus]) {
                                if to.contains(s) {
                                    *s = from;
                                }
                            }
                        }
                        let said = surface(&rules, &sounds.phonotactics, &sounds.prosody, &back);
                        said.segments() == w.segments()
                    };
                    let has = |of: &dyn Fn(&Segment) -> bool| {
                        words.iter().any(|w| w.segments().iter().any(of))
                    };
                    if !has(&|s| to.contains(s)) || !has(&|s| *s == from) {
                        continue;
                    }
                    assert!(
                        !words.iter().all(|w| again(&w)),
                        "seed {seed} {}: {to:?} of {} is an allophone",
                        node.id,
                        c.name
                    );
                }
            }
        }
    }
}

#[test]
fn every_branch_has_sound_changes() {
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root).into_iter().skip(1) {
            let history = node.history.as_ref().expect("history");
            assert!(
                !history.sound_changes.is_empty(),
                "seed {seed} {}: no laws in {} years",
                node.id,
                history.start_bp - history.end_bp
            );
        }
        assert!(record.root.children.len() >= 2, "seed {seed}: no split");
    }
}

#[test]
fn records_round_trip_through_json() {
    for_each_record(0..10, |seed, record| {
        let json = record.to_json().unwrap();
        let back: FamilyRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(back, *record, "seed {seed}");
        assert_eq!(back.to_json().unwrap(), json);
    });
}

/// The checked-in schema must match the record types. Regenerate it with
/// `cargo run -p conlang-engine -- schema --out schema/family-record.schema.json`.
#[test]
fn schema_file_is_current() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../schema/family-record.schema.json");
    let on_disk = std::fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let generated = FamilyRecord::schema_json().unwrap();
    assert!(
        on_disk == generated,
        "schema/family-record.schema.json is out of date; regenerate it with\n  cargo run -p conlang-engine -- schema --out schema/family-record.schema.json"
    );
}

/// The viewer warns of records of any schema version but its own.
#[test]
fn the_viewer_reads_this_schema() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../viewer/index.html");
    let page = std::fs::read_to_string(&path).unwrap();
    let version = conlang_engine::RECORD_SCHEMA_VERSION;
    let line = format!("const SUPPORTED_SCHEMA = {version};");
    assert!(page.contains(&line), "viewer/index.html lacks {line:?}");
}

/// The analysis agrees with the lexicons: each cognate set's languages have
/// the lexeme and no other attested language does, and the reflex counts
/// account for every segment of every inherited proto-language word in
/// every attested language exactly once.
#[test]
fn analysis_agrees_with_the_lexicons() {
    use conlang_engine::analysis::Condition;
    use std::collections::BTreeMap;
    let mut conditions = 0;
    for (seed, record) in records().iter().enumerate() {
        let a = &record.analysis;
        let leaves: Vec<&LanguageNode> = nodes(&record.root)
            .into_iter()
            .filter(|n| n.children.is_empty())
            .collect();
        let ids: Vec<&str> = leaves.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(a.languages, ids, "seed {seed}");
        for set in &a.cognate_sets {
            let have: Vec<&str> = leaves
                .iter()
                .filter(|n| n.language.lexicon.get(set.lexeme).is_some())
                .map(|n| n.id.as_str())
                .collect();
            assert_eq!(set.languages, have, "seed {seed}: {:?}", set.lexeme);
        }
        let proto = &record.root.language;
        for (i, leaf) in leaves.iter().enumerate() {
            let mut expected: BTreeMap<_, u32> = BTreeMap::new();
            for etymon in &proto.lexicon.lexemes {
                if leaf.language.lexicon.get(etymon.id).is_some() {
                    for s in etymon.form.segments() {
                        *expected.entry(s).or_default() += 1;
                    }
                }
            }
            let counted: BTreeMap<_, u32> = a
                .correspondences
                .iter()
                .map(|c| (c.proto, c.reflexes[i].iter().map(|r| r.count).sum()))
                .filter(|(_, n)| *n > 0)
                .collect();
            assert_eq!(counted, expected, "seed {seed} {}", leaf.id);
        }
        for r in a.correspondences.iter().flat_map(|c| &c.reflexes) {
            for x in r {
                let Some(Condition::Law {
                    language,
                    law,
                    rules,
                }) = &x.condition
                else {
                    continue;
                };
                // The law is there, changed one of the words, and asks for
                // surroundings.
                let node = record.root.find(language).expect("a known node");
                let laws = &node.history.as_ref().expect("history").sound_changes;
                let law = &laws[law - 1];
                assert!(rules.iter().all(|r| law.rules[r - 1].is_conditioned()));
                assert!(!rules.is_empty() && r.len() > 1, "seed {seed}");
                conditions += 1;
            }
        }
        for r in &a.retention {
            assert!(r.kept <= r.of, "seed {seed}");
        }
        for s in &a.shared {
            assert!(s.shared <= s.of, "seed {seed}");
        }
    }
    assert!(conditions > 0);
}

/// Lexical replacement keeps every concept expressed that is not of a land
/// left behind, never reuses an id for an unrelated word, and leaves each new word's history in the log.
#[test]
fn lexical_change_keeps_every_concept_expressed() {
    use conlang_engine::lexicon::Origin;
    use conlang_engine::lexicon::catalogue::ConceptId;
    let cat = catalogue();
    for (seed, record) in records().iter().enumerate() {
        let concepts = |n: &LanguageNode| -> BTreeSet<String> {
            n.language
                .lexicon
                .lexemes
                .iter()
                .flat_map(|l| l.concepts.iter().map(|c| c.0.clone()))
                .collect()
        };
        let proto = concepts(&record.root);
        let mut new_ids = BTreeSet::new();
        for node in nodes(&record.root).into_iter().skip(1) {
            let now = concepts(node);
            let land = |c: &String| {
                let mut all = cat.world.lands.iter().flat_map(|l| &l.concepts);
                all.any(|x| x.0 == *c) || cat.grammar.distance.third.0 == *c
            };
            let mut gone = proto.difference(&now);
            assert!(
                gone.all(|c| land(c) || c == INCLUSIVE),
                "seed {seed} {}",
                node.id
            );
            for extra in now.difference(&proto) {
                let concept = ConceptId(extra.clone());
                let value = cat.lexicon.concept(&concept).and_then(|c| c.value);
                let new = value.is_some_and(|v| v > 5) || land(extra) || extra == INCLUSIVE;
                assert!(new, "seed {seed}: {extra} is new");
            }
            let history = node.history.as_ref().expect("history");
            for c in &history.lexical_changes {
                if c.successor.source().is_some() {
                    assert!(new_ids.insert(c.new), "seed {seed}: id {:?} reused", c.new);
                }
            }
            for l in &node.language.lexicon.lexemes {
                if matches!(l.origin, Origin::NewWord | Origin::Loan { .. }) {
                    assert!(
                        history.lexical_changes.iter().any(|c| c.new == l.id),
                        "seed {seed} {}: {:?} has no change",
                        node.id,
                        l.id
                    );
                }
            }
        }
    }
}

/// A word is not replaced by one that was made of it, nor by one that has all
/// the meanings a word can have already.
#[test]
fn extensions_are_not_circular() {
    use conlang_engine::history::Successor;
    use conlang_engine::lexicon::formation::Parts;
    use std::collections::BTreeMap;
    let cat = catalogue();
    let kin = cat.lexicon.kin();
    let mut seen = 0;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let Some(parent) = nodes(&record.root)
                .into_iter()
                .find(|n| n.children.iter().any(|c| c.id == node.id))
            else {
                continue;
            };
            let history = node.history.as_ref().expect("history");
            let mut made: BTreeMap<LexemeId, Parts> = BTreeMap::new();
            for l in &parent.language.lexicon.lexemes {
                made.extend(l.built.iter().map(|b| (l.id, b.parts)));
            }
            for c in &history.lexical_changes {
                match &c.successor {
                    Successor::Coined { built, .. } => {
                        made.insert(c.new, built.parts);
                    }
                    Successor::Extension { .. } if !kin.contains(&c.concept) => {
                        let Some(old) = c.old else { continue };
                        let mut parts = vec![c.new];
                        while let Some(id) = parts.pop() {
                            assert_ne!(id, old, "seed {seed} {}: {}", node.id, c.concept);
                            parts.extend(made.get(&id).into_iter().flat_map(|p| p.words()));
                        }
                        seen += 1;
                    }
                    _ => {}
                }
            }
            for l in &node.language.lexicon.lexemes {
                let before = parent.language.lexicon.get(l.id);
                let before = before.map_or(0, |b| b.concepts.len());
                let now = l.concepts.iter().filter(|c| !kin.contains(*c)).count();
                let most = cat.lexical_change.most_meanings.max(before);
                assert!(now <= most, "seed {seed} {}: {:?}", node.id, l.concepts);
            }
        }
    }
    assert!(seen > 1000, "only {seen} extensions");
}

/// No two languages of a family have names that differ only in accents.
#[test]
fn languages_are_told_apart_by_name() {
    use unicode_normalization::UnicodeNormalization;
    use unicode_normalization::char::is_combining_mark;
    for (seed, record) in records().iter().enumerate() {
        let mut names = BTreeSet::new();
        for node in nodes(&record.root) {
            let name = &node.language.name;
            let bare: String = name.nfd().filter(|c| !is_combining_mark(*c)).collect();
            assert!(names.insert(bare.to_lowercase()), "seed {seed}: {name}");
        }
    }
}

/// A built word of the proto-language is what its parts give, and its parts
/// are roots. A word made on a branch is what its parts gave in the parent. A
/// daughter keeps the making of every word it inherits, and how
/// it makes words follows from its parent and the log of its branch.
#[test]
fn built_words_are_made_of_their_parts() {
    use conlang_engine::history::{FormationChange, Successor, derivational};
    use conlang_engine::lexicon::catalogue::PartOfSpeech;
    use conlang_engine::lexicon::formation::{Parts, compose};
    use conlang_engine::lexicon::forms::FormMaker;
    let cat = catalogue();
    let (mut derived, mut compounds) = (0, 0);
    let (mut lost, mut arisen, mut coined) = (0, 0, 0);
    for (seed, record) in records().iter().enumerate() {
        let proto = &record.root.language.grown();
        let maker = FormMaker::of(cat, proto);
        for l in &proto.lexicon.lexemes {
            let Some(built) = &l.built else { continue };
            let form = compose(&maker, &proto.formation, &proto.lexicon, built.parts);
            assert_eq!(form.as_ref(), Some(&l.form), "seed {seed} {built}");
            let parts = match built.parts {
                Parts::Derived { base, .. } => vec![base],
                Parts::Compound { first, second, .. } => vec![first, second],
            };
            derived += usize::from(parts.len() == 1);
            compounds += usize::from(parts.len() == 2);
            for part in parts {
                let part = proto.lexicon.get(part).expect("the part exists");
                // Only numbers that grew together may have built parts.
                let root = part.built.is_none() || l.pos == PartOfSpeech::Numeral;
                assert!(root, "seed {seed} {built}");
            }
        }
        for node in nodes(&record.root) {
            let lang = &node.language.grown();
            for a in &lang.formation.affixes {
                assert!(!a.form.0.is_empty(), "seed {seed} {}", node.id);
            }
            for child in &node.children {
                for l in &child.language.lexicon.lexemes {
                    if let Some(was) = lang.lexicon.get(l.id) {
                        assert_eq!(l.built, was.built, "seed {seed} {}", child.id);
                    }
                }
                let history = child.history.as_ref().expect("history");
                let maker = FormMaker::of(cat, lang);
                for c in &history.lexical_changes {
                    if let Successor::Coined { source, built } = &c.successor {
                        let form = compose(&maker, &lang.formation, &lang.lexicon, built.parts);
                        assert_eq!(form.as_ref(), Some(source), "seed {seed} {}", child.id);
                        assert_eq!(built.with, node.id);
                        coined += 1;
                    }
                }
                for c in &history.formation_changes {
                    lost += usize::from(matches!(c, FormationChange::AffixLost { .. }));
                    arisen += usize::from(matches!(c, FormationChange::AffixArose { .. }));
                }
                let follows = derivational::follow(cat, lang, history, &child.language.grown());
                assert_eq!(
                    follows, child.language.formation,
                    "seed {seed} {}",
                    child.id
                );
            }
        }
    }
    assert!(
        !all_seeds() || (lost > 0 && arisen > 0 && coined > 0),
        "{lost} lost, {arisen} arisen, {coined} coined"
    );
    let enough = |n: usize| n as u64 > 20 * SEEDS;
    assert!(
        !all_seeds() || (enough(derived) && enough(compounds)),
        "only {derived} derived words and {compounds} compounds"
    );
}

/// Relatives share words just as the pattern of the kin terms has it, in
/// every language, and the patterns follow from the log.
#[test]
fn kin_terms_follow_their_patterns() {
    use conlang_engine::lexicon::kinship;
    let cat = catalogue();
    let mut changed = 0;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lexicon = &node.language.lexicon;
            assert_eq!(
                lexicon.kinship.len(),
                conlang_engine::lexicon::catalogue::KinPart::ALL.len()
            );
            for (part, name) in &lexicon.kinship {
                let pattern = cat.lexicon.kin_pattern(*part, name).expect("a pattern");
                let at = format!("seed {seed} {}: {name}", node.id);
                assert!(kinship::fits(pattern, lexicon), "{at}");
            }
            for child in &node.children {
                let changes = &child.history.as_ref().expect("history").kinship_changes;
                changed += changes.len();
                let follows = kinship::follow(&lexicon.kinship, changes);
                assert_eq!(follows, child.language.lexicon.kinship);
            }
        }
    }
    assert!(changed > 0);
}

/// Every number a language can count to has words of its own that no other
/// number has. How a daughter counts follows from its parent, its words and
/// the log of its branch.
#[test]
fn numbers_are_told_apart() {
    use conlang_engine::lexicon::numerals;
    let cat = catalogue();
    let mut kinds = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let n = &lang.numerals;
            kinds.insert(n.system);
            let mut heard = BTreeMap::new();
            for (value, id) in &n.words {
                let form = lang.lexicon.get(*id).map(|l| l.form.to_string());
                let other = heard.insert(form, value);
                let at = format!("seed {seed} {}", node.id);
                assert!(other.is_none(), "{at}: {value} sounds like {other:?}");
            }
            let mut said = BTreeSet::new();
            for value in 1..=n.limit {
                let at = format!("seed {seed} {}: {value}", node.id);
                let words = n
                    .compose(value)
                    .unwrap_or_else(|| panic!("{at} has no words"));
                assert!(words.iter().all(|w| lang.lexicon.get(*w).is_some()), "{at}");
                assert!(said.insert(words), "{at} is said like another");
            }
            assert!(n.compose(n.limit + 1).is_none() && n.compose(0).is_none());
            for (value, words) in &n.examples {
                assert_eq!(n.compose(*value).as_ref(), Some(words));
            }
            for child in &node.children {
                let h = child.history.as_ref().expect("history");
                let own = &child.language;
                let from = (n, &lang.lexicon);
                let follows =
                    numerals::follow(&cat.lexicon, from, &h.numeral_changes, &own.lexicon);
                assert_eq!(follows, own.numerals, "seed {seed} {}", child.id);
            }
        }
    }
    assert!(!all_seeds() || kinds.len() == 5, "{kinds:?}");
}

/// The kinds of counting systems are as common as the data say.
#[test]
fn counting_systems_are_as_common_as_in_the_data() {
    let cat = catalogue();
    let n = 300u64;
    let mut counts = std::collections::BTreeMap::new();
    for system in each_seed(1000..1000 + n, |s| {
        proto_language(Seed(s), cat).numerals.system
    }) {
        *counts.entry(system).or_insert(0u64) += 1;
    }
    let total: u64 = cat
        .numerals
        .systems
        .iter()
        .map(|s| u64::from(s.weight))
        .sum();
    for s in &cat.numerals.systems {
        let expected = n * u64::from(s.weight) / total;
        let drawn = counts.get(&s.kind).copied().unwrap_or(0);
        // About three standard deviations.
        let far = drawn.abs_diff(expected).pow(2) > 9 * expected + 9;
        assert!(!far, "{:?}: drawn {drawn}, expected {expected}", s.kind);
    }
}

/// Every language says every example it should and tells the whole text; a
/// sentence is its tree read aloud; its sounds are the language's; and every
/// trace has something that moved.
#[test]
fn sentences_are_whole() {
    use conlang_engine::lexicon::forms::FormMaker;
    fn movements(tree: &Tree, moved: &mut Vec<u8>, traces: &mut Vec<u8>) {
        match tree {
            Tree::Phrase { children, .. } => {
                assert!(!children.is_empty(), "an empty phrase");
                children.iter().for_each(|c| movements(c, moved, traces));
            }
            Tree::Moved { id, tree } => {
                moved.push(*id);
                assert!(!tree.words().is_empty(), "something silent moved");
                movements(tree, moved, traces);
            }
            Tree::Trace { id } => traces.push(*id),
            Tree::Word { .. } | Tree::Dropped | Tree::Gap => {}
        }
    }
    let cat = catalogue();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let own = &lang.sentences;
            let ids: BTreeSet<&str> = own.examples.iter().map(|s| s.id.as_str()).collect();
            let called_for = cat.sentences.examples.iter();
            let grown = lang.grown();
            let called_for = called_for.filter(|t| is_called_for(&grown, t));
            let called_for: BTreeSet<&str> = called_for.map(|t| t.id.as_str()).collect();
            assert_eq!(called_for, ids, "seed {seed} {}", node.id);
            let lengths = cat.sentences.texts.iter().map(|t| t.sentences.len());
            assert!(
                lengths.into_iter().all(|n| n == own.text.len()),
                "seed {seed} {}",
                node.id
            );
            let inventory: BTreeSet<_> = lang.phonology.inventory.all().collect();
            for s in sentences(lang) {
                let at = format!("seed {seed} {} {}", node.id, s.id);
                let places: Vec<usize> = (0..s.words.len()).collect();
                assert_eq!(s.tree.words(), places, "{at}");
                let (mut moved, mut traces) = (Vec::new(), Vec::new());
                movements(&s.tree, &mut moved, &mut traces);
                moved.sort_unstable();
                traces.sort_unstable();
                assert_eq!(moved, traces, "{at}");
                moved.dedup();
                assert_eq!(moved.len(), traces.len(), "{at}: a number twice");
                let is_particle = |m: &GlossedMorph| {
                    let mut all = lang.grammar.morphology.exponents.iter();
                    all.any(|e| {
                        // A pronoun is glossed like a person of the verb.
                        let person = e.categories.contains(&Category::Agreement);
                        e.placement.is_particle() && !person && e.gloss() == m.gloss
                    })
                };
                for w in &s.words {
                    let sounds = w.word.segments();
                    assert!(sounds.iter().all(|x| inventory.contains(x)), "{at}");
                    // A particle is its own word, not that of its noun.
                    if w.lexeme.is_none() && w.morphs.iter().all(is_particle) {
                        let own: Vec<_> = w.morphs.iter().flat_map(|m| m.form.0.clone()).collect();
                        let said = FormMaker::of(cat, &grown)
                            .finish(&own, &[], None)
                            .segments();
                        assert!(sounds == own || sounds == said, "{at}: /{}/", w.word);
                    }
                    assert!(!w.morphs.is_empty(), "{at}: /{}/ has no gloss", w.word);
                }
            }
        }
    }
}

/// No two languages of a family are illustrated with the same sentence.
#[test]
fn examples_are_not_repeated_in_a_family() {
    for (seed, record) in records().iter().enumerate() {
        let mut said = BTreeSet::new();
        for node in nodes(&record.root) {
            for s in &node.language.sentences.examples {
                let new = said.insert(&s.translation);
                assert!(new, "seed {seed} {}: {}", node.id, s.translation);
            }
        }
    }
}

/// No language has a category without what it rests on: a verb agrees only
/// where it has tense, aspect or mood, and gender goes with number.
#[test]
fn categories_rest_on_others() {
    let mut resting = 0;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let morphology = &node.language.grammar.morphology;
            for s in &morphology.categories {
                let bases = s.category.rests_on();
                let at = format!("seed {seed} {}: {:?}", node.id, s.category);
                let has = bases.iter().any(|b| morphology.system(*b).is_some());
                assert!(bases.is_empty() || has, "{at}");
                resting += u32::from(!bases.is_empty());
            }
        }
    }
    assert!(resting > 100, "{resting}");
}

/// Pronouns have the genders of the nouns, the verb agrees in no number and no
/// kind of 'we' that they lack, and the examples show each where the language
/// has it.
#[test]
fn pronouns_go_with_nouns_and_verbs() {
    let list = |l: &Language, c: Category| -> BTreeSet<String> {
        let system = l.grammar.morphology.system(c);
        let values = system.into_iter().flat_map(|s| &s.values);
        values.map(|g| g.0.clone()).collect()
    };
    let (mut genders, mut duals, mut inclusive, mut polite) = (0, 0, 0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let l = &node.language;
            let at = format!("seed {seed} {}", node.id);
            let (nouns, pronouns) = (list(l, Category::Gender), list(l, Category::PronounGender));
            assert!(
                nouns.is_empty() || pronouns.is_empty() || nouns == pronouns,
                "{at}: {nouns:?} and {pronouns:?}"
            );
            let numbers = list(l, Category::PronounNumber);
            for value in list(l, Category::Agreement) {
                let number = value[1..].split('.').next().expect("a number");
                let plain = ["SG", "PL"].contains(&number);
                assert!(plain || numbers.contains(number), "{at}: {value}");
            }
            if node.id == record.root.id {
                let mut more = list(l, Category::Number);
                more.retain(|n| n != "SG");
                assert!(more.len() < 2 || more == numbers, "{at}: {numbers:?}");
            }
            let find = |id: &str| l.sentences.examples.iter().find(|s| s.id == id);
            let word = |s: &Sentence, concept: &str| {
                let lexeme = l.lexicon.for_concept(concept).map(|l| l.id);
                let found = s
                    .words
                    .iter()
                    .find(|w| lexeme.is_some() && w.lexeme == lexeme);
                found.cloned()
            };
            for id in ["pronoun_him", "pronoun_her", "pronoun_it"] {
                let Some(s) = find(id) else { continue };
                assert!(!pronouns.is_empty(), "{at}: {id}");
                let noun = s.words[slot(l, s, "p")].lexeme.expect("a noun");
                let noun = l.lexicon.get(noun).and_then(|l| l.gender.as_ref());
                // A gender may go unmarked.
                let shown = |g: &String| {
                    let own = s
                        .words
                        .iter()
                        .filter(|w| w.lexeme == l.lexicon.for_concept("he").map(|l| l.id));
                    own.into_iter()
                        .any(|w| has_gloss(std::slice::from_ref(w), g))
                };
                let marked = |g: &String| {
                    let m = &l.grammar.morphology;
                    m.is_heard(Category::PronounGender, &Gram(g.clone()))
                };
                // Nor is a marker glossed that laws have left without a sound
                // in the very form that is used.
                let silent = |g: &Gram| {
                    let he = l.lexicon.for_concept("he").map(|l| l.id);
                    let of_he = l.grammar.paradigms.iter().filter(|p| Some(p.lexeme) == he);
                    let mut cells = of_he.flat_map(|p| &p.cells).filter(|c| {
                        let used = |w: &Token| w.lexeme == he && c.words == [w.word.clone()];
                        c.grams.contains(g) && s.words.iter().any(used)
                    });
                    cells.any(|c| {
                        let mut marks = c.morphemes.iter().filter(|m| m.gloss == g.0);
                        marks.any(|m| m.form.0.is_empty())
                    })
                };
                if let Some(g) = noun.filter(|g| marked(&g.0)) {
                    assert!(shown(&g.0) || silent(g), "{at}: {id} and {g}");
                    genders += 1;
                }
            }
            if let Some(s) = find("two_of_them") {
                let they = word(s, "they").unwrap_or_else(|| panic!("{at}: they"));
                let mark = Gram("DU".to_owned());
                if l.grammar
                    .morphology
                    .is_heard(Category::PronounNumber, &mark)
                {
                    let morphs = s.words.iter().flat_map(|w| &w.morphs);
                    let dual = morphs.into_iter().any(|m| m.gloss.contains("DU"));
                    assert!(dual, "{at}: {}", they.word);
                    duals += 1;
                }
            }
            if let Some(s) = find("inclusive") {
                assert!(word(s, "we_incl").is_some(), "{at}: inclusive");
                inclusive += 1;
            }
            if let Some(s) = find("polite") {
                let who = match l.grammar.syntax.pattern(Construction::Address) {
                    Some(Pattern::PluralYou) => "you_pl",
                    Some(Pattern::PoliteThey) => "they",
                    Some(Pattern::Title) => "lord",
                    p => panic!("{at}: {p:?} is not polite"),
                };
                assert!(word(s, who).is_some(), "{at}: {who}");
                polite += 1;
            }
        }
    }
    let seen = [genders, duals, inclusive, polite];
    assert!(seen.iter().all(|n| *n > 10), "{seen:?}");
}

/// A verb marks the objects that the language's pattern takes in, and no
/// others, and the pronoun goes where nouns and pronouns may be left out.
#[test]
fn verbs_mark_the_objects_that_they_agree_with() {
    let category = Category::ObjectAgreement;
    let (mut persons, mut dropped, mut some) = (0, 0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let l = &node.language;
            let m = &l.grammar.morphology;
            let heard = |g: &str| m.is_heard(category, &Gram(g.to_owned()));
            let reflexive = l.grammar.syntax.pattern(Construction::Reflexive);
            let possessed = reflexive == Some(Pattern::PossessedNoun);
            for s in &l.sentences.examples {
                let at = format!("seed {seed} {} {}", node.id, s.id);
                let mut all = Vec::new();
                classes(&s.tree, &mut all);
                let marks: Vec<bool> = (all.iter().zip(&s.words))
                    .filter(|(c, _)| **c == WordClass::Verb)
                    .map(|(_, w)| has_gloss(std::slice::from_ref(w), "OBJ"))
                    .collect();
                if m.system(category).is_none() {
                    assert!(!marks.contains(&true), "{at}");
                    continue;
                }
                match s.id.as_str() {
                    "intransitive" => assert!(!marks.contains(&true), "{at}"),
                    // Nobody else is acted on, unless it is one's body.
                    "reflexive" if !possessed => assert!(!marks.contains(&true), "{at}"),
                    "object_person" if heard("2SG.OBJ") => {
                        assert!(marks.contains(&true), "{at}");
                        let you = l.lexicon.for_concept("you_sg").map(|l| l.id);
                        let said = s.words.iter().any(|w| you.is_some() && w.lexeme == you);
                        let may_drop = l.grammar.syntax.is(Lever::ProDrop);
                        assert_eq!(said, !may_drop, "{at}");
                        persons += 1;
                        dropped += u32::from(!said);
                    }
                    "object_definite" | "object_animate" => {
                        assert_eq!(marks.first(), Some(&false), "{at}");
                        some += u32::from(marks.last() == Some(&true));
                    }
                    _ => {}
                }
            }
        }
    }
    let seen = [persons, dropped, some];
    assert!(seen.iter().all(|n| *n > 10), "{seen:?}");
}

/// Where the word is that fills a slot of an example's template.
fn slot(lang: &Language, s: &Sentence, x: &str) -> usize {
    let cat = catalogue();
    let mut all = cat.sentences.examples.iter();
    let template = all.find(|t| t.id == s.id).expect("a template");
    let choice = template.fillings.iter().find(|c| {
        let english = cat.sentences.translate(&cat.lexicon, &template.english, c);
        english.is_ok_and(|e| e == s.translation)
    });
    let concept = &choice.expect("a choice")[x];
    let id = |c: &str| lang.lexicon.for_concept(c).map(|l| l.id);
    // With an object it may be another verb, or the causative of this one.
    let partner = cat.lexicon.partner(&concept.0).and_then(|c| id(&c.id.0));
    let gloss = cat.lexicon.concept(concept).map(|c| c.short_gloss());
    let causative = gloss.map(|g| format!("{g}.CAUS"));
    let is = |w: &Token| {
        let same = w.lexeme.is_some() && [id(&concept.0), partner].contains(&w.lexeme);
        same || w
            .morphs
            .iter()
            .any(|m| Some(&m.gloss) == causative.as_ref())
    };
    let all = (0..s.words.len()).filter(|i| is(&s.words[*i]));
    let all: Vec<usize> = all.collect();
    // The same word may stand there as a classifier too.
    let means = |i: &&usize| s.words[**i].morphs.iter().any(|m| !m.grammatical);
    let found = all.iter().find(means).or(all.first());
    *found.expect("the slot's word is said")
}

/// Whether some grammatical gloss of these words has a value.
fn has_gloss(words: &[Token], value: &str) -> bool {
    let morphs = words.iter().flat_map(|w| &w.morphs);
    let mut own = morphs.filter(|m| m.grammatical || m.gloss.contains('\\'));
    own.any(|m| {
        let parts: Vec<&str> = m.gloss.split(['.', '\\']).collect();
        value.split('.').all(|v| parts.contains(&v))
    })
}

/// The classes of a sentence's words, in the order of its tree.
fn classes(tree: &Tree, out: &mut Vec<WordClass>) {
    match tree {
        Tree::Phrase { children, .. } => children.iter().for_each(|c| classes(c, out)),
        Tree::Moved { tree, .. } => classes(tree, out),
        Tree::Word { class, .. } => out.push(*class),
        Tree::Trace { .. } | Tree::Dropped | Tree::Gap => {}
    }
}

/// Who gets something is marked as the pattern of giving says: always by the
/// dative where there is one.
#[test]
fn recipients_are_marked_by_the_pattern() {
    let mut seen: BTreeMap<Pattern, u32> = BTreeMap::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let at = format!("seed {seed} {}", node.id);
            let pattern = lang.grammar.syntax.pattern(Construction::Giving);
            let pattern = pattern.expect("always there");
            let dative = lang
                .grammar
                .morphology
                .has(Category::Case, &Gram("DAT".into()));
            assert!(!dative || pattern == Pattern::RecipientMarked, "{at}");
            let mut all = lang.sentences.examples.iter();
            let Some(s) = all.find(|s| s.id == "recipient") else {
                continue;
            };
            let marked = |cases: &[&str]| {
                let mut words = Vec::new();
                classes(&s.tree, &mut words);
                let word = words.contains(&WordClass::Adposition);
                word || cases.iter().any(|c| has_gloss(&s.words, c))
            };
            let as_expected = match pattern {
                Pattern::RecipientMarked => marked(&["DAT", "ALL"]),
                Pattern::TwoObjects => !marked(&["DAT", "ALL", "INS", "COM"]),
                _ => marked(&["INS", "COM"]),
            };
            assert!(as_expected, "{at}: {pattern:?}");
            *seen.entry(pattern).or_default() += 1;
        }
    }
    assert!(
        seen.len() == 3 && seen.values().all(|n| *n > 10),
        "{seen:?}"
    );
}

/// What something is and what it is like are said as the patterns ask: with
/// the copula of that tense or none, or with the adjective as a verb.
#[test]
fn copulas_stand_where_the_patterns_ask() {
    use conlang_engine::grammar::construction::{Construction, Pattern};
    use conlang_engine::grammar::copula::Copula;
    let cat = catalogue();
    let mut seen: BTreeMap<(Pattern, Option<bool>), u32> = BTreeMap::new();
    let mut words = BTreeSet::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let (grammar, syntax) = (&lang.grammar, &lang.grammar.syntax);
            let at = format!("seed {seed} {}", node.id);
            let identity = syntax.pattern(Construction::Identity);
            let quality = syntax.pattern(Construction::Quality).expect("always");
            // The word that is there is one that the pattern can use.
            let fits = syntax.copula.as_ref().map(|c| c.serves(identity));
            let never = identity == Some(Pattern::Never);
            assert_eq!(fits, (!never).then_some(true), "{at}: {identity:?}");
            words.extend(syntax.copula.iter().map(|c| c.concept.0.clone()));

            let find = |id: &str| lang.sentences.examples.iter().find(|s| s.id == id);
            let id_of = |c: &Copula| lang.lexicon.for_concept(&c.concept.0).map(|l| l.id);
            // With the copula, or with neither it nor any other verb.
            let linked = |s: &Sentence, copula: Option<Copula>| {
                let mut all = Vec::new();
                classes(&s.tree, &mut all);
                match copula {
                    Some(c) => {
                        let mut found = s.words.iter().filter(|w| w.lexeme == id_of(&c));
                        found.any(|w| c.verb || w.morphs.iter().all(|m| m.gloss == "COP"))
                            && all.contains(&WordClass::Verb) == c.verb
                    }
                    None => !all.contains(&WordClass::Verb) && !has_gloss(&s.words, "COP"),
                }
            };
            for (id, present) in [("identity", true), ("identity_past", false)] {
                let Some(s) = find(id) else {
                    assert!(!present || identity.is_none(), "{at}: no {id}");
                    assert_eq!(grammar.copula(true), grammar.copula(false), "{at}");
                    continue;
                };
                assert!(linked(s, grammar.copula(present)), "{at} {id}");
            }
            let is_verb = |s: &Sentence| {
                let mut all = Vec::new();
                classes(&s.tree, &mut all);
                let mut morphs = s.words.iter().flat_map(|w| &w.morphs);
                let quality = morphs.any(|m| m.gloss.starts_with("be."));
                quality && all.contains(&WordClass::Verb) && !all.contains(&WordClass::Adjective)
            };
            let s = find("copula").expect("always there");
            assert_eq!(is_verb(s), quality != Pattern::AsNoun, "{at}: {quality:?}");
            assert!(is_verb(s) || linked(s, grammar.copula(true)), "{at}");
            if let Some(s) = find("common_quality") {
                assert_eq!(quality, Pattern::SomeAsVerbs, "{at}");
                assert!(linked(s, grammar.copula(true)), "{at}");
            }
            *seen.entry((quality, None)).or_default() += 1;
            let verb = syntax.copula.as_ref().is_some_and(|c| c.verb);
            *seen
                .entry((identity.expect("always"), Some(verb)))
                .or_default() += 1;
        }
    }
    // Three ways for qualities; for nouns a verb or a word that is none in
    // every tense, a verb but in the present, and nothing.
    assert!(seen.len() == 7, "{seen:?}");
    let all = &cat.grammar.copula.words;
    assert!(words.len() * 10 >= all.len() * 8, "{words:?}");
}

/// What somebody does to themselves, and two to each other, is said as the
/// patterns ask, and the forms of the verb for it are used where there are any.
#[test]
fn acting_on_oneself_follows_the_patterns() {
    use conlang_engine::grammar::construction::{Construction, Pattern};
    use conlang_engine::grammar::terms::Category;
    use conlang_engine::lexicon::catalogue::Gram;
    let mut seen: BTreeMap<(Construction, Pattern), u32> = BTreeMap::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let (morphology, syntax) = (&lang.grammar.morphology, &lang.grammar.syntax);
            let at = format!("seed {seed} {}", node.id);
            let has = |g: &str| morphology.has(Category::Voice, &Gram(g.to_owned()));
            // An affix that has worn away shows nothing, and a change of the
            // stem not in every word.
            let heard = |g: &str| {
                let mut all = morphology.exponents.iter();
                all.any(|e| e.gloss() == g && e.is_overt() && e.process.is_none())
            };
            let find = |id: &str| lang.sentences.examples.iter().find(|s| s.id == id);
            let id_of = |c: &str| lang.lexicon.for_concept(c).map(|l| l.id);
            let says = |s: &Sentence, c: &str| s.words.iter().any(|w| w.lexeme == id_of(c));

            let reflexive = syntax.pattern(Construction::Reflexive).expect("always");
            assert_eq!(reflexive == Pattern::OnVerb, has("REFL"), "{at}");
            assert_eq!(
                reflexive == Pattern::OnVerb,
                syntax.reflexive.is_none(),
                "{at}"
            );
            let as_reflexive = |s: &Sentence| match &syntax.reflexive {
                None => !heard("REFL") || has_gloss(&s.words, "REFL"),
                Some(word) => {
                    let bare = has_gloss(&s.words, "REFL");
                    says(s, &word.0) && bare == (reflexive == Pattern::OwnWord)
                }
            };
            let s = find("reflexive").expect("always there");
            assert!(as_reflexive(s), "{at}: {reflexive:?}");
            *seen
                .entry((Construction::Reflexive, reflexive))
                .or_default() += 1;

            let reciprocal = syntax.pattern(Construction::Reciprocal).expect("always");
            assert_eq!(reciprocal == Pattern::OnVerb, has("RECP"), "{at}");
            let s = find("reciprocal").expect("always there");
            let as_expected = match reciprocal {
                Pattern::OnVerb => !heard("RECP") || has_gloss(&s.words, "RECP"),
                Pattern::AsReflexive => as_reflexive(s),
                Pattern::TwoClauses => {
                    let mut all = Vec::new();
                    classes(&s.tree, &mut all);
                    let of = |class| all.iter().filter(|c| **c == class).count();
                    of(WordClass::Noun) == 4 && of(WordClass::Verb) == 2
                }
                _ => says(s, "other") && has_gloss(&s.words, "RECP"),
            };
            assert!(as_expected, "{at}: {reciprocal:?}");
            *seen
                .entry((Construction::Reciprocal, reciprocal))
                .or_default() += 1;
        }
    }
    assert!(seen.len() == 7 && seen.values().all(|n| *n > 3), "{seen:?}");
}

/// Kin and parts of the body have the possessor that the pattern asks for;
/// nouns and clauses are joined by the word it names; and 'very' and 'too' are
/// said its way.
#[test]
fn small_constructions_follow_the_patterns() {
    use conlang_engine::grammar::construction::{Construction, Pattern};
    let cat = conlang_engine::data::Catalogue::load_default().unwrap();
    let mut seen: BTreeMap<(Construction, Pattern), u32> = BTreeMap::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let syntax = &lang.grammar.syntax;
            let at = format!("seed {seed} {}", node.id);
            let find = |id: &str| lang.sentences.examples.iter().find(|s| s.id == id);
            let id_of = |c: &str| lang.lexicon.for_concept(c).map(|l| l.id);
            let says = |s: &Sentence, c: &str| s.words.iter().any(|w| w.lexeme == id_of(c));
            let mut follows = |c: Construction| {
                let pattern = syntax.pattern(c).expect("always");
                *seen.entry((c, pattern)).or_default() += 1;
                pattern
            };

            let owned = follows(Construction::Owned);
            let s = find("owned_unmarked");
            assert_eq!(s.is_some(), owned == Pattern::Unmarked, "{at}");
            assert!(!s.is_some_and(|s| has_gloss(&s.words, "GEN")), "{at}");
            let s = find("owned_always");
            assert_eq!(s.is_some(), owned == Pattern::MustHave, "{at}");
            if let Some(s) = s {
                let literal = s.literal.as_deref().unwrap_or_default();
                assert!(literal.starts_with("Their "), "{at}: {literal}");
            }
            let held = |c: &str| {
                let info = cat
                    .lexicon
                    .concept(&conlang_engine::lexicon::catalogue::ConceptId(c.to_owned()));
                cat.grammar.owned.holds(info.expect("there"))
            };
            assert!(held("mother") && held("hand") && !held("orphan") && !held("dog"));

            let joining = follows(Construction::Joining);
            let conjunctions = |s: &Sentence| -> Vec<_> {
                let mut all = Vec::new();
                classes(&s.tree, &mut all);
                let words = s.words.iter().zip(all);
                let words = words.filter(|(_, c)| *c == WordClass::Conjunction);
                words.map(|(w, _)| w.lexeme).collect()
            };
            let s = find("coordination").expect("always there");
            let expected: &[_] = match joining {
                Pattern::Juxtaposed => &[],
                _ => &[id_of("and")],
            };
            assert_eq!(conjunctions(s), expected, "{at}");
            let s = find("reciprocal").expect("always there");
            if syntax.pattern(Construction::Reciprocal) != Some(Pattern::TwoClauses) {
                let expected: &[_] = match joining {
                    Pattern::Juxtaposed => &[],
                    Pattern::WithForNouns => &[id_of("with")],
                    _ => &[id_of("and")],
                };
                assert_eq!(conjunctions(s), expected, "{at}");
            }

            let degree = follows(Construction::Degree);
            assert_eq!(degree == Pattern::Repeated, syntax.degree.is_none(), "{at}");
            let very = |s: &Sentence| match &syntax.degree {
                Some(word) => says(s, &word.0),
                None => {
                    let mut words: Vec<_> = s.words.iter().filter_map(|w| w.lexeme).collect();
                    words.sort_unstable();
                    words.windows(2).any(|w| w[0] == w[1])
                }
            };
            assert!(very(find("degree").expect("always there")), "{at}");
            let s = find("excess").expect("always there");
            let exceeds = follows(Construction::Excess) == Pattern::Exceed;
            assert!(if exceeds { says(s, "win") } else { very(s) }, "{at}");
        }
    }
    assert!(
        seen.len() == 10 && seen.values().all(|n| *n > 3),
        "{seen:?}"
    );
}

/// What clauses take from those around them: the verb agrees with a subject
/// that is said only once, a bare verb has no endings, and a subject is
/// ergative by the verb that has the object. A noun pointed at has the article
/// of what was mentioned before.
#[test]
fn clauses_heed_each_other() {
    use conlang_engine::grammar::functions::Reference;
    use conlang_engine::grammar::terms::{Alignment, Category};
    let (mut agreeing, mut bare, mut absolutive, mut pointed) = (0, 0, 0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let (syntax, m) = (&lang.grammar.syntax, &lang.grammar.morphology);
            let example = |id: &str| lang.sentences.examples.iter().find(|s| s.id == id);
            let at = format!("seed {seed} {}", node.id);
            if let Some(genders) = m.system(Category::VerbGender) {
                for (id, subject) in [("coordination", "a"), ("chain", "a"), ("wanting", "a")] {
                    let Some(s) = example(id) else { continue };
                    let noun = s.words[slot(lang, s, subject)].lexeme;
                    let noun = noun.and_then(|l| lang.lexicon.get(l)).expect("a noun");
                    let of_verb = |w: &&Token| {
                        let own = w.lexeme.and_then(|l| lang.lexicon.get(l));
                        own.is_some_and(|l| l.pos == PartOfSpeech::Verb)
                    };
                    for verb in s.words.iter().filter(of_verb) {
                        for g in &genders.values {
                            let shown = has_gloss(std::slice::from_ref(verb), &g.0);
                            let right = noun.gender.as_ref() == Some(g);
                            assert!(!shown || right, "{at} {id}: {g} of {:?}", noun.gender);
                            agreeing += u32::from(shown);
                        }
                    }
                }
            }
            for (id, c) in [
                ("wanting", Construction::Wanting),
                ("purpose", Construction::Purpose),
            ] {
                if syntax.pattern(c) == Some(Pattern::BareVerb)
                    && let Some(s) = example(id)
                {
                    let verb = &s.words[slot(lang, s, "v")];
                    assert_eq!(verb.morphs.len(), 1, "{at} {id}: {}", verb.spelling);
                    bare += 1;
                }
            }
            if syntax.alignment == Alignment::Ergative {
                for id in ["beginning", "duty_possibility", "duty_necessity"] {
                    let Some(s) = example(id) else { continue };
                    assert!(!has_gloss(&s.words, "ERG"), "{at} {id}");
                    absolutive += 1;
                }
            }
            let article = m.article_for(Reference::Anaphoric);
            if let Some(gram) = article.filter(|g| m.is_heard(Category::Definiteness, g))
                && let Some(s) = example("demonstrative")
            {
                assert_eq!(has_gloss(&s.words, &gram.0), syntax.article_stacks, "{at}");
                pointed += u32::from(syntax.article_stacks);
            }
        }
    }
    let seen = [agreeing, bare, absolutive, pointed];
    assert!(seen.iter().all(|n| *n > 10), "{seen:?}");
}

/// The examples show what the grammar says: the orders of the clause and the
/// noun phrase, question words, negation, dropped subjects, and markers of
/// questions and clauses.
#[test]
fn sentences_follow_the_grammar() {
    use conlang_engine::grammar::construction::{Construction, Pattern};
    use conlang_engine::grammar::terms::{BasicOrder, Category, PolarQuestion};
    use conlang_engine::grammar::{Lever, Niche};
    use conlang_engine::lexicon::catalogue::ConceptId;
    let mut orders = BTreeSet::new();
    let mut inverted = 0;
    let mut agreeing = 0;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let syntax = &lang.grammar.syntax;
            let example = |id: &str| -> &Sentence {
                let mut all = lang.sentences.examples.iter();
                all.find(|s| s.id == id).expect("always there")
            };
            let slot = |s: &Sentence, x: &str| slot(lang, s, x);
            let is = |w: &Token, c: &ConceptId| {
                w.lexeme.is_some() && lang.lexicon.for_concept(&c.0).map(|l| l.id) == w.lexeme
            };
            let at = format!("seed {seed} {}", node.id);

            let order_of = |s: &Sentence| {
                let (a, v, p) = (slot(s, "a"), slot(s, "v"), slot(s, "p"));
                match (a < v, v < p, a < p) {
                    (true, true, _) => BasicOrder::Svo,
                    (true, false, true) => BasicOrder::Sov,
                    (true, false, false) => BasicOrder::Osv,
                    (false, true, true) => BasicOrder::Vso,
                    (false, true, false) => BasicOrder::Vos,
                    (false, false, _) => BasicOrder::Ovs,
                }
            };
            assert_eq!(order_of(example("transitive")), syntax.order(), "{at}");
            orders.insert(syntax.order());
            assert_eq!(order_of(example("negation")), syntax.order(), "{at}");

            let as_verb = syntax.pattern(Construction::Quality) != Some(Pattern::AsNoun);
            for (id, noun) in [("adjective", "p"), ("copula", "a")] {
                // As a verb, it agrees as verbs do.
                if as_verb && id == "copula" {
                    continue;
                }
                let s = example(id);
                let noun = &s.words[slot(s, noun)];
                let noun = noun.lexeme.and_then(|l| lang.lexicon.get(l));
                let adjective = &s.words[slot(s, "q")];
                let gender = noun.expect("a noun").gender.as_ref();
                for (c, value) in [
                    (Category::Gender, gender.map(|g| g.0.as_str())),
                    (Category::NumberConcord, Some("SG")),
                ] {
                    let Some(system) = lang.grammar.morphology.system(c) else {
                        continue;
                    };
                    for v in &system.values {
                        let shown = adjective.morphs.iter().filter(|m| m.grammatical);
                        let mut values = shown.flat_map(|m| m.gloss.split('.'));
                        let wrong = Some(v.0.as_str()) != value;
                        assert!(!(wrong && values.any(|g| g == v.0)), "{at} {id}: {v}");
                    }
                    agreeing += 1;
                }
            }

            let s = example("adjective");
            let first = slot(s, "q") < slot(s, "p");
            assert_eq!(first, syntax.is(Lever::AdjectiveFirst), "{at}");
            let s = example("genitive");
            let first = slot(s, "o") < slot(s, "p");
            assert_eq!(first, syntax.is(Lever::GenitiveFirst), "{at}");
            let s = example("relative_subject");
            let first = slot(s, "v") < slot(s, "h");
            assert_eq!(first, syntax.is(Lever::RelativeFirst), "{at}");

            let s = example("object_question");
            if syntax.is_among(Lever::WhInitial, &[Niche::Question]) {
                let what = ConceptId("what".to_owned());
                let first = &s.words[0];
                let particle = first.lexeme.is_none();
                assert!(particle || is(first, &what), "{at}");
            }

            let glossed = |s: &Sentence, gloss: &str| {
                let morphs = s.words.iter().flat_map(|w| &w.morphs);
                morphs
                    .filter(|m| m.grammatical)
                    .any(|m| m.gloss.split('.').any(|g| g == gloss))
            };
            // Where sound change has worn the negative affix away but not the
            // affirmative one, a verb is negative for want of the latter.
            let mut exponents = lang.grammar.morphology.exponents.iter();
            let worn = exponents.any(|e| e.gloss() == "NEG" && e.form.0.is_empty());
            if worn && !glossed(example("negation"), "NEG") && glossed(example("transitive"), "AFF")
            {
                assert!(!glossed(example("negation"), "AFF"), "{at}");
            } else {
                assert!(glossed(example("negation"), "NEG"), "{at}");
            }
            assert!(!glossed(example("transitive"), "NEG"), "{at}");
            let s = example("polar_question");
            match syntax.polar_question {
                PolarQuestion::Particle => assert!(glossed(s, "Q"), "{at}"),
                PolarQuestion::WordOrder => {
                    let asked = [Niche::Question];
                    let moved = Lever::CLAUSE
                        .iter()
                        .any(|l| syntax.is_among(*l, &asked) != syntax.is(*l));
                    assert!(moved || order_of(s) != syntax.order(), "{at}");
                    inverted += 1;
                }
                PolarQuestion::VerbMorphology | PolarQuestion::Intonation => {}
            }
            let relativized = glossed(example("relative_object"), "REL");
            assert_eq!(relativized, syntax.relativizer.is_some(), "{at}");
            let embedded = glossed(example("complement"), "COMP");
            assert_eq!(embedded, syntax.complementizer.is_some(), "{at}");

            let i = ConceptId("i".to_owned());
            let dropped = !example("pronouns").words.iter().any(|w| is(w, &i));
            let drops = syntax.is(Lever::ProDrop);
            assert_eq!(dropped, drops, "{at}");
        }
    }
    assert!(orders.len() >= 4, "too few orders seen: {orders:?}");
    assert!(inverted > 0, "no question by word order seen");
    assert!(agreeing > 100, "adjectives agreed {agreeing} times only");
}

/// Demonstratives, numbers and classifiers stand where the levers put them,
/// and every construction follows a pattern that the grammar has the forms
/// for.
#[test]
fn constructions_follow_the_grammar() {
    use conlang_engine::grammar::construction::Available;
    use conlang_engine::grammar::functions::ClassifierUse;
    use conlang_engine::grammar::{Lever, Niche};
    let cat = catalogue();
    let mut seen: BTreeSet<(Construction, Pattern)> = BTreeSet::new();
    let mut classified = 0;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let syntax = &lang.grammar.syntax;
            let at = format!("seed {seed} {}", node.id);
            let means = Available {
                has: &|c, g| lang.grammar.morphology.has(c, g),
                heard: &|c, g| lang.grammar.morphology.is_heard(c, g),
                affix: &|u| lang.formation.affix(u).is_some(),
                words: lang.lexicon.for_concept("burn_tr").is_some(),
            };
            for c in &cat.grammar.constructions {
                let now = syntax.pattern(c.name);
                let open = c.open(&means, &syntax.constructions);
                assert_eq!(now.is_none(), open.is_empty(), "{at}: {:?}", c.name);
                if let Some(now) = now {
                    assert!(open.iter().any(|p| p.pattern == now), "{at}: {now:?}");
                    seen.insert((c.name, now));
                }
            }
            let example = |id: &str| -> Vec<WordClass> {
                let mut all = lang.sentences.examples.iter();
                let s = all.find(|s| s.id == id).expect("always there");
                let mut out = Vec::new();
                classes(&s.tree, &mut out);
                // Case may be marked by a word of its own.
                out.retain(|c| *c != WordClass::Particle);
                out
            };
            // A word of the class next to a noun, on the side of the lever.
            for (id, class, lever) in [
                (
                    "demonstrative",
                    WordClass::Determiner,
                    Lever::DemonstrativeFirst,
                ),
                ("numeral", WordClass::Numeral, Lever::NumeralFirst),
            ] {
                let words = example(id);
                let place = words.iter().position(|c| *c == class);
                let Some(place) = place else {
                    panic!("{at}: no {class:?} in {id}");
                };
                let set_apart = [Niche::Emphasis, Niche::LowNumber]
                    .iter()
                    .any(|n| syntax.is_among(lever, &[*n]) != syntax.is(lever));
                if set_apart {
                    continue;
                }
                let near = |c: &WordClass| {
                    *c == WordClass::Noun || *c == WordClass::Classifier || *c == WordClass::Numeral
                };
                let after = words.get(place + 1).is_some_and(near);
                let before = place > 0 && near(&words[place - 1]);
                let right = if syntax.is(lever) { after } else { before };
                assert!(right, "{at} {id}: {words:?}");
            }
            let counts = example("numeral").contains(&WordClass::Classifier);
            assert_eq!(counts, syntax.classifies(ClassifierUse::Counted), "{at}");
            let points = example("demonstrative").contains(&WordClass::Classifier);
            let used = [ClassifierUse::Pointed, ClassifierUse::Definite];
            assert!(
                !points || used.iter().any(|u| syntax.classifies(*u)),
                "{at}"
            );
            assert!(points || !syntax.classifies(used[0]), "{at}");
            classified += usize::from(counts);
        }
    }
    // One pattern may have two weights, by what else the grammar has.
    let all = cat.grammar.constructions.iter();
    let all = all.flat_map(|c| c.patterns.iter().map(|p| (c.name, p.pattern)));
    let all = all.collect::<BTreeSet<_>>().len();
    assert!(seen.len() * 10 >= all * 9, "only {} of {all}", seen.len());
    assert!(classified > 0, "no classifier seen");
}

/// What articles, modals and classifiers mean is a set of regions of the maps
/// that do not meet, however they came about; and the examples use a marker
/// just where the language has one for that.
#[test]
fn function_words_keep_to_their_maps() {
    use conlang_engine::grammar::functions::{ModalRange, Range, Reference, classifier_regions};
    let uses = classifier_regions();
    let (mut articles, mut verbs, mut bound, mut open) = (0, 0, 0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let (syntax, m) = (&lang.grammar.syntax, &lang.grammar.morphology);
            let at = format!("seed {seed} {}", node.id);
            for c in [Category::Definiteness, Category::Modality] {
                let mut grams = Vec::new();
                if let Some(s) = m.system(c) {
                    assert_eq!(Some(s.values[0].0.as_str()), Range::unmarked(c), "{at}");
                    grams.extend(&s.values[1..]);
                }
                if c == Category::Modality {
                    bound += grams.len();
                    verbs += syntax.modals.len();
                    grams.extend(syntax.modals.iter().map(|a| &a.gram));
                } else {
                    articles += grams.len();
                }
                let ranges = grams.iter().map(|g| {
                    let range = Range::of(c, g);
                    range.unwrap_or_else(|| panic!("{at}: no range {g}"))
                });
                let ranges: Vec<Range> = ranges.collect();
                for (i, a) in ranges.iter().enumerate() {
                    assert!(ranges[i + 1..].iter().all(|b| !a.meets(b)), "{at}: {a:?}");
                }
            }
            for a in &syntax.modals {
                assert!(lang.lexicon.for_concept(&a.concept.0).is_some(), "{at}");
            }
            let now = &syntax.classifier_uses;
            assert_eq!(now.is_empty(), syntax.classifiers.is_empty(), "{at}");
            assert!(now.is_empty() || uses.contains(now), "{at}: {now:?}");

            let glossed = |s: &Sentence, gloss: &str| {
                let morphs = s.words.iter().flat_map(|w| &w.morphs);
                let mut said = morphs.filter(|m| m.grammatical).map(|m| m.gloss.as_str());
                said.any(|g| g == gloss)
            };
            // One that sound change has worn away is not there to be seen.
            let heard = |gloss: &str| {
                let mut all = m.exponents.iter();
                let verb = syntax.modals.iter().any(|a| a.gram.0 == gloss);
                verb || all.any(|e| e.gloss() == gloss && e.is_overt() && e.process.is_none())
            };
            for s in &lang.sentences.examples {
                let flavours = ["ability", "circumstance", "duty", "knowledge"];
                let Some((flavour, force)) = s.id.split_once('_') else {
                    continue;
                };
                if flavours.contains(&flavour) {
                    let grams = m.system(Category::Modality);
                    let grams = grams.into_iter().flat_map(|s| &s.values);
                    let grams = grams.chain(syntax.modals.iter().map(|a| &a.gram));
                    let mut said = grams.filter(|g| glossed(s, &g.0));
                    if let Some(range) = said.next().and_then(ModalRange::of) {
                        assert_eq!(range.force().is_none(), force == "either", "{at} {}", s.id);
                        open += u32::from(force == "either");
                    }
                } else if s.id == "new_and_known" {
                    for r in [
                        Reference::Unique,
                        Reference::Anaphoric,
                        Reference::Introduced,
                    ] {
                        let Some(gram) = m.article_for(r).filter(|g| heard(&g.0)) else {
                            continue;
                        };
                        assert!(glossed(s, &gram.0), "{at}: no {gram} for {r:?}");
                    }
                }
            }
        }
    }
    assert!(
        articles > 50 && verbs > 20 && bound > 20,
        "{articles} {verbs} {bound}"
    );
    assert!(open > 0, "no marker of either force seen");
}

/// Where no case marks a role, an adposition does.
#[test]
fn places_are_marked() {
    let (mut by_case, mut by_adposition) = (0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let lang = &node.language;
            let mut all = lang.sentences.examples.iter();
            let place = all.find(|s| s.id == "place").expect("always there");
            let case = place
                .words
                .iter()
                .flat_map(|w| &w.morphs)
                .any(|m| m.grammatical && m.gloss.split('.').any(|g| g == "LOC"));
            let inside = lang.lexicon.for_concept("in").map(|l| l.id);
            let adposition = place.words.iter().any(|w| w.lexeme == inside);
            assert!(case || adposition, "seed {seed} {}", node.id);
            let categories = &lang.grammar.morphology.categories;
            let has = categories
                .iter()
                .any(|s| s.category == Category::Case && s.values.iter().any(|g| g.0 == "LOC"));
            assert!(has || !case, "seed {seed} {}", node.id);
            by_case += usize::from(case);
            by_adposition += usize::from(adposition);
        }
    }
    assert!(by_case > 0 && by_adposition > 0);
}

/// Every loan comes from a people the world says the borrowers met, in the
/// epoch the contact began in; its model is the lender's word of the time, and
/// its adapted form is a word the borrowers could say.
#[test]
fn loans_come_from_the_neighbours_met() {
    use conlang_engine::history::Successor;
    use conlang_engine::lexicon::Origin;
    let (mut loans, mut late, mut outside) = (0, 0, 0);
    for (seed, record) in records().iter().enumerate() {
        let all = nodes(&record.root);
        for parent in &all {
            for node in &parent.children {
                let at = format!("seed {seed} {}", node.id);
                let history = node.history.as_ref().expect("history");
                let met = record.world.meetings(&node.id);
                for c in &history.lexical_changes {
                    let Successor::Loan {
                        source,
                        from,
                        word,
                        missed,
                        ..
                    } = &c.successor
                    else {
                        continue;
                    };
                    loans += 1;
                    let meeting = met.iter().find(|m| m.lender == from);
                    let meeting = meeting.unwrap_or_else(|| panic!("{at}: never met {from}"));
                    assert_eq!(c.date_bp, meeting.date_bp, "{at}");
                    let years = (c.epoch - 1) * history.epoch_years;
                    assert_eq!(c.date_bp, history.start_bp - years, "{at}");
                    let stranger = record.outsiders.iter().find(|l| l.id == *from);
                    let lexicon = if let Some(l) = stranger {
                        outside += 1;
                        &l.lexicon
                    } else {
                        let lender = all.iter().find(|n| n.id == *from).expect("a lender");
                        // It was spoken then.
                        let start = lender.history.as_ref().expect("a branch").start_bp;
                        assert!((lender.date_bp..=start).contains(&c.date_bp), "{at}");
                        &lender.language.lexicon
                    };
                    assert!(lexicon.get(*word).is_some(), "{at}: {word:?}");
                    let earlier = if c.epoch > 1 {
                        &history.sound_changes
                    } else {
                        parent
                            .history
                            .as_ref()
                            .map_or(&history.sound_changes, |h| &h.sound_changes)
                    };
                    for law in missed {
                        let law = &earlier[*law as usize - 1];
                        assert!(law.date_bp > c.date_bp, "{at}: {}", law.name);
                    }
                    if c.epoch > 1 {
                        late += 1;
                        continue;
                    }
                    let ph = &parent.language.phonology;
                    assert!(ph.phonotactics.word_ok(source), "{at}: {source}");
                    let own = |s| ph.inventory.contains(s);
                    assert!(source.segments().into_iter().all(own), "{at}: {source}");
                }
                for l in &node.language.lexicon.lexemes {
                    if let Origin::Loan { from } = &l.origin {
                        assert!(met.iter().any(|m| m.lender == from), "{at}");
                    }
                }
            }
        }
    }
    assert!(loans > 1000, "{loans} loans in {SEEDS} families");
    assert!(late > 100, "{late} of them late");
    assert!(outside > 100, "{outside} of them from outside");
}

/// Long rule leaves more words than living side by side, and most of all
/// those of government, war and belief; and those who rule come to write.
#[test]
fn empires_leave_their_mark() {
    use conlang_engine::history::Successor;
    use conlang_engine::world::Relation;
    // Contacts, words, and words of the rulers' fields.
    let (mut ruled, mut beside) = ([0usize; 3], [0usize; 3]);
    let (mut rulers, mut writing) = (0, 0);
    let fields = &catalogue().world.realms.fields;
    for record in records() {
        for node in nodes(&record.root) {
            let Some(history) = &node.history else {
                continue;
            };
            if record.world.realm_of(&node.id).is_some() {
                rulers += 1;
                writing += usize::from(node.language.writing.is_some());
            }
            let times = record
                .world
                .rules_over(&node.id, (history.start_bp, history.end_bp));
            for m in record.world.meetings(&node.id) {
                let years = times.iter().filter(|r| r.ruler == m.lender);
                let years: u32 = years.map(|r| r.from_bp - r.to_bp).sum();
                let tally = match m.relation {
                    Relation::Rule if years >= 300 => &mut ruled,
                    Relation::Neighbours => &mut beside,
                    _ => continue,
                };
                tally[0] += 1;
                for c in &history.lexical_changes {
                    if !matches!(&c.successor, Successor::Loan { from, .. } if from == m.lender) {
                        continue;
                    }
                    tally[1] += 1;
                    let field = &record.concepts[&c.concept].field;
                    tally[2] += usize::from(fields.contains_key(field));
                }
            }
        }
    }
    assert!(ruled[0] > 10, "{ruled:?}");
    assert!(ruled[1] * beside[0] > beside[1] * ruled[0] * 3 / 2);
    assert!(ruled[2] * beside[1] > beside[2] * ruled[1]);
    assert!(writing * 10 > rulers * 8, "{writing} of {rulers}");
}

/// Peoples who never meet anybody borrow nothing, and nothing is laid to a
/// neighbour.
#[test]
fn without_contact_nothing_is_borrowed() {
    use conlang_engine::history::Successor;
    use conlang_engine::rng::Probability;
    let mut cat = catalogue().clone();
    cat.world.contact.chance = Probability::NEVER;
    cat.world.contact.later = Probability::NEVER;
    cat.world.realms.founding.clear();
    cat.world.states.sovereign.clear();
    for record in each_seed(0..10, |seed| generate(Seed(seed), &cat)) {
        for history in nodes(&record.root)
            .iter()
            .filter_map(|n| n.history.as_ref())
        {
            let mut words = history.lexical_changes.iter();
            assert!(words.all(|c| !matches!(c.successor, Successor::Loan { .. })));
            assert!(
                history
                    .sound_changes
                    .iter()
                    .all(|c| c.trigger.neighbour().is_none())
            );
            assert!(
                history
                    .grammar_changes
                    .iter()
                    .all(|c| c.neighbour.is_none())
            );
        }
    }
}

/// A law or a setting is laid to a neighbour only if the people had met it by
/// then, and only if a language of the family had the law shortly before.
#[test]
fn what_spreads_comes_from_a_neighbour_met_before() {
    use conlang_engine::history::Trigger;
    let cat = catalogue();
    let (mut laws, mut settings) = (0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let at = format!("seed {seed} {}", node.id);
            let Some(history) = &node.history else {
                continue;
            };
            let met = record.world.meetings(&node.id);
            let known =
                |id: &str, date: u32| met.iter().any(|m| m.lender == id && m.date_bp >= date);
            for c in &history.sound_changes {
                let Trigger::Neighbour { language } = &c.trigger else {
                    continue;
                };
                laws += 1;
                assert!(known(language, c.date_bp), "{at}: {}", c.name);
                let source = record.root.find(language).expect("one of the family");
                let theirs = &source.history.as_ref().expect("a branch").sound_changes;
                let window = c.date_bp..=c.date_bp + cat.world.spread.law_years;
                let same = |x: &&_| -> bool {
                    let x: &conlang_engine::history::SoundChange = x;
                    x.name == c.name && window.contains(&x.date_bp)
                };
                assert!(theirs.iter().find(same).is_some(), "{at}: {}", c.name);
            }
            for c in &history.grammar_changes {
                if let Some(language) = &c.neighbour {
                    settings += 1;
                    assert!(known(language, c.date_bp), "{at}");
                }
            }
        }
    }
    assert!(laws > 20, "{laws} laws spread");
    assert!(settings > 5, "{settings} settings spread");
}

/// A people has a word for everything but what its land never showed it, and
/// loses only words for what it left behind.
#[test]
fn words_follow_the_land() {
    let cat = catalogue();
    let (mut missing, mut lost, mut gained) = (0, 0, 0);
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let at = format!("seed {seed} {}", node.id);
            let unknown = record.world.unknown(&cat.world, &node.id);
            let lexicon = &node.language.lexicon;
            let of_land: BTreeSet<&str> = (cat.world.lands.iter())
                .flat_map(|l| l.concepts.iter().map(|c| c.0.as_str()))
                .collect();
            for c in &cat.lexicon.concepts {
                if lexicon.for_concept(&c.id.0).is_none() && of_land.contains(c.id.0.as_str()) {
                    assert!(unknown.contains(&c.id), "{at}: no word for {}", c.id.0);
                    missing += 1;
                }
            }
            let Some(history) = &node.history else {
                continue;
            };
            for l in &history.lexical_losses {
                let third = &cat.grammar.distance.third;
                let of_grammar = l.concept == *third || l.concept.0 == INCLUSIVE;
                let gone = unknown.contains(&l.concept) || of_grammar;
                assert!(gone, "{at}: {}", l.concept.0);
                assert!(lexicon.for_concept(&l.concept.0).is_none(), "{at}");
                lost += 1;
            }
            let new = history.lexical_changes.iter();
            gained += new
                .filter(|c| c.old.is_none() && of_land.contains(c.concept.0.as_str()))
                .count();
        }
    }
    assert!(
        missing > 100 && lost > 20 && gained > 20,
        "{missing} {lost} {gained}"
    );
}

/// Somebody's name is made of the language's own words, as its compounds are,
/// and is called inherited only if the parent has one of the same meaning.
#[test]
fn people_bear_names_of_their_own_words() {
    let cat = catalogue();
    let (mut kept, mut new) = (0, 0);
    for (seed, record) in records().iter().enumerate() {
        let all = nodes(&record.root);
        let parent_of = |id: &str| {
            let mut all = all.iter();
            all.find(|p| p.children.iter().any(|c| c.id == id))
        };
        for node in &all {
            let at = format!("seed {seed} {}", node.id);
            let names = &node.language.personal_names;
            assert!(names.len() >= 4, "{at}: {} names", names.len());
            assert!(names.len() <= cat.family.personal_names.count, "{at}");
            let mut seen = BTreeSet::new();
            for n in names {
                assert!(seen.insert(&n.name), "{at}: {} twice", n.name);
                let word = |c: &conlang_engine::lexicon::catalogue::ConceptId| {
                    let l = node.language.lexicon.for_concept(&c.0);
                    l.unwrap_or_else(|| panic!("{at}: no word for {}", c.0))
                };
                let longest = n.meaning.iter().map(|c| word(c).form.len()).sum::<usize>();
                assert!(n.form.len() <= longest + 1, "{at}: {}", n.form);
                if let [c] = n.meaning.as_slice() {
                    assert_eq!(n.form, word(c).form, "{at}");
                }
                let before = parent_of(&node.id).map(|p| &p.language.personal_names);
                let had = before.is_some_and(|b| b.iter().any(|x| x.meaning == n.meaning));
                assert!(had || !n.inherited, "{at}: {}", n.name);
                kept += usize::from(n.inherited);
                new += usize::from(!n.inherited);
            }
        }
        for r in &record.world.regions {
            let named = r.named.as_ref();
            assert!(named.is_none_or(|n| !n.meaning.is_empty()), "seed {seed}");
        }
    }
    assert!(kept > 100 && new > 100, "{kept} kept, {new} new");
}

/// Every land has a name, since all are settled, and no two share one. No land,
/// state or realm has that of a real language.
#[test]
fn lands_have_names_of_their_own() {
    let naming = &catalogue().family.naming;
    for (seed, record) in records().iter().enumerate() {
        let w = &record.world;
        let lands = w.regions.iter().filter_map(|r| r.name());
        let states = w.states.iter().filter_map(|s| s.named.as_ref());
        let realms = w.realms.iter().filter_map(|r| r.name.as_deref());
        for n in lands.chain(states.map(|s| s.name.as_str())).chain(realms) {
            assert!(!is_real(n, naming), "seed {seed}: {n}");
        }
        let mut names = BTreeSet::new();
        for (i, r) in record.world.regions.iter().enumerate() {
            let n = r.name();
            let n = n.unwrap_or_else(|| panic!("seed {seed}: region {i} has no name"));
            assert!(names.insert(n), "seed {seed}: {n} twice");
        }
    }
}

/// One romanization serves a family and its neighbours: a sound has the same
/// spelling in every language, and no other sound has it.
#[test]
fn a_family_has_one_romanization() {
    // Letters outside the Latin alphabet are for a sound of a language or
    // two; diacritics write the rest.
    let special = |s: &str| s.chars().any(|c| ('\u{0250}'..='\u{02AF}').contains(&c));
    let mut common = Vec::new();
    for (seed, record) in records().iter().enumerate() {
        let mut sound_of = std::collections::BTreeMap::new();
        let family = nodes(&record.root).into_iter().map(|n| {
            let l = &n.language;
            (&l.phonology.inventory, &l.orthography)
        });
        let outside = record
            .outsiders
            .iter()
            .map(|l| (&l.inventory, &l.orthography));
        for (inventory, orthography) in family.chain(outside) {
            for s in inventory.all() {
                let spelling = &orthography.spellings[&s];
                assert_eq!(*spelling, record.romanization.spell(s), "seed {seed} /{s}/");
                let first = *sound_of.entry(spelling.clone()).or_insert(s);
                assert_eq!(first, s, "seed {seed}: both are {spelling}");
            }
        }
        for node in nodes(&record.root) {
            let l = &node.language;
            for x in &l.lexicon.lexemes {
                let spelling = &l.renderings[&x.id.0].spelling;
                assert_eq!(*spelling, l.orthography.spell(&x.form), "seed {seed}");
            }
        }
        let nodes = nodes(&record.root);
        for (&s, letter) in &record.romanization.letters {
            let has = |n: &&&LanguageNode| n.language.phonology.inventory.contains(s);
            if special(letter) && nodes.iter().filter(has).count() > 2 {
                common.push(format!("seed {seed}: /{s}/ {letter}"));
            }
        }
    }
    assert!(common.len() as u64 * 20 < SEEDS, "{common:?}");
}

/// Only the proto-language is "Proto-" in print. An ancestor with one living
/// descendant is an older stage of it, and any other has a name of its own,
/// from what the record says of its speakers.
#[test]
fn ancestors_are_named_by_what_is_known_of_them() {
    use conlang_engine::grammar::terms;
    use conlang_engine::names::NameSource;
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let at = format!("seed {seed} {}", node.id);
            let name = &node.language.name;
            let source = node.language.named_after.as_ref().expect("a source");
            let root = node.history.is_none();
            assert_eq!(node.printed_name().starts_with("Proto-"), root, "{at}");
            assert!(!name.starts_with("Proto-"), "{at}");
            if root || node.children.is_empty() {
                assert!(matches!(source, NameSource::Word(_)), "{at}");
                continue;
            }
            let written = node.language.writing.is_some();
            let below = nodes(node);
            let named = |id: &String| {
                let found = below.iter().find(|n| n.id == *id).expect("a descendant");
                found.language.name.as_str()
            };
            // Nothing English is joined to an invented name: it is a word of
            // its own, unless the name is a genitive in the language that
            // the place has its name from.
            let place = |place: Option<&str>, named_in: &str, own: bool| {
                let place = place.expect("a name");
                if !own {
                    assert_eq!(*name, format!("Common {place}"), "{at}");
                    assert!(!written, "{at}: known from writing");
                    return;
                }
                assert!(name != place && !name.contains(' '), "{at}: {name}");
                let namer = record.root.find(named_in).expect("a language");
                let systems = &namer.language.grammar.morphology.categories;
                let mut cases = systems
                    .iter()
                    .filter(|s| s.category == terms::Category::Case);
                assert!(cases.any(|s| s.values.iter().any(|g| g.0 == "GEN")), "{at}");
            };
            let living: Vec<_> = (below.iter())
                .filter(|n| n.children.is_empty() && n.date_bp == 0)
                .collect();
            let kind = match source {
                NameSource::Stage { language } => {
                    assert!(living.len() == 1 && living[0].id == *language, "{at}");
                    let stage = match (written, node.date_bp) {
                        (false, _) => "Pre-",
                        (true, 1000..) => "Ancient ",
                        (true, _) => "Old ",
                    };
                    assert_eq!(*name, format!("{stage}{}", named(language)), "{at}");
                    if written { "stage" } else { "stage unwritten" }
                }
                NameSource::Land { land, own } => {
                    let home = record.world.people(&node.id).map(|p| p.home);
                    assert_eq!(home, Some(*land), "{at}");
                    let region = record.world.region(*land);
                    let named = region.and_then(|r| r.named.as_ref()).expect("a name");
                    place(Some(&named.name), &named.named_in, *own);
                    if *own { "land's own" } else { "land" }
                }
                NameSource::Realm { own } => {
                    let realm = record.world.realm_of(&node.id).expect("a realm");
                    place(realm.name.as_deref(), &realm.ruler, *own);
                    if *own { "realm's own" } else { "realm" }
                }
                NameSource::Settlers(words) => {
                    assert_eq!(words.len(), 2, "{at}");
                    "settlers"
                }
                NameSource::Blend(two) => {
                    let first = named(&two[0]).chars().next();
                    assert!(name.chars().next() == first && two[0] != two[1], "{at}");
                    "blend"
                }
                NameSource::Combined(two) => {
                    let maker = below.iter().find(|n| n.id == two[0]);
                    let made = &maker.expect("a descendant").language.formation;
                    let suffix = made.affix(AffixUse::Having).is_some_and(|a| a.suffix);
                    assert!(suffix && made.head_last, "{at}");
                    assert!(name.ends_with(&format!("-{}", named(&two[1]))), "{at}");
                    "combined"
                }
                NameSource::Word(_) => {
                    println!("{at}: {name}");
                    "word"
                }
            };
            // A second older stage of one language has to do otherwise.
            if living.len() == 1 && kind != "stage" {
                let stage = |n: &&LanguageNode| {
                    let after = n.language.named_after.as_ref();
                    matches!(after, Some(NameSource::Stage { .. }))
                };
                assert!(below.iter().any(stage), "{at}");
            }
            *seen.entry(kind).or_default() += 1;
        }
    }
    println!("{seen:?}");
    let kinds = ["land", "land's own", "realm", "realm's own", "settlers"];
    for kind in kinds
        .into_iter()
        .chain(["blend", "combined", "stage", "stage unwritten"])
    {
        assert!(
            !all_seeds() || seen.contains_key(kind),
            "no {kind}: {seen:?}"
        );
    }
}

/// A literal translation is there only where it says something else than the
/// free one.
#[test]
fn literal_translations_differ_from_the_free_ones() {
    let mut seen = 0;
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root) {
            let s = &node.language.sentences;
            for s in s.examples.iter().chain(&s.text) {
                let Some(literal) = &s.literal else { continue };
                let bare = |t: &str| t.trim_matches(['“', '”']).to_owned();
                assert_ne!(
                    bare(literal),
                    bare(&s.translation),
                    "seed {seed} {}",
                    node.id
                );
                seen += 1;
            }
        }
    }
    assert!(seen > 100, "only {seen} literal translations");
}
