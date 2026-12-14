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

use crate::byn::{Cache, Spot};
use crate::geo::{Ground, Index, Solid, M};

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
    /// The floors of buildings one goes into: boards on beams.
    pub const FLOOR: u8 = 14;
    /// The branches of a tree, a bale of hay, rock.
    pub const LEAVES: u8 = 15;
    pub const HAY: u8 = 16;
    pub const ROCK: u8 = 17;
    /// The steps of a ramp, rising towards +x, −x, +y and −y: each
    /// [`RAMP_RISE`] higher than the one before it, which a figure walks
    /// up as it walks up a stair, and which the page draws as the slope
    /// they make, and draws a figure on.
    pub const RAMP_PX: u8 = 18;
    pub const RAMP_NX: u8 = 19;
    pub const RAMP_PY: u8 = 20;
    pub const RAMP_NY: u8 = 21;
    pub const LOOKS: usize = 22;

    /// How much higher a step of a ramp is than the one before it, and
    /// how deep it is: a stair's step, a quarter of a metre up and half a
    /// metre along. (Steps of a tenth made a ramp of two and a half
    /// metres twenty-five things to walk up and to look among, and cost
    /// the page a fifth of a frame more where figures walk them.)
    pub const RAMP_RISE: i32 = crate::geo::M / 4;
    pub const RAMP_TREAD: i32 = crate::geo::M / 2;

    /// The way a ramp of `look` rises (0 towards +x, 1 −x, 2 +y, 3 −y),
    /// or none for what is no ramp.
    pub const fn ramp(look: u8) -> Option<u8> {
        match look {
            RAMP_PX..=RAMP_NY => Some(look - RAMP_PX),
            _ => None,
        }
    }

    /// The look of a solid turned half a turn: a ramp rises the other way.
    pub const fn turned(look: u8) -> u8 {
        match ramp(look) {
            Some(way) => RAMP_PX + (way ^ 1),
            None => look,
        }
    }

    /// What a shot loses going through a solid of `look`: a part for
    /// going in at all, and a part for each metre of it, in the units of
    /// a weapon's `pierce`; `None` for what no shot goes through. So a
    /// thin wall lets a strong shot through and a thick one does not, nor
    /// a wall shot along its length. A container is hollow, and its two
    /// sides are most of it. Concrete, paving and the roofs stop every
    /// shot, and so do the houses, which are whole blocks.
    pub const fn resist(look: u8) -> Option<(u16, u16)> {
        match look {
            CRATE => Some((100, 400)),
            WOOD => Some((60, 600)),
            CONTAINER_BLUE | CONTAINER_RED | CONTAINER_GREEN => Some((350, 50)),
            PLASTER => Some((200, 2_000)),
            BRICK => Some((150, 1_500)),
            SANDSTONE => Some((150, 2_000)),
            METAL => Some((300, 2_500)),
            HOUSE_PLASTER | HOUSE_BRICK => Some((200, 4_000)),
            LEAVES => Some((20, 100)),
            HAY => Some((80, 800)),
            _ => None,
        }
    }
}

/// A thing on a map that the page draws as a shape of its own, over the
/// solids it is made of in the rules, which it does not draw: `solids`
/// of them from the `first`th of the map's. It stands where they do,
/// along x or along y, and a car is painted as `tint`, a look (Arena 18).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prop {
    pub kind: u8,
    pub first: u16,
    pub solids: u8,
    pub along_x: bool,
    pub tint: u8,
}

/// The kinds of [`Prop`].
pub mod prop {
    pub const TREE: u8 = 0;
    pub const CAR: u8 = 1;
    pub const BUS: u8 = 2;
    pub const VAN: u8 = 3;
    pub const PLANTER: u8 = 4;
    pub const HEDGE: u8 = 5;
    pub const KINDS: usize = 6;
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
    /// Its fine index ([`crate::geo::FINE`]): only where the rules are
    /// built with it, as the room's are (the feature `fine`).
    #[cfg(feature = "fine")]
    pub fine: &'static Index,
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
    /// The floor, sky and light the page draws: 0 harbour, 1 town, 2
    /// ruins, each by day; 3 the harbour at evening, 4 the town on a grey
    /// day, 5 the ruins at dusk.
    pub theme: u8,
    /// The games played on it: bit [`crate::mode`] of each.
    pub games: u8,
    /// For the game where the last one standing wins: where the figures
    /// wake, one each, and where weapons lie when it begins. Empty on the
    /// other maps. (The ways across it, for the bots, are kept apart,
    /// `crate::ways::of`: a page has no use for them.)
    pub wake: &'static [Spot],
    pub loot: &'static [Cache],
    /// What the page draws as a shape of its own over the solids it is
    /// made of (a tree, a car), in place of their boxes (Arena 18).
    pub props: &'static [Prop],
    /// Where a bike stands when the game where the last one standing
    /// wins begins (Arena 19): over `(x, y)` on what is under `z`, which
    /// way it stands, 256 to the turn. Lying, a bike's `spare` is its
    /// paint, and a figure that rides it has that in its hand
    /// (`weapons::BIKE_HAND`).
    pub bikes: &'static [(i32, i32, i32, u8)],
}

impl Map {
    /// Whether `game` is played on this map.
    pub const fn plays(&self, game: u8) -> bool {
        game < 8 && self.games & (1 << game) != 0
    }

