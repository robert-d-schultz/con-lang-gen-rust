//! Invariants of writing systems, from docs/parts/writing.md.

use crate::records::all_seeds;
use std::collections::{BTreeMap, BTreeSet};

use conlang_engine::FamilyRecord;
use conlang_engine::history::events::Successor;
use conlang_engine::phonology::Segment;
use conlang_engine::record::LanguageNode;
use conlang_engine::writing::change::{HandChange, joined, mirrored, restyled};
use conlang_engine::writing::script::Letter;
use conlang_engine::writing::steps;
use conlang_engine::writing::{
    Abecedary, Change, Convention, Direction, Division, Feature, Glyph, Naming, Nib, Placement,
    Role, ScriptKind, ScriptOrigin, Sign, SignId, Writing,
};

const SEEDS: u64 = 80;

fn records() -> Vec<&'static FamilyRecord> {
    crate::records(SEEDS)
}

/// Calls `check` for every language, with its parent and a label.
fn each(mut check: impl FnMut(&str, &LanguageNode, Option<&LanguageNode>)) {
    fn walk<'a>(
        seed: u64,
        node: &'a LanguageNode,
        parent: Option<&'a LanguageNode>,
        check: &mut dyn FnMut(&str, &LanguageNode, Option<&LanguageNode>),
    ) {
        check(&format!("seed {seed} {}", node.id), node, parent);
        for c in &node.children {
            walk(seed, c, Some(node), check);
        }
    }
    for r in records() {
        walk(r.seed.0, &r.root, None, &mut check);
    }
}

fn find<'a>(node: &'a LanguageNode, id: &str) -> Option<&'a LanguageNode> {
    if node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|c| find(c, id))
}

#[test]
fn the_right_languages_are_written() {
    each(|at, node, parent| {
        let written = node.language.writing.is_some();
        if parent.is_none() {
            assert!(!written, "{at}: the proto-language has no writing");
        }
        if node.children.is_empty() && node.date_bp > 0 {
            assert!(written, "{at}: known from texts, but not written");
        }
        if parent.is_some_and(|p| p.language.writing.is_some()) {
            assert!(written, "{at}: writing was forgotten");
        }
    });
    for r in records() {
        let mut stack = vec![&r.root];
        let mut any = false;
        while let Some(n) = stack.pop() {
            any |= n.language.writing.is_some();
            stack.extend(&n.children);
        }
        assert!(any, "seed {}: no script", r.seed.0);
    }
}

#[test]
fn everything_is_written_in_the_languages_own_signs() {
    each(|at, node, _| {
        let l = &node.language;
        let words = l.sentences.examples.iter().chain(&l.sentences.text);
        let mut tokens = words.flat_map(|s| &s.words);
        let Some(w) = &l.writing else {
            assert!(tokens.all(|t| t.written.is_none()), "{at}");
            return;
        };
        let signs: BTreeSet<char> = w.script.signs.iter().map(|s| s.char).collect();
        let ok = |s: &str| !s.is_empty() && s.chars().all(|c| signs.contains(&c));
        for x in &l.lexicon.lexemes {
            let written = &w.words[&x.id.0];
            assert!(ok(&written.text), "{at}: {} is {written:?}", x.form);
            assert!(!written.transliteration.is_empty(), "{at}: {}", x.form);
        }
        for t in tokens {
            // Only an ending with no sounds the script writes may vanish.
            match &t.written {
                Some(s) => assert!(ok(s), "{at}: {}", t.spelling),
                None => assert!(t.lexeme.is_none(), "{at}: {} is blank", t.spelling),
            }
        }
    });
}

/// Every mark for a feature or a tone stands on some letter: in a word, or on
/// a phoneme of the language. Every letter that words are written with has a
/// value. A script that shows a feature by a mark has one.
#[test]
fn no_mark_or_letter_is_idle() {
    let mut marks = 0;
    each(|at, node, _| {
        let l = &node.language;
        let Some(w) = &l.writing else {
            return;
        };
        let s = &w.script;
        let tokens = l.sentences.examples.iter().chain(&l.sentences.text);
        let tokens = tokens
            .flat_map(|s| &s.words)
            .filter_map(|t| t.written.as_ref());
        let words = w.words.values().map(|x| &x.text);
        let seen: BTreeSet<char> = tokens.chain(words).flat_map(|t| t.chars()).collect();
        let bare = |seg| Letter { seg, tone: None };
        let phonemes = w.spelling.phonemes.values();
        let on: BTreeSet<Role> = phonemes.flat_map(|p| s.roles(&[bare(*p)])).collect();
        for x in &s.signs {
            match &x.role {
                Role::FeatureMark { .. } | Role::ToneMark { .. } => {
                    marks += 1;
                    let used = seen.contains(&x.char) || on.contains(&x.role);
                    assert!(used, "{at}: {:?} is on nothing", x.role);
                }
                Role::Letter { sound } if seen.contains(&x.char) => {
                    let part = s.digraphs.values().flatten().any(|p| p == sound);
                    let valued = w.spelling.values.contains_key(sound);
                    assert!(valued || part, "{at}: {sound} writes nothing");
                }
                _ => {}
            }
        }
        for (f, how) in &s.conventions {
            let shows = |r: &Role| match r {
                Role::FeatureMark { feature } => feature == f,
                Role::ToneMark { .. } => *f == Feature::Tone,
                _ => false,
            };
            let has = s.signs.iter().any(|x| shows(&x.role));
            assert!(*how != Convention::Mark || has, "{at}: no mark for {f:?}");
        }
    });
    assert!(marks > 50, "{marks}");
}

