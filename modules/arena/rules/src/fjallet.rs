//! Fjället: the second ground of the game where the last one standing
//! wins ([`crate::mode::LAST`], Arena 30). A mountain 120 metres square
//! in snow, in three steps: the valley in the south, with a frozen lake,
//! cabins, a car park and the cable car's lower station; a plateau three
//! and a half metres up behind a cliff, with the mountain hotel, a lookout
//! tower and a shed where skis are hired; and the summit seven metres up
//! in the north east, with the upper station and a hut. Ski slopes and
//! wooden stairs go up from each step to the next, and the cable car's
//! cable goes from station to station over two pylons, three cabins
//! hanging on it. Firs and banks of snow all over.
//!
//! Built as Staden is ([`crate::byn::Free`]), lengths along the floor in
//! tenths of a metre and heights in twentieths.

use crate::byn::{at, at_z, At, Free, Gap, Spot, DOOR, T, Z};
use crate::maps::look::*;

/// Half the floor's side, in tenths of a metre.
pub const HALF: i32 = 600;

/// How high the plateau and the summit stand, in twentieths: three and a
/// half and seven metres.
pub const PLATEAU: i32 = 70;
pub const SUMMIT: i32 = 140;
/// The cliff's face between the valley and the plateau, on y; the
/// summit's faces, on x and on y.
const EDGE: i32 = 60;
const SUMMIT_X: i32 = 60;
const SUMMIT_Y: i32 = 300;

/// The cable car's cable: along x = [`CABLE_X`], from its lower end over
/// the valley station to its upper end over the summit's, rising all the
/// way.
// (Between the lattice of places of the ways, a figure's walk is never
// led onto it: `crate::ways::lattice`.)
const CABLE_X: i32 = 480;
const CABLE_Y0: i32 = -395;
const CABLE_Z0: i32 = 130;
const CABLE_Y1: i32 = 429;
const CABLE_Z1: i32 = 260;

/// How high the cable is over `y`, in twentieths.
const fn cable_z(y: i32) -> i32 {
    CABLE_Z0 + (CABLE_Z1 - CABLE_Z0) * (y - CABLE_Y0) / (CABLE_Y1 - CABLE_Y0)
}

const VALLEY: At = at(0, 0, 0);

/// The sunken yard's north side, where its stair comes up on the plateau.
const YARD_Y: i32 = 300;

/// The footbridge over the piste: its deck from x [`BRIDGE_X0`] to
/// [`BRIDGE_X1`], across y from [`BRIDGE_Y0`] to [`BRIDGE_Y1`].
const BRIDGE_X0: i32 = 80;
const BRIDGE_X1: i32 = 280;
const BRIDGE_Y0: i32 = -462;
const BRIDGE_Y1: i32 = -438;

impl Free {
    /// A cabin, 7 by 6 metres and 2.8 high, of boards: the door towards −y, a window
    /// in each side, a flat roof and a ridge over it, and inside a table
    /// and a bench to stand behind.
    pub(crate) const fn cabin(self, a: At) -> Free {
        let w = WOOD;
        let side: [Gap; 1] = [(-6, 6, 18, 44)];
        self.wall_x(a, -35, 35, -30, -27, 0, 56, &[DOOR], w)
            .ob(a, -35, 27, 35, 30, 0, 56, w)
            .wall_y(a, -27, 27, -35, -32, 0, 56, &side, w)
            .wall_y(a, -27, 27, 32, 35, 0, 56, &side, w)
            .ob(a, -38, -33, 38, 33, 56, 60, ROOF)
            // (The ridge's top 4.2 m up, well over the plateau's height,
            // where the ways look for places nobody would get to.)
            .ob(a, -38, -12, 38, 12, 60, 84, ROOF)
            // (A metre and a half from the walls each way, or against
            // them: no way narrower than a figure goes through.)
            .ob(a, -17, 15, -2, 27, 0, 15, WOOD)
            .ob(a, 20, -12, 32, 27, 0, 12, WOOD)
            .mark(a, 0, -45, 0)
            .mark(a, 0, -12, 0)
            .mark(a, -10, 6, 0)
            .cache(a, -10, 17, 15, false)
    }

