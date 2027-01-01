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
    /// What can break (Arena 22): a wooden door, a thin wall of plaster on
    /// studs, and planks nailed over an opening, which is not there until
    /// a defender builds it.
    pub const DOOR: u8 = 22;
    pub const PANEL: u8 = 23;
    pub const BARRICADE: u8 = 24;
    /// A steel door welded shut (Arena 28): it holds against shots,
    /// knives, grenades and fire, and only explosive takes it away
    /// ([`blast_only`]).
    pub const WELDED: u8 = 25;
    /// The factory's (Arena 28): corrugated sheet on its walls, painted
    /// steel, grating to walk on, machines, and steel painted yellow.
    pub const CLADDING: u8 = 26;
    pub const STEEL: u8 = 27;
    pub const GRATING: u8 = 28;
    pub const MACHINE: u8 = 29;
    pub const HAZARD: u8 = 30;
    /// A rail along an edge (Arena 28): in the rules a thin wall as high
    /// as the rail, which the page draws as posts and bars.
    pub const RAIL: u8 = 31;
    /// A lamp (Arena 28): the page draws it lit, and the nearest light
    /// what is about them.
    pub const LAMP: u8 = 32;
    /// A rack of goods on pallets (Arena 28): in the rules a block as
    /// high, which the page draws as uprights, shelves and goods.
    pub const RACK: u8 = 33;
    /// The jungle's (Arena 29): its thick growth, trees and rock as one
    /// block that nothing goes through, which the page draws as leaves
    /// with crowns over them; and water a hand deep on the floor.
    pub const JUNGLE: u8 = 34;
    pub const WATER: u8 = 35;
    /// The mountain's (Arena 30): snow piled up, ice on a lake, the cable
    /// of a cable car, which the page draws from its low corner to its
    /// high one along its longer side, and the cable car's cabins.
    pub const SNOW: u8 = 36;
    pub const ICE: u8 = 37;
    pub const CABLE: u8 = 38;
    pub const GONDOLA: u8 = 39;
    /// The mountain's thickets of firs (Arena 30): as the jungle's, one
    /// block that nothing goes through, which the page draws as firs
    /// under snow.
    pub const FIRS: u8 = 40;
    /// The archipelago's (Arena 31): its granite, smooth slabs of it and
    /// crags, which nothing goes through; its thickets of pines on the
    /// rock, as the mountain's firs; and boards painted the red of the
    /// cottages and boathouses by the sea.
    pub const GRANITE: u8 = 41;
    pub const PINES: u8 = 42;
    pub const FALU: u8 = 43;
    /// Virveln's (Arena 32): the banking of the turns, asphalt in steps;
    /// the white wall about the track; the stands; the tyres about the
    /// infield; the fair's tents in it; and the bridge's deck.
    pub const BANK: u8 = 44;
    pub const BARRIER: u8 = 45;
    pub const STANDS: u8 = 46;
    pub const TYRES: u8 = 47;
    pub const TENTS: u8 = 48;
    pub const DECK: u8 = 49;
    pub const LOOKS: usize = 50;

    /// How much a solid of `look` takes before it breaks, in the units of
    /// a weapon's harm; `None` for what does not break.
    pub const fn breaks(look: u8) -> Option<u16> {
        match look {
            DOOR => Some(220),
            PANEL => Some(320),
            BARRICADE => Some(260),
            WELDED => Some(1_000),
            _ => None,
        }
    }

    /// Whether only explosive breaks a solid of `look`: what else would
    /// wear it down leaves it whole (Arena 28).
    pub const fn blast_only(look: u8) -> bool {
        look == WELDED
    }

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
            DOOR => Some((60, 600)),
            PANEL => Some((120, 1_500)),
            BARRICADE => Some((80, 700)),
            WELDED => Some((300, 2_500)),
            CLADDING => Some((120, 1_500)),
            STEEL | GRATING | HAZARD | RAIL | LAMP => Some((300, 2_500)),
            MACHINE => Some((350, 3_000)),
            RACK => Some((150, 1_200)),
            SNOW => Some((80, 600)),
            CABLE | GONDOLA => Some((300, 2_500)),
            FALU => Some((60, 600)),
            TYRES => Some((200, 2_000)),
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
    /// A cairn of stones on the archipelago (Arena 31), one solid.
    pub const CAIRN: u8 = 6;
    pub const KINDS: usize = 7;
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
    /// The floor, sky and light the page draws, of the page's ten
    /// (`three::weather`): 0 a clear morning (Varvet), 1 a warm afternoon
    /// (Kanalen, Staden), 2 a high hard sun, 3 an evening, 4 a grey day,
    /// 5 dusk, 6 a summer's day with grass (Gården), 7 autumn with yellow
    /// grass, 8 inside the factory's hall (Fabriken, Arena 28), 9 the
    /// jungle's damp heat (Djungeln, Arena 29), 10 a winter's day on the
    /// snow ([`SNOW_THEME`], Fjället, Arena 30), 11 a summer's evening
    /// on the sea ([`SEA_THEME`], Skärgården, Arena 31), 12 an evening at
    /// the speedway ([`RACE_THEME`], Virveln, Arena 32), 13 the polar
    /// twilight in the snow ([`SKI_THEME`], Lavinen, Arena 33). The others, and their
    /// floors of sand and grass, wait for new maps (granskning 0090,
    /// fynd 7).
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
    /// Each solid's number among those that can break, or
    /// [`crate::geo::NOT_BREAK`]; empty on a map where nothing breaks
    /// (Arena 22).
    pub breaks: &'static [u8],
    /// Its barricades ([`Map::unbuilt`]), and its indexes with and
    /// without them, on a map that has any.
    pub unbuilt: u64,
    pub indexes: Option<&'static crate::geo::Indexes<'static>>,
    /// Its track, on a map where the race is ridden (Arena 33).
    pub track: Option<&'static crate::race::Track>,
}

impl Map {
    /// The solids that can break, by their number: the place of each in
    /// the list (Arena 22).
    pub fn break_ids(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.breaks
            .iter()
            .enumerate()
            .filter(|&(_, &b)| b != crate::geo::NOT_BREAK)
            .map(|(id, &b)| (usize::from(b), id))
    }

