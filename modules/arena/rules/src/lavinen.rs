//! Lavinen: the second track of the race ([`crate::mode::RACE`], Arena
//! 33). A mountain in the snow, 140 by 110 metres, in the polar twilight.
//! The riders are on skis and their passengers on sleds behind them
//! (`race::Track::skis`): down a slope a bike goes faster and up one
//! slower.
//!
//! From the line the start straight runs east in the valley, past two
//! rocks that stand out from its sides by turns. Backen, the climb, goes
//! north up the east side, eight metres in 48, steep first and gentle
//! after, with two boost pads on it as the belts of a lift. Krönet, the crest, runs west eight metres up
//! along the mountain, past two more rocks, over the forest of the
//! infield behind a bank of snow; it crosses the lower lane on Isbron, a
//! bridge of ice eight metres over it. Klyftan, the gorge, is where the
//! crest ends in the air: the west shelf lies eleven metres on and four
//! metres lower, and a bike that jumps lands on it after more than a
//! second in the air; one that falls into the gorge is out
//! (`race::Track::pits`). Serpentinerna take the track down from the shelf
//! in three legs, north, south and north. The north valley runs east to
//! Toppen, the summit, and the tunnel through it in an S; beside the S the
//! mine's passage goes straight through, the shortcut, with a toll
//! ([`crate::race::TOLL_PRICE`]). The lower lane runs south under the
//! bridge of ice, jogs west round a rock and comes back to the start
//! straight.
//!
//! The solids, the gates, the racing line, the pads, the coins, the
//! boxes, the toll, the gorge and the grid are written by
//! `tools/lavinen.py` (`rust`), which also draws a plan. Lengths along
//! the floor in tenths of a metre and heights in twentieths, as on the
//! other maps; the ramps are steps a quarter of a metre up and as deep as
//! the slope gives them (`byn::Free::step`).

use crate::byn::{Free, T, Z};
use crate::geo::Solid;
use crate::maps::look::*;
use crate::race::{gate_up, pad, way, Gate, Pad, Track, Way};

/// Half the floor along x and along y, in tenths of a metre.
pub const HALF_X: i32 = 700;
pub const HALF_Y: i32 = 550;

