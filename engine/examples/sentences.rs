//! Prints the example sentences and the parallel text of a family's
//! languages, glossed and bracketed, for reading over:
//!   cargo run --release -p conlang-engine --example sentences -- SEED [NODE]

use conlang_engine::grammar::Lever;
use conlang_engine::record::LanguageNode;
use conlang_engine::sentence::{Sentence, Tree};
use conlang_engine::{Catalogue, Seed, generate};

fn bracket(tree: &Tree, s: &Sentence) -> String {
    match tree {
        Tree::Phrase { label, children } => {
            let inner: Vec<String> = children.iter().map(|c| bracket(c, s)).collect();
            format!("[{label:?} {}]", inner.join(" "))
        }
        Tree::Word { index, .. } => s.words[*index].spelling.clone(),
        Tree::Moved { id, tree } => format!("{}_{id}", bracket(tree, s)),
        Tree::Trace { id } => format!("t_{id}"),
        Tree::Dropped => "pro".to_owned(),
        Tree::Gap => "__".to_owned(),
    }
}

fn show(s: &Sentence) {
    println!("{:>18}  {}", s.id, s.translation);
    let glosses: Vec<String> = s
        .words
        .iter()
        .map(|w| {
            let g: Vec<&str> = w.morphs.iter().map(|m| m.gloss.as_str()).collect();
            g.join("-")
        })
        .collect();
    println!("{:>18}  {}", "", glosses.join("  "));
    println!("{:>18}  {}", "", bracket(&s.tree, s));
}

fn walk(node: &LanguageNode, only: Option<&str>) {
    if only.is_none_or(|o| o == node.id) {
        let syntax = &node.language.grammar.syntax;
        let on: Vec<Lever> = Lever::ALL.into_iter().filter(|l| syntax.is(*l)).collect();
        println!(
            "\n=== {} {} {} {:?} {on:?}",
            node.id,
            node.language.name,
            syntax.order().label(),
            syntax.alignment
        );
        for (lever, s) in syntax.levers() {
            if !s.exceptions.is_empty() || s.rival.is_some() {
                println!("    {lever:?}: {:?} {:?}", s.exceptions, s.rival);
            }
        }
        for s in &node.language.sentences.examples {
            show(s);
        }
        node.language.sentences.text.iter().for_each(show);
    }
    for c in &node.children {
        walk(c, only);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args.next().as_deref().unwrap_or("42").parse()?;
    let only = args.next();
    let record = generate(Seed(seed), &Catalogue::load_default()?);
    walk(&record.root, only.as_deref());
    Ok(())
}