    /// The barricades of the map, which are not there until built: a bit
    /// for each by its number (worked out with the map, for its ground is
    /// asked for all the time).
    pub fn unbuilt(&self) -> u64 {
        self.unbuilt
    }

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
            yard: (!self.plays(crate::mode::LAST) && !self.plays(crate::mode::RACE))
                .then_some(self.buy),
            extra: &[],
            breaks: self.breaks,
            gone: 0,
            indexes: self.indexes,
            open: 0,
        }
        .without(self.unbuilt)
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
    // What breaks (Arena 22): a gate of boards where the culvert comes
    // into the court, a thin wall of plaster across the alley between
    // the two houses south of the street, and where a team may nail
    // planks across: the town end of each bridge and of the lock gate.
    .o(-232, -230, -230, -190, 0, 44, DOOR)
    .o(-240, -112, -220, -110, 50, 100, PANEL)
    .o(-62, 122, -60, 158, 50, 94, BARRICADE)
    .o(-62, -158, -60, -122, 50, 94, BARRICADE)
    .o(-60, -6, -58, 6, 50, 94, BARRICADE)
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
const CANAL_BREAKS: [u8; CANAL.n] = crate::geo::break_numbers(&CANAL_SOLIDS);
crate::index_of!(CANAL_OPEN, &CANAL_SOLIDS, 400 * T, 300 * T, without BARRICADE);
#[cfg(feature = "fine")]
crate::fine_of!(CANAL_FINE_OPEN, &CANAL_SOLIDS, 400 * T, 300 * T, without BARRICADE);
const CANAL_INDEXES: crate::geo::Indexes<'static> = crate::geo::Indexes {
    all: &CANAL_INDEX,
    #[cfg(feature = "fine")]
    fine_all: Some(&CANAL_FINE),
    #[cfg(not(feature = "fine"))]
    fine_all: None,
    open: &CANAL_OPEN,
    #[cfg(feature = "fine")]
    fine_open: Some(&CANAL_FINE_OPEN),
    #[cfg(not(feature = "fine"))]
    fine_open: None,
    unbuilt: crate::geo::unbuilt_of(&CANAL_SOLIDS),
};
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
    // What breaks (Arena 22): a door of boards in the hall's north
    // doorway, and where the defenders may nail planks across: the hall's
    // west and east doorways and the tunnel into the dock, at its basin
    // end.
    .o(-300, -163, -276, -161, 0, 46, DOOR)
    .o(-360, -260, -356, -236, 0, 46, BARRICADE)
    .o(-244, -260, -240, -236, 0, 46, BARRICADE)
    .o(-362, 200, -360, 240, 0, 44, BARRICADE)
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
const YARD_BREAKS: [u8; YARD.n] = crate::geo::break_numbers(&YARD_SOLIDS);
crate::index_of!(YARD_OPEN, &YARD_SOLIDS, 480 * T, 400 * T, without BARRICADE);
#[cfg(feature = "fine")]
crate::fine_of!(YARD_FINE_OPEN, &YARD_SOLIDS, 480 * T, 400 * T, without BARRICADE);
const YARD_INDEXES: crate::geo::Indexes<'static> = crate::geo::Indexes {
    all: &YARD_INDEX,
    #[cfg(feature = "fine")]
    fine_all: Some(&YARD_FINE),
    #[cfg(not(feature = "fine"))]
    fine_all: None,
    open: &YARD_OPEN,
    #[cfg(feature = "fine")]
    fine_open: Some(&YARD_FINE_OPEN),
    #[cfg(not(feature = "fine"))]
    fine_open: None,
    unbuilt: crate::geo::unbuilt_of(&YARD_SOLIDS),
};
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

/// The garden, 52 by 34 metres, of the game of the flag (Arena 26): one
/// against one, the flag on a low square of paving in the middle. Each
/// player's start lies behind three high brick screens, staggered so that
/// no start sees the other (as the yards of the maps of two teams are
/// hidden from each other): one before it and two behind that, with a
/// way between them. Hedges along the walls, and a bench at the start.
/// Along the north a balcony of sandstone with a stair up from the east,
/// and a green container nearer the middle with a bed of flowers at its
/// end; along the south crates
/// against the wall and a low wall; about the middle a low wall, two
/// brick pillars, and two beds of flowers before the flag. From the
/// first player's end.
const GARDEN: Both = Side::new()
    // The wall about it all, outside the floor.
    .b(-280, -190, -260, 190, 80, BRICK)
    .b(-280, 170, 0, 190, 80, BRICK)
    .b(-280, -190, 0, -170, 80, BRICK)
    // Hedges along the walls, and a bench at the start.
    .b(-260, 80, -250, 170, 24, LEAVES)
    .b(-260, -170, -250, -80, 24, LEAVES)
    .b(-84, 160, -20, 170, 24, LEAVES)
    .b(-60, -170, -20, -160, 24, LEAVES)
    .b(-260, -30, -252, 30, 9, WOOD)
    // The screens before the start. (Their faces on whole metres, the
    // edges of the squares of the bots' lattice: on the middles of them
    // the lattice took the squares by a face to be on the screen's top,
    // and sent bots through it, granskning 0103, fynd 4.)
    .b(-200, -50, -190, 50, 80, BRICK)
    .b(-170, 30, -160, 100, 80, BRICK)
    .b(-170, -100, -160, -30, 80, BRICK)
    // The north: a balcony and its stair, and a container.
    .b(-200, 140, -130, 170, 30, SANDSTONE)
    .o(-200, 140, -130, 170, 30, 32, PAVING)
    .stair(1, -130, 140, 170, 0, 6, CONCRETE)
    .b(-100, 100, -90, 120, 12, LEAVES)
    .b(-90, 100, -30, 120, 48, CONTAINER_GREEN)
    .b(-30, 100, -20, 110, 24, CRATE)
    // The south: crates against the wall, and a low wall.
    .b(-110, -170, -86, -146, 24, CRATE)
    .o(-110, -170, -98, -158, 24, 48, CRATE)
    .b(-84, -110, -72, -98, 24, CRATE)
    .b(-138, -130, -128, -70, 20, SANDSTONE)
    // About the middle: a low wall, two pillars, and the flag's square.
    .b(-104, -24, -96, 24, 22, CONCRETE)
    .b(-60, 60, -50, 70, 80, BRICK)
    .b(-60, -70, -50, -60, 80, BRICK)
    .b(-70, -10, -60, 10, 12, LEAVES)
    .b(-40, -40, 0, 40, 4, PAVING)
    .both();
const GARDEN_SOLIDS: [Solid; GARDEN.n] = GARDEN.exact();
crate::index_of!(GARDEN_INDEX, &GARDEN_SOLIDS, 260 * T, 170 * T);
#[cfg(feature = "fine")]
crate::fine_of!(GARDEN_FINE, &GARDEN_SOLIDS, 260 * T, 170 * T);

// (Six, as each map of two teams has: with the same turned and the two
// zones, as many as the bots' ways are worked out for, `nav::SPOTS`.)
const GARDEN_SPOTS: [(i32, i32); 6] = [
    tp(-230, 0),
    tp(-180, -110),
    tp(-180, 60),
    tp(-60, 145),
    tp(-60, -130),
    tp(-160, 155),
];

