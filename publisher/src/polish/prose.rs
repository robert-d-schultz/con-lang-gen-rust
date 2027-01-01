//! Finding the prose in a pamphlet's LaTeX, freezing its facts, and
//! checking a rewritten paragraph before it goes back in.
//!
//! A paragraph is sent as plain English with numbered markers for its facts
//! ("[1] was spoken about [2]."). The facts themselves never pass through
//! the model: they are put back afterwards. So a rewrite can lose or move a
//! marker, which is checked, but it can't misspell a form.

use std::collections::BTreeSet;
use std::ops::Range;

/// The commands that may stand in a line of prose. Any other makes the line
/// layout, which is left alone.
const INLINE: [&str; 9] = [
    "ipa", "emph", "rec", "gl", "ref", "citework", "textit", "_", "%",
];

/// Words that are numbers, frozen like digits.
#[rustfmt::skip]
const NUMBERS: [&str; 45] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen",
    "nineteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    "hundred", "thousand", "first", "second", "third", "fourth", "fifth", "sixth", "seventh",
    "eighth", "ninth", "tenth", "once", "twice", "both", "half", "dozen",
];

/// Words that deny something. A rewrite has as many as its source.
#[rustfmt::skip]
const NEGATIONS: [&str; 17] = [
    "no", "not", "never", "neither", "nor", "none", "without", "cannot", "nothing", "nowhere",
    "nobody", "lack", "lacks", "lacked", "lacking", "absent", "absence",
];

/// Words that a claim turns on: how often, how certain, which way, in what
/// order, and one of two opposites. A rewrite has the same of them as its
/// source.
#[rustfmt::skip]
const LOADED: &[&str] = &[
    // How often, how many, how certain.
    "all", "every", "always", "only", "most", "mostly", "some", "few", "several", "many",
    "usually", "often", "sometimes", "rarely", "seldom", "occasionally", "generally",
    "probably", "possibly", "perhaps", "certainly", "clearly", "obviously", "entirely",
    "completely", "partly", "exclusively", "obligatory", "obligatorily", "optional",
    "optionally", "more", "less", "fewer", "least", "common", "rare",
    // Time and place.
    "before", "after", "earlier", "later", "older", "younger", "oldest", "youngest", "old",
    "new", "present", "past", "future", "living", "extinct", "alive", "dead", "precede",
    "precedes", "preceded", "preceding", "follow", "follows", "followed", "following",
    "begin", "begins", "began", "begun", "beginning", "end", "ends", "ended", "ending",
    "north", "south", "east", "west", "northern", "southern", "eastern", "western", "inside",
    "outside", "above", "below", "near", "far", "left", "right",
    // Sounds.
    "vowel", "vowels", "consonant", "consonants", "initial", "final", "medial", "front",
    "back", "high", "low", "long", "short", "open", "close", "closed", "voiced", "voiceless",
    "stressed", "unstressed", "rounded", "unrounded", "rising", "falling", "strong", "weak",
    // Grammar.
    "singular", "plural", "subject", "object", "possessor", "possessed", "verb", "verbs",
    "noun", "nouns", "adjective", "adjectives", "pronoun", "pronouns", "numeral", "numerals",
    "prefix", "prefixes", "suffix", "suffixes", "preposition", "prepositions",
    "postposition", "postpositions", "nominative", "accusative", "ergative", "absolutive",
    "dative", "genitive", "masculine", "feminine", "neuter", "male", "female", "men", "women",
    "animate", "inanimate", "definite", "indefinite", "transitive", "intransitive",
    "adposition", "adpositions", "demonstrative", "demonstratives", "negation", "question",
    "questions", "relative", "complement", "purpose", "inclusive", "exclusive", "speaker", "hearer", "active", "passive", "perfective",
    "imperfective", "marked", "unmarked", "main", "subordinate", "regular", "irregular",
    // What happened.
    "gained", "lost", "borrowed", "inherited", "kept", "changed", "same", "different",
    "larger", "smaller", "largest", "smallest", "large", "small",
];

