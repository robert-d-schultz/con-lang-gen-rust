import re
def edit(path,subs):
    s=open(path,encoding='utf8',newline='').read()
    for t in subs:
        x,y=t[:2]; n=t[2] if len(t)>2 else 1
        assert s.count(x)==n,(path,s.count(x),x[:100]); s=s.replace(x,y)
    open(path,'w',encoding='utf8',newline='').write(s)
H='engine/src/history/'
s=open(H+'split.rs',encoding='utf8').read()
a=s.index("/// Some of a law's new sounds that keep company"); b=s.index("#[cfg(test)]")
s=s[:a]+'''/// The new sounds that a law made of one sound, or of several that it cannot
/// be taken apart by, and the rules that make them.
#[derive(Clone, Debug)]
pub(super) struct Part {
    pub rules: Vec<Rule>,
    pub back: BTreeMap<Segment, Segment>,
}

/// The parts of a split, each with what became of it.
#[derive(Clone, Debug, Default)]
pub(super) struct Parts {
    pub parts: Vec<(Part, SplitOutcome)>,
    /// Whether they are all the new sounds of the law, and were predictable
    /// by its own rules just after it.
    pub complete: bool,
}

/// The splits that a change made, which turned the words `before` into those
/// `after`, all allophonic so far: one for each sound that was split, since
/// [t͡s] may be as predictable as ever when [d͡z] no longer is. A sound that
/// was changed wherever it stood was shifted, not split, and is left out.
/// Where the rules cannot be taken apart by sound, there is one split of all.
pub(super) fn parts(
    rules: &[Rule],
    before: &[Vec<Unit>],
    after: &[Vec<Unit>],
    frame: Frame<'_>,
) -> Parts {
    let Some(back) = new_sounds(before, after) else {
        return Parts::default();
    };
    let complete = predictable(rules, &back, after, frame);
    let whole = |back| Part {
        rules: rules.to_vec(),
        back,
    };
    let sources: BTreeSet<Segment> = back.values().copied().collect();
    let of_source = |source: Segment| Part {
        rules: rules.iter().filter_map(|r| r.for_sound(source)).collect(),
        back: back
            .iter()
            .filter(|(_, from)| **from == source)
            .map(|(to, from)| (*to, *from))
            .collect(),
    };
    let mut parts: Vec<Part> = Vec::new();
    if sources.len() > 1 {
        parts = sources.iter().map(|s| of_source(*s)).collect();
        parts.retain(|p| predictable(&p.rules, &p.back, after, frame));
    }
    if complete && parts.len() < sources.len() {
        parts = vec![whole(back)];
    }
    let parts = parts.into_iter().map(|p| (p, SplitOutcome::Allophonic));
    Parts {
        parts: parts.collect(),
        complete,
    }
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

impl Parts {
    /// The whole law as one split, if all its new sounds may be allophones.
    pub fn whole(&self, rules: &[Rule]) -> Option<Part> {
        let allophonic = |o: &SplitOutcome| *o == SplitOutcome::Allophonic;
        let all = self.complete && self.parts.iter().all(|(_, o)| allophonic(o));
        (all && !self.parts.is_empty()).then(|| Part {
            rules: rules.to_vec(),
            back: self
                .parts
                .iter()
                .flat_map(|(p, _)| p.back.clone())
                .collect(),
        })
    }

    /// The splits for the record: the parts that came to the same are one.
    pub fn gathered(self) -> Vec<Split> {
        let mut out: Vec<Split> = Vec::new();
        for (part, outcome) in self.parts {
            let sounds = part.back.iter().map(|(&to, &from)| SoundPair { from, to });
            let allophonic = outcome == SplitOutcome::Allophonic;
            let rules = if allophonic { part.rules } else { Vec::new() };
            if let Some(s) = out.iter_mut().find(|s| s.outcome == outcome) {
                s.sounds.extend(sounds);
                s.rules.extend(rules);
            } else {
                out.push(Split {
                    sounds: sounds.collect(),
                    outcome,
                    lost: Vec::new(),
                    rules,
                });
            }
        }
        for s in &mut out {
            s.sounds.sort_by_key(|p| p.to);
        }
        out
    }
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
) -> Vec<Parts> {
    // Stage `s` follows change `s - 1`, which is law `s - inherited`.
    let law = |s: usize| s.checked_sub(inherited).filter(|&n| n > 0);
    let followed = |(k, rules): (usize, &&[Rule])| {
        let (Some(before), Some(after)) = (stages.get(k), stages.get(k + 1)) else {
            return Parts::default();
        };
        let mut found = parts(rules, before, after, frame);
        for (part, outcome) in &mut found.parts {
            let later = (0..).map(law).zip(stages).skip(k + 2);
            *outcome = part.outcome(later, frame);
        }
        found
    };
    laws.iter().enumerate().map(followed).collect()
}

'''+s[b:]
def r(x,y,n=1):
    global s
    assert s.count(x)==n,(s.count(x),x[:90]); s=s.replace(x,y)
