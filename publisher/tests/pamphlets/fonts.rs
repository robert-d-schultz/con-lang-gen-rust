//! The fonts of the scripts: they can be read back, hold every character of
//! the record's native text, and are the same each time. Their contents are
//! snapshotted as sizes and hashes in `golden/fonts/`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use conlang_engine::record::LanguageNode;
use conlang_engine::writing::Writing;
use conlang_engine::{Catalogue, FamilyRecord, Seed, generate};
use conlang_publisher::font::{FontFile, fonts};
use conlang_publisher::writing_view::{evolution, font_key, neighbours};
use write_fonts::read::types::{GlyphId, Tag};
use write_fonts::read::{FontRef, TableProvider};

fn nodes<'a>(node: &'a LanguageNode, out: &mut BTreeMap<&'a str, &'a LanguageNode>) {
    out.insert(&node.id, node);
    for c in &node.children {
        nodes(c, out);
    }
}

/// Makes something of the family of each seed, on as many threads as there
/// are cores.
fn for_families<T: Send>(seeds: &[u64], make: impl Fn(&FamilyRecord) -> T + Sync) -> Vec<(u64, T)> {
    let cat = Catalogue::load_default().expect("data loads");
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut out: Vec<(u64, T)> = std::thread::scope(|scope| {
        let (cat, make) = (&cat, &make);
        let part = |t: usize| {
            let mine = seeds.iter().skip(t).step_by(threads);
            mine.map(|&s| (s, make(&generate(Seed(s), cat)))).collect()
        };
        let handles: Vec<_> = (0..threads)
            .map(|t| scope.spawn(move || -> Vec<(u64, T)> { part(t) }))
            .collect();
        let done = handles.into_iter().map(|h| h.join().expect("no panic"));
        done.flatten().collect()
    });
    out.sort_by_key(|x| x.0);
    out
}

/// FNV-1a.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// Checks the font of a script. `node` is its language, unless that is of
/// another family.
fn check(record: &FamilyRecord, w: &Writing, node: Option<&LanguageNode>, file: &FontFile) {
    let id = &file.key;
    let font = FontRef::new(&file.bytes).expect("the font parses");
    let count = font.maxp().expect("maxp").num_glyphs();
    assert_eq!(usize::from(count), file.glyphs, "{id}");
    let cmap = font.cmap().expect("cmap");
    let loca = font.loca(None).expect("loca");
    let glyf = font.glyf().expect("glyf");
    let hmtx = font.hmtx().expect("hmtx");
    let sentences = node.iter().map(|n| &n.language.sentences);
    let tokens = sentences.flat_map(|s| s.examples.iter().chain(&s.text));
    let tokens = tokens.flat_map(|s| &s.words);
    let text = tokens.filter_map(|t| t.written.as_deref());
    let text = text.chain(w.words.values().map(|x| x.text.as_str()));
    let text = text.chain(w.words.values().filter_map(|x| x.pointed.as_deref()));
    let signs = w.script.signs.iter().map(|s| s.char);
    for c in text.flat_map(str::chars).chain(signs) {
        let glyph = cmap.map_codepoint(c).unwrap_or(GlyphId::NOTDEF);
        assert_ne!(glyph, GlyphId::NOTDEF, "{id}: no {c:?}");
        let ink = loca.get_glyf(glyph, &glyf).expect("an outline");
        assert!(ink.is_some(), "{id}: {c:?} has no ink");
        let sign = w.script.signs.iter().find(|s| s.char == c).expect("a sign");
        let advance = hmtx.advance(glyph).expect("an advance");
        assert_eq!(
            advance == 0,
            sign.mark.is_some(),
            "{id}: {c:?} is {advance} wide"
        );
    }
    let evolved = node.map(|n| evolution(record, n)).unwrap_or_default();
    for (c, _) in evolved.iter().flat_map(|e| &e.shapes) {
        let glyph = cmap.map_codepoint(*c).unwrap_or(GlyphId::NOTDEF);
        assert_ne!(glyph, GlyphId::NOTDEF, "{id}: no {c:?}");
    }
    // Each thing a script needs of the renderer has its feature.
    let tags = |list: Vec<Tag>| list.iter().map(ToString::to_string).collect::<Vec<_>>();
    let gsub = font.gsub().map_or_else(
        |_| Vec::new(),
        |t| {
            let list = t.feature_list().expect("features");
            tags(
                list.feature_records()
                    .iter()
                    .map(|r| r.feature_tag())
                    .collect(),
            )
        },
    );
    let gpos = font.gpos().map_or_else(
        |_| Vec::new(),
        |t| {
            let list = t.feature_list().expect("features");
            tags(
                list.feature_records()
                    .iter()
                    .map(|r| r.feature_tag())
                    .collect(),
            )
        },
    );
    let signs = &w.script.signs;
    let has = |list: &[String], tag: &str| list.iter().any(|t| t == tag);
    let letters = || signs.iter().filter(|s| s.mark.is_none());
    assert_eq!(
        has(&gsub, "calt"),
        letters().any(|s| s.final_form.is_some()),
        "{id}"
    );
    assert_eq!(has(&gsub, "liga"), !w.script.ligatures.is_empty(), "{id}");
    assert_eq!(
        has(&gsub, "hist"),
        letters().any(|s| s.first.is_some()),
        "{id}"
    );
    assert_eq!(
        has(&gpos, "mark"),
        signs.iter().any(|s| s.mark.is_some()),
        "{id}"
    );
    assert_eq!(
        has(&gsub, "rclt"),
        letters().any(|s| s.links.is_some()),
        "{id}"
    );
    // Two marked letters side by side do not run into each other's marks.
    let glyph = |c| cmap.map_codepoint(c).unwrap_or(GlyphId::NOTDEF);
    let bearers = letters().filter(|s| s.role.is_letter());
    let narrowest = bearers.filter_map(|s| hmtx.advance(glyph(s.char))).min();
    for mark in signs.iter().filter(|s| s.mark.is_some()) {
        let ink = loca.get_glyf(glyph(mark.char), &glyf).expect("an outline");
        let ink = ink.expect("ink");
        let wide = i32::from(ink.x_max()) - i32::from(ink.x_min());
        assert!(
            narrowest.is_none_or(|n| wide <= i32::from(n)),
            "{id}: the mark {} is {wide} wide, a letter {narrowest:?}",
            mark.transliteration
        );
    }
}

