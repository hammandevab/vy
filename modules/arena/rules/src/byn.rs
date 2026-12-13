//! Byn: the ground of the game where the last one standing wins
//! ([`crate::mode::LAST`]). A village 144 metres square, with roads that
//! cross in a square with stalls of a market, houses of two storeys with
//! stairs inside, cottages, a church with a loft, a bell tower with a
//! lookout nine metres up, a barn with a hay loft, a warehouse with
//! containers, a shed, a rock to climb, field walls and trees.
//!
//! Nothing here is turned for another team: everyone is on their own.
//! The buildings are drawn once each (`Free::house`, `Free::cottage`,
//! ...) about their own middle and set down where they stand, turned by
//! quarter turns. Besides its solids each building says where a figure
//! can stand that a walk may lead to ([`Free::mark`]: at its doors, at
//! the foot and the head of its stairs, in its rooms), and where weapons
//! lie when a game begins ([`Free::loot`]). Lengths along the floor are
//! in tenths of a metre and heights in twentieths, as on the other maps.

use crate::geo::{Solid, M};
use crate::maps::look::*;
use crate::maps::Prop;

/// A tenth of a metre along the floor, and a twentieth upwards.
pub(crate) const T: i32 = M / 10;
pub(crate) const Z: i32 = M / 20;

/// The most solids, marks and places for weapons a ground of this kind
/// has.
pub const MOST: usize = 2304;
pub const MARKS: usize = 512;
/// The most props (`maps::Prop`) a ground has.
pub const PROPS: usize = 64;
pub const LOOT: usize = 96;

/// Half the floor's side, in tenths of a metre.
pub const HALF: i32 = 720;

/// A place on the ground, its feet at a height: (x, y, z) in units.
pub type Spot = (i32, i32, i32);

/// A place a weapon lies when a game begins, and how good what lies there
/// is: 0 anything, 1 something better (`crate::loot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cache {
    pub at: Spot,
    pub good: bool,
}

impl Cache {
    const NONE: Cache = Cache {
        at: (0, 0, 0),
        good: false,
    };
}

/// A ground as it is drawn, building by building.
pub struct Free {
    n: usize,
    s: [Solid; MOST],
    np: usize,
    props: [Prop; PROPS],
    nm: usize,
    marks: [Spot; MARKS],
    nl: usize,
    loot: [Cache; LOOT],
}

/// Where a building stands: its middle in tenths of a metre, how many
/// quarter turns it is turned (counterclockwise, from +x towards +y), and
/// how high the ground under it is, in twentieths (Staden has a town on
/// a height, Arena 18).
#[derive(Clone, Copy, Debug)]
pub(crate) struct At {
    x: i32,
    y: i32,
    r: u8,
    z: i32,
}

pub(crate) const fn at(x: i32, y: i32, r: u8) -> At {
    At { x, y, r, z: 0 }
}

/// A building standing on ground `z` twentieths up.
pub(crate) const fn at_z(x: i32, y: i32, r: u8, z: i32) -> At {
    At { x, y, r, z }
}

impl At {
    /// A point of the building, in the world.
    pub(crate) const fn pt(self, x: i32, y: i32) -> (i32, i32) {
        let (a, b) = match self.r % 4 {
            0 => (x, y),
            1 => (-y, x),
            2 => (-x, -y),
            _ => (y, -x),
        };
        (self.x + a, self.y + b)
    }
}

const fn min(a: i32, b: i32) -> i32 {
    if a < b {
        a
    } else {
        b
    }
}

const fn max(a: i32, b: i32) -> i32 {
    if a > b {
        a
    } else {
        b
    }
}

/// An opening in a wall: from `a0` to `a1` along it, from `z0` to `z1`.
pub(crate) type Gap = (i32, i32, i32, i32);

/// A doorway 1.6 metres wide and 2.2 high, about the middle; a window
/// 1.2 metres wide from 0.9 to 2.2 metres up, from `a` along the wall:
/// 1.3 metres, room for a figure that ducks ([`crate::geo::DUCK`]), so
/// that a jump that ducks goes through it.
pub(crate) const DOOR: Gap = (-8, 8, 0, 44);
pub(crate) const fn window(a: i32, base: i32) -> Gap {
    (a, a + 12, base + 18, base + 44)
}

/// A window high in the wall of a barn, 1.5 metres wide, from 3.5 to 4.5
/// metres up.
pub(crate) const fn high(a: i32) -> Gap {
    (a, a + 15, 70, 90)
}

