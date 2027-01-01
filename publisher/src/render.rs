//! Renders the view through the minijinja templates.
//!
//! Templates use LaTeX-safe delimiters: `((* *))` for blocks, `((( )))` for
//! values and `((= =))` for comments. Every value is LaTeX-escaped on output
//! unless a template marks it `|safe`.
//!
//! Prose variety comes from three functions. `variant(key, n)` picks one of
//! `n` phrasings from a stream named by the seed and the key. `toned(key,
//! tones)` picks among phrasings that differ in tone, and leans towards those
//! in the author's manner. `say(key, plain=[..], cautious=[..], brisk=[..])`
//! does the same and gives the phrasing itself, which is markup.
//!
//! A key is a place and a kind of sentence, such as `ab/lexicon`. A sentence
//! is never worded as the last one of its kind was, so that neighbouring
//! chapters differ. For that the picks depend on those before them of the
//! same kind, and on nothing else: adding a variant elsewhere never reshuffles
//! the rest.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use conlang_engine::Seed;
use conlang_engine::rng::Stream;
use minijinja::syntax::SyntaxConfig;
use minijinja::value::Kwargs;
use minijinja::{AutoEscape, Environment, Error, ErrorKind, Output, State, Value};

use crate::view::View;
use crate::{dates, shared, tex};

/// The templates, compiled into the binary: they are the publisher's code.
const TEMPLATES: &[(&str, &str)] = &[
    ("pamphlet.tex", include_str!("../templates/pamphlet.tex")),
    ("map.tex", include_str!("../templates/map.tex")),
    ("world.tex", include_str!("../templates/world.tex")),
    ("preface.tex", include_str!("../templates/preface.tex")),
    (
        "scholarship.tex",
        include_str!("../templates/scholarship.tex"),
    ),
    ("part.tex", include_str!("../templates/part.tex")),
    ("plan.tex", include_str!("../templates/plan.tex")),
    ("chapter.tex", include_str!("../templates/chapter.tex")),
    ("lexicon.tex", include_str!("../templates/lexicon.tex")),
    ("recovery.tex", include_str!("../templates/recovery.tex")),
    ("text.tex", include_str!("../templates/text.tex")),
    ("order.tex", include_str!("../templates/order.tex")),
    ("apparatus.tex", include_str!("../templates/apparatus.tex")),
    ("macros.tex", include_str!("../templates/macros.tex")),
    ("language.tex", include_str!("../templates/language.tex")),
    (
        "inflection.tex",
        include_str!("../templates/inflection.tex"),
    ),
    ("formation.tex", include_str!("../templates/formation.tex")),
    (
        "syncretism.tex",
        include_str!("../templates/syncretism.tex"),
    ),
    ("finder.tex", include_str!("../templates/finder.tex")),
    ("numerals.tex", include_str!("../templates/numerals.tex")),
    ("kinship.tex", include_str!("../templates/kinship.tex")),
    ("syntax.tex", include_str!("../templates/syntax.tex")),
    ("uses.tex", include_str!("../templates/uses.tex")),
    ("writing.tex", include_str!("../templates/writing.tex")),
    (
        "romanization.tex",
        include_str!("../templates/romanization.tex"),
    ),
    ("history.tex", include_str!("../templates/history.tex")),
    ("grammar.tex", include_str!("../templates/grammar.tex")),
    (
        "comparative.tex",
        include_str!("../templates/comparative.tex"),
    ),
];

fn formatter(out: &mut Output, state: &mut State, value: &Value) -> Result<(), Error> {
    let latex = matches!(state.auto_escape(), AutoEscape::Custom(name) if name == "latex");
    if !latex || value.is_safe() {
        return minijinja::escape_formatter(out, state, value);
    }
    if value.is_undefined() || value.is_none() {
        return Ok(());
    }
    out.write_str(&tex::escape(&value.to_string()))?;
    Ok(())
}

