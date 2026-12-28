//! Fonts for the scripts of a record, one for each written language
//! (docs/parts/writing.md).
//!
//! The signs are at the private-use code points the record gives them, so
//! the record's native text can be set as it stands. OpenType features do
//! the rest. A script that runs from right to left is set in reverse, since
//! private-use characters have no direction of their own. `mark` and `mkmk`
//! put marks on letters and on each other, `liga` joins letters, and `calt`
//! chooses the shapes letters have at the end of a word. In a cursive hand,
//! `rclt` then ties each letter to those of its neighbours that can be tied
//! to it. `hist` gives the shapes signs had when they came into the language.
//!
//! The same record always gives the same bytes: the dates in a font are
//! fixed, and its outlines do not depend on the platform.

mod pen;

use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, anyhow};
use conlang_engine::FamilyRecord;
use conlang_engine::writing::hand::LETTER_HEIGHT;
use conlang_engine::writing::joining::{BEARING, Links, tie};
use conlang_engine::writing::{Direction, Glyph, Ligature, MarkPlace, Script, Sign, SignId};
use fea_rs::compile::{Compilation, Compiler};
use fea_rs::parse::SourceLoadError;
use fea_rs::{GlyphIdent, GlyphMap};
use write_fonts::OffsetMarker;
use write_fonts::read::tables::glyf::CurvePoint;
use write_fonts::tables::cmap::Cmap;
use write_fonts::tables::glyf::{Bbox, GlyfLocaBuilder, Glyph as Outline, SimpleGlyph};
use write_fonts::tables::head::{Flags, Head, MacStyle};
use write_fonts::tables::hhea::Hhea;
use write_fonts::tables::hmtx::{Hmtx, LongMetric};
use write_fonts::tables::loca::LocaFormat;
use write_fonts::tables::maxp::Maxp;
use write_fonts::tables::name::{Name, NameRecord};
use write_fonts::tables::os2::{Os2, SelectionFlags};
use write_fonts::tables::post::Post;
use write_fonts::types::{Fixed, GlyphId, LongDateTime, NameId, Tag};

use crate::shared::display_name;
use crate::writing_view;
use pen::{Contour, Node, Pen};

const UNITS_PER_EM: u16 = 1000;
/// The room between a letter and its mark, or two marks.
const MARK_GAP: i32 = 45;
const SPACE: u16 = 280;
/// The date in every font, in seconds since 1904: the start of 2000. The
/// real date would make each build different.
const DATE: i64 = 3_029_529_600;

const LICENCE: &str = "This font is dedicated to the public domain under CC0 1.0 Universal.";
const LICENCE_URL: &str = "https://creativecommons.org/publicdomain/zero/1.0/";

/// A finished font.
pub struct FontFile {
    /// The file name without its extension: the id of the language's node.
    pub key: String,
    pub glyphs: usize,
    pub bytes: Vec<u8>,
}

/// The extent of some ink.
#[derive(Clone, Copy)]
struct Box2 {
    left: i32,
    right: i32,
    bottom: i32,
    top: i32,
}

impl Box2 {
    fn of(contours: &[Contour]) -> Option<Self> {
        let mut nodes = contours.iter().flatten();
        let at = |n: &Node| {
            let (x, y) = (i32::from(n.x), i32::from(n.y));
            Self {
                left: x,
                right: x,
                bottom: y,
                top: y,
            }
        };
        let first = at(nodes.next()?);
        Some(nodes.map(at).fold(first, |a, b| Self {
            left: a.left.min(b.left),
            right: a.right.max(b.right),
            bottom: a.bottom.min(b.bottom),
            top: a.top.max(b.top),
        }))
    }
}

/// Where marks go on a glyph.
#[derive(Clone, Copy)]
struct Anchors {
    top: (i32, i32),
    bottom: (i32, i32),
}

/// What a glyph is to the features.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Letter,
    Mark(MarkPlace),
    /// A letter's shape at the end of a word.
    Final,
    /// A letter tied to one or both of its neighbours.
    Tied,
    /// A sign's shape when it was made or borrowed.
    Historical,
    /// A sign between words, which is no part of them, or one shown alone.
    Point,
}

