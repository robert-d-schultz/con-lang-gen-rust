//! The publisher: reads a family record and builds the pamphlet. It makes no
//! linguistic decisions: it arranges and phrases the record's facts. See
//! `docs/DESIGN.md`, "Publisher".

pub mod comparative;
pub mod font;
pub mod grammar_view;
pub mod history_view;
pub mod polish;
pub mod render;
pub mod sentence_view;
pub mod tex;
pub mod tree_view;
pub mod view;
pub mod vowel_chart;
pub mod world_view;
pub mod writing_view;

use conlang_engine::FamilyRecord;

/// Renders a record's pamphlet as LaTeX source.
pub fn pamphlet_tex(record: &FamilyRecord) -> Result<String, minijinja::Error> {
    render::pamphlet(&view::build(record))
}
