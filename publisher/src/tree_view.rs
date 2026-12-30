//! The family tree as a circular figure: the proto-language at the centre,
//! time running outwards to the present on the outer circle. Each language
//! that split is an arc at its date, joining the radial lines out to its
//! daughters; living languages end on the outer circle, extinct ones
//! inside it at the date of their texts. Dashed rings mark the millennia.
//!
//! Coordinates are polar and integral: angles in tenths of a degree,
//! counterclockwise from the right, and radii in tenths of a millimetre.
//! TikZ does the trigonometry, so no floating-point result in the
//! publisher depends on the platform.

use conlang_engine::record::LanguageNode;
use serde::Serialize;

/// The radius of the present, in tenths of a millimetre.
const OUTER: u32 = 520;
/// The middle of the gap the leaves leave for the ring labels: straight down.
const GAP: u32 = 2700;
/// Rings closer to the centre than this, in tenths of a millimetre, would
/// sit under the proto-language's name and are left out.
const MIN_RING: u32 = 80;

/// A polar point, as a TikZ coordinate: "(123.4:42.3mm)", the angle in
/// degrees and the radius in millimetres.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Polar(String);

impl Polar {
    fn new(angle: u32, radius: u32) -> Self {
        Self(format!("({}:{}mm)", tenths(angle % 3600), tenths(radius)))
    }
}

/// An integer in tenths, as a decimal.
fn tenths(n: u32) -> String {
    format!("{}.{}", n / 10, n % 10)
}

/// A radial line from a language's split out to one daughter.
#[derive(Debug, Serialize)]
pub struct Spoke {
    pub from: Polar,
    pub to: Polar,
}

/// An arc at a language's date, joining its daughters' spokes.
#[derive(Debug, Serialize)]
pub struct Arc {
    pub start: Polar,
    /// The angles, as TikZ's `arc` wants them.
    pub start_angle: String,
    pub end_angle: String,
    pub radius: String,
}

/// A language on the figure.
#[derive(Debug, Serialize)]
pub struct Point {
    pub at: Polar,
    /// The language's node id, for the link to its chapter.
    pub key: String,
    pub name: String,
    /// `proto`, `ancestor`, `living` or `extinct`.
    pub status: String,
    /// For a leaf: the label's rotation and anchor, so it reads outwards
    /// and never upside down.
    pub rotate: String,
    pub anchor: String,
    /// Just beyond the point, where a leaf's label starts.
    pub label_at: Polar,
}

/// A ring at a millennium.
#[derive(Debug, Serialize)]
pub struct Ring {
    pub radius: String,
    /// Where its label goes, in the gap below the centre.
    pub label_at: Polar,
    /// Before the present.
    pub years: u32,
}

#[derive(Debug, Serialize)]
pub struct TreeFigure {
    pub spokes: Vec<Spoke>,
    pub arcs: Vec<Arc>,
    pub points: Vec<Point>,
    pub rings: Vec<Ring>,
    pub outer: String,
    pub present_label: Polar,
}

/// A node with its place on the figure.
struct Placed<'a> {
    node: &'a LanguageNode,
    angle: u32,
    radius: u32,
    /// The angles of the first and last leaf below it (or its own).
    span: (u32, u32),
    children: Vec<Placed<'a>>,
}

fn leaves(node: &LanguageNode) -> usize {
    if node.children.is_empty() {
        1
    } else {
        node.children.iter().map(leaves).sum()
    }
}

