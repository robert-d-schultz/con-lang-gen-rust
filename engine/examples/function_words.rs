//! What articles, modals and classifiers the languages of some families have,
//! with the sentences that show them.
//!
//! Usage: `cargo run --release -p conlang-engine --example function_words -- 1 5`

use conlang_engine::grammar::terms::Category;
use conlang_engine::record::LanguageNode;
use conlang_engine::rng::Seed;

fn show(node: &LanguageNode) {
    let l = &node.language;
    println!("== {} {}", node.id, l.grammar.syntax.order().label());
    for c in [Category::Definiteness, Category::Modality] {
        for e in l.grammar.morphology.exponents.iter() {
            if e.categories.contains(&c) {
                println!("  {c:?} {} /{}/ {:?}", e.gloss(), e.form, e.placement);
            }
        }
    }
    let s = &l.grammar.syntax;
    for m in &s.modals {
        println!("  auxiliary {} '{}'", m.gram, m.concept);
    }
    if !s.classifiers.is_empty() {
        let words: Vec<_> = s.classifiers.iter().map(|c| c.concept.0.as_str()).collect();
        println!("  classifiers {words:?} {:?}", s.classifier_uses);
    }
    let shown = [
        "ability_",
        "circumstance_",
        "duty_",
        "knowledge_",
        "new_and",
        "any_at",
        "counted_and",
        "demonstrative",
        "genitive",
        "numeral",
        "adjective",
    ];
    for x in &l.sentences.examples {
        if shown.iter().any(|p| x.id.starts_with(p)) {
            let glosses: Vec<String> = x.words.iter().map(gloss).collect();
            println!(
                "  [{}] {} | {} | {}",
                x.id,
                glosses.join(" "),
                x.translation,
                x.literal.as_deref().unwrap_or("-")
            );
        }
    }
    for c in node.history.iter().flat_map(|h| &h.grammar_changes) {
        let text = format!("{:?}", c.event);
        let ours = [
            "Range",
            "Modal",
            "Definiteness",
            "Modality",
            "Classif",
            "Auxiliary",
        ];
        if ours.iter().any(|k| text.contains(k)) {
            println!("  {} BP {text}", c.date_bp);
        }
    }
    node.children.iter().for_each(show);
}

fn gloss(t: &conlang_engine::sentence::Token) -> String {
    let all: Vec<&str> = t.morphs.iter().map(|m| m.gloss.as_str()).collect();
    all.join("-")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>());
    let first = args.next().transpose()?.unwrap_or(1);
    let last = args.next().transpose()?.unwrap_or(first);
    let cat = conlang_engine::data::Catalogue::load_default()?;
    for seed in first..=last {
        println!("#### seed {seed}");
        show(&conlang_engine::generate(Seed(seed), &cat).root);
    }
    Ok(())
}