impl Free {
    pub const fn new() -> Free {
        Free {
            n: 0,
            s: [Solid::EMPTY; MOST],
            np: 0,
            props: [Prop {
                kind: 0,
                first: 0,
                solids: 0,
                along_x: true,
                tint: 0,
            }; PROPS],
            nm: 0,
            marks: [(0, 0, 0); MARKS],
            nl: 0,
            loot: [Cache::NONE; LOOT],
        }
    }

    /// The solids drawn.
    pub const fn solids(&self) -> &[Solid] {
        self.s.split_at(self.n).0
    }

    /// What is drawn as a shape of its own (`maps::Prop`).
    pub const fn props(&self) -> &[Prop] {
        self.props.split_at(self.np).0
    }

    /// The solids added since the `first`th are a thing of `kind`, drawn
    /// as a shape of its own (`maps::Prop`).
    pub(crate) const fn prop(mut self, kind: u8, first: usize, along_x: bool, tint: u8) -> Free {
        assert!(self.np < PROPS, "too many props");
        self.props[self.np] = Prop {
            kind,
            first: first as u16,
            solids: (self.n - first) as u8,
            along_x,
            tint,
        };
        self.np += 1;
        self
    }

    /// How many solids there are so far.
    pub(crate) const fn count(&self) -> usize {
        self.n
    }

    /// The places a walk may lead to that the buildings name.
    pub const fn marks(&self) -> &[Spot] {
        self.marks.split_at(self.nm).0
    }

    /// The places weapons lie when a game begins.
    pub const fn loot(&self) -> &[Cache] {
        self.loot.split_at(self.nl).0
    }

    pub(crate) const fn add(mut self, w: Solid) -> Free {
        assert!(self.n < MOST, "too many solids");
        self.s[self.n] = w;
        self.n += 1;
        self
    }

    /// A box from `z0` to `z1` twentieths up, in the world.
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn o(
        self,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        z0: i32,
        z1: i32,
        look: u8,
    ) -> Free {
        assert!(x0 < x1 && y0 < y1 && z0 < z1, "a box has a size");
        self.add(Solid {
            x0: x0 * T,
            y0: y0 * T,
            x1: x1 * T,
            y1: y1 * T,
            z0: z0 * Z,
            z1: z1 * Z,
            look,
        })
    }

    /// A box from the floor, `h` twentieths high, in the world.
    pub(crate) const fn b(self, x0: i32, y0: i32, x1: i32, y1: i32, h: i32, look: u8) -> Free {
        self.o(x0, y0, x1, y1, 0, h, look)
    }

