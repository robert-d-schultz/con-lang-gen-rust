//! Escaping text for LaTeX.

/// Escapes the characters LaTeX treats specially. Everything else,
/// including IPA, passes through: the pamphlet is built with LuaLaTeX and
/// `fontspec`, which read Unicode directly.
#[must_use]
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '%' => out.push_str("\\%"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            _ => out.push(c),
        }
    }
    out
}

/// The characters with which text could give LaTeX commands, or break off a
/// line of it.
const ACTIVE: [char; 8] = ['\\', '{', '}', '$', '&', '%', '~', '^'];

/// These stand for the characters of [`ACTIVE`], in order: private use
/// characters that neither the scripts nor anything else in a book needs.
const STANDS_FOR: u32 = 0x0010_F000;

fn stand_in(c: char) -> Option<char> {
    let at = ACTIVE.iter().position(|a| *a == c)?;
    char::from_u32(STANDS_FOR + u32::try_from(at).ok()?)
}

/// Puts a harmless character for each one in the strings of a JSON document
/// that LaTeX would act on. The templates join names and glosses into
/// sentences that are markup, where nothing escapes them any more; so what
/// comes from a record is made safe at the door. No record of the engine's
/// has any such character, so `None` is the rule.
#[must_use]
pub fn defuse(json: &str) -> Option<String> {
    let mut out = String::new();
    // What has been copied, and how far a string has been read.
    let mut copied = 0;
    let mut within = false;
    let mut chars = json.char_indices();
    while let Some((at, c)) = chars.next() {
        let (meant, end) = match c {
            '"' => {
                within = !within;
                continue;
            }
            '\\' if within => {
                let Some((next, kind)) = chars.next() else {
                    break;
                };
                if kind == 'u' {
                    let code = json.get(next + 1..next + 5);
                    let code = code.and_then(|c| u32::from_str_radix(c, 16).ok());
                    let Some(c) = code.and_then(char::from_u32) else {
                        continue;
                    };
                    (c, next + 5)
                } else if kind == '\\' {
                    ('\\', next + 1)
                } else {
                    continue;
                }
            }
            _ if within => (c, at + c.len_utf8()),
            _ => continue,
        };
        if let Some(safe) = stand_in(meant) {
            out.push_str(&json[copied..at]);
            out.push(safe);
            copied = end;
        }
    }
    (copied > 0).then(|| out + &json[copied..])
}

/// Turns the characters that [`defuse`] put in back into those they stand
/// for, escaped.
#[must_use]
pub fn restore(tex: String) -> String {
    let all: Vec<(char, char)> = (ACTIVE.into_iter())
        .filter_map(|c| Some((stand_in(c)?, c)))
        .collect();
    if !tex.contains(|c| u32::from(c) >= STANDS_FOR) {
        return tex;
    }
    all.iter().fold(tex, |tex, (safe, c)| {
        tex.replace(*safe, &escape(&c.to_string()))
    })
}

#[cfg(test)]
mod tests {
    use super::{defuse, escape, restore};

    #[test]
    fn what_latex_would_act_on_is_defused_and_comes_back_escaped() {
        let json = r#"{"a": "\\input{x}", "b": ["5 % \"&\" \u005cend", {}], "c": 1}"#;
        let safe = defuse(json).expect("there is something to defuse");
        let read: serde_json::Value = serde_json::from_str(&safe).expect("still JSON");
        let text = |v: &serde_json::Value| restore(v.as_str().expect("a string").to_owned());
        assert_eq!(text(&read["a"]), escape("\\input{x}"));
        assert_eq!(text(&read["b"][0]), escape("5 % \"&\" \\end"));
        assert_eq!(defuse(r#"{"a": "ˈka.tu_#\n", "b": {"c": "\u00e9"}}"#), None);
    }

    #[test]
    fn escapes_specials() {
        assert_eq!(escape("a_b & 50%"), "a\\_b \\& 50\\%");
        assert_eq!(escape("{x}"), "\\{x\\}");
        assert_eq!(escape("\\"), "\\textbackslash{}");
        assert_eq!(
            escape("~^#$"),
            "\\textasciitilde{}\\textasciicircum{}\\#\\$"
        );
    }

    #[test]
    fn ipa_passes_through() {
        assert_eq!(escape("ˈkʰa˥.tʼuː"), "ˈkʰa˥.tʼuː");
    }
}
