//! Staden: the third ground of the game where the last one standing wins
//! ([`crate::mode::LAST`], Arena 18). A town 120 metres square, built
//! close: rows of terraced houses wall to wall along streets and narrow
//! alleys, the houses open, two storeys, a stair up in every third one
//! and the first floor of a row one long way through them; parked cars,
//! a bus and a van; trees, hedges and planters. The north of it stands on a height three and a
//! half metres up, with a wall along its edge: a wide stair and two ramps
//! go up to it from the square below, a tunnel goes through under it, and
//! a footbridge goes from its edge over the main street to the rows on
//! the other side, with a stair down. On the height: the church, a bell
//! tower with a lookout, a market and more rows.
//!
//! Built as Byn is ([`crate::byn::Free`]), lengths along the floor in
//! tenths of a metre and heights in twentieths.

use crate::byn::{at, at_z, At, Free, Gap, Spot, T, Z};
use crate::maps::look::*;
use crate::maps::prop;

/// Half the floor's side, in tenths of a metre.
pub const HALF: i32 = 600;

/// How high the height in the north stands, in twentieths: three and a
/// half metres, and its edge on the town's y.
pub const HEIGHT: i32 = 70;
const EDGE: i32 = 140;

impl Free {
    /// A row of `n` terraced houses wall to wall, each 6 by 9 metres and
    /// two storeys, along the row's x with their fronts towards −y: a
    /// door and a window below and a window above at the front, a window
    /// above at the back and a back door in every house without a stair.
    /// Every third house has a stair up to its first floor along its wall
    /// towards +x and a doorway through that wall below; above, a doorway
    /// goes through every wall between two houses, so that the first
    /// floor of a row is one long way. Flat roofs at six metres.
    pub(crate) const fn terrace(mut self, a: At, n: i32, w: u8) -> Free {
        let x0 = -30 * n;
        // The floor of boards and the roof, the whole row; the end wall
        // at −x.
        self = self
            .ob(a, x0, -42, -x0, 42, 0, 1, FLOOR)
            .ob(a, x0, -45, -x0, 45, 116, 120, ROOF)
            .ob(a, x0, -42, x0 + 3, 42, 0, 116, w);
        let mut k = 0;
        while k < n {
            let ux = x0 + 60 * k;
            let stair = k % 3 == 0;
            let last = k == n - 1;
            let front: [Gap; 2] = [(ux + 6, ux + 22, 0, 44), (ux + 34, ux + 46, 18, 44)];
            let up: [Gap; 1] = [(ux + 24, ux + 36, 78, 104)];
            self = self
                .wall_x(a, ux, ux + 60, -45, -42, 0, 56, &front, w)
                .wall_x(a, ux, ux + 60, -45, -42, 56, 116, &up, w)
                .wall_x(a, ux, ux + 60, 42, 45, 56, 116, &up, w);
            if stair {
                self = self.ob(a, ux, 42, ux + 60, 45, 0, 56, w);
            } else {
                let door: [Gap; 1] = [(ux + 36, ux + 52, 0, 44)];
                self = self
                    .wall_x(a, ux, ux + 60, 42, 45, 0, 56, &door, w)
                    .mark(a, ux + 44, 62, 0);
            }
            // The wall towards +x: below, a doorway where there is a
            // stair; above, a doorway to the next house.
            if last {
                self = self.ob(a, ux + 57, -42, ux + 60, 42, 0, 116, w);
            } else {
                let through: [Gap; 1] = [(-36, -20, 60, 104)];
                self = self
                    .wall_y(a, -42, 42, ux + 57, ux + 60, 56, 116, &through, w)
                    .mark(a, ux + 58, -28, 60);
                if stair {
                    let below: [Gap; 1] = [(-8, 8, 0, 44)];
                    self = self.wall_y(a, -42, 42, ux + 57, ux + 60, 0, 56, &below, w);
                } else {
                    self = self.ob(a, ux + 57, -42, ux + 60, 42, 0, 56, w);
                }
            }
            // The first floor; open over the stair, with a rail.
            if stair {
                // (The stair against the wall towards +x, and a table
                // against the walls: no gap a figure could not go through
                // between them and the walls.)
                self = self
                    .ob(a, ux, -42, ux + 47, 42, 56, 60, FLOOR)
                    .ob(a, ux + 47, -42, ux + 57, -18, 56, 60, FLOOR)
                    .stair(a, 2, 42, ux + 47, ux + 57, 0, 12, WOOD)
                    .ob(a, ux + 46, -18, ux + 47, 28, 60, 80, WOOD)
                    .mark(a, ux + 52, -26, 1)
                    .mark(a, ux + 52, 38, 60)
                    .mark(a, ux + 40, 36, 60)
                    .cache(a, ux + 12, 30, 60, k % 2 == 0);
            } else {
                // A table to stand behind, below, in the corner of the
                // back wall and the wall towards −x.
                let left = if k == 0 { ux + 3 } else { ux };
                self = self.ob(a, ux, -42, ux + 60, 42, 56, 60, FLOOR).ob(
                    a,
                    left,
                    30,
                    left + 12,
                    42,
                    0,
                    15,
                    WOOD,
                );
                // What lies on the table is got to from before it: a walk
                // leads there (Arena 19; the nearest place was outside,
                // behind the back wall).
                if k % 2 == 1 {
                    self = self
                        .cache(a, left + 6, 36, 15, false)
                        .mark(a, left + 6, 20, 1);
                }
            }
            self = self
                .mark(a, ux + 14, -62, 0)
                .mark(a, ux + 14, -30, 1)
                .mark(a, ux + 26, 10, 1)
                .mark(a, ux + 20, 0, 60);
            k += 1;
        }
        self
    }