    /// The ground of the map. Where everyone is on their own, nobody
    /// begins in a yard that is guarded.
    pub fn ground(&self) -> Ground<'static> {
        Ground {
            solids: self.solids,
            hx: self.hx,
            hy: self.hy,
            index: Some(self.index),
            #[cfg(feature = "fine")]
            fine: Some(self.fine),
            #[cfg(not(feature = "fine"))]
            fine: None,
            yard: (!self.plays(crate::mode::LAST)).then_some(self.buy),
            extra: &[],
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
const MOST: usize = 240;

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
    /// Its solids, in an array of just as many: what a map keeps. (The
    /// whole `Both`, room for twice [`MOST`], is only worked out with.)
    const fn exact<const N: usize>(&self) -> [Solid; N] {
        assert!(N == self.n, "as many as there are");
        let mut out = [Solid::EMPTY; N];
        let mut i = 0;
        while i < N {
            out[i] = self.s[i];
            i += 1;
        }
        out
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

    /// A ramp from the height `from` up by `rise` (twentieths, whole
    /// steps of [`look::RAMP_RISE`]), rising along `way` as [`Side::stair`]
    /// does and ending at the edge `top`, from `a0` to `a1` across: a
    /// stair's steps, standing on the floor, each half a step lower than
    /// a stair's. So the highest is half a step under where the ramp ends
    /// and the lowest half a step over where it begins, and the slope the
    /// page draws through the middles of their tops meets both.
    #[allow(clippy::too_many_arguments)]
    const fn ramp(mut self, way: u8, top: i32, a0: i32, a1: i32, from: i32, rise: i32) -> Side {
        assert!(
            RAMP_RISE == RISER * Z && RAMP_TREAD == TREAD * T && rise > 0 && rise % RISER == 0,
            "a ramp rises by whole steps"
        );
        let look = RAMP_PX + way;
        let mut k = 0;
        while k < rise / RISER {
            // Step `k` from the top: the highest first.
            let h = (from + rise - RISER * k) * Z - RAMP_RISE / 2;
            let (near, far) = (TREAD * k, TREAD * (k + 1));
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
    .b(-170, -52, -158, -40, 25, CRATE)
    // In the yard: crates to stand behind.
    .b(-250, -20, -238, -8, 24, CRATE)
    .b(-262, 96, -250, 108, 24, CRATE)
    .b(-262, -150, -250, -138, 24, CRATE)
    // The loading dock north of the middle, its stair at the west end,
    // a container and crates on it, a low wall along its south edge.
    .b(-130, 120, 0, 200, 25, CONCRETE)
    .stair(0, -130, 140, 180, 0, 5, CONCRETE)
    .o(-90, 175, -30, 200, 25, 75, CONTAINER_RED)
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
    .b(-80, 28, -68, 40, 24, CRATE)
    // South of the middle: a container with a crate to climb it by, low
    // concrete to duck behind, a tank, more crates.
    .b(-140, -150, -80, -125, 50, CONTAINER_GREEN)
    .b(-152, -144, -140, -132, 25, CRATE)
    .b(-160, -96, -120, -90, 20, CONCRETE)
    .b(-70, -110, -64, -76, 20, CONCRETE)
    .b(-50, -176, -20, -146, 64, METAL)
    .b(-110, -200, -98, -188, 24, CRATE)
    .b(-98, -200, -86, -188, 14, CRATE)
    .b(-30, -112, -18, -100, 24, CRATE)
    .b(-20, -172, -8, -160, 15, CRATE)
    // Before the north gap: something to come out behind.
    .b(-185, 96, -173, 108, 24, CRATE)
    .b(-170, 150, -150, 156, 20, CONCRETE)
    .b(-185, -200, -173, -188, 24, CRATE)
    .b(-173, -200, -161, -188, 14, CRATE)
    // What is only seen: a third container on the row here and there,
    // what stands on the warehouse's roof, a pipe along its north wall,
    // and lamps by the fence. Nothing of it is in anybody's way.
    .o(-210, 40, -185, 100, 100, 150, CONTAINER_RED)
    .o(-210, -150, -185, -110, 100, 150, CONTAINER_BLUE)
    .o(-80, -40, -62, -22, 98, 110, METAL)
    .o(-44, 22, -30, 40, 98, 114, METAL)
    .o(-70, 6, -20, 12, 98, 104, CONCRETE)
    .o(-96, 60, -35, 63, 70, 74, METAL)
    .b(-280, 60, -276, 64, 100, METAL)
    .o(-280, 60, -268, 64, 96, 100, METAL)
    .b(-280, -64, -276, -60, 100, METAL)
    .o(-280, -64, -268, -60, 96, 100, METAL)
    .both();

const HARBOUR_SOLIDS: [Solid; HARBOUR.n] = HARBOUR.exact();
crate::index_of!(HARBOUR_INDEX, &HARBOUR_SOLIDS, 280 * T, 200 * T);
#[cfg(feature = "fine")]
crate::fine_of!(HARBOUR_FINE, &HARBOUR_SOLIDS, 280 * T, 200 * T);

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
    .o(-59, 34, -35, 54, 20, 40, WOOD)
    .o(-61, 32, -33, 56, 64, 68, ROOF)
    .o(-61, 32, -58, 35, 20, 64, WOOD)
    .o(-36, 53, -33, 56, 20, 64, WOOD)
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
    .b(-150, 206, -126, 220, 22, WOOD)
    .b(-60, 208, -48, 220, 24, CRATE)
    .b(-48, 208, -36, 220, 14, CRATE)
    .b(-204, 216, -200, 220, 80, METAL)
    // South of the square: a house, a garden wall to jump, crates, a
    // well.
    .b(-140, -160, -70, -110, 110, HOUSE_BRICK)
    .o(-144, -164, -66, -106, 110, 116, ROOF)
    .b(-55, -150, -51, -96, 25, PLASTER)
    .b(-51, -100, -16, -96, 25, PLASTER)
    .b(-40, -140, -28, -128, 24, CRATE)
    .b(-131, -94, -119, -82, 24, CRATE)
    .b(-20, -196, 0, -176, 18, SANDSTONE)
    .b(-160, -200, -148, -188, 24, CRATE)
    // The alleys from the court: a crate in each to come out behind.
    .b(-260, 176, -248, 188, 24, CRATE)
    .b(-260, -190, -248, -178, 24, CRATE)
    .b(-155, 60, -149, 100, 20, PLASTER)
    // In the court: a bench and a cart.
    .b(-260, -8, -254, 8, 9, WOOD)
    .b(-208, 44, -190, 58, 20, WOOD)
    // Lamps.
    .b(-104, 86, -100, 90, 80, METAL)
    .b(-104, -90, -100, -86, 80, METAL)
    .b(-204, -220, -200, -216, 80, METAL)
    // What is only seen: chimneys on the roofs, and a balcony on each
    // of the houses beside the court, over the heads of those who pass.
    .o(-222, 96, -214, 106, 136, 158, BRICK)
    .o(-186, -150, -178, -140, 126, 148, BRICK)
    .o(-150, 20, -143, 28, 116, 136, BRICK)
    .o(-90, -150, -82, -142, 116, 138, BRICK)
    .o(-170, 100, -163, 140, 64, 68, PAVING)
    .o(-170, -140, -163, -100, 60, 64, PAVING)
    .both();

const TOWN_SOLIDS: [Solid; TOWN.n] = TOWN.exact();
crate::index_of!(TOWN_INDEX, &TOWN_SOLIDS, 260 * T, 220 * T);
#[cfg(feature = "fine")]
crate::fine_of!(TOWN_FINE, &TOWN_SOLIDS, 260 * T, 220 * T);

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
    .b(-128, 75, -124, 110, 56, SANDSTONE)
    .b(-155, 104, -143, 116, 24, SANDSTONE)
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
    .b(-30, -135, -18, -123, 24, SANDSTONE)
    .b(-18, -135, -6, -123, 14, SANDSTONE)
    .b(-155, -126, -145, -114, 24, SANDSTONE)
    .b(-36, -225, -24, -213, 150, CONCRETE)
    // In the yard: blocks to stand behind.
    .b(-214, -70, -202, -58, 24, SANDSTONE)
    .b(-214, 58, -202, 70, 24, SANDSTONE)
    .b(-225, -6, -213, 6, 14, SANDSTONE)
    // Steps of a fallen stair to the south-west, and what is beyond the
    // gaps.
    .b(-170, -200, -158, -170, 12, SANDSTONE)
    .b(-150, 205, -120, 211, 20, SANDSTONE)
    // What is only seen: lintels over the outer gaps in the wall before
    // the start, and columns left standing by the outer wall.
    .o(-182, -142, -168, -98, 80, 94, SANDSTONE)
    .o(-182, 98, -168, 142, 82, 100, SANDSTONE)
    .b(-240, 150, -232, 158, 120, SANDSTONE)
    .b(-240, -158, -232, -150, 96, SANDSTONE)
    .b(-240, 96, -232, 104, 70, SANDSTONE)
    .both();

const RUINS_SOLIDS: [Solid; RUINS.n] = RUINS.exact();
crate::index_of!(RUINS_INDEX, &RUINS_SOLIDS, 240 * T, 240 * T);
#[cfg(feature = "fine")]
crate::fine_of!(RUINS_FINE, &RUINS_SOLIDS, 240 * T, 240 * T);

const RUINS_SPOTS: [(i32, i32); 6] = [
    tp(-158, 135),
    tp(-45, 200),
    tp(-110, 0),
    tp(-25, 0),
    tp(-150, -150),
    tp(-30, -170),
];

/// The yard, 64 by 56 metres, of the zone game: zone A is in a hall of
/// brick under a roof, zone B in a yard walled in concrete, both at the
/// far end of a lane from where the attackers begin, and the middle way
/// between them goes round an office in the middle. Each zone has a door
/// from the middle, one from its lane and one from where the defenders
/// begin; the halls and yards at the attackers' end are the same,
/// turned. Bit by bit, from the attackers' end.
const DEPOT: Both = Side::new()
    // The fence about it all, outside the floor.
    .b(-340, -300, -320, 300, 80, CONCRETE)
    .b(-340, 280, 0, 300, 80, CONCRETE)
    .b(-340, -300, 0, -280, 80, CONCRETE)
    // The hall (zone A, turned): brick walls with a door in each but
    // the back, a roof over it all.
    .b(-224, -280, -220, -200, 92, BRICK)
    .b(-224, -176, -220, -104, 92, BRICK)
    .o(-224, -200, -220, -176, 46, 92, BRICK)
    .b(-80, -280, -76, -250, 92, BRICK)
    .b(-80, -226, -76, -104, 92, BRICK)
    .o(-80, -250, -76, -226, 46, 92, BRICK)
    .b(-224, -104, -130, -100, 92, BRICK)
    .b(-106, -104, -76, -100, 92, BRICK)
    .o(-130, -104, -106, -100, 46, 92, BRICK)
    .o(-226, -280, -74, -98, 92, 98, ROOF)
    // In the hall: shelves along the back, crates stacked about the
    // middle, a container, a forklift.
    .b(-220, -280, -156, -270, 60, METAL)
    .b(-186, -206, -174, -194, 24, CRATE)
    .o(-186, -206, -174, -194, 24, 48, CRATE)
    .b(-174, -206, -162, -194, 24, CRATE)
    .b(-134, -182, -122, -170, 24, CRATE)
    .b(-146, -150, -134, -138, 14, CRATE)
    .b(-118, -244, -102, -222, 22, METAL)
    .b(-205, -170, -180, -120, 50, CONTAINER_GREEN)
    .b(-110, -136, -98, -124, 24, CRATE)
    // The yard (zone B, turned): concrete walls three metres high with
    // a gate in each but the back.
    .b(-224, 104, -220, 150, 60, CONCRETE)
    .b(-224, 174, -220, 280, 60, CONCRETE)
    .b(-80, 104, -76, 210, 60, CONCRETE)
    .b(-80, 234, -76, 280, 60, CONCRETE)
    .b(-224, 100, -186, 104, 60, CONCRETE)
    .b(-162, 100, -76, 104, 60, CONCRETE)
    // In the yard: containers two high along the back, crates, a low
    // wall.
    .b(-220, 254, -160, 280, 50, CONTAINER_RED)
    .o(-220, 254, -160, 280, 50, 100, CONTAINER_BLUE)
    .b(-178, 150, -166, 162, 24, CRATE)
    .b(-132, 198, -120, 210, 24, CRATE)
    .o(-132, 198, -120, 210, 24, 48, CRATE)
    .b(-120, 198, -108, 210, 14, CRATE)
    .b(-204, 186, -198, 222, 20, CONCRETE)
    .b(-121, 130, -95, 140, 22, WOOD)
    // Before the start: two containers across the middle way, so that
    // nobody looks down it from where the team begins.
    .b(-212, -40, -187, 20, 50, CONTAINER_RED)
    .b(-212, 20, -187, 100, 50, CONTAINER_BLUE)
    // Where the team begins: crates, and a container at each corner.
    .b(-300, 120, -276, 180, 50, CONTAINER_GREEN)
    .b(-300, -180, -276, -120, 50, CONTAINER_BLUE)
    .b(-262, 230, -250, 242, 24, CRATE)
    .b(-262, -242, -250, -230, 24, CRATE)
    .b(-244, -12, -232, 0, 24, CRATE)
    // The office in the middle, round which the middle way goes.
    .b(-40, -10, 0, 100, 70, BRICK)
    .o(-42, -12, 0, 102, 70, 74, ROOF)
    // In the middle way: crates, low concrete, a forklift.
    .b(-150, 54, -138, 66, 24, CRATE)
    .b(-138, 54, -126, 66, 14, CRATE)
    .b(-160, -76, -120, -70, 20, CONCRETE)
    .b(-96, -36, -84, -24, 24, CRATE)
    .b(-74, 40, -58, 62, 22, METAL)
    // Between the halls and the yards, at either end of the middle: a
    // container to come out behind, crates.
    .b(-52, 150, -27, 230, 50, CONTAINER_GREEN)
    .b(-60, -236, -35, -166, 50, CONTAINER_RED)
    .b(-22, -132, -10, -120, 24, CRATE)
    .b(-61, 252, -49, 264, 24, CRATE)
    .b(-12, 176, 0, 188, 14, CRATE)
    // Lamps, and what is only seen: a pipe along the hall, vents on its
    // roof.
    .b(-80, 96, -76, 100, 80, METAL)
    .b(-300, 96, -296, 100, 90, METAL)
    .o(-220, -108, -80, -104, 70, 74, METAL)
    .o(-180, -240, -162, -222, 98, 110, METAL)
    .o(-120, -180, -106, -166, 98, 112, METAL)
    .both();

const DEPOT_SOLIDS: [Solid; DEPOT.n] = DEPOT.exact();
crate::index_of!(DEPOT_INDEX, &DEPOT_SOLIDS, 320 * T, 280 * T);
#[cfg(feature = "fine")]
crate::fine_of!(DEPOT_FINE, &DEPOT_SOLIDS, 320 * T, 280 * T);

const DEPOT_SPOTS: [(i32, i32); 6] = [
    tp(-270, 210),
    tp(-150, 150),
    tp(-110, -50),
    tp(-60, 120),
    tp(-150, -130),
    tp(-15, -205),
];

/// The goods yard, 56 by 44 metres: two trains of wagons on two tracks
/// run north and south between the teams, with gaps between the wagons
/// to go through, and in the middle a signal box three metres up by a
/// stair. Each team begins behind a goods shed.
const FREIGHT: Both = Side::new()
    // The wall about it all, outside the floor.
    .b(-320, -240, -300, 240, 70, BRICK)
    .b(-300, 220, 0, 240, 70, BRICK)
    .b(-300, -240, 0, -220, 70, BRICK)
    // The goods shed before the start, its roof; a loading ramp.
    .b(-220, -60, -190, 60, 100, HOUSE_BRICK)
    .o(-224, -64, -186, 64, 100, 106, ROOF)
    .b(-190, -40, -180, 40, 20, PAVING)
    // The first track: three wagons, containers on flat cars, with a gap
    // at y -9.5..-8 and one at the north end.
    .b(-150, -220, -125, -95, 12, METAL)
    .o(-150, -220, -125, -100, 12, 62, CONTAINER_RED)
    .b(-150, -80, -125, 56, 12, METAL)
    .o(-150, -75, -125, 55, 12, 62, CONTAINER_BLUE)
    .b(-150, 56, -125, 190, 12, METAL)
    .o(-150, 55, -125, 185, 12, 62, CONTAINER_GREEN)
    // The second track: two wagons of containers and a covered one,
    // gaps at y -6..-4.5 and 8.5..10.
    .b(-60, -200, -35, -60, 12, METAL)
    .o(-60, -195, -35, -65, 12, 62, CONTAINER_GREEN)
    .b(-60, -45, -35, 85, 12, METAL)
    .o(-60, -40, -35, 80, 12, 62, CONTAINER_RED)
    .b(-60, 100, -35, 220, 12, METAL)
    .o(-60, 105, -35, 220, 12, 66, WOOD)
    .o(-61, 104, -34, 220, 66, 70, ROOF)
    // Between the tracks: a container set down across the way, stacks
    // of crates, a buffer stop, bins.
    .b(-110, -150, -85, -95, 50, CONTAINER_BLUE)
    .b(-110, -30, -98, -18, 24, CRATE)
    .o(-110, -30, -98, -18, 24, 48, CRATE)
    .b(-98, -30, -86, -18, 14, CRATE)
    .b(-100, 110, -76, 122, 24, CRATE)
    .o(-100, 110, -88, 122, 24, 48, CRATE)
    .b(-91, -200, -75, -180, 20, METAL)
    .b(-120, 205, -105, 220, 30, METAL)
    .b(-110, 38, -98, 50, 24, CRATE)
    // The signal box in the middle, against the second track, its stair
    // from the south, a rail on its north edge.
    .b(-35, -140, -5, -100, 60, BRICK)
    .stair(2, -140, -35, -20, 0, 12, CONCRETE)
    .o(-35, -104, -5, -100, 60, 70, METAL)
    .o(-35, -140, -32, -104, 60, 70, METAL)
    // Before the shed and by the outer tracks: crates, a container.
    .b(-260, 120, -235, 180, 50, CONTAINER_RED)
    .b(-260, -180, -235, -120, 50, CONTAINER_BLUE)
    .b(-210, 150, -198, 162, 24, CRATE)
    .b(-210, -162, -198, -150, 24, CRATE)
    .b(-110, -220, -98, -208, 24, CRATE)
    .b(-20, 30, -8, 42, 24, CRATE)
    .o(-20, 30, -8, 42, 24, 48, CRATE)
    .b(-8, 30, 0, 42, 14, CRATE)
    .b(-35, 70, -23, 105, 40, METAL)
    .b(-20, 160, -8, 172, 24, CRATE)
    // In the middle, sleepers stacked two metres high: the gaps in the
    // second track, here and turned, do not look into each other.
    .b(-15, -10, 0, 10, 40, WOOD)
    .b(-110, 160, -98, 172, 24, CRATE)
    .b(-180, -10, -168, 2, 24, CRATE)
    // Lamps, and what is only seen: a gantry over the tracks, a mast
    // at each end.
    .b(-180, 200, -176, 204, 100, METAL)
    .b(-80, -220, -76, -216, 100, METAL)
    .b(-160, 216, -156, 220, 100, METAL)
    .b(-20, 216, -16, 220, 100, METAL)
    .o(-160, 216, -16, 220, 100, 104, METAL)
    .both();

const FREIGHT_SOLIDS: [Solid; FREIGHT.n] = FREIGHT.exact();
crate::index_of!(FREIGHT_INDEX, &FREIGHT_SOLIDS, 300 * T, 220 * T);
#[cfg(feature = "fine")]
crate::fine_of!(FREIGHT_FINE, &FREIGHT_SOLIDS, 300 * T, 220 * T);

const FREIGHT_SPOTS: [(i32, i32); 6] = [
    tp(-230, 100),
    tp(-90, 60),
    tp(-74, -120),
    tp(-15, -60),
    tp(-220, -200),
    tp(-15, 200),
];

/// The castle, 60 by 60 metres, of the zone game: zone A is in the
/// keep's court in the middle of the defenders' end, behind a gate from
/// the middle, a breach in its wall to jump and a postern to the south;
/// zone B in a chapel at the south corner, with a door from the middle,
/// one from the south and one from where the defenders begin. The keep
/// and the chapel at the attackers' end are the same, turned. Bit by
/// bit, from the attackers' end.
const CASTLE: Both = Side::new()
    // The wall about it all, outside the floor.
    .b(-320, -320, -300, 320, 70, SANDSTONE)
    .b(-320, 300, 0, 320, 70, SANDSTONE)
    .b(-320, -320, 0, -300, 70, SANDSTONE)
    // The keep (zone A, turned): four metres of wall, a gate west and
    // east, a postern north, a breach a metre high in the south wall.
    .b(-236, -76, -230, 30, 80, SANDSTONE)
    .b(-236, 54, -230, 76, 80, SANDSTONE)
    .o(-236, 30, -230, 54, 50, 80, SANDSTONE)
    .b(-126, -76, -120, -54, 80, SANDSTONE)
    .b(-126, -30, -120, 76, 80, SANDSTONE)
    .o(-126, -54, -120, -30, 50, 80, SANDSTONE)
    .b(-230, 70, -190, 76, 80, SANDSTONE)
    .b(-170, 70, -126, 76, 80, SANDSTONE)
    .o(-190, 70, -170, 76, 46, 80, SANDSTONE)
    .b(-230, -76, -202, -70, 80, SANDSTONE)
    .b(-202, -76, -186, -70, 20, SANDSTONE)
    .b(-186, -76, -126, -70, 80, SANDSTONE)
    // In the court: a well, blocks, a fallen column.
    .b(-204, -28, -190, -14, 18, SANDSTONE)
    .b(-230, -70, -216, -56, 24, SANDSTONE)
    .b(-153, 38, -141, 50, 24, SANDSTONE)
    .b(-161, -52, -141, -22, 16, SANDSTONE)
    .b(-215, 40, -203, 52, 14, SANDSTONE)
    // The chapel (zone B, turned): walls and a roof over its east end,
    // a door west, south and east.
    .b(-226, 156, -220, 200, 90, SANDSTONE)
    .b(-226, 224, -220, 300, 90, SANDSTONE)
    .o(-226, 200, -220, 224, 50, 90, SANDSTONE)
    .b(-106, 156, -100, 240, 90, SANDSTONE)
    .b(-106, 264, -100, 300, 90, SANDSTONE)
    .o(-106, 240, -100, 264, 50, 90, SANDSTONE)
    .b(-220, 150, -170, 156, 90, SANDSTONE)
    .b(-146, 150, -100, 156, 90, SANDSTONE)
    .o(-170, 150, -146, 156, 50, 90, SANDSTONE)
    .o(-150, 150, -98, 300, 90, 96, ROOF)
    // In the chapel: benches, the altar, two columns.
    .b(-205, 176, -195, 214, 10, WOOD)
    .b(-205, 236, -195, 274, 10, WOOD)
    .b(-185, 176, -175, 214, 10, WOOD)
    .b(-185, 236, -175, 274, 10, WOOD)
    .b(-120, 214, -106, 236, 22, SANDSTONE)
    .b(-150, 190, -144, 196, 90, SANDSTONE)
    .b(-150, 254, -144, 260, 90, SANDSTONE)
    // Where the team begins and the ways out of it: walls in turn north
    // and south of the keep, so that nobody looks down them from the
    // start; the first stands against the keep's corner.
    .b(-242, 76, -236, 120, 80, SANDSTONE)
    .b(-214, 104, -208, 150, 80, SANDSTONE)
    .b(-242, -120, -236, -76, 80, SANDSTONE)
    .b(-214, -150, -208, -104, 80, SANDSTONE)
    .b(-285, -112, -273, -100, 24, SANDSTONE)
    .b(-285, 100, -273, 112, 24, SANDSTONE)
    // South of the keep: a tower's stump two and a half metres up by a
    // stair, broken walls.
    .b(-100, -250, -50, -200, 50, SANDSTONE)
    .stair(0, -100, -240, -210, 0, 10, SANDSTONE)
    .o(-100, -204, -50, -200, 50, 66, SANDSTONE)
    .o(-54, -250, -50, -204, 50, 62, SANDSTONE)
    .b(-200, -200, -160, -194, 40, SANDSTONE)
    .b(-170, -280, -164, -230, 60, SANDSTONE)
    .b(-240, -250, -228, -238, 24, SANDSTONE)
    // The middle: a terrace three quarters of a metre up, stairs east
    // and west, an obelisk; blocks about it.
    .b(-60, -60, 0, 60, 15, PAVING)
    .stair(0, -60, -20, 20, 0, 3, PAVING)
    .o(-12, -12, 0, 12, 15, 120, SANDSTONE)
    .o(-60, 40, -40, 60, 15, 45, SANDSTONE)
    .b(-96, -96, -84, -84, 24, SANDSTONE)
    .b(-90, 96, -60, 102, 50, SANDSTONE)
    .b(-40, 120, -28, 132, 24, SANDSTONE)
    .b(-40, -150, -10, -144, 50, SANDSTONE)
    .b(-100, -40, -88, -28, 24, SANDSTONE)
    .b(-98, 22, -86, 34, 14, SANDSTONE)
    // By the chapel's east door: what is left of a colonnade, and of an
    // arch fallen across the way.
    .b(-80, 196, -72, 204, 80, SANDSTONE)
    .b(-80, 226, -72, 234, 80, SANDSTONE)
    .b(-56, 262, -20, 268, 36, SANDSTONE)
    .b(-46, 176, -34, 188, 24, SANDSTONE)
    // What is only seen: columns left standing by the outer wall, a
    // lintel over the keep's west gate.
    .b(-300, 200, -292, 208, 120, SANDSTONE)
    .b(-300, -208, -292, -200, 96, SANDSTONE)
    .o(-238, 26, -228, 58, 80, 90, SANDSTONE)
    .both();

const CASTLE_SOLIDS: [Solid; CASTLE.n] = CASTLE.exact();
crate::index_of!(CASTLE_INDEX, &CASTLE_SOLIDS, 300 * T, 300 * T);
#[cfg(feature = "fine")]
crate::fine_of!(CASTLE_FINE, &CASTLE_SOLIDS, 300 * T, 300 * T);

const CASTLE_SPOTS: [(i32, i32); 6] = [
    tp(-176, 40),
    tp(-160, 225),
    tp(-170, 110),
    tp(-30, 220),
    tp(-150, -150),
    tp(-40, -100),
];

/// The canal, 80 by 60 metres, twice the floor of the first maps: a
/// drained canal runs north and south between the teams, twelve metres
/// wide, and the town on either side stands two and a half metres over
/// its bed. Two bridges and the walk on a lock gate in the middle cross
/// it up there; down to it a stair comes along each quay's wall and a
/// slipway (a ramp) cut into each quay, barges lie on the bed, and a
/// culvert comes out of each quay. Each team begins in a goods yard down at the bed's height, with
/// a ramp up into the town, a stair up to the street north of it, and a
/// lane south of it into the culvert: a tunnel under the town to a court
/// open to the sky, with a stair up each side of it, and on under the
/// quay to the canal. Bit by bit, from the first team's end.
const CANAL: Both = Side::new()
    // The wall about it all, outside the floor, as high as the houses.
    .b(-420, -320, -400, 320, 110, BRICK)
    .b(-420, 300, 0, 320, 110, BRICK)
    .b(-420, -320, 0, -300, 110, BRICK)
    // The town and the quay, two and a half metres up: walls of dressed
    // stone under a paved top, wherever the yard, the lane, the culvert,
    // the court and the canal are not.
    .b(-400, 120, -300, 300, 48, SANDSTONE)
    .o(-400, 120, -300, 300, 48, 50, PAVING)
    .b(-400, -300, -340, -120, 48, SANDSTONE)
    .o(-400, -300, -340, -120, 48, 50, PAVING)
    .b(-340, -300, -300, -230, 48, SANDSTONE)
    .o(-340, -300, -300, -230, 48, 50, PAVING)
    .b(-300, -190, -230, 300, 48, SANDSTONE)
    .o(-300, -190, -230, 300, 48, 50, PAVING)
    .b(-300, -300, -230, -230, 48, SANDSTONE)
    .o(-300, -300, -230, -230, 48, 50, PAVING)
    .b(-230, -150, -150, 300, 48, SANDSTONE)
    .o(-230, -150, -150, 300, 48, 50, PAVING)
    .b(-230, -300, -150, -270, 48, SANDSTONE)
    .o(-230, -300, -150, -270, 48, 50, PAVING)
    .b(-150, -190, -110, 300, 48, SANDSTONE)
    .o(-150, -190, -110, 300, 48, 50, PAVING)
    .b(-110, -86, -60, 300, 48, SANDSTONE)
    .o(-110, -86, -60, 300, 48, 50, PAVING)
    .b(-110, -190, -60, -110, 48, SANDSTONE)
    .o(-110, -190, -60, -110, 48, 50, PAVING)
    .b(-150, -300, -60, -230, 48, SANDSTONE)
    .o(-150, -300, -60, -230, 48, 50, PAVING)
    // The culvert's roofs: the street goes over them.
    .o(-300, -230, -230, -190, 44, 50, CONCRETE)
    .o(-150, -230, -60, -190, 44, 50, CONCRETE)
    // The yard's ways up: the ramp into the town, the stair north.
    .ramp(0, -300, -20, 20, 0, 50)
    .stair(2, 120, -370, -340, 0, 10, CONCRETE)
    // The court's stairs, along its north and its south walls.
    .stair(1, -230, -170, -150, 0, 10, CONCRETE)
    .stair(0, -150, -270, -250, 0, 10, CONCRETE)
    // In the yard: crates, a container.
    .b(-400, -120, -376, -96, 50, CONTAINER_BLUE)
    .b(-330, 60, -318, 72, 24, CRATE)
    .b(-330, -76, -318, -64, 24, CRATE)
    .o(-330, -76, -318, -64, 24, 48, CRATE)
    .b(-312, -76, -300, -64, 14, CRATE)
    // In the lane and the court.
    .b(-340, -200, -328, -188, 24, CRATE)
    .b(-196, -216, -184, -204, 24, CRATE)
    // The town: houses about a street east from the ramp, a house before
    // the ramp's top, so that nobody looks down the street from the
    // yard.
    .o(-270, -60, -236, 30, 50, 170, HOUSE_PLASTER)
    .o(-290, 60, -252, 120, 50, 160, HOUSE_PLASTER)
    .o(-290, 210, -240, 290, 50, 190, HOUSE_BRICK)
    .o(-290, -150, -240, -100, 50, 160, HOUSE_BRICK)
    .o(-220, -120, -170, -70, 50, 150, HOUSE_PLASTER)
    .o(-225, 210, -165, 290, 50, 170, HOUSE_BRICK)
    .o(-390, 200, -310, 290, 50, 150, BRICK)
    .o(-390, -290, -350, -170, 50, 150, BRICK)
    // The store over the quay, its flat roof five metres up with a wall
    // to duck behind along the canal side, and its stair from the north.
    .o(-210, 30, -160, 120, 50, 100, BRICK)
    .o(-164, 30, -160, 120, 100, 122, BRICK)
    .o(-210, 116, -200, 120, 100, 108, METAL)
    .o(-180, 116, -164, 120, 100, 108, METAL)
    .stair(3, 120, -200, -180, 50, 10, CONCRETE)
    // In the streets: crates, a low wall, a cart.
    .o(-226, -30, -214, -18, 50, 74, CRATE)
    .o(-200, -20, -188, -8, 50, 64, CRATE)
    .o(-280, 130, -268, 142, 50, 74, CRATE)
    .o(-300, 160, -294, 196, 50, 70, CONCRETE)
    .o(-180, 160, -150, 172, 50, 72, WOOD)
    .o(-280, -220, -268, -208, 50, 74, CRATE)
    .o(-200, -296, -188, -284, 50, 74, CRATE)
    // The quay: a store at its north end, containers stacked two high in
    // the middle of it, so that nobody looks along all of it; a kiosk,
    // crates and a container to hide behind, trees, bollards along its
    // edge.
    .o(-150, 236, -110, 300, 50, 150, HOUSE_BRICK)
    .o(-140, -40, -115, 20, 50, 100, CONTAINER_GREEN)
    .o(-140, -40, -115, 20, 100, 150, CONTAINER_BLUE)
    .o(-102, 188, -98, 192, 50, 90, WOOD)
    .o(-110, 180, -90, 200, 90, 140, LEAVES)
    .o(-102, -228, -98, -224, 50, 90, WOOD)
    .o(-110, -236, -90, -216, 90, 140, LEAVES)
    .o(-150, -100, -126, -60, 50, 100, WOOD)
    .o(-120, 60, -95, 120, 50, 100, CONTAINER_RED)
    .o(-130, 220, -118, 232, 50, 74, CRATE)
    .o(-118, 220, -106, 232, 50, 64, CRATE)
    .o(-100, -10, -88, 2, 50, 74, CRATE)
    .o(-130, -170, -118, -158, 50, 74, CRATE)
    .o(-72, 180, -66, 186, 50, 58, METAL)
    .o(-72, -30, -66, -24, 50, 58, METAL)
    .o(-72, 250, -66, 256, 50, 58, METAL)
    // The canal. Its stair down the west quay, along the quay's wall,
    // and its slipway, cut into the quay.
    .stair(3, 40, -60, -40, 0, 10, CONCRETE)
    .ramp(1, -110, -110, -86, 0, 50)
    // The bridges, north and south, half of each: the other half is the
    // same turned. Their decks leave room to walk under; rails along
    // them.
    .o(-60, 120, 0, 160, 44, 50, CONCRETE)
    .o(-60, 120, 0, 122, 50, 70, METAL)
    .o(-60, 158, 0, 160, 50, 70, METAL)
    .o(-60, -160, 0, -120, 44, 50, CONCRETE)
    .o(-60, -160, 0, -158, 50, 70, METAL)
    .o(-60, -122, 0, -120, 50, 70, METAL)
    // The lock gate in the middle: its walk at the quay's height, and a
    // sluice in the middle of it to go through below.
    .b(-60, -6, -8, 6, 50, CONCRETE)
    .o(-8, -6, 0, 6, 44, 50, METAL)
    // On the bed: a barge with its cabin, crates, a boat drawn up.
    .b(-44, 200, -6, 280, 24, WOOD)
    .o(-40, 250, -10, 276, 24, 56, WOOD)
    .o(-41, 249, -9, 277, 56, 60, ROOF)
    .b(-36, 80, -24, 92, 24, CRATE)
    .b(-24, 80, -12, 92, 14, CRATE)
    .b(-60, -280, -44, -250, 16, WOOD)
    .b(-20, -260, -8, -248, 24, CRATE)
    // Lamps.
    .o(-154, -150, -150, -146, 50, 130, METAL)
    .o(-64, 96, -60, 100, 50, 130, METAL)
    .b(-304, -124, -300, -120, 130, METAL)
    .both();

const CANAL_SOLIDS: [Solid; CANAL.n] = CANAL.exact();
crate::index_of!(CANAL_INDEX, &CANAL_SOLIDS, 400 * T, 300 * T);
#[cfg(feature = "fine")]
crate::fine_of!(CANAL_FINE, &CANAL_SOLIDS, 400 * T, 300 * T);

const CANAL_SPOTS: [(i32, i32); 6] = [
    tp(-320, -170),
    tp(-215, -190),
    tp(-110, 150),
    tp(-20, -40),
    tp(-225, 50),
    tp(-110, -120),
];

/// The shipyard, 96 by 80 metres, of the zone game, twice the floor of
/// its first maps: zone A is in the boat hall at the north of the
/// defenders' end, with a gallery two and a half metres up along its
/// back; zone B down in a dock basin at the south, with quays two and a
/// half metres high on three sides, a ramp up one of them, and a tunnel
/// under another to where the defenders begin. In the middle a ship
/// stands on its blocks: its deck five metres up is reached by a stair
/// to a scaffold and a ramp from it, and under its hull is room to walk
/// through. The hall and the dock at the attackers' end are the same,
/// turned. Bit by bit, from the attackers' end.
const YARD: Both = Side::new()
    // The wall about it all, outside the floor.
    .b(-500, -420, -480, 420, 110, BRICK)
    .b(-500, 400, 0, 420, 110, BRICK)
    .b(-500, -420, 0, -400, 110, BRICK)
    // The dock (zone B, turned): quays of concrete under a paved top on
    // three sides, open to the middle; a tunnel under the west quay, a
    // ramp up the north quay from the basin, stairs up the outsides.
    .b(-400, 140, -360, 200, 48, CONCRETE)
    .o(-400, 140, -360, 200, 48, 50, PAVING)
    .b(-400, 240, -360, 400, 48, CONCRETE)
    .o(-400, 240, -360, 400, 48, 50, PAVING)
    .o(-400, 200, -360, 240, 44, 50, CONCRETE)
    .b(-360, 320, -180, 400, 48, CONCRETE)
    .o(-360, 320, -180, 400, 48, 50, PAVING)
    .b(-220, 140, -180, 320, 48, CONCRETE)
    .o(-220, 140, -180, 320, 48, 50, PAVING)
    .ramp(2, 320, -300, -276, 0, 50)
    .stair(1, -180, 200, 220, 0, 10, CONCRETE)
    .stair(0, -400, 300, 320, 0, 10, CONCRETE)
    // In the basin: a boat drawn up, crates; on the quays, bollards and
    // a crate to duck behind.
    .b(-340, 170, -310, 250, 30, WOOD)
    .b(-250, 280, -238, 292, 24, CRATE)
    .b(-250, 160, -238, 172, 24, CRATE)
    .o(-250, 160, -238, 172, 24, 48, CRATE)
    .o(-214, 260, -202, 272, 50, 74, CRATE)
    .o(-226, 324, -220, 330, 50, 58, METAL)
    .o(-386, 290, -380, 296, 50, 58, METAL)
    // The boat hall (zone A, turned): brick walls five metres high with
    // a door west, north and east, a roof over it all; a gallery along
    // its back with a rail and a stair up to it.
    .b(-360, -320, -356, -260, 100, BRICK)
    .b(-360, -236, -356, -160, 100, BRICK)
    .o(-360, -260, -356, -236, 46, 100, BRICK)
    .b(-244, -320, -240, -260, 100, BRICK)
    .b(-244, -236, -240, -160, 100, BRICK)
    .o(-244, -260, -240, -236, 46, 100, BRICK)
    .b(-356, -164, -300, -160, 100, BRICK)
    .b(-276, -164, -244, -160, 100, BRICK)
    .o(-300, -164, -276, -160, 46, 100, BRICK)
    .b(-356, -320, -244, -316, 100, BRICK)
    .o(-362, -322, -238, -158, 100, 106, ROOF)
    .b(-356, -316, -268, -292, 48, BRICK)
    .o(-356, -316, -268, -292, 48, 50, METAL)
    .o(-356, -294, -300, -292, 50, 70, METAL)
    .stair(3, -292, -300, -280, 0, 10, CONCRETE)
    // In the hall: a boat on the floor, crates, a container.
    .b(-340, -250, -320, -196, 30, WOOD)
    .b(-290, -200, -278, -188, 24, CRATE)
    .o(-290, -200, -278, -188, 24, 48, CRATE)
    .b(-278, -200, -266, -188, 14, CRATE)
    .b(-268, -316, -244, -296, 50, CONTAINER_BLUE)
    // Between the hall and the dock: an office, containers, crates.
    .b(-340, -60, -290, 20, 70, HOUSE_PLASTER)
    .o(-342, -62, -288, 22, 70, 74, ROOF)
    .b(-260, 60, -236, 120, 50, CONTAINER_GREEN)
    .b(-260, -120, -236, -60, 50, CONTAINER_RED)
    .b(-310, 90, -298, 102, 24, CRATE)
    // Before the start: containers across the ways out, so that nobody
    // looks down them from where the team begins.
    .b(-400, -140, -376, -80, 50, CONTAINER_BLUE)
    .b(-390, 60, -366, 120, 50, CONTAINER_RED)
    .o(-390, 60, -366, 120, 50, 100, CONTAINER_GREEN)
    .b(-420, -200, -408, -188, 24, CRATE)
    // The scaffold by the ship, a stair up to it from the south and the
    // ramp from it up to the deck.
    .b(-150, -40, -100, 40, 48, CONCRETE)
    .o(-150, -40, -100, 40, 48, 50, PAVING)
    .stair(2, -40, -150, -130, 0, 10, CONCRETE)
    .ramp(0, -50, -12, 12, 50, 50)
    // The ship on its blocks, half of it: the other half is the same
    // turned. Room to walk under its hull; a rail along its deck but
    // where the ramp comes up; a wheelhouse at each end.
    .b(-10, -180, 0, -160, 40, CONCRETE)
    .b(-10, -50, 0, -30, 40, CONCRETE)
    .b(-10, 30, 0, 50, 40, CONCRETE)
    .b(-10, 160, 0, 180, 40, CONCRETE)
    .b(-44, -110, -34, -90, 40, WOOD)
    .b(-44, 90, -34, 110, 40, WOOD)
    .o(-50, -180, 0, 180, 40, 100, METAL)
    .o(-30, 180, 0, 200, 40, 100, METAL)
    .o(-30, -200, 0, -180, 40, 100, METAL)
    .o(-50, -180, -48, -12, 100, 116, METAL)
    .o(-50, 12, -48, 180, 100, 116, METAL)
    .o(-30, 100, 0, 160, 100, 160, PLASTER)
    .o(-30, -160, 0, -100, 100, 160, PLASTER)
    .o(-32, 98, 0, 162, 160, 164, ROOF)
    .o(-32, -162, 0, -98, 160, 164, ROOF)
    // About the ship's ends and in the middle yard: containers two high,
    // crates, a low wall.
    .b(-130, 250, -105, 310, 50, CONTAINER_BLUE)
    .o(-130, 250, -105, 310, 50, 100, CONTAINER_RED)
    .b(-200, -320, -140, -295, 50, CONTAINER_GREEN)
    .b(-90, -280, -78, -268, 24, CRATE)
    .o(-90, -280, -78, -268, 24, 48, CRATE)
    .b(-78, -280, -66, -268, 14, CRATE)
    .b(-60, 290, -48, 302, 24, CRATE)
    .b(-200, 60, -194, 110, 22, CONCRETE)
    .b(-210, -150, -198, -138, 24, CRATE)
    // Lamps.
    .b(-184, 136, -180, 140, 130, METAL)
    .b(-154, 40, -150, 44, 130, METAL)
    .both();

const YARD_SOLIDS: [Solid; YARD.n] = YARD.exact();
crate::index_of!(YARD_INDEX, &YARD_SOLIDS, 480 * T, 400 * T);
#[cfg(feature = "fine")]
crate::fine_of!(YARD_FINE, &YARD_SOLIDS, 480 * T, 400 * T);

const YARD_SPOTS: [(i32, i32); 6] = [
    tp(-300, 60),
    tp(-200, 0),
    tp(-120, -250),
    tp(-170, 250),
    tp(-25, 0),
    tp(-430, 260),
];

/// The games of the first maps, and of those of the zone game.
const OUT_ONLY: u8 = 1 << crate::mode::OUT;
const ZONES_ONLY: u8 = 1 << crate::mode::ZONES;
const LAST_ONLY: u8 = 1 << crate::mode::LAST;

/// Every map, in the order matches go through them: those of the game
/// that is played, each in turn.
pub const MAPS: [Map; 11] = [
    Map {
        name: "Hamnen",
        hx: 280 * T,
        hy: 200 * T,
        solids: &HARBOUR_SOLIDS,
        index: &HARBOUR_INDEX,
        #[cfg(feature = "fine")]
        fine: &HARBOUR_FINE,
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
        games: OUT_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Kvarteret",
        hx: 260 * T,
        hy: 220 * T,
        solids: &TOWN_SOLIDS,
        index: &TOWN_INDEX,
        #[cfg(feature = "fine")]
        fine: &TOWN_FINE,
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
        games: OUT_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Ruinen",
        hx: 240 * T,
        hy: 240 * T,
        solids: &RUINS_SOLIDS,
        index: &RUINS_INDEX,
        #[cfg(feature = "fine")]
        fine: &RUINS_FINE,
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
        games: OUT_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Bangården",
        hx: 300 * T,
        hy: 220 * T,
        solids: &FREIGHT_SOLIDS,
        index: &FREIGHT_INDEX,
        #[cfg(feature = "fine")]
        fine: &FREIGHT_FINE,
        spawns: [
            tp(-275, -70),
            tp(-265, -35),
            tp(-282, 0),
            tp(-265, 35),
            tp(-275, 70),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-300 * T, -110 * T, -220 * T, 110 * T),
        spots: &FREIGHT_SPOTS,
        zones: [tp(90, 60), tp(90, -140)],
        theme: 4,
        games: OUT_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Lagret",
        hx: 320 * T,
        hy: 280 * T,
        solids: &DEPOT_SOLIDS,
        index: &DEPOT_INDEX,
        #[cfg(feature = "fine")]
        fine: &DEPOT_FINE,
        spawns: [
            tp(-295, -80),
            tp(-290, -40),
            tp(-305, 0),
            tp(-290, 40),
            tp(-295, 80),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-320 * T, -100 * T, -224 * T, 100 * T),
        spots: &DEPOT_SPOTS,
        zones: [tp(150, 190), tp(150, -190)],
        theme: 3,
        games: ZONES_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Borgen",
        hx: 300 * T,
        hy: 300 * T,
        solids: &CASTLE_SOLIDS,
        index: &CASTLE_INDEX,
        #[cfg(feature = "fine")]
        fine: &CASTLE_FINE,
        spawns: [
            tp(-270, -60),
            tp(-280, -30),
            tp(-265, 0),
            tp(-280, 30),
            tp(-270, 60),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-300 * T, -150 * T, -240 * T, 150 * T),
        spots: &CASTLE_SPOTS,
        zones: [tp(176, 0), tp(160, -225)],
        theme: 5,
        games: ZONES_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Byn",
        hx: crate::byn::HALF * T,
        hy: crate::byn::HALF * T,
        solids: crate::byn::BYN.solids(),
        index: &crate::byn::BYN_INDEX,
        #[cfg(feature = "fine")]
        fine: &crate::byn::BYN_FINE,
        spawns: [(0, 0); 5],
        spawn_z: 0,
        facing: 0,
        buy: (0, 0, 0, 0),
        spots: &[],
        zones: [(0, 0); 2],
        theme: 6,
        games: LAST_ONLY,
        wake: &crate::byn::BYN_WAKE,
        loot: crate::byn::BYN.loot(),
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Bruket",
        hx: crate::byn::HALF * T,
        hy: crate::byn::HALF * T,
        solids: crate::bruket::BRUKET.solids(),
        index: &crate::bruket::BRUKET_INDEX,
        #[cfg(feature = "fine")]
        fine: &crate::bruket::BRUKET_FINE,
        spawns: [(0, 0); 5],
        spawn_z: 0,
        facing: 0,
        buy: (0, 0, 0, 0),
        spots: &[],
        zones: [(0, 0); 2],
        theme: 7,
        games: LAST_ONLY,
        wake: &crate::bruket::BRUKET_WAKE,
        loot: crate::bruket::BRUKET.loot(),
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Kanalen",
        hx: 400 * T,
        hy: 300 * T,
        solids: &CANAL_SOLIDS,
        index: &CANAL_INDEX,
        #[cfg(feature = "fine")]
        fine: &CANAL_FINE,
        spawns: [
            tp(-375, -80),
            tp(-360, -40),
            tp(-385, 0),
            tp(-360, 40),
            tp(-375, 80),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-400 * T, -120 * T, -300 * T, 120 * T),
        spots: &CANAL_SPOTS,
        zones: [tp(30, -60), tp(100, 40)],
        theme: 1,
        games: OUT_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Varvet",
        hx: 480 * T,
        hy: 400 * T,
        solids: &YARD_SOLIDS,
        index: &YARD_INDEX,
        #[cfg(feature = "fine")]
        fine: &YARD_FINE,
        spawns: [
            tp(-450, -60),
            tp(-440, -30),
            tp(-460, 0),
            tp(-440, 30),
            tp(-450, 60),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-480 * T, -120 * T, -400 * T, 120 * T),
        spots: &YARD_SPOTS,
        zones: [tp(270, 215), tp(265, -215)],
        theme: 0,
        games: ZONES_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
    },
    Map {
        name: "Staden",
        hx: crate::staden::HALF * T,
        hy: crate::staden::HALF * T,
        solids: crate::staden::STADEN.solids(),
        index: &crate::staden::STADEN_INDEX,
        #[cfg(feature = "fine")]
        fine: &crate::staden::STADEN_FINE,
        spawns: [(0, 0); 5],
        spawn_z: 0,
        facing: 0,
        buy: (0, 0, 0, 0),
        spots: &[],
        zones: [(0, 0); 2],
        theme: 1,
        games: LAST_ONLY,
        wake: &crate::staden::STADEN_WAKE,
        loot: crate::staden::STADEN.loot(),
        props: crate::staden::STADEN.props(),
        bikes: &crate::staden::STADEN_BIKES,
    },
];

/// The first map `game` is played on.
pub fn first_for(game: u8) -> u8 {
    next_for(game, MAPS.len() as u8 - 1)
}

/// The map after `k` that `game` is played on, round to the first.
pub fn next_for(game: u8, k: u8) -> u8 {
    let n = MAPS.len() as u8;
    (1..=n)
        .map(|d| (k % n + d) % n)
        .find(|&j| MAPS[usize::from(j)].plays(game))
        .unwrap_or(0)
}

/// The maps `game` is played on, in order.
pub fn for_game(game: u8) -> impl Iterator<Item = u8> {
    (0..MAPS.len() as u8).filter(move |&k| MAPS[usize::from(k)].plays(game))
}

/// Map `k`, wrapping.
pub fn get(k: u8) -> &'static Map {
    &MAPS[usize::from(k) % MAPS.len()]
}