/// A word younger than the date that the spelling follows says since when it is
/// spelled, and no other does. Loans come in at their date, and other new words
/// are there, if hardly in use, since the branch began.
#[test]
fn later_words_are_known_as_such() {
    let mut later = 0;
    for r in records() {
        for node in r.root.nodes() {
            let Some(w) = &node.language.writing else {
                continue;
            };
            let follows = w.spelling.follows_bp;
            let line = r.root.nodes().into_iter();
            let line: Vec<_> = line
                .filter(|n| n.id == "proto" || node.id.starts_with(&n.id))
                .collect();
            // A word may also get a new meaning, long after it came.
            let came: BTreeMap<u32, u32> = line
                .windows(2)
                .filter_map(|n| Some((&n[0].language.lexicon, n[1].history.as_ref()?)))
                .flat_map(|(old, h)| {
                    let new = h.lexical_changes.iter().rev();
                    let new = new.filter(|c| old.get(c.new).is_none());
                    new.map(|c| {
                        let came = if c.enters_late() {
                            c.date_bp
                        } else {
                            h.start_bp
                        };
                        (c.new.0, came)
                    })
                })
                .collect();
            for (id, word) in &w.words {
                let at = format!("seed {} {}: {id}", r.seed.0, node.id);
                match word.since_bp {
                    Some(d) => {
                        assert!(d < follows, "{at}");
                        assert!(came.get(id).is_some_and(|c| *c >= d), "{at}");
                    }
                    None => assert!(came.get(id).is_none_or(|c| *c >= follows), "{at}"),
                }
                later += usize::from(word.since_bp.is_some() && word.once.is_some());
            }
        }
    }
    assert!(later > 50, "{later}");
}

/// No sound is left out for want of a sign.
#[test]
fn every_letter_has_a_sign() {
    each(|at, node, _| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let s = &w.script;
        let check = |segs: Vec<conlang_engine::phonology::Segment>| {
            let letters: Vec<Letter> = segs
                .into_iter()
                .map(|seg| Letter { seg, tone: None })
                .collect();
            for role in s.roles(&letters) {
                assert!(s.sign(&role).is_some(), "{at}: no sign for {role:?}");
            }
        };
        for x in &node.language.lexicon.lexemes {
            let word = w.words[&x.id.0].clone();
            let letters = word.foreign.map(|f| f.letters).or(word.once);
            check(letters.map_or_else(|| x.form.segments(), |m| m.0));
        }
        for seg in node.language.phonology.inventory.all() {
            check(vec![w.spelling.phonemes[&seg]]);
        }
    });
}

#[test]
fn signs_are_told_apart() {
    let mut chars = 0;
    for r in records() {
        let mut seen = BTreeSet::new();
        let mut stack = vec![&r.root];
        while let Some(n) = stack.pop() {
            stack.extend(&n.children);
            let Some(w) = &n.language.writing else {
                continue;
            };
            let signs = &w.script.signs;
            let looks: Vec<_> = signs
                .iter()
                .map(conlang_engine::writing::Sign::look)
                .collect();
            let ids: BTreeSet<SignId> = signs.iter().map(|s| s.id).collect();
            assert_eq!(ids.len(), signs.len());
            for (i, a) in signs.iter().enumerate() {
                assert!(seen.insert(a.char), "a code point serves two signs");
                assert!(matches!(u32::from(a.char), 0xE000..=0xF8FF | 0xF0000..=0xFFFFD));
                assert!(!a.glyph.0.is_empty());
                chars += 1;
                for (j, b) in signs.iter().enumerate().skip(i + 1) {
                    assert!(
                        a.mark != b.mark || looks[i].distance(&looks[j]) > 0,
                        "seed {} {}: {:?} and {:?} look alike: {} | {}",
                        r.seed.0,
                        n.id,
                        a.role,
                        b.role,
                        a.glyph,
                        b.glyph
                    );
                    assert!(a.role != b.role, "{} twice", a.transliteration);
                }
            }
        }
    }
    assert!(chars > 1000);
}