r("all.into_iter().map(gathered).collect()","all.into_iter().map(Parts::gathered).collect()")
r("""        // Together, they are the work of the law.
        let s = run(&words, &[ASSIBILATION]);
        assert_eq!((s[0].len(), s[0][0].sounds.len()), (1, 2));
        assert!(s[0][0].rules.is_empty());
""","""        // Alike, they are one.
        let s = run(&words, &[ASSIBILATION]);
        assert_eq!((s[0].len(), s[0][0].sounds.len()), (1, 2));
""")
r("""    /// The map from each new sound back to its source.
    #[must_use]
    pub fn restore_map""","""    /// Whether the sounds are allophones in the daughter.
    #[must_use]
    pub fn is_allophonic(&self) -> bool {
        self.outcome == SplitOutcome::Allophonic
    }

    /// Whether they are all that the law made, and all allophones: the law
    /// is an allophonic rule of the daughter.
    #[must_use]
    pub fn is_whole_law(&self) -> bool {
        self.is_allophonic() && self.rules.is_empty()
    }

    /// The map from each new sound back to its source.
    #[must_use]
    pub fn restore_map""")
open(H+'split.rs','w',encoding='utf8',newline='').write(s)

s=open(H+'phonemicize.rs',encoding='utf8').read()
r("use std::collections::BTreeSet;","use std::collections::BTreeMap;")
r("use super::split::{self, Split, SplitOutcome};","use super::split::{self, Parts, Split, SplitOutcome};")
r("splits: Vec<Option<Split>>,","splits: Vec<Parts>,")
r("""/// their sources everywhere. The laws' splits go into the log. The words
""","""/// their sources everywhere. A law whose new sounds are all allophones is
/// one of the daughter's allophonic rules as it is; of another, only its
/// bearing on the sounds in question is. The laws' splits go into the log. The words
""")
a=s.index("    let mut kept = BTreeSet::new();"); b=s.index("    Settled {\n        from_parent,")
s=s[:a]+'''    // The rules of each change that are allophonic now.
    let mut kept: BTreeMap<usize, Vec<Rule>> = BTreeMap::new();
    let mut outcomes: Vec<Vec<Split>> = Vec::new();
    for (k, mut found) in splits.into_iter().enumerate().rev() {
        let rules = rules_of(k, log);
        if let Some(mut whole) = found.whole(&rules)
            && settled(&mut whole, state, now)
        {
            found.parts = vec![(whole, SplitOutcome::Allophonic)];
            let mut split = found.gathered();
            split.iter_mut().for_each(|s| s.rules.clear());
            outcomes.push(split);
            kept.insert(k, rules);
            continue;
        }
        for (part, outcome) in found.parts.iter_mut().rev() {
            if *outcome == SplitOutcome::Allophonic && !settled(part, state, now) {
                *outcome = SplitOutcome::Phonemic { after: None };
            }
        }
        let split = found.gathered();
        let own: Vec<Rule> = split.iter().flat_map(|s| s.rules.clone()).collect();
        if !own.is_empty() {
            kept.insert(k, own);
        }
        outcomes.push(split);
    }
    outcomes.reverse();
    let mut inherited = Vec::new();
    for (k, splits) in outcomes.into_iter().enumerate() {
        if k < n {
            inherited.push(InheritedAllophony {
                name: spoken[k].name.clone(),
                rule: spoken[k].rule.clone(),
                splits,
            });
        } else {
            log[k - n].splits = splits;
        }
    }
    let laws = kept.split_off(&n);
    let named = |name: &str, rule: Rule| AllophonicRule {
        name: name.to_owned(),
        rule,
    };
    let from_parent = kept
        .into_iter()
        .flat_map(|(k, rules)| rules.into_iter().map(move |r| named(&spoken[k].name, r)))
        .collect();
    // A law's rules that did anything, under the law's name.
    let works = |k: usize, r: &Rule| {
        let one = std::slice::from_ref(r);
        let mut words = stages[k].iter();
        words.any(|w| law_applied(one, w, then, true).is_some())
    };
    let mut from_laws = Vec::new();
    for (k, rules) in laws {
        let rules = rules.into_iter().filter(|r| works(k, r));
        from_laws.extend(rules.map(|r| named(&log[k - n].name, r)));
    }
'''+s[b:]
r('''/// The parent's allophonic rules that were not in the forms the branch
''','''/// Whether the new sounds of `part` are predictable in every word. If so,
/// they are mapped back to their sources everywhere, and only those that
/// were still said are left in it.
fn settled(part: &mut Part, state: &mut State<'_>, now: Frame<'_>) -> bool {
    let words = state.words();
    let plain: Vec<&[Unit]> = words.iter().map(|w| w.as_slice()).collect();
    if !split::predictable(&part.rules, &part.back, &plain, now) {
        return false;
    }
    let said = sounds_of(words.into_iter().flatten());
    state.restore(&part.back);
    part.back.retain(|to, _| said.contains(to));
    true
}

/// The parent's allophonic rules that were not in the forms the branch
''')
r("Parts, Split,","Part, Parts, Split,")
r("use super::form::{Unit, apply_law, law_applied};","use super::form::{Unit, apply_law, law_applied, sounds_of};")
open(H+'phonemicize.rs','w',encoding='utf8',newline='').write(s)