pub const LAVINEN: Free = Free::new()
    // ---- (from tools/lavinen.py: begin)
    .b(-700, -550, 700, -500, 220, FIRS)
    .b(-700, -500, -200, -400, 220, ROCK)
    .b(640, -500, 700, 520, 220, ROCK)
    .b(-700, -400, -200, 90, 140, FIRS)
    .b(-100, -400, 40, -140, 220, ROCK)
    .b(40, -400, 530, 90, 140, FIRS)
    .b(530, -400, 540, 90, 200, ROCK)
    .b(-200, -40, -60, 90, 220, ROCK)
    .b(-700, 90, -380, 100, 220, ROCK)
    .b(-380, 90, -60, 100, 190, SNOW)
    .b(40, 90, 540, 100, 190, SNOW)
    .b(-700, 100, -660, 520, 220, ROCK)
    .b(-660, 100, -490, 200, 80, SNOW)
    .b(-380, 100, -60, 200, 160, SNOW)
    .b(40, 100, 640, 200, 160, SNOW)
    .b(-560, 200, -60, 210, 220, ROCK)
    .b(40, 200, 640, 210, 220, ROCK)
    .b(-560, 210, -540, 400, 220, ROCK)
    .b(-320, 210, -100, 420, 220, ROCK)
    .b(-100, 210, -60, 420, 280, ROCK)
    .o(-60, 210, 230, 270, 90, 280, ROCK)
    .b(230, 210, 300, 420, 280, ROCK)
    .b(300, 210, 640, 520, 220, ROCK)
    .b(-60, 270, 60, 300, 280, ROCK)
    .o(60, 270, 110, 360, 90, 280, ROCK)
    .b(110, 270, 130, 300, 280, ROCK)
    .o(130, 270, 230, 360, 90, 280, ROCK)
    .b(-440, 280, -420, 520, 220, ROCK)
    .o(-60, 300, 60, 360, 90, 280, ROCK)
    .o(110, 300, 130, 360, 90, 280, ROCK)
    .o(-60, 360, 40, 420, 90, 280, ROCK)
    .b(40, 360, 230, 420, 280, ROCK)
    .b(-660, 400, -440, 500, 40, SNOW)
    .b(40, 420, 300, 520, 220, ROCK)
    .b(-660, 500, -440, 520, 220, ROCK)
    .b(-700, 520, 700, 550, 220, FIRS)
    .b(160, -455, 190, -400, 220, ROCK)
    .b(340, -500, 370, -445, 220, ROCK)
    .b(400, 100, 430, 155, 220, ROCK)
    .b(240, 145, 270, 200, 220, ROCK)
    .b(100, 100, 130, 155, 220, ROCK)
    .b(-160, 145, -130, 200, 220, ROCK)
    .b(-270, 420, -240, 475, 220, ROCK)
    .b(-110, 465, -80, 520, 220, ROCK)
    .o(-60, 100, 40, 200, 148, 160, ICE)
    .o(-60, 100, 40, 104, 160, 200, ICE)
    .o(-60, 196, 40, 200, 160, 200, ICE)
    .o(50, 283, 120, 287, 64, 90, WOOD)
    .o(-62, 388, -58, 392, 68, 76, LAMP)
    .o(228, 328, 232, 332, 68, 76, LAMP)
    .o(228, 283, 232, 287, 68, 76, LAMP)
    .o(-62, 238, -58, 242, 68, 76, LAMP)
    .step(540, -380, 640, -370, 5, 2)
    .step(540, -370, 640, -360, 10, 2)
    .step(540, -360, 640, -350, 15, 2)
    .step(540, -350, 640, -340, 20, 2)
    .step(540, -340, 640, -330, 25, 2)
    .step(540, -330, 640, -320, 30, 2)
    .step(540, -320, 640, -310, 35, 2)
    .step(540, -310, 640, -300, 40, 2)
    .step(540, -300, 640, -290, 45, 2)
    .step(540, -290, 640, -280, 50, 2)
    .step(540, -280, 640, -270, 55, 2)
    .step(540, -270, 640, -260, 60, 2)
    .step(540, -260, 640, -250, 65, 2)
    .step(540, -250, 640, -240, 70, 2)
    .step(540, -240, 640, -230, 75, 2)
    .step(540, -230, 640, -220, 80, 2)
    .step(540, -220, 640, -210, 85, 2)
    .step(540, -210, 640, -200, 90, 2)
    .step(540, -200, 640, -190, 95, 2)
    .step(540, -190, 640, -180, 100, 2)
    .step(540, -180, 640, -170, 105, 2)
    .step(540, -170, 640, -160, 110, 2)
    .step(540, -160, 640, -150, 115, 2)
    .step(540, -150, 640, -140, 120, 2)
    .step(540, -140, 640, -110, 125, 2)
    .step(540, -110, 640, -80, 130, 2)
    .step(540, -80, 640, -50, 135, 2)
    .step(540, -50, 640, -20, 140, 2)
    .step(540, -20, 640, 10, 145, 2)
    .step(540, 10, 640, 40, 150, 2)
    .step(540, 40, 640, 70, 155, 2)
    .step(540, 70, 640, 100, 160, 2)
    .step(-660, 375, -560, 400, 45, 3)
    .step(-660, 350, -560, 375, 50, 3)
    .step(-660, 325, -560, 350, 55, 3)
    .step(-660, 300, -560, 325, 60, 3)
    .step(-660, 275, -560, 300, 65, 3)
    .step(-660, 250, -560, 275, 70, 3)
    .step(-660, 225, -560, 250, 75, 3)
    .step(-660, 200, -560, 225, 80, 3)
    .step(-540, 280, -440, 295, 5, 2)
    .step(-540, 295, -440, 310, 10, 2)
    .step(-540, 310, -440, 325, 15, 2)
    .step(-540, 325, -440, 340, 20, 2)
    .step(-540, 340, -440, 355, 25, 2)
    .step(-540, 355, -440, 370, 30, 2)
    .step(-540, 370, -440, 385, 35, 2)
    .step(-540, 385, -440, 400, 40, 2)
    // ---- (from tools/lavinen.py: end)
    ;