/// Runs a branch's log on the signs it began with.
fn replay(w: &Writing, parent: Option<&LanguageNode>) -> BTreeMap<SignId, Glyph> {
    let mut signs: BTreeMap<SignId, Glyph> = BTreeMap::new();
    let first = |id: &SignId| {
        let s = w.script.signs.iter().find(|s| s.id == *id)?;
        Some(s.first.clone().unwrap_or_else(|| s.glyph.clone()))
    };
    let made: BTreeSet<SignId> = w
        .changes
        .iter()
        .flat_map(|c| match &c.change {
            Change::NewLetter { signs, .. }
            | Change::Determinatives { signs, .. }
            | Change::Numbers { signs, .. } => signs.clone(),
            Change::Division { sign, .. } => sign.iter().copied().collect(),
            Change::Stop { sign, .. } => vec![*sign],
            _ => Vec::new(),
        })
        .collect();
    let inherited = matches!(w.origin, ScriptOrigin::Inherited { .. });
    let old = parent.and_then(|p| p.language.writing.as_ref());
    for s in &w.script.signs {
        let from_parent = old
            .filter(|_| inherited)
            .and_then(|o| o.script.signs.iter().find(|x| x.id == s.id));
        match from_parent {
            Some(x) => {
                signs.insert(s.id, x.glyph.clone());
            }
            // One made in a reform joins when the log says so; the marks
            // made then are not in it, and never change.
            None if inherited && made.contains(&s.id) => {}
            None => signs.extend(first(&s.id).map(|g| (s.id, g))),
        }
    }
    for c in &w.changes {
        match &c.change {
            Change::NewLetter { signs: new, .. }
            | Change::Determinatives { signs: new, .. }
            | Change::Numbers { signs: new, .. } => {
                signs.extend(new.iter().filter_map(|id| Some((*id, first(id)?))));
            }
            Change::Division { sign: new, .. } => {
                signs.extend(new.iter().filter_map(|id| Some((*id, first(id)?))));
            }
            Change::Stop { sign, .. } => signs.extend(first(sign).map(|g| (*sign, g))),
            Change::Turned { spared, .. } => {
                for (id, g) in &mut signs {
                    let is_mark = |s: &Sign| s.id == *id && s.mark.is_some();
                    if !spared.contains(id) && !w.script.signs.iter().any(is_mark) {
                        *g = mirrored(g);
                    }
                }
            }
            Change::Hand { how, spared } => {
                for (id, g) in &mut signs {
                    if !spared.contains(id) {
                        *g = restyled(*how, g);
                    }
                }
            }
            Change::Redrawn {
                sign,
                before,
                after,
                ..
            } => {
                let g = signs.get_mut(sign).expect("a sign of the script");
                assert_eq!(g, before);
                *g = after.clone();
            }
            _ => {}
        }
    }
    signs
}

#[test]
fn the_log_gives_the_signs() {
    each(|at, node, parent| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let replayed = replay(w, parent);
        for s in &w.script.signs {
            assert_eq!(replayed.get(&s.id), Some(&s.glyph), "{at}: {:?}", s.role);
        }
        let dates: Vec<u32> = w.changes.iter().map(|c| c.date_bp).collect();
        assert!(dates.is_sorted_by(|a, b| a >= b), "{at}: {dates:?}");
    });
}

#[test]
fn scripts_come_from_somewhere() {
    let (mut borrowed, mut from_outside) = (0, 0);
    for r in records() {
        for l in &r.outsiders {
            let Some(w) = &l.writing else {
                continue;
            };
            assert!(!matches!(w.origin, ScriptOrigin::Inherited { .. }));
            assert_eq!(w.words.len(), l.lexicon.lexemes.len());
        }
        let mut stack: Vec<(&LanguageNode, Option<&LanguageNode>)> = vec![(&r.root, None)];
        while let Some((n, parent)) = stack.pop() {
            stack.extend(n.children.iter().map(|c| (c, Some(n))));
            let Some(w) = &n.language.writing else {
                continue;
            };
            let begun = n.history.as_ref().map_or(0, |h| h.start_bp);
            match &w.origin {
                ScriptOrigin::Invented { date_bp } => {
                    assert_eq!(w.maker, n.id);
                    assert!((n.date_bp..=begun).contains(date_bp));
                }
                ScriptOrigin::Inherited { from } => {
                    let p = parent.expect("a daughter");
                    assert_eq!(*from, p.id);
                    let old = p.language.writing.as_ref().expect("written");
                    assert_eq!(old.maker, w.maker);
                }
                ScriptOrigin::Borrowed { from, date_bp } => {
                    borrowed += 1;
                    assert!((n.date_bp..=begun).contains(date_bp));
                    if let Some(l) = r.outsiders.iter().find(|l| l.id == *from) {
                        let theirs = l.writing.as_ref().expect("written");
                        let (ScriptOrigin::Invented { date_bp: since }
                        | ScriptOrigin::Borrowed { date_bp: since, .. }) = &theirs.origin
                        else {
                            panic!("a script from nowhere");
                        };
                        assert!(since >= date_bp);
                        assert_eq!(theirs.maker, w.maker);
                        from_outside += 1;
                        continue;
                    }
                    let lender = find(&r.root, from).expect("a language");
                    // It was spoken, and written, at the time.
                    let start = lender.history.as_ref().map_or(u32::MAX, |h| h.start_bp);
                    assert!((lender.date_bp..=start).contains(date_bp));
                    assert!(lender.language.writing.is_some());
                }
            }
        }
    }
    assert!(borrowed > 20);
    assert!(from_outside > 5, "{from_outside}");
}