/// Words that carry no matter of their own, left out when a rewrite is
/// compared with its source.
#[rustfmt::skip]
const FUNCTION_WORDS: &[&str] = &[
    "a", "an", "the", "this", "that", "these", "those", "it", "its", "they", "them", "their",
    "he", "his", "she", "her", "who", "whose", "which", "what", "where", "when", "while",
    "and", "or", "but", "nor", "so", "as", "if", "than", "then", "there", "here", "of", "in",
    "on", "at", "by", "to", "from", "for", "with", "into", "about", "between", "through",
    "is", "are", "was", "were", "be", "been", "being", "has", "have", "had", "do", "does",
    "did", "can", "may", "also", "too", "other", "another", "each", "such", "like",
];

/// One paragraph of prose, ready to send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paragraph {
    /// Where it stands in the LaTeX source.
    pub range: Range<usize>,
    /// The text with a marker, `[1]`, `[2]`, …, for each fact.
    pub text: String,
    /// The facts, as LaTeX, in order.
    pub facts: Vec<String>,
}

/// A piece of a paragraph.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Plain(String),
    Fact(String),
}

/// The paragraphs of the pamphlet's main matter that have at least
/// `min_words` words outside their facts. `names` are the proper names of
/// the record: languages, regions, the family.
#[must_use]
pub fn paragraphs(tex: &str, names: &BTreeSet<String>, min_words: usize) -> Vec<Paragraph> {
    let mut out = Vec::new();
    for range in prose_ranges(tex) {
        let joined = tex[range.clone()]
            .replace("{}", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let (text, facts) = marked(pieces(&joined, names));
        // A bracket of its own would be read as a marker.
        if text.matches('[').count() == facts.len() && plain_words(&text).len() >= min_words {
            out.push(Paragraph { range, text, facts });
        }
    }
    out
}

/// The byte ranges of runs of prose lines in the main matter: outside every
/// environment and group, beginning with a letter, and with no command but
/// the [`INLINE`] ones.
fn prose_ranges(tex: &str) -> Vec<Range<usize>> {
    let start = tex.find("\\mainmatter").unwrap_or(tex.len());
    let end = tex.find("\\backmatter").unwrap_or(tex.len()).max(start);
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut run: Option<Range<usize>> = None;
    let (mut envs, mut braces, mut example) = (0_i64, 0_i64, false);
    let mut at = start;
    for line in tex[start..end].split_inclusive('\n') {
        let body = line.trim_end();
        let balance = brace_balance(body);
        let prose = envs == 0
            && braces == 0
            && balance == 0
            && !example
            && body.starts_with(char::is_alphabetic)
            && only_inline_commands(body);
        if prose {
            let to = at + body.len();
            run = Some(run.map_or(at..to, |r| r.start..to));
        } else {
            out.extend(run.take());
            envs += count(body, "\\begin{") - count(body, "\\end{");
            braces += balance;
            // An interlinear example runs from `\ex` to `\xe`.
            if body.starts_with("\\ex") && !body.starts_with("\\excnt") {
                example = true;
            }
            if body.contains("\\xe") {
                example = false;
            }
        }
        at += line.len();
    }
    out.extend(run);
    out
}

fn count(s: &str, what: &str) -> i64 {
    i64::try_from(s.matches(what).count()).unwrap_or(i64::MAX)
}

fn brace_balance(line: &str) -> i64 {
    let mut depth = 0;
    let mut escaped = false;
    for c in line.chars() {
        match c {
            '\\' => {
                escaped = !escaped;
                continue;
            }
            '{' if !escaped => depth += 1,
            '}' if !escaped => depth -= 1,
            _ => {}
        }
        escaped = false;
    }
    depth
}

fn only_inline_commands(line: &str) -> bool {
    // A bare `%` starts a comment.
    if line.replace("\\%", "").contains('%') {
        return false;
    }
    line.split('\\').skip(1).all(|rest| {
        let name: String = rest.chars().take_while(char::is_ascii_alphabetic).collect();
        if name.is_empty() {
            rest.chars()
                .next()
                .is_some_and(|c| INLINE.contains(&c.to_string().as_str()))
        } else {
            INLINE.contains(&name.as_str())
        }
    })
}

/// Splits a paragraph into plain words and facts.
fn pieces(text: &str, names: &BTreeSet<String>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == ' ' || c == '(' {
            push_plain(&mut out, &rest[..1]);
            rest = &rest[1..];
            continue;
        }
        let token = if c == '`' {
            &rest[..quotation_len(rest)]
        } else {
            &rest[..token_len(rest)]
        };
        let core = core(token);
        if is_fact(core, names, at_sentence_start(&out)) {
            push_fact(&mut out, core);
            push_plain(&mut out, &token[core.len()..]);
        } else {
            push_plain(&mut out, token);
        }
        rest = &rest[token.len()..];
    }
    out
}