/// Spells out numbers below twenty, as academic prose does; larger ones stay
/// as digits.
pub fn number_words(n: u64) -> String {
    const WORDS: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    usize::try_from(n)
        .ok()
        .and_then(|i| WORDS.get(i))
        .map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

/// A number that opens a sentence, where it cannot stand in digits.
fn opening(n: u64) -> String {
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    fn spelled(n: u64) -> String {
        let ten = usize::try_from(n / 10).ok().and_then(|i| TENS.get(i));
        match (n, ten) {
            (0..20, _) => number_words(n),
            (_, Some(ten)) if n.is_multiple_of(10) => (*ten).to_owned(),
            (_, Some(ten)) => format!("{ten}-{}", number_words(n % 10)),
            (100..1000, None) if n.is_multiple_of(100) => {
                format!("{} hundred", number_words(n / 100))
            }
            (100..1000, None) => {
                format!("{} hundred and {}", number_words(n / 100), spelled(n % 100))
            }
            _ => n.to_string(),
        }
    }
    upfirst(spelled(n))
}

/// A small number in Roman numerals, as inflection classes are numbered.
fn roman(n: usize) -> String {
    const NUMERALS: [&str; 10] = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x"];
    n.checked_sub(1)
        .and_then(|i| NUMERALS.get(i))
        .map_or_else(|| n.to_string(), |s| (*s).to_owned())
}

/// How often: "once", "twice", or "12 times".
fn times(n: u64) -> String {
    match n {
        1 => "once".to_owned(),
        2 => "twice".to_owned(),
        _ => format!("{n} times"),
    }
}

/// How likely a phrasing is: one in the author's own manner is the rule, one
/// in no manner (`plain`) will do, and one in the other is a rare lapse.
fn tone_weight(tone: &str, manner: &str) -> u32 {
    if tone == manner {
        8
    } else if tone == "plain" {
        4
    } else {
        1
    }
}

/// The weight of a phrasing in no manner.
const PLAIN: u32 = 4;

/// Picks among the phrasings of a sentence. It remembers what it picked, so
/// that a sentence that recurs is not worded as it was the last time.
struct Prose {
    seed: Seed,
    manner: String,
    said: Mutex<Said>,
}

#[derive(Default)]
struct Said {
    /// The pick for each key: asked again, it is the same.
    picks: BTreeMap<String, usize>,
    /// The latest pick for each kind of sentence.
    last: BTreeMap<String, usize>,
}

/// The kind of sentence that a key such as `ab/found-3` is about, whatever
/// the language and the number: what follows the last slash.
fn kind_of(key: &str) -> String {
    let words = key.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-' || c == '/');
    words.rsplit('/').next().unwrap_or(words).to_owned()
}

impl Prose {
    fn new(seed: Seed, manner: &str) -> Self {
        Self {
            seed,
            manner: manner.to_owned(),
            said: Mutex::default(),
        }
    }

    fn weight(&self, tone: &str) -> u32 {
        tone_weight(tone, &self.manner)
    }

    /// Draws a phrasing by weight, but not the one that this kind of
    /// sentence had last, unless every other would be out of character.
    fn pick(&self, key: &str, weights: &[u32]) -> Result<usize, Error> {
        // A poisoned lock still holds good picks.
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(&k) = said.picks.get(key)
            && weights.get(k).is_some_and(|w| *w > 0)
        {
            return Ok(k);
        }
        let kind = kind_of(key);
        let mut left = weights.to_vec();
        if let Some(old) = said.last.get(&kind).and_then(|&k| left.get_mut(k)) {
            *old = 0;
        }
        if left.iter().all(|w| *w < PLAIN) {
            left = weights.to_vec();
        }
        let k = Stream::derive(self.seed, "publisher/prose", key)
            .weighted_index(&left)
            .ok_or_else(|| {
                let why = "a sentence needs at least one phrasing";
                Error::new(ErrorKind::InvalidOperation, why)
            })?;
        said.picks.insert(key.to_owned(), k);
        said.last.insert(kind, k);
        Ok(k)
    }
}

/// Builds the template environment for a record with this seed, whose author
/// writes in this manner.
pub fn environment(seed: Seed, manner: &str) -> Result<Environment<'static>, Error> {
    let mut env = Environment::new();
    let syntax = SyntaxConfig::builder()
        .block_delimiters("((*", "*))")
        .variable_delimiters("(((", ")))")
        .comment_delimiters("((=", "=))")
        .trim_blocks(true)
        .lstrip_blocks(true)
        .keep_trailing_newline(true)
        .build()?;
    env.set_syntax(syntax);
    env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
    env.set_auto_escape_callback(|name| {
        if name.ends_with(".tex") {
            AutoEscape::Custom("latex".into())
        } else {
            AutoEscape::None
        }
    });
    env.set_formatter(formatter);
    env.add_function("sep", separator);
    env.add_function("example_numbers", example_numbers);
    env.add_filter("ending", ending);
    env.add_filter("tex", |s: String| Value::from_safe_string(tex::escape(&s)));
    env.add_filter("words", number_words);
    env.add_filter("opening", opening);
    env.add_filter("roman", roman);
    env.add_filter("times", times);
    env.add_filter("upfirst", upfirst);
    env.add_filter("article", shared::with_article);
    // Dates, given in years before the present.
    env.add_filter("year", dates::year);
    env.add_filter("span", dates::span);
    env.add_filter("and_year", dates::and_year);
    // Shares of a sample, as `n|share(of)`.
    env.add_filter("share", shared::share);
    env.add_filter("percent", shared::exact_share);
    env.add_filter("rate", shared::rate);
    env.add_filter("syllables", |s: String| {
        Value::from_safe_string(syllable_breaks(&tex::escape(&s)))
    });
    let prose = Arc::new(Prose::new(seed, manner));
    let picker = Arc::clone(&prose);
    env.add_function(
        "variant",
        move |key: String, n: usize| -> Result<usize, Error> { picker.pick(&key, &vec![PLAIN; n]) },
    );
    let picker = Arc::clone(&prose);
    env.add_function(
        "toned",
        move |key: String, tones: Vec<String>| -> Result<usize, Error> {
            let weights: Vec<u32> = tones.iter().map(|t| picker.weight(t)).collect();
            picker.pick(&key, &weights)
        },
    );
    env.add_function(
        "say",
        move |key: String, phrasings: Kwargs| -> Result<Value, Error> {
            let mut texts: Vec<String> = Vec::new();
            let mut weights = Vec::new();
            for tone in ["plain", "cautious", "brisk"] {
                let of_tone: Option<Vec<String>> = phrasings.get(tone)?;
                for text in of_tone.unwrap_or_default() {
                    texts.push(text);
                    weights.push(prose.weight(tone));
                }
            }
            phrasings.assert_all_used()?;
            let k = prose.pick(&key, &weights)?;
            // The phrasings are written in the templates, as markup.
            Ok(Value::from_safe_string(texts.swap_remove(k)))
        },
    );
    for (name, source) in TEMPLATES {
        // A checkout may have changed the line ends, which would show in the
        // pamphlet.
        env.add_template_owned(*name, source.replace("\r\n", "\n"))?;
    }
    Ok(env)
}