/// Its solids, in an array of just as many: what the map keeps (as
/// Virveln's, `crate::virveln::VIRVELN_SOLIDS`).
#[allow(clippy::large_const_arrays)]
pub const LAVINEN_SOLIDS: [Solid; LAVINEN.count()] = {
    let all = LAVINEN.solids();
    let mut out = [Solid::EMPTY; LAVINEN.count()];
    let mut i = 0;
    while i < out.len() {
        out[i] = all[i];
        i += 1;
    }
    out
};

crate::index_of!(pub LAVINEN_INDEX, &LAVINEN_SOLIDS, HALF_X * T, HALF_Y * T);
#[cfg(feature = "fine")]
crate::fine_of!(pub LAVINEN_FINE, &LAVINEN_SOLIDS, HALF_X * T, HALF_Y * T);

/// The track (`race::Track`): skis, no fork, the mine's passage the
/// shortcut, and the gorge a pit.
pub const TRACK: Track = Track {
    gates: &GATES,
    line: &LINE,
    fork: &[],
    fork_at: 0,
    fork_join: 0,
    cut: &CUT,
    cut_at: CUT_AT,
    cut_join: JOIN_CUT,
    pads: &PADS,
    coins: &COINS,
    boxes: &BOXES,
    toll: TOLL,
    grid: GRID,
    skis: true,
    pits: &PITS,
};
const _: () = assert!(TRACK.fits());