/// The length of the quotation (`` `eat' ``) that `s` begins with, or of
/// the token when it is never closed.
fn quotation_len(s: &str) -> usize {
    s.match_indices('\'')
        .map(|(i, _)| i + 1)
        .find(|&end| !s[end..].starts_with(char::is_alphanumeric))
        .unwrap_or_else(|| token_len(s))
}

/// The length of the token `s` begins with: up to a space outside braces.
fn token_len(s: &str) -> usize {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ' ' if depth == 0 => return i,
            _ => {}
        }
    }
    s.len()
}

/// The token without the punctuation and possessive that follow it.
fn core(token: &str) -> &str {
    let bare = token.trim_end_matches([',', '.', ';', ':', ')', '!', '?']);
    let bare = bare.strip_suffix("'s").unwrap_or(bare);
    if bare.is_empty() { token } else { bare }
}

fn is_fact(core: &str, names: &BTreeSet<String>, sentence_start: bool) -> bool {
    let capitals = core.chars().filter(|c| c.is_uppercase()).count();
    core.contains(['\\', '~', '{', '}', '`', '[', ']', '/', '*'])
        || core.chars().any(|c| c.is_ascii_digit())
        || core.chars().any(|c| !c.is_ascii() && !"–—’".contains(c))
        || capitals >= 2
        || (capitals == 1 && !sentence_start)
        || names.contains(core)
        || is_number(core)
}

/// Whether a word, or a part of a hyphenated one, is a number.
fn is_number(word: &str) -> bool {
    word.to_lowercase()
        .split('-')
        .any(|part| NUMBERS.contains(&part))
}

fn at_sentence_start(before: &[Piece]) -> bool {
    match before.last() {
        None => true,
        Some(Piece::Fact(_)) => false,
        Some(Piece::Plain(p)) => {
            let p = p.trim_end_matches([' ', '(']);
            p.ends_with(['.', '?', '!']) || (p.is_empty() && before.len() == 1)
        }
    }
}

fn push_plain(out: &mut Vec<Piece>, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(Piece::Plain(p)) = out.last_mut() {
        p.push_str(s);
    } else {
        out.push(Piece::Plain(s.to_owned()));
    }
}

/// Adds a fact, joining it to the one before when they belong together:
/// "about `[2300 BCE]`", or a list of phonemes. Number words stay on their
/// own, so that they can be recapitalized.
fn push_fact(out: &mut Vec<Piece>, s: &str) {
    if let [.., Piece::Fact(before), Piece::Plain(gap)] = out.as_mut_slice() {
        let phonemes = before.starts_with("\\ipa") && s.starts_with("\\ipa");
        let join = match gap.as_str() {
            " " => !is_number(before) && !is_number(s),
            ", " | " and " | " or " | ", and " | ", or " => phonemes,
            _ => false,
        };
        if join {
            before.push_str(gap);
            before.push_str(s);
            out.pop();
            return;
        }
    }
    out.push(Piece::Fact(s.to_owned()));
}

fn marked(pieces: Vec<Piece>) -> (String, Vec<String>) {
    let mut text = String::new();
    let mut facts = Vec::new();
    for p in pieces {
        match p {
            Piece::Plain(s) => text.push_str(&s),
            Piece::Fact(s) => {
                facts.push(s);
                text.push_str(&format!("[{}]", facts.len()));
            }
        }
    }
    (text, facts)
}