/// The factory, 96 by 80 metres, of the game where one team puts out
/// the other (Arena 28): inside one hall under a roof twelve metres up,
/// with skylights along it, made into rooms and corridors by walls seven
/// metres high (the owner, 15 December: no one large open place to snipe
/// across; ways like a maze, with open places besides). Three ways from
/// each start: Lagret with its racks, Linjen to the middle, and
/// Verkstaden; rooms between them to go from one to another; the middle
/// the one open place; pipe rooms along the outer walls. From the first
/// team's end.
const FACTORY: Both = Side::new()
    // The walls about it all, outside the floor, and the roof on them
    // in four bands with skylights between, all in lengths of ten or
    // twelve metres: the client charges the box about each triangle, in
    // the window and in the shadow map, and a long one's is large.
    .b(-500, -420, -480, -300, 250, CLADDING)
    .b(-500, -300, -480, -180, 250, CLADDING)
    .b(-500, -180, -480, -60, 250, CLADDING)
    .b(-500, -60, -480, 60, 250, CLADDING)
    .b(-500, 60, -480, 180, 250, CLADDING)
    .b(-500, 180, -480, 300, 250, CLADDING)
    .b(-500, 300, -480, 420, 250, CLADDING)
    .b(-500, 400, -400, 420, 250, CLADDING)
    .b(-400, 400, -300, 420, 250, CLADDING)
    .b(-300, 400, -200, 420, 250, CLADDING)
    .b(-200, 400, -100, 420, 250, CLADDING)
    .b(-100, 400, 0, 420, 250, CLADDING)
    .b(-500, -420, -400, -400, 250, CLADDING)
    .b(-400, -420, -300, -400, 250, CLADDING)
    .b(-300, -420, -200, -400, 250, CLADDING)
    .b(-200, -420, -100, -400, 250, CLADDING)
    .b(-100, -420, 0, -400, 250, CLADDING)
    .o(-480, -400, -384, -300, 240, 246, ROOF)
    .o(-480, -300, -384, -200, 240, 246, ROOF)
    .o(-480, -200, -384, -100, 240, 246, ROOF)
    .o(-480, -100, -384, 0, 240, 246, ROOF)
    .o(-480, 0, -384, 100, 240, 246, ROOF)
    .o(-480, 100, -384, 200, 240, 246, ROOF)
    .o(-480, 200, -384, 300, 240, 246, ROOF)
    .o(-480, 300, -384, 400, 240, 246, ROOF)
    .o(-352, -400, -256, -300, 240, 246, ROOF)
    .o(-352, -300, -256, -200, 240, 246, ROOF)
    .o(-352, -200, -256, -100, 240, 246, ROOF)
    .o(-352, -100, -256, 0, 240, 246, ROOF)
    .o(-352, 0, -256, 100, 240, 246, ROOF)
    .o(-352, 100, -256, 200, 240, 246, ROOF)
    .o(-352, 200, -256, 300, 240, 246, ROOF)
    .o(-352, 300, -256, 400, 240, 246, ROOF)
    .o(-232, -400, -136, -300, 240, 246, ROOF)
    .o(-232, -300, -136, -200, 240, 246, ROOF)
    .o(-232, -200, -136, -100, 240, 246, ROOF)
    .o(-232, -100, -136, 0, 240, 246, ROOF)
    .o(-232, 0, -136, 100, 240, 246, ROOF)
    .o(-232, 100, -136, 200, 240, 246, ROOF)
    .o(-232, 200, -136, 300, 240, 246, ROOF)
    .o(-232, 300, -136, 400, 240, 246, ROOF)
    .o(-112, -400, 0, -300, 240, 246, ROOF)
    .o(-112, -300, 0, -200, 240, 246, ROOF)
    .o(-112, -200, 0, -100, 240, 246, ROOF)
    .o(-112, -100, 0, 0, 240, 246, ROOF)
    .o(-112, 0, 0, 100, 240, 246, ROOF)
    .o(-112, 100, 0, 200, 240, 246, ROOF)
    .o(-112, 200, 0, 300, 240, 246, ROOF)
    .o(-112, 300, 0, 400, 240, 246, ROOF)
    // Beams across under the roof from wall to wall, in lengths of twelve
    // metres (the client charges the box about each triangle, and a long
    // thin one seen along has a box as large as the window), the other
    // two the same turned, and a lamp on every other length.
    .o(-480, 76, -360, 84, 224, 240, STEEL)
    .o(-360, 76, -240, 84, 224, 240, STEEL)
    .o(-240, 76, -120, 84, 224, 240, STEEL)
    .o(-120, 76, 0, 84, 224, 240, STEEL)
    .o(0, 76, 120, 84, 224, 240, STEEL)
    .o(120, 76, 240, 84, 224, 240, STEEL)
    .o(240, 76, 360, 84, 224, 240, STEEL)
    .o(360, 76, 480, 84, 224, 240, STEEL)
    .o(-480, 236, -360, 244, 224, 240, STEEL)
    .o(-360, 236, -240, 244, 224, 240, STEEL)
    .o(-240, 236, -120, 244, 224, 240, STEEL)
    .o(-120, 236, 0, 244, 224, 240, STEEL)
    .o(0, 236, 120, 244, 224, 240, STEEL)
    .o(120, 236, 240, 244, 224, 240, STEEL)
    .o(240, 236, 360, 244, 224, 240, STEEL)
    .o(360, 236, 480, 244, 224, 240, STEEL)
    .o(-443, 84, -437, 88, 220, 228, LAMP)
    .o(-443, 244, -437, 248, 220, 228, LAMP)
    .o(-203, 84, -197, 88, 220, 228, LAMP)
    .o(-203, 244, -197, 248, 220, 228, LAMP)
    .o(77, 84, 83, 88, 220, 228, LAMP)
    .o(77, 244, 83, 248, 220, 228, LAMP)
    .o(317, 84, 323, 88, 220, 228, LAMP)
    .o(317, 244, 323, 248, 220, 228, LAMP)
    // A crane's girder across the hall nine metres up, from wall to wall
    // in lengths of twelve metres, its cab at its side; the other the
    // same turned.
    .o(-480, -156, -360, -144, 180, 196, HAZARD)
    .o(-360, -156, -240, -144, 180, 196, HAZARD)
    .o(-240, -156, -120, -144, 180, 196, HAZARD)
    .o(-120, -156, 0, -144, 180, 196, HAZARD)
    .o(0, -156, 120, -144, 180, 196, HAZARD)
    .o(120, -156, 240, -144, 180, 196, HAZARD)
    .o(240, -156, 360, -144, 180, 196, HAZARD)
    .o(360, -156, 480, -144, 180, 196, HAZARD)
    .o(-200, -144, -180, -130, 170, 194, STEEL)
    // A pipe along the north wall three metres up, in lengths of twelve.
    .o(-480, 394, -360, 400, 60, 66, METAL)
    .o(-360, 394, -240, 400, 60, 66, METAL)
    .o(-240, 394, -120, 400, 60, 66, METAL)
    .o(-120, 394, 0, 400, 60, 66, METAL)
    // The rooms, walls seven metres high that nobody sees over, and
    // what stands in them (made by `tools/fabriken.py`): the dock where
    // the team begins and Lastgården before it; Linjen, the corridor to
    // the middle, with Förrådet north of it and Verktygsrummet south;
    // the middle, open, with the furnace and a balcony along its north
    // side; Kontoret north of the middle, with the stair to the balcony,
    // and Labbet south of it; Lagret, its racks in rows, in the north
    // west; Verkstaden in the south west with the boiler room; and the
    // pipe rooms along the north and south walls. Steel doors welded
    // shut: from Förrådet into the middle, and from the boiler room into
    // the south pipe room, its only way there. Barricades: Kontoret's door
    // to Lagret, and Labbet's to Verkstaden. No two doors stand in a row
    // across a room, and walls across the pipe rooms make their ways
    // wind, so that nobody looks far (granskning 0106, fynd 2).
    .b(-480, 90, -400, 100, 140, CLADDING)
    .b(-480, -100, -400, -90, 140, CLADDING)
    .b(-410, -90, -400, -80, 140, CLADDING)
    .o(-410, -80, -400, -50, 50, 140, CLADDING)
    .b(-410, -50, -400, 50, 140, CLADDING)
    .o(-410, 50, -400, 80, 50, 140, CLADDING)
    .b(-410, 80, -400, 90, 140, CLADDING)
    .b(-480, 70, -460, 90, 24, PLASTER)
    .b(-480, -90, -460, -70, 24, PLASTER)
    .b(-460, -90, -440, -80, 44, HAZARD)
    .b(-400, 100, -330, 110, 140, CLADDING)
    .o(-330, 100, -300, 110, 50, 140, CLADDING)
    .b(-300, 100, -290, 110, 140, CLADDING)
    .b(-400, -110, -330, -100, 140, CLADDING)
    .o(-330, -110, -300, -100, 50, 140, CLADDING)
    .b(-300, -110, -290, -100, 140, CLADDING)
    .b(-300, 30, -290, 100, 140, CLADDING)
    .b(-300, -100, -290, -30, 140, CLADDING)
    .b(-370, 70, -350, 100, 60, WOOD)
    .b(-370, -100, -350, -70, 60, WOOD)
    .b(-360, -50, -320, 50, 60, PLASTER)
    .b(-290, 30, -180, 40, 140, CLADDING)
    .o(-180, 30, -150, 40, 50, 140, CLADDING)
    .b(-150, 30, -130, 40, 140, CLADDING)
    .b(-290, -40, -270, -30, 140, CLADDING)
    .o(-270, -40, -240, -30, 50, 140, CLADDING)
    .b(-240, -40, -130, -30, 140, CLADDING)
    .b(-280, 0, -200, 10, 18, METAL)
    .b(-200, -30, -170, 0, 80, MACHINE)
    .b(-150, 0, -130, 30, 60, MACHINE)
    .b(-290, 100, -280, 110, 140, CLADDING)
    .o(-280, 100, -250, 110, 50, 140, CLADDING)
    .b(-250, 100, -200, 110, 140, CLADDING)
    .b(-200, 100, -190, 130, 140, CLADDING)
    .b(-290, 40, -270, 60, 24, WOOD)
    .b(-170, 80, -150, 100, 24, PLASTER)
    .b(-290, -110, -240, -100, 140, CLADDING)
    .o(-240, -110, -210, -100, 50, 140, CLADDING)
    .b(-210, -110, -200, -100, 140, CLADDING)
    .b(-200, -130, -190, -100, 140, CLADDING)
    .b(-290, -60, -270, -40, 24, STEEL)
    .b(-170, -100, -150, -80, 40, MACHINE)
    .b(-130, 30, -120, 70, 140, CLADDING)
    .o(-130, 70, -120, 90, 50, 140, CLADDING)
    .b(-130, 70, -120, 90, 50, WELDED)
    .b(-130, 90, -120, 120, 140, CLADDING)
    .b(-130, -120, -120, -30, 140, CLADDING)
    .b(-130, 120, -110, 130, 140, CLADDING)
    .b(-110, 120, -90, 130, 66, CLADDING)
    .o(-110, 120, -90, 130, 116, 140, CLADDING)
    .b(-90, 120, -40, 130, 140, CLADDING)
    .o(-40, 120, -10, 130, 50, 140, CLADDING)
    .b(-10, 120, 0, 130, 140, CLADDING)
    .o(-110, 120, -90, 130, 66, 70, GRATING)
    .b(-130, -130, -110, -120, 140, CLADDING)
    .o(-110, -130, -80, -120, 50, 140, CLADDING)
    .b(-80, -130, 0, -120, 140, CLADDING)
    .b(-190, -130, -160, -120, 140, CLADDING)
    .o(-160, -130, -130, -120, 50, 140, CLADDING)
    .b(-30, -30, 0, 30, 80, MACHINE)
    .b(-90, -80, -70, -60, 24, METAL)
    .b(-70, -10, -50, 10, 50, MACHINE)
    .b(-70, 50, -50, 70, 24, WOOD)
    .o(-120, 90, 0, 120, 66, 70, GRATING)
    .o(-120, 90, 0, 92, 87, 90, RAIL)
    .o(-2, 92, 0, 120, 87, 90, RAIL)
    .b(-200, 130, -190, 140, 140, CLADDING)
    .o(-200, 140, -190, 170, 50, 140, CLADDING)
    .b(-200, 140, -190, 170, 50, BARRICADE)
    .b(-200, 170, -190, 250, 140, CLADDING)
    .b(-190, 240, -150, 250, 140, CLADDING)
    .o(-150, 240, -120, 250, 50, 140, CLADDING)
    .b(-120, 240, 0, 250, 140, CLADDING)
    .b(-10, 130, 0, 240, 140, CLADDING)
    .b(-190, 180, -170, 190, 140, CLADDING)
    .o(-170, 180, -150, 190, 50, 140, CLADDING)
    .b(-150, 180, -10, 190, 140, CLADDING)
    .b(-60, 210, -30, 220, 20, WOOD)
    .b(-170, 140, -150, 150, 20, WOOD)
    .b(-150, 150, -130, 180, 50, STEEL)
    .stair(1, -90, 130, 150, 0, 14, GRATING)
    .o(-110, 130, -90, 150, 66, 70, GRATING)
    .b(-200, -250, -190, -170, 140, CLADDING)
    .o(-200, -170, -190, -140, 50, 140, CLADDING)
    .b(-200, -170, -190, -140, 50, BARRICADE)
    .b(-200, -140, -190, -130, 140, CLADDING)
    .b(-190, -250, -150, -240, 140, CLADDING)
    .o(-150, -250, -120, -240, 50, 140, CLADDING)
    .b(-120, -250, 0, -240, 140, CLADDING)
    .b(-10, -240, 0, -130, 140, CLADDING)
    .b(-120, -240, -110, -190, 140, CLADDING)
    .o(-120, -190, -110, -170, 50, 140, CLADDING)
    .b(-120, -170, -110, -130, 140, CLADDING)
    .b(-90, -170, -60, -160, 20, STEEL)
    .b(-170, -220, -150, -200, 40, MACHINE)
    .b(-160, -170, -140, -150, 50, STEEL)
    .b(-200, 250, -190, 300, 140, CLADDING)
    .o(-200, 300, -190, 330, 50, 140, CLADDING)
    .b(-200, 330, -190, 400, 140, CLADDING)
    .b(-460, 160, -350, 170, 90, RACK)
    .b(-310, 160, -230, 170, 90, RACK)
    .b(-440, 220, -270, 230, 90, RACK)
    .b(-480, 280, -380, 290, 90, RACK)
    .b(-340, 280, -230, 290, 90, RACK)
    .b(-440, 340, -240, 350, 90, RACK)
    .b(-200, -400, -190, -360, 140, CLADDING)
    .o(-200, -360, -190, -340, 50, 140, CLADDING)
    .b(-200, -360, -190, -340, 50, WELDED)
    .b(-200, -340, -190, -250, 140, CLADDING)
    .b(-340, -250, -300, -240, 140, CLADDING)
    .o(-300, -250, -270, -240, 50, 140, CLADDING)
    .b(-270, -250, -200, -240, 140, CLADDING)
    .b(-340, -400, -330, -320, 140, CLADDING)
    .o(-340, -320, -330, -290, 50, 140, CLADDING)
    .b(-340, -290, -330, -250, 140, CLADDING)
    .b(-300, -400, -240, -360, 48, MACHINE)
    .b(-260, -320, -220, -290, 40, MACHINE)
    .b(-480, -250, -470, -240, 140, CLADDING)
    .o(-470, -250, -440, -240, 50, 140, CLADDING)
    .b(-440, -250, -340, -240, 140, CLADDING)
    .b(-460, -340, -420, -320, 24, MACHINE)
    .b(-460, -290, -420, -270, 24, MACHINE)
    .b(-380, -170, -350, -150, 40, MACHINE)
    .b(-270, -190, -240, -170, 24, STEEL)
    .b(-310, -170, -290, -130, 50, PLASTER)
    .b(-320, -220, -290, -200, 50, MACHINE)
    .b(-240, -150, -220, -130, 50, STEEL)
    .b(-120, 250, -110, 350, 140, CLADDING)
    .b(-10, 300, 0, 400, 140, CLADDING)
    .b(-120, -350, -110, -250, 140, CLADDING)
    .b(-10, -400, 0, -300, 140, CLADDING)
    .b(-90, 310, -40, 320, 50, STEEL)
    .b(-160, 350, -140, 370, 24, METAL)
    .b(-70, 270, -50, 290, 24, WOOD)
    .b(-90, -330, -40, -320, 50, STEEL)
    .b(-60, -380, -40, -360, 24, METAL)
    .b(-170, -290, -150, -270, 24, WOOD)
    .both();