struct Drawn {
    name: String,
    char: Option<char>,
    class: Option<Class>,
    contours: Vec<Contour>,
    advance: u16,
    anchors: Option<Anchors>,
    /// The glyphs a ligature takes the place of, in the order they are set.
    parts: Option<[String; 2]>,
    /// The sides on which it can be tied to a neighbour, left and right.
    ties: [bool; 2],
}

fn narrow(x: i32) -> i16 {
    x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

fn moved(contours: Vec<Contour>, by: i32) -> Vec<Contour> {
    let shift = |n: Node| Node {
        x: narrow(i32::from(n.x) + by),
        ..n
    };
    let contours = contours.into_iter();
    contours
        .map(|c| c.into_iter().map(shift).collect())
        .collect()
}

/// A filled rectangle, clockwise.
fn slab(left: i32, right: i32, bottom: i32, top: i32) -> Contour {
    [(left, bottom), (left, top), (right, top), (right, bottom)]
        .map(|(x, y)| Node {
            x: narrow(x),
            y: narrow(y),
            on: true,
        })
        .to_vec()
}

/// The least that letters take up in the line: marks may be wider than the
/// letters they go with, and must not run into each other.
fn least_advance(s: &Script) -> i32 {
    /// Between two marks.
    const GAP: i32 = 30;
    let pen = Pen::for_marks(&s.hand);
    let marks = s.signs.iter().filter(|x| x.mark.is_some());
    let wide = marks.filter_map(|x| Box2::of(&pen.draw(&x.glyph)));
    wide.map(|b| b.right - b.left + GAP).max().unwrap_or(0)
}

/// A letter with room on both sides, and the headline if there is one.
fn letter(name: String, char: Option<char>, class: Class, glyph: &Glyph, s: &Script) -> Drawn {
    let pen = Pen::new(&s.hand);
    let ink = pen.draw(glyph);
    let b = Box2::of(&ink).unwrap_or(Box2 {
        left: 0,
        right: 0,
        bottom: 0,
        top: LETTER_HEIGHT,
    });
    let bearing = if class == Class::Point {
        BEARING
    } else {
        BEARING.max((least_advance(s) - (b.right - b.left) + 1) / 2)
    };
    let by = bearing - b.left;
    let mut contours = moved(ink, by);
    let advance = b.right - b.left + 2 * bearing;
    let mut top = b.top;
    if s.hand.headline && class != Class::Point {
        // It runs a little past the letter, to meet that of the next.
        let half = pen.rise();
        contours.push(slab(
            -3,
            advance + 3,
            LETTER_HEIGHT - half,
            LETTER_HEIGHT + half,
        ));
        top = top.max(LETTER_HEIGHT + half);
    }
    // The middle of the letter as drawn, at each height.
    let upright = glyph.bounds().map_or(0, |g| (g.left + g.right) / 2) + by;
    let gap = MARK_GAP + pen.rise();
    let at = |y: i32| (upright + pen.shift(y), y);
    Drawn {
        name,
        char,
        class: Some(class),
        contours,
        advance: u16::try_from(advance).unwrap_or(0),
        anchors: Some(Anchors {
            top: at(top + gap),
            bottom: at(b.bottom - gap),
        }),
        parts: None,
        ties: [false; 2],
    }
}

/// The shapes a letter has where it is tied to its neighbours: on the left,
/// on the right, and on both sides. It notes on the letter which there are.
fn tied(drawn: &mut Drawn, glyph: &Glyph, links: Links, s: &Script) -> Vec<Drawn> {
    /// How far a tie runs past the edge, to meet that of the neighbour.
    const PAST: i32 = 3;
    let pen = Pen::new(&s.hand);
    let left = Box2::of(&pen.draw(glyph)).map_or(0, |b| b.left);
    let by = Box2::of(&drawn.contours).map_or(0, |b| b.left) - left;
    let edges = [-PAST, i32::from(drawn.advance) + PAST];
    let places = [links.left, links.right];
    drawn.ties = places.map(|p| p.is_some());
    let ink = |k: usize| places[k].map(|p| moved(pen.tie(&tie(p, edges[k] - by)), by));
    let ways: [(&str, &[usize]); 3] = [("l", &[0]), ("r", &[1]), ("lr", &[0, 1])];
    let ways = ways.into_iter().filter_map(|(suffix, sides)| {
        let ties: Option<Vec<_>> = sides.iter().map(|&k| ink(k)).collect();
        let ties = ties?.into_iter().flatten();
        Some(Drawn {
            name: format!("{}.{suffix}", drawn.name),
            char: None,
            class: Some(Class::Tied),
            contours: drawn.contours.iter().cloned().chain(ties).collect(),
            advance: drawn.advance,
            anchors: drawn.anchors,
            parts: None,
            ties: [false; 2],
        })
    });
    ways.collect()
}

/// A mark, drawn around the point where it is attached.
fn mark(name: String, sign: &Sign, place: MarkPlace, s: &Script) -> Drawn {
    let pen = Pen::for_marks(&s.hand);
    let contours = pen.draw(&sign.glyph);
    let b = Box2::of(&contours);
    let gap = MARK_GAP + pen.rise();
    let at = |y: i32| (pen.shift(y), y);
    Drawn {
        name,
        char: Some(sign.char),
        class: Some(Class::Mark(place)),
        contours,
        advance: 0,
        anchors: Some(Anchors {
            top: at(b.map_or(0, |b| b.top) + gap),
            bottom: at(b.map_or(0, |b| b.bottom) - gap),
        }),
        parts: None,
        ties: [false; 2],
    }
}

/// Two letters joined. A mark between them keeps them apart, so any mark it
/// bears belongs to the one on the right, which is set last.
fn ligature(l: &Ligature, script: &Script) -> Option<Drawn> {
    let sign = |id: SignId| script.signs.iter().find(|s| s.id == id);
    let mut set = [sign(l.signs[0])?, sign(l.signs[1])?];
    if script.direction == Direction::RightToLeft {
        set.reverse();
    }
    let parts = set.map(|s| glyph_name(s.char));
    let name = parts.join("_");
    let mut drawn = letter(name, None, Class::Letter, &l.glyph, script);
    // From the middle of the whole to that of the letter on the right.
    let width = |g: &Glyph| g.bounds().map_or(0, |b| b.right - b.left);
    let by = (width(&l.glyph) - width(&set[1].glyph)) / 2;
    if let Some(a) = &mut drawn.anchors {
        a.top.0 += by;
        a.bottom.0 += by;
    }
    drawn.parts = Some(parts);
    Some(drawn)
}

fn glyph_name(char: char) -> String {
    format!("u{:04X}", u32::from(char))
}

/// `older` are shapes shown beside the present ones, at code points of the
/// publisher's own.
fn glyphs(script: &Script, older: &[(char, Glyph)]) -> Vec<Drawn> {
    let blank = |name: &str, char, contours, advance| Drawn {
        name: name.to_owned(),
        char,
        class: None,
        contours,
        advance,
        anchors: None,
        parts: None,
        ties: [false; 2],
    };
    // The missing glyph is an empty box, whose inside runs the other way.
    let mut inside = slab(110, 440, 50, 650);
    inside.reverse();
    let missing = vec![slab(60, 490, 0, 700), inside];
    let mut out = vec![
        blank(".notdef", None, missing, 550),
        blank("space", Some(' '), Vec::new(), SPACE),
    ];
    for sign in &script.signs {
        let name = glyph_name(sign.char);
        if let Some(place) = sign.mark {
            out.push(mark(name, sign, place, script));
            continue;
        }
        if let Some(glyph) = &sign.final_form {
            let name = format!("{name}.fina");
            let mut last = letter(name, None, Class::Final, glyph, script);
            // Nothing follows it.
            let links = sign.links.map(|l| match script.direction {
                Direction::LeftToRight => Links { right: None, ..l },
                Direction::RightToLeft => Links { left: None, ..l },
            });
            let more = links.map(|l| tied(&mut last, glyph, l, script));
            out.push(last);
            out.extend(more.into_iter().flatten());
        }
        if let Some(glyph) = &sign.first {
            let name = format!("{name}.hist");
            out.push(letter(name, None, Class::Historical, glyph, script));
        }
        let class = if sign.role.is_punctuation() {
            Class::Point
        } else {
            Class::Letter
        };
        let mut plain = letter(name, Some(sign.char), class, &sign.glyph, script);
        let more = (sign.links).map(|l| tied(&mut plain, &sign.glyph, l, script));
        out.push(plain);
        out.extend(more.into_iter().flatten());
    }
    for l in &script.ligatures {
        if let Some(mut drawn) = ligature(l, script) {
            let more = l.links.map(|x| tied(&mut drawn, &l.glyph, x, script));
            out.push(drawn);
            out.extend(more.into_iter().flatten());
        }
    }
    out.extend(
        older.iter().map(|(char, glyph)| {
            letter(glyph_name(*char), Some(*char), Class::Point, glyph, script)
        }),
    );
    out
}

/// The features, in Adobe's feature-file language.
fn features(glyphs: &[Drawn], direction: Direction) -> Result<String, std::fmt::Error> {
    let names = |class: Class| -> Vec<&str> {
        let some = glyphs.iter().filter(|g| g.class == Some(class));
        some.map(|g| g.name.as_str()).collect()
    };
    let finals = names(Class::Final);
    let mut letters = names(Class::Letter);
    letters.extend(&finals);
    let first = names(Class::Historical);
    letters.extend(&first);
    let mut bases = letters.clone();
    bases.extend(names(Class::Tied));
    let above = names(Class::Mark(MarkPlace::Above));
    let below = names(Class::Mark(MarkPlace::Below));
    let mut f = "languagesystem DFLT dflt;\n".to_owned();
    writeln!(f, "@LETTER = [{}];", letters.join(" "))?;
    writeln!(f, "@BASE = [{}];", bases.join(" "))?;
    for (names, class) in [(&above, "TOP"), (&below, "BOTTOM")] {
        for n in names {
            writeln!(f, "markClass {n} <anchor 0 0> @{class};")?;
        }
    }
    let ligatures = || {
        glyphs
            .iter()
            .filter_map(|g| Some((&g.name, g.parts.as_ref()?)))
    };
    if ligatures().next().is_some() {
        f.push_str("feature liga {\n");
        for (name, [a, b]) in ligatures() {
            writeln!(f, "  sub {a} {b} by {name};")?;
        }
        f.push_str("} liga;\n");
    }
    if !finals.is_empty() {
        let plain: Vec<&str> = finals.iter().map(|n| n.trim_end_matches(".fina")).collect();
        writeln!(f, "@PLAIN = [{}];", plain.join(" "))?;
        writeln!(f, "@FINAL = [{}];", finals.join(" "))?;
        f.push_str("lookup ENDING { sub @PLAIN by @FINAL; } ENDING;\n");
        f.push_str("feature calt {\n  lookupflag IgnoreMarks;\n");
        // Text that runs to the left is set in reverse, so that the end of a
        // word comes first.
        f.push_str(match direction {
            Direction::LeftToRight => "  ignore sub @PLAIN' @LETTER;\n",
            Direction::RightToLeft => "  ignore sub @LETTER @PLAIN';\n",
        });
        f.push_str("  sub @PLAIN' lookup ENDING;\n} calt;\n");
    }
    // A tie needs two ends: first each letter is tied to the one on its left,
    // if that can be tied to it, and then those to the ones on their right.
    let ties = |side: usize| -> Vec<&str> {
        let some = glyphs.iter().filter(|g| g.ties[side]);
        some.map(|g| g.name.as_str()).collect()
    };
    let (left, right) = (ties(0), ties(1));
    if !left.is_empty() && !right.is_empty() {
        let both = right.iter().filter(|n| left.contains(n));
        let both: Vec<String> = both.map(|n| format!("{n}.l")).collect();
        writeln!(f, "@LEFT = [{}];", left.join(" "))?;
        writeln!(f, "@LEFT_TIED = [{}.l];", left.join(".l "))?;
        writeln!(f, "@RIGHT = [{} {}];", right.join(" "), both.join(" "))?;
        f.push_str("lookup TO_LEFT { sub @LEFT by @LEFT_TIED; } TO_LEFT;\n");
        f.push_str("lookup TO_RIGHT {\n");
        for n in &right {
            writeln!(f, "  sub {n} by {n}.r;")?;
        }
        for n in &both {
            writeln!(f, "  sub {n} by {n}r;")?;
        }
        f.push_str("} TO_RIGHT;\nfeature rclt {\n");
        f.push_str("  lookup FROM_LEFT {\n    lookupflag IgnoreMarks;\n");
        f.push_str("    sub @RIGHT @LEFT' lookup TO_LEFT;\n  } FROM_LEFT;\n");
        f.push_str("  lookup FROM_RIGHT {\n    lookupflag IgnoreMarks;\n");
        f.push_str("    sub @RIGHT' lookup TO_RIGHT @LEFT_TIED;\n  } FROM_RIGHT;\n} rclt;\n");
    }
    if !first.is_empty() {
        f.push_str("feature hist {\n");
        for n in &first {
            writeln!(f, "  sub {} by {n};", n.trim_end_matches(".hist"))?;
        }
        f.push_str("} hist;\n");
    }
    // The points where marks attach to a glyph, for the marks there are.
    let points = |a: Anchors, only: Option<MarkPlace>| {
        let place = |marks: &[&str], place, (x, y): (i32, i32), class| {
            if marks.is_empty() || only.is_some_and(|o| o != place) {
                String::new()
            } else {
                format!(" <anchor {x} {y}> mark @{class}")
            }
        };
        place(&above, MarkPlace::Above, a.top, "TOP")
            + &place(&below, MarkPlace::Below, a.bottom, "BOTTOM")
    };
    if !(above.is_empty() && below.is_empty()) {
        f.push_str("feature mark {\n");
        for g in glyphs {
            if let (Some(Class::Letter | Class::Final | Class::Tied | Class::Historical), Some(a)) =
                (g.class, g.anchors)
            {
                writeln!(f, "  pos base {}{};", g.name, points(a, None))?;
            }
        }
        f.push_str("} mark;\nfeature mkmk {\n");
        for g in glyphs {
            if let (Some(Class::Mark(place)), Some(a)) = (g.class, g.anchors) {
                writeln!(f, "  pos mark {}{};", g.name, points(a, Some(place)))?;
            }
        }
        f.push_str("} mkmk;\n");
    }
    let marks = [above, below].concat();
    let marks = if marks.is_empty() {
        String::new()
    } else {
        format!("[{}]", marks.join(" "))
    };
    writeln!(
        f,
        "table GDEF {{ GlyphClassDef @BASE, , {marks}, ; }} GDEF;"
    )?;
    Ok(f)
}

fn compile(source: String, order: &[Drawn]) -> anyhow::Result<Compilation> {
    let names = order.iter().map(|g| GlyphIdent::from(g.name.as_str()));
    let map = GlyphMap::new(names)?;
    let source: Arc<str> = source.into();
    let resolver = move |_: &Path| -> Result<Arc<str>, SourceLoadError> { Ok(source.clone()) };
    Compiler::<fea_rs::compile::NopFeatureProvider, fea_rs::compile::NopVariationInfo>::new(
        "features.fea",
        &map,
    )
    .with_resolver(resolver)
    .print_warnings(false)
    .compile()
    .map_err(|e| anyhow!("compiling the font's features: {}", e.display_verbose()))
}

fn outline(contours: &[Contour]) -> Outline {
    let Some(b) = Box2::of(contours) else {
        return Outline::Empty;
    };
    let point = |n: &Node| CurvePoint::new(n.x, n.y, n.on);
    let contour = |c: &Contour| c.iter().map(point).collect::<Vec<_>>().into();
    Outline::Simple(SimpleGlyph {
        bbox: Bbox {
            x_min: narrow(b.left),
            y_min: narrow(b.bottom),
            x_max: narrow(b.right),
            y_max: narrow(b.top),
        },
        contours: contours.iter().map(contour).collect(),
        instructions: Vec::new(),
        overlaps: true,
    })
}

fn names(language: &str, seed: u64) -> Name {
    let family = format!("{language} Script");
    let postscript: String = family.chars().filter(char::is_ascii_alphanumeric).collect();
    let version = "Version 1.000".to_owned();
    // In the order of their numbers, as the table wants them.
    let strings = [
        (NameId::COPYRIGHT_NOTICE, LICENCE.to_owned()),
        (NameId::FAMILY_NAME, family.clone()),
        (NameId::SUBFAMILY_NAME, "Regular".to_owned()),
        (
            NameId::UNIQUE_ID,
            format!("con-lang-gen:{seed}:{postscript}"),
        ),
        (NameId::FULL_NAME, family),
        (NameId::VERSION_STRING, version),
        (NameId::POSTSCRIPT_NAME, postscript),
        (NameId::LICENSE_DESCRIPTION, LICENCE.to_owned()),
        (NameId::LICENSE_URL, LICENCE_URL.to_owned()),
    ];
    let record = |(id, s): (NameId, String)| NameRecord::new(3, 1, 0x409, id, OffsetMarker::new(s));
    Name::new(strings.into_iter().map(record).collect())
}

/// Builds the font of a script. `language` names it, and `older` are shapes
/// to add at code points of their own.
pub fn build(
    script: &Script,
    older: &[(char, Glyph)],
    language: &str,
    seed: u64,
) -> anyhow::Result<(usize, Vec<u8>)> {
    let glyphs = glyphs(script, older);
    let count = u16::try_from(glyphs.len()).context("too many glyphs for a font")?;
    let layout = compile(features(&glyphs, script.direction)?, &glyphs)?;
    let mut font = layout.to_font_builder()?;

    let mut outlines = GlyfLocaBuilder::new();
    let (mut max_points, mut max_contours) = (0, 0);
    for g in &glyphs {
        outlines.add_glyph(&outline(&g.contours))?;
        max_points = max_points.max(g.contours.iter().map(Vec::len).sum());
        max_contours = max_contours.max(g.contours.len());
    }
    let (glyf, loca, format) = outlines.build();

    let boxes: Vec<Option<Box2>> = glyphs.iter().map(|g| Box2::of(&g.contours)).collect();
    let least = |f: fn(&Box2) -> i32| boxes.iter().flatten().map(f).min().unwrap_or(0);
    let most = |f: fn(&Box2) -> i32| boxes.iter().flatten().map(f).max().unwrap_or(0);
    let (left, right) = (least(|b| b.left), most(|b| b.right));
    let (bottom, top) = (least(|b| b.bottom), most(|b| b.top));
    let ascender = narrow(top.max(800));
    let descender = narrow(bottom.min(-200));
    let widest = glyphs.iter().map(|g| g.advance).max().unwrap_or(0);
    let right_bearings = glyphs.iter().zip(&boxes);
    let right_bearing = right_bearings
        .filter_map(|(g, b)| b.map(|b| i32::from(g.advance) - b.right))
        .min();

    let chars = || glyphs.iter().filter_map(|g| g.char.map(u32::from));
    // Code points past the first plane do not fit these fields.
    let index = |c: Option<u32>| u16::try_from(c.unwrap_or(0)).unwrap_or(u16::MAX);

    font.add_table(&Head {
        font_revision: Fixed::from_f64(1.0),
        flags: Flags::from_bits_truncate(0b11),
        units_per_em: UNITS_PER_EM,
        created: LongDateTime::new(DATE),
        modified: LongDateTime::new(DATE),
        x_min: narrow(left),
        y_min: narrow(bottom),
        x_max: narrow(right),
        y_max: narrow(top),
        mac_style: MacStyle::empty(),
        lowest_rec_ppem: 8,
        index_to_loc_format: i16::from(format == LocaFormat::Long),
        ..Head::default()
    })?
    .add_table(&Hhea::new(
        ascender.into(),
        descender.into(),
        0.into(),
        widest.into(),
        narrow(left).into(),
        narrow(right_bearing.unwrap_or(0)).into(),
        narrow(right).into(),
        1,
        0,
        0,
        count,
    ))?
    .add_table(&Maxp {
        num_glyphs: count,
        max_points: Some(u16::try_from(max_points).context("a glyph has too many points")?),
        max_contours: Some(u16::try_from(max_contours).context("a glyph has too many contours")?),
        max_composite_points: Some(0),
        max_composite_contours: Some(0),
        max_zones: Some(1),
        max_twilight_points: Some(0),
        max_storage: Some(0),
        max_function_defs: Some(0),
        max_instruction_defs: Some(0),
        max_stack_elements: Some(0),
        max_size_of_instructions: Some(0),
        max_component_elements: Some(0),
        max_component_depth: Some(0),
    })?
    .add_table(&Os2 {
        x_avg_char_width: narrow(
            glyphs.iter().map(|g| i32::from(g.advance)).sum::<i32>() / i32::from(count).max(1),
        ),
        // Any use, embedding included.
        fs_type: 0,
        ach_vend_id: Tag::new(b"NONE"),
        fs_selection: SelectionFlags::REGULAR | SelectionFlags::USE_TYPO_METRICS,
        us_first_char_index: index(chars().min()),
        us_last_char_index: index(chars().max()),
        s_typo_ascender: ascender,
        s_typo_descender: descender,
        s_typo_line_gap: 0,
        us_win_ascent: ascender.unsigned_abs(),
        us_win_descent: descender.unsigned_abs(),
        sx_height: Some(narrow(LETTER_HEIGHT)),
        s_cap_height: Some(narrow(LETTER_HEIGHT)),
        us_default_char: Some(0),
        us_break_char: Some(32),
        us_max_context: Some(2),
        ul_code_page_range_1: Some(1),
        ul_code_page_range_2: Some(0),
        ..Os2::default()
    })?
    .add_table(&Hmtx::new(
        glyphs
            .iter()
            .zip(&boxes)
            .map(|(g, b)| LongMetric {
                advance: g.advance,
                side_bearing: narrow(b.map_or(0, |b| b.left)),
            })
            .collect(),
        Vec::new(),
    ))?
    .add_table(&Cmap::from_mappings(glyphs.iter().enumerate().filter_map(
        |(k, g)| Some((g.char?, GlyphId::new(u32::try_from(k).ok()?))),
    ))?)?
    .add_table(&names(language, seed))?
    .add_table(&Post::new_v2(glyphs.iter().map(|g| g.name.as_str())))?
    .add_table(&glyf)?
    .add_table(&loca)?;
    Ok((glyphs.len(), font.build()))
}

/// The font of every written language, in tree order, and then those of the
/// peoples of other families whose scripts are shown.
pub fn fonts(record: &FamilyRecord) -> anyhow::Result<Vec<FontFile>> {
    let nodes = record.root.nodes();
    let written = nodes
        .into_iter()
        .filter_map(|n| Some((n, n.language.writing.as_ref()?)));
    let own = written.map(|(n, w)| {
        let evolved = writing_view::evolution(record, n);
        let older: Vec<(char, Glyph)> = evolved.into_iter().flat_map(|e| e.shapes).collect();
        (n.id.as_str(), display_name(n), w, older)
    });
    let others = writing_view::neighbours(record).into_iter();
    let others = others.map(|(l, w)| (l.id.as_str(), l.name.clone(), w, Vec::new()));
    own.chain(others)
        .map(|(id, name, w, older)| {
            let (glyphs, bytes) = build(&w.script, &older, &name, record.seed.0)
                .with_context(|| format!("building the font of {id}"))?;
            Ok(FontFile {
                key: writing_view::font_key(id),
                glyphs,
                bytes,
            })
        })
        .collect()
}
