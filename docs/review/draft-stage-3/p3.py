exec(open('../p1.py',encoding='utf8').read().split("sub('engine")[0])
sub('engine/src/phonology/rule.rs',[
("""    /// Whether the target or environment mentions stress.
    #[must_use]
    pub fn mentions_stress""","""    /// The rule as it bears on one sound alone, which it calls by its name;
    /// `None` if it leaves that sound as it is.
    #[must_use]
    pub fn for_sound(&self, sound: Segment) -> Option<Self> {
        let Target::Pattern(pattern) = &self.target else {
            return None;
        };
        if !pattern.matches(sound) {
            return None;
        }
        let target = match pattern {
            // A name says nothing of stress and tone.
            Pattern::Class(c) if pattern.mentions_stress() || pattern.mentions_tone() => {
                Pattern::Class(c.of_sound(sound))
            }
            _ => Pattern::Segment(sound),
        };
        let output = match (&self.output, self.context_free_effect(sound)) {
            (Output::Edits(edits), Some(Some(to))) if edits.iter().all(Edit::is_plain) => {
                Output::Segment(to)
            }
            (output, _) => output.clone(),
        };
        Some(Self {
            target: Target::Pattern(target),
            output,
            ..self.clone()
        })
    }

    /// Whether the target or environment mentions stress.
    #[must_use]
    pub fn mentions_stress"""),
("""/// The left-hand side of a rule.
""","""impl Edit {
    /// Whether it changes the sound itself, and the same way everywhere.
    const fn is_plain(&self) -> bool {
        !matches!(self, Self::Copy(..) | Self::Set(FeatureSpec::Tone(_)))
    }
}

/// The left-hand side of a rule.
"""),
("""    /// Whether any spec is a stress condition.
    #[must_use]
    pub fn mentions_stress(&self) -> bool {
        self.0""","""    /// The class with but one of its vowels left in it.
    #[must_use]
    fn of_sound(&self, sound: Segment) -> Self {
        let mut specs = self.0.clone();
        if let Segment::Vowel(v) = sound {
            let own = [
                FeatureSpec::Height(v.height),
                FeatureSpec::Backness(v.backness),
                FeatureSpec::Binary(Binary::Round, v.rounded),
                FeatureSpec::Binary(Binary::Nasal, v.nasal),
                FeatureSpec::Binary(Binary::Long, v.long),
            ];
            specs.extend(own.into_iter().filter(|s| !self.0.contains(s)));
        }
        Self(specs)
    }

    /// Whether any spec is a stress condition.
    #[must_use]
    pub fn mentions_stress(&self) -> bool {
        self.0"""),
("""    #[test]
    fn a_pair_can_ask_for_stress_and_tone() {""","""    #[test]
    fn a_rule_can_be_narrowed_to_one_sound() {
        let of = |rule: &str, sound: &str| {
            let rule: Rule = rule.parse().expect("parses");
            let sound = crate::phonology::ipa::parse_segment(sound).expect("parses");
            rule.for_sound(sound).map(|r| r.to_string())
        };
        let assibilation = "[place=alveolar manner=stop] > [+delrel] / _ i";
        assert_eq!(of(assibilation, "t").as_deref(), Some("t > t͡s / _ i"));
        assert_eq!(of(assibilation, "k"), None);
        let nasals = "[+nasal -syllabic] > [place=@next] / _ [-sonorant]";
        assert_eq!(
            of(nasals, "n").as_deref(),
            Some("n > [place=@next] / _ [-sonorant]")
        );
        let stressed = "[+syllabic +main -long] > [+long] / _ C V";
        assert_eq!(
            of(stressed, "a").as_deref(),
            Some(
                "[+syllabic +main -long height=open backness=central -round -nasal] > aː / _ C V"
            )
        );
    }

    #[test]
    fn a_pair_can_ask_for_stress_and_tone() {"""),
])
s=open('engine/src/history/split.rs',encoding='utf8').read()
a=s.index("/// Follows each change that made new sounds"); b=s.index("#[cfg(test)]")
new='''/// Some of a law's new sounds that keep company in what becomes of them, and
/// the rules that make them.
pub(super) struct Part {
    pub rules: Vec<Rule>,
    pub back: BTreeMap<Segment, Segment>,
    /// Whether these are all the sounds that the law made.
    pub whole: bool,
}

/// The splits that a change made, which turned the words `before` into those
/// `after`: one for each sound that was split, since [t͡s] may be as
/// predictable as ever when [d͡z] no longer is. A sound that was changed
/// wherever it stood was shifted, not split, and is left out. Where the
/// rules cannot be taken apart by sound, there is one split of all.
pub(super) fn parts(
    rules: &[Rule],
    before: &[Vec<Unit>],
    after: &[Vec<Unit>],
    frame: Frame<'_>,
) -> Vec<Part> {
    let Some(back) = new_sounds(before, after) else {
        return Vec::new();
    };
    let all = predictable(rules, &back, after, frame);
    let sources: BTreeSet<Segment> = back.values().copied().collect();
    let of_source = |source: Segment| Part {
        rules: rules.iter().filter_map(|r| r.for_sound(source)).collect(),
        back: back
            .iter()
            .filter(|(_, from)| **from == source)
            .map(|(to, from)| (*to, *from))
            .collect(),
        whole: false,
    };
    let mut parts: Vec<Part> = Vec::new();
    if sources.len() > 1 {
        parts = sources.into_iter().map(of_source).collect();
        let made = parts.len();
        parts.retain(|p| predictable(&p.rules, &p.back, after, frame));
        if all && parts.len() < made {
            parts.clear();
        }
    }
    if parts.is_empty() && all {
        parts.push(Part {
            rules: rules.to_vec(),
            back,
            whole: true,
        });
    }
    parts
}

impl Part {
    /// What becomes of the sounds in the `later` stages, each with the law
    /// that led to it. The last one decides: a sound that a law made
    /// unpredictable is an allophone again if another law restores the order.
    fn outcome<'a>(
        &self,
        later: impl Iterator<Item = (Option<usize>, &'a Vec<Vec<Unit>>)>,
        frame: Frame<'_>,
    ) -> SplitOutcome {
        let mut phonemic: Option<Option<usize>> = None;
        for (law, stage) in later {
            if !occurs(&self.back, stage) {
                if phonemic.is_none() {
                    return SplitOutcome::Lost { after: law };
                }
                break;
            }
            if predictable(&self.rules, &self.back, stage, frame) {
                phonemic = None;
            } else {
                phonemic.get_or_insert(law);
            }
        }
        phonemic.map_or(SplitOutcome::Allophonic, |after| SplitOutcome::Phonemic {
            after,
        })
    }
}

/// Puts the splits of one law that came to the same together, in the order
/// of their new sounds. Those left alone are the work of the whole law.
pub(super) fn gathered(parts: Vec<(Part, SplitOutcome)>) -> Vec<Split> {
    let whole = parts.iter().any(|(p, _)| p.whole);
    let mut out: Vec<Split> = Vec::new();
    for (part, outcome) in parts {
        let sounds = part.back.iter().map(|(&to, &from)| SoundPair { from, to });
        let rules = if part.whole { Vec::new() } else { part.rules };
        match out.iter_mut().find(|s| s.outcome == outcome) {
            Some(s) => {
                s.sounds.extend(sounds);
                s.rules.extend(rules);
            }
            None => out.push(Split {
                sounds: sounds.collect(),
                outcome,
                lost: Vec::new(),
                rules,
            }),
        }
    }
    for s in &mut out {
        s.sounds.sort_by_key(|p| p.to);
        if whole || s.outcome != SplitOutcome::Allophonic {
            s.rules.clear();
        }
    }
    out
}

/// Follows each change that made new sounds in some surroundings through
/// the later stages of the lexicon (`stages[0]` before any change,
/// `stages[k + 1]` after change `k`). The first `inherited` changes are the
/// parent's allophonic rules; the rest are the laws, which outcomes number
/// from 1. The outcomes are provisional: the caller confirms an allophonic
/// one against every word, not just the lexemes.
pub(super) fn follow(
    laws: &[&[Rule]],
    stages: &[Vec<Vec<Unit>>],
    inherited: usize,
    frame: Frame<'_>,
) -> Vec<Vec<(Part, SplitOutcome)>> {
    // Stage `s` follows change `s - 1`, which is law `s - inherited`.
    let law = |s: usize| s.checked_sub(inherited).filter(|&n| n > 0);
    let followed = |(k, rules): (usize, &&[Rule])| {
        let (Some(before), Some(after)) = (stages.get(k), stages.get(k + 1)) else {
            return Vec::new();
        };
        let later = || (0..).map(law).zip(stages).skip(k + 2);
        let parts = parts(rules, before, after, frame).into_iter();
        parts
            .map(|p| {
                let outcome = p.outcome(later(), frame);
                (p, outcome)
            })
            .collect()
    };
    laws.iter().enumerate().map(followed).collect()
}

'''
s=s[:a]+new+s[b:]
def r(x,y,n=1):
    global s
    assert s.count(x)==n,(s.count(x),x[:90]); s=s.replace(x,y)