const FACTORY_SOLIDS: [Solid; FACTORY.n] = FACTORY.exact();
const FACTORY_BREAKS: [u8; FACTORY.n] = crate::geo::break_numbers(&FACTORY_SOLIDS);
crate::index_of!(FACTORY_OPEN, &FACTORY_SOLIDS, 480 * T, 400 * T, without BARRICADE);
#[cfg(feature = "fine")]
crate::fine_of!(FACTORY_FINE_OPEN, &FACTORY_SOLIDS, 480 * T, 400 * T, without BARRICADE);
const FACTORY_INDEXES: crate::geo::Indexes<'static> = crate::geo::Indexes {
    all: &FACTORY_INDEX,
    #[cfg(feature = "fine")]
    fine_all: Some(&FACTORY_FINE),
    #[cfg(not(feature = "fine"))]
    fine_all: None,
    open: &FACTORY_OPEN,
    #[cfg(feature = "fine")]
    fine_open: Some(&FACTORY_FINE_OPEN),
    #[cfg(not(feature = "fine"))]
    fine_open: None,
    unbuilt: crate::geo::unbuilt_of(&FACTORY_SOLIDS),
};
crate::index_of!(FACTORY_INDEX, &FACTORY_SOLIDS, 480 * T, 400 * T);
#[cfg(feature = "fine")]
crate::fine_of!(FACTORY_FINE, &FACTORY_SOLIDS, 480 * T, 400 * T);

