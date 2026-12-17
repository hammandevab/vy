//! How a ground of the game where the last one standing wins
//! ([`crate::mode::LAST`]) is drawn, building by building ([`Free`]): the
//! first was Byn, a village (Arena 12), and Staden is drawn so
//! (`crate::staden`). Byn and Bruket are gone (Arena 19): they were the
//! first tries at the game.
//!
//! Nothing here is turned for another team: everyone is on their own.
//! The buildings are drawn once each (`Free::terrace`, `Free::tower`,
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

    /// One step of a ramp in the world from `x0`, `y0` to `x1`, `y1`,
    /// rising along `way` (0 towards +x, 1 −x, 2 +y, 3 −y) to its top
    /// edge `edge` twentieths up, a quarter of a metre over its low edge:
    /// a step of [`Free::ramp`], as deep as it is drawn (Lavinen, Arena
    /// 33: its slopes are longer than a stair's).
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn step(self, x0: i32, y0: i32, x1: i32, y1: i32, edge: i32, way: u8) -> Free {
        assert!(
            x0 < x1 && y0 < y1 && edge > 0 && edge % 5 == 0 && way < 4,
            "a step of a ramp"
        );
        self.add(Solid {
            x0: x0 * T,
            y0: y0 * T,
            x1: x1 * T,
            y1: y1 * T,
            z0: 0,
            z1: edge * Z - RAMP_RISE / 2,
            look: RAMP_PX + way,
        })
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

/// The ground of the game where the last one standing wins that the map
/// named `name` is drawn from, building by building: Staden and Fjället.
pub fn free_of(name: &str) -> Option<&'static Free> {
    match name {
        "Staden" => Some(&crate::staden::STADEN),
        "Fjället" => Some(&crate::fjallet::FJALLET),
        _ => None,
    }
}
