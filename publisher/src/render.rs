//! Renders the view through the minijinja templates.
//!
//! Templates use LaTeX-safe delimiters: `((* *))` for blocks, `((( )))` for
//! values and `((= =))` for comments. Every value is LaTeX-escaped on output
//! unless a template marks it `|safe`.
//!
//! Prose variety comes from `variant(key, n)`, which picks one of `n`
//! phrasings from a stream named by the seed and the key. The pick depends
//! only on those two, so adding a variant elsewhere never reshuffles the rest.
//! `toned(key, tones)` picks among phrasings that differ in tone, and leans
//! towards those in the author's manner.

use conlang_engine::Seed;
use conlang_engine::rng::Stream;
use minijinja::syntax::SyntaxConfig;
use minijinja::{AutoEscape, Environment, Error, ErrorKind, Output, State, Value};

use crate::tex;
use crate::view::View;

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
    ("order.tex", include_str!("../templates/order.tex")),
    ("apparatus.tex", include_str!("../templates/apparatus.tex")),
    ("macros.tex", include_str!("../templates/macros.tex")),
    ("language.tex", include_str!("../templates/language.tex")),
    (
        "inflection.tex",
        include_str!("../templates/inflection.tex"),
    ),
    ("formation.tex", include_str!("../templates/formation.tex")),
    ("numerals.tex", include_str!("../templates/numerals.tex")),
    ("kinship.tex", include_str!("../templates/kinship.tex")),
    ("syntax.tex", include_str!("../templates/syntax.tex")),
    ("writing.tex", include_str!("../templates/writing.tex")),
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
fn number_words(n: u64) -> String {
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
    env.add_filter("tex", |s: String| Value::from_safe_string(tex::escape(&s)));
    env.add_filter("words", number_words);
    env.add_filter("roman", roman);
    env.add_filter("times", times);
    env.add_filter("upfirst", upfirst);
    env.add_filter("syllables", |s: String| {
        Value::from_safe_string(syllable_breaks(&tex::escape(&s)))
    });
    env.add_function(
        "variant",
        move |key: String, n: usize| -> Result<usize, Error> {
            if n == 0 {
                return Err(Error::new(
                    ErrorKind::InvalidOperation,
                    "variant() needs at least one choice",
                ));
            }
            Ok(Stream::derive(seed, "publisher/prose", &key).index(n))
        },
    );
    let manner = manner.to_owned();
    env.add_function(
        "toned",
        move |key: String, tones: Vec<String>| -> Result<usize, Error> {
            let weights: Vec<u32> = tones.iter().map(|t| tone_weight(t, &manner)).collect();
            Stream::derive(seed, "publisher/prose", &key)
                .weighted_index(&weights)
                .ok_or_else(|| {
                    let why = "toned() needs at least one choice";
                    Error::new(ErrorKind::InvalidOperation, why)
                })
        },
    );
    for (name, source) in TEMPLATES {
        env.add_template(name, source)?;
    }
    Ok(env)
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
    fn syllable_boundaries_may_break() {
        assert_eq!(syllable_breaks("ka.ˈta"), "ka.\\allowbreak{}ˈta");
        assert_eq!(syllable_breaks("ta"), "ta");
    }
}