    /// A station of the cable car, 20 by 12 metres: a hall open towards
    /// +y, where the cabins come in, with a door in the back wall and a
    /// window in each side; a cabin standing in it, and a counter.
    pub(crate) const fn station(self, a: At) -> Free {
        let w = WOOD;
        let front: [Gap; 1] = [(-60, 60, 0, 60)];
        let side: [Gap; 2] = [(-36, -24, 18, 44), (24, 36, 18, 44)];
        // (Its roof at 4.5 m: not where the ways look for places at the
        // plateau's height, which nobody gets to.)
        self.wall_x(a, -100, 100, -60, -57, 0, 90, &[DOOR], w)
            .wall_x(a, -100, 100, 57, 60, 0, 90, &front, w)
            .wall_y(a, -57, 57, -100, -97, 0, 90, &side, w)
            .wall_y(a, -57, 57, 97, 100, 0, 90, &side, w)
            .ob(a, -105, -65, 105, 65, 90, 96, ROOF)
            .ob(a, -10, -12, 10, 12, 0, 44, GONDOLA)
            .ob(a, -80, -57, -50, -45, 0, 18, WOOD)
            .mark(a, -40, 80, 0)
            .mark(a, 0, 30, 0)
            .mark(a, 0, -40, 0)
            .mark(a, -60, -20, 0)
            .mark(a, 60, -20, 0)
            .mark(a, 0, -80, 0)
            .cache(a, -65, -51, 18, true)
            .cache(a, 60, 30, 0, false)
    }

    /// The cable car's cable, in lengths of six metres, each from the
    /// height of the cable at its lower end to that at its upper end
    /// (the page draws each as the cable rising along it).
    pub(crate) const fn cable(mut self) -> Free {
        let mut y = CABLE_Y0;
        while y < CABLE_Y1 {
            let ye = if y + 60 < CABLE_Y1 { y + 60 } else { CABLE_Y1 };
            self = self.o(
                CABLE_X - 1,
                y,
                CABLE_X + 1,
                ye,
                cable_z(y),
                cable_z(ye) + 3,
                CABLE,
            );
            y = ye;
        }
        self
    }

    /// A post that holds the cable over `y`, standing on ground `z`
    /// twentieths up, and a short arm across it under the cable.
    pub(crate) const fn pylon(self, y: i32, z: i32) -> Free {
        // (The arm on the post's top, as wide along y as the post: two
        // boxes one into the other leave a slit of light between them.)
        let top = cable_z(y);
        self.o(CABLE_X - 4, y - 4, CABLE_X + 4, y + 4, z, top - 6, STEEL)
            .o(CABLE_X - 8, y - 4, CABLE_X + 8, y + 4, top - 6, top, STEEL)
    }

    /// A cabin of the cable car hanging on the cable over `y`, by a rod.
    pub(crate) const fn gondola(self, y: i32) -> Free {
        let c = cable_z(y);
        self.o(
            CABLE_X - 10,
            y - 12,
            CABLE_X + 10,
            y + 12,
            c - 60,
            c - 16,
            GONDOLA,
        )
        .o(CABLE_X - 2, y - 4, CABLE_X + 2, y + 4, c - 18, c + 2, STEEL)
    }

    /// A railing of boards along the footbridge's side from y `y` a tenth
    /// of a metre across: a post every two metres up from its deck, and
    /// a rail over them a metre up.
    pub(crate) const fn railing(mut self, y: i32) -> Free {
        let mut x = BRIDGE_X0;
        while x < BRIDGE_X1 {
            self = self.o(x, y, x + 1, y + 1, 60, 78, WOOD);
            x += 20;
        }
        self.o(BRIDGE_X1 - 1, y, BRIDGE_X1, y + 1, 60, 78, WOOD).o(
            BRIDGE_X0,
            y,
            BRIDGE_X1,
            y + 1,
            78,
            80,
            WOOD,
        )
    }

    /// A bank of snow from (`x0`, `y0`) to (`x1`, `y1`), `h` twentieths
    /// high, on ground `z` up.
    pub(crate) const fn bank(self, x0: i32, y0: i32, x1: i32, y1: i32, z: i32, h: i32) -> Free {
        self.o(x0, y0, x1, y1, z, z + h, SNOW)
    }
}

