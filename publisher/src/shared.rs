//! What several views need: tables, and how languages, glosses and affixes
//! are named in print.

use conlang_engine::grammar::Exponent;
use conlang_engine::grammar::terms::{Host, INCLUSIVE, Person};
use conlang_engine::history::History;
use conlang_engine::lexicon::catalogue::{ConceptId, Gram};
use conlang_engine::lexicon::{Lexeme, LexemeId};
use conlang_engine::phonology::catalogue::Complexity;
use conlang_engine::phonology::word::{Morph, Tone};
use conlang_engine::record::{FamilyRecord, Language, LanguageNode};
use conlang_engine::scholarship::LawRef;
use conlang_engine::world::PlaceName;
use serde::Serialize;

/// One row of a chart: a label and its cells.
#[derive(Debug, Serialize)]
pub struct Row {
    pub label: String,
    pub cells: Vec<String>,
}

/// A table with a header row. Captions are written by the templates.
#[derive(Debug, Serialize)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Row>,
}

/// The end of the period of a branch that began at `date_bp`, the date that
/// everything in it is given.
#[must_use]
pub fn period_end(history: &History, date_bp: u32) -> u32 {
    let end = date_bp.saturating_sub(history.epoch_years);
    end.max(history.end_bp)
}

/// What kind of language a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Proto,
    Ancestor,
    Living,
    Extinct,
}

impl Status {
    #[must_use]
    pub fn of(node: &LanguageNode) -> Self {
        if node.history.is_none() {
            Self::Proto
        } else if !node.children.is_empty() {
            Self::Ancestor
        } else if node.date_bp > 0 {
            Self::Extinct
        } else {
            Self::Living
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Proto => "proto",
            Self::Ancestor => "ancestor",
            Self::Living => "living",
            Self::Extinct => "extinct",
        }
    }
}

/// A language's name as the pamphlet prints it.
#[must_use]
pub fn display_name(node: &LanguageNode) -> String {
    node.printed_name()
}

/// The languages from the root to the one with this node id, both included;
/// empty if there is none.
#[must_use]
pub fn line_to<'a>(root: &'a LanguageNode, id: &str) -> Vec<&'a LanguageNode> {
    if root.id == id {
        return vec![root];
    }
    let mut lines = root.children.iter().map(|c| line_to(c, id));
    let below = lines.find(|l| !l.is_empty());
    below.map_or_else(Vec::new, |l| [vec![root], l].concat())
}

/// The glosses of a lexeme's concepts, joined. Concepts that English has one
/// word for, such as an elder and a younger brother, are given by that.
#[must_use]
pub fn glosses(record: &FamilyRecord, concepts: &[ConceptId]) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut covered: Vec<&ConceptId> = Vec::new();
    for c in concepts {
        if covered.contains(&c) {
            continue;
        }
        let free = |x: &ConceptId| concepts.contains(x) && !covered.contains(&x);
        let mut covering = record.covering.iter().filter(|v| v.concepts.contains(c));
        if let Some(v) = covering.find(|v| v.concepts.iter().all(free)) {
            out.push(&v.gloss);
            covered.extend(&v.concepts);
        } else if let Some(i) = record.concepts.get(c) {
            out.push(&i.gloss);
        }
    }
    out.join("; ")
}

/// The gloss of a lexeme in a language; empty if it has no such word.
#[must_use]
pub fn gloss_of(record: &FamilyRecord, lang: &Language, id: LexemeId) -> String {
    let lexeme = lang.lexicon.get(id);
    lexeme.map_or_else(String::new, |l| {
        let gloss = glosses(record, &l.concepts);
        // Beside a word for 'we' that takes in the one spoken to, the other
        // does not, though it may in the languages related to this one.
        let excludes = l.concepts.iter().any(|c| c.0 == Person::Pl1.concept())
            && !gloss.contains('(')
            && lang.lexicon.for_concept(INCLUSIVE).is_some();
        if excludes {
            format!("{gloss} (exclusive)")
        } else {
            gloss
        }
    })
}

/// A word with its meaning.
#[derive(Debug, Serialize)]
pub struct WordView {
    pub form: String,
    pub gloss: String,
}

impl WordView {
    #[must_use]
    pub fn of(record: &FamilyRecord, lang: &Language, l: &Lexeme) -> Self {
        Self {
            form: l.form.to_string(),
            gloss: gloss_of(record, lang, l.id),
        }
    }
}

