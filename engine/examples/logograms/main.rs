//! A prototype of another way to make logograms: a sign is an arrangement
//! of components, and a component a few movements of the pen, so that only
//! the components have to be tried until they are clear and unlike.
//!
//! Writes a page with the signs of four hands, and prints how long each
//! took and how alike the most alike signs are.
//! `cargo run --release -p conlang-engine --example logograms -- 42 1000 out.html 100`
//!
//! The last number is the percentage of components that must be built around
//! an odd shape, such as a loop, a spiral or a wave. With none, scripts come
//! out in square blocks.

mod component;
mod hand;
mod likeness;
mod shape;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use component::{Kind, Mark, Taste};
use conlang_engine::Catalogue;
use conlang_engine::rng::{Probability, Seed, Stream};
use conlang_engine::writing::ink::Legible;

use hand::{Drawn, HANDS, Hand, Slot, Tool};
use likeness::Look;
use shape::Shape;

/// The side of the space of a sign, in font units, and its parts.
const SIDE: i32 = 900;
const GAP: i32 = 110;
const NARROW: i32 = 290;
const WIDE: i32 = SIDE - GAP - NARROW;
const HALF: i32 = (SIDE - GAP) / 2;
/// Between a frame and what it holds.
const MARGIN: i32 = 155;
const FULL: Slot = Slot {
    x: 0,
    y: 0,
    w: SIDE,
    h: SIDE,
};

/// Components of a script, and how unlike two must be.
const COMPONENTS: usize = 110;
const UNLIKE: u32 = 6;
/// How unlike two signs must look, in cells of stroke that do not match: a
/// stroke over half as long as a sign.
const APART: u32 = 10;

/// The kind of shape that holds another sign.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Frame {
    Wall,
    Gate,
    Cliff,
    Boat,
    /// A circle, and an arch: for hands that can draw them.
    Halo,
    Vault,
}

impl Frame {
    const SQUARE: [Self; 4] = [Self::Wall, Self::Gate, Self::Cliff, Self::Boat];
    const ROUND: [Self; 2] = [Self::Halo, Self::Vault];

    fn marks(self) -> Vec<Mark> {
        let m = |kind, a, b| Mark { kind, a, b };
        let (nw, ne, sw, se) = ((0, 12), (12, 12), (0, 0), (12, 0));
        match self {
            Self::Wall => vec![
                m(Kind::Down, nw, sw),
                m(Kind::Turn, nw, se),
                m(Kind::Across, sw, se),
            ],
            Self::Gate => vec![
                m(Kind::Down, nw, sw),
                m(Kind::Across, nw, ne),
                m(Kind::Hook, ne, se),
            ],
            Self::Cliff => vec![m(Kind::Across, (1, 12), ne), m(Kind::FallLeft, (1, 12), sw)],
            Self::Boat => vec![m(Kind::Corner, nw, se)],
            Self::Halo => vec![m(Kind::Ring, nw, se)],
            Self::Vault => vec![m(Kind::Shape(Shape::Arch), nw, se)],
        }
    }

    /// The space inside it.
    fn inside(self, hand: &Hand) -> Slot {
        let (left, foot, right) = match self {
            Self::Wall => (MARGIN, MARGIN, MARGIN),
            Self::Gate => (MARGIN, 0, MARGIN),
            Self::Cliff => (MARGIN + 40, 0, 0),
            Self::Boat => (MARGIN, MARGIN, 0),
            Self::Halo => (200, 200, 200),
            Self::Vault => (170, 0, 170),
        };
        let head = match self {
            Self::Boat => 0,
            Self::Halo => 200,
            Self::Vault => 230,
            _ => MARGIN,
        };
        let climb = |w: i32| w * hand.rise / 100;
        let w = SIDE - left - right;
        Slot {
            x: left,
            y: foot + climb(left),
            w,
            h: SIDE - climb(SIDE) - foot - head + climb(w),
        }
    }
}

/// Where the part that tells the meaning goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Home {
    Left,
    Right,
    Top,
    Foot,
    Around(Frame),
}