    /// A car about (`x`, `y`) of `look`, along x or along y, on ground
    /// `z` twentieths up: a body 4.2 by 1.8 m, 0.9 m high, you jump onto,
    /// and the cabin over it in two steps, as its shape rises to its roof
    /// (`res/make_props.py`; granskning 0087, fynd 3).
    pub(crate) const fn car(self, x: i32, y: i32, along_x: bool, look: u8, z: i32) -> Free {
        let (hx, hy) = if along_x { (21, 9) } else { (9, 21) };
        let (cx, cy) = (7, 7);
        let (tx, ty) = if along_x { (3, 6) } else { (6, 3) };
        let first = self.count();
        self.o(x - hx, y - hy, x + hx, y + hy, z + 3, z + 18, look)
            .o(x - cx, y - cy, x + cx, y + cy, z + 18, z + 23, METAL)
            .o(x - tx, y - ty, x + tx, y + ty, z + 23, z + 28, METAL)
            .o(
                x - hx + 4,
                y - hy + 2,
                x + hx - 4,
                y + hy - 2,
                z,
                z + 3,
                ROCK,
            )
            .prop(prop::CAR, first, along_x, look)
    }

    /// A bus along x about (`x`, `y`): twelve metres, as high as a
    /// figure cannot jump, its roof a step over the cars'.
    pub(crate) const fn bus(self, x: i32, y: i32) -> Free {
        let first = self.count();
        self.o(x - 60, y - 13, x + 60, y + 13, 4, 56, CONTAINER_GREEN)
            .o(x - 58, y - 12, x + 58, y + 12, 56, 60, METAL)
            .o(x - 56, y - 11, x + 56, y + 11, 0, 4, ROCK)
            .prop(prop::BUS, first, true, CONTAINER_GREEN)
    }

    /// A van along y about (`x`, `y`): 5.5 by 2 metres, 2.4 high.
    pub(crate) const fn van(self, x: i32, y: i32, look: u8) -> Free {
        let first = self.count();
        self.o(x - 10, y - 27, x + 10, y + 27, 4, 48, look)
            .o(x - 9, y + 12, x + 9, y + 27, 48, 52, METAL)
            .o(x - 8, y - 25, x + 8, y + 25, 0, 4, ROCK)
            .prop(prop::VAN, first, false, look)
    }

    /// A tree on ground `z` up: a trunk and a crown in two layers, no
    /// wider than a metre each way from the trunk, which holds it.
    pub(crate) const fn tree(self, x: i32, y: i32, z: i32) -> Free {
        let first = self.count();
        self.o(x - 2, y - 2, x + 2, y + 2, z, z + 50, WOOD)
            .o(x - 10, y - 10, x + 10, y + 10, z + 50, z + 84, LEAVES)
            .o(x - 7, y - 7, x + 7, y + 7, z + 84, z + 104, LEAVES)
            // Two trees of a sort, turned this way or that by where they
            // stand.
            .prop(prop::TREE, first, (x + y) % 20 == 0, LEAVES)
    }