    /// A box of the building at `a`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn ob(
        self,
        a: At,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        z0: i32,
        z1: i32,
        l: u8,
    ) -> Free {
        let (ax, ay) = a.pt(x0, y0);
        let (bx, by) = a.pt(x1, y1);
        self.o(
            min(ax, bx),
            min(ay, by),
            max(ax, bx),
            max(ay, by),
            z0 + a.z,
            z1 + a.z,
            l,
        )
    }

    /// A place of the building at `a` that a walk may lead to, its feet
    /// `z` twentieths up.
    pub(crate) const fn mark(mut self, a: At, x: i32, y: i32, z: i32) -> Free {
        assert!(self.nm < MARKS, "too many marks");
        let (px, py) = a.pt(x, y);
        self.marks[self.nm] = (px * T, py * T, (z + a.z) * Z);
        self.nm += 1;
        self
    }

    /// A place of the building at `a` where a weapon lies, `z` twentieths
    /// up; something better when `good`.
    pub(crate) const fn cache(mut self, a: At, x: i32, y: i32, z: i32, good: bool) -> Free {
        assert!(self.nl < LOOT, "too many places for weapons");
        let (px, py) = a.pt(x, y);
        self.loot[self.nl] = Cache {
            at: (px * T, py * T, (z + a.z) * Z),
            good,
        };
        self.nl += 1;
        self
    }

    /// A wall of the building at `a` along x, from `x0` to `x1`, `y0` to
    /// `y1` thick, from `z0` to `z1`, with openings: what is under and
    /// over each, and the wall between them.
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn wall_x(
        mut self,
        a: At,
        x0: i32,
        x1: i32,
        y0: i32,
        y1: i32,
        z0: i32,
        z1: i32,
        gaps: &[Gap],
        l: u8,
    ) -> Free {
        let mut from = x0;
        let mut k = 0;
        while k < gaps.len() {
            let (g0, g1, gz0, gz1) = gaps[k];
            if g0 > from {
                self = self.ob(a, from, y0, g0, y1, z0, z1, l);
            }
            if gz0 > z0 {
                self = self.ob(a, g0, y0, g1, y1, z0, gz0, l);
            }
            if gz1 < z1 {
                self = self.ob(a, g0, y0, g1, y1, gz1, z1, l);
            }
            from = g1;
            k += 1;
        }
        if from < x1 {
            self = self.ob(a, from, y0, x1, y1, z0, z1, l);
        }
        self
    }

    /// The same along y.
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn wall_y(
        mut self,
        a: At,
        y0: i32,
        y1: i32,
        x0: i32,
        x1: i32,
        z0: i32,
        z1: i32,
        gaps: &[Gap],
        l: u8,
    ) -> Free {
        let mut from = y0;
        let mut k = 0;
        while k < gaps.len() {
            let (g0, g1, gz0, gz1) = gaps[k];
            if g0 > from {
                self = self.ob(a, x0, from, x1, g0, z0, z1, l);
            }
            if gz0 > z0 {
                self = self.ob(a, x0, g0, x1, g1, z0, gz0, l);
            }
            if gz1 < z1 {
                self = self.ob(a, x0, g0, x1, g1, gz1, z1, l);
            }
            from = g1;
            k += 1;
        }
        if from < y1 {
            self = self.ob(a, x0, from, x1, y1, z0, z1, l);
        }
        self
    }

    /// A stair of the building at `a`: `steps` steps a quarter of a metre
    /// high and half a metre deep, standing on what is `base` twentieths
    /// up, rising along `way` (0 towards +x, 1 towards −x, 2 towards +y,
    /// 3 towards −y) to the edge `top`, from `a0` to `a1` across.
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn stair(
        mut self,
        a: At,
        way: u8,
        top: i32,
        a0: i32,
        a1: i32,
        base: i32,
        steps: i32,
        l: u8,
    ) -> Free {
        let mut k = 0;
        while k < steps {
            let h = base + (steps - k) * 5;
            let (near, far) = (k * 5, (k + 1) * 5);
            self = match way {
                0 => self.ob(a, top - far, a0, top - near, a1, base, h, l),
                1 => self.ob(a, top + near, a0, top + far, a1, base, h, l),
                2 => self.ob(a, a0, top - far, a1, top - near, base, h, l),
                _ => self.ob(a, a0, top + near, a1, top + far, base, h, l),
            };
            k += 1;
        }
        self
    }

    /// A house of two storeys, 9 by 11 metres, its door in the middle of
    /// the side towards −y: a room on each floor, a stair along the +x
    /// wall up to the first, a flat roof at six metres.
    pub(crate) const fn house(self, a: At, w: u8) -> Free {
        self
            // The ground floor.
            .wall_x(
                a,
                -45,
                45,
                -55,
                -52,
                0,
                56,
                &[window(-35, 0), DOOR, window(23, 0)],
                w,
            )
            .wall_x(
                a,
                -45,
                45,
                52,
                55,
                0,
                56,
                &[window(-30, 0), window(0, 0)],
                w,
            )
            .wall_y(a, -52, 52, -45, -42, 0, 56, &[window(-6, 0)], w)
            .wall_y(a, -52, 52, 42, 45, 0, 56, &[window(-6, 0)], w)
            // The floor above, open over the stair.
            .ob(a, -45, -55, 32, 55, 56, 60, FLOOR)
            .ob(a, 32, -55, 45, -8, 56, 60, FLOOR)
            .ob(a, 42, -8, 45, 55, 56, 60, FLOOR)
            .ob(a, 32, 52, 42, 55, 56, 60, FLOOR)
            .stair(a, 2, 52, 32, 42, 0, 12, WOOD)
            // Rails about the stair, up there.
            .ob(a, 31, -8, 32, 40, 60, 80, WOOD)
            .ob(a, 32, -9, 42, -8, 60, 80, WOOD)
            // A floor of boards, a hand high, and a table in a corner of
            // the room below.
            .ob(a, -42, -52, 42, 52, 0, 1, FLOOR)
            .ob(a, -42, 22, -30, 34, 0, 15, WOOD)
            // The first floor.
            .wall_x(
                a,
                -45,
                45,
                -55,
                -52,
                60,
                116,
                &[window(-35, 60), window(-6, 60), window(23, 60)],
                w,
            )
            .wall_x(
                a,
                -45,
                45,
                52,
                55,
                60,
                116,
                &[window(-30, 60), window(0, 60)],
                w,
            )
            .wall_y(a, -52, 52, -45, -42, 60, 116, &[window(-6, 60)], w)
            .wall_y(a, -52, 52, 42, 45, 60, 116, &[window(-6, 60)], w)
            .ob(a, -45, -55, 45, 55, 116, 120, ROOF)
            // Where a walk leads: out and in at the door, the room and the
            // table in it, the foot and the head of the stair, the room
            // above.
            .mark(a, 0, -72, 0)
            .mark(a, 0, -40, 1)
            .mark(a, -15, 0, 1)
            .mark(a, 0, 40, 1)
            .mark(a, -24, 28, 1)
            .mark(a, 37, -16, 1)
            .mark(a, 37, 47, 60)
            .mark(a, 25, 46, 60)
            .mark(a, -10, 0, 60)
            .mark(a, -28, -42, 60)
            .mark(a, 0, 42, 60)
            .cache(a, -36, 28, 15, false)
            .cache(a, 25, -40, 1, false)
            .cache(a, -30, 40, 60, false)
            .cache(a, 20, -42, 60, true)
    }

    /// A cottage, 7 by 8 metres, of one storey: its door towards −y.
    pub(crate) const fn cottage(self, a: At, w: u8) -> Free {
        self.wall_x(
            a,
            -35,
            35,
            -40,
            -37,
            0,
            56,
            &[window(-25, 0), DOOR, window(13, 0)],
            w,
        )
        .wall_x(a, -35, 35, 37, 40, 0, 56, &[window(-6, 0)], w)
        .wall_y(a, -37, 37, -35, -32, 0, 56, &[window(-6, 0)], w)
        .wall_y(a, -37, 37, 32, 35, 0, 56, &[window(-6, 0)], w)
        .ob(a, -35, -40, 35, 40, 56, 60, ROOF)
        .ob(a, -32, -37, 32, 37, 0, 1, FLOOR)
        .ob(a, -32, 27, -22, 37, 0, 16, CRATE)
        .mark(a, 0, -56, 0)
        .mark(a, 0, -25, 1)
        .mark(a, 5, 10, 1)
        // By the crate, so that the place of the ways nearest what lies
        // on it is inside and not behind the wall.
        .mark(a, -18, 18, 1)
        .cache(a, -27, 32, 16, false)
        .cache(a, 18, 18, 1, false)
    }

    /// A bell tower, 6 by 8 metres, of three floors and a lookout nine
    /// metres up under its roof: the door towards −y, and a stair up each
    /// floor, by turns along the −x and the +x wall.
    pub(crate) const fn tower(self, a: At) -> Free {
        let w = SANDSTONE;
        self.wall_x(a, -30, 30, -40, -37, 0, 56, &[DOOR], w)
            .wall_x(a, -30, 30, 37, 40, 0, 56, &[window(4, 0)], w)
            .wall_y(a, -37, 37, -30, -27, 0, 56, &[(-4, 4, 26, 42)], w)
            .wall_y(a, -37, 37, 27, 30, 0, 56, &[window(-6, 0)], w)
            .stair(a, 2, 37, -27, -17, 0, 12, WOOD)
            .ob(a, -27, -37, 27, 37, 0, 1, FLOOR)
            // The first floor, open over the stair.
            .ob(a, -30, -40, -27, 40, 56, 60, FLOOR)
            .ob(a, -17, -40, 30, 40, 56, 60, FLOOR)
            .ob(a, -27, -40, -17, -23, 56, 60, FLOOR)
            .ob(a, -27, 37, -17, 40, 56, 60, FLOOR)
            .ob(a, -17, -23, -16, 25, 60, 80, WOOD)
            .wall_x(a, -30, 30, -40, -37, 60, 116, &[window(-6, 60)], w)
            .wall_x(a, -30, 30, 37, 40, 60, 116, &[window(-6, 60)], w)
            .wall_y(a, -37, 37, -30, -27, 60, 116, &[window(-6, 60)], w)
            .wall_y(a, -37, 37, 27, 30, 60, 116, &[window(-6, 60)], w)
            .stair(a, 3, -37, 17, 27, 60, 12, WOOD)
            // The second floor, open over the second stair.
            .ob(a, -30, -40, 17, 40, 116, 120, FLOOR)
            .ob(a, 27, -40, 30, 40, 116, 120, FLOOR)
            .ob(a, 17, 23, 27, 40, 116, 120, FLOOR)
            .ob(a, 17, -40, 27, -37, 116, 120, FLOOR)
            .ob(a, 16, -27, 17, 23, 120, 140, WOOD)
            .wall_x(a, -30, 30, -40, -37, 120, 176, &[window(-6, 120)], w)
            .wall_x(a, -30, 30, 37, 40, 120, 176, &[window(-6, 120)], w)
            .wall_y(a, -37, 37, -30, -27, 120, 176, &[window(-6, 120)], w)
            .wall_y(a, -37, 37, 27, 30, 120, 176, &[window(-6, 120)], w)
            .stair(a, 2, 37, -27, -17, 120, 12, WOOD)
            // The lookout: a floor, a parapet, a pillar at each corner and
            // a roof.
            .ob(a, -30, -40, -27, 40, 176, 180, FLOOR)
            .ob(a, -17, -40, 30, 40, 176, 180, FLOOR)
            .ob(a, -27, -40, -17, -23, 176, 180, FLOOR)
            .ob(a, -27, 37, -17, 40, 176, 180, FLOOR)
            .ob(a, -17, -23, -16, 25, 180, 200, WOOD)
            .ob(a, -30, -40, 30, -37, 180, 202, w)
            .ob(a, -30, 37, 30, 40, 180, 202, w)
            .ob(a, -30, -37, -27, 37, 180, 202, w)
            .ob(a, 27, -37, 30, 37, 180, 202, w)
            .ob(a, -30, -40, -24, -34, 202, 240, w)
            .ob(a, 24, -40, 30, -34, 202, 240, w)
            .ob(a, -30, 34, -24, 40, 202, 240, w)
            .ob(a, 24, 34, 30, 40, 202, 240, w)
            .ob(a, -30, -40, 30, 40, 240, 244, ROOF)
            .mark(a, 0, -56, 0)
            .mark(a, 0, -26, 1)
            .mark(a, -22, -31, 1)
            .mark(a, -22, 32, 60)
            .mark(a, -10, 32, 60)
            .mark(a, 5, 0, 60)
            .mark(a, 22, 29, 60)
            .mark(a, 22, -32, 120)
            .mark(a, 10, -32, 120)
            .mark(a, -5, 0, 120)
            .mark(a, -22, -31, 120)
            .mark(a, -22, 29, 180)
            .mark(a, -10, 29, 180)
            .mark(a, 5, 0, 180)
            .mark(a, 5, -28, 180)
            .cache(a, 8, -25, 60, false)
            .cache(a, -5, 25, 120, false)
            .cache(a, 10, 20, 180, true)
    }

    /// A barn, 12 by 18 metres and six high: a wide door at each end, a
    /// hay loft three metres up over the half towards +y and a stair up
    /// to it along the −x wall, bales of hay below and above.
    pub(crate) const fn barn(self, a: At) -> Free {
        let w = WOOD;
        self.wall_x(a, -60, 60, -90, -87, 0, 116, &[(-15, 15, 0, 80)], w)
            .wall_x(a, -60, 60, 87, 90, 0, 116, &[(-15, 15, 0, 80)], w)
            .wall_y(a, -87, 87, -60, -57, 0, 116, &[high(-55), high(40)], w)
            .wall_y(a, -87, 87, 57, 60, 0, 116, &[high(-55), high(40)], w)
            .ob(a, -57, 20, 57, 87, 56, 60, FLOOR)
            .stair(a, 2, 20, -57, -47, 0, 12, WOOD)
            .ob(a, -60, -90, 60, 90, 116, 120, ROOF)
            .ob(a, 46, -60, 57, -36, 0, 16, HAY)
            .ob(a, 46, -60, 57, -48, 16, 32, HAY)
            .ob(a, -30, 40, -6, 52, 0, 16, HAY)
            .ob(a, 20, 60, 44, 72, 60, 76, HAY)
            .ob(a, 33, 72, 45, 87, 60, 76, HAY)
            .mark(a, 0, -105, 0)
            .mark(a, 0, -72, 0)
            .mark(a, 0, 0, 0)
            .mark(a, 0, 72, 0)
            .mark(a, 0, 105, 0)
            .mark(a, -52, -48, 0)
            .mark(a, -52, 17, 60)
            .mark(a, -52, 27, 60)
            .mark(a, 0, 48, 60)
            .mark(a, 30, 40, 60)
            .cache(a, 15, 40, 0, false)
            .cache(a, -20, -50, 0, false)
            .cache(a, 10, 80, 60, true)
    }

    /// A warehouse, 16 by 22 metres and five high: a wide door towards
    /// −y and a narrow one towards +x, containers inside along its walls,
    /// one with a crate before it to climb by (with a jump: no bot does).
    pub(crate) const fn warehouse(self, a: At) -> Free {
        let w = CONCRETE;
        self.wall_x(a, -80, 80, -110, -107, 0, 100, &[(-20, 20, 0, 80)], w)
            .wall_x(
                a,
                -80,
                80,
                107,
                110,
                0,
                100,
                &[(-50, -20, 60, 80), (20, 50, 60, 80)],
                w,
            )
            .wall_y(a, -107, 107, -80, -77, 0, 100, &[(-30, 0, 60, 80)], w)
            .wall_y(a, -107, 107, 77, 80, 0, 100, &[DOOR], w)
            .ob(a, -80, -110, 80, 110, 100, 104, METAL)
            .ob(a, -77, -107, 77, 107, 0, 1, CONCRETE)
            .ob(a, -77, 47, -52, 107, 0, 52, CONTAINER_RED)
            .ob(a, 52, -107, 77, -47, 0, 52, CONTAINER_BLUE)
            .ob(a, -52, 47, -40, 59, 0, 26, CRATE)
            .ob(a, -20, 20, -8, 32, 0, 24, CRATE)
            .mark(a, 0, -125, 0)
            .mark(a, 0, -88, 1)
            .mark(a, 0, 0, 1)
            .mark(a, 95, 0, 0)
            .mark(a, 62, 0, 1)
            .mark(a, 0, 80, 1)
            .cache(a, -30, -60, 1, false)
            .cache(a, 30, 60, 1, false)
            .cache(a, -40, 75, 1, true)
    }

    /// A rock to climb, 14 by 10 metres: a shelf a metre and a half up
    /// with steps cut to it, and over it a block three metres up with
    /// steps to it from the shelf and a boulder on top.
    pub(crate) const fn rock(self, a: At) -> Free {
        self.ob(a, -70, -50, 70, 50, 0, 30, ROCK)
            .stair(a, 2, -50, -10, 10, 0, 6, ROCK)
            .ob(a, -30, -20, 30, 40, 0, 60, ROCK)
            .stair(a, 2, -20, -10, 10, 30, 6, ROCK)
            .ob(a, -10, 18, 10, 30, 60, 76, ROCK)
            .mark(a, 0, -90, 0)
            .mark(a, 0, -56, 30)
            .mark(a, 25, -42, 30)
            .mark(a, -25, -42, 30)
            .mark(a, 50, -25, 30)
            .mark(a, -50, -25, 30)
            .mark(a, 50, 42, 30)
            .mark(a, 0, -22, 60)
            .mark(a, 0, 8, 60)
            .cache(a, 15, 5, 60, true)
    }

    /// A church, 10 by 20 metres and eight high: its door in the gable
    /// towards −y, tall windows along its sides, rows of pews to duck
    /// behind on either side of the aisle, and a loft at the back three
    /// metres up, with a stair along the −x wall and a rail at its edge.
    pub(crate) const fn church(mut self, a: At) -> Free {
        let w = PLASTER;
        let tall: &[Gap] = &[(-70, -58, 30, 110), (-30, -18, 30, 110), (10, 22, 30, 110)];
        self = self
            .wall_x(a, -50, 50, -100, -97, 0, 160, &[DOOR], w)
            .wall_x(a, -50, 50, 97, 100, 0, 160, &[(-8, 8, 80, 130)], w)
            .wall_y(a, -97, 97, -50, -47, 0, 160, tall, w)
            .wall_y(a, -97, 97, 47, 50, 0, 160, tall, w)
            .ob(a, -50, -100, 50, 100, 160, 166, ROOF)
            // A floor of boards, a hand high, under it all.
            .ob(a, -47, -97, 47, 97, 0, 1, FLOOR);
        // The pews, four rows on each side of the aisle, from the walls
        // (no way between a pew and a wall narrower than a figure goes
        // through) to the aisle, well short of the stair.
        let mut k = 0;
        while k < 4 {
            let y = -75 + k * 15;
            self = self
                .ob(a, -47, y, -10, y + 5, 0, 10, WOOD)
                .ob(a, 10, y, 47, y + 5, 0, 10, WOOD);
            k += 1;
        }
        self.stair(a, 2, 60, -47, -37, 0, 12, WOOD)
            .ob(a, -50, 60, 50, 97, 56, 60, FLOOR)
            .ob(a, -37, 60, 47, 62, 60, 80, WOOD)
            .mark(a, 0, -118, 0)
            .mark(a, 0, -85, 1)
            .mark(a, 0, -50, 1)
            .mark(a, 0, -20, 1)
            .mark(a, 0, 40, 1)
            .mark(a, -42, -8, 1)
            // By the weapon at the wall with the door, so that the place
            // of the ways nearest it is inside (granskning 0074, fynd 1).
            .mark(a, -30, -84, 1)
            .mark(a, -42, 66, 60)
            .mark(a, 0, 80, 60)
            .mark(a, 35, 80, 60)
            .cache(a, 25, 40, 1, false)
            .cache(a, -30, -88, 1, false)
            .cache(a, 35, 85, 60, true)
    }

    /// A shed, 6 by 4 metres, open towards −y: a roof on its three walls
    /// and a workbench along the back.
    pub(crate) const fn shed(self, a: At) -> Free {
        let w = WOOD;
        self.ob(a, -30, 17, 30, 20, 0, 52, w)
            .ob(a, -30, -20, -27, 17, 0, 52, w)
            .ob(a, 27, -20, 30, 17, 0, 52, w)
            .ob(a, -30, -20, 30, 20, 52, 55, ROOF)
            .ob(a, -27, 9, 27, 17, 0, 15, WOOD)
            .mark(a, 0, -32, 0)
            .mark(a, 0, -5, 0)
            .cache(a, 15, 13, 15, false)
    }

    /// A stall of a market, 3 by 2.4 metres: a counter at the front with a
    /// post at each end, boards at the back, and a cloth over it all at
    /// 2.3 metres.
    pub(crate) const fn stall(self, a: At) -> Free {
        // (No gap narrower than a metre and a half between its parts: the
        // counter and the boards at the back stand that far apart.)
        self.ob(a, -15, -12, 15, -6, 0, 20, CRATE)
            .ob(a, -15, -12, -14, -11, 20, 46, WOOD)
            .ob(a, 14, -12, 15, -11, 20, 46, WOOD)
            .ob(a, -15, 10, 15, 12, 0, 46, WOOD)
            .ob(a, -16, -13, 16, 12, 46, 47, HAY)
            // (It stands on the square: a figure's feet are on its paving.)
            .mark(a, 0, -24, 1)
            .mark(a, 0, 2, 1)
    }

    /// A fir: a trunk and three layers of branches, each narrower.
    pub(crate) const fn fir(self, x: i32, y: i32) -> Free {
        self.b(x - 2, y - 2, x + 2, y + 2, 30, WOOD)
            .o(x - 10, y - 10, x + 10, y + 10, 30, 60, LEAVES)
            .o(x - 7, y - 7, x + 7, y + 7, 60, 84, LEAVES)
            .o(x - 4, y - 4, x + 4, y + 4, 84, 104, LEAVES)
    }

    /// A ramp in the world rising along `way` (0 towards +x, 1 −x, 2 +y,
    /// 3 −y) to the edge `top`, from `a0` to `a1` across, from the floor
    /// `from` twentieths up by `rise`: steps of a stair, each half a step
    /// lower, which the page draws as one slope (`maps::look::ramp`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn ramp(
        mut self,
        way: u8,
        top: i32,
        a0: i32,
        a1: i32,
        from: i32,
        rise: i32,
    ) -> Free {
        assert!(rise > 0 && rise % 5 == 0, "a ramp rises by whole steps");
        let look = RAMP_PX + way;
        let mut k = 0;
        while k < rise / 5 {
            let h = (from + rise - 5 * k) * Z - RAMP_RISE / 2;
            let (near, far) = (5 * k, 5 * (k + 1));
            let (x0, y0, x1, y1) = match way {
                0 => (top - far, a0, top - near, a1),
                1 => (top + near, a0, top + far, a1),
                2 => (a0, top - far, a1, top - near),
                _ => (a0, top + near, a1, top + far),
            };
            self = self.add(Solid {
                x0: x0 * T,
                y0: y0 * T,
                x1: x1 * T,
                y1: y1 * T,
                z0: 0,
                z1: h,
                look,
            });
            k += 1;
        }
        self
    }

    /// A place out in the open where a weapon lies.
    pub(crate) const fn out_cache(self, x: i32, y: i32, good: bool) -> Free {
        self.cache(at(0, 0, 0), x, y, 0, good)
    }
}

