def edit(path,subs):
    s=open(path,encoding='utf8',newline='').read()
    for t in subs:
        x,y=t[:2]; n=t[2] if len(t)>2 else 1
        assert s.count(x)==n,(path,s.count(x),x[:100]); s=s.replace(x,y)
    open(path,'w',encoding='utf8',newline='').write(s)
H='engine/src/history/'
edit(H+'split.rs',[
("""        let allophonic = |o: &SplitOutcome| *o == SplitOutcome::Allophonic;
        let all = self.complete && self.parts.iter().all(|(_, o)| allophonic(o));
""","""        let all = self.complete && self.parts.iter().all(|(_, o)| o.is_here());
"""),
("    /// The whole law as one split, if all its new sounds may be allophones.","    /// The whole law as one split, if all its new sounds are still there."),
("""/// A new sound that became a phoneme and then disappeared.
""","""impl SplitOutcome {
    /// Whether the sounds were not changed again.
    pub(super) const fn is_here(self) -> bool {
        !matches!(self, Self::Lost { .. })
    }
}

/// A new sound that became a phoneme and then disappeared.
"""),
])
edit(H+'phonemicize.rs',[
("""            if *outcome == SplitOutcome::Allophonic && !settled(part, state, now) {
                *outcome = SplitOutcome::Phonemic { after: None };
            }
""","""            if outcome.is_here() && settled(part, state, now) {
                *outcome = SplitOutcome::Allophonic;
            } else if *outcome == SplitOutcome::Allophonic {
                *outcome = SplitOutcome::Phonemic { after: None };
            }
"""),
("""/// change: the parent's rules in `spoken`, then the laws in `log`. Each
/// split still allophonic in the lexemes is checked against every word,
/// latest change first; if it holds, its new sounds are mapped back to
/// their sources everywhere.""","""/// change: the parent's rules in `spoken`, then the laws in `log`. Each
/// split is checked against every word, latest change first; if its new
/// sounds are predictable, they are mapped back to their sources
/// everywhere. What a later allophone had hidden may show again by this, so
/// those that the lexemes called phonemes are checked too."""),
("""/// Whether the new sounds of `part` are predictable in every word. If so,
""","""/// Whether the new sounds of `part` are said and predictable in every word. If so,
"""),
("""    if !split::predictable(&part.rules, &part.back, &plain, now) {
""","""    if !split::occurs(&part.back, words.iter().copied()) || !split::predictable(&part.rules, &part.back, &plain, now)
    {
"""),
])
edit('engine/tests/families/invariants.rs',[
("use conlang_engine::history::{History, replay};","use conlang_engine::history::{History, Split, replay};"),
("""#[test]
fn every_branch_has_sound_changes() {""","""/// No phoneme that a law made is predictable: mapped back to its source in
/// every word and run through the law again, it does not come out the same.
#[test]
fn split_phonemes_cannot_be_predicted() {
    use conlang_engine::history::SplitOutcome;
    use conlang_engine::phonology::allophony::{AllophonicRule, surface};
    for (seed, record) in records().iter().enumerate() {
        for node in nodes(&record.root).into_iter().skip(1) {
            let sounds = &node.language.phonology;
            let lexemes = node.language.lexicon.lexemes.iter().map(|l| &l.form);
            let cells = node.language.grammar.paradigms.iter();
            let cells = cells.flat_map(|p| &p.cells).flat_map(|c| &c.words);
            let words: Vec<&Word> = lexemes.chain(cells).collect();
            let history = node.history.as_ref().expect("history");
            for c in &history.sound_changes {
                let phonemic = |s: &&Split| matches!(s.outcome, SplitOutcome::Phonemic { .. });
                let made = c.splits.iter().filter(phonemic).flat_map(|s| &s.sounds);
                let mut of: BTreeMap<Segment, BTreeSet<Segment>> = BTreeMap::new();
                for p in made {
                    of.entry(p.from).or_default().insert(p.to);
                }
                for (from, to) in of {
                    let rules = c.rules.iter().filter_map(|r| r.for_sound(from));
                    let rules: Vec<AllophonicRule> = rules
                        .map(|rule| AllophonicRule {
                            name: c.name.clone(),
                            rule,
                        })
                        .collect();
                    let again = |w: &&&Word| {
                        let mut back = (**w).clone();
                        for syl in &mut back.syllables {
                            let margins = syl.onset.iter_mut().chain(&mut syl.coda);
                            for s in margins.chain([&mut syl.nucleus]) {
                                if to.contains(s) {
                                    *s = from;
                                }
                            }
                        }
                        let said =
                            surface(&rules, &sounds.phonotactics, &sounds.prosody, &back);
                        said.segments() == w.segments()
                    };
                    let has = |of: &dyn Fn(&Segment) -> bool| {
                        words.iter().any(|w| w.segments().iter().any(of))
                    };
                    if !has(&|s| to.contains(s)) || !has(&|s| *s == from) {
                        continue;
                    }
                    assert!(
                        !words.iter().all(|w| again(&w)),
                        "seed {seed} {}: {to:?} of {} is an allophone",
                        node.id,
                        c.name
                    );
                }
            }
        }
    }
}

#[test]
fn every_branch_has_sound_changes() {"""),
])