const FACTORY_SPOTS: [(i32, i32); 6] = [
    tp(-380, 0),
    tp(-300, 255),
    tp(-140, 215),
    tp(-80, 0),
    tp(-400, -185),
    tp(-80, 355),
];

/// The jungle, 96 by 80 metres, of the zone game (Arena 29): thick growth
/// six metres high everywhere but where trails and clearings are cut
/// through it (the owner, 15 December: new maps large, and not of brick
/// and containers again; ways like a maze, with open places besides).
/// From the first team's end: its camp; trails north to a village on
/// stilts over a lagoon's edge, south to a temple, a pyramid of three
/// tiers, and east to a pocket before the middle; the middle, a clearing
/// with an outcrop at its heart; north of it a river with a stream and a
/// footbridge, south a ravine that winds. Every trail turns before it
/// opens on the next place, so that nobody looks far along it. The zones
/// are on the other half: A before its temple, B in its village. Written
/// by `tools/djungeln.py`.
const JUNGLE_MAP: Both = Side::new()
    .b(-390, 20, -320, 60, 120, JUNGLE)
    .b(-220, 70, -110, 80, 120, JUNGLE)
    .b(-430, 60, -320, 80, 120, JUNGLE)
    .b(-430, 80, -270, 100, 120, JUNGLE)
    .b(-230, 80, -110, 90, 120, JUNGLE)
    .b(-230, 90, -90, 150, 120, JUNGLE)
    .b(-50, 90, 0, 150, 120, JUNGLE)
    .b(-370, 100, -270, 110, 120, JUNGLE)
    .b(-370, 110, -350, 210, 120, JUNGLE)
    .b(-480, 140, -410, 210, 120, JUNGLE)
    .b(-480, 210, -460, 370, 120, JUNGLE)
    .b(-480, 370, 0, 400, 120, JUNGLE)
    .b(-480, -400, 0, -370, 120, JUNGLE)
    .b(-480, -370, -460, -210, 120, JUNGLE)
    .b(-280, 350, 0, 370, 120, JUNGLE)
    .b(-280, 320, -180, 350, 120, JUNGLE)
    .b(-210, 250, -180, 320, 120, JUNGLE)
    .b(-280, 210, -250, 280, 120, JUNGLE)
    .b(-480, -210, -410, -140, 120, JUNGLE)
    .b(-370, -210, -350, -110, 120, JUNGLE)
    .b(-310, 150, -180, 210, 120, JUNGLE)
    .b(-100, 170, -40, 200, 120, JUNGLE)
    .b(-230, -150, -90, -90, 120, JUNGLE)
    .b(-50, -220, 0, -90, 120, JUNGLE)
    .b(-480, -140, -470, 140, 120, JUNGLE)
    .b(-370, -110, -270, -100, 120, JUNGLE)
    .b(-430, -100, -270, -80, 120, JUNGLE)
    .b(-230, -90, -110, -80, 120, JUNGLE)
    .b(-430, -80, -320, -60, 120, JUNGLE)
    .b(-220, -80, -110, -30, 120, JUNGLE)
    .b(-130, 10, -110, 70, 120, JUNGLE)
    .b(-390, -60, -320, -20, 120, JUNGLE)
    .b(-220, -30, -170, 30, 120, JUNGLE)
    .b(-310, -210, -160, -150, 120, JUNGLE)
    .b(-260, -220, -160, -210, 120, JUNGLE)
    .b(-260, -250, -200, -220, 120, JUNGLE)
    .b(-110, -240, 0, -220, 120, JUNGLE)
    .b(-110, -300, -40, -240, 120, JUNGLE)
    .b(-260, -340, -150, -290, 120, JUNGLE)
    .b(-260, -370, 0, -340, 120, JUNGLE)
    .b(-450, 20, -430, 40, 24, WOOD)
    .b(-455, -40, -435, -30, 20, WOOD)
    .b(-290, -40, -250, 40, 50, ROCK)
    .b(-170, 10, -150, 40, 70, LEAVES)
    .b(-320, 60, -300, 80, 70, LEAVES)
    .b(-250, -80, -220, -60, 70, LEAVES)
    .b(-30, -30, 0, 30, 50, ROCK)
    .b(-90, -10, -50, 10, 50, SANDSTONE)
    .b(-80, 50, -40, 60, 20, WOOD)
    .b(-110, -70, -90, -50, 70, LEAVES)
    .b(-440, 310, -436, 314, 46, WOOD)
    .b(-394, 310, -390, 314, 46, WOOD)
    .b(-440, 346, -436, 350, 46, WOOD)
    .b(-394, 346, -390, 350, 46, WOOD)
    .o(-440, 310, -390, 350, 46, 50, WOOD)
    .o(-440, 348, -390, 350, 50, 90, WOOD)
    .o(-440, 310, -438, 348, 50, 90, WOOD)
    .o(-443, 307, -387, 353, 90, 106, HAY)
    .b(-350, 310, -346, 314, 46, WOOD)
    .b(-304, 310, -300, 314, 46, WOOD)
    .b(-350, 346, -346, 350, 46, WOOD)
    .b(-304, 346, -300, 350, 46, WOOD)
    .o(-350, 310, -300, 350, 46, 50, WOOD)
    .o(-350, 348, -300, 350, 50, 90, WOOD)
    .o(-302, 310, -300, 348, 50, 90, WOOD)
    .o(-353, 307, -297, 353, 90, 106, HAY)
    .b(-330, 230, -326, 234, 46, WOOD)
    .b(-284, 230, -280, 234, 46, WOOD)
    .b(-330, 266, -326, 270, 46, WOOD)
    .b(-284, 266, -280, 270, 46, WOOD)
    .o(-330, 230, -280, 270, 46, 50, WOOD)
    .o(-330, 268, -325, 270, 50, 90, WOOD)
    .o(-310, 268, -280, 270, 50, 90, WOOD)
    .o(-282, 230, -280, 268, 50, 90, WOOD)
    .o(-333, 227, -277, 273, 90, 106, HAY)
    .o(-390, 330, -350, 345, 46, 50, WOOD)
    .o(-325, 270, -310, 310, 46, 50, WOOD)
    .stair(0, -330, 234, 266, 0, 10, WOOD)
    .b(-420, 240, -395, 270, 70, LEAVES)
    .b(-250, 240, -230, 280, 70, LEAVES)
    .b(-460, 240, -440, 260, 24, ROCK)
    .b(-440, 285, -420, 295, 40, WOOD)
    .b(-365, 285, -345, 295, 36, WOOD)
    .b(-430, -350, -310, -270, 24, SANDSTONE)
    .o(-410, -340, -330, -280, 24, 48, SANDSTONE)
    .o(-390, -330, -350, -290, 48, 72, SANDSTONE)
    .b(-440, -240, -400, -230, 50, SANDSTONE)
    .b(-340, -240, -310, -230, 50, SANDSTONE)
    .b(-378, -242, -362, -228, 60, SANDSTONE)
    .b(-380, -265, -360, -260, 20, SANDSTONE)
    .b(-290, -350, -280, -320, 24, SANDSTONE)
    .b(-295, -285, -275, -245, 90, SANDSTONE)
    .b(-240, -290, -220, -270, 70, LEAVES)
    .b(-180, 270, -110, 300, 1, WATER)
    .b(-80, 270, -30, 300, 1, WATER)
    .b(-60, 300, -30, 350, 1, WATER)
    .b(-110, 265, -80, 305, 6, WOOD)
    .b(-150, 220, -120, 290, 50, ROCK)
    .b(-30, 310, 0, 325, 50, ROCK)
    .b(-160, 310, -130, 330, 70, LEAVES)
    .b(-100, -200, -70, -180, 50, ROCK)
    .b(-150, -270, -130, -250, 24, ROCK)
    .both();