/// A word that keeps a foreign spelling was borrowed, by the language or an
/// ancestor, from the language named, and both write with letters of one
/// descent.
#[test]
fn foreign_spellings_come_with_loans() {
    let mut kept = 0;
    for r in records() {
        for node in r.root.nodes() {
            let Some(w) = &node.language.writing else {
                continue;
            };
            for (id, word) in &w.words {
                let Some(from) = word.foreign.as_ref().map(|f| &f.from) else {
                    continue;
                };
                kept += 1;
                let at = format!("seed {} {}: {id}", r.seed.0, node.id);
                assert!(word.once.is_none(), "{at}");
                assert!(!word.text.is_empty(), "{at}");
                let line = r.root.nodes().into_iter();
                let line = line.filter(|n| node.id.starts_with(&n.id));
                let mut changes = line
                    .filter_map(|n| n.history.as_ref())
                    .flat_map(|h| &h.lexical_changes);
                let borrowed = changes.any(|c| {
                    let lender = match &c.successor {
                        Successor::Loan { from, .. } => Some(from),
                        _ => None,
                    };
                    c.new.0 == *id && lender == Some(from)
                });
                assert!(borrowed, "{at}");
                assert!(matches!(
                    w.script.kind,
                    ScriptKind::Alphabet | ScriptKind::Abjad
                ));
            }
        }
    }
    assert!(kept > 20, "{kept}");
}

/// What an older spelling says a word sounded like is what it sounded like:
/// it has a spelling of its own only where sound laws have changed it since.
#[test]
fn older_spellings_are_common_but_not_everywhere() {
    let (mut old, mut all) = (0, 0);
    each(|_, node, _| {
        if let Some(w) = &node.language.writing {
            old += w.words.values().filter(|x| x.once.is_some()).count();
            all += w.words.len();
            let silent = w.spelling.values.values();
            for v in silent {
                assert!(v.silent || !v.sounds.is_empty());
            }
        }
    });
    assert!(old * 10 > all && old * 10 < all * 9, "{old} of {all}");
}

#[test]
fn word_signs_share_an_element_by_field() {
    let mut found = false;
    let (mut sounds, mut all) = (0, 0);
    each(|at, node, _| {
        let Some(w) = node
            .language
            .writing
            .as_ref()
            .filter(|w| w.script.logograms)
        else {
            return;
        };
        found = true;
        let words = w.script.signs.iter();
        let words = words.filter(|s| matches!(s.role, Role::Word { .. }));
        let mut called = BTreeSet::new();
        for s in words {
            let name = &s.transliteration;
            assert!(called.insert(name), "{at}: two signs are called {name}");
        }
        for s in &w.script.signs {
            if let Role::Word {
                concept,
                element,
                sound,
            } = &s.role
            {
                assert!(
                    element.is_none() || s.glyph.0.len() > 1 || w.changes.len() > 1,
                    "{at} {concept}"
                );
                assert!(sound.is_none() || element.is_some(), "{at} {concept}");
                sounds += u32::from(sound.is_some());
                all += 1;
            }
        }
    });
    assert!(found, "no seed has word signs");
    // Most also hold the sign of the syllable their word began with.
    assert!(sounds * 2 > all, "{sounds} of {all}");
}

/// How a script is used: its direction, what divides its text, and whether
/// it has determinatives.
fn usage(w: &Writing) -> (Direction, Division, bool, bool, bool) {
    let has = |r: &Role| w.script.sign(r).is_some();
    (
        w.script.direction,
        w.script.division,
        has(&Role::SentenceEnd),
        has(&Role::TextEnd),
        w.script.determinatives.is_some(),
    )
}

/// The parent's usage and the log give the daughter's. Each way of using a
/// script occurs, and each changes somewhere.
#[test]
fn the_log_gives_the_usage() {
    let mut changed = BTreeMap::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    each(|at, node, parent| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let now = usage(w);
        seen.insert(format!("{:?}", now.0));
        seen.insert(format!("{:?}", now.1));
        assert_eq!(
            now.1 == Division::Sign,
            w.script.sign(&Role::Divider).is_some(),
            "{at}"
        );
        let old = parent.and_then(|p| p.language.writing.as_ref());
        let mut then = old
            .filter(|_| matches!(w.origin, ScriptOrigin::Inherited { .. }))
            .map(usage);
        for c in &w.changes {
            let mut then = then.as_mut();
            let what = match &c.change {
                Change::Turned { to, .. } => {
                    if let Some(u) = &mut then {
                        assert_ne!(u.0, *to, "{at}");
                        u.0 = *to;
                    }
                    "turned"
                }
                Change::Division { from, to, sign } => {
                    assert_eq!(sign.is_some(), *to == Division::Sign, "{at}");
                    if let Some(u) = &mut then {
                        assert_eq!(u.1, *from, "{at}");
                        u.1 = *to;
                    }
                    "division"
                }
                Change::Stop { role, used, .. } => {
                    if let Some(u) = &mut then {
                        let slot = if *role == Role::SentenceEnd {
                            &mut u.2
                        } else {
                            &mut u.3
                        };
                        assert_ne!(*slot, *used, "{at}");
                        *slot = *used;
                    }
                    if *used { "stop gained" } else { "stop lost" }
                }
                Change::Determinatives { placement, .. } => {
                    if let Some(u) = &mut then {
                        u.4 = placement.is_some();
                    }
                    "determinatives"
                }
                _ => continue,
            };
            *changed.entry(what).or_insert(0) += 1;
        }
        if let Some(then) = then {
            assert_eq!(then, now, "{at}");
        }
    });
    assert_eq!(seen.len(), 5, "{seen:?}");
    assert_eq!(changed.len(), 5, "{changed:?}");
}

