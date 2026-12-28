//! Signs for words, put together from simpler signs: a part for the kind of
//! meaning, which the words of a semantic field share and which has its
//! place in the sign, and beside it the sign of the syllable the word begins
//! with, or of the first two. Most Chinese characters are made so. Where two
//! words would get one sign, or a part has no room, another part is taken.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::component::{Kind, Move};
use super::hand::{Artist, SIDE, SUNK, Slot, Taken};
use super::likeness::Look;
use super::script::{Nib, SignId};
use super::shape::Shape;
use super::stroke::Glyph;
use crate::rng::{Probability, Stream};

/// The white between two parts, and the widths of narrow ones.
const GAP: i32 = 110;
const NARROW: i32 = 290;
const HALF: i32 = (SIDE - GAP) / 2;
/// Between a frame and what it holds.
const MARGIN: i32 = 155;
const FULL: Slot = Slot {
    x: 0,
    y: -SUNK,
    w: SIDE,
    h: SIDE,
};
/// How many parts there are to choose from beside the syllables.
const SPARE: usize = 40;

/// The kind of shape that holds the rest of a sign.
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

    fn moves(self) -> Vec<Move> {
        let m = |kind, a, b| Move { kind, a, b };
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

    /// The space inside it, for a hand whose strokes rise so many percent.
    fn inside(self, rise: i32) -> Slot {
        let (left, foot, right, head) = match self {
            Self::Wall => (MARGIN, MARGIN, MARGIN, MARGIN),
            Self::Gate => (MARGIN, 0, MARGIN, MARGIN),
            Self::Cliff => (MARGIN + 40, 0, 0, MARGIN),
            Self::Boat => (MARGIN, MARGIN, 0, 0),
            Self::Halo => (200, 200, 200, 200),
            Self::Vault => (170, 0, 170, 230),
        };
        let climb = |w: i32| w * rise / 100;
        let w = SIDE - left - right;
        Slot {
            x: left,
            y: FULL.y + foot + climb(left),
            w,
            h: SIDE - climb(SIDE) - foot - head + climb(w),
        }
    }
}

/// Where the part for the meaning goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Home {
    Left,
    Top,
    Right,
    Foot,
    Around(Frame),
}

impl Home {
    /// The spaces of the two parts.
    fn slots(self, rise: i32, narrow: i32) -> (Slot, Slot) {
        let wide = SIDE - GAP - narrow;
        let tall = |x, w| Slot { x, w, ..FULL };
        let flat = |y, h| Slot {
            y: FULL.y + y,
            h,
            ..FULL
        };
        match self {
            Self::Left => (tall(0, narrow), tall(narrow + GAP, wide)),
            Self::Right => (tall(wide + GAP, narrow), tall(0, wide)),
            Self::Top => (flat(wide + GAP, narrow), flat(0, wide)),
            Self::Foot => (flat(0, narrow), flat(narrow + GAP, wide)),
            Self::Around(f) => (FULL, f.inside(rise)),
        }
    }
}

/// The two halves of a space, one above the other or side by side.
fn halves(s: Slot) -> [Slot; 2] {
    if s.h > s.w {
        let h = (s.h - GAP) / 2;
        let y = s.y + s.h - h;
        [Slot { y, h, ..s }, Slot { h, ..s }]
    } else {
        let w = (s.w - GAP) / 2;
        let x = s.x + s.w - w;
        [Slot { w, ..s }, Slot { x, w, ..s }]
    }
}

/// The part for a kind of meaning.
struct Key {
    home: Home,
    moves: Vec<Move>,
    look: Look,
}

/// A sign for a word, and the syllable whose sign is in it.
pub struct Compound {
    pub glyph: Glyph,
    pub sound: Option<SignId>,
}

/// Makes the signs for the words of one script.
pub struct Composer<'a> {
    artist: Artist<'a>,
    /// The components of the syllables' signs.
    syllables: BTreeMap<SignId, Vec<Move>>,
    spare: Vec<Vec<Move>>,
    /// How this script likes to put signs together.
    homes: [u32; 4],
    /// Frames not taken by a field yet.
    frames: Vec<Frame>,
    keys: BTreeMap<String, Option<Key>>,
    /// Whether some movements are clear in a space of some size, for those
    /// asked about before.
    known: RefCell<BTreeMap<Space, bool>>,
}

/// Some movements, and the width and height to draw them in.
type Space = (Vec<Move>, i32, i32);

impl<'a> Composer<'a> {
    pub fn new(
        artist: Artist<'a>,
        syllables: BTreeMap<SignId, Vec<Move>>,
        rng: &mut Stream,
    ) -> Self {
        let mut own = Taken::default();
        for _ in 0..SPARE {
            let _ = artist.sign(&mut own, rng);
        }
        let h = &artist.style.homes;
        let homes = [h.left, h.top, h.right, h.foot].map(|w| w * rng.range_inclusive(1, 3));
        let mut frames = match (artist.hand.odd >= 50, artist.hand.nib) {
            (false, _) => Frame::SQUARE.to_vec(),
            (true, Nib::Knife | Nib::Wedge) => Vec::new(),
            (true, _) => Frame::ROUND.to_vec(),
        };
        rng.shuffle(&mut frames);
        Self {
            spare: own.made().to_vec(),
            artist,
            syllables,
            homes,
            frames,
            keys: BTreeMap::new(),
            known: RefCell::default(),
        }
    }

