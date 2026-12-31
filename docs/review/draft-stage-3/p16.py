exec(open('../p1.py',encoding='utf8').read().split("sub('engine")[0])
sub('engine/src/history/sporadic.rs',[
("""    (0..units.len()).find_map(|i| {
        let j = (i + 2..units.len()).find(|&j| fits(units[i].seg, units[j].seg))?;
        let apart = units[i + 1..j].iter().any(|u| u.seg.is_vowel());
        apart.then_some((i, j))
    })""","""    (0..units.len()).find_map(|i| {
        let vowel = (i + 1..units.len()).find(|&v| units[v].seg.is_vowel())?;
        let j = (vowel + 1..units.len()).find(|&j| fits(units[i].seg, units[j].seg))?;
        Some((i, j))
    })"""),
("""        assert_eq!(struck(kind(true), "ar.ra").as_deref(), None);
""","""        assert_eq!(struck(kind(true), "ar.ra").as_deref(), None);
        // The nearest is in the same cluster, but there is another beyond.
        assert_eq!(struck(kind(false), "ar.tra.ra").as_deref(), Some("artrala"));
        assert_eq!(struck(kind(false), "artr.ar").as_deref(), Some("artral"));
"""),
])
sub('engine/src/phonology/rule.rs',[
("""        let target = matches!(&self.target, Target::Pattern(p) if p.mentions_tone());
        let around = |e: &EnvItem| matches!(e, EnvItem::Pattern(p) if p.mentions_tone());
        target || self.sets_tone()""","""        let around = |e: &EnvItem| matches!(e, EnvItem::Pattern(p) if p.mentions_tone());
        self.target.has(Pattern::mentions_tone)
            || self.sets_tone()"""),
("""            || self.mentions_stress()
            || matches!(&self.target, Target::Pattern(p) if p.mentions_tone())
""","""            || self.mentions_stress()
            || self.target.has(Pattern::mentions_tone)
"""),
("""        let target = match &self.target {
            Target::Nothing => false,
            Target::Pattern(p) => p.mentions_stress(),
            Target::Pair(a, b) => a.mentions_stress() || b.mentions_stress(),
        };
        target
            || self""","""        self.target.has(Pattern::mentions_stress)
            || self"""),
("""/// The right-hand side of a rule.
""","""impl Target {
    /// Whether any of what it matches is of a kind.
    fn has(&self, of_kind: impl Fn(&Pattern) -> bool) -> bool {
        match self {
            Self::Nothing => false,
            Self::Pattern(p) => of_kind(p),
            Self::Pair(a, b) => of_kind(a) || of_kind(b),
        }
    }
}

/// The right-hand side of a rule.
"""),
("""    #[test]
    fn deletions_apply_from_left_to_right() {""","""    #[test]
    fn a_pair_can_ask_for_stress_and_tone() {
        let rule = |s: &str| s.parse::<Rule>().expect("parses");
        let plain = rule("V r > 2 1");
        assert!(!plain.is_conditioned() && !plain.mentions_tone());
        for tonal in ["[+syllabic tone=high] r > 2 1", "r [+syllabic tone=none] > 2 1"] {
            assert!(rule(tonal).mentions_tone() && rule(tonal).is_conditioned());
        }
        let stressed = rule("r [+syllabic -stress] > 2 1");
        assert!(stressed.is_conditioned() && !stressed.mentions_tone());
    }

    #[test]
    fn deletions_apply_from_left_to_right() {"""),
])