    /// A planter of concrete with a shrub in it, on ground `z` up: one
    /// to crouch behind.
    pub(crate) const fn planter(self, x: i32, y: i32, z: i32) -> Free {
        let first = self.count();
        self.o(x - 8, y - 8, x + 8, y + 8, z, z + 10, CONCRETE)
            .o(x - 7, y - 7, x + 7, y + 7, z + 10, z + 22, LEAVES)
            .prop(prop::PLANTER, first, (x + y) % 20 == 0, LEAVES)
    }

    /// A hedge from (`x0`, `y0`) to (`x1`, `y1`), a metre high.
    pub(crate) const fn hedge(self, x0: i32, y0: i32, x1: i32, y1: i32, z: i32) -> Free {
        let first = self.count();
        self.o(x0, y0, x1, y1, z, z + 20, LEAVES).prop(
            prop::HEDGE,
            first,
            x1 - x0 >= y1 - y0,
            LEAVES,
        )
    }
}

const STREET: At = at(0, 0, 0);

/// The town.
pub const STADEN: Free = Free::new()
    // The wall about it all, outside the floor.
    .b(-620, -620, -600, 620, 70, CONCRETE)
    .b(600, -620, 620, 620, 70, CONCRETE)
    .b(-600, -620, 600, -600, 70, CONCRETE)
    .b(-600, 600, 600, 620, 90, CONCRETE)
    // ---- the height in the north, 3.5 m up, from y = 14 m to the wall.
    // Its ground, in pieces about the tunnel (x −26 to −23 m) and the
    // sunken yard it comes out in (y 26 to 36 m), with a stair up from
    // the yard; the slab over the tunnel; the parapet along its edge.
    .b(-600, EDGE, -300, 600, HEIGHT, PAVING)
    .b(-190, EDGE, 600, 600, HEIGHT, PAVING)
    .b(-300, EDGE, -260, 260, HEIGHT, PAVING)
    .b(-230, EDGE, -190, 260, HEIGHT, PAVING)
    .b(-300, 360, -190, 600, HEIGHT, PAVING)
    .o(-260, EDGE, -230, 260, 50, HEIGHT, PAVING)
    .stair(STREET, 3, 260, -220, -190, 0, 14, CONCRETE)
    .mark(STREET, -245, 120, 0)
    .mark(STREET, -245, 200, 0)
    .mark(STREET, -245, 255, 0)
    .mark(STREET, -260, 300, 0)
    .mark(STREET, -250, 345, 0)
    .mark(STREET, -205, 342, 0)
    .mark(STREET, -205, 252, HEIGHT)
    .o(-600, EDGE, -580, EDGE + 3, HEIGHT, HEIGHT + 20, CONCRETE)
    .o(-520, EDGE, -50, EDGE + 3, HEIGHT, HEIGHT + 20, CONCRETE)
    .o(50, EDGE, 150, EDGE + 3, HEIGHT, HEIGHT + 20, CONCRETE)
    .o(210, EDGE, 480, EDGE + 3, HEIGHT, HEIGHT + 20, CONCRETE)
    .o(560, EDGE, 600, EDGE + 3, HEIGHT, HEIGHT + 20, CONCRETE)
    // The wide stair up in the middle, and a ramp at each end.
    .stair(STREET, 2, EDGE, -50, 50, 0, 14, CONCRETE)
    .ramp(2, EDGE, 480, 560, 0, HEIGHT)
    .ramp(2, EDGE, -580, -520, 0, HEIGHT)
    // ---- the footbridge from the height's edge over the main street to
    // the rows on the south side: a deck 3.5 m up on pillars, rails, and
    // a stair down at its south end.
    .o(160, -110, 200, EDGE, HEIGHT - 6, HEIGHT, METAL)
    .o(160, -110, 162, EDGE, HEIGHT, HEIGHT + 20, METAL)
    .o(198, -110, 200, EDGE, HEIGHT, HEIGHT + 20, METAL)
    .b(170, 76, 190, 84, HEIGHT - 6, CONCRETE)
    .b(170, -4, 190, 4, HEIGHT - 6, CONCRETE)
    .b(170, -84, 190, -76, HEIGHT - 6, CONCRETE)
    .stair(STREET, 2, -110, 162, 198, 0, 14, CONCRETE)
    .mark(STREET, 180, -190, 0)
    .mark(STREET, 180, -100, HEIGHT)
    .mark(STREET, 180, -50, HEIGHT)
    .mark(STREET, 180, 0, HEIGHT)
    .mark(STREET, 180, 50, HEIGHT)
    .mark(STREET, 180, 100, HEIGHT)
    .mark(STREET, 180, 150, HEIGHT)
    .cache(STREET, 180, 40, HEIGHT, true)
    // ---- the south: rows along the main street (y −6 to 6 m), an alley
    // behind them, rows back to back with them, a street, and the last
    // rows, a square with a tower and a yard with containers.
    .terrace(at(-300, -110, 2), 5, HOUSE_PLASTER)
    .terrace(at(340, -110, 2), 3, HOUSE_BRICK)
    .terrace(at(-300, -245, 0), 5, HOUSE_BRICK)
    .terrace(at(340, -245, 0), 3, PLASTER)
    // Between and beside them, rows that close the town up: a gap of a
    // metre and a half to the wall and the next row is an alley one
    // walks single file (Arena 18).
    .terrace(at(-525, -110, 2), 2, BRICK)
    .terrace(at(0, -110, 2), 2, SANDSTONE)
    .terrace(at(520, -110, 2), 2, HOUSE_PLASTER)
    .terrace(at(-525, -245, 0), 2, HOUSE_PLASTER)
    .terrace(at(40, -245, 0), 3, HOUSE_BRICK)
    .terrace(at(520, -245, 0), 2, BRICK)
    .terrace(at(-330, -400, 2), 4, PLASTER)
    .terrace(at(240, -400, 2), 3, HOUSE_PLASTER)
    .tower(at(-420, -530, 0))
    // A small market on paving, its stalls on it.
    .b(-190, -575, -40, -490, 1, PAVING)
    .stall(at(-150, -520, 0))
    .stall(at(-80, -540, 1))
    .b(330, -575, 390, -550, 52, CONTAINER_BLUE)
    .b(410, -580, 435, -520, 52, CONTAINER_RED)
    .o(410, -580, 435, -520, 52, 104, CONTAINER_GREEN)
    .shed(at(530, -560, 0))
    .van(300, -500, CONTAINER_RED)
    // Cars along the main street and the street to the south.
    .car(-480, -30, true, CONTAINER_RED, 0)
    .car(-330, 42, true, CONTAINER_BLUE, 0)
    .car(-180, -30, true, CONTAINER_GREEN, 0)
    .car(80, 42, true, CONTAINER_RED, 0)
    .car(360, -30, true, CONTAINER_BLUE, 0)
    .car(-420, -322, true, CONTAINER_GREEN, 0)
    .car(100, -330, true, CONTAINER_RED, 0)
    .car(470, -322, true, CONTAINER_BLUE, 0)
    .bus(420, 30)
    // Trees and planters along the main street, hedges by the alley.
    .tree(-540, 52, 0)
    .tree(-100, -52, 0)
    .tree(260, 52, 0)
    .planter(-400, 50, 0)
    .planter(-10, 48, 0)
    .planter(130, -48, 0)
    .planter(-250, -28, 0)
    .hedge(-110, -330, -60, -322, 0)
    .hedge(60, -330, 110, -322, 0)
    .tree(-60, -470, 0)
    .tree(80, -560, 0)
    .tree(200, -470, 0)
    // ---- the square below the height (y 6 to 14 m): a kiosk, benches.
    .b(-380, 90, -340, 120, 50, WOOD)
    .o(-384, 86, -336, 124, 50, 54, ROOF)
    .b(260, 96, 300, 104, 9, WOOD)
    .b(-160, 96, -120, 104, 9, WOOD)
    .car(-470, 100, true, CONTAINER_BLUE, 0)
    .planter(100, 110, 0)
    .planter(-300, 110, 0)
    // ---- on the height: the church and the bell tower by a square with a
    // fountain, the market, and rows.
    .church(at_z(-430, 330, 0, HEIGHT))
    .tower(at_z(-200, 520, 2, HEIGHT))
    .b(-50, 290, 50, 310, HEIGHT + 14, SANDSTONE)
    .o(-30, 270, 30, 330, HEIGHT, HEIGHT + 8, SANDSTONE)
    // The market square, paved, its stalls on it.
    .o(-140, 190, 140, 420, HEIGHT, HEIGHT + 1, PAVING)
    .stall(at_z(-100, 230, 0, HEIGHT))
    .stall(at_z(100, 230, 0, HEIGHT))
    .stall(at_z(0, 380, 2, HEIGHT))
    .terrace(at_z(330, 230, 2, HEIGHT), 3, BRICK)
    .terrace(at_z(330, 380, 0, HEIGHT), 3, SANDSTONE)
    .terrace(at_z(330, 520, 0, HEIGHT), 3, HOUSE_PLASTER)
    // Rows that close the height up too: along the north wall, behind
    // the church and beside the tower, and along the east wall.
    .terrace(at_z(-470, 520, 0, HEIGHT), 3, HOUSE_BRICK)
    .terrace(at_z(30, 520, 0, HEIGHT), 2, PLASTER)
    .terrace(at_z(520, 300, 1, HEIGHT), 3, HOUSE_PLASTER)
    .car(150, 460, false, CONTAINER_GREEN, HEIGHT)
    .car(-90, 470, true, CONTAINER_RED, HEIGHT)
    .tree(-300, 200, HEIGHT)
    .tree(-140, 420, HEIGHT)
    .tree(120, 320, HEIGHT)
    .tree(-120, 240, HEIGHT)
    .planter(-60, 180, HEIGHT)
    .planter(60, 180, HEIGHT)
    .hedge(-330, 440, -230, 448, HEIGHT)
    .hedge(520, 420, 580, 428, HEIGHT)
    // Where a walk leads about the open places: the square below, the
    // stair and the ramps.
    .mark(STREET, 0, 64, 0)
    .mark(STREET, 0, 150, HEIGHT)
    .mark(STREET, 520, 64, 0)
    .mark(STREET, 520, 150, HEIGHT)
    .mark(STREET, -550, 64, 0)
    .mark(STREET, -550, 150, HEIGHT)
    // Weapons out in the open.
    .cache(STREET, 0, 240, HEIGHT + 1, false)
    .cache(STREET, 460, 480, HEIGHT, false)
    // And one in the open near where each wakes, a few metres off.
    .out_cache(-500, -540, false)
    .out_cache(-210, -560, false)
    .out_cache(100, -500, false)
    .out_cache(-520, -320, false)
    .out_cache(-240, -320, false)
    .out_cache(220, -310, true)
    .out_cache(520, -320, false)
    .out_cache(410, -10, true)
    .cache(STREET, -540, 270, HEIGHT, false)
    .cache(STREET, 500, 430, HEIGHT, false);

