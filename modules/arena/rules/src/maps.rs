//! The three grounds a match can be played on.
//!
//! Each is drawn for one team and stands twice: as written, and turned
//! half a turn about the middle for the other team ([`both_sides`]).
//! So neither team has a better side, and the second half of every list
//! is the first half seen from the other end. Lengths are written in
//! tenths of a metre, so that a layout reads as a drawing.

use crate::geo::{blocking, both_sides, Ground, Solid, M};

/// What a solid is made of, for the page to draw it.
pub mod look {
    pub const CONCRETE: u8 = 0;
    pub const BRICK: u8 = 1;
    pub const CRATE: u8 = 2;
    pub const CONTAINER_BLUE: u8 = 3;
    pub const CONTAINER_RED: u8 = 4;
    pub const SANDSTONE: u8 = 5;
    pub const PLASTER: u8 = 6;
    pub const ROOF: u8 = 7;
    pub const METAL: u8 = 8;
    pub const LOOKS: usize = 9;
}

/// A ground and where the teams begin on it.
#[derive(Clone, Copy, Debug)]
pub struct Map {
    pub name: &'static str,
    /// Half the floor's size along x and y.
    pub hx: i32,
    pub hy: i32,
    /// The solids of both sides, those that stop a figure first.
    pub solids: &'static [Solid],
    /// How many of them stop a figure.
    pub walls: usize,
    /// Where the first team begins; the second begins at the same places
    /// turned.
    pub spawns: [(i32, i32); 5],
    /// Which way the first team faces when a round begins.
    pub facing: u16,
    /// Where the first team may buy: x0, y0, x1, y1.
    pub buy: (i32, i32, i32, i32),
    /// Places worth going to, for the bots; each stands turned too.
    pub spots: &'static [(i32, i32)],
    /// The floor, sky and light the page draws: 0 harbour, 1 town, 2 ruins.
    pub theme: u8,
}

impl Map {
    /// The ground of the map.
    pub fn ground(&self) -> Ground<'static> {
        Ground {
            solids: self.solids,
            walls: &self.solids[..self.walls],
            hx: self.hx,
            hy: self.hy,
        }
    }

    /// Where member `k` of `team` begins.
    pub fn spawn(&self, team: u8, k: usize) -> (i32, i32) {
        let p = self.spawns[k % 5];
        if team == 0 {
            p
        } else {
            (-p.0, -p.1)
        }
    }

    /// Which way `team` faces at the start.
    pub fn facing(&self, team: u8) -> u16 {
        if team == 0 {
            self.facing
        } else {
            self.facing.wrapping_add(32_768)
        }
    }

    /// Whether `p` is where `team` may buy.
    pub fn may_buy(&self, team: u8, p: (i32, i32)) -> bool {
        let (x0, y0, x1, y1) = self.buy;
        let p = if team == 0 { p } else { (-p.0, -p.1) };
        p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1
    }

    /// Spot `k` of all of them, turned ones after the others.
    pub fn spot(&self, k: usize) -> (i32, i32) {
        let n = self.spots.len();
        let p = self.spots[k % n];
        if k % (2 * n) < n {
            p
        } else {
            (-p.0, -p.1)
        }
    }

    /// The number of spots, turned ones included.
    pub fn spot_count(&self) -> usize {
        2 * self.spots.len()
    }
}

const T: i32 = M / 10;

/// A box from the floor, `h` tenths high.
const fn b(x0: i32, y0: i32, x1: i32, y1: i32, h: i32, look: u8) -> Solid {
    Solid {
        x0: x0 * T,
        y0: y0 * T,
        x1: x1 * T,
        y1: y1 * T,
        z0: 0,
        z1: h * T,
        look,
    }
}

/// A box from `z0` to `z1` tenths up.
const fn o(x0: i32, y0: i32, x1: i32, y1: i32, z0: i32, z1: i32, look: u8) -> Solid {
    Solid {
        x0: x0 * T,
        y0: y0 * T,
        x1: x1 * T,
        y1: y1 * T,
        z0: z0 * T,
        z1: z1 * T,
        look,
    }
}

const fn tp(x: i32, y: i32) -> (i32, i32) {
    (x * T, y * T)
}

use look::*;

