//! Bruket: the second ground of the game where the last one standing
//! wins ([`crate::mode::LAST`]). An old ironworks and the village about
//! it, 144 metres square like Byn: the works hall with a catwalk along
//! its wall and its chimney, a railway across the ground with wagons on
//! it, a lumber yard, two rows of workers' cottages that face each other
//! across their street, the manor and its walled garden, the church, a
//! bell tower on the square, a warehouse, a barn and a rock.
//!
//! Built of the pieces Byn is built of ([`crate::byn::Free`]) and two of
//! its own, the hall and the chimney; lengths along the floor in tenths
//! of a metre and heights in twentieths.

use crate::byn::{at, high, window, At, Free, Spot, DOOR, HALF, T};
use crate::maps::look::*;

impl Free {
    /// The works hall, 20 by 30 metres and eight high: a gate five metres
    /// wide towards −y and a door towards +y, windows along its −x side,
    /// high windows along its +x side over a catwalk three metres up with
    /// a stair to it and a rail at its edge, and inside the machines, a
    /// conveyor down the middle and a stack of crates.
    pub(crate) const fn hall(self, a: At) -> Free {
        let w = BRICK;
        self.wall_x(a, -100, 100, -150, -147, 0, 160, &[(-25, 25, 0, 90)], w)
            .wall_x(a, -100, 100, 147, 150, 0, 160, &[DOOR], w)
            .wall_y(
                a,
                -147,
                147,
                -100,
                -97,
                0,
                160,
                &[
                    window(-110, 0),
                    window(-50, 0),
                    window(10, 0),
                    window(70, 0),
                ],
                w,
            )
            .wall_y(
                a,
                -147,
                147,
                97,
                100,
                0,
                160,
                &[high(-40), high(40), high(110)],
                w,
            )
            .ob(a, -100, -150, 100, 150, 160, 166, METAL)
            // A floor of concrete, a hand high.
            .ob(a, -97, -147, 97, 147, 0, 1, CONCRETE)
            // The catwalk along the +x wall, its stair and its rail.
            .ob(a, 77, -60, 97, 140, 56, 60, METAL)
            .stair(a, 2, -60, 77, 97, 0, 12, METAL)
            .ob(a, 77, -60, 78, 140, 60, 80, METAL)
            // The machines, the conveyor and the crates, apart enough for
            // a figure between them.
            .ob(a, -60, -80, -20, -20, 0, 40, METAL)
            .ob(a, -60, 20, -20, 80, 0, 24, METAL)
            .ob(a, -5, -120, 5, 120, 0, 20, METAL)
            .ob(a, 20, -100, 50, -60, 0, 15, CRATE)
            .mark(a, 0, -170, 0)
            .mark(a, 0, -135, 1)
            .mark(a, 0, 170, 0)
            .mark(a, 0, 135, 1)
            .mark(a, -40, 0, 1)
            .mark(a, -40, 110, 1)
            .mark(a, -80, -110, 1)
            .mark(a, -80, -50, 1)
            .mark(a, -80, 0, 1)
            .mark(a, -80, 50, 1)
            .mark(a, -80, 110, 1)
            .mark(a, 40, 0, 1)
            .mark(a, 40, 100, 1)
            .mark(a, 87, -128, 1)
            .mark(a, 87, -50, 60)
            .mark(a, 87, 20, 60)
            .mark(a, 87, 90, 60)
            .mark(a, 87, 128, 60)
            // (At the foot of the crates and not on them: no bot jumps,
            // granskning 0074, fynd 1.)
            .cache(a, 35, -55, 1, false)
            .cache(a, -80, 60, 1, false)
            .cache(a, 87, 110, 60, true)
    }

    /// The works' chimney, three metres square and eighteen high.
    pub(crate) const fn chimney(self, x: i32, y: i32) -> Free {
        self.b(x - 15, y - 15, x + 15, y + 15, 360, BRICK)
    }

    /// A stack of planks in the lumber yard, 2.4 by 4 metres and one and
    /// a half high.
    pub(crate) const fn planks(self, x: i32, y: i32) -> Free {
        self.b(x - 12, y - 20, x + 12, y + 20, 30, WOOD)
    }
}

