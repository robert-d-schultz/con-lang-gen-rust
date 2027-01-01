//! The surroundings of a rule in a few plain words, as "between vowels" or
//! "before front vowels", for tables with no room for the notation.

use conlang_engine::phonology::rule::{EnvItem, FeatureSpec, NaturalClass, Pattern, Rule, Target};
use conlang_engine::phonology::segment::{Backness, Binary, Height, Manner, Place, Secondary};

/// The feature specs of a class not yet put into words.
struct Specs(Vec<FeatureSpec>);

impl Specs {
    fn take(&mut self, spec: FeatureSpec) -> bool {
        let before = self.0.len();
        self.0.retain(|s| *s != spec);
        self.0.len() < before
    }

    fn has(&mut self, feature: Binary, value: bool) -> bool {
        self.take(FeatureSpec::Binary(feature, value))
    }
}

/// The class in the plural, as "voiceless stops"; `None` if there is no
/// short name for it.
fn plural(class: &NaturalClass) -> Option<String> {
    use Binary as B;
    use FeatureSpec as F;
    let mut specs = Specs(class.0.clone());
    let mut words: Vec<&str> = Vec::new();
    let vowel = specs.has(B::Syllabic, true);
    let consonant = specs.has(B::Syllabic, false);
    for (spec, word) in [
        (F::MainStress(true), "stressed"),
        (F::Stress(true), "stressed"),
        (F::Stress(false), "unstressed"),
        (F::Binary(B::Long, true), "long"),
        (F::Binary(B::Voice, true), "voiced"),
        (F::Binary(B::Voice, false), "voiceless"),
        (F::Secondary(Secondary::Palatalized), "palatalized"),
        (F::Place(Place::Palatal), "palatal"),
        (F::Place(Place::Uvular), "uvular"),
        (F::Place(Place::Glottal), "glottal"),
    ] {
        if specs.take(spec) {
            words.push(word);
        }
    }
    let noun = if vowel {
        for (spec, word) in [
            (F::Binary(B::Long, false), "short"),
            (F::Binary(B::Nasal, true), "nasal"),
            (F::Binary(B::Nasal, false), "oral"),
            (F::Binary(B::High, true), "high"),
            (F::Height(Height::CloseMid), "close-mid"),
            (F::Height(Height::OpenMid), "open-mid"),
            (F::Binary(B::Low, true), "low"),
            (F::Binary(B::Front, true), "front"),
            (F::Binary(B::Back, true), "back"),
            (F::Backness(Backness::Front), "front"),
            (F::Binary(B::Round, true), "rounded"),
            (F::Binary(B::Round, false), "unrounded"),
        ] {
            if specs.take(spec) {
                words.push(word);
            }
        }
        "vowels"
    } else {
        // The specs that only keep out glides, vowels or long consonants go
        // without saying beside a noun that means nearly as much.
        specs.has(B::Long, false);
        let consonantal = specs.has(B::Consonantal, true);
        let sonorant = specs.has(B::Sonorant, true);
        if specs.has(B::Nasal, true) || specs.take(F::Manner(Manner::Nasal)) {
            "nasals"
        } else if sonorant && consonantal && specs.has(B::Nasal, false) {
            "liquids"
        } else if sonorant {
            "sonorants"
        } else if specs.take(F::Manner(Manner::Stop)) {
            "stops"
        } else if specs.has(B::Sonorant, false) {
            let stop = specs.has(B::Continuant, false);
            let unreleased = specs.has(B::DelayedRelease, false);
            if stop && unreleased {
                "stops"
            } else if stop {
                "stops and affricates"
            } else if specs.has(B::Continuant, true) {
                "fricatives"
            } else {
                "obstruents"
            }
        } else if specs.has(B::Strident, true) {
            specs.has(B::Continuant, true);
            "sibilants"
        } else if consonant || consonantal || !words.is_empty() {
            "consonants"
        } else {
            return None;
        }
    };
    words.push(noun);
    specs.0.is_empty().then(|| words.join(" "))
}

fn name(p: &Pattern) -> Option<String> {
    match p {
        Pattern::Segment(s) => Some(format!("\\ipa{{{s}}}")),
        Pattern::Class(c) => plural(c),
    }
}

/// Whether the item is any vowel, or any consonant.
fn is_any(item: &EnvItem, vowel: bool) -> bool {
    let noun = if vowel { "vowels" } else { "consonants" };
    matches!(item, EnvItem::Pattern(p) if name(p).as_deref() == Some(noun))
}