#[test]
fn fonts_hold_the_text_and_are_deterministic() {
    let seeds: Vec<u64> = (0..40).collect();
    let checked = for_families(&seeds, |r| {
        let mut all = BTreeMap::new();
        nodes(&r.root, &mut all);
        let files = fonts(r).expect("the fonts build");
        let mut scripts: BTreeMap<String, (&Writing, Option<&LanguageNode>)> = BTreeMap::new();
        for node in all.values() {
            if let Some(w) = &node.language.writing {
                scripts.insert(font_key(&node.id), (w, Some(node)));
            }
        }
        for (l, w) in neighbours(r) {
            let old = scripts.insert(font_key(&l.id), (w, None));
            assert!(old.is_none(), "{} shares a key", l.id);
        }
        assert_eq!(files.len(), scripts.len());
        let again = fonts(r).expect("the fonts build");
        for (file, again) in files.iter().zip(&again) {
            assert!(file.bytes == again.bytes, "{} differs", file.key);
            assert!(file.key.chars().all(char::is_alphabetic));
            let (w, node) = scripts[&file.key];
            check(r, w, node, file);
        }
        files.len()
    });
    assert!(checked.iter().map(|c| c.1).sum::<usize>() > 100);
}

#[test]
fn golden_fonts() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../golden/seeds.txt");
    let seeds = std::fs::read_to_string(path).expect("golden/seeds.txt exists");
    let seeds: Vec<u64> = seeds
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split(' ').next().expect("a seed"))
        .map(|s| s.parse().expect("a seed per line"))
        .collect();
    let lists = for_families(&seeds, |r| {
        let mut list = String::new();
        for f in fonts(r).expect("the fonts build") {
            let (n, h) = (f.bytes.len(), hash(&f.bytes));
            writeln!(
                list,
                "  {:4} {:3} glyphs {n:6} bytes {h:016x}",
                f.key, f.glyphs
            )
            .expect("writing to a string");
        }
        list
    });
    let text: String = lists
        .iter()
        .map(|(seed, list)| format!("seed {seed}\n{list}"))
        .collect();
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path("../../../golden/fonts");
    settings.set_prepend_module_to_snapshot(false);
    settings.bind(|| insta::assert_snapshot!("fonts", text));
}