/// Every number up to the limit of a script reads back as itself, from signs
/// that the script has. The parent's way of writing them and the log give
/// the daughter's.
#[test]
fn numbers_read_back() {
    let mut ways = BTreeMap::new();
    let mut changed = BTreeSet::new();
    each(|at, node, parent| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let system = |w: &Writing| w.script.numbers.as_ref().map(|n| n.system);
        let old = parent.and_then(|p| p.language.writing.as_ref());
        let old = old.filter(|_| matches!(w.origin, ScriptOrigin::Inherited { .. }));
        let mut then = old.map(system);
        for c in &w.changes {
            if let Change::Numbers {
                system,
                from,
                signs,
            } = &c.change
            {
                assert!(then != Some(*system), "{at}");
                assert!(system.is_some() || signs.is_empty(), "{at}");
                then = Some(*system);
                changed.insert((system.is_some(), from.is_some()));
            }
        }
        assert!(then.is_none_or(|t| t == system(w)), "{at}: {then:?}");
        let Some(numbers) = &w.script.numbers else {
            let number = |s: &Sign| matches!(s.role, Role::Number { .. });
            assert!(!w.script.signs.iter().any(number), "{at}");
            return;
        };
        *ways.entry(format!("{:?}", numbers.system)).or_insert(0) += 1;
        let distinct: BTreeSet<&SignId> = numbers.signs.values().collect();
        assert_eq!(distinct.len(), numbers.signs.len(), "{at}");
        for s in &w.script.signs {
            if let Role::Number { value } = s.role {
                assert_eq!(numbers.signs.get(&value), Some(&s.id), "{at}");
            }
        }
        for n in (1..=numbers.limit().min(1200)).chain([numbers.limit()]) {
            let signs = numbers.write(n).expect("within the limit");
            assert_eq!(numbers.read(&signs), Some(n), "{at}");
            assert!(w.script.number(n).is_some(), "{at}: {n}");
        }
        assert_eq!(numbers.write(numbers.limit() + 1), None);
    });
    assert_eq!(ways.len(), 3, "{ways:?}");
    assert_eq!(changed.len(), 3, "{changed:?}");
}

/// Setting a line in reverse keeps every mark behind its letter, and doing
/// it twice gives the line again.
#[test]
fn text_set_in_reverse_keeps_its_marks() {
    let mut reversed = 0;
    each(|at, node, _| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let is_mark = |c: char| {
            let sign = w.script.signs.iter().find(|s| s.char == c);
            sign.is_some_and(|s| s.mark.is_some())
        };
        for x in w.words.values() {
            let set = w.script.as_set(&x.text);
            assert_eq!(w.script.as_set(&set), x.text, "{at}");
            assert!(!set.starts_with(is_mark), "{at}: a mark without a letter");
            reversed += usize::from(set != x.text);
        }
    });
    assert!(reversed > 100);
}

/// Determinatives stand with words of their field, on their side, and only
/// where the word's own sign does not show the field.
#[test]
fn determinatives_tell_the_field() {
    let mut found = 0;
    for r in records() {
        for node in r.root.nodes() {
            let l = &node.language;
            let Some(w) = &l.writing else {
                continue;
            };
            for x in &l.lexicon.lexemes {
                let text = &w.words[&x.id.0].text;
                let silent: Vec<(usize, &str)> = text
                    .chars()
                    .enumerate()
                    .filter_map(|(k, c)| {
                        let sign = w.script.signs.iter().find(|s| s.char == c)?;
                        match &sign.role {
                            Role::Determinative { field } => Some((k, field.as_str())),
                            _ => None,
                        }
                    })
                    .collect();
                assert!(silent.len() <= 1);
                let Some(&(at, field)) = silent.first() else {
                    continue;
                };
                found += 1;
                assert_eq!(r.concepts[&x.concepts[0]].field, field);
                let before = w.script.determinatives == Some(Placement::Before);
                let edge = if before { 0 } else { text.chars().count() - 1 };
                assert_eq!(at, edge);
            }
        }
    }
    assert!(found > 50, "{found}");
}