/// One side of the environment: `Some("")` if it is empty, `None` if it
/// cannot be put shortly. `items` go outwards from the sound.
fn side(items: &[&EnvItem], (edge, beside): (&str, &str)) -> Option<String> {
    use EnvItem::{Boundary, Distance, Pattern as Is, Syllable};
    Some(match items {
        [] => String::new(),
        [Boundary] => edge.to_owned(),
        [Syllable] => format!("{edge} in a syllable"),
        [Is(p)] => format!("{beside} {}", name(p)?),
        [Is(p), Boundary] => {
            let place = if edge == "finally" {
                "final"
            } else {
                "initial"
            };
            format!("{beside} {place} {}", name(p)?)
        }
        // Vowel harmony, across any number of syllables and across one: umlaut.
        [Distance, Is(p)] => format!("{beside} a syllable with {}", name(p)?),
        [near, Is(p)] if is_any(near, false) && !is_any(items[1], true) => {
            format!("{beside} a syllable with {}", name(p)?)
        }
        [Is(p), far] if is_any(far, true) => format!("{beside} {}", name(p)?),
        _ => return None,
    })
}

/// Where the rule applies, or `None` if it has no surroundings or they
/// cannot be told in a few words.
#[must_use]
pub fn phrase(rule: &Rule) -> Option<String> {
    let right: Vec<&EnvItem> = rule.right.iter().collect();
    let left: Vec<&EnvItem> = rule.left.iter().rev().collect();
    let own = match &rule.target {
        Target::Pattern(Pattern::Class(c)) => {
            let has = |s| c.0.contains(&s);
            if has(FeatureSpec::Stress(false)) {
                "unstressed"
            } else if has(FeatureSpec::Stress(true)) || has(FeatureSpec::MainStress(true)) {
                "stressed"
            } else {
                ""
            }
        }
        _ => "",
    };
    let before = side(&left, ("initially", "after"))?;
    let after = side(&right, ("finally", "before"))?;
    // The same on both sides.
    let same = before
        .strip_prefix("after ")
        .filter(|x| after.strip_prefix("before ") == Some(x));
    let between = same.map(|x| format!("between {x}"));
    // A vowel on one side goes without saying beside anything but the start
    // of the word.
    let parts = if let Some(between) = &between {
        vec![own, between.as_str()]
    } else if before == "after vowels" && !after.is_empty() {
        vec![own, after.as_str()]
    } else if after == "before vowels" && !before.is_empty() && before != "initially" {
        vec![own, before.as_str()]
    } else {
        vec![own, before.as_str(), after.as_str()]
    };
    let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// The surroundings of rules that did the same thing, as "before nasals or
/// finally"; `None` if one cannot be told or there are too many.
#[must_use]
pub fn phrase_all(rules: &[&Rule]) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for r in rules {
        let p = phrase(r)?;
        if !parts.contains(&p) {
            parts.push(p);
        }
    }
    (1..=2).contains(&parts.len()).then(|| parts.join(" or "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surroundings_are_put_in_words() {
        let say = |rule: &str| phrase(&rule.parse().expect("rule parses"));
        for (rule, words) in [
            ("p > b / V _ V", "between vowels"),
            ("[-sonorant] > [-voice] / _ #", "finally"),
            ("h > Ø / # _", "initially"),
            ("h > Ø / V _ #", "finally"),
            ("k > t͡ʃ / _ [+front +syllabic]", "before front vowels"),
            ("p > f / # _ V", "initially before vowels"),
            (
                "V > [+nasal] / _ [+nasal -syllabic] #",
                "before final nasals",
            ),
            ("[+syllabic -stress] > ə / _ #", "unstressed finally"),
            ("t > tʲ / _ j", "before \\ipa{j}"),
            (
                "V > [backness=front] / _ C [+syllabic +high +front]",
                "before a syllable with high front vowels",
            ),
            (
                "o > ɔ / [+syllabic height=open_mid] … _",
                "after a syllable with open-mid vowels",
            ),
            ("t > d / [+nasal -syllabic] _", "after nasals"),
            // Syncope.
            ("V > Ø / V C _ C V", "between consonants"),
            ("t > d / [+sonorant -syllabic] _", "after sonorants"),
            ("p > pː / V _ j", "before \\ipa{j}"),
            ("C > Ø / # C _ V", "after initial consonants"),
        ] {
            assert_eq!(say(rule).as_deref(), Some(words), "{rule}");
        }
        assert_eq!(say("p > b"), None);
        assert_eq!(say("V > Ø / V C C _"), None);
        let both: Vec<Rule> = ["V > [+long] / _ h C V", "h > Ø / _ C", "h > Ø / _ #"]
            .iter()
            .map(|r| r.parse().expect("rule parses"))
            .collect();
        assert_eq!(phrase_all(&[&both[0]]), None);
        let got = phrase_all(&[&both[1], &both[2], &both[2]]);
        assert_eq!(got.as_deref(), Some("before consonants or finally"));
    }
}