impl Default for Free {
    fn default() -> Self {
        Self::new()
    }
}

/// The village.
pub const BYN: Free = Free::new()
    // The wall about it all, outside the floor.
    .b(-740, -740, -720, 740, 70, CONCRETE)
    .b(720, -740, 740, 740, 70, CONCRETE)
    .b(-720, -740, 720, -720, 70, CONCRETE)
    .b(-720, 720, 720, 740, 70, CONCRETE)
    // The roads and the square where they cross, with its well.
    .b(-720, -30, -100, 30, 1, PAVING)
    .b(100, -30, 720, 30, 1, PAVING)
    .b(-30, -720, 30, -100, 1, PAVING)
    .b(-30, 100, 30, 720, 1, PAVING)
    .b(-100, -100, 100, 100, 1, PAVING)
    .b(-10, -10, 10, 10, 16, SANDSTONE)
    // Two stalls of the market on it.
    .stall(at(-60, 55, 0))
    .stall(at(60, -55, 2))
    // The north-east: the bell tower, two houses and a cottage.
    .tower(at(200, 220, 0))
    .house(at(430, 140, 0), PLASTER)
    .house(at(600, 330, 3), BRICK)
    .cottage(at(350, 420, 0), PLASTER)
    .cottage(at(600, 580, 2), BRICK)
    .cottage(at(600, 180, 1), PLASTER)
    // The north-west: the rock, two cottages and a house.
    .rock(at(-450, 450, 0))
    .cottage(at(-200, 200, 0), BRICK)
    .cottage(at(-300, 600, 2), PLASTER)
    .house(at(-560, 150, 0), PLASTER)
    .church(at(-180, 520, 0))
    // The south-west: the farm, its barn and fields walled in stone.
    .barn(at(-400, -380, 0))
    .house(at(-180, -170, 2), BRICK)
    .house(at(-430, -120, 2), PLASTER)
    .b(-650, -560, -420, -557, 18, ROCK)
    .b(-380, -560, -200, -557, 18, ROCK)
    .b(-650, -700, -647, -560, 18, ROCK)
    .b(-300, -470, -276, -458, 16, HAY)
    .b(-300, -440, -276, -428, 16, HAY)
    .house(at(-140, -470, 0), PLASTER)
    .cottage(at(-620, -120, 3), BRICK)
    // The south-east: the warehouse, a house, a cottage, containers and
    // a lorry.
    .warehouse(at(420, -380, 2))
    .house(at(200, -170, 2), BRICK)
    .cottage(at(100, -420, 0), BRICK)
    .shed(at(260, -590, 0))
    .b(560, -640, 620, -615, 52, CONTAINER_BLUE)
    .b(560, -560, 620, -535, 52, CONTAINER_RED)
    .o(560, -560, 620, -535, 52, 104, CONTAINER_GREEN)
    .b(588, -260, 612, -200, 50, METAL)
    .b(588, -200, 612, -180, 44, METAL)
    // Firs.
    .fir(120, 300)
    .fir(-100, 330)
    .fir(-380, 260)
    .fir(280, 600)
    .fir(500, 560)
    .fir(-620, 400)
    .fir(-650, -300)
    .fir(120, -280)
    .fir(300, -640)
    .fir(-120, -620)
    .fir(-60, 520)
    .fir(640, 120)
    // Weapons out in the open.
    // Two on the square, on its paving.
    .cache(at(0, 0, 0), 60, 60, 1, false)
    .cache(at(0, 0, 0), -60, -60, 1, false)
    .out_cache(-250, -620, false)
    .out_cache(620, -400, false)
    .out_cache(-640, 640, false)
    .out_cache(500, 650, false);

