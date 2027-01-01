//! The publisher: reads a family record and builds the pamphlet. It makes no
//! linguistic decisions: it arranges and phrases the record's facts. See
//! `docs/parts/book.md`.

pub mod apparatus_view;
pub mod comparative;
mod construction_view;
pub mod contact_view;
pub mod culture_view;
mod dates;
pub mod environment;
pub mod finder_view;
pub mod font;
pub mod formation_view;
pub mod function_view;
pub mod grammar_view;
pub mod history_view;
pub mod index_view;
pub mod inference_view;
mod inflection_view;
pub mod kinship_view;
pub mod language_view;
pub mod map_view;
pub mod notation;
pub mod numerals_view;
pub mod outcome_view;
pub mod paradigm_view;
pub mod past_form;
pub mod pdf;
pub mod phonology_view;
pub mod polish;
pub mod profile;
mod pronoun_view;
pub mod realm_view;
pub mod render;
pub mod romanization_view;
pub mod sentence_view;
pub mod settlement_view;
pub mod shared;
pub mod society_view;
pub mod state_view;
pub mod syncretism_view;
pub mod syntax_view;
pub mod territory_view;
pub mod tex;
pub mod tree_view;
pub mod uses_view;
pub mod view;
pub mod vowel_chart;
pub mod world_view;
pub mod writing_view;

use std::path::Path;

use anyhow::{Context, bail};
use conlang_engine::{FamilyRecord, RECORD_SCHEMA_VERSION};
use serde::Deserialize;

/// Reads a record from its JSON. The version is looked at first: a record of
/// another version seldom has the shape of this one's.
pub fn read_record(json: &str) -> anyhow::Result<FamilyRecord> {
    #[derive(Deserialize)]
    struct Version {
        schema_version: u32,
    }
    let Version { schema_version } =
        serde_json::from_str(json).context("this is not a family record")?;
    if schema_version != RECORD_SCHEMA_VERSION {
        bail!(
            "record schema version {schema_version} does not match this publisher's \
             {RECORD_SCHEMA_VERSION}; generate the record again"
        );
    }
    let safe = tex::defuse(json);
    let mut record: FamilyRecord = serde_json::from_str(safe.as_deref().unwrap_or(json))?;
    // They name labels, commands and files.
    let nodes = record.root.nodes().into_iter().map(|n| &n.id);
    let mut ids = nodes.chain(record.outsiders.iter().map(|l| &l.id));
    if let Some(id) = ids.find(|id| !id.chars().all(|c| c.is_ascii_alphanumeric())) {
        bail!("{id:?} is no name for a node: only letters and digits are allowed");
    }
    // In a gloss these two are text, and elsewhere part of the notation.
    let glosses = (record.concepts.values_mut().map(|c| &mut c.gloss))
        .chain(record.covering.iter_mut().map(|c| &mut c.gloss));
    for gloss in glosses {
        *gloss = gloss.replace('_', " ").replace('#', "no. ");
    }
    Ok(record)
}

/// Renders a record's pamphlet as LaTeX source.
pub fn pamphlet_tex(record: &FamilyRecord) -> Result<String, minijinja::Error> {
    render::pamphlet(&view::build(record)).map(tex::restore)
}

/// Writes a pamphlet's source and the fonts of its scripts into a folder, as
/// the source expects them, and returns the number of fonts.
pub fn write(record: &FamilyRecord, tex: &str, out: &Path) -> anyhow::Result<usize> {
    let folder = out.join("fonts");
    std::fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    let source = out.join("pamphlet.tex");
    std::fs::write(&source, tex).with_context(|| format!("writing {}", source.display()))?;
    let fonts = font::fonts(record)?;
    for f in &fonts {
        let path = folder.join(format!("{}.ttf", f.key));
        std::fs::write(&path, &f.bytes).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(fonts.len())
}

#[cfg(test)]
mod tests {
    use super::read_record;

    #[test]
    fn a_record_of_another_version_is_named_as_such() {
        let e = read_record(r#"{"schema_version": 1, "old": true}"#).expect_err("too old");
        assert!(e.to_string().contains("schema version 1 "), "{e}");
        let e = read_record("{}").expect_err("no version");
        assert!(e.to_string().contains("not a family record"), "{e}");
    }
}