impl Home {
    /// The spaces of the two parts.
    fn slots(self, hand: &Hand, narrow: i32) -> (Slot, Slot) {
        let wide = SIDE - GAP - narrow;
        let tall = |x, w| Slot { x, w, ..FULL };
        let flat = |y, h| Slot { y, h, ..FULL };
        match self {
            Self::Left => (tall(0, narrow), tall(narrow + GAP, wide)),
            Self::Right => (tall(wide + GAP, narrow), tall(0, wide)),
            Self::Top => (flat(wide + GAP, narrow), flat(0, wide)),
            Self::Foot => (flat(0, narrow), flat(narrow + GAP, wide)),
            Self::Around(f) => (FULL, f.inside(hand)),
        }
    }
}

/// The two halves of a space, one above the other or side by side.
fn halves(s: Slot) -> (Slot, Slot) {
    if s.h > s.w {
        let h = (s.h - GAP) / 2;
        (
            Slot {
                y: s.y + s.h - h,
                h,
                ..s
            },
            Slot { h, ..s },
        )
    } else {
        let w = (s.w - GAP) / 2;
        (
            Slot { w, ..s },
            Slot {
                x: s.x + s.w - w,
                w,
                ..s
            },
        )
    }
}

/// The component that a sign has for its meaning, or a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Component(usize),
    Frame(Frame),
}

/// What a sign is made of: the part for its meaning and where that is, and
/// the one or two parts of the rest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Make(Home, Key, Vec<usize>);

struct Sign {
    ink: String,
    look: Look,
}

#[derive(Default)]
struct Tally {
    grown: u32,
    crowded: u32,
    unclear: u32,
    altered: u32,
    alike: u32,
    tried: u32,
    no_room: u32,
    sign_unclear: u32,
    sign_alike: u32,
}

struct Script<'a> {
    hand: &'a Hand,
    legible: &'a Legible,
    /// The percentage of components built around an odd motif.
    odd: u32,
    components: Vec<Vec<Mark>>,
    /// What each looks like alone.
    looks: Vec<Look>,
    /// Whether a component is clear in a space of some size.
    fits: BTreeMap<(usize, i32, i32), bool>,
    signs: Vec<Sign>,
    tally: Tally,
    /// Components that came out like another, what they were altered to, and
    /// that other.
    told_apart: Vec<[Vec<Mark>; 3]>,
    times: [Duration; 2],
}

fn clear(hand: &Hand, legible: &Legible, drawn: &[Drawn]) -> bool {
    legible.clear(&hand.glyph(drawn), hand.pen)
}

/// A liking of a script for some motifs over others, so that two scripts
/// written with one tool differ.
fn taste(hand: &Hand, rng: &mut Stream) -> Taste {
    hand.taste.map(|w| w * rng.range_inclusive(1, 5))
}

impl<'a> Script<'a> {
    fn new(hand: &'a Hand, legible: &'a Legible, odd: u32) -> Self {
        Self {
            odd,
            hand,
            legible,
            components: Vec::new(),
            looks: Vec::new(),
            fits: BTreeMap::new(),
            signs: Vec::new(),
            tally: Tally::default(),
            told_apart: Vec::new(),
            times: [Duration::ZERO; 2],
        }
    }

    /// The component most like some marks, and how unlike it is.
    fn nearest(&self, marks: &[Mark]) -> (usize, u32) {
        let all = self.components.iter().enumerate();
        all.map(|(k, c)| (k, component::distance(c, marks)))
            .min_by_key(|&(_, d)| d)
            .unwrap_or((0, u32::MAX))
    }

    /// Whether a component is unlike all others, in its movements and to the
    /// eye.
    fn unlike(&self, marks: &[Mark]) -> bool {
        let look = Look::of(&self.hand.draw(marks, FULL));
        self.nearest(marks).1 >= UNLIKE && self.looks.iter().all(|l| l.distance(&look) >= APART)
    }

    fn usable(&mut self, marks: &[Mark]) -> bool {
        if !(2..=component::MOST).contains(&component::strokes(marks)) {
            self.tally.crowded += 1;
            return false;
        }
        // Clear alone, and in the larger part of a sign.
        let spaces = [FULL, Slot { w: WIDE, ..FULL }, Slot { h: WIDE, ..FULL }];
        let ok = |s: &Slot| clear(self.hand, self.legible, &self.hand.draw(marks, *s));
        let ok = ok(&spaces[0]) && (ok(&spaces[1]) || ok(&spaces[2]));
        self.tally.unclear += u32::from(!ok);
        ok
    }