/// What stands after an item of a list in running text that has this many
/// items left, itself among them, as `loop.revindex` counts: `last` before
/// the last item, `rest` before the others, and nothing after the last.
fn separator(left: usize, last: Option<String>, rest: Option<String>) -> Value {
    Value::from_safe_string(match left {
        0 | 1 => String::new(),
        2 => last.unwrap_or_else(|| " and ".to_owned()),
        _ => rest.unwrap_or_else(|| ", ".to_owned()),
    })
}

/// References to the examples of the language `key` with these ids, as
/// " (3), (5)--(7)" to go before a full stop. Only those in the map `printed`
/// are referred to, and none that the text before, `said`, already names.
/// `order` has the ids as they are printed; three in a row become a range.
fn example_numbers(
    key: &str,
    ids: Vec<String>,
    printed: &Value,
    order: Vec<String>,
    said: Option<String>,
) -> Result<Value, Error> {
    let label = |id: &str| format!("\\ref{{ex:{key}-{}}}", id.replace('_', "-"));
    let mut there: Vec<&String> = Vec::new();
    for id in &order {
        if !printed.get_attr(id)?.is_undefined() {
            there.push(id);
        }
    }
    let said = said.unwrap_or_default();
    // The runs of ids that are printed one after another.
    let mut runs: Vec<Vec<&String>> = Vec::new();
    for id in &ids {
        if printed.get_attr(id)?.is_undefined() || said.contains(&label(id)) {
            continue;
        }
        let place = |x: &String| there.iter().position(|t| *t == x);
        let next = |last: &String| place(last).is_some_and(|p| Some(p + 1) == place(id));
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|last| next(last)) => run.push(id),
            _ => runs.push(vec![id]),
        }
    }
    let one = |id: &String| format!("({})", label(id));
    let numbers: Vec<String> = runs
        .iter()
        .flat_map(|run| match run.as_slice() {
            [first, _, .., last] => vec![format!("{}--{}", one(first), one(last))],
            few => few.iter().map(|id| one(id)).collect(),
        })
        .collect();
    let text = if numbers.is_empty() {
        String::new()
    } else {
        format!(" {}", numbers.join(", "))
    };
    Ok(Value::from_safe_string(text))
}

/// Puts words before the full stop that a text ends with. Both are markup.
fn ending(text: &str, words: &str) -> Value {
    let text = text.trim_end();
    let bare = text.strip_suffix('.');
    // References that follow others are one list with them.
    let after_reference = bare.unwrap_or(text).ends_with("})") && words.starts_with(" (\\ref");
    let words = if after_reference {
        format!(",{words}")
    } else {
        words.to_owned()
    };
    Value::from_safe_string(match bare {
        Some(bare) => format!("{bare}{words}."),
        None => format!("{text}{words}"),
    })
}

/// Capitalizes the first letter only, unlike `capitalize`, which would make
/// "SVO order" "Svo order".
fn upfirst(s: String) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Renders the pamphlet's LaTeX source.
pub fn pamphlet(view: &View) -> Result<String, Error> {
    let env = environment(Seed(view.seed), &view.apparatus.manner)?;
    env.get_template("pamphlet.tex")?
        .render(minijinja::context! { v => Value::from(minijinja::value::Serde(view)) })
}

