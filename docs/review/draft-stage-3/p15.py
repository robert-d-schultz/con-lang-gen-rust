exec(open('../p1.py',encoding='utf8').read().split("sub('engine")[0])
sub('data/sound_changes.toml',[
("""rules = ["[+syllabic] [+sonorant +consonantal -nasal -long] > 2 1 / C _ C"]
weight = 4
""","""# The liquid moves to a consonant it can follow: after another liquid or a
# glide it would make an onset that hardly any language has, as in llV-.
rules = [
  "[+syllabic] [+sonorant +consonantal -nasal -long] > 2 1 / [-sonorant] _ C",
  "[+syllabic] [+sonorant +consonantal -nasal -long] > 2 1 / [+nasal -syllabic] _ C",
  "[+syllabic] [+sonorant +consonantal -nasal -long] > 2 1 / # _ C",
]
weight = 4
"""),
])
sub('engine/src/history/catalogue.rs',[
("""    #[test]
    fn a_language_keeps""","""    #[test]
    fn liquids_move_only_to_consonants_they_can_follow() {
        let law = "metathesis of vowels and liquids";
        assert_eq!(changed(law, "ɡor.da"), "ɡroda");
        assert_eq!(changed(law, "mal.ka"), "mlaka");
        assert_eq!(changed(law, "or.ta"), "rota");
        for kept in ["rer.ma", "lal.ta", "jol.ka", "wir.ta"] {
            assert_eq!(changed(law, kept), kept.replace('.', ""));
        }
    }

    #[test]
    fn a_language_keeps"""),
("""    /// What the catalogue's apocope does to a word.
    fn apocope(word: &str) -> String {""","""    /// What a law of the catalogue does to a word.
    fn changed(law: &str, word: &str) -> String {"""),
("""        let law = laws.iter().find(|l| l.name == "apocope").expect("exists");
""","""        let law = laws.iter().find(|l| l.name == law).expect("exists");
"""),
("""    #[test]
    fn apocope_keeps_the_vowel_after_clusters_that_cannot_end_a_word() {
""","""    #[test]
    fn apocope_keeps_the_vowel_after_clusters_that_cannot_end_a_word() {
        let apocope = |word| changed("apocope", word);
"""),
])