/// Places the leaves at even angles in tree order, a whole step from the
/// middle of the gap on either side. An ancestor goes halfway between two
/// neighbouring daughters' leaves, as near the middle of its daughters as
/// can be. Nothing else lies on that line further out, so its name has room
/// there, and no two ancestors share one.
fn place<'a>(node: &'a LanguageNode, age: u32, next: &mut u32, step: u32) -> Placed<'a> {
    let radius = OUTER * age.saturating_sub(node.date_bp) / age.max(1);
    if node.children.is_empty() {
        *next += 1;
        let angle = GAP + *next * step;
        return Placed {
            node,
            angle,
            radius,
            span: (angle, angle),
            children: Vec::new(),
        };
    }
    let children: Vec<Placed<'a>> = node
        .children
        .iter()
        .map(|c| place(c, age, next, step))
        .collect();
    let first = children.first().map_or((0, 0), |c| (c.angle, c.span.0));
    let last = children.last().map_or((0, 0), |c| (c.angle, c.span.1));
    let middle = u32::midpoint(first.0, last.0);
    let angle = children
        .windows(2)
        .map(|w| u32::midpoint(w[0].span.1, w[1].span.0))
        .min_by_key(|a| a.abs_diff(middle))
        .unwrap_or(middle);
    Placed {
        node,
        angle,
        radius,
        span: (first.1, last.1),
        children,
    }
}

/// The label of a leaf at `angle` reads outwards: on the left half it is
/// turned round so it is not upside down.
fn orientation(angle: u32) -> (String, &'static str) {
    let a = angle % 3600;
    if (900..2700).contains(&a) {
        (tenths((a + 1800) % 3600), "east")
    } else {
        (tenths(a), "west")
    }
}

fn walk(p: &Placed<'_>, name_of: &dyn Fn(&LanguageNode) -> String, fig: &mut TreeFigure) {
    let status = if p.node.history.is_none() {
        "proto"
    } else if !p.children.is_empty() {
        "ancestor"
    } else if p.node.date_bp > 0 {
        "extinct"
    } else {
        "living"
    };
    let (rotate, anchor) = orientation(p.angle);
    fig.points.push(Point {
        at: Polar::new(p.angle, p.radius),
        key: p.node.id.clone(),
        name: name_of(p.node),
        status: status.to_owned(),
        rotate,
        anchor: anchor.to_owned(),
        label_at: Polar::new(p.angle, p.radius + 20),
    });
    if let (Some(first), Some(last)) = (p.children.first(), p.children.last())
        && p.radius > 0
        && first.angle != last.angle
    {
        fig.arcs.push(Arc {
            start: Polar::new(first.angle, p.radius),
            start_angle: tenths(first.angle),
            end_angle: tenths(last.angle),
            radius: format!("{}mm", tenths(p.radius)),
        });
    }
    for c in &p.children {
        fig.spokes.push(Spoke {
            from: Polar::new(c.angle, p.radius),
            to: Polar::new(c.angle, c.radius),
        });
        walk(c, name_of, fig);
    }
}

/// The circular figure of a family tree. `name_of` gives each language's
/// name as the pamphlet prints it.
#[must_use]
pub fn figure(root: &LanguageNode, name_of: &dyn Fn(&LanguageNode) -> String) -> TreeFigure {
    let age = root.date_bp.max(1);
    let n = u32::try_from(leaves(root)).unwrap_or(1).max(1);
    let placed = place(root, age, &mut 0, 3600 / (n + 1));
    let mut fig = TreeFigure {
        spokes: Vec::new(),
        arcs: Vec::new(),
        points: Vec::new(),
        rings: Vec::new(),
        outer: format!("{}mm", tenths(OUTER)),
        present_label: Polar::new(GAP, OUTER + 25),
    };
    walk(&placed, name_of, &mut fig);
    fig.rings = (1..)
        .map(|k| k * 1000)
        .take_while(|&years| years < age)
        .map(|years| (years, OUTER * (age - years) / age))
        .filter(|&(_, radius)| radius >= MIN_RING)
        .map(|(years, radius)| Ring {
            radius: format!("{}mm", tenths(radius)),
            label_at: Polar::new(GAP, radius),
            years,
        })
        .collect();
    fig
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenths_format_as_decimals() {
        assert_eq!(tenths(0), "0.0");
        assert_eq!(tenths(1234), "123.4");
        assert_eq!(Polar::new(3700, 15), Polar("(10.0:1.5mm)".to_owned()));
    }

    #[test]
    fn labels_never_read_upside_down() {
        assert_eq!(orientation(450), ("45.0".to_owned(), "west"));
        assert_eq!(orientation(1800), ("0.0".to_owned(), "east"));
        assert_eq!(orientation(3150), ("315.0".to_owned(), "west"));
    }
}
