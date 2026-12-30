//! The archaeological culture that the speakers of the proto-language are
//! put down to, and its sites.

use std::collections::BTreeMap;

use conlang_engine::record::FamilyRecord;
use conlang_engine::world::SiteKind;
use conlang_engine::world::culture::Site;
use serde::Serialize;

use crate::map_view::{self, Point};
use crate::shared::meaning;
use crate::territory_view;

/// A site on the map.
#[derive(Debug, Serialize)]
pub struct SiteView {
    pub at: Point,
    pub kind: &'static str,
}

/// How many sites there are of a kind.
#[derive(Debug, Serialize)]
pub struct SiteCount {
    pub kind: &'static str,
    /// In words, in the number needed: "settlements".
    pub named: &'static str,
    pub count: usize,
}

/// A reconstructed word for something that was found.
#[derive(Debug, Serialize)]
pub struct Witness {
    pub gloss: String,
    pub form: String,
}

#[derive(Debug, Serialize)]
pub struct CultureView {
    pub name: String,
    pub finds: String,
    pub from_bp: u32,
    pub to_bp: u32,
    /// The first is the one described first.
    pub sites: Vec<SiteView>,
    /// The commonest kind first.
    pub kinds: Vec<SiteCount>,
    /// How many sites lie outside the homeland.
    pub beyond: usize,
    /// The site it is named after, what that means, and in which language.
    pub type_site: Option<[String; 3]>,
    pub words: Vec<Witness>,
}

const fn kind(k: SiteKind) -> &'static str {
    match k {
        SiteKind::Settlement => "settlement",
        SiteKind::Camp => "camp",
        SiteKind::Cemetery => "cemetery",
        SiteKind::Hoard => "hoard",
    }
}

const fn named(k: SiteKind, count: usize) -> &'static str {
    match (k, count) {
        (_, 1) => kind(k),
        (SiteKind::Settlement, _) => "settlements",
        (SiteKind::Camp, _) => "camps",
        (SiteKind::Cemetery, _) => "cemeteries",
        (SiteKind::Hoard, _) => "hoards",
    }
}

#[must_use]
pub fn build(record: &FamilyRecord, name_of: &dyn Fn(&str) -> String) -> Option<CultureView> {
    let c = record.world.culture.as_ref()?;
    let land = &record.world.land;
    // As the map draws it, which is what a reader can count by.
    let home = map_view::ellipses(land, &territory_view::homeland(record));
    let at = |s: &Site| Point::of(land.middle(s.cell));
    let mut counts: BTreeMap<SiteKind, usize> = BTreeMap::new();
    for s in &c.sites {
        *counts.entry(s.kind).or_default() += 1;
    }
    let mut kinds: Vec<SiteCount> = (counts.into_iter())
        .map(|(k, count)| SiteCount {
            kind: kind(k),
            named: named(k, count),
            count,
        })
        .collect();
    kinds.sort_by_key(|k| std::cmp::Reverse(k.count));
    let words = c.things.iter().filter_map(|t| {
        let word = record.root.language.lexicon.for_concept(&t.0)?;
        Some(Witness {
            gloss: meaning(record, std::slice::from_ref(t)),
            form: word.form.to_string(),
        })
    });
    Some(CultureView {
        name: c.name.clone(),
        finds: c.finds.clone(),
        from_bp: c.from_bp,
        to_bp: c.to_bp,
        beyond: c.sites.iter().filter(|s| !home.holds(at(s))).count(),
        kinds,
        type_site: (c.type_site.as_ref()).map(|t| {
            let language = name_of(&t.named_in);
            [t.name.clone(), meaning(record, &t.meaning), language]
        }),
        words: words.collect(),
        sites: (c.sites.iter())
            .map(|s| SiteView {
                at: at(s),
                kind: kind(s.kind),
            })
            .collect(),
    })
}
