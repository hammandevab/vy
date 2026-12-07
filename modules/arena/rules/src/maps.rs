//! The three grounds a match can be played on.
//!
//! Each is drawn for one team and stands twice: as written, and turned
//! half a turn about the middle for the other team. So neither team has
//! a better side, and the second half of every list is the first half
//! seen from the other end. Lengths along the floor are written in tenths
//! of a metre and heights in twentieths (5 cm), so that a layout reads as
//! a drawing.
//!
//! Every ground is built the same way. Each team begins in a yard behind
//! a wall with three ways out, none of which looks straight at the other
//! team's. Between the yards the ground has heights: a stair is a row of
//! steps a quarter of a metre high, half a metre deep, which a figure
//! walks up; a crate is a metre or so, which it jumps onto; a wall is
//! higher, and a low one is something to duck behind.

use crate::geo::{index, Ground, Index, Solid, M};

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
    pub const WOOD: u8 = 9;
    pub const PAVING: u8 = 10;
    pub const CONTAINER_GREEN: u8 = 11;
    /// The wall of a house, with windows: plastered, and of brick.
    pub const HOUSE_PLASTER: u8 = 12;
    pub const HOUSE_BRICK: u8 = 13;
    pub const LOOKS: usize = 14;
}

/// A ground and where the teams begin on it.
#[derive(Clone, Copy, Debug)]
pub struct Map {
    pub name: &'static str,
    /// Half the floor's size along x and y.
    pub hx: i32,
    pub hy: i32,
    /// The solids of both sides.
    pub solids: &'static [Solid],
    /// Which of them are near each square of the floor.
    pub index: &'static Index,
    /// Where the first team begins; the second begins at the same places
    /// turned. Their feet are on what is under them at `spawn_z` or lower.
    pub spawns: [(i32, i32); 5],
    pub spawn_z: i32,
    /// Which way the first team faces when a round begins.
    pub facing: u16,
    /// Where the first team may buy: x0, y0, x1, y1.
    pub buy: (i32, i32, i32, i32),
    /// Places worth going to, for the bots; each stands turned too.
    pub spots: &'static [(i32, i32)],
    /// The middles of the two zones, A and B, of the game where one team
    /// is to take and hold one of them ([`ZONE_R`] about each): on the
    /// second team's half, where the defenders begin.
    pub zones: [(i32, i32); 2],
    /// The floor, sky and light the page draws: 0 harbour, 1 town, 2 ruins.
    pub theme: u8,
}

impl Map {
    /// The ground of the map.
    pub fn ground(&self) -> Ground<'static> {
        Ground {
            solids: self.solids,
            hx: self.hx,
            hy: self.hy,
            index: Some(self.index),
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

    /// Spot `k` of all of them: the spots, the same turned, and last the
    /// two zones.
    pub fn spot(&self, k: usize) -> (i32, i32) {
        let n = self.spots.len();
        let k = k % (2 * n + 2);
        if k >= 2 * n {
            self.zones[k - 2 * n]
        } else if k < n {
            self.spots[k]
        } else {
            let p = self.spots[k - n];
            (-p.0, -p.1)
        }
    }

    /// The number of spots, turned ones and the zones included.
    pub fn spot_count(&self) -> usize {
        2 * self.spots.len() + 2
    }

    /// Which spot zone `k` is.
    pub fn zone_spot(&self, k: usize) -> usize {
        2 * self.spots.len() + k % 2
    }

    /// Whether a figure with its feet at `z` over `p` stands in zone `k`:
    /// within [`ZONE_R`] of its middle, and on the ground or what lies
    /// on it, not on a roof above.
    pub fn in_zone(&self, k: usize, p: (i32, i32), z: i32) -> bool {
        let c = self.zones[k % 2];
        let (dx, dy) = (i64::from(p.0 - c.0), i64::from(p.1 - c.1));
        z <= ZONE_TOP && dx * dx + dy * dy <= i64::from(ZONE_R) * i64::from(ZONE_R)
    }
}

/// How far from its middle a zone reaches, and how high over the floor a
/// figure may stand and still be in it.
pub const ZONE_R: i32 = 4 * M;
pub const ZONE_TOP: i32 = 2 * M;

/// A tenth of a metre along the floor, and a twentieth upwards.
const T: i32 = M / 10;
const Z: i32 = M / 20;
/// A step of a stair: a quarter of a metre up, half a metre along.
const RISER: i32 = 5;
const TREAD: i32 = 5;

/// The most solids a side is drawn with.
const MOST: usize = 120;

/// A side of a ground as it is drawn: solids, and how many.
struct Side {
    n: usize,
    s: [Solid; MOST],
}

/// Both sides of a ground.
pub struct Both {
    n: usize,
    s: [Solid; 2 * MOST],
}

impl Both {
    const fn solids(&self) -> &[Solid] {
        self.s.split_at(self.n).0
    }
}

impl Side {
    const fn new() -> Side {
        Side {
            n: 0,
            s: [Solid::EMPTY; MOST],
        }
    }