    fn grow_components(&mut self, rng: &mut Stream) {
        let taste = taste(self.hand, rng);
        // A few favourites, so that not all scripts have every shape.
        let odd_taste = if self.odd > 0 {
            self.hand.odd.map(|w| w * [0, 1, 1, 2, 5][rng.index(5)])
        } else {
            self.hand.odd
        };
        while self.components.len() < COMPONENTS && self.tally.grown < 20_000 {
            self.tally.grown += 1;
            let mut marks = if self.odd > 0 && rng.chance(Probability::percent(self.odd)) {
                component::grow_odd(&taste, &odd_taste, rng)
            } else {
                component::grow(&taste, rng)
            };
            if !self.usable(&marks) {
                continue;
            }
            let mut unlike = self.unlike(&marks);
            let first = marks.clone();
            for _ in 0..3 {
                if unlike {
                    break;
                }
                let other = component::altered(&marks, rng);
                if self.usable(&other) {
                    marks = other;
                    unlike = self.unlike(&marks);
                }
            }
            if !unlike {
                self.tally.alike += 1;
                continue;
            }
            if first != marks {
                self.tally.altered += 1;
                let like = self.components[self.nearest(&first).0].clone();
                self.told_apart.push([like, first, marks.clone()]);
            }
            self.looks.push(Look::of(&self.hand.draw(&marks, FULL)));
            self.components.push(marks);
        }
    }

    fn fits(&mut self, k: usize, s: Slot) -> bool {
        let (hand, legible, components) = (self.hand, self.legible, &self.components);
        *self
            .fits
            .entry((k, s.w, s.h))
            .or_insert_with(|| clear(hand, legible, &hand.draw(&components[k], s)))
    }

    /// Adds a sign of so many parts, if it is clear and like no other.
    fn add(&mut self, drawn: &[Drawn], parts: u32) -> bool {
        let glyph = self.hand.glyph(drawn);
        let look = Look::of(drawn);
        if self.signs.iter().any(|s| s.look.distance(&look) < APART) {
            self.tally.sign_alike += 1;
            return false;
        }
        // Small blots are allowed to each part, as they were to it alone.
        let legible = Legible {
            filled: self.legible.filled * parts,
            blotted: self.legible.blotted * parts,
            ..self.legible.clone()
        };
        if !legible.clear(&glyph, self.hand.pen) {
            self.tally.sign_unclear += 1;
            return false;
        }
        let ink = self.hand.ink(drawn);
        self.signs.push(Sign { ink, look });
        true
    }

    /// Where the parts of a sign go, if there is room for them.
    fn placed(&mut self, make: &Make) -> Option<Vec<Drawn>> {
        let &Make(home, key, ref rest) = make;
        [NARROW, HALF].into_iter().find_map(|narrow| {
            let (first, second) = home.slots(self.hand, narrow);
            let mut parts: Vec<(usize, Slot)> = match rest.as_slice() {
                &[a, b] => {
                    let (p, q) = halves(second);
                    vec![(a, p), (b, q)]
                }
                rest => rest.iter().map(|&k| (k, second)).collect(),
            };
            let mut out = match key {
                Key::Component(k) => {
                    parts.insert(0, (k, first));
                    Vec::new()
                }
                Key::Frame(f) => self.hand.draw(&f.marks(), FULL),
            };
            for (k, s) in parts {
                if !self.fits(k, s) {
                    return None;
                }
                out.extend(self.hand.draw(&self.components[k], s));
            }
            Some(out)
        })
    }