const JUNGLE_SOLIDS: [Solid; JUNGLE_MAP.n] = JUNGLE_MAP.exact();
crate::index_of!(JUNGLE_INDEX, &JUNGLE_SOLIDS, 480 * T, 400 * T);
#[cfg(feature = "fine")]
crate::fine_of!(JUNGLE_FINE, &JUNGLE_SOLIDS, 480 * T, 400 * T);

const JUNGLE_SPOTS: [(i32, i32); 6] = [
    tp(-300, -60),
    tp(-380, 290),
    tp(-330, -220),
    tp(-70, 30),
    tp(-90, 240),
    tp(-130, -320),
];

/// The archipelago, 88 by 60 metres, of the game of the flag (Arena 31):
/// the sea a hand deep everywhere between islands of granite a metre,
/// two and three metres up, under thickets of pines. Each one begins on
/// its home island in the west, and has three ways to the flag on its
/// skerry in the middle, in a ring of four cairns: the sound north, in
/// the water and through a cave under the ridge of the middle island;
/// over the middle island past its red cottage and down a stair to the
/// bay; and the jetty south into the red boathouse, out of it by its
/// other door. Slabs south of the jetty go round the boathouse by the
/// sound east of them. Written by `tools/skargarden.py`, from the first
/// one's end.
const ARCHIPELAGO: Both = Side::new()
    // ---- (from tools/skargarden.py: begin)
    .b(-360, 40, -320, 60, 20, GRANITE)
    .b(-420, 20, -340, 40, 20, GRANITE)
    .b(-420, -20, -280, 20, 20, GRANITE)
    .b(-420, -40, -320, -20, 20, GRANITE)
    .b(-360, -60, -340, -40, 20, GRANITE)
    .b(-300, -160, -200, -140, 20, GRANITE)
    .b(-300, -180, -180, -160, 20, GRANITE)
    .b(-300, -200, -260, -180, 20, GRANITE)
    .b(-240, -200, -180, -180, 20, GRANITE)
    .b(-320, -220, -220, -200, 20, GRANITE)
    .b(-260, 40, -240, 80, 40, GRANITE)
    .b(-260, 100, -180, 120, 40, GRANITE)
    .b(-260, 80, -140, 100, 40, GRANITE)
    .b(-260, -20, -240, 20, 40, GRANITE)
    .b(-220, -40, -160, 80, 40, GRANITE)
    .b(-280, 20, -240, 40, 40, GRANITE)
    .b(-280, -60, -160, -40, 40, GRANITE)
    .b(-260, 180, -200, 240, 60, GRANITE)
    .b(-260, 120, -180, 140, 60, GRANITE)
    .b(-300, 80, -280, 100, 90, GRANITE)
    .b(-80, 60, -60, 100, 90, GRANITE)
    .b(-240, -40, -220, 40, 90, GRANITE)
    .b(-260, -200, -240, -180, 90, GRANITE)
    .b(-440, 40, -360, 60, 120, PINES)
    .b(-340, 20, -280, 40, 120, PINES)
    .b(-40, 60, 0, 100, 120, PINES)
    .b(-60, 100, 0, 180, 120, PINES)
    .b(-440, 180, -260, 240, 120, PINES)
    .b(-80, 180, 0, 200, 120, PINES)
    .b(-100, 200, 0, 220, 120, PINES)
    .b(-440, 60, -320, 180, 120, PINES)
    .b(-440, 240, 0, 260, 120, PINES)
    .b(-440, -260, 0, -220, 120, PINES)
    .b(-440, -140, -260, -120, 120, PINES)
    .b(-200, 220, 0, 240, 120, PINES)
    .b(-100, -200, 0, -160, 120, PINES)
    .b(-200, 180, -180, 200, 120, PINES)
    .b(-80, -160, 0, -120, 120, PINES)
    .b(-440, -220, -320, -200, 120, PINES)
    .b(-140, 140, -80, 180, 120, PINES)
    .b(-60, -120, 0, -100, 120, PINES)
    .b(-280, 40, -260, 140, 120, PINES)
    .b(-180, 100, -120, 120, 120, PINES)
    .b(-40, -100, 0, -80, 120, PINES)
    .b(-240, 40, -220, 80, 120, PINES)
    .b(-160, 40, -100, 80, 120, PINES)
    .b(-440, -120, -360, -40, 120, PINES)
    .b(-340, -60, -280, -40, 120, PINES)
    .b(-160, -60, -120, 40, 120, PINES)
    .b(-320, -40, -240, -20, 120, PINES)
    .b(-340, -80, -160, -60, 120, PINES)
    .b(-220, -140, -160, -120, 120, PINES)
    .b(-440, -200, -300, -140, 120, PINES)
    .b(-200, -160, -140, -140, 120, PINES)
    .b(-180, -180, -140, -160, 120, PINES)
    .b(-220, -220, -180, -200, 120, PINES)
    .b(-120, -220, 0, -200, 120, PINES)
    .o(-260, 140, -180, 180, 44, 60, GRANITE)
    .b(-40, -20, 0, 20, 6, GRANITE)
    .b(-60, 20, 0, 40, 3, GRANITE)
    .b(-60, -40, 0, -20, 3, GRANITE)
    .b(-60, -20, -40, 20, 3, GRANITE)
    .b(-440, 260, 0, 300, 72, PINES)
    .b(-440, -300, 0, -260, 72, PINES)
    .ramp(1, -320, 40, 60, 0, 20)
    .ramp(0, -260, -20, 20, 20, 20)
    .stair(2, -60, -360, -340, 10, 2, WOOD)
    .b(-360, -100, -340, -70, 10, WOOD)
    .b(-340, -100, -160, -80, 10, WOOD)
    .stair(2, -100, -240, -220, 0, 2, WOOD)
    .ramp(3, -140, -260, -220, 0, 20)
    .ramp(1, -180, -200, -180, 0, 20)
    .o(-420, 20, -400, 40, 20, 60, FALU)
    .o(-220, 20, -205, 22, 40, 92, FALU)
    .o(-190, 20, -170, 22, 40, 92, FALU)
    .o(-220, 63, -200, 65, 40, 92, FALU)
    .o(-185, 63, -170, 65, 40, 92, FALU)
    .o(-220, 22, -218, 63, 40, 92, FALU)
    .o(-172, 22, -170, 63, 40, 92, FALU)
    .o(-223, 17, -167, 68, 92, 100, ROOF)
    .o(-220, 20, -218, 22, 40, 92, PLASTER)
    .o(-172, 20, -170, 22, 40, 92, PLASTER)
    .o(-220, 63, -218, 65, 40, 92, PLASTER)
    .o(-172, 63, -170, 65, 40, 92, PLASTER)
    .ramp(2, 120, -260, -220, 40, 20)
    .stair(1, -140, 80, 100, 0, 8, WOOD)
    .stair(1, -200, 200, 220, 0, 12, WOOD)
    .b(-160, -120, -80, -60, 10, WOOD)
    .o(-160, -120, -80, -118, 10, 70, FALU)
    .o(-160, -80, -158, -60, 10, 70, FALU)
    .o(-82, -118, -80, -60, 10, 70, FALU)
    .o(-158, -62, -120, -60, 10, 70, FALU)
    .o(-100, -62, -82, -60, 10, 70, FALU)
    .o(-163, -123, -77, -57, 70, 88, ROOF)
    .o(-160, -120, -158, -118, 10, 70, PLASTER)
    .o(-82, -120, -80, -118, 10, 70, PLASTER)
    .o(-160, -62, -158, -60, 10, 70, PLASTER)
    .o(-82, -62, -80, -60, 10, 70, PLASTER)
    .o(-140, -118, -100, -108, 10, 16, WOOD)
    .o(-136, -79, -120, -62, 10, 52, WOOD)
    .o(-160, -118, -158, -80, 50, 70, FALU)
    .o(-120, -62, -100, -60, 50, 70, FALU)
    .stair(3, -60, -120, -100, 0, 2, WOOD)
    .b(-30, 15, -15, 30, 48, GRANITE)
    .b(-30, -30, -15, -15, 48, GRANITE)
    // ---- (from tools/skargarden.py: end)
    .both();