/// The ground of the game where the last one standing wins that the map
/// named `name` is drawn from, building by building: Byn or Bruket.
pub fn free_of(name: &str) -> Option<&'static Free> {
    match name {
        "Byn" => Some(&BYN),
        "Bruket" => Some(&crate::bruket::BRUKET),
        "Staden" => Some(&crate::staden::STADEN),
        _ => None,
    }
}

crate::index_of!(pub BYN_INDEX, BYN.solids(), HALF * T, HALF * T);
#[cfg(feature = "fine")]
crate::fine_of!(pub BYN_FINE, BYN.solids(), HALF * T, HALF * T);

/// Where the figures wake when a game begins: one each, out in the open
/// all over the village.
pub const BYN_WAKE: [Spot; 16] = [
    (-620 * T, -640 * T, 0),
    (-150 * T, -660 * T, 0),
    (250 * T, -660 * T, 0),
    (660 * T, -660 * T, 0),
    (-660 * T, -250 * T, 0),
    (-90 * T, -300 * T, 0),
    (300 * T, -60 * T, 0),
    (660 * T, -120 * T, 0),
    (-660 * T, 270 * T, 0),
    (-300 * T, 80 * T, 0),
    (120 * T, 160 * T, 0),
    (660 * T, 460 * T, 0),
    (-600 * T, 660 * T, 0),
    (-90 * T, 660 * T, 0),
    (200 * T, 660 * T, 0),
    (450 * T, 300 * T, 0),
];