/// The words of a marked text that are not markers, lowercased.
fn plain_words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || "[]'’".contains(c)))
        .filter(|w| !w.contains(['[', ']']))
        .map(|w| w.trim_matches(['\'', '’']).to_lowercase())
        .filter(|w| w.chars().any(char::is_alphabetic))
        .collect()
}

/// Checks a model's rewrite of a paragraph and puts the facts back. The
/// error says what was wrong with it.
///
/// What is certain: every fact is there once, unchanged and in its old
/// order, and no form, number, name or command is new. The rest guards
/// against a changed claim or the answer to another paragraph, but no word
/// list can rule either out.
pub fn restore(p: &Paragraph, reply: &str) -> Result<String, String> {
    let reply = reply
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('’', "'");
    let mut out = String::new();
    let mut next = 0;
    let mut rest = reply.as_str();
    while let Some(open) = rest.find('[') {
        let (before, tail) = rest.split_at(open);
        let close = tail.find(']').ok_or("a marker is never closed")?;
        let n: usize = tail[1..close]
            .parse()
            .map_err(|_| format!("{:?} is not a marker", &tail[..=close]))?;
        if n != next + 1 || n > p.facts.len() {
            return Err(format!("marker [{n}] is lost, repeated or out of order"));
        }
        let after = &tail[close + 1..];
        if before.ends_with(char::is_alphanumeric)
            || after.starts_with(char::is_alphanumeric)
            || after.starts_with('[')
            || (open == 0 && next > 0)
        {
            return Err(format!("marker [{n}] is stuck to a word"));
        }
        out.push_str(before);
        let fact = &p.facts[next];
        // A number word with a capital inside a sentence is a name, as that
        // of a land called Two.
        let was_first = || {
            let at = p.text.find(&format!("[{n}]"));
            at.is_some_and(|at| starts_sentence(&p.text[..at]))
        };
        let named = fact.starts_with(char::is_uppercase) && !was_first();
        if named {
            out.push_str(fact);
        } else {
            out.push_str(&cased(fact, &out));
        }
        next = n;
        rest = after;
    }
    if next != p.facts.len() {
        return Err(format!("marker [{}] is missing", next + 1));
    }
    out.push_str(rest);
    check_words(p, &reply)?;
    Ok(out.replace('—', "---").replace('–', "--"))
}

/// Whether what comes after `before` begins a sentence.
fn starts_sentence(before: &str) -> bool {
    let before = before.trim_end();
    before.is_empty() || before.ends_with(['.', '?', '!'])
}

