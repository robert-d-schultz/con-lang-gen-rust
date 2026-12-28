//! Shapes that are drawn in one movement and are more than a line: loops,
//! spirals, waves and the like.

/// Right and down, in twenty-fourths of the space of the shape.
type Spot = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    Spiral,
    /// A stem that ends in a curl.
    Crook,
    Drop,
    Eye,
    Arch,
    Wave,
    Snake,
    /// A line that crosses itself, its ends to the side or on top.
    Fish,
    Ribbon,
    Eight,
    Triangle,
    Zigzag,
}

/// Where a shape starts, and its curves: the control point and the end of
/// each. The ends are the outermost places, so that a tool that cannot draw
/// curves can draw lines between them.
pub struct Path {
    pub start: Spot,
    pub curves: &'static [(Spot, Spot)],
}

impl Shape {
    /// Whether it has corners in any hand.
    pub(super) const fn angular(self) -> bool {
        matches!(self, Self::Triangle | Self::Zigzag)
    }

    pub(super) const fn path(self) -> Path {
        let (start, curves): (Spot, &'static [(Spot, Spot)]) = match self {
            Self::Spiral => (
                (24, 12),
                &[
                    ((24, 0), (12, 0)),
                    ((0, 0), (0, 12)),
                    ((0, 24), (11, 24)),
                    ((19, 24), (19, 14)),
                    ((19, 7), (12, 7)),
                    ((7, 7), (7, 12)),
                    ((7, 16), (12, 16)),
                ],
            ),
            Self::Crook => (
                (0, 24),
                &[
                    ((0, 16), (0, 8)),
                    ((0, 0), (12, 0)),
                    ((24, 0), (24, 7)),
                    ((24, 14), (16, 14)),
                    ((10, 14), (10, 8)),
                ],
            ),
            Self::Drop => (
                (12, 0),
                &[
                    ((0, 10), (0, 16)),
                    ((0, 24), (12, 24)),
                    ((24, 24), (24, 16)),
                    ((24, 10), (12, 0)),
                ],
            ),
            Self::Eye => (
                (0, 12),
                &[
                    ((6, 0), (12, 0)),
                    ((18, 0), (24, 12)),
                    ((18, 24), (12, 24)),
                    ((6, 24), (0, 12)),
                ],
            ),
            Self::Arch => ((0, 24), &[((0, 0), (12, 0)), ((24, 0), (24, 24))]),
            Self::Wave => (
                (0, 12),
                &[
                    ((2, 0), (6, 0)),
                    ((10, 0), (12, 12)),
                    ((14, 24), (18, 24)),
                    ((22, 24), (24, 12)),
                ],
            ),
            Self::Snake => (
                (24, 5),
                &[
                    ((20, 0), (12, 0)),
                    ((0, 0), (0, 6)),
                    ((0, 12), (12, 12)),
                    ((24, 12), (24, 18)),
                    ((24, 24), (12, 24)),
                    ((4, 24), (0, 19)),
                ],
            ),
            Self::Fish => (
                (24, 0),
                &[
                    ((18, 24), (8, 24)),
                    ((0, 24), (0, 12)),
                    ((0, 0), (8, 0)),
                    ((18, 0), (24, 24)),
                ],
            ),
            Self::Ribbon => (
                (0, 0),
                &[
                    ((24, 6), (24, 16)),
                    ((24, 24), (12, 24)),
                    ((0, 24), (0, 16)),
                    ((0, 6), (24, 0)),
                ],
            ),
            Self::Eight => (
                (12, 11),
                &[
                    ((3, 9), (3, 5)),
                    ((3, 0), (12, 0)),
                    ((21, 0), (21, 5)),
                    ((21, 9), (12, 11)),
                    ((0, 13), (0, 18)),
                    ((0, 24), (12, 24)),
                    ((24, 24), (24, 18)),
                    ((24, 13), (12, 11)),
                ],
            ),
            Self::Triangle => (
                (12, 0),
                &[
                    ((6, 12), (0, 24)),
                    ((12, 24), (24, 24)),
                    ((18, 12), (12, 0)),
                ],
            ),
            Self::Zigzag => (
                (0, 24),
                &[
                    ((3, 12), (6, 0)),
                    ((9, 12), (12, 24)),
                    ((15, 12), (18, 0)),
                    ((21, 12), (24, 24)),
                ],
            ),
        };
        Path { start, curves }
    }
}
