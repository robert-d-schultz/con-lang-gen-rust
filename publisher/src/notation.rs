//! Rules as a textbook prints them. The engine's own notation is made to be
//! read back by a program (`[place=@next]`, `[manner=stop -delrel]`); a
//! reader expects `[αplace]`, `[stop, −del. rel.]`.

use conlang_engine::phonology::rule::{
    Attribute, Edit, EnvItem, FeatureSpec, NaturalClass, Output, Pattern, Rule, Side, Target,
};
use conlang_engine::phonology::segment::{Binary, Secondary};
use conlang_engine::phonology::tone::{Neighbour, ToneRule};

/// What a rule is: a law that changed the sounds of a language, or a rule
/// by which its speakers say them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tense {
    /// `A > B`.
    Past,
    /// `A → B`.
    Present,
}

impl Tense {
    const fn arrow(self) -> &'static str {
        match self {
            Self::Past => ">",
            Self::Present => "→",
        }
    }
}

/// The variables for values that two sounds share.
const VARIABLES: [&str; 4] = ["α", "β", "γ", "δ"];

const fn feature(b: Binary) -> &'static str {
    match b {
        Binary::Syllabic => "syll",
        Binary::Consonantal => "cons",
        Binary::Sonorant => "son",
        Binary::Continuant => "cont",
        Binary::DelayedRelease => "del. rel.",
        Binary::Nasal => "nasal",
        Binary::Lateral => "lateral",
        Binary::Strident => "strident",
        Binary::Voice => "voice",
        Binary::SpreadGlottis => "s.g.",
        Binary::ConstrictedGlottis => "c.g.",
        Binary::Labial => "labial",
        Binary::Coronal => "coronal",
        Binary::Dorsal => "dorsal",
        Binary::Round => "round",
        Binary::High => "high",
        Binary::Low => "low",
        Binary::Front => "front",
        Binary::Back => "back",
        Binary::Long => "long",
    }
}

const fn attribute(a: Attribute) -> &'static str {
    match a {
        Attribute::Place => "place",
        Attribute::Voice => "voice",
        Attribute::Round => "round",
        Attribute::Nasal => "nasal",
        Attribute::Backness => "back",
        Attribute::Height => "height",
    }
}

const fn sign(value: bool) -> char {
    if value { '+' } else { '−' }
}

fn spec(s: FeatureSpec) -> String {
    match s {
        FeatureSpec::Binary(b, v) => format!("{}{}", sign(v), feature(b)),
        FeatureSpec::Stress(v) => format!("{}stress", sign(v)),
        FeatureSpec::MainStress(v) => format!("{}main stress", sign(v)),
        FeatureSpec::Tone(Some(t)) => format!("{} tone", t.label()),
        FeatureSpec::Tone(None) => "toneless".to_owned(),
        FeatureSpec::Place(p) => p.label().to_owned(),
        FeatureSpec::Manner(m) => m.label().to_owned(),
        FeatureSpec::Phonation(p) => format!("{p:?}").to_lowercase(),
        FeatureSpec::Airstream(a) => format!("{a:?}").to_lowercase(),
        FeatureSpec::Secondary(Secondary::None) => "plain".to_owned(),
        FeatureSpec::Secondary(x) => format!("{x:?}").to_lowercase(),
        FeatureSpec::Height(h) => h.label().to_owned(),
        FeatureSpec::Backness(b) => b.label().to_owned(),
    }
}

/// A class, with the values it shares with the sound that changes.
fn class(c: &NaturalClass, shared: &[String]) -> String {
    let letter = if *c == NaturalClass::consonant() {
        Some("C")
    } else if *c == NaturalClass::vowel() {
        Some("V")
    } else {
        None
    };
    match letter {
        Some(l) if shared.is_empty() => l.to_owned(),
        Some(l) => format!("{l}[{}]", shared.join(", ")),
        None => {
            let own = c.0.iter().map(|s| spec(*s));
            let all: Vec<String> = own.chain(shared.iter().cloned()).collect();
            format!("[{}]", all.join(", "))
        }
    }
}

fn pattern(p: &Pattern, shared: &[String]) -> String {
    match p {
        Pattern::Class(c) => class(c, shared),
        // A sound has all its values already.
        Pattern::Segment(s) => s.to_string(),
    }
}

fn item(i: &EnvItem, shared: &[String]) -> String {
    match i {
        EnvItem::Boundary => "#".to_owned(),
        EnvItem::Syllable => ".".to_owned(),
        EnvItem::Distance => "…".to_owned(),
        EnvItem::Pattern(p) => pattern(p, shared),
    }
}