/// A number word with the capital its new place asks for; any other fact as
/// it is.
fn cased(fact: &str, before: &str) -> String {
    if !(is_number(fact) && fact.chars().all(|c| c.is_ascii_alphabetic() || c == '-')) {
        return fact.to_owned();
    }
    let mut chars = fact.chars();
    match chars.next() {
        Some(c) if starts_sentence(before) => c.to_uppercase().chain(chars).collect(),
        Some(c) => c.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn check_words(p: &Paragraph, reply: &str) -> Result<(), String> {
    // The characters.
    if let Some(c) = without_markers(reply)
        .chars()
        .find(|&c| !(c.is_ascii_alphabetic() || " ,.;:()'-!?—–".contains(c)))
    {
        return Err(format!("{c:?} is not plain prose"));
    }
    if reply.matches('(').count() != reply.matches(')').count() {
        return Err("a parenthesis is left open".to_owned());
    }
    // How it begins and ends: a colon leads into what comes next.
    if !reply.starts_with(|c: char| c == '[' || c.is_uppercase()) {
        return Err("it does not begin like a sentence".to_owned());
    }
    if reply.chars().last() != p.text.chars().last() {
        return Err("it ends differently".to_owned());
    }
    // The words.
    let (old, new) = (plain_words(&p.text), plain_words(reply));
    if new.len() * 2 < old.len() || new.len() * 10 > old.len() * 16 + 30 {
        return Err(format!("{} words became {}", old.len(), new.len()));
    }
    for w in &new {
        if is_number(w) {
            return Err(format!("the number {w:?} is new"));
        }
        if LOADED.contains(&w.as_str()) && !old.contains(w) {
            return Err(format!("{w:?} is new"));
        }
    }
    let gone = |w: &&String| LOADED.contains(&w.as_str()) && !new.contains(*w);
    if let Some(w) = old.iter().find(gone) {
        return Err(format!("{w:?} is gone"));
    }
    // The matter: a paragraph about something else is no rewrite.
    let (was, is) = (matter(&old), matter(&new));
    let kept = was.intersection(&is).count();
    if kept * 2 < was.len() {
        return Err(format!("only {kept} of its {} words are kept", was.len()));
    }
    let negations = |words: &[String]| {
        words
            .iter()
            .filter(|w| NEGATIONS.contains(&w.as_str()) || w.ends_with("n't"))
            .count()
    };
    if negations(&old) != negations(&new) {
        return Err("a negation came or went".to_owned());
    }
    if let Some(name) = new_name(reply) {
        return Err(format!("the name {name:?} is new"));
    }
    Ok(())
}

/// The words that carry the matter, each cut to its first letters, so that
/// *change* and *changed* are one.
fn matter(words: &[String]) -> BTreeSet<String> {
    let carries = |w: &&String| !FUNCTION_WORDS.contains(&w.as_str());
    let cut = |w: &String| w.chars().take(5).collect();
    words.iter().filter(carries).map(cut).collect()
}

fn without_markers(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.chars() {
        match c {
            '[' => inside = true,
            ']' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// A capitalized word inside a sentence. Names are facts, so the text
/// between the markers has none.
fn new_name(reply: &str) -> Option<&str> {
    let mut start = true;
    for token in reply.split(' ') {
        let word = token.trim_start_matches(['(', '\'']);
        if !start && word.starts_with(char::is_uppercase) {
            return Some(word);
        }
        start = token
            .trim_end_matches([')', '\''])
            .ends_with(['.', '?', '!']);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> BTreeSet<String> {
        ["Varn", "Proto-Varn"].map(str::to_owned).into()
    }

    fn one(text: &str) -> Paragraph {
        let tex = format!("\\mainmatter\n{text}\n\\backmatter\n");
        let mut found = paragraphs(&tex, &names(), 0);
        assert_eq!(found.len(), 1, "{found:?}");
        found.remove(0)
    }

    #[test]
    fn facts_become_markers() {
        let p = one(
            "Five languages descend from Varn (Chapter~\\ref{ch:a}), spoken about 2300 BCE.\n\
             It lost \\ipa{/iː/}, \\ipa{/ĩ/} and \\ipa{/u/}, and Varn's word for `to eat' is \\ipa{ta}.",
        );
        assert_eq!(
            p.text,
            "[1] languages descend from [2] ([3]), spoken about [4]. \
             It lost [5], and [6]'s word for [7] is [8]."
        );
        assert_eq!(p.facts[4], "\\ipa{/iː/}, \\ipa{/ĩ/} and \\ipa{/u/}");
        assert_eq!(p.facts[6], "`to eat'");
        assert_eq!(p.facts[3], "2300 BCE");
    }

    #[test]
    fn a_citation_is_one_fact() {
        let p = one(
            "The law was found by \\citework{w3}{Pellander and Fennard ({}1932)}, whose \
             reasons (\\citework{w4}{Ruskick 1940}) are given under law~\\ref{law:a-3}.",
        );
        assert_eq!(
            p.text,
            "The law was found by [1], whose reasons ([2]) are given under [3]."
        );
        assert_eq!(p.facts[0], "\\citework{w3}{Pellander and Fennard (1932)}");
        let refused = restore(
            &p,
            "By [2] and [1] the law was found, for reasons given under [3].",
        );
        assert!(refused.is_err());
    }

    #[test]
    fn layout_is_not_prose() {
        let tex = "Front matter is left alone.\n\\mainmatter\n\\section{A title}\n\
            Prose one.\nMore of it.\n\\begin{table}\nA cell & another \\\\\n\\end{table}\n\
            {\\small\nInside a group.\n\\par}\n\\ex\n\\begingl\nwords //\n\\endgl\n\\xe\n\
            Prose two.\n\\backmatter\nA colophon.\n";
        let found: Vec<&str> = prose_ranges(tex).into_iter().map(|r| &tex[r]).collect();
        assert_eq!(found, ["Prose one.\nMore of it.", "Prose two."]);
    }

    #[test]
    fn a_good_rewrite_gets_its_facts_back() {
        let p = one("Fourteen signs have changed since about 1100 CE. Varn does not write tone.");
        assert_eq!(
            restore(&p, "In all, [1] signs"),
            Err("marker [2] is missing".to_owned())
        );
        assert_eq!(
            restore(
                &p,
                "The shapes of [1] signs have changed since about [2], and [3] does not write tone."
            )
            .as_deref(),
            Ok(
                "The shapes of fourteen signs have changed since about 1100 CE, and Varn does not write tone."
            )
        );
    }

    #[test]
    fn an_unchanged_paragraph_comes_back_as_it_was() {
        let text = "Two laws turned \\ipa{p} into \\ipa{f}, as Table~\\ref{t} shows. Varn lost it.";
        let p = one(text);
        assert_eq!(restore(&p, &p.text).as_deref(), Ok(text));
        // A land may have a name that is a number word.
        let text = "Two peoples left Varn long ago, the one for Two, the other for the coast.";
        let p = one(text);
        assert_eq!(restore(&p, &p.text).as_deref(), Ok(text));
    }

    #[test]
    fn bad_rewrites_are_refused() {
        let p = one("Varn split into three languages about 1100 CE, and does not mark tone.");
        for (reply, why) in [
            (
                "About [3], [1] split into [2] languages, and does not mark tone.",
                "out of order",
            ),
            (
                "[1] split into [2] languages about [3], [3], and does not mark tone.",
                "repeated",
            ),
            (
                "[1] split into [2] languages about [3], and marks tone.",
                "negation",
            ),
            (
                "[1] split into [2] languages about [3], and does not mark tone in Greek.",
                "Greek",
            ),
            (
                "[1] split into [2] languages about [3] or 5, and does not mark tone.",
                "plain prose",
            ),
            (
                "[1] split into [2] or four languages about [3], and does not mark tone.",
                "number",
            ),
            (
                "[1] split into [2] languages about [3], and usually does not mark tone.",
                "usually",
            ),
            (
                "[1] split into [2] languages about [3], and does not mark tone:",
                "ends",
            ),
            (
                "[1] split \\emph into [2] languages about [3], and does not mark tone.",
                "plain prose",
            ),
            ("[1]", "missing"),
        ] {
            let e = restore(&p, reply).expect_err(reply);
            assert!(e.contains(why), "{reply}: {e}");
        }
    }

    #[test]
    fn a_claim_cannot_be_reversed() {
        for (source, reply, why) in [
            (
                "The adjective precedes its noun in Varn, and the number follows it there.",
                "The adjective follows its noun in [1], and the number follows it there.",
                "precedes",
            ),
            (
                "Its living relatives are spoken in the hills to this day by herders.",
                "Its extinct relatives are spoken in the hills to this day by herders.",
                "extinct",
            ),
            (
                "Consonants were dropped at the edge of words, and vowels took their weight.",
                "Vowels were dropped at the edge of words, and vowels took their weight.",
                "consonants",
            ),
            (
                "The language has words for metals and grain, which its people brought from \
                 the coast when they settled.",
                "The language takes the shape of the script, which was carried over the hills by \
                 traders and learned by scribes.",
                "words are kept",
            ),
        ] {
            let e = restore(&one(source), reply).expect_err(reply);
            assert!(e.contains(why), "{reply}: {e}");
        }
    }

    #[test]
    fn a_free_rewrite_passes() {
        let p = one(
            "The people of the coast traded with the hills. They took over words for metals. \
             They took over words for grain. The words were changed to fit the language.",
        );
        let reply = "Trade between the people of the coast and the hills brought words for \
                     metals and for grain, which were changed until they fitted the language.";
        assert_eq!(restore(&p, reply).as_deref(), Ok(reply));
    }
}