/// The harbour: containers in rows and stacks, crates, and a warehouse
/// in the middle with a door on every side.
const HARBOUR_SIDE: [Solid; 30] = [
    // The fence around it, outside the floor.
    b(-340, -220, -320, 220, 60, CONCRETE),
    b(-340, 200, 0, 220, 60, CONCRETE),
    b(-340, -220, 0, -200, 60, CONCRETE),
    // Crates by the way out of the start.
    b(-262, -70, -250, -58, 12, CRATE),
    b(-262, 58, -250, 70, 12, CRATE),
    o(-262, 58, -250, 70, 12, 24, CRATE),
    // Containers: two rows and a stack.
    b(-224, -152, -164, -128, 26, CONTAINER_BLUE),
    o(-218, -152, -158, -128, 26, 52, CONTAINER_RED),
    b(-154, 40, -130, 100, 26, CONTAINER_RED),
    b(-136, -72, -76, -48, 26, CONTAINER_BLUE),
    b(-206, 118, -182, 178, 26, CONTAINER_BLUE),
    b(-206, -40, -182, 20, 26, CONTAINER_RED),
    // Crates in a heap and alone.
    b(-98, 120, -86, 132, 12, CRATE),
    b(-86, 120, -74, 132, 12, CRATE),
    o(-92, 120, -80, 132, 12, 24, CRATE),
    b(-42, -164, -30, -152, 12, CRATE),
    b(-150, -100, -138, -88, 12, CRATE),
    // Low concrete blocks to hide behind.
    b(-142, -22, -136, 22, 10, CONCRETE),
    b(-244, 82, -204, 88, 10, CONCRETE),
    b(-60, 150, -20, 156, 10, CONCRETE),
    // A light mast.
    b(-286, 150, -278, 158, 70, METAL),
    // The warehouse: walls with doors west, north and south, a roof, and
    // crates inside.
    b(-60, -45, -56, -12, 34, BRICK),
    b(-60, 12, -56, 45, 34, BRICK),
    b(-56, 41, -14, 45, 34, BRICK),
    b(-56, -45, -14, -41, 34, BRICK),
    o(-60, -45, 0, 45, 34, 38, ROOF),
    b(-12, -10, 0, 10, 12, CRATE),
    b(-36, 14, -24, 26, 12, CRATE),
    // A bollard row along the water.
    b(-120, -196, -112, -188, 8, METAL),
    b(-60, -196, -52, -188, 8, METAL),
];

const HARBOUR: [Solid; 60] = both_sides(HARBOUR_SIDE);

const HARBOUR_SPOTS: [(i32, i32); 6] = [
    tp(-166, 0),
    tp(-100, 150),
    tp(-100, -110),
    tp(-30, 0),
    tp(-250, -150),
    tp(-30, 175),
];

/// The town: houses with alleys between, an arch over one of them, and a
/// fountain on the square in the middle.
const TOWN_SIDE: [Solid; 26] = [
    b(-320, -260, -300, 260, 80, BRICK),
    b(-320, 240, 0, 260, 80, BRICK),
    b(-320, -260, 0, -240, 80, BRICK),
    // Houses.
    b(-300, -80, -220, 40, 70, BRICK),
    b(-180, -240, -100, -160, 60, PLASTER),
    b(-180, 60, -90, 140, 80, PLASTER),
    b(-60, -150, 20, -90, 60, BRICK),
    b(-300, 120, -220, 240, 70, BRICK),
    b(-80, 160, -20, 240, 60, PLASTER),
    // Roofs a little wider than the houses.
    o(-304, -84, -216, 44, 70, 74, ROOF),
    o(-184, 56, -86, 144, 80, 84, ROOF),
    // An arch over the alley between the two western houses.
    o(-268, 40, -252, 120, 32, 44, BRICK),
    // A garden wall and a broken one.
    b(-200, -124, -196, -20, 22, PLASTER),
    b(-120, 172, -116, 236, 14, PLASTER),
    // Market carts and crates.
    b(-142, -62, -118, -42, 10, CRATE),
    b(-62, 18, -46, 34, 12, CRATE),
    b(-250, -130, -238, -118, 12, CRATE),
    b(-210, 160, -198, 172, 12, CRATE),
    o(-210, 160, -198, 172, 12, 24, CRATE),
    // The fountain: a low basin and a column.
    b(-30, -30, 0, 30, 6, SANDSTONE),
    b(-6, -6, 0, 6, 24, SANDSTONE),
    // Benches.
    b(-70, -10, -64, 10, 5, METAL),
    b(-20, -70, 0, -64, 5, METAL),
    // Lamp posts.
    b(-104, -4, -100, 0, 40, METAL),
    b(-160, 20, -156, 24, 40, METAL),
    b(-40, 60, -36, 64, 40, METAL),
];

const TOWN: [Solid; 52] = both_sides(TOWN_SIDE);