crate::index_of!(pub STADEN_INDEX, STADEN.solids(), HALF * T, HALF * T);
#[cfg(feature = "fine")]
crate::fine_of!(pub STADEN_FINE, STADEN.solids(), HALF * T, HALF * T);

/// Where the figures wake when a game begins: one each, out in the open
/// all over the town, below and on the height.
pub const STADEN_WAKE: [Spot; 16] = [
    (-540 * T, -520 * T, 0),
    (-250 * T, -560 * T, 0),
    (60 * T, -500 * T, 0),
    (420 * T, -470 * T, 0),
    (-560 * T, -320 * T, 0),
    (-200 * T, -320 * T, 0),
    (180 * T, -310 * T, 0),
    (560 * T, -320 * T, 0),
    (-450 * T, 0, 0),
    (-150 * T, 0, 0),
    (130 * T, 10 * T, 0),
    (450 * T, -10 * T, 0),
    (-520 * T, 250 * T, HEIGHT * Z),
    (-100 * T, 300 * T, HEIGHT * Z),
    (100 * T, 420 * T, HEIGHT * Z),
    (500 * T, 470 * T, HEIGHT * Z),
];

/// Where the bikes stand when a game begins (Arena 19): along the main
/// street and the street to the south, on the square below the height,
/// and on the height. Over `(x, y)` on what is under `z`; which way each
/// stands, 256 to the turn, along its street.
pub const STADEN_BIKES: [(i32, i32, i32, u8); 8] = [
    (-280 * T, 10 * T, 0, 64),
    (240 * T, -10 * T, 0, 192),
    (-100 * T, 80 * T, 0, 64),
    (-150 * T, -335 * T, 0, 192),
    (330 * T, -320 * T, 0, 192),
    (-20 * T, 205 * T, (HEIGHT + 1) * Z, 64),
    (230 * T, 300 * T, HEIGHT * Z, 0),
    (-520 * T, 190 * T, HEIGHT * Z, 64),
];