/// A rule of segments.
#[must_use]
pub fn rule(r: &Rule, tense: Tense) -> String {
    let target = match &r.target {
        Target::Nothing => "Ø".to_owned(),
        Target::Pattern(p) => pattern(p, &[]),
        Target::Pair(a, b) => format!("{}₁ {}₂", pattern(a, &[]), pattern(b, &[])),
    };
    // The values that the sound before and the sound after share with it.
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let output = match &r.output {
        Output::Nothing => "Ø".to_owned(),
        Output::Segment(s) => s.to_string(),
        Output::Swapped => "2 1".to_owned(),
        Output::Edits(edits) => {
            let mut variables = VARIABLES.iter();
            let mut said = Vec::new();
            for e in edits {
                said.push(match *e {
                    Edit::Set(s) => spec(s),
                    Edit::Raise => "one step higher".to_owned(),
                    Edit::Lower => "one step lower".to_owned(),
                    Edit::Advance => "one step fronter".to_owned(),
                    Edit::Retract => "one step backer".to_owned(),
                    Edit::Copy(a, side) => {
                        let variable = variables.next().copied().unwrap_or("α");
                        let value = format!("{variable}{}", attribute(a));
                        match side {
                            Side::Prev => before.push(value.clone()),
                            Side::Next => after.push(value.clone()),
                        }
                        value
                    }
                });
            }
            format!("[{}]", said.join(", "))
        }
    };
    let mut out = format!("{target} {} {output}", tense.arrow());
    if r.left.is_empty() && r.right.is_empty() {
        return out;
    }
    out.push_str(" /");
    let nearest = r.left.len().checked_sub(1);
    for (i, x) in r.left.iter().enumerate() {
        let shared: &[String] = if Some(i) == nearest { &before } else { &[] };
        out.push(' ');
        out.push_str(&item(x, shared));
    }
    out.push_str(" _");
    for (i, x) in r.right.iter().enumerate() {
        let shared: &[String] = if i == 0 { &after } else { &[] };
        out.push(' ');
        out.push_str(&item(x, shared));
    }
    out
}

/// The rules of a law. Those that do the same in different surroundings, as
/// before a consonant and at the end of a word, are one line.
#[must_use]
pub fn rules<'a>(all: impl IntoIterator<Item = &'a Rule>, tense: Tense) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in all {
        let line = rule(r, tense);
        let same = line.split_once(" / ").and_then(|(change, place)| {
            let last = out.last_mut()?;
            let (before, _) = last.split_once(" / ")?;
            (before == change).then_some((last, place))
        });
        match same {
            Some((last, place)) => {
                last.push_str(" or ");
                last.push_str(place);
            }
            None => out.push(line),
        }
    }
    out
}

/// A rule of tones, by which speakers say them.
#[must_use]
pub fn tone_rule(r: ToneRule) -> String {
    let show = |n: Neighbour| match n {
        Neighbour::Edge => "#",
        Neighbour::Tone(t) => t.label(),
    };
    let left = r.left.map_or_else(String::new, |n| format!("{} ", show(n)));
    let right = r
        .right
        .map_or_else(String::new, |n| format!(" {}", show(n)));
    let arrow = Tense::Present.arrow();
    let (from, to) = (r.from.label(), r.to.label());
    format!("{from} {arrow} {to} / {left}_{right}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use conlang_engine::Catalogue;

    fn printed(r: &str) -> String {
        rule(&r.parse().expect("a rule"), Tense::Past)
    }

    #[test]
    fn one_change_in_two_places_is_one_line() {
        let law = [
            "C > Ø / V _ C",
            "C > Ø / V _ #",
            "V > Ø / _ #",
            "k > x",
            "k > x",
        ]
        .map(|r| -> Rule { r.parse().expect("a rule") });
        assert_eq!(
            rules(&law, Tense::Past),
            ["C > Ø / V _ C or V _ #", "V > Ø / _ #", "k > x", "k > x"]
        );
    }

    #[test]
    fn a_rule_looks_as_in_a_textbook() {
        assert_eq!(
            printed("[-sonorant -voice -delrel] > [+voice] / V _ V"),
            "[−son, −voice, −del. rel.] > [+voice] / V _ V"
        );
        assert_eq!(
            printed("[place=alveolar manner=stop -long] > [manner=tap] / V _ V"),
            "[alveolar, stop, −long] > [tap] / V _ V"
        );
        assert_eq!(
            printed("[+syllabic height=close_mid] > [raise] / _ #"),
            "[+syll, close-mid] > [one step higher] / _ #"
        );
        assert_eq!(
            printed("[-syllabic -long] [+syllabic -long] > 2 1 / V _ #"),
            "[−syll, −long]₁ [+syll, −long]₂ > 2 1 / V _ #"
        );
        let r = "k > t͡ʃ / _ [+front +syllabic]".parse().expect("a rule");
        assert_eq!(rule(&r, Tense::Present), "k → t͡ʃ / _ [+front, +syll]");
    }

    #[test]
    fn what_a_sound_takes_from_its_neighbour_is_a_variable_in_both() {
        assert_eq!(
            printed("[+nasal -syllabic] > [place=@next] / _ [-sonorant]"),
            "[+nasal, −syll] > [αplace] / _ [−son, αplace]"
        );
        assert_eq!(
            printed("[+nasal] > [place=@next] / _ C"),
            "[+nasal] > [αplace] / _ C[αplace]"
        );
    }

    /// Nothing of the engine's own notation is left in any rule there is.
    #[test]
    fn no_rule_of_the_catalogues_is_printed_as_code() {
        let cat = Catalogue::load_default().expect("data loads");
        let laws = cat.sound_changes.laws.iter().flat_map(|l| &l.rules);
        let rules = laws.chain(cat.allophony.rules.iter().map(|r| &r.rule));
        for r in rules {
            let said = rule(r, Tense::Past);
            assert!(!said.contains(['=', '@']), "{said}");
        }
    }
}
