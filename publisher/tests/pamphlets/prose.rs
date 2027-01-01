//! The wording of whole books: what a proof-reader would mark.

use conlang_engine::grammar::construction::{Construction, Pattern};
use conlang_engine::grammar::terms::Category;
use conlang_engine::record::Language;
use conlang_engine::sentence::{Sentence, Token};
use conlang_publisher::{pamphlet_tex, read_record};
use serde_json::Value;

use crate::golden::structure_ok;
use crate::threads::side_by_side;
use crate::{Family, families};

/// The lines of the main matter, with the argument of each command that sets
/// forms, glosses or links left out.
fn running_text(tex: &str) -> Vec<String> {
    const APART: [&str; 7] = ["ipa", "gl", "ref", "label", "citework", "native", "texttt"];
    let body = tex.split_once("\\mainmatter").map_or(tex, |x| x.1);
    let body = body.split_once("\\backmatter").map_or(body, |x| x.0);
    let bare = |line: &str| {
        let mut out = String::new();
        let mut rest = line;
        while let Some((before, after)) = rest.split_once('\\') {
            out.push_str(before);
            let name = after.find(|c: char| !c.is_ascii_alphabetic());
            let (name, tail) = after.split_at(name.unwrap_or(after.len()));
            let end = tail.strip_prefix('{').and_then(|t| t.find('}'));
            rest = match end {
                Some(end) if APART.iter().any(|a| name.starts_with(a)) => &tail[end + 2..],
                _ => tail,
            };
        }
        out + rest
    };
    let prose = |l: &&str| l.starts_with(|c: char| c.is_alphabetic()) || l.starts_with("\\item");
    body.lines().filter(prose).map(bare).collect()
}

/// Where a sentence begins right after another, as in "metal.It". The first
/// may end in a form or a gloss, which is left out or leaves its brace.
fn run_together(line: &str) -> Option<&str> {
    let sides = line.match_indices('.');
    let mut at = sides.map(|(i, _)| i).filter(|i| {
        let before = line[..*i].chars().next_back();
        let after = line[i + 1..].chars().next();
        before.is_some_and(|c| c.is_lowercase() || " })'".contains(c))
            && after.is_some_and(char::is_uppercase)
    });
    at.next()
        .map(|i| &line[line[..i].rfind(' ').unwrap_or(0)..])
}

/// An article that does not go with the word after it: "a Úrésríṯà". The few
/// English words that are not said as they are written are passed over.
fn wrong_article(line: &str) -> Option<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut pairs = words.windows(2);
    let wrong = |w: &[&str]| {
        let article = w[0].trim_start_matches(['(', '`']);
        let noun = w[1].trim_start_matches(['(', '`', '{', '}']);
        let first = conlang_engine::names::letters(noun).into_iter().next();
        let vowel = first.is_some_and(|c| "aeiou".contains(c));
        let consonant = first.is_some_and(|c| "bcdfgjklmnpqrstvwz".contains(c));
        let passed = ["one", "uni", "use", "usu", "eu"];
        let passed = passed.iter().any(|p| noun.starts_with(p));
        // The letter for a sound, as in "marked by an s".
        let letter = noun.trim_end_matches([',', '.', '}']).chars().count() == 1;
        !passed && !letter && (article == "a" && vowel || article == "an" && consonant)
    };
    pairs.find(|w| wrong(w)).map(|w| w.join(" "))
}

#[test]
fn sentences_stand_apart_and_articles_fit() {
    side_by_side(&families(60), |f| {
        let seed = f.record.seed.0;
        for line in running_text(f.tex()) {
            if let Some(at) = run_together(&line) {
                panic!("seed {seed}: no space in {at:.60}");
            }
            if let Some(at) = wrong_article(&line) {
                panic!("seed {seed}: {at}");
            }
        }
    });
    assert_eq!(run_together("of metal.It spread"), Some(" metal.It spread"));
    assert_eq!(wrong_article("by a Úrés"), Some("a Úrés".to_owned()));
}

/// The section on the syntax of a language that is described in full.
fn syntax<'a>(tex: &'a str, id: &str) -> Option<&'a str> {
    let (_, rest) = tex.split_once(&format!("\\label{{sec:{id}-syntax}}"))?;
    rest.split("\\section").next()
}

fn example<'a>(l: &'a Language, id: &str) -> Option<&'a Sentence> {
    l.sentences.examples.iter().find(|s| s.id == id)
}