r("use std::collections::BTreeMap;","use std::collections::{BTreeMap, BTreeSet};")
r("""//! the ə stands for, so it is a phoneme, with a restricted distribution.
""","""//! the ə stands for, so it is a phoneme, with a restricted distribution.
//!
//! Each sound that a law splits is judged by itself, and by the words the
//! branch ends with: what a law has made unpredictable another may make
//! predictable again.
""")
r("""/// A law's new sounds and what became of them.
""","""/// New sounds of a law that fared alike, and what became of them.
""")
r("""    pub lost: Vec<LostSound>,
}
""","""    pub lost: Vec<LostSound>,
    /// The rules that make them, where they are allophones and other sounds
    /// that the law changed are not. Empty if the law's own rules do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
}
""")
r("""    /// The stages of `words` through `laws`, and the splits found.
    fn run(words: &[&str], laws: &[&str]) -> Vec<Option<Split>> {""","""    /// The splits found in the stages of `words` through `laws`.
    fn run(words: &[&str], laws: &[&str]) -> Vec<Vec<Split>> {""")
r("""        follow(&laws, &stages, 0, WORD_EDGES)
""","""        let all = follow(&laws, &stages, 0, WORD_EDGES);
        all.into_iter().map(gathered).collect()
""")
r("""s[0].as_ref().expect("a split")""","""s[0].first().expect("a split")""",4)
r("vec![None]","vec![vec![]]",3)
r("""    #[test]
    fn a_new_sound_changed_again""","""    /// The laws of a language that assibilates /t/ and /d/ before i.
    const ASSIBILATION: &str = "[place=alveolar manner=stop] > [+delrel] / _ i";

    #[test]
    fn each_sound_is_judged_by_itself() {
        let words = ["tika", "taku", "dika", "daku", "ɡiku", "ɡuku"];
        // New d before i makes [d͡z] unpredictable, and leaves [t͡s] as it was.
        let s = run(&words, &[ASSIBILATION, "ɡ > d / _ i"]);
        let [ts, dz] = &s[0][..] else {
            panic!("{:?}", s[0]);
        };
        assert_eq!(ts.sounds[0].to, seg("t͡s"));
        assert_eq!(ts.outcome, SplitOutcome::Allophonic);
        assert_eq!(ts.rules, ["t > t͡s / _ i".parse().expect("parses")]);
        assert_eq!(dz.sounds[0].to, seg("d͡z"));
        assert_eq!(dz.outcome, SplitOutcome::Phonemic { after: Some(2) });
        // Together, they are the work of the law.
        let s = run(&words, &[ASSIBILATION]);
        assert_eq!((s[0].len(), s[0][0].sounds.len()), (1, 2));
        assert!(s[0][0].rules.is_empty());
    }

    #[test]
    fn the_last_stage_decides() {
        // New u before i makes [y] unpredictable, until it is gone again.
        let words = ["kuti", "kuta", "koti", "puma"];
        let s = run(&words, &[UMLAUT, "o > u / _ C i"]);
        assert_eq!(s[0][0].outcome, SplitOutcome::Phonemic { after: Some(2) });
        let s = run(&words, &[UMLAUT, "o > u / _ C i", "u > y / _ C i"]);
        assert_eq!(s[0][0].outcome, SplitOutcome::Allophonic);
    }

    #[test]
    fn a_new_sound_changed_again""")
open('engine/src/history/split.rs','w',encoding='utf8',newline='').write(s)
