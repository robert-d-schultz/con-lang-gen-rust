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

#[cfg(test)]
mod tests {
    use super::escape;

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