    fn rise(&self) -> i32 {
        i32::from(self.artist.style.rise)
    }

    fn fits(&self, moves: &[Move], slot: Slot) -> bool {
        let clear = || self.artist.clear(&self.artist.draw(moves, slot));
        let mut known = self.known.borrow_mut();
        let space = (moves.to_vec(), slot.w, slot.h);
        *known.entry(space).or_insert_with(clear)
    }

    /// Chooses the part for a field: one that is simple, has room in its
    /// place, and is like no other in that place.
    fn key(&self, frame: Option<Frame>, rng: &mut Stream) -> Option<Key> {
        if let Some(f) = frame {
            let moves = f.moves();
            return Some(Key {
                look: Look::of(&self.artist.draw(&moves, FULL)),
                home: Home::Around(f),
                moves,
            });
        }
        let homes = [Home::Left, Home::Top, Home::Right, Home::Foot];
        let order = rng.sample_indices(self.spare.len(), self.spare.len());
        order.into_iter().find_map(|k| {
            let moves = &self.spare[k];
            let home = homes[rng.weighted_index(&self.homes).unwrap_or(0)];
            let slot = home.slots(self.rise(), NARROW).0;
            // A difference that shows in a whole sign may not in a part.
            let look = Look::of(&self.artist.draw(moves, slot));
            let least = self.artist.data.shapes.min_distance;
            let alike =
                |k: &&Key| k.moves == *moves || k.home == home && k.look.distance(&look) < least;
            let fits = self.fits(moves, slot) || self.fits(moves, home.slots(self.rise(), HALF).0);
            (fits && !self.keys.values().flatten().any(|k| alike(&k))).then(|| Key {
                home,
                moves: moves.clone(),
                look,
            })
        })
    }

    /// The parts drawn in their places, if there is room for each.
    fn placed(&self, key: &Key, rest: &[&[Move]]) -> Option<Glyph> {
        let framed = matches!(key.home, Home::Around(_));
        [NARROW, HALF].into_iter().find_map(|narrow| {
            let (first, second) = key.home.slots(self.rise(), narrow);
            if !framed && !self.fits(&key.moves, first) {
                return None;
            }
            let mut out = self.artist.draw(&key.moves, first);
            let slots = match rest.len() {
                1 => vec![second],
                _ => halves(second).to_vec(),
            };
            for (moves, slot) in rest.iter().zip(slots) {
                if !self.fits(moves, slot) {
                    return None;
                }
                out.0.extend(self.artist.draw(moves, slot).0);
            }
            Some(out)
        })
    }

    /// A sign for a word of a field that begins with some syllables. `None`
    /// if nothing would do.
    pub fn compose(
        &mut self,
        field: &str,
        said: &[SignId],
        taken: &mut Taken,
        rng: &mut Stream,
    ) -> Option<Compound> {
        if !self.keys.contains_key(field) {
            // A frame for one field in five, while there are any.
            let framed = rng.chance(Probability::percent(20));
            let frame = framed.then(|| self.frames.pop()).flatten();
            let key = self.key(frame, rng);
            self.keys.insert(field.to_owned(), key);
        }
        let key = self.keys.get(field)?.as_ref()?;
        let sound = said.first().copied();
        let of = |id: &SignId| self.syllables.get(id).map(Vec::as_slice);
        let first = sound.as_ref().and_then(of);
        let second = said.get(1).and_then(of);
        let order = rng.sample_indices(self.spare.len(), self.spare.len());
        let spare = order.iter().map(|&k| self.spare[k].as_slice());
        // What it says, then what it says and something more, and then
        // anything.
        let one = first.map(|f| (true, vec![f]));
        let two = first.zip(second).map(|(f, s)| (true, vec![f, s]));
        let more = first.into_iter().flat_map(|f| {
            let spare = spare.clone();
            spare.map(move |s| (true, vec![f, s]))
        });
        let plain = spare.clone().map(|s| (false, vec![s]));
        let mut ways = one.into_iter().chain(two).chain(more).chain(plain);
        let (artist, least) = (&self.artist, self.artist.data.shapes.min_distance);
        let found = ways.find_map(|(says, rest)| {
            let glyph = self.placed(key, &rest)?.settled();
            let parts = u32::try_from(rest.len()).unwrap_or(1) + 1;
            let legible = artist.data.shapes.legible.of_parts(parts);
            let good =
                taken.is_apart(artist.hand, &glyph, least) && artist.hand.clear(&legible, &glyph);
            good.then_some((says, glyph))
        });
        let (says, glyph) = found?;
        taken.add(artist.hand, &glyph);
        Some(Compound {
            glyph,
            sound: sound.filter(|_| says),
        })
    }

    /// A sign for a word that is drawn whole.
    pub fn whole(&self, taken: &mut Taken, rng: &mut Stream) -> Glyph {
        self.artist.sign(taken, rng)
    }
}
