//! Typological survey over many seeds: prints how often each parameter
//! value comes out, to compare against the weights in `data/`.
//! `cargo run -p conlang-engine --example survey -- 300`

use std::collections::BTreeMap;

use conlang_engine::{Catalogue, Seed, generate};

fn main() {
    let n: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    let cat = Catalogue::load_default().expect("data loads");
    let mut tally: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
    let mut add =
        |k: &str, v: String| *tally.entry(k.to_owned()).or_default().entry(v).or_default() += 1;
    for seed in 0..n {
        let r = generate(Seed(seed), &cat);
        let l = &r.root.language;
        let p = &l.phonology;
        add("stress", format!("{:?}", p.prosody.stress));
        add("tone", format!("{:?}", p.prosody.tone_system));
        add("syllables", format!("{:?}", p.phonotactics.complexity));
        add(
            "consonants",
            format!("{:02}", p.inventory.consonants.len() / 3 * 3),
        );
        add("vowels", format!("{:02}", p.inventory.vowels.len()));
        add("order", format!("{:?}", l.grammar.syntax.order()));
        add("morph type", format!("{:?}", l.grammar.morphology.kind));
        add("allophony rules", format!("{}", p.allophony.len()));
        add("colour stage", l.lexicon.colour_stage.clone());
        add("lexemes", format!("{}", l.lexicon.lexemes.len() / 5 * 5));
        let mean_syl = l
            .lexicon
            .lexemes
            .iter()
            .map(|x| x.form.len())
            .sum::<usize>()
            * 10
            / l.lexicon.lexemes.len();
        add("mean syllables x10", format!("{mean_syl}"));
    }
    for (k, m) in tally {
        let total: u64 = m.values().sum();
        let parts: Vec<String> = m
            .iter()
            .map(|(v, c)| format!("{v}: {}%", c * 100 / total))
            .collect();
        println!("{k:18} {}", parts.join(", "));
    }
}