const ARCHIPELAGO_SOLIDS: [Solid; ARCHIPELAGO.n] = ARCHIPELAGO.exact();
crate::index_of!(ARCHIPELAGO_INDEX, &ARCHIPELAGO_SOLIDS, 440 * T, 300 * T);
#[cfg(feature = "fine")]
crate::fine_of!(ARCHIPELAGO_FINE, &ARCHIPELAGO_SOLIDS, 440 * T, 300 * T);

/// The cairns about the flag, which the page draws as piles of stones.
const ARCHIPELAGO_PROPS: [Prop; 4] = [
    // ---- (props from tools/skargarden.py: begin)
    Prop {
        kind: prop::CAIRN,
        first: 278,
        solids: 1,
        along_x: true,
        tint: 0,
    },
    Prop {
        kind: prop::CAIRN,
        first: 279,
        solids: 1,
        along_x: true,
        tint: 0,
    },
    Prop {
        kind: prop::CAIRN,
        first: 280,
        solids: 1,
        along_x: true,
        tint: 0,
    },
    Prop {
        kind: prop::CAIRN,
        first: 281,
        solids: 1,
        along_x: true,
        tint: 0,
    },
    // ---- (props from tools/skargarden.py: end)
];

// The home island, the slabs south of the jetty, the middle island
// west of its cottage, the sound before the cave, the bay, and before
// the boathouse's door to the middle.
const ARCHIPELAGO_SPOTS: [(i32, i32); 6] = [
    tp(-380, 0),
    tp(-230, -190),
    tp(-250, 90),
    tp(-290, 160),
    tp(-140, 190),
    tp(-110, -40),
];

/// The games of the first maps, and of those of the zone game.
const OUT_ONLY: u8 = 1 << crate::mode::OUT;
const ZONES_ONLY: u8 = 1 << crate::mode::ZONES;
const LAST_ONLY: u8 = 1 << crate::mode::LAST;

/// The theme of a map on the snow (`Map::theme`, Arena 30): its bikes
/// are skis (`weapons::SKIS`).
pub const SNOW_THEME: u8 = 10;
/// The theme of a map on the sea (`Map::theme`, Arena 31): its floor is
/// the sea a hand deep, and its slopes are of granite.
pub const SEA_THEME: u8 = 11;
const FLAG_ONLY: u8 = 1 << crate::mode::FLAG;
const RACE_ONLY: u8 = 1 << crate::mode::RACE;
/// The light of Virveln (Arena 32): a summer's evening at the speedway,
/// the sun low in the west and the floodlights on.
pub const RACE_THEME: u8 = 12;
/// The light of Lavinen (Arena 33): the polar twilight on a mountain in
/// the snow, the sun just under the horizon in the south and the sky
/// pink and violet over it.
pub const SKI_THEME: u8 = 13;