const TOWN_SPOTS: [(i32, i32); 6] = [
    tp(-240, 90),
    tp(-150, -110),
    tp(-40, -50),
    tp(-120, 0),
    tp(-60, 120),
    tp(-150, 200),
];

/// The ruins: broken walls of sandstone, a ring of columns with lintels in
/// the middle, a colonnade and an obelisk.
const RUINS_SIDE: [Solid; 26] = [
    b(-300, -300, -280, 300, 50, SANDSTONE),
    b(-300, 280, 0, 300, 50, SANDSTONE),
    b(-300, -300, 0, -280, 50, SANDSTONE),
    // Broken walls.
    b(-160, -200, -150, -60, 30, SANDSTONE),
    b(-160, 60, -150, 200, 18, SANDSTONE),
    b(-100, -122, -20, -112, 25, SANDSTONE),
    b(-100, 100, -60, 108, 40, SANDSTONE),
    b(-230, -150, -190, -142, 14, SANDSTONE),
    // Rubble.
    b(-200, 120, -180, 140, 8, CONCRETE),
    b(-120, -6, -106, 8, 10, SANDSTONE),
    b(-250, 60, -238, 72, 12, SANDSTONE),
    // The ring of columns, and the lintels over them.
    b(-44, -44, -34, -34, 60, SANDSTONE),
    b(-44, 34, -34, 44, 60, SANDSTONE),
    b(-50, -5, -40, 5, 60, SANDSTONE),
    o(-44, -44, -34, 44, 60, 68, SANDSTONE),
    o(-44, 34, 0, 44, 60, 68, SANDSTONE),
    o(-44, -44, 0, -34, 60, 68, SANDSTONE),
    // An altar in the middle.
    b(-10, -14, 0, 14, 10, SANDSTONE),
    // The colonnade to the north.
    b(-126, 196, -114, 208, 70, SANDSTONE),
    b(-66, 196, -54, 208, 70, SANDSTONE),
    b(-6, 196, 0, 208, 70, SANDSTONE),
    o(-126, 196, 0, 208, 70, 78, SANDSTONE),
    // The obelisk.
    b(-222, 200, -210, 212, 90, CONCRETE),
    // Steps of a fallen stair.
    b(-200, -240, -170, -228, 6, SANDSTONE),
    b(-200, -252, -170, -240, 12, SANDSTONE),
    b(-120, -260, -100, -200, 20, SANDSTONE),
];

const RUINS: [Solid; 52] = both_sides(RUINS_SIDE);

const RUINS_SPOTS: [(i32, i32); 6] = [
    tp(-200, 0),
    tp(-100, 160),
    tp(-100, -170),
    tp(-20, -60),
    tp(-180, 230),
    tp(-60, 60),
];

/// Every map, in the order matches go through them.
pub const MAPS: [Map; 3] = [
    Map {
        name: "Hamnen",
        hx: 320 * T,
        hy: 200 * T,
        solids: &HARBOUR,
        walls: blocking(&HARBOUR),
        spawns: [
            tp(-292, -40),
            tp(-292, 0),
            tp(-292, 40),
            tp(-272, -20),
            tp(-272, 20),
        ],
        facing: 16_384,
        buy: (-320 * T, -200 * T, -230 * T, 200 * T),
        spots: &HARBOUR_SPOTS,
        theme: 0,
    },
    Map {
        name: "Kvarteret",
        hx: 300 * T,
        hy: 240 * T,
        solids: &TOWN,
        walls: blocking(&TOWN),
        spawns: [
            tp(-280, -212),
            tp(-250, -216),
            tp(-220, -212),
            tp(-265, -182),
            tp(-235, -182),
        ],
        facing: 8_192,
        buy: (-300 * T, -240 * T, -186 * T, -96 * T),
        spots: &TOWN_SPOTS,
        theme: 1,
    },
    Map {
        name: "Ruinen",
        hx: 280 * T,
        hy: 280 * T,
        solids: &RUINS,
        walls: blocking(&RUINS),
        spawns: [
            tp(-245, -40),
            tp(-245, 0),
            tp(-245, 40),
            tp(-225, -20),
            tp(-225, 20),
        ],
        facing: 16_384,
        buy: (-280 * T, -110 * T, -190 * T, 110 * T),
        spots: &RUINS_SPOTS,
        theme: 2,
    },
];

/// Map `k`, wrapping.
pub fn get(k: u8) -> &'static Map {
    &MAPS[usize::from(k) % MAPS.len()]
}