/// The mountain.
pub const FJALLET: Free = Free::new()
    // The rock about it all, outside the floor: lower in the south.
    .b(-620, -620, 620, -600, 160, ROCK)
    .b(-620, -600, -600, 620, 240, ROCK)
    .b(600, -600, 620, 620, 240, ROCK)
    .b(-620, 600, 620, 620, 240, ROCK)
    // The plateau's rock and the summit's, under snow, but for the tunnel
    // and the yard it comes out in; and the firs, everywhere but where
    // they are cut (`tools/fjallet.py`).
    // ---- (from tools/fjallet.py: begin)
    .b(-600, 60, -230, 100, 66, ROCK)
    .o(-600, 60, -230, 100, 66, 70, SNOW)
    .b(-600, 100, -350, 180, 66, ROCK)
    .o(-600, 100, -350, 180, 66, 70, SNOW)
    .b(-600, 180, -360, 300, 66, ROCK)
    .o(-600, 180, -360, 300, 66, 70, SNOW)
    .b(-600, 300, 600, 600, 66, ROCK)
    .o(-600, 300, 600, 600, 66, 70, SNOW)
    .b(-310, 140, 600, 180, 66, ROCK)
    .o(-310, 140, 600, 180, 66, 70, SNOW)
    .b(-190, 60, 600, 140, 66, ROCK)
    .o(-190, 60, 600, 140, 66, 70, SNOW)
    .b(-180, 180, 600, 300, 66, ROCK)
    .o(-180, 180, 600, 300, 66, 70, SNOW)
    .o(-350, 100, -190, 140, 60, 66, ROCK)
    .o(-350, 100, -190, 140, 66, 70, SNOW)
    .o(-350, 140, -310, 180, 60, 66, ROCK)
    .o(-350, 140, -310, 180, 66, 70, SNOW)
    .o(-230, 60, -190, 100, 60, 66, ROCK)
    .o(-230, 60, -190, 100, 66, 70, SNOW)
    .o(60, 300, 600, 600, 66, 136, ROCK)
    .o(60, 300, 600, 600, 136, 140, SNOW)
    .b(-600, -360, -300, -300, 120, FIRS)
    .b(-600, -300, -480, -240, 120, FIRS)
    .b(-420, -240, -240, -180, 120, FIRS)
    .b(-420, -180, -180, -120, 120, FIRS)
    .b(-420, -120, -240, -60, 120, FIRS)
    .b(-420, -60, -360, 60, 120, FIRS)
    .b(-300, -600, -180, -480, 120, FIRS)
    .b(-240, -480, 0, -420, 120, FIRS)
    .b(-240, -420, -120, -300, 120, FIRS)
    .b(-180, -300, -120, -240, 120, FIRS)
    .b(-180, 0, 120, 60, 120, FIRS)
    .b(-120, -600, 120, -540, 120, FIRS)
    .b(-120, -60, 60, 0, 120, FIRS)
    .b(-60, -240, 120, -180, 120, FIRS)
    .b(0, -420, 120, -360, 120, FIRS)
    .b(60, -540, 120, -480, 120, FIRS)
    .b(60, -360, 120, -300, 120, FIRS)
    .b(60, -180, 120, -60, 120, FIRS)
    .b(240, -420, 300, -180, 120, FIRS)
    .b(240, -180, 420, -120, 120, FIRS)
    .b(240, -120, 360, -60, 120, FIRS)
    .b(240, -60, 420, 60, 120, FIRS)
    .b(480, -360, 540, -240, 120, FIRS)
    .b(480, -60, 600, 60, 120, FIRS)
    .b(540, -180, 600, -60, 120, FIRS)
    .o(-600, 60, -540, 180, 70, 190, FIRS)
    .o(-600, 480, -300, 600, 70, 190, FIRS)
    .o(-540, 240, -360, 300, 70, 190, FIRS)
    .o(-480, 120, -180, 180, 70, 190, FIRS)
    .o(-480, 180, -360, 240, 70, 190, FIRS)
    .o(-420, 60, -180, 120, 70, 190, FIRS)
    .o(-300, 360, -60, 420, 70, 190, FIRS)
    .o(-240, 420, -120, 480, 70, 190, FIRS)
    .o(-180, 240, -120, 300, 70, 190, FIRS)
    .o(-180, 300, 0, 360, 70, 190, FIRS)
    .o(-180, 480, -120, 540, 70, 190, FIRS)
    .o(-120, 180, -60, 240, 70, 190, FIRS)
    .o(-60, 480, 60, 600, 70, 190, FIRS)
    .o(0, 60, 120, 120, 70, 190, FIRS)
    .o(0, 180, 120, 240, 70, 190, FIRS)
    .o(60, 240, 120, 300, 70, 190, FIRS)
    .o(240, 240, 360, 300, 70, 190, FIRS)
    .o(420, 180, 480, 240, 70, 190, FIRS)
    .o(540, 60, 600, 180, 70, 190, FIRS)
    .o(60, 300, 120, 420, 140, 260, FIRS)
    .o(60, 480, 120, 600, 140, 260, FIRS)
    .o(240, 300, 420, 360, 140, 260, FIRS)
    .o(240, 420, 300, 540, 140, 260, FIRS)
    .o(240, 540, 360, 600, 140, 260, FIRS)
    .o(360, 360, 420, 420, 140, 260, FIRS)
    .o(540, 360, 600, 420, 140, 260, FIRS)
    // ---- (from tools/fjallet.py: end)
    // ---- the slopes and stairs up: from the valley to the plateau the
    // piste's slope, one in the west and a stair under the cable; from the
    // plateau to the summit the piste's slope, one on its west face and a
    // stair at its east end; and the stair up out of the sunken yard.
    .ramp(2, EDGE, 120, 240, 0, PLATEAU)
    .ramp(2, EDGE, -540, -420, 0, PLATEAU)
    .stair(VALLEY, 2, EDGE, 420, 480, 0, 14, WOOD)
    .ramp(2, SUMMIT_Y, 120, 240, PLATEAU, PLATEAU)
    .ramp(0, SUMMIT_X, 420, 480, PLATEAU, PLATEAU)
    .stair(VALLEY, 2, SUMMIT_Y, 540, 570, PLATEAU, 14, WOOD)
    .stair(VALLEY, 2, YARD_Y, -220, -180, 0, 14, WOOD)
    .mark(VALLEY, 180, -20, 0)
    .mark(VALLEY, 180, 70, PLATEAU)
    .mark(VALLEY, -480, -20, 0)
    .mark(VALLEY, -480, 70, PLATEAU)
    .mark(VALLEY, 450, -20, 0)
    .mark(VALLEY, 450, 70, PLATEAU)
    .mark(VALLEY, 180, 220, PLATEAU)
    .mark(VALLEY, 180, 310, SUMMIT)
    .mark(VALLEY, -20, 450, PLATEAU)
    .mark(VALLEY, 70, 450, SUMMIT)
    .mark(VALLEY, 555, 220, PLATEAU)
    .mark(VALLEY, 555, 310, SUMMIT)
    .mark(VALLEY, -200, 220, 0)
    .mark(VALLEY, -200, 310, PLATEAU)
    // The tunnel: before its mouth in the cliff, along it, and where it
    // comes out in the yard.
    .mark(VALLEY, -210, 30, 0)
    .mark(VALLEY, -210, 120, 0)
    .mark(VALLEY, -270, 120, 0)
    .mark(VALLEY, -330, 120, 0)
    .mark(VALLEY, -330, 200, 0)
    // ---- the footbridge over the piste in the valley: a stair up each
    // side, its deck three metres up on two piers, and a railing along
    // each side of it.
    .stair(VALLEY, 0, BRIDGE_X0, BRIDGE_Y0, BRIDGE_Y1, 0, 12, WOOD)
    .stair(VALLEY, 1, BRIDGE_X1, BRIDGE_Y0, BRIDGE_Y1, 0, 12, WOOD)
    .o(BRIDGE_X0, BRIDGE_Y0, BRIDGE_X1, BRIDGE_Y1, 55, 60, WOOD)
    // (Its piers in two posts each, at its sides: the way under it, along
    // the lattice of the bots' places, goes between them.)
    .o(100, BRIDGE_Y0, 110, BRIDGE_Y0 + 3, 0, 55, WOOD)
    .o(100, BRIDGE_Y1 - 3, 110, BRIDGE_Y1, 0, 55, WOOD)
    .o(250, BRIDGE_Y0, 260, BRIDGE_Y0 + 3, 0, 55, WOOD)
    .o(250, BRIDGE_Y1 - 3, 260, BRIDGE_Y1, 0, 55, WOOD)
    .railing(BRIDGE_Y0)
    .railing(BRIDGE_Y1 - 1)
    .mark(VALLEY, BRIDGE_X0 - 70, -450, 0)
    .mark(VALLEY, BRIDGE_X0 + 10, -450, 60)
    .mark(VALLEY, 180, -450, 60)
    .mark(VALLEY, BRIDGE_X1 - 10, -450, 60)
    .mark(VALLEY, BRIDGE_X1 + 70, -450, 0)
    // ---- the cable car: the stations, the posts with the wheel the
    // cable turns on before each, the cable, two pylons and three cabins
    // hanging on it.
    .station(at(CABLE_X, -470, 0))
    .station(at_z(CABLE_X, 515, 2, SUMMIT))
    .o(CABLE_X - 6, -401, CABLE_X + 6, -389, 0, CABLE_Z0 + 1, STEEL)
    .o(
        CABLE_X - 6,
        423,
        CABLE_X + 6,
        435,
        SUMMIT,
        CABLE_Z1 + 1,
        STEEL,
    )
    .cable()
    .pylon(-150, 0)
    .pylon(150, PLATEAU)
    .gondola(-220)
    .gondola(0)
    .gondola(270)
    // ---- the valley: the frozen lake in the south west, its ice, two
    // huts for fishing through it and banks of snow on it.
    .b(-580, -580, -320, -380, 1, ICE)
    .o(-430, -500, -410, -480, 1, 46, WOOD)
    .o(-360, -430, -340, -410, 1, 46, WOOD)
    .bank(-500, -430, -460, -410, 1, 24)
    .bank(-370, -560, -350, -520, 1, 24)
    .bank(-500, -540, -460, -525, 1, 24)
    // The village: a cabin each side of its street, one in the west, and
    // the lodge, three houses in a row, by the square of the valley
    // station; cars by the station.
    .cabin(at(-60, -120, 0))
    .cabin(at(-60, -360, 2))
    .cabin(at(-510, -150, 0))
    .terrace(at(390, -300, 0), 3, WOOD)
    .car(300, -540, true, CONTAINER_RED, 0)
    // Banks and rocks to take cover behind: on the piste, in the street,
    // the clearings and the square.
    // (Each about a corner of the bots' lattice, between its places:
    // it stands in the way of no way along it.)
    .bank(160, -185, 200, -175, 0, 24)
    .bank(160, -365, 200, -355, 0, 24)
    .bank(160, -545, 200, -535, 0, 24)
    .bank(160, -65, 200, -55, 0, 30)
    .bank(-560, -65, -520, -55, 0, 30)
    .bank(460, -190, 500, -170, 0, 30)
    // ---- the plateau: the mountain hotel, the lookout tower, the shed
    // where skis are hired, two chalets, banks and rocks.
    .terrace(at_z(-420, 390, 0, PLATEAU), 4, WOOD)
    .tower(at_z(-210, 540, 0, PLATEAU))
    // A rail between the pillars of its lookout, a metre over its parapet:
    // nobody climbs onto the parapet and jumps from it onto the firs, but
    // the eye sees out under it (granskning 0108, fynd 1).
    .ob(
        at_z(-210, 540, 0, PLATEAU),
        -24,
        -40,
        24,
        -37,
        222,
        226,
        WOOD,
    )
    .ob(at_z(-210, 540, 0, PLATEAU), -24, 37, 24, 40, 222, 226, WOOD)
    .ob(
        at_z(-210, 540, 0, PLATEAU),
        -30,
        -34,
        -27,
        34,
        222,
        226,
        WOOD,
    )
    .ob(at_z(-210, 540, 0, PLATEAU), 27, -34, 30, 34, 222, 226, WOOD)
    .shed(at_z(-90, 150, 0, PLATEAU))
    .terrace(at_z(300, 150, 0, PLATEAU), 2, WOOD)
    .bank(160, 110, 200, 130, PLATEAU, 24)
    .bank(160, 170, 200, 190, PLATEAU, 24)
    .bank(400, 110, 440, 130, PLATEAU, 30)
    // ---- the summit: the upper station, the start hut at the head of the
    // piste, a cairn, banks.
    .cabin(at_z(180, 560, 0, SUMMIT))
    .o(135, 465, 165, 495, SUMMIT, SUMMIT + 40, ROCK)
    .bank(460, 350, 500, 370, SUMMIT, 30)
    // Weapons out in the open.
    .cache(VALLEY, -480, -500, 1, false)
    .cache(VALLEY, -360, -440, 1, false)
    .cache(VALLEY, -540, -400, 1, false)
    .cache(VALLEY, -420, -560, 1, true)
    .out_cache(-240, -390, false)
    .out_cache(-420, -270, false)
    .out_cache(-120, -260, true)
    .out_cache(-540, -30, false)
    .out_cache(-330, -30, true)
    .out_cache(-150, -150, false)
    .out_cache(30, -90, false)
    .out_cache(160, -300, false)
    .out_cache(220, -540, false)
    .out_cache(330, -390, false)
    .out_cache(580, -380, false)
    .out_cache(400, -210, false)
    .out_cache(520, -140, true)
    .out_cache(440, -30, false)
    .out_cache(-90, -510, false)
    .out_cache(30, -330, false)
    .cache(VALLEY, 180, -450, 60, true)
    .cache(VALLEY, -330, 210, 0, false)
    .cache(VALLEY, -540, 90, PLATEAU, false)
    .cache(VALLEY, -570, 210, PLATEAU, false)
    .cache(VALLEY, -450, 310, PLATEAU, true)
    .cache(VALLEY, -570, 450, PLATEAU, false)
    .cache(VALLEY, -30, 90, PLATEAU, false)
    .cache(VALLEY, 90, 150, PLATEAU, false)
    .cache(VALLEY, 220, 100, PLATEAU, false)
    .cache(VALLEY, 270, 90, PLATEAU, false)
    .cache(VALLEY, 520, 270, PLATEAU, true)
    .cache(VALLEY, 440, 80, PLATEAU, false)
    .cache(VALLEY, -270, 510, PLATEAU, false)
    .cache(VALLEY, -30, 390, PLATEAU, false)
    .cache(VALLEY, 90, 450, SUMMIT, false)
    .cache(VALLEY, 220, 340, SUMMIT, false)
    .cache(VALLEY, 330, 390, SUMMIT, false)
    .cache(VALLEY, 560, 340, SUMMIT, true)
    .cache(VALLEY, 330, 510, SUMMIT, false);