/// Lets a transcription break after each syllable boundary, so a long
/// form wraps inside a narrow table column instead of running into the
/// next.
fn syllable_breaks(tex: &str) -> String {
    tex.replace('.', ".\\allowbreak{}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_worded_differently() {
        let prose = Prose::new(Seed(5), "cautious");
        let weights = ["plain", "cautious", "cautious", "brisk"].map(|t| prose.weight(t));
        let mut last = None;
        let mut seen = std::collections::BTreeSet::new();
        for chapter in 0..200 {
            let key = format!("{chapter}/order");
            let k = prose.pick(&key, &weights).expect("a phrasing");
            assert_ne!(last, Some(k), "chapter {chapter}");
            assert_eq!(prose.pick(&key, &weights).ok(), Some(k), "asked again");
            // Another kind of sentence does not come between them.
            prose
                .pick(&format!("{chapter}/laws"), &[PLAIN; 2])
                .expect("a phrasing");
            seen.insert(k);
            last = Some(k);
        }
        assert_eq!(seen.len(), 4);
        // Where the manner leaves no choice, it goes first.
        let one = [prose.weight("cautious"), prose.weight("brisk")];
        let picks = (0..50).map(|n| prose.pick(&format!("{n}/open"), &one).expect("one"));
        assert!(picks.filter(|k| *k == 0).count() > 35);
        assert!(prose.pick("x/none", &[]).is_err());
    }

    #[test]
    fn a_kind_of_sentence_is_what_follows_the_language() {
        for (key, kind) in [
            ("ab/lexicon", "lexicon"),
            ("ab/found-12", "found"),
            ("dispute/2", "dispute"),
            ("comp/core", "core"),
        ] {
            assert_eq!(kind_of(key), kind);
        }
    }

    #[test]
    fn phrasings_lean_towards_the_authors_manner() {
        let picks = |manner: &str| -> [u32; 2] {
            let mut env = environment(Seed(1), manner).expect("the templates compile");
            env.add_template("t", "(((toned(k, ['cautious', 'brisk']))))")
                .expect("compiles");
            let t = env.get_template("t").expect("is there");
            let mut seen = [0; 2];
            for k in 0..400 {
                let key = format!("key {k}");
                let pick = t.render(minijinja::context! { k => key }).expect("renders");
                seen[pick.parse::<usize>().expect("a number")] += 1;
            }
            seen
        };
        // Eight to one: 356 of 400, give or take four standard deviations.
        let [cautious, brisk] = picks("cautious");
        assert!((330..=380).contains(&cautious), "{cautious} and {brisk}");
        let [cautious, brisk] = picks("brisk");
        assert!((330..=380).contains(&brisk), "{cautious} and {brisk}");
    }

    #[test]
    fn a_statement_ends_with_the_numbers_of_its_examples() {
        let env = environment(Seed(1), "plain").expect("the templates compile");
        let order = "['a', 'b', 'c', 'd', 'e']";
        let printed = "{'a': 1, 'c': 1, 'd': 1, 'e': 1}";
        let said = |ids: &str, said: &str| {
            let cite = format!("example_numbers('x', {ids}, {printed}, {order}, '{said}')");
            let text = format!("(((\"It is so. It is.\"|ending({cite}))))");
            env.render_str(&text, ()).expect("renders")
        };
        let twice = "(((\"So (\\\\ref{b}).\"|ending(\" (\\\\ref{a})\"))))";
        assert_eq!(
            env.render_str(twice, ()).expect("renders"),
            "So (\\ref{b}), (\\ref{a})."
        );
        assert_eq!(said("['b']", ""), "It is so. It is.");
        assert_eq!(said("['a']", ""), "It is so. It is (\\ref{ex:x-a}).");
        // `b` is not printed, so `a` and `c` stand together.
        assert_eq!(
            said("['a', 'b', 'c']", ""),
            "It is so. It is (\\ref{ex:x-a}), (\\ref{ex:x-c})."
        );
        assert_eq!(
            said("['a', 'c', 'e']", ""),
            "It is so. It is (\\ref{ex:x-a}), (\\ref{ex:x-c}), (\\ref{ex:x-e})."
        );
        assert_eq!(
            said("['c', 'd', 'e']", ""),
            "It is so. It is (\\ref{ex:x-c})--(\\ref{ex:x-e})."
        );
        assert_eq!(
            said("['a', 'c']", "\\\\ref{ex:x-a}"),
            "It is so. It is (\\ref{ex:x-c})."
        );
    }

    #[test]
    fn syllable_boundaries_may_break() {
        assert_eq!(syllable_breaks("ka.ˈta"), "ka.\\allowbreak{}ˈta");
        assert_eq!(syllable_breaks("ta"), "ta");
    }
}