/// A sound written with two letters has none of its own, and both letters
/// are the script's. The log tells which pairs there are.
#[test]
fn digraphs_are_made_of_the_scripts_letters() {
    let mut found = 0;
    each(|at, node, parent| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let s = &w.script;
        for (&sound, parts) in &s.digraphs {
            found += 1;
            assert!(s.sign(&Role::Letter { sound }).is_none(), "{at}: {sound}");
            assert_ne!(parts[0], parts[1], "{at}");
            for &sound in parts {
                assert!(s.sign(&Role::Letter { sound }).is_some(), "{at}: {sound}");
            }
            let word = [Letter {
                seg: sound,
                tone: None,
            }];
            assert_eq!(s.spell(&word).chars().count(), 2, "{at}: {sound}");
        }
        let different: BTreeSet<_> = s.digraphs.values().collect();
        assert_eq!(different.len(), s.digraphs.len(), "{at}: one pair twice");
        let old = parent.and_then(|p| p.language.writing.as_ref());
        let Some(old) = old.filter(|_| matches!(w.origin, ScriptOrigin::Inherited { .. })) else {
            return;
        };
        let mut pairs = old.script.digraphs.clone();
        for c in &w.changes {
            match &c.change {
                Change::Digraph { sound, letters } => {
                    pairs.insert(*sound, *letters);
                }
                Change::NewLetter { sound, .. }
                | Change::Reassigned { to: sound, .. }
                | Change::PairDropped { sound, .. } => {
                    pairs.remove(sound);
                }
                Change::Dropped { sound } => {
                    assert!(!pairs.contains_key(sound), "{at}: {sound} has no letter");
                }
                _ => {}
            }
        }
        assert_eq!(pairs, s.digraphs, "{at}");
    });
    assert!(found > 10, "{found}");
}

/// Joined letters are drawn from the two as they are now, and the log tells
/// which are joined.
#[test]
fn ligatures_follow_their_letters() {
    let mut found = 0;
    each(|at, node, parent| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let glyph = |id: SignId| w.script.signs.iter().find(|s| s.id == id).map(|s| &s.glyph);
        for l in &w.script.ligatures {
            found += 1;
            let [a, b] = l.signs.map(|id| glyph(id).expect("a sign of the script"));
            assert_eq!(
                l.glyph,
                joined(a, b, w.script.direction, w.script.hand.thickness),
                "{at}"
            );
        }
        let old = parent.and_then(|p| p.language.writing.as_ref());
        let Some(old) = old.filter(|_| matches!(w.origin, ScriptOrigin::Inherited { .. })) else {
            return;
        };
        let mut pairs: Vec<[SignId; 2]> = old.script.ligatures.iter().map(|l| l.signs).collect();
        for c in &w.changes {
            if let Change::Ligature { signs, used } = &c.change {
                if *used {
                    pairs.push(*signs);
                } else {
                    pairs.retain(|p| p != signs);
                }
            }
        }
        // One goes with a letter that is dropped.
        pairs.retain(|p| p.iter().all(|&id| glyph(id).is_some()));
        let now: Vec<[SignId; 2]> = w.script.ligatures.iter().map(|l| l.signs).collect();
        assert_eq!(pairs, now, "{at}");
    });
    assert!(found > 20, "{found}");
}

/// Every letter has its place and its name. Inherited ones keep their order,
/// and new ones follow. A word that names a letter began with its sound, and a
/// letter called by its sound is called by its own, or by the likest that the
/// language has, but never as another letter is.
#[test]
fn letters_have_names_and_an_order() {
    let (mut words, mut out_of_step, mut foreign) = (0, 0, 0);
    let (mut own, mut other) = (0, 0);
    each(|at, node, parent| {
        let l = &node.language;
        let Some(w) = &l.writing else {
            return;
        };
        let s = &w.script;
        let Some(order) = &s.abecedary else {
            assert_eq!(s.kind, ScriptKind::Syllabary, "{at}");
            return;
        };
        let ids = |a: &Abecedary| a.letters.iter().map(|l| l.sign).collect::<Vec<_>>();
        let here = ids(order);
        let is_letter = |s: &&Sign| matches!(s.role, Role::Letter { .. } | Role::Carrier);
        let letters = s.signs.iter().filter(is_letter).map(|s| s.id);
        let set: BTreeSet<SignId> = here.iter().copied().collect();
        assert_eq!(set, letters.collect(), "{at}");
        assert_eq!(set.len(), here.len(), "{at}");
        if let Some(old) = parent.and_then(|p| p.language.writing.as_ref())
            && matches!(w.origin, ScriptOrigin::Inherited { .. })
            && let Some(old) = &old.script.abecedary
        {
            let mut kept = ids(old);
            kept.retain(|id| set.contains(id));
            assert_eq!(here[..kept.len()], kept, "{at}");
        }
        if order.naming == Naming::Sounds {
            let names: BTreeSet<_> = order.letters.iter().map(|n| n.name.segments()).collect();
            assert_eq!(names.len(), here.len(), "{at}: two letters have one name");
        }
        for n in &order.letters {
            assert!(
                l.phonology.phonotactics.word_ok(&n.name),
                "{at}: {}",
                n.name
            );
            let sign = s.signs.iter().find(|s| s.id == n.sign).expect("a sign");
            // One that no word may begin with is replaced by the likest.
            if order.naming == Naming::Sounds
                && let Role::Letter { sound } = sign.role
                && l.phonology.inventory.contains(sound)
            {
                let is_own = n.name.segments()[0] == sound;
                *(if is_own { &mut own } else { &mut other }) += 1;
            }
            let Some(id) = n.lexeme else {
                foreign += usize::from(n.meaning.is_some());
                continue;
            };
            assert_eq!(n.name, l.lexicon.get(id).expect("a word").form, "{at}");
            let refitted = w.changes.iter().any(|c| c.change == Change::Reform);
            if refitted || !matches!(w.origin, ScriptOrigin::Invented { .. }) {
                continue;
            }
            words += 1;
            let first = |m: &[Segment]| s.key(m[0]);
            let now = n.name.segments();
            let once = w.words[&id.0].once.as_ref().map_or(&now, |m| &m.0);
            match sign.role {
                Role::Letter { sound } => {
                    assert_eq!(first(once), sound, "{at}: {}", n.name);
                    out_of_step += usize::from(first(&now) != sound);
                }
                _ => assert!(once[0].is_vowel(), "{at}: {}", n.name),
            }
        }
    });
    assert!(
        words > 200 && out_of_step > 5 && foreign > 50,
        "{words} {out_of_step} {foreign}"
    );
    assert!(own > 20 * other, "{own} {other}");
}