/// A word as it is cited: in romanization, by which the lexicons list it, and
/// in the phonetic alphabet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Citation {
    pub spelling: String,
    pub form: String,
}

impl Citation {
    #[must_use]
    pub fn of(lang: &Language, l: &Lexeme) -> Self {
        let rendering = lang.renderings.get(&l.id.0);
        Self {
            spelling: rendering.map(|r| r.spelling.clone()).unwrap_or_default(),
            form: l.form.to_string(),
        }
    }
}

/// An affix's form, or a sign for none.
#[must_use]
pub fn affix_form(m: &Morph) -> String {
    if m.0.is_empty() {
        "Ø".to_owned()
    } else {
        m.to_string()
    }
}

/// An exponent's form, or both of its shapes, as "le / la".
#[must_use]
pub fn exponent_form(e: &Exponent) -> String {
    let shapes = e.shapes().map(|m| toned_form(m, &e.tones));
    shapes.collect::<Vec<_>>().join(" / ")
}

/// An affix's form with the tones of its vowels, if it has any of its own:
/// each before the next consonant or vowel, the last at the end.
fn toned_form(m: &Morph, tones: &[Tone]) -> String {
    if tones.is_empty() || m.0.is_empty() {
        return affix_form(m);
    }
    let vowels = m.0.iter().filter(|s| s.is_vowel()).count();
    let mut tones = tones.iter();
    let mut out = String::new();
    let mut last = "";
    let mut met = 0;
    for s in &m.0 {
        out.push_str(&s.to_string());
        if s.is_vowel() {
            met += 1;
            let tone = tones.next().map_or("", |t| t.chao());
            if met < vowels {
                out.push_str(tone);
            } else {
                last = tone;
            }
        }
    }
    out + last
}

/// Where a person stands in a paradigm: first, second and third of the
/// singular, then of the other numbers. The numbers by themselves have the
/// same order, and anything else comes first.
/// The engine lists the unmarked value, the third person, before the others.
#[must_use]
pub fn person_order(gram: &Gram) -> (usize, char) {
    let number = ["SG", "DU", "TRI", "PAUC", "PL"];
    let Some(person @ '1'..='3') = gram.0.chars().next() else {
        let at = number.iter().position(|n| gram.0 == *n);
        return (at.map_or(0, |i| i + 1), '0');
    };
    let at = number.iter().position(|n| gram.0[1..].starts_with(n));
    (at.map_or(number.len(), |i| i + 1), person)
}

/// The values of a category in the order in which a grammar lists them.
#[must_use]
pub fn in_order(values: &[Gram]) -> Vec<&Gram> {
    let mut out: Vec<&Gram> = values.iter().collect();
    out.sort_by_key(|g| person_order(g));
    out
}

/// The categories an exponent expresses, as "number + case".
#[must_use]
pub fn category_labels(e: &Exponent) -> String {
    let labels: Vec<&str> = e.categories.iter().map(|c| c.label()).collect();
    labels.join(" + ")
}

/// The word class that hosts a marker.
#[must_use]
pub const fn host_name(host: Host) -> &'static str {
    match host {
        Host::Noun => "noun",
        Host::Verb => "verb",
        Host::Adjective => "adjective",
        Host::Pronoun => "pronoun",
    }
}

/// The WALS syllable-structure class, as in "moderately complex".
pub const fn complexity_label(c: Complexity) -> &'static str {
    match c {
        Complexity::Simple => "simple",
        Complexity::Moderate => "moderately complex",
        Complexity::Complex => "complex",
    }
}

/// What a name means that is made of words for `concepts`, a modifier and the
/// word it modifies or only that: `white river`.
#[must_use]
pub fn meaning(record: &FamilyRecord, concepts: &[ConceptId]) -> String {
    let gloss = |c: &ConceptId| record.concepts.get(c).map(|i| i.gloss.clone());
    // Of a gloss such as `road, path (n.)`, the first word.
    let bare = |g: String| {
        let first = g.split([',', ';', '(']).next().unwrap_or_default();
        first.trim_end().to_owned()
    };
    let words: Vec<String> = concepts.iter().filter_map(gloss).map(bare).collect();
    words.join(" ")
}

/// What the name of a place means; empty for one without a name.
#[must_use]
pub fn place_meaning(record: &FamilyRecord, named: Option<&PlaceName>) -> String {
    named.map_or_else(String::new, |n| meaning(record, &n.meaning))
}