crate::index_of!(pub FJALLET_INDEX, FJALLET.solids(), HALF * T, HALF * T);
#[cfg(feature = "fine")]
crate::fine_of!(pub FJALLET_FINE, FJALLET.solids(), HALF * T, HALF * T);

/// Where the figures wake when a game begins: one each, out in the open
/// in the valley, on the plateau and on the summit.
pub const FJALLET_WAKE: [Spot; 16] = [
    (-450 * T, -480 * T, 0),
    (-360 * T, -270 * T, 0),
    (-300 * T, 30 * T, 0),
    (0, -90 * T, 0),
    (180 * T, -220 * T, 0),
    (-60 * T, -510 * T, 0),
    (270 * T, -510 * T, 0),
    (520 * T, -150 * T, 0),
    (440 * T, -380 * T, 0),
    (-570 * T, 210 * T, PLATEAU * Z),
    (-360 * T, 330 * T, PLATEAU * Z),
    (-30 * T, 150 * T, PLATEAU * Z),
    (270 * T, 90 * T, PLATEAU * Z),
    (-270 * T, 540 * T, PLATEAU * Z),
    (180 * T, 400 * T, SUMMIT * Z),
    (520 * T, 360 * T, SUMMIT * Z),
];

/// Where a pair of skis stands when a game begins (`maps::Map::bikes`,
/// Arena 30): two before the shed where skis are hired, two at the head
/// of the piste by the start hut, and one at each of the valley station,
/// the foot of the piste, the summit station, the plateau's east lane,
/// the hotel and the village street; which way each lies, 256 to the
/// turn.
pub const FJALLET_SKIS: [(i32, i32, i32, u8); 10] = [
    (-100 * T, 100 * T, PLATEAU * Z, 64),
    (-60 * T, 100 * T, PLATEAU * Z, 64),
    (210 * T, 495 * T, SUMMIT * Z, 0),
    (225 * T, 470 * T, SUMMIT * Z, 0),
    (330 * T, -380 * T, 0, 64),
    (150 * T, -580 * T, 0, 0),
    (450 * T, 440 * T, SUMMIT * Z, 0),
    (510 * T, 210 * T, PLATEAU * Z, 0),
    (-450 * T, 315 * T, PLATEAU * Z, 64),
    (-90 * T, -270 * T, 0, 64),
];