/// The steps of a sign lead from its first shape to the present one, and no
/// two neighbours are the same.
#[test]
fn steps_lead_to_the_present() {
    let mut longest = 0;
    for r in records() {
        for node in r.root.nodes() {
            let Some(w) = &node.language.writing else {
                continue;
            };
            let line = r.script_line(&node.id);
            assert_eq!(line.last().map(|n| &n.id), Some(&node.id));
            let line: Vec<&Writing> = line
                .iter()
                .filter_map(|n| n.language.writing.as_ref())
                .collect();
            for s in &w.script.signs {
                let steps = steps::steps(&line, s.id);
                assert_eq!(
                    steps.last().map(|x| &x.glyph),
                    Some(&s.glyph),
                    "seed {} {}: {:?}",
                    r.seed.0,
                    node.id,
                    s.role
                );
                assert!(steps.windows(2).all(|p| p[0].glyph != p[1].glyph));
                assert!(steps.is_sorted_by(|a, b| a.date_bp >= b.date_bp));
                longest = longest.max(steps.len());
            }
        }
    }
    // Six steps come up in one family of sixty: too seldom to ask for.
    assert!(longest >= 5, "{longest}");
}

/// Every extinct language has an inscription, and no other. It holds whole
/// sentences of the language's text as they are written, and some of its
/// signs are lost, but never most.
#[test]
fn inscriptions_are_the_text_with_gaps() {
    let (mut found, mut broken) = (0, 0);
    each(|at, node, _| {
        let l = &node.language;
        let Some(w) = &l.writing else {
            return;
        };
        let extinct = node.children.is_empty() && node.date_bp > 0;
        assert_eq!(w.inscription.is_some(), extinct, "{at}");
        let Some(i) = &w.inscription else {
            return;
        };
        found += 1;
        let pressed = w.script.hand.nib == Nib::Wedge;
        assert!(pressed || !i.support.contains("clay"), "{at}: ink on clay");
        let mut left = i.words.iter();
        let first = i.words[0].sentence;
        let last = i.words[i.words.len() - 1].sentence;
        for (k, s) in l.sentences.text.iter().enumerate() {
            if !(first..=last).contains(&k) {
                continue;
            }
            for (j, t) in s.words.iter().enumerate() {
                let Some(written) = &t.written else {
                    continue;
                };
                let word = left.next().expect("a word");
                assert_eq!((word.sentence, word.word), (k, j), "{at}");
                let text: String = word.signs.iter().map(|s| s.text.as_str()).collect();
                assert_eq!(text, *written, "{at}");
                assert!(word.signs.iter().all(|s| !s.reading.is_empty()), "{at}");
            }
        }
        assert!(left.next().is_none(), "{at}");
        assert!(i.words.is_sorted_by(|a, b| a.line <= b.line), "{at}");
        let signs = || i.words.iter().flat_map(|w| &w.signs);
        let lost = signs().filter(|s| s.lost).count();
        assert!(lost > 0 && lost * 2 < signs().count(), "{at}: {lost}");
        // Some words are lost in part.
        broken += i
            .words
            .iter()
            .filter(|w| w.signs.iter().any(|s| s.lost) && w.signs.iter().any(|s| !s.lost))
            .count();
    });
    assert!(
        !all_seeds() || (found > 30 && broken > found),
        "{found} {broken}"
    );
}

/// Loops stay open and strokes apart, for the pen of the hand as it is now.
/// A few signs may be crowded: those of large scripts, and those that later
/// pens and redrawings brought to the limit.
#[test]
fn signs_are_not_scribbles() {
    let data = conlang_engine::Catalogue::load_default().expect("data loads");
    let legible = &data.writing.shapes.legible;
    let (mut all, mut crowded) = (0u32, 0u32);
    each(|_, node, _| {
        let Some(w) = &node.language.writing else {
            return;
        };
        for s in &w.script.signs {
            all += 1;
            crowded += u32::from(!w.script.hand.reads(legible, s));
        }
    });
    assert!(crowded * 50 < all, "{crowded} of {all}");
}