// ---- (data from tools/lavinen.py: begin)
/// The gates, in order (`race::Gate`).
pub const GATES: [Gate; 10] = [
    gate_up(-100, -500, -60, -400, -80, -450, 0, 16384),
    gate_up(540, -400, 640, -360, 590, -390, 0, 0),
    gate_up(480, 100, 520, 200, 500, 150, 160, 49152),
    gate_up(320, 100, 360, 200, 340, 150, 160, 49152),
    gate_up(-240, 100, -200, 200, -220, 150, 160, 49152),
    gate_up(-660, 200, -560, 230, -610, 215, 80, 0),
    gate_up(-450, 210, -410, 280, -430, 245, 0, 16384),
    gate_up(-220, 420, -180, 520, -200, 470, 0, 16384),
    gate_up(-60, -20, 40, 20, -10, 0, 0, 32768),
    gate_up(-200, -300, -100, -260, -150, -280, 0, 32768),
];
/// The racing line, the main way.
pub const LINE: [Way; 56] = [
    way(-160, -450, 0),
    way(-40, -450, 0),
    way(80, -460, 0),
    way(175, -478, 8),
    way(260, -450, 0),
    way(355, -422, 8),
    way(440, -440, 0),
    way(560, -440, 0),
    way(590, -360, 0),
    way(590, -300, 2),
    way(590, -200, 0),
    way(590, -120, 2),
    way(590, -20, 0),
    way(600, 80, 0),
    way(570, 150, 0),
    way(480, 175, 0),
    way(415, 178, 8),
    way(340, 150, 0),
    way(255, 122, 8),
    way(185, 150, 0),
    way(115, 178, 8),
    way(40, 160, 0),
    way(-10, 140, 0),
    way(-80, 130, 0),
    way(-145, 122, 8),
    way(-220, 140, 0),
    way(-300, 150, 2),
    way(-420, 150, 4),
    way(-550, 150, 0),
    way(-610, 210, 0),
    way(-610, 300, 0),
    way(-610, 400, 0),
    way(-580, 450, 8),
    way(-490, 450, 8),
    way(-490, 320, 0),
    way(-480, 240, 0),
    way(-400, 240, 8),
    way(-370, 320, 0),
    way(-360, 420, 0),
    way(-300, 485, 0),
    way(-255, 498, 8),
    way(-170, 470, 0),
    way(-95, 442, 8),
    way(-30, 450, 0),
    way(-10, 380, 0),
    way(40, 330, 0),
    way(180, 330, 0),
    way(180, 285, 8),
    way(40, 240, 0),
    way(-10, 180, 0),
    way(-10, 60, 0),
    way(-10, -40, 0),
    way(-90, -90, 0),
    way(-150, -160, 0),
    way(-150, -300, 0),
    way(-150, -400, 0),
];
/// The way through the mine's passage.
pub const CUT: [Way; 3] = [way(85, 330, 0), way(85, 285, 0), way(85, 240, 8)];
pub const CUT_AT: usize = 44;
pub const JOIN_CUT: usize = 49;
/// The boost pads.
pub const PADS: [Pad; 4] = [
    pad(550, -310, 630, -280, 45),
    pad(550, -130, 630, -100, 125),
    pad(-340, 104, -310, 196, 160),
    pad(-170, 430, -140, 510, 0),
];
/// The coins.
pub const COINS: [(i32, i32, i32); 35] = [
    (0, -450 * T, 0),
    (40 * T, -450 * T, 0),
    (80 * T, -450 * T, 0),
    (120 * T, -450 * T, 0),
    (560 * T, -240 * T, 75 * Z),
    (560 * T, -180 * T, 105 * Z),
    (615 * T, -60 * T, 135 * Z),
    (615 * T, 0, 145 * Z),
    (480 * T, 175 * T, 160 * Z),
    (440 * T, 175 * T, 160 * Z),
    (370 * T, 175 * T, 160 * Z),
    (200 * T, 145 * T, 160 * Z),
    (160 * T, 145 * T, 160 * Z),
    (80 * T, 175 * T, 160 * Z),
    (-10 * T, 150 * T, 0),
    (-410 * T, 150 * T, 184 * Z),
    (-440 * T, 150 * T, 184 * Z),
    (-470 * T, 150 * T, 184 * Z),
    (-620 * T, 260 * T, 70 * Z),
    (-620 * T, 320 * T, 60 * Z),
    (-500 * T, 340 * T, 25 * Z),
    (-500 * T, 300 * T, 10 * Z),
    (-350 * T, 300 * T, 0),
    (-350 * T, 340 * T, 0),
    (-350 * T, 380 * T, 0),
    (-300 * T, 495 * T, 0),
    (-260 * T, 495 * T, 0),
    (-220 * T, 495 * T, 0),
    (-30 * T, 340 * T, 0),
    (85 * T, 285 * T, 0),
    (180 * T, 310 * T, 0),
    (-10 * T, 140 * T, 0),
    (-10 * T, 100 * T, 0),
    (-120 * T, -260 * T, 0),
    (-180 * T, -260 * T, 0),
];
/// The item boxes.
pub const BOXES: [(i32, i32, i32); 18] = [
    (260 * T, -485 * T, 0),
    (260 * T, -460 * T, 0),
    (260 * T, -435 * T, 0),
    (260 * T, -410 * T, 0),
    (460 * T, 110 * T, 160 * Z),
    (460 * T, 135 * T, 160 * Z),
    (460 * T, 160 * T, 160 * Z),
    (460 * T, 185 * T, 160 * Z),
    (-580 * T, 115 * T, 80 * Z),
    (-580 * T, 140 * T, 80 * Z),
    (-580 * T, 165 * T, 80 * Z),
    (-580 * T, 190 * T, 80 * Z),
    (-50 * T, 470 * T, 0),
    (-20 * T, 470 * T, 0),
    (10 * T, 470 * T, 0),
    (-150 * T, -200 * T, 0),
    (-120 * T, -200 * T, 0),
    (-180 * T, -200 * T, 0),
];
/// The toll in the mine's passage.
pub const TOLL: (i32, i32, i32, i32) = (60 * T, 270 * T, 110 * T, 300 * T);
/// The gorge: who stands on its floor is out.
pub const PITS: [(i32, i32, i32, i32, i32); 1] = [(-490 * T, 100 * T, -380 * T, 200 * T, 20 * Z)];
/// Where the bikes begin, the first on pole.
pub const GRID: [(i32, i32); 6] = [
    (60 * T, -425 * T),
    (60 * T, -475 * T),
    (20 * T, -425 * T),
    (20 * T, -475 * T),
    (-20 * T, -425 * T),
    (-20 * T, -475 * T),
];
// ---- (data from tools/lavinen.py: end)