/// Every map, in the order matches go through them: those of the game
/// that is played, each in turn.
pub const MAPS: [Map; 10] = [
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
        breaks: &CANAL_BREAKS,
        unbuilt: crate::geo::unbuilt_of(&CANAL_SOLIDS),
        indexes: Some(&CANAL_INDEXES),
        track: None,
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
        breaks: &YARD_BREAKS,
        unbuilt: crate::geo::unbuilt_of(&YARD_SOLIDS),
        indexes: Some(&YARD_INDEXES),
        track: None,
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
        breaks: &[],
        unbuilt: 0,
        indexes: None,
        track: None,
    },
    // In the game of the flag the first zone's middle is where the flag
    // stands, and each start's place to buy is where its player brings
    // the flag (Arena 26).
    Map {
        name: "Gården",
        hx: 260 * T,
        hy: 170 * T,
        solids: &GARDEN_SOLIDS,
        index: &GARDEN_INDEX,
        #[cfg(feature = "fine")]
        fine: &GARDEN_FINE,
        spawns: [
            tp(-240, -40),
            tp(-230, -20),
            tp(-245, 0),
            tp(-230, 20),
            tp(-240, 40),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-260 * T, -70 * T, -205 * T, 70 * T),
        spots: &GARDEN_SPOTS,
        zones: [(0, 0), (0, 0)],
        theme: 6,
        games: FLAG_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
        breaks: &[],
        unbuilt: 0,
        indexes: None,
        track: None,
    },
    Map {
        name: "Fabriken",
        hx: 480 * T,
        hy: 400 * T,
        solids: &FACTORY_SOLIDS,
        index: &FACTORY_INDEX,
        #[cfg(feature = "fine")]
        fine: &FACTORY_FINE,
        spawns: [
            tp(-450, -50),
            tp(-435, -25),
            tp(-455, 0),
            tp(-435, 25),
            tp(-450, 50),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-480 * T, -90 * T, -410 * T, 90 * T),
        spots: &FACTORY_SPOTS,
        zones: [tp(90, -40), tp(40, 80)],
        theme: 8,
        games: OUT_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
        breaks: &FACTORY_BREAKS,
        unbuilt: crate::geo::unbuilt_of(&FACTORY_SOLIDS),
        indexes: Some(&FACTORY_INDEXES),
        track: None,
    },
    Map {
        name: "Djungeln",
        hx: 480 * T,
        hy: 400 * T,
        solids: &JUNGLE_SOLIDS,
        index: &JUNGLE_INDEX,
        #[cfg(feature = "fine")]
        fine: &JUNGLE_FINE,
        spawns: [
            tp(-420, -45),
            tp(-440, -20),
            tp(-455, 5),
            tp(-420, 15),
            tp(-415, 45),
        ],
        spawn_z: 0,
        facing: 16_384,
        buy: (-470 * T, -60 * T, -390 * T, 60 * T),
        spots: &JUNGLE_SPOTS,
        zones: [tp(355, 255), tp(370, -290)],
        theme: 9,
        games: ZONES_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
        breaks: &[],
        unbuilt: 0,
        indexes: None,
        track: None,
    },
    Map {
        name: "Fjället",
        hx: crate::fjallet::HALF * T,
        hy: crate::fjallet::HALF * T,
        solids: crate::fjallet::FJALLET.solids(),
        index: &crate::fjallet::FJALLET_INDEX,
        #[cfg(feature = "fine")]
        fine: &crate::fjallet::FJALLET_FINE,
        // (Nobody starts at a team's place on this ground, nor has a zone, but
        // the tests throw grenades from them: on the piste in the valley, and
        // its mirror before the tunnel.)
        spawns: [(210 * T, -30 * T); 5],
        spawn_z: 0,
        facing: 0,
        buy: (0, 0, 0, 0),
        spots: &[],
        zones: [(210 * T, -30 * T), (-210 * T, 30 * T)],
        theme: SNOW_THEME,
        games: LAST_ONLY,
        wake: &crate::fjallet::FJALLET_WAKE,
        loot: crate::fjallet::FJALLET.loot(),
        props: crate::fjallet::FJALLET.props(),
        bikes: &crate::fjallet::FJALLET_SKIS,
        breaks: &[],
        unbuilt: 0,
        indexes: None,
        track: None,
    },
    Map {
        name: "Skärgården",
        hx: 440 * T,
        hy: 300 * T,
        solids: &ARCHIPELAGO_SOLIDS,
        index: &ARCHIPELAGO_INDEX,
        #[cfg(feature = "fine")]
        fine: &ARCHIPELAGO_FINE,
        // On the home island, a metre up.
        spawns: [
            tp(-390, -25),
            tp(-365, 25),
            tp(-405, 0),
            tp(-365, -25),
            tp(-385, 5),
        ],
        spawn_z: M,
        facing: 16_384,
        buy: (-440 * T, -60 * T, -340 * T, 60 * T),
        spots: &ARCHIPELAGO_SPOTS,
        zones: [(0, 0), (0, 0)],
        theme: SEA_THEME,
        games: FLAG_ONLY,
        wake: &[],
        loot: &[],
        props: &ARCHIPELAGO_PROPS,
        bikes: &[],
        breaks: &[],
        unbuilt: 0,
        indexes: None,
        track: None,
    },
    Map {
        name: "Virveln",
        hx: crate::virveln::HALF_X * T,
        hy: crate::virveln::HALF_Y * T,
        solids: &crate::virveln::VIRVELN_SOLIDS,
        index: &crate::virveln::VIRVELN_INDEX,
        #[cfg(feature = "fine")]
        fine: &crate::virveln::VIRVELN_FINE,
        spawns: [crate::virveln::GRID[0]; 5],
        spawn_z: 0,
        facing: 16_384,
        buy: (0, 0, 0, 0),
        spots: &[],
        zones: [(0, 0); 2],
        theme: RACE_THEME,
        games: RACE_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
        breaks: &[],
        unbuilt: 0,
        indexes: None,
        track: Some(&crate::virveln::TRACK),
    },
    Map {
        name: "Lavinen",
        hx: crate::lavinen::HALF_X * T,
        hy: crate::lavinen::HALF_Y * T,
        solids: &crate::lavinen::LAVINEN_SOLIDS,
        index: &crate::lavinen::LAVINEN_INDEX,
        #[cfg(feature = "fine")]
        fine: &crate::lavinen::LAVINEN_FINE,
        spawns: [crate::lavinen::GRID[0]; 5],
        spawn_z: 0,
        facing: 16_384,
        buy: (0, 0, 0, 0),
        spots: &[],
        zones: [(0, 0); 2],
        theme: SKI_THEME,
        games: RACE_ONLY,
        wake: &[],
        loot: &[],
        props: &[],
        bikes: &[],
        breaks: &[],
        unbuilt: 0,
        indexes: None,
        track: Some(&crate::lavinen::TRACK),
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

/// The map a room that comes to `game` from another opens on: the one in the
/// new dress, where the game has one, and else the next after `k`.
pub fn opens_on(game: u8, k: u8) -> u8 {
    for_game(game)
        .find(|&j| [SEA_THEME, SNOW_THEME].contains(&MAPS[usize::from(j)].theme))
        .unwrap_or_else(|| next_for(game, k))
}

/// The maps `game` is played on, in order.
pub fn for_game(game: u8) -> impl Iterator<Item = u8> {
    (0..MAPS.len() as u8).filter(move |&k| MAPS[usize::from(k)].plays(game))
}

/// Map `k`, wrapping.
pub fn get(k: u8) -> &'static Map {
    &MAPS[usize::from(k) % MAPS.len()]
}