/// What the syntax section says of a construction is what its example shows.
#[test]
fn statements_agree_with_their_examples() {
    let mut seen = [0; 18];
    for f in families(40) {
        for node in f.record.root.nodes() {
            let l = &node.language;
            if !(node.children.is_empty()) {
                continue;
            }
            let at = format!("seed {} {}", f.record.seed.0, node.id);
            let text = syntax(f.tex(), &node.id).unwrap_or_else(|| panic!("{at}: no syntax"));
            if let Some(s) = example(l, "complement") {
                let linker = s.words.iter().position(|w| {
                    let mut marks = w.morphs.iter().filter(|m| m.grammatical);
                    marks.any(|m| m.gloss == "COMP")
                });
                let say = l.lexicon.for_concept("say").map(|x| x.id);
                let says = |at: Option<usize>| {
                    let word = at.and_then(|at| s.words.get(at));
                    word.is_some_and(|w| say.is_some() && w.lexeme == say)
                };
                let closes = [
                    "It ends in",
                    "The complementizer after it",
                    "which ends it",
                    "closed by the word",
                    "after it as a complementizer",
                ];
                let closes = closes.iter().any(|p| text.contains(p));
                // "That the tree fell" stands between it and the verb of
                // saying, or on its other side.
                if says(linker.map(|i| i + 1)) {
                    assert!(closes, "{at}: the complementizer ends its clause");
                    seen[0] += 1;
                } else if says(linker.and_then(|i| i.checked_sub(1))) {
                    assert!(!closes, "{at}: the complementizer opens its clause");
                    seen[1] += 1;
                }
            }
            let possessor = l.grammar.morphology.system(Category::Possessor);
            if let Some(s) = example(l, "possessive_pronoun").filter(|_| possessor.is_some()) {
                let me = l.lexicon.for_concept("i").map(|x| x.id);
                let pronoun = s.words.iter().any(|w| me.is_some() && w.lexeme == me);
                let kept = [
                    "is used beside it",
                    "does not take the place of a possessive pronoun",
                    "same person",
                ];
                let kept = kept.iter().any(|p| text.contains(p));
                assert_eq!(kept, pronoun, "{at}: the possessive pronoun");
                seen[2 + usize::from(kept)] += 1;
            }
            let shows = |s: &Sentence, values: &[&str]| {
                let morphs = s.words.iter().flat_map(|w| &w.morphs);
                let mut marks = morphs.filter(|m| m.grammatical);
                marks.any(|m| m.gloss.split('.').any(|g| values.contains(&g)))
            };
            let is_said = |phrases: [&str; 2]| phrases.iter().any(|p| text.contains(p));
            if let Some(s) = example(l, "genitive") {
                let how = match (shows(s, &["GEN"]), shows(s, &["POSS"])) {
                    (true, _) => 0,
                    (false, true) => 1,
                    (false, false) => 2,
                };
                let said = [
                    "marked by the genitive case",
                    "marked on the noun possessed",
                    "known by its position alone",
                ];
                assert!(text.contains(said[how]), "{at}: not {}", said[how]);
                seen[4 + how] += 1;
            }
            if let Some(s) = example(l, "recipient") {
                let pattern = l.grammar.syntax.pattern(Construction::Giving);
                let by_case = shows(s, &["DAT", "ALL"]);
                let alone = is_said(["The object of `give' is", "`Give' has the recipient"]);
                let like_goal = is_said(["that marks the goal of", "marks the recipient and"]);
                assert_eq!(alone, pattern == Some(Pattern::RecipientAsObject), "{at}");
                let marked = pattern == Some(Pattern::RecipientMarked);
                assert_eq!(like_goal, marked && !by_case, "{at}");
                seen[7] += u32::from(alone);
                seen[8] += u32::from(like_goal);
                seen[9] += u32::from(marked && by_case);
            }
            if let Some(s) = example(l, "identity") {
                let is = |c: &str| {
                    let word = l.lexicon.for_concept(c).map(|w| w.id);
                    s.words.iter().any(|w| w.lexeme == word)
                };
                let copula = l.grammar.syntax.copula.as_ref();
                let there = copula.is_some_and(|c| is(&c.concept.0));
                let without = is_said(["predicated without a copula", "put beside the subject"])
                    || text.contains("There is no copula: a noun")
                    || text.contains("The copula is lacking in the present");
                assert_eq!(without, !there, "{at}: the copula");
                let bare_word = copula.filter(|c| !c.verb);
                let said = text.contains("which has no endings");
                assert_eq!(said, bare_word.is_some(), "{at}: a copula that is no verb");
                seen[10 + usize::from(there)] += 1;
                seen[12] += u32::from(said);
                seen[13] += u32::from(!there && copula.is_some());
            }
            let glossed = |id: &str, gloss: &dyn Fn(&str) -> bool| {
                let s = example(l, id).expect("always there");
                let has = |w: &Token| w.morphs.iter().any(|m| gloss(&m.gloss));
                s.words.iter().position(has)
            };
            let word = glossed("degree", &|g| g == "very");
            let twice = text.contains("There is no word for `very'");
            assert_eq!(twice, word.is_none(), "{at}: very");
            if let Some(word) = word {
                const COLD: [&str; 6] = ["cold", "long", "strong", "deep", "hungry", "sick"];
                let cold = |g: &str| COLD.contains(&g.trim_start_matches("be."));
                let before = glossed("degree", &cold).is_some_and(|i| word < i);
                let side = if before { "before" } else { "after" };
                let said = format!("also means `very', and stands {side} the adjective");
                assert!(text.contains(&said), "{at}: {said}");
            }
            let exceeds = glossed("excess", &|g| g == "win").is_some();
            let said = text.contains("`Too' is said with the verb for `win'");
            assert_eq!(said, exceeds, "{at}: too");
            let owned = ["owned_unmarked", "owned_always"].map(|id| example(l, id).is_some());
            let said = [
                [
                    "beside the noun without the genitive",
                    "is not in the genitive",
                ],
                ["never said without a possessor", "always somebody's"],
            ];
            let said = said.map(|all| all.iter().any(|s| text.contains(s)));
            assert_eq!(said, owned, "{at}: kin and parts of the body");
            seen[14] += u32::from(twice);
            seen[15] += u32::from(exceeds);
            seen[16] += u32::from(owned[0]);
            seen[17] += u32::from(owned[1]);
        }
    }
    assert!(seen.iter().all(|n| *n > 0), "every case occurs: {seen:?}");
}