    const fn add(mut self, w: Solid) -> Side {
        assert!(self.n < MOST, "too many solids for a side");
        self.s[self.n] = w;
        self.n += 1;
        self
    }

    /// A box from the floor, `h` twentieths high.
    const fn b(self, x0: i32, y0: i32, x1: i32, y1: i32, h: i32, look: u8) -> Side {
        self.o(x0, y0, x1, y1, 0, h, look)
    }

    /// A box from `z0` to `z1` twentieths up.
    #[allow(clippy::too_many_arguments)]
    const fn o(self, x0: i32, y0: i32, x1: i32, y1: i32, z0: i32, z1: i32, look: u8) -> Side {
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

    /// A stair of `steps` steps from the height `from`, rising along `way`
    /// (0 towards +x, 1 towards −x, 2 towards +y, 3 towards −y) and ending
    /// at the edge (`x`, `y0`..`y1` for a stair along x) where it is
    /// highest. Each step stands on the floor.
    #[allow(clippy::too_many_arguments)]
    const fn stair(
        mut self,
        way: u8,
        top: i32,
        a0: i32,
        a1: i32,
        from: i32,
        steps: i32,
        look: u8,
    ) -> Side {
        let mut k = 0;
        while k < steps {
            // Step `k` from the top: the highest first.
            let h = from + (steps - k) * RISER;
            let (near, far) = (k * TREAD, (k + 1) * TREAD);
            self = match way {
                0 => self.b(top - far, a0, top - near, a1, h, look),
                1 => self.b(top + near, a0, top + far, a1, h, look),
                2 => self.b(a0, top - far, a1, top - near, h, look),
                _ => self.b(a0, top + near, a1, top + far, h, look),
            };
            k += 1;
        }
        self
    }

    /// The side and the same turned half a turn.
    const fn both(self) -> Both {
        let mut out = Both {
            n: 2 * self.n,
            s: [Solid::EMPTY; 2 * MOST],
        };
        let mut i = 0;
        while i < self.n {
            out.s[2 * i] = self.s[i];
            out.s[2 * i + 1] = self.s[i].turned();
            i += 1;
        }
        out
    }
}

const fn tp(x: i32, y: i32) -> (i32, i32) {
    (x * T, y * T)
}

use look::*;

/// The harbour, 56 by 40 metres. Each team begins behind a row of
/// containers two high, with three gaps under the upper ones. North of the middle a loading dock stands
/// a metre and a quarter over the quay, with a stair at its end; in the
/// middle a warehouse has a gallery two and a half metres up, a stair to
/// it and slits to shoot from; south a container can be climbed by way of
/// a crate.
const HARBOUR: Both = Side::new()
    // The fence, outside the floor.
    .b(-300, -220, -280, 220, 80, CONCRETE)
    .b(-300, 200, 0, 220, 80, CONCRETE)
    .b(-300, -220, 0, -200, 80, CONCRETE)
    // The row of containers before the yard, gaps at y -16..-12, -2..2
    // and 12..16.
    .b(-210, -200, -185, -160, 50, CONTAINER_RED)
    .b(-210, -120, -185, -60, 50, CONTAINER_BLUE)
    .b(-210, -60, -185, -20, 50, CONTAINER_GREEN)
    .b(-210, 20, -185, 60, 50, CONTAINER_RED)
    .b(-210, 60, -185, 120, 50, CONTAINER_GREEN)
    .b(-210, 160, -185, 200, 50, CONTAINER_BLUE)
    // A second row on top of it, over the gaps too: nobody sees over
    // the row from a jump or from a crate in the yard.
    .o(-210, -200, -185, -150, 50, 100, CONTAINER_GREEN)
    .o(-210, -150, -185, -110, 50, 100, CONTAINER_BLUE)
    .o(-210, -110, -185, -50, 50, 100, CONTAINER_RED)
    .o(-210, -50, -185, -5, 50, 100, CONTAINER_BLUE)
    .o(-210, -5, -185, 40, 50, 100, CONTAINER_GREEN)
    .o(-210, 40, -185, 100, 50, 100, CONTAINER_BLUE)
    .o(-210, 100, -185, 150, 50, 100, CONTAINER_RED)
    .o(-210, 150, -185, 200, 50, 100, CONTAINER_GREEN)
    // What stands before the middle gap, so that nobody looks through it
    // across the quay.
    .b(-160, -40, -135, 40, 50, CONTAINER_BLUE)
    .b(-172, -52, -160, -40, 25, CRATE)
    // In the yard: crates to stand behind.
    .b(-250, -20, -238, -8, 24, CRATE)
    .b(-262, 96, -250, 108, 24, CRATE)
    .b(-262, -150, -250, -138, 24, CRATE)
    // The loading dock north of the middle, its stair at the west end,
    // a container and crates on it, a low wall along its south edge.
    .b(-130, 120, 0, 200, 25, CONCRETE)
    .stair(0, -130, 140, 180, 0, 5, CONCRETE)
    .o(-90, 165, -30, 190, 25, 75, CONTAINER_RED)
    .o(-110, 124, -98, 136, 25, 49, CRATE)
    .o(-24, 124, -12, 136, 25, 49, CRATE)
    .o(-70, 120, -40, 124, 25, 45, CONCRETE)
    // Before the dock: a crate to get up by, and bollards.
    .b(-64, 108, -52, 120, 14, CRATE)
    .b(-150, 96, -144, 102, 16, METAL)
    .b(-110, 96, -104, 102, 16, METAL)
    // The warehouse in the middle: the west wall with its door, a slit
    // over the gallery; the north wall with a door; the south wall with a
    // long opening to shoot through; the roof.
    .b(-100, 15, -96, 60, 92, BRICK)
    .b(-100, -24, -96, -15, 92, BRICK)
    .b(-100, -60, -96, -24, 70, BRICK)
    .o(-100, -60, -96, -24, 86, 92, BRICK)
    .o(-100, -15, -96, 15, 46, 92, BRICK)
    .b(-96, 56, -60, 60, 92, BRICK)
    .b(-35, 56, 0, 60, 92, BRICK)
    .o(-60, 56, -35, 60, 46, 92, BRICK)
    .b(-96, -60, -64, -56, 92, BRICK)
    .b(-64, -60, -20, -56, 22, BRICK)
    .o(-64, -60, -20, -56, 46, 92, BRICK)
    .b(-20, -60, 0, -56, 92, BRICK)
    .o(-102, -62, 0, 62, 92, 98, ROOF)
    // The gallery inside, its stair along the south wall, a rail, and
    // crates on the floor.
    .b(-96, -56, -60, -24, 50, WOOD)
    .stair(1, -60, -56, -40, 0, 10, WOOD)
    .o(-64, -40, -60, -24, 50, 68, WOOD)
    .b(-40, 6, -28, 18, 24, CRATE)
    .b(-28, 6, -16, 18, 14, CRATE)
    .b(-80, 30, -68, 42, 24, CRATE)
    // South of the middle: a container with a crate to climb it by, low
    // concrete to duck behind, a tank, more crates.
    .b(-140, -150, -80, -125, 50, CONTAINER_GREEN)
    .b(-152, -144, -140, -132, 25, CRATE)
    .b(-160, -96, -120, -90, 20, CONCRETE)
    .b(-70, -110, -64, -76, 20, CONCRETE)
    .b(-50, -176, -20, -146, 64, METAL)
    .b(-110, -190, -98, -178, 24, CRATE)
    .b(-98, -190, -86, -178, 14, CRATE)
    .b(-30, -112, -18, -100, 24, CRATE)
    .b(-12, -172, 0, -160, 15, CRATE)
    // Before the north gap: something to come out behind.
    .b(-176, 96, -164, 108, 24, CRATE)
    .b(-170, 150, -150, 156, 20, CONCRETE)
    .b(-176, -196, -164, -184, 24, CRATE)
    .b(-164, -196, -152, -184, 14, CRATE)
    // What is only seen: a third container on the row here and there,
    // what stands on the warehouse's roof, a pipe along its north wall,
    // and lamps by the fence. Nothing of it is in anybody's way.
    .o(-210, 40, -185, 100, 100, 150, CONTAINER_RED)
    .o(-210, -150, -185, -110, 100, 150, CONTAINER_BLUE)
    .o(-80, -40, -62, -22, 98, 110, METAL)
    .o(-44, 22, -30, 40, 98, 114, METAL)
    .o(-70, 6, -20, 12, 98, 104, CONCRETE)
    .o(-96, 60, -35, 63, 70, 74, METAL)
    .b(-279, 60, -275, 64, 100, METAL)
    .o(-279, 60, -262, 64, 96, 100, METAL)
    .b(-279, -64, -275, -60, 100, METAL)
    .o(-279, -64, -262, -60, 96, 100, METAL)
    .both();

const HARBOUR_INDEX: Index = index(HARBOUR.solids(), 280 * T, 200 * T);

const HARBOUR_SPOTS: [(i32, i32); 6] = [
    tp(-170, 140),
    tp(-60, 150),
    tp(-120, 0),
    tp(-45, 30),
    tp(-165, -140),
    tp(-40, -125),
];

/// The town, 52 by 44 metres. Each team begins in a court between two
/// houses, behind a garden wall with a gate, with an alley out to the
/// north and one to the south. In the middle is a square a metre over the
/// streets with stairs up to it and a fountain; north of it a house whose
/// flat roof, three metres up, is reached by a stair along its wall.
const TOWN: Both = Side::new()
    // The houses around it all, outside the floor.
    .b(-280, -240, -260, 240, 140, HOUSE_BRICK)
    .b(-280, 220, 0, 240, 140, HOUSE_PLASTER)
    .b(-280, -240, 0, -220, 140, HOUSE_PLASTER)
    // The two houses beside the court, and their roofs.
    .b(-230, 80, -170, 160, 130, HOUSE_PLASTER)
    .b(-230, -160, -170, -80, 120, HOUSE_BRICK)
    .o(-234, 76, -166, 164, 130, 136, ROOF)
    .o(-234, -164, -166, -76, 120, 126, ROOF)
    // The garden wall before the court, its gate at y -15..15, and an
    // arch over the gate.
    .b(-190, -80, -184, -15, 56, PLASTER)
    .b(-190, 15, -184, 80, 56, PLASTER)
    .o(-190, -15, -184, 15, 46, 56, PLASTER)
    // The house before the gate: nobody looks out of the court at the
    // square.
    .b(-155, -40, -120, 40, 110, HOUSE_BRICK)
    .o(-159, -44, -116, 44, 110, 116, ROOF)
    // The square in the middle: a metre up, stairs on its west and north
    // sides, a low wall on the south, the fountain and two stalls.
    .b(-80, -70, 0, 70, 20, PAVING)
    .stair(0, -80, -30, 30, 0, 4, PAVING)
    .stair(3, 70, -60, -20, 0, 4, PAVING)
    .o(-80, -70, -76, -30, 20, 38, SANDSTONE)
    .o(-80, 30, -76, 70, 20, 38, SANDSTONE)
    .o(-80, -70, 0, -66, 20, 38, SANDSTONE)
    .o(-20, -30, 0, 30, 20, 30, SANDSTONE)
    .o(-6, -6, 0, 6, 30, 70, SANDSTONE)
    .o(-62, 34, -38, 54, 20, 40, WOOD)
    .o(-64, 32, -36, 56, 64, 68, ROOF)
    .o(-64, 32, -61, 35, 20, 64, WOOD)
    .o(-39, 53, -36, 56, 20, 64, WOOD)
    // The house north of the square, three metres to its flat roof, a
    // wall about the roof's edge, and the stair along its south wall.
    .b(-130, 130, -20, 180, 59, HOUSE_PLASTER)
    .o(-130, 130, -20, 180, 59, 60, PAVING)
    .stair(0, -70, 115, 130, 0, 12, SANDSTONE)
    .b(-70, 115, -50, 130, 60, SANDSTONE)
    .o(-130, 176, -20, 180, 60, 80, PLASTER)
    .o(-130, 130, -126, 176, 60, 80, PLASTER)
    .o(-24, 130, -20, 176, 60, 80, PLASTER)
    .o(-130, 130, -74, 134, 60, 80, PLASTER)
    // North street: carts and crates, a lamp.
    .b(-150, 204, -126, 218, 22, WOOD)
    .b(-60, 206, -48, 218, 24, CRATE)
    .b(-48, 206, -36, 218, 14, CRATE)
    .b(-204, 214, -200, 218, 80, METAL)
    // South of the square: a house, a garden wall to jump, crates, a
    // well.
    .b(-140, -160, -70, -110, 110, HOUSE_BRICK)
    .o(-144, -164, -66, -106, 110, 116, ROOF)
    .b(-60, -150, -56, -96, 25, PLASTER)
    .b(-56, -100, -16, -96, 25, PLASTER)
    .b(-40, -140, -28, -128, 24, CRATE)
    .b(-120, -94, -108, -82, 24, CRATE)
    .b(-20, -196, 0, -176, 18, SANDSTONE)
    .b(-160, -200, -148, -188, 24, CRATE)
    // The alleys from the court: a crate in each to come out behind.
    .b(-252, 176, -240, 188, 24, CRATE)
    .b(-248, -190, -236, -178, 24, CRATE)
    .b(-166, 60, -160, 100, 20, PLASTER)
    // In the court: a bench and a cart.
    .b(-250, -8, -244, 8, 9, WOOD)
    .b(-214, 44, -196, 58, 20, WOOD)
    // Lamps.
    .b(-104, 86, -100, 90, 80, METAL)
    .b(-104, -90, -100, -86, 80, METAL)
    .b(-204, -218, -200, -214, 80, METAL)
    // What is only seen: chimneys on the roofs, and a balcony on each
    // of the houses beside the court, over the heads of those who pass.
    .o(-222, 96, -214, 106, 136, 158, BRICK)
    .o(-186, -150, -178, -140, 126, 148, BRICK)
    .o(-150, 20, -143, 28, 116, 136, BRICK)
    .o(-90, -150, -82, -142, 116, 138, BRICK)
    .o(-170, 100, -163, 140, 64, 68, PAVING)
    .o(-170, -140, -163, -100, 60, 64, PAVING)
    .both();

const TOWN_INDEX: Index = index(TOWN.solids(), 260 * T, 220 * T);

const TOWN_SPOTS: [(i32, i32); 6] = [
    tp(-165, 200),
    tp(-75, 200),
    tp(-110, 0),
    tp(-40, 0),
    tp(-190, -190),
    tp(-40, -180),
];

/// The ruins, 48 by 48 metres. Each team begins behind a broken wall
/// with three gaps. In the middle a temple stands on two tiers, the lower
/// to be jumped onto or walked up by a stair, the upper with columns and
/// an altar; to the north-west a tower's stump, two and a half metres up
/// by a stair along its side.
const RUINS: Both = Side::new()
    // The wall about it all, outside the floor.
    .b(-260, -260, -240, 260, 70, SANDSTONE)
    .b(-260, 240, 0, 260, 70, SANDSTONE)
    .b(-260, -260, 0, -240, 70, SANDSTONE)
    // The broken wall before the start, gaps at y -14..-10, -2..2 and
    // 10..14; it is higher in some places than in others, and nowhere
    // so low that a jump from a block in the yard sees over it.
    .b(-180, -240, -170, -140, 84, SANDSTONE)
    .b(-180, -100, -170, -20, 80, SANDSTONE)
    .b(-180, 20, -170, 100, 90, SANDSTONE)
    .b(-180, 140, -170, 240, 82, SANDSTONE)
    .o(-180, -20, -170, 20, 48, 80, SANDSTONE)
    // A fallen column and a block before the middle gap.
    .b(-150, -36, -128, 36, 46, SANDSTONE)
    .b(-150, 36, -138, 48, 20, SANDSTONE)
    // The temple's lower tier, three quarters of a metre up, its stair
    // on the west; the upper tier with its stair on the north, columns,
    // lintels and the altar.
    .b(-90, -90, 0, 90, 15, PAVING)
    .stair(0, -90, -20, 20, 0, 3, PAVING)
    .b(-50, -50, 0, 50, 30, PAVING)
    .stair(3, 50, -40, -10, 15, 3, PAVING)
    .o(-50, -50, -40, -40, 30, 110, SANDSTONE)
    .o(-50, 40, -40, 50, 30, 110, SANDSTONE)
    .o(-50, -5, -40, 5, 30, 110, SANDSTONE)
    .o(-50, -50, -40, 50, 110, 122, SANDSTONE)
    .o(-40, 40, 0, 50, 110, 122, SANDSTONE)
    .o(-40, -50, 0, -40, 110, 122, SANDSTONE)
    .o(-8, -12, 0, 12, 30, 50, SANDSTONE)
    // Broken walls on the lower tier, to duck behind.
    .o(-90, 50, -86, 90, 15, 37, SANDSTONE)
    .o(-90, -90, -50, -86, 15, 41, SANDSTONE)
    // The tower's stump to the north-west and the stair along its south
    // side; what is left of its walls on top.
    .b(-120, 140, -70, 190, 50, SANDSTONE)
    .stair(0, -70, 125, 140, 0, 10, SANDSTONE)
    .b(-70, 125, -55, 140, 50, SANDSTONE)
    .o(-120, 186, -70, 190, 50, 72, SANDSTONE)
    .o(-120, 140, -116, 186, 50, 68, SANDSTONE)
    .o(-74, 150, -70, 186, 50, 64, SANDSTONE)
    // North of the temple: a colonnade, and blocks.
    .b(-40, 150, -30, 160, 90, SANDSTONE)
    .b(-10, 150, 0, 160, 90, SANDSTONE)
    .o(-40, 150, 0, 160, 90, 100, SANDSTONE)
    .b(-128, 90, -124, 125, 56, SANDSTONE)
    .b(-156, 104, -144, 116, 24, SANDSTONE)
    .b(-30, 200, -18, 212, 20, SANDSTONE)
    // South of it: walls of a house without a roof, with a door and a
    // window; rubble; an obelisk.
    .b(-130, -190, -126, -95, 60, SANDSTONE)
    .b(-126, -124, -90, -120, 60, SANDSTONE)
    .b(-70, -124, -50, -120, 60, SANDSTONE)
    .b(-126, -190, -84, -186, 22, SANDSTONE)
    .o(-126, -190, -84, -186, 46, 60, SANDSTONE)
    .b(-84, -190, -50, -186, 60, SANDSTONE)
    .b(-54, -186, -50, -150, 30, SANDSTONE)
    .b(-100, -160, -88, -148, 20, CONCRETE)
    .b(-30, -150, -18, -138, 24, SANDSTONE)
    .b(-18, -150, -6, -138, 14, SANDSTONE)
    .b(-160, -130, -148, -118, 24, SANDSTONE)
    .b(-36, -226, -24, -214, 150, CONCRETE)
    // In the yard: blocks to stand behind.
    .b(-214, -70, -202, -58, 24, SANDSTONE)
    .b(-214, 58, -202, 70, 24, SANDSTONE)
    .b(-226, -6, -214, 6, 14, SANDSTONE)
    // Steps of a fallen stair to the south-west, and what is beyond the
    // gaps.
    .b(-160, -200, -148, -170, 12, SANDSTONE)
    .b(-150, 200, -120, 206, 20, SANDSTONE)
    // What is only seen: lintels over the outer gaps in the wall before
    // the start, and columns left standing by the outer wall.
    .o(-182, -142, -168, -98, 84, 94, SANDSTONE)
    .o(-182, 98, -168, 142, 90, 100, SANDSTONE)
    .b(-238, 150, -230, 158, 120, SANDSTONE)
    .b(-238, -158, -230, -150, 96, SANDSTONE)
    .b(-238, 96, -230, 104, 70, SANDSTONE)
    .both();

const RUINS_INDEX: Index = index(RUINS.solids(), 240 * T, 240 * T);

const RUINS_SPOTS: [(i32, i32); 6] = [
    tp(-158, 135),
    tp(-45, 200),
    tp(-110, 0),
    tp(-25, 0),
    tp(-150, -150),
    tp(-30, -170),
];

/// Every map, in the order matches go through them.
pub const MAPS: [Map; 3] = [
    Map {
        name: "Hamnen",
        hx: 280 * T,
        hy: 200 * T,
        solids: HARBOUR.solids(),
        index: &HARBOUR_INDEX,
        spawns: [
            tp(-245, -80),
            tp(-245, -40),
            tp(-262, 0),
            tp(-245, 40),
            tp(-245, 80),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-280 * T, -200 * T, -185 * T, 200 * T),
        spots: &HARBOUR_SPOTS,
        zones: [tp(140, 75), tp(135, -80)],
        theme: 0,
    },
    Map {
        name: "Kvarteret",
        hx: 260 * T,
        hy: 220 * T,
        solids: TOWN.solids(),
        index: &TOWN_INDEX,
        spawns: [
            tp(-225, -50),
            tp(-225, -25),
            tp(-235, 0),
            tp(-225, 25),
            tp(-225, 50),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-260 * T, -80 * T, -184 * T, 80 * T),
        spots: &TOWN_SPOTS,
        zones: [tp(120, 75), tp(130, -80)],
        theme: 1,
    },
    Map {
        name: "Ruinen",
        hx: 240 * T,
        hy: 240 * T,
        solids: RUINS.solids(),
        index: &RUINS_INDEX,
        spawns: [
            tp(-215, -90),
            tp(-225, -40),
            tp(-205, 0),
            tp(-225, 40),
            tp(-215, 90),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-240 * T, -240 * T, -170 * T, 240 * T),
        spots: &RUINS_SPOTS,
        zones: [tp(82, 132), tp(108, -106)],
        theme: 2,
    },
];

/// Map `k`, wrapping.
pub fn get(k: u8) -> &'static Map {
    &MAPS[usize::from(k) % MAPS.len()]
}