/// A name or noun with the indefinite article that it takes: "an Úrésríṯà".
/// The sign of a glottal stop at its head is not heard as a consonant.
#[must_use]
pub fn with_article(noun: &str) -> String {
    let letters = conlang_engine::names::letters(noun);
    let first = letters.iter().find(|c| !['ʼ', 'ʔ', '\''].contains(c));
    let vowel = first.is_some_and(|c| "aeiouæœøəɨɯɑɐɒɔɛɜʌɤɵɪʊʉ".contains(*c));
    format!("{} {noun}", if vowel { "an" } else { "a" })
}

/// Where a law is described.
#[must_use]
pub fn law_label(at: &LawRef) -> String {
    format!("law:{}-{}", at.branch, at.law)
}

/// A share as a percentage, rounded to the nearest; `None` of nothing.
#[must_use]
pub fn percent(n: u32, of: u32) -> Option<u32> {
    let rounded = (u64::from(n) * 100 + u64::from(of) / 2).checked_div(u64::from(of))?;
    u32::try_from(rounded).ok()
}

/// A share in words, for a sentence: "about 18 percent". The lexicon is a
/// sample of a language's vocabulary, so what is said of the vocabulary is
/// said in shares, and a number of words would only be that of the sample.
#[must_use]
pub fn share(n: u32, of: u32) -> String {
    let p = exact_share(n, of);
    if p.ends_with(" percent") && !p.starts_with("less") {
        format!("about {p}")
    } else {
        p
    }
}

/// The same without "about": "18 percent".
#[must_use]
pub fn exact_share(n: u32, of: u32) -> String {
    match percent(n, of) {
        None | Some(_) if n == 0 => "none".to_owned(),
        None => "all".to_owned(),
        Some(_) if n >= of => "all".to_owned(),
        Some(0) => "less than 1 percent".to_owned(),
        Some(100) => "nearly all".to_owned(),
        Some(p) => format!("{p} percent"),
    }
}

/// The number alone, for a table.
#[must_use]
pub fn rate(n: u32, of: u32) -> String {
    match percent(n, of) {
        Some(0) if n > 0 => "< 1".to_owned(),
        p => p.unwrap_or(0).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::in_order;
    use conlang_engine::lexicon::catalogue::Gram;

    #[test]
    fn persons_are_listed_from_the_first_to_the_third() {
        let grams =
            |list: &[&str]| -> Vec<Gram> { list.iter().map(|g| Gram((*g).to_owned())).collect() };
        let said = |list: &[&str]| -> Vec<String> {
            let values = grams(list);
            in_order(&values).into_iter().map(|g| g.0.clone()).collect()
        };
        assert_eq!(
            said(&["3SG", "1SG", "2SG", "1PL.INCL", "1PL.EXCL", "2PL", "3PL"]),
            ["1SG", "2SG", "3SG", "1PL.INCL", "1PL.EXCL", "2PL", "3PL"]
        );
        assert_eq!(
            said(&["UNPOSS", "3SG.POSS", "1SG.POSS"]),
            ["UNPOSS", "1SG.POSS", "3SG.POSS"]
        );
        assert_eq!(said(&["PRS", "PST"]), ["PRS", "PST"]);
        assert_eq!(said(&["SG", "PL", "DU"]), ["SG", "DU", "PL"]);
    }
    use super::{percent, rate, share, with_article};

    #[test]
    fn the_article_goes_by_the_sound_under_the_accents() {
        for (noun, said) in [
            ("Úrésríṯà", "an Úrésríṯà"),
            ("Ạ̈kú", "an Ạ̈kú"),
            ("ʼAmr", "an ʼAmr"),
            ("Yéḱǔs", "a Yéḱǔs"),
            ("Šëla", "a Šëla"),
            ("abjad", "an abjad"),
        ] {
            assert_eq!(with_article(noun), said);
        }
    }

    #[test]
    fn shares_are_never_rounded_to_none_or_all() {
        assert_eq!(share(18, 100), "about 18 percent");
        assert_eq!(share(1, 400), "less than 1 percent");
        assert_eq!(share(399, 400), "nearly all");
        assert_eq!(share(400, 400), "all");
        assert_eq!(share(0, 400), "none");
        assert_eq!(rate(1, 400), "< 1");
        assert_eq!(rate(0, 400), "0");
    }

    #[test]
    fn percentages_round_to_the_nearest() {
        assert_eq!(percent(1, 3), Some(33));
        assert_eq!(percent(2, 3), Some(67));
        assert_eq!(percent(1, 2), Some(50));
        assert_eq!(percent(0, 0), None);
    }
}
