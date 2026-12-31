import sys; sys.path.insert(0,'..')
exec(open('../p1.py',encoding='utf8').read().split("sub('engine")[0])
sub('engine/src/history/form.rs',[
("""    #[test]
    fn deleting_the_stressed_vowel_takes_stress_with_it() {
        let rule: Rule = "[+syllabic +stress] > Ø".parse().expect("parses");
        let w = word("ka.ˈti.ra");
        let after = apply_law(&[rule], &units_of(&w, 0), WORD_EDGES, true);
        let out = loose_word(&after, &base()).expect("has vowels");
        assert_eq!(out.to_string(), "ka.tra");
        assert_eq!(out.stress, None);
    }
""","""    #[test]
    fn a_lost_vowel_leaves_its_stress_to_the_nearest() {
        let show = |rule: &str, w: &str| {
            let rule: Rule = rule.parse().expect("parses");
            let after = apply_law(&[rule], &units_of(&word(w), 0), WORD_EDGES, true);
            loose_word(&after, &base()).expect("has vowels").to_string()
        };
        let elision = "V > Ø / _ V";
        assert_eq!(show(elision, "be.ˈka.o"), "be.ˈko");
        // The heir is lost in its turn, and hands the stress on.
        assert_eq!(show(elision, "be.ˈka.i.o"), "be.ˈko");
        assert_eq!(show("V > Ø / _ #", "ka.ta.ˈi"), "ka.ˈta");
        assert_eq!(show("i > Ø", "ka.ˈti.ra"), "ka.ˈtra");
        assert_eq!(show("i > Ø", "ˈka.ti.ra"), "ˈka.tra");
    }
"""),
("""    proptest::proptest! {
        /// Easing leaves""","""    proptest::proptest! {
        /// Each word has one stressed vowel, whatever law has been at it.
        #[test]
        fn no_law_leaves_a_word_without_stress(
            word in "[ptkʔhslrmnjwaiueoə]{1,9}",
            place in 0..9_usize,
        ) {
            static LAWS: std::sync::OnceLock<Vec<Vec<Rule>>> = std::sync::OnceLock::new();
            let laws = LAWS.get_or_init(|| {
                let cat = crate::data::Catalogue::load_default().expect("data loads");
                cat.sound_changes.laws.into_iter().map(|l| l.rules).collect()
            });
            let segs = crate::phonology::ipa::parse_segments(&word).expect("parses");
            let mut units = units_of_segments(&segs, 0);
            let vowels = segs.iter().filter(|s| s.is_vowel()).count();
            proptest::prop_assume!(vowels > 0);
            if let Some(u) = units.iter_mut().filter(|u| u.seg.is_vowel()).nth(place % vowels) {
                u.stressed = true;
            }
            for law in laws {
                let after = apply_law(law, &units, WORD_EDGES, true);
                let stressed: Vec<&Unit> = after.iter().filter(|u| u.stressed).collect();
                proptest::prop_assert_eq!(stressed.len(), 1);
                proptest::prop_assert!(stressed[0].seg.is_vowel());
            }
        }

        /// Easing leaves"""),
])
sub('data/sound_changes.toml',[
('rules = ["[+syllabic +high -long] > Ø / V C _ #"]','rules = ["[+syllabic +high -long -stress] > Ø / V C _ #"]'),
('''  "[+syllabic +back -low] > [backness=front] / _ C [+syllabic +high +front -long] #",
  "[+syllabic +high +front -long] > Ø / [+syllabic +front] C _ #",''','''  "[+syllabic +back -low] > [backness=front] / _ C [+syllabic +high +front -long -stress] #",
  "[+syllabic +high +front -long -stress] > Ø / [+syllabic +front] C _ #",'''),
('''  "[+consonantal -syllabic secondary=none] > [secondary=palatalized] / V _ [+syllabic +high +front -long] #",
  "[+syllabic +high +front -long] > Ø / [secondary=palatalized] _ #",''','''  "[+consonantal -syllabic secondary=none] > [secondary=palatalized] / V _ [+syllabic +high +front -long -stress] #",
  "[+syllabic +high +front -long -stress] > Ø / [secondary=palatalized] _ #",'''),
('''# A law never removes the last vowel of a word (a minimal-word constraint).
''','''# A law never removes the last vowel of a word (a minimal-word constraint).
# Vowels at the end of a word are lost where they are weak, so such a law asks
# for `-stress`. If a stressed vowel is lost all the same, as in hiatus, the
# nearest vowel left takes over its stress.
'''),
])
sub('docs/parts/sound-change.md',[
("""- A law never takes a word's last vowel.""","""- A stressed vowel that is lost, as in hiatus, leaves its stress to the nearest vowel left, and the next rule finds it there. So no word is without stress between two laws. The losses at the end of a word spare stressed vowels.
- A law never takes a word's last vowel."""),
])
sub('engine/tests/families/invariants.rs',[
("""            for change in &history.sound_changes {
                assert!(!change.affected.is_empty(), "seed {seed} {id}: idle law");
                for a in &change.affected {
""","""            let has_stress = parent.language.phonology.prosody.stress.is_some();
            for change in &history.sound_changes {
                assert!(!change.affected.is_empty(), "seed {seed} {id}: idle law");
                for a in &change.affected {
                    // Stress outlives the vowel that bore it.
                    for w in [&a.before, &a.after] {
                        assert_eq!(w.stress.is_some(), has_stress, "seed {seed} {id}: {w}");
                    }
"""),
])