/// A record is a file that anyone can write. Whatever its names and glosses
/// hold is set as text.
#[test]
fn a_record_cannot_give_latex_commands() {
    const NAMES: [&str; 10] = [
        "name",
        "means",
        "gloss",
        "title",
        "translation",
        "literal",
        "surname",
        "given",
        "journal",
        "press",
    ];
    fn spoil(v: &mut Value, spoilt: &mut usize) {
        match v {
            Value::Object(fields) => {
                for (key, v) in fields {
                    match v {
                        Value::String(s) if NAMES.contains(&key.as_str()) => {
                            s.push_str("\\evil{&%$~^}");
                            *spoilt += 1;
                        }
                        // The names of letters are words, which are parsed.
                        _ if key == "writing" => {}
                        _ => spoil(v, spoilt),
                    }
                }
            }
            Value::Array(all) => all.iter_mut().for_each(|v| spoil(v, spoilt)),
            _ => {}
        }
    }
    let f: &Family = families(3)[2];
    let mut value = serde_json::to_value(&f.record).expect("serializes");
    let mut spoilt = 0;
    spoil(&mut value, &mut spoilt);
    assert!(spoilt > 1000, "only {spoilt} fields");
    let record = read_record(&value.to_string()).expect("it is still a record");
    let tex = pamphlet_tex(&record).expect("renders");
    assert!(!tex.contains("\\evil"), "a command came through");
    assert!(tex.contains("\\textbackslash{}evil\\{\\&\\%\\$"));
    structure_ok(&tex).expect("the braces balance");
}

/// The examples of a grammar are referred to by the statements they show,
/// all but a few that show something the text has no words for.
#[test]
fn statements_refer_to_their_examples() {
    let mut seen = [0; 2];
    for f in families(20) {
        let tex = f.tex();
        for node in f.record.root.nodes() {
            let id = if node.history.is_none() {
                "proto"
            } else {
                &node.id
            };
            let at = format!("seed {} {id}", f.record.seed.0);
            let text = syntax(tex, id).unwrap_or_else(|| panic!("{at}: no syntax"));
            // What is built as in a daughter is not said again.
            if !(node.children.is_empty() || node.history.is_none()) {
                continue;
            }
            let labels: Vec<&str> = text
                .split("\\exlabel{")
                .skip(1)
                .filter_map(|rest| rest.split('}').next())
                .collect();
            let mut in_range = false;
            for label in labels {
                let number = format!("(\\ref{{{label}}})");
                let told = in_range || text.contains(&number);
                in_range = (in_range || text.contains(&format!("{number}--")))
                    && !text.contains(&format!("--{number}"));
                seen[usize::from(told)] += 1;
            }
        }
    }
    assert!(seen[1] > 1000 && seen[0] * 50 < seen[1], "told: {seen:?}");
}