/// Ordinary text in an abjad has no short vowels. In full, a word has one
/// mark more for each, on the letter before it or on a carrier, and is
/// otherwise the same.
#[test]
fn abjads_can_show_their_short_vowels() {
    let (mut words, mut scripts) = (0, 0);
    each(|at, node, _| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let s = &w.script;
        let vowels: BTreeMap<char, Segment> = s
            .signs
            .iter()
            .filter_map(|x| match x.role {
                Role::VowelMark { vowel } => Some((x.char, vowel)),
                _ => None,
            })
            .collect();
        if s.kind != ScriptKind::Abjad {
            assert!(w.words.values().all(|x| x.pointed.is_none()), "{at}");
            return;
        }
        scripts += 1;
        assert!(!vowels.is_empty(), "{at}: no marks for vowels");
        let carrier = s.sign(&Role::Carrier).map(|c| c.char);
        for (id, x) in &w.words {
            assert!(!x.text.contains(|c| vowels.contains_key(&c)), "{at}");
            let Some(full) = &x.pointed else {
                continue;
            };
            let l = node
                .language
                .lexicon
                .get(conlang_engine::lexicon::LexemeId(*id));
            let l = l.expect("a word");
            let own = x.foreign.is_none() && x.once.is_none();
            let short = l
                .form
                .segments()
                .into_iter()
                .filter(|v| !s.needs_letter(*v));
            let marks = full.chars().filter(|c| vowels.contains_key(c)).count();
            assert!(!own || marks == short.count(), "{at}: {}", l.form);
            // Without them, and the carriers they brought, it is the plain word.
            let bare = |t: &str| -> String {
                let kept = |c: &char| !vowels.contains_key(c) && Some(*c) != carrier;
                t.chars().filter(kept).collect()
            };
            assert_eq!(bare(full), bare(&x.text), "{at}: {}", l.form);
            assert!(!full.starts_with(|c| vowels.contains_key(&c)), "{at}");
            words += 1;
        }
    });
    assert!(
        !all_seeds() || (words > 500 && scripts > 3),
        "{words} {scripts}"
    );
}

/// The letters of a cursive hand can mostly be tied to their neighbours, and
/// something shows where a word ends. Other hands have no ties.
#[test]
fn cursive_letters_are_tied() {
    let (mut tied, mut letters, mut scripts) = (0, 0, 0);
    each(|at, node, _| {
        let Some(w) = &node.language.writing else {
            return;
        };
        let s = &w.script;
        let linked = s.signs.iter().filter(|x| x.links.is_some());
        if !s.hand.cursive {
            assert_eq!(linked.count(), 0, "{at}");
            return;
        }
        scripts += 1;
        assert!(!s.hand.headline && !s.hand.nib.is_straight(), "{at}");
        assert!(matches!(s.kind, ScriptKind::Alphabet | ScriptKind::Abjad));
        assert_ne!(s.division, Division::None, "{at}");
        assert!(linked.clone().all(|x| x.role.is_letter()), "{at}");
        tied += linked.count();
        letters += s.signs.iter().filter(|x| x.role.is_letter()).count();
    });
    assert!(scripts > 10, "{scripts}");
    assert!(tied * 10 > letters * 8, "{tied} of {letters}");
}

/// Scripts are not all of one sort: some come out in square blocks and some
/// full of loops, and each tool is used somewhere.
#[test]
fn scripts_differ_in_their_shapes() {
    let mut nibs = BTreeSet::new();
    let (mut plain, mut odd) = (0, 0);
    each(|_, node, _| {
        if let Some(w) = &node.language.writing {
            nibs.insert(format!("{:?}", w.script.hand.nib));
            plain += u32::from(w.script.hand.odd < 25);
            odd += u32::from(w.script.hand.odd > 60);
        }
    });
    assert_eq!(nibs.len(), 5, "{nibs:?}");
    assert!(plain > 20 && odd > 20, "{plain} {odd}");
}

/// Ink has driven out the knife and the reed by today, except here and
/// there, and nobody goes back to them.
#[test]
fn hardly_any_script_is_still_cut_or_pressed() {
    let (mut cut, mut all) = (0, 0);
    each(|label, node, _| {
        let Some(w) = &node.language.writing else {
            return;
        };
        if node.date_bp == 0 {
            all += 1;
            cut += u32::from(w.script.hand.nib.is_straight());
        }
        for c in &w.changes {
            if let Change::Hand { how, .. } = &c.change
                && let HandChange::Pen { nib, .. } = how
            {
                assert!(!nib.is_straight() || c.date_bp > 2500, "{label}");
            }
        }
    });
    assert!(
        !all_seeds() || (all > 100 && cut * 20 < all),
        "{cut} of {all}"
    );
}