edit(H+'mod.rs',[
("""    /// For a law that made new sounds only in some surroundings, what
    /// became of them: allophones still, or phonemes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
}
""","""    /// For a law that made new sounds only in some surroundings, what
    /// became of them: allophones still, or phonemes. Those that fared
    /// alike are one split.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub splits: Vec<Split>,
}
"""),
("""impl SoundChange {
""","""impl SoundChange {
    /// Whether it made nothing but allophones.
    #[must_use]
    pub fn is_allophonic(&self) -> bool {
        self.splits.iter().any(Split::is_whole_law)
    }

    /// Whether it would change `word` in more than its allophones.
    fn would_change(&self, word: &[Unit], frame: Frame<'_>) -> bool {
        let Some(mut after) = form::law_applied(&self.rules, word, frame, true) else {
            return false;
        };
        let mut before = word.to_vec();
        for s in self.splits.iter().filter(|s| s.is_allophonic()) {
            let back = s.restore_map();
            split::restore(&mut before, &back);
            split::restore(&mut after, &back);
        }
        before != after
    }

"""),
("""    pub rule: Rule,
    pub split: Split,
}""","""    pub rule: Rule,
    /// What became of its new sounds; those that fared alike are one split.
    pub splits: Vec<Split>,
}

impl InheritedAllophony {
    /// Whether all its sounds are still allophones.
    #[must_use]
    pub fn is_allophonic(&self) -> bool {
        self.splits.iter().any(Split::is_whole_law)
    }
}"""),
("""            .filter_map(|c| c.split.as_ref())
            .chain(self.inherited.iter().rev().map(|i| &i.split))
            .filter(|s| s.outcome == SplitOutcome::Allophonic)
""","""            .flat_map(|c| &c.splits)
            .chain(self.inherited.iter().rev().flat_map(|i| &i.splits))
            .filter(|s| s.is_allophonic())
"""),
("            split: None,","            splits: Vec::new(),"),
("""    /// For each law or inherited rule whose new sounds are allophones in
    /// the daughter, latest first, the map from each new sound back to its source: the order in
    /// which to apply them""","""    /// For the new sounds of each law or inherited rule that are allophones
    /// in the daughter, latest first, the map from each back to its source: the order in
    /// which to apply them"""),
])
edit(H+'causes.rs',[
("""    /// What its first rule is as a cause; `None` if it only made sounds that
    /// are still allophones, which are none of the daughter's phonemes.
    pub cause: Option<Cause>,
""","""    /// What its first rule is as a cause; `None` if it only made sounds that
    /// are still allophones, which are none of the daughter's phonemes.
    pub cause: Option<Cause>,
    /// Those of its new sounds that are still allophones.
    pub allophones: BTreeSet<Segment>,
"""),
("use std::collections::BTreeMap;","use std::collections::{BTreeMap, BTreeSet};"),
("""        let mut note = |before: &[Unit], after: &[Unit], cause: Cause| {
            let after = by_source(after);
            for (p, seg) in by_source(before) {
                if after.get(&p) != Some(&seg)
""","""        let none = BTreeSet::new();
        let mut note = |before: &[Unit], after: &[Unit], cause, but: &BTreeSet<Segment>| {
            let after = by_source(after);
            for (p, seg) in by_source(before) {
                let now = after.get(&p);
                if now != Some(&seg)
                    && now.is_none_or(|s| !but.contains(s))
"""),
("note(&form, &next, Cause::Law { law, rule: r });","note(&form, &next, Cause::Law { law, rule: r }, &step.allophones);"),
("Some(cause) => note(&form, &next, cause),","Some(cause) => note(&form, &next, cause, &step.allophones),"),
("note(&form, after, Cause::Sporadic);","note(&form, after, Cause::Sporadic, &none);"),
("""                cause: Some(Cause::Law { law, rule: 0 }),
""","""                cause: Some(Cause::Law { law, rule: 0 }),
                allophones: BTreeSet::new(),
"""),
])
edit(H+'evolve.rs',[
("            split: None,","            splits: Vec::new(),"),
("""                .filter_map(|c| c.split.as_ref())
                .chain(history.inherited.iter().rev().map(|i| &i.split))
""","""                .flat_map(|c| &c.splits)
                .chain(history.inherited.iter().rev().flat_map(|i| &i.splits))
"""),
("""    // An allophone that a law left behind is not in a borrowed phoneme.
    let lasting = |c: &SoundChange| {
        let split = c.split.as_ref();
        split.is_none_or(|s| s.outcome != SplitOutcome::Allophonic)
    };
""",""),
("""            .filter(|(_, l)| if late { l.epoch < c.epoch } else { lasting(l) })
            .filter(|(_, l)| form::law_applied(&l.rules, &word, frame, true).is_some())
""","""            .filter(|(_, l)| !late || l.epoch < c.epoch)
            // An allophone that a law left behind is not in a borrowed phoneme.
            .filter(|(_, l)| match late {
                true => form::law_applied(&l.rules, &word, frame, true).is_some(),
                false => l.would_change(&word, frame),
            })
"""),
(""") -> Vec<Option<Split>> {
    let own""",""") -> Vec<Parts> {
    let own"""),
("""    if splits.iter().take(spoken.len()).any(Option::is_none) {
""","""    let mut own = splits.iter().take(spoken.len());
    if own.any(|s| s.parts.is_empty()) {
"""),
("""            *s = s.take().or(all);
""","""            if s.parts.is_empty() {
                *s = all;
            }
"""),
("""        i.split.note_lost(inventory, &since(k));
""","""        for s in &mut i.splits {
            s.note_lost(inventory, &since(k));
        }
"""),
("""        if let Some(s) = &mut c.split {
""","""        for s in &mut c.splits {
"""),
("""    let phonemic = |s: &Split| s.outcome != SplitOutcome::Allophonic;
    let own""","""    let allophones = |splits: &[Split]| {
        let still = splits.iter().filter(|s| s.is_allophonic());
        still.flat_map(|s| &s.sounds).map(|p| p.to).collect()
    };
    let own"""),
("""        let at = inherited.iter().position(|i| i.rule == r.rule);
""","""        let at = inherited.iter().position(|i| i.rule == r.rule);
        let splits = at.map_or(&[][..], |k| &inherited[k].splits);
"""),
("""                .filter(|&k| phonemic(&inherited[k].split))
                .map(causes::Cause::Inherited),
""","""                .filter(|&k| !inherited[k].is_allophonic())
                .map(causes::Cause::Inherited),
            allophones: allophones(splits),
"""),
("""        cause: c
            .split
            .as_ref()
            .is_none_or(phonemic)
            .then_some(causes::Cause::Law { law, rule: 0 }),
""","""        cause: (!c.is_allophonic()).then_some(causes::Cause::Law { law, rule: 0 }),
        allophones: allophones(&c.splits),
"""),
])
edit(H+'state/mod.rs',[
("""        if let Some(back) = split::new_sounds(&before, &self.lexemes)
            && split::predictable(rules, &back, &self.lexemes, word)
        {
            self.allophony.push((rules.to_vec(), back));
        }
""","""        let made = split::parts(rules, &before, &self.lexemes, word).parts;
        let made = made.into_iter().map(|(p, _)| (p.rules, p.back));
        self.allophony.extend(made);
"""),
("""/// A change that made allophones: its rules, and the map from each new
/// sound back to its source.
""","""/// What made allophones: a change, or its bearing on one sound; its rules,
/// and the map from each new sound back to its source.
"""),
])