/// The works and the village.
pub const BRUKET: Free = Free::new()
    // The wall about it all, outside the floor.
    .b(-740, -740, -720, 740, 70, CONCRETE)
    .b(720, -740, 740, 740, 70, CONCRETE)
    .b(-720, -740, 720, -720, 70, CONCRETE)
    .b(-720, 720, 720, 740, 70, CONCRETE)
    // The street up from the works to the square, on to the north, and
    // the workers' street; the square itself is grass, as the works'
    // yard is.
    .b(-30, -200, 30, -100, 1, PAVING)
    .b(-30, 100, 30, 720, 1, PAVING)
    .b(-640, 370, -30, 430, 1, PAVING)
    // The bell tower on the square.
    .tower(at(0, 0, 0))
    // The railway across the ground, and its wagons: two containers and
    // a flat wagon with crates, apart enough to go between.
    .b(-720, -240, 720, -210, 1, PAVING)
    .b(-480, -246, -360, -204, 52, CONTAINER_RED)
    .b(-300, -246, -220, -204, 20, CRATE)
    .b(200, -246, 320, -204, 52, CONTAINER_GREEN)
    .b(380, -246, 500, -204, 52, METAL)
    // The works: the hall, its chimney and a shed, and the lumber yard.
    .hall(at(-350, -470, 0))
    .chimney(-190, -600)
    .shed(at(-160, -380, 1))
    .planks(150, -420)
    .planks(150, -520)
    .planks(230, -420)
    .planks(230, -560)
    .warehouse(at(470, -470, 2))
    // The workers' cottages in two rows facing each other.
    .cottage(at(-560, 300, 2), BRICK)
    .cottage(at(-440, 300, 2), BRICK)
    .cottage(at(-320, 300, 2), PLASTER)
    .cottage(at(-560, 500, 0), PLASTER)
    .cottage(at(-440, 500, 0), BRICK)
    .cottage(at(-320, 500, 0), BRICK)
    .shed(at(-160, 300, 3))
    // The manor and its garden wall, open on the street.
    .house(at(400, 470, 2), PLASTER)
    .b(280, 330, 650, 333, 24, BRICK)
    .b(647, 333, 650, 650, 24, BRICK)
    .b(280, 647, 650, 650, 24, BRICK)
    .b(280, 560, 283, 647, 24, BRICK)
    .house(at(560, 150, 1), BRICK)
    // The church beyond the square, and the barn and the rock on the
    // west.
    .church(at(180, 200, 0))
    .barn(at(-520, -40, 1))
    .rock(at(-200, 620, 2))
    .house(at(-220, 120, 3), PLASTER)
    // Firs.
    .fir(-120, -60)
    .fir(130, -120)
    .fir(-620, 620)
    .fir(620, -120)
    .fir(-60, 280)
    .fir(330, 50)
    .fir(-640, -320)
    .fir(80, 600)
    .fir(-380, 640)
    .fir(620, 650)
    // Weapons out in the open.
    .out_cache(-640, -640, false)
    .out_cache(640, -640, false)
    .out_cache(-640, 160, false)
    .out_cache(80, -330, true)
    .out_cache(350, -100, false)
    .out_cache(-80, 650, false);

crate::index_of!(pub BRUKET_INDEX, BRUKET.solids(), HALF * T, HALF * T);
#[cfg(feature = "fine")]
crate::fine_of!(pub BRUKET_FINE, BRUKET.solids(), HALF * T, HALF * T);

/// Where the figures wake when a game begins: one each, out in the open
/// all over the works and the village.
pub const BRUKET_WAKE: [Spot; 16] = [
    (-660 * T, -660 * T, 0),
    (-100 * T, -660 * T, 0),
    (300 * T, -660 * T, 0),
    (660 * T, -320 * T, 0),
    (-660 * T, -300 * T, 0),
    (-150 * T, -280 * T, 0),
    (320 * T, -320 * T, 0),
    (660 * T, 20 * T, 0),
    (-660 * T, 200 * T, 0),
    (-300 * T, 400 * T, 0),
    (120 * T, -170 * T, 0),
    (340 * T, 250 * T, 0),
    (-560 * T, 660 * T, 0),
    (-60 * T, 450 * T, 0),
    (200 * T, 660 * T, 0),
    (-380 * T, 120 * T, 0),
];