    /// The parts that tell meanings, each with its place, most used first.
    fn keys(&mut self, rng: &mut Stream) -> Vec<(Home, Key)> {
        let mut simple: Vec<usize> = (0..self.components.len()).collect();
        simple.sort_by_key(|&k| component::strokes(&self.components[k]));
        simple.truncate(COMPONENTS * 2 / 3);
        rng.shuffle(&mut simple);
        let homes = [Home::Left, Home::Top, Home::Right, Home::Foot];
        // Scripts differ in how they like to put signs together.
        let liking = self.hand.homes.map(|w| w * rng.range_inclusive(1, 3));
        let mut out = Vec::new();
        let mut looks: Vec<(Home, Look)> = Vec::new();
        for k in simple {
            let home = homes[rng.weighted_index(&liking).unwrap_or(0)];
            let slot = home.slots(self.hand, NARROW).0;
            // A difference that shows in a whole sign may not in a part of it.
            let look = Look::of(&self.hand.draw(&self.components[k], slot));
            let alike = |(h, l): &(Home, Look)| *h == home && l.distance(&look) < APART;
            // Round parts need more room than half-empty ones, and may take it.
            let fits = self.fits(k, slot)
                || self.hand.in_shape && self.fits(k, home.slots(self.hand, HALF).0);
            if out.len() < 32 && fits && !looks.iter().any(alike) {
                looks.push((home, look));
                out.push((home, Key::Component(k)));
            }
        }
        let soft = matches!(self.hand.tool, Tool::Brush | Tool::Reed);
        let frames: &[Frame] = match (self.hand.in_shape, soft) {
            (false, _) => &Frame::SQUARE,
            (true, true) => &Frame::ROUND,
            (true, false) => &[],
        };
        for &f in frames {
            let at = rng.index(out.len() + 1);
            out.insert(at, (Home::Around(f), Key::Frame(f)));
        }
        out
    }

    fn compose(&mut self, number: usize, rng: &mut Stream) {
        for k in 0..self.components.len().min(number) {
            let drawn = self.hand.draw(&self.components[k], FULL);
            self.add(&drawn, 1);
        }
        let keys = self.keys(rng);
        // Not Zipf's law outright, or the first would be a quarter of all.
        let weights: Vec<u32> = (0..keys.len() as u32).map(|k| 1000 / (k + 6)).collect();
        let mut uses = vec![0u32; self.components.len()];
        let mut done: BTreeSet<Make> = BTreeSet::new();
        while self.signs.len() < number && self.tally.tried < 50_000 {
            self.tally.tried += 1;
            let Some(k) = rng.weighted_index(&weights) else {
                return;
            };
            let (home, key) = keys[k];
            let parts = if rng.chance(Probability::percent(25)) {
                2
            } else {
                1
            };
            let free: Vec<u32> = uses.iter().map(|u| 1000 / (1 + u)).collect();
            let rest = rng.weighted_sample_indices(&free, parts);
            if rest.iter().any(|&r| key == Key::Component(r)) {
                continue;
            }
            let make = Make(home, key, rest.clone());
            if done.contains(&make) {
                continue;
            }
            let Some(drawn) = self.placed(&make) else {
                self.tally.no_room += 1;
                continue;
            };
            if self.add(&drawn, 1 + parts as u32) {
                rest.iter().for_each(|&r| uses[r] += 1);
                done.insert(make);
            }
        }
    }

    /// Of each sign, the one most like it and how unlike that is.
    fn neighbours(&self) -> Vec<(u32, usize, usize)> {
        let near = |k: usize| {
            let others = self.signs.iter().enumerate().filter(|&(j, _)| j != k);
            others
                .map(|(j, s)| (s.look.distance(&self.signs[k].look), k, j))
                .min()
        };
        (0..self.signs.len()).filter_map(near).collect()
    }
}

/// A sign as an image, `px` high.
fn image(ink: &str, px: u32) -> String {
    format!(
        "<svg width='{px}' height='{px}' viewBox='-60 -960 1020 1020'><path transform='scale(1,-1)' d='{ink}'/></svg>"
    )
}

fn section(s: &Script, page: &mut String) {
    let near = s.neighbours();
    let mut sorted: Vec<u32> = near.iter().map(|n| n.0).collect();
    sorted.sort_unstable();
    let at = |percent: usize| sorted[(sorted.len() - 1) * percent / 100];
    let t = &s.tally;
    let ms = s.times.map(|d| d.as_millis());
    println!(
        "{}: {} signs of {} components; {} ms components, {} ms signs\n  \
         components: {} grown, {} too many or few strokes, {} unclear, {} altered to be unlike, {} given up as alike\n  \
         signs: {} tried, {} no room, {} unclear, {} alike\n  \
         nearest: least {}, tenth {}, median {}",
        s.hand.name,
        s.signs.len(),
        s.components.len(),
        ms[0],
        ms[1],
        t.grown,
        t.crowded,
        t.unclear,
        t.altered,
        t.alike,
        t.tried,
        t.no_room,
        t.sign_unclear,
        t.sign_alike,
        at(0),
        at(10),
        at(50),
    );
    let _ = write!(
        page,
        "<h2>{}</h2><p>{}. {} signs from {} components in {} ms. Unlikeness of the nearest lookalike: least {}, median {}; at least {APART} is asked.</p><div class='big'>",
        s.hand.name,
        s.hand.about,
        s.signs.len(),
        s.components.len(),
        ms[0] + ms[1],
        at(0),
        at(50),
    );
    for k in (0..s.signs.len())
        .step_by((s.signs.len() / 20).max(1))
        .take(20)
    {
        *page += &image(&s.signs[k].ink, 92);
    }
    *page += "</div><h3>All signs</h3><div class='all'>";
    for sign in &s.signs {
        *page += &image(&sign.ink, 40);
    }
    *page += "</div><h3>The pairs most alike</h3><div class='pairs'>";
    let mut pairs: Vec<_> = near
        .iter()
        .map(|&(d, a, b)| (d, a.min(b), a.max(b)))
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    for (d, a, b) in pairs.into_iter().take(12) {
        let (a, b) = (image(&s.signs[a].ink, 60), image(&s.signs[b].ink, 60));
        let _ = write!(page, "<span>{a}{b}<i>{d}</i></span>");
    }
    *page += "</div><h3>Told apart: a component, a new one too like it, and what the new one became</h3><div class='pairs'>";
    for three in s.told_apart.iter().take(10) {
        let drawn = three.each_ref().map(|m| {
            let ink = s.hand.ink(&s.hand.draw(m, FULL));
            image(&ink, 52)
        });
        let _ = write!(page, "<span>{}</span>", drawn.concat());
    }
    *page += "</div>";
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |k: usize| args.get(k).and_then(|s| s.parse::<u64>().ok());
    let seed = Seed(number(0).unwrap_or(42));
    let many = usize::try_from(number(1).unwrap_or(1000)).expect("a small number");
    let out = args.get(2).map_or("logograms.html", String::as_str);
    let legible = Catalogue::load_default()
        .expect("data loads")
        .writing
        .shapes
        .legible;
    let odd = u32::try_from(number(3).unwrap_or(0)).expect("a percentage");
    let mut page = String::from(
        "<!DOCTYPE html><meta charset='utf-8'><title>Logograms</title><style>\
         body{font:15px/1.5 Georgia,serif;margin:24px auto;width:1440px;background:#fff;color:#111}\
         svg path{stroke:#111;stroke-width:7;stroke-linejoin:round}\
         .big svg{margin:6px 24px}.all{line-height:0}.all svg{margin:4px 4px}\
         .pairs span{display:inline-block;margin:4px 14px;border:1px solid #ddd;padding:4px}\
         .pairs i{color:#777;margin-left:6px}h2{margin-top:48px}</style>",
    );
    let _ = write!(
        page,
        "<h1>{many} logograms in four hands, seed {}, {odd}% odd shapes</h1>",
        seed.0
    );
    let mut first: Vec<Vec<Mark>> = Vec::new();
    let hands = HANDS.map(|h| Hand {
        in_shape: odd >= 50,
        ..h
    });
    for hand in &hands {
        let mut rng = Stream::derive(seed, "logograms", hand.name);
        let mut s = Script::new(hand, &legible, odd);
        let start = Instant::now();
        s.grow_components(&mut rng);
        s.times[0] = start.elapsed();
        s.compose(many, &mut rng);
        s.times[1] = start.elapsed() - s.times[0];
        section(&s, &mut page);
        if first.is_empty() {
            first = s.components;
        }
    }
    page += "<h2>The same components in each hand</h2><p>A component is a list of movements, so another tool can draw it.</p>";
    for hand in &hands {
        page += "<div class='all'>";
        for marks in first.iter().take(24) {
            page += &image(&hand.ink(&hand.draw(marks, FULL)), 50);
        }
        page += "</div>";
    }
    std::fs::write(out, page).expect("the page can be written");
}
