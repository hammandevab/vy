//! The game seen through the 3D layer (ABI 1.1, SPEC appendix D), from
//! the player's own eye.
//!
//! The page builds its models one a frame when it begins (the map it is
//! on first, then the others) and draws every frame: the sky, the floor
//! and the solids of the map, each painted with an image of the package,
//! what stands beyond the fence, the other figures placed for how they
//! run, duck, jump, aim and fall (`crate::rig`), the weapon in the
//! player's hands, and what shots leave behind. The sun casts shadows;
//! the fog hides the far end of the world.

use crate::client::{Client, Tracer, TEAMS};
use crate::figures;
use crate::hands::Does;
use crate::math::{
    add, at, cos, cross, dot, facing, mul, scale, shift, sin, sized, sub, turn_x, turn_y, turn_z,
    turned, unit, M34, V3,
};
use crate::models::{self, part, Lay};
use crate::props;
use crate::rig::{self, Hold, Stance};
use alloc::vec::Vec;
use arena_rules::maps::{self, look, MAPS, ZONE_R};
use arena_rules::wire::{flag, fx};
use arena_rules::{mode, nade, weapons, Phase, SLOTS};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use vy_sdk::m3::{self, Glass, Grade, Light, Look, Mesh, Model, ModelId, Relief, Scene, Shade};
use vy_sdk::prelude::*;

const TAU: f32 = core::f32::consts::TAU;

/// The package's images, by resource number (the manifest's order).
pub mod image {
    pub const ASPHALT: u16 = 1;
    pub const COBBLE: u16 = 2;
    pub const SAND: u16 = 3;
    pub const CONCRETE: u16 = 4;
    pub const BRICK: u16 = 5;
    pub const CRATE: u16 = 6;
    pub const CONTAINER: u16 = 7;
    pub const SANDSTONE: u16 = 8;
    pub const PLASTER: u16 = 9;
    pub const ROOF: u16 = 10;
    pub const METAL: u16 = 11;
    pub const SKY: u16 = 12;
    pub const CLOTH: u16 = 13;
    pub const WOOD: u16 = 14;
    pub const PAVING: u16 = 15;
    pub const HOUSE_PLASTER: u16 = 16;
    pub const HOUSE_BRICK: u16 = 17;
    pub const GRASS: u16 = 18;
    pub const LEAVES: u16 = 19;
    pub const HAY: u16 = 20;
    pub const ROCK: u16 = 21;
    /// The factory's (Arena 28): yellow and black stripes, and grating.
    pub const HAZARD: u16 = 22;
    pub const GRATING: u16 = 23;
    /// Its walls' steel sheet, and the goods on its racks (granskning
    /// 0106, fynd 7: they were the container's and the crate's).
    pub const CLADDING: u16 = 24;
    pub const GOODS: u16 = 25;
    /// The jungle's (Arena 29): its thick of leaves, its floor of earth
    /// and fallen leaves, and a stream's water.
    pub const JUNGLE: u16 = 26;
    pub const FOREST: u16 = 27;
    pub const WATER: u16 = 28;
    /// The mountain's (Arena 30): snow, and a frozen lake's ice.
    pub const SNOW: u16 = 29;
    pub const ICE: u16 = 30;
    /// Its thickets of firs under snow.
    pub const FIRS: u16 = 31;
    /// Virveln's (Arena 32): its stands full of people, and the fair's
    /// tents in red and white.
    pub const STANDS: u16 = 32;
    pub const TENTS: u16 = 33;
    /// The first of Skärgården's files (`crate::skar`, Arena 36): its
    /// pictures, its ground and what stands on it.
    pub const SKAR: u16 = 34;
    /// The first of the files of the hands and the weapons in them
    /// (`crate::hands`), after Skärgården's.
    pub const HANDS: u16 = SKAR + vy_place::FILES + vy_place::BUILT_FILES + 2;
    /// The first of the files of the two teams' figures (`crate::lag`).
    pub const TEAMS: u16 = HANDS + 14;
}

/// How a look is painted: its image, how the image lies, its tint and
/// its gloss.
fn paint(l: u8) -> (u16, Lay, [f32; 3], f32) {
    match l {
        look::CONCRETE => (image::CONCRETE, Lay::World { tile: 3.2 }, [1.0; 3], 0.05),
        look::BRICK => (image::BRICK, Lay::World { tile: 2.0 }, [1.0; 3], 0.04),
        look::CRATE => (image::CRATE, Lay::Each, [1.0; 3], 0.08),
        look::CONTAINER_BLUE => (
            image::CONTAINER,
            Lay::World { tile: 2.6 },
            [0.42, 0.6, 0.92],
            0.35,
        ),
        look::CONTAINER_RED => (
            image::CONTAINER,
            Lay::World { tile: 2.6 },
            [0.92, 0.4, 0.3],
            0.35,
        ),
        look::SANDSTONE => (image::SANDSTONE, Lay::World { tile: 3.2 }, [1.0; 3], 0.04),
        look::PLASTER => (image::PLASTER, Lay::World { tile: 3.0 }, [1.0; 3], 0.04),
        look::ROOF => (image::ROOF, Lay::World { tile: 2.0 }, [1.0; 3], 0.3),
        look::WOOD => (image::WOOD, Lay::World { tile: 2.0 }, [1.0; 3], 0.06),
        look::PAVING => (image::PAVING, Lay::World { tile: 3.0 }, [1.0; 3], 0.08),
        look::CONTAINER_GREEN => (
            image::CONTAINER,
            Lay::World { tile: 2.6 },
            [0.42, 0.78, 0.5],
            0.35,
        ),
        look::HOUSE_PLASTER => (image::HOUSE_PLASTER, Lay::Fit { tile: 3.0 }, [1.0; 3], 0.04),
        look::HOUSE_BRICK => (image::HOUSE_BRICK, Lay::Fit { tile: 3.0 }, [1.0; 3], 0.04),
        look::FLOOR => (
            image::WOOD,
            Lay::World { tile: 2.4 },
            [0.86, 0.8, 0.74],
            0.12,
        ),
        look::LEAVES => (image::LEAVES, Lay::World { tile: 1.6 }, [1.0; 3], 0.03),
        look::HAY => (image::HAY, Lay::World { tile: 1.2 }, [1.0; 3], 0.02),
        look::ROCK => (image::ROCK, Lay::World { tile: 3.6 }, [1.0; 3], 0.06),
        look::RAMP_PX..=look::RAMP_NY => (
            image::CONCRETE,
            Lay::World { tile: 3.2 },
            [0.94, 0.92, 0.88],
            0.07,
        ),
        // What breaks (Arena 22): a door painted a dark red-brown, a
        // thin wall of plaster, and planks of fresh pale wood.
        look::DOOR => (image::WOOD, Lay::Each, [0.72, 0.46, 0.32], 0.1),
        look::PANEL => (image::PLASTER, Lay::Each, [0.96, 0.94, 0.9], 0.04),
        look::BARRICADE => (image::WOOD, Lay::Each, [1.05, 0.9, 0.7], 0.05),
        // The factory's (Arena 28): a steel door welded shut, dark and
        // oily; corrugated sheet on the walls, pale grey-green; steel
        // painted blue-grey; grating, dark; the machines' green-grey
        // paint; steel painted yellow.
        look::WELDED => (image::METAL, Lay::Each, [0.42, 0.44, 0.46], 0.45),
        look::CLADDING => (image::CLADDING, Lay::World { tile: 3.0 }, [1.0; 3], 0.3),
        look::STEEL => (
            image::METAL,
            Lay::World { tile: 1.6 },
            [0.5, 0.6, 0.78],
            0.5,
        ),
        look::GRATING => (image::GRATING, Lay::World { tile: 1.0 }, [1.0; 3], 0.5),
        look::MACHINE => (
            image::METAL,
            Lay::World { tile: 2.2 },
            [0.5, 0.66, 0.56],
            0.4,
        ),
        look::HAZARD => (image::HAZARD, Lay::World { tile: 1.0 }, [1.0; 3], 0.35),
        look::LAMP => (image::METAL, Lay::Each, [4.2, 3.7, 2.8], 0.0),
        look::RACK => (image::GOODS, Lay::World { tile: 2.4 }, [1.0; 3], 0.1),
        look::RAIL => (
            image::METAL,
            Lay::World { tile: 1.2 },
            [1.4, 1.05, 0.2],
            0.5,
        ),
        // The jungle's (Arena 29): its leaves, a little glossy with the
        // damp, and water that shines.
        look::JUNGLE => (image::JUNGLE, Lay::World { tile: 4.0 }, [1.0; 3], 0.12),
        look::WATER => (image::WATER, Lay::World { tile: 3.0 }, [1.0; 3], 0.85),
        // The mountain's (Arena 30): snow, ice that shines, the cable dark
        // and the cable car's cabins red.
        look::SNOW => (image::SNOW, Lay::World { tile: 3.0 }, [1.0; 3], 0.12),
        look::ICE => (image::ICE, Lay::World { tile: 4.0 }, [1.0; 3], 0.9),
        look::CABLE => (image::METAL, Lay::Each, [0.3, 0.3, 0.32], 0.5),
        look::GONDOLA => (image::METAL, Lay::Each, [0.95, 0.24, 0.18], 0.45),
        look::FIRS => (image::FIRS, Lay::World { tile: 4.0 }, [1.0; 3], 0.08),
        // The archipelago's (Arena 31): granite worn smooth, pines, and
        // boards painted the red of its cottages and boathouses.
        // (Skärgården alone has these, and its own dress, `crate::skar`.)
        look::GRANITE => (image::ROCK, Lay::World { tile: 4.0 }, [1.0; 3], 0.12),
        look::PINES => (image::JUNGLE, Lay::World { tile: 3.0 }, [1.0; 3], 0.06),
        look::FALU => (image::WOOD, Lay::World { tile: 2.0 }, [1.0; 3], 0.06),
        // Virveln's (Arena 32): the banking a paler asphalt, the wall
        // white, the stands and the tents their own, the tyres dark and
        // the bridge's deck concrete.
        look::BANK => (
            image::ASPHALT,
            Lay::World { tile: 4.0 },
            [1.18, 1.16, 1.14],
            0.14,
        ),
        look::BARRIER => (
            image::CONCRETE,
            Lay::World { tile: 3.2 },
            [1.35, 1.35, 1.38],
            0.1,
        ),
        look::STANDS => (image::STANDS, Lay::World { tile: 4.0 }, [1.0; 3], 0.04),
        look::TYRES => (
            image::GRATING,
            Lay::World { tile: 0.8 },
            [0.42, 0.42, 0.46],
            0.3,
        ),
        look::TENTS => (image::TENTS, Lay::World { tile: 6.0 }, [1.0; 3], 0.05),
        look::DECK => (
            image::CONCRETE,
            Lay::World { tile: 3.2 },
            [0.95, 0.93, 0.9],
            0.06,
        ),
        _ => (image::METAL, Lay::World { tile: 1.2 }, [1.0; 3], 0.55),
    }
}

/// The boxes a solid that breaks is drawn as, each a cube's place, the
/// look it is painted as and how light (Arena 22), for the box from `lo`
/// to `hi` (the page's axes, metres): a barricade as three planks across
/// its opening with gaps between them and two more crossed over them, a
/// door as its leaf and a handle on either side, a wall of plaster as
/// itself.
fn break_parts(l: u8, lo: V3, hi: V3) -> Vec<(M34, u8, f32)> {
    let size = sub(hi, lo);
    let mid = scale(add(lo, hi), 0.5);
    // Thin along the page's x (`across` 0) or z (2); along the other.
    let (thin, along) = if size[0] <= size[2] { (0, 2) } else { (2, 0) };
    let (w, h, d) = (size[along], size[1], size[thin]);
    let at = |a: f32, y: f32, t: f32| -> V3 {
        let mut p = mid;
        p[along] += a;
        p[1] = lo[1] + y;
        p[thin] += t;
        p
    };
    let box_of = |a: f32, y: f32, t: f32| -> V3 {
        let mut b = [0.0; 3];
        b[along] = a;
        b[1] = y;
        b[thin] = t;
        b
    };
    let mut out = Vec::new();
    match l {
        look::BARRICADE => {
            // Boards from the foot to the top, edge to edge, as the rules
            // have it whole: nothing is seen through it that a shot does
            // not go through (granskning 0095, fynd 10). Their ends stand
            // out a little this way and that, and every other is darker.
            let n = libm::roundf(h / 0.3).max(4.0) as usize;
            let tall = h / n as f32;
            for k in 0..n {
                let out_by = if k % 2 == 0 { 0.04 } else { -0.04 };
                out.push((
                    mul(
                        &shift(at(out_by, tall * (k as f32 + 0.5), 0.0)),
                        &sized(box_of(w + 0.16, tall + 0.01, d * 0.6)),
                    ),
                    look::BARRICADE,
                    if k % 2 == 0 { 1.0 } else { 0.9 },
                ));
            }
            // Crossed on either face, out of the boards: turned about the
            // thin axis.
            let slant = libm::atan2f(h * 0.8, w);
            let long = libm::sqrtf(w * w + h * h * 0.64);
            for face in [1.0f32, -1.0] {
                for sign in [1.0f32, -1.0] {
                    let turn = if thin == 0 {
                        turn_x(sign * slant)
                    } else {
                        turn_z(sign * slant)
                    };
                    out.push((
                        mul(
                            &mul(&shift(at(0.0, h * 0.5, face * d * 0.35)), &turn),
                            &sized(box_of(long, 0.18, d * 0.4)),
                        ),
                        look::BARRICADE,
                        0.8,
                    ));
                }
            }
        }
        look::WELDED => {
            // The door, and on either face its frame welded round and a
            // band of yellow across it: what explosive opens (Arena 28).
            out.push((
                mul(&shift(mid), &sized(box_of(w, h, d + 0.02))),
                look::WELDED,
                1.0,
            ));
            for face in [1.0f32, -1.0] {
                let t = face * (d * 0.5 + 0.02);
                for (a, y, bw, bh) in [
                    (0.0, h - 0.04, w, 0.08),
                    (-w * 0.5 + 0.04, h * 0.5, 0.08, h),
                    (w * 0.5 - 0.04, h * 0.5, 0.08, h),
                ] {
                    out.push((
                        mul(&shift(at(a, y, t)), &sized(box_of(bw, bh, 0.03))),
                        look::STEEL,
                        1.4,
                    ));
                }
                out.push((
                    mul(
                        &shift(at(0.0, h * 0.45, t)),
                        &sized(box_of(w * 0.9, 0.22, 0.03)),
                    ),
                    look::HAZARD,
                    1.0,
                ));
            }
        }
        look::DOOR => {
            out.push((mul(&shift(mid), &sized(size)), look::DOOR, 1.0));
            // A handle a little in from the side, at a metre, on each face.
            let side = (w * 0.5 - 0.18).max(0.0);
            out.push((
                mul(
                    &shift(at(side, 1.0, 0.0)),
                    &sized(box_of(0.12, 0.04, d + 0.1)),
                ),
                look::METAL,
                1.0,
            ));
        }
        _ => out.push((mul(&shift(mid), &sized(size)), l, 1.0)),
    }
    out
}

/// The light and the air of a theme.
struct Weather {
    floor: u16,
    floor_tint: V3,
    sun_dir: V3,
    sun: V3,
    sky: V3,
    ground: V3,
    fog: V3,
    fog_start: f32,
    fog_full: f32,
    fog_most: f32,
    sky_tint: V3,
}

/// A colour as the eye sees it (as the page's colours were made, before
/// ABI 1.5) as light: each channel to the power 2.2, as sRGB is read
/// (SPEC-H.3.3). Above 1 it goes on the same way.
pub(crate) fn lin(c: V3) -> V3 {
    c.map(|x| libm::powf(x.max(0.0), 2.2))
}

/// And light as a colour the eye sees: what [`lin`] takes back to it.
fn unlin(c: V3) -> V3 {
    c.map(|x| libm::powf(x.max(0.0), 1.0 / 2.2))
}

/// How a map's picture is drawn in linear light (SPEC-H.3.3 to H.3.5):
/// the exposure, the glow round what is brighter than white, and how much
/// the haze shines towards the sun, most in the harbour's evening.
fn look_of(theme: u8) -> Look {
    let (exposure, haze) = match theme {
        3 => (1.6, 0.6),
        4 => (1.0, 0.15),
        // Inside the hall: brought up, and the dust in the light shines.
        8 => (1.6, 0.55),
        // The jungle: a little brought up under its leaves, the damp air
        // shining towards the sun.
        9 => (1.15, 0.45),
        // The snow: brought down, it is bright enough.
        10 => (0.82, 0.25),
        // The sea in the evening: the haze over it shining towards the
        // low sun.
        11 => (1.0, 0.5),
        // The speedway in the evening (Arena 32).
        12 => (1.05, 0.35),
        // The twilight on the snow, the haze shining rose towards the sun
        // under the horizon (Arena 33).
        13 => (0.92, 0.5),
        _ => (0.95, 0.3),
    };
    Look {
        exposure,
        bloom: 0.3,
        bloom_from: 1.0,
        haze,
    }
}

/// How light falls on a map in ABI 1.6 (SPEC-I.3.1 to SPEC-I.3.7): dark
/// corners and contact shadows half a metre round, soft shadows, the
/// ground sharp to the horizon, and shafts where the sun is low.
fn shade_of(theme: u8) -> Shade {
    let shafts = match theme {
        3 | 5 | 7 => 0.7,
        8 => 1.0,
        // Light through the leaves over the trails.
        9 => 0.8,
        10 => 0.3,
        // The low sun through the pines.
        11 => 0.6,
        // The low sun along the mountain's lanes (Arena 33).
        13 => 0.5,
        4 => 0.0,
        _ => 0.4,
    };
    Shade {
        ao_radius: 1.0,
        ao_strength: 1.0,
        soft: 2,
        sharp: 8,
        shafts,
    }
}

/// How a map's picture is finished (SPEC-I.3.8): a little more colour and
/// contrast, darker corners, warmer in the evening and colder on the grey
/// day.
fn grade_of(theme: u8) -> Grade {
    let warmth = match theme {
        3 | 5 => 0.2,
        7 | 1 | 8 => 0.1,
        4 => -0.15,
        // The mountain's cold.
        10 => -0.08,
        // The evening sun on the sea, and on the speedway.
        11 => 0.16,
        12 => 0.12,
        // The twilight, rose and cold at once (Arena 33).
        13 => 0.04,
        _ => 0.03,
    };
    Grade {
        saturation: 1.05,
        contrast: 1.04,
        warmth,
        vignette: 0.2,
        sharpen: 0.35,
    }
}

/// The images with a height in their alpha, and how deep it is in metres
/// (SPEC-I.3.6): mortar, joints, a stone's round, planks and corrugation.
pub(crate) const RELIEFS: [(u16, f32); 23] = [
    (image::ASPHALT, 0.012),
    (image::CONCRETE, 0.02),
    (image::GRASS, 0.006),
    (image::HOUSE_PLASTER, 0.03),
    (image::HOUSE_BRICK, 0.03),
    (image::COBBLE, 0.06),
    (image::SAND, 0.015),
    (image::BRICK, 0.03),
    (image::CRATE, 0.025),
    (image::CONTAINER, 0.04),
    (image::SANDSTONE, 0.03),
    (image::PLASTER, 0.008),
    (image::ROOF, 0.05),
    (image::WOOD, 0.01),
    (image::PAVING, 0.025),
    (image::ROCK, 0.1),
    (image::GRATING, 0.03),
    (image::CLADDING, 0.03),
    (image::JUNGLE, 0.08),
    (image::FOREST, 0.02),
    (image::SNOW, 0.02),
    (image::ICE, 0.004),
    (image::FIRS, 0.08),
];

fn weather(theme: u8) -> Weather {
    match theme {
        // The harbour at evening: the sun low in the west, its light
        // orange and long, the sky going violet, the haze warm and near.
        3 => Weather {
            floor: image::ASPHALT,
            floor_tint: [0.92, 0.88, 0.86],
            sun_dir: [-0.82, 0.3, 0.38],
            sun: [1.4, 0.9, 0.58],
            sky: [0.5, 0.44, 0.58],
            ground: [0.34, 0.26, 0.22],
            fog: [0.86, 0.66, 0.56],
            fog_start: 22.0,
            fog_full: 200.0,
            fog_most: 0.85,
            sky_tint: [1.43, 1.05, 1.0],
        },
        // The town on a grey day: no sun to speak of, light from all of
        // the sky, cool and flat; a damp haze.
        4 => Weather {
            floor: image::COBBLE,
            floor_tint: [0.86, 0.88, 0.9],
            sun_dir: [0.2, 0.9, -0.35],
            sun: [0.6, 0.64, 0.7],
            sky: [0.72, 0.76, 0.82],
            ground: [0.36, 0.36, 0.36],
            fog: [0.7, 0.73, 0.77],
            fog_start: 18.0,
            fog_full: 95.0,
            fog_most: 0.9,
            sky_tint: [1.08, 1.13, 1.2],
        },
        // The ruins at dusk: the sun just over the edge, red, the shadows
        // long and blue.
        5 => Weather {
            floor: image::SAND,
            floor_tint: [0.78, 0.72, 0.7],
            sun_dir: [0.86, 0.22, -0.46],
            sun: [1.4, 0.8, 0.5],
            sky: [0.46, 0.42, 0.56],
            ground: [0.4, 0.3, 0.26],
            fog: [0.82, 0.6, 0.5],
            fog_start: 24.0,
            fog_full: 220.0,
            fog_most: 0.8,
            sky_tint: [1.48, 1.02, 0.92],
        },
        // The harbour: a cool, clear morning.
        0 => Weather {
            floor: image::ASPHALT,
            floor_tint: [1.0; 3],
            sun_dir: [-0.42, 0.74, 0.52],
            sun: [1.05, 1.0, 0.92],
            sky: [0.54, 0.6, 0.7],
            ground: [0.32, 0.3, 0.28],
            fog: [0.72, 0.78, 0.85],
            fog_start: 28.0,
            fog_full: 230.0,
            fog_most: 0.85,
            sky_tint: [1.22, 1.28, 1.34],
        },
        // The town: a warm afternoon, the sun lower.
        1 => Weather {
            floor: image::COBBLE,
            floor_tint: [1.0; 3],
            sun_dir: [0.52, 0.55, -0.62],
            sun: [1.12, 0.98, 0.82],
            sky: [0.52, 0.54, 0.62],
            ground: [0.38, 0.32, 0.26],
            fog: [0.86, 0.8, 0.72],
            fog_start: 30.0,
            fog_full: 240.0,
            fog_most: 0.75,
            sky_tint: [1.36, 1.25, 1.15],
        },
        // The village: a summer's day, the sun high in the south, the sky
        // clear and blue, the air clean far away.
        6 => Weather {
            floor: image::GRASS,
            floor_tint: [0.86, 0.88, 0.8],
            sun_dir: [0.05, 0.84, -0.54],
            sun: [1.15, 1.08, 0.95],
            sky: [0.54, 0.62, 0.74],
            ground: [0.32, 0.36, 0.24],
            fog: [0.74, 0.82, 0.9],
            fog_start: 40.0,
            fog_full: 260.0,
            fog_most: 0.8,
            sky_tint: [1.2, 1.28, 1.36],
        },
        // The works in autumn: the sun low in the south through a thin
        // haze, the grass gone yellow. (In the south, as on Byn: the
        // faces of the works lie along the world's axes, and so along
        // the shadow map's.)
        7 => Weather {
            floor: image::GRASS,
            floor_tint: [0.98, 0.88, 0.62],
            sun_dir: [-0.06, 0.5, -0.86],
            sun: [1.25, 1.0, 0.74],
            sky: [0.56, 0.56, 0.62],
            ground: [0.38, 0.32, 0.22],
            fog: [0.8, 0.76, 0.7],
            fog_start: 30.0,
            fog_full: 210.0,
            fog_most: 0.82,
            sky_tint: [1.3, 1.22, 1.14],
        },
        // Inside the hall of the factory (Arena 28): the sun high through
        // the skylights in shafts across the dusty air, the rest lit dimly
        // by what comes in and bounces off the concrete; the air thick
        // with dust not far off.
        8 => Weather {
            floor: image::CONCRETE,
            floor_tint: [0.8, 0.79, 0.76],
            sun_dir: [0.22, 0.9, 0.36],
            sun: [1.45, 1.3, 1.05],
            sky: [0.46, 0.47, 0.5],
            ground: [0.3, 0.29, 0.27],
            fog: [0.5, 0.48, 0.44],
            fog_start: 12.0,
            fog_full: 130.0,
            fog_most: 0.55,
            sky_tint: [1.0, 1.04, 1.1],
        },
        // The jungle (Arena 29): the sun high over its leaves in a hazy
        // sky, the light warm and the shadows green with what it bounces
        // off; the damp air thick not far off.
        9 => Weather {
            floor: image::FOREST,
            floor_tint: [0.92, 0.94, 0.88],
            sun_dir: [0.3, 0.86, 0.41],
            sun: [1.22, 1.12, 0.9],
            sky: [0.56, 0.64, 0.6],
            ground: [0.24, 0.32, 0.2],
            fog: [0.64, 0.72, 0.62],
            fog_start: 14.0,
            fog_full: 150.0,
            fog_most: 0.72,
            sky_tint: [1.14, 1.24, 1.16],
        },
        // The mountain (Arena 30): a winter's sun low in the south over the
        // snow, a clear cold sky, blue in the shadows; the air clear far
        // off, a thin haze over the valley.
        10 => Weather {
            floor: image::SNOW,
            floor_tint: [1.0; 3],
            sun_dir: [0.35, 0.5, -0.79],
            sun: [1.15, 1.08, 0.98],
            sky: [0.62, 0.7, 0.84],
            ground: [0.56, 0.6, 0.68],
            fog: [0.8, 0.86, 0.94],
            fog_start: 30.0,
            fog_full: 260.0,
            fog_most: 0.7,
            sky_tint: [1.12, 1.22, 1.4],
        },
        // The archipelago (Arena 31): a summer's evening, the sun in the
        // west over the sea. Its light is its place's own (`crate::skar`);
        // this is only what it is before that is read.
        11 => Weather {
            floor: image::ICE,
            floor_tint: [1.0; 3],
            sun_dir: [-0.79, 0.59, -0.17],
            sun: [1.3, 1.06, 0.78],
            sky: [0.56, 0.62, 0.74],
            ground: [0.3, 0.34, 0.36],
            fog: [0.86, 0.78, 0.74],
            fog_start: 30.0,
            fog_full: 260.0,
            fog_most: 0.75,
            sky_tint: [1.3, 1.22, 1.24],
        },
        // Virveln (Arena 32): a summer's evening at the speedway, the sun
        // low in the west over the stands, the light warm, the sky
        // clear.
        12 => Weather {
            floor: image::ASPHALT,
            floor_tint: [0.9, 0.9, 0.92],
            sun_dir: [-0.7, 0.42, 0.58],
            sun: [1.36, 1.04, 0.74],
            sky: [0.54, 0.6, 0.76],
            ground: [0.3, 0.3, 0.32],
            fog: [0.9, 0.78, 0.7],
            fog_start: 40.0,
            fog_full: 300.0,
            fog_most: 0.7,
            sky_tint: [1.34, 1.18, 1.16],
        },
        // Lavinen (Arena 33): the polar twilight on a mountain in the snow,
        // the sun just over the horizon in the south, its light rose and
        // long; the sky violet going pink towards it, the shadows deep
        // blue on the snow; a cold haze not far off.
        13 => Weather {
            floor: image::SNOW,
            floor_tint: [0.95, 0.96, 1.0],
            sun_dir: [0.28, 0.24, -0.93],
            sun: [1.3, 0.92, 0.86],
            sky: [0.5, 0.5, 0.74],
            ground: [0.46, 0.5, 0.64],
            fog: [0.84, 0.76, 0.86],
            fog_start: 26.0,
            fog_full: 220.0,
            fog_most: 0.72,
            sky_tint: [1.22, 1.02, 1.34],
        },
        // The ruins: the sun high and hard.
        _ => Weather {
            floor: image::SAND,
            floor_tint: [0.82, 0.8, 0.78],
            sun_dir: [-0.3, 0.88, -0.32],
            sun: [1.22, 1.1, 0.92],
            sky: [0.56, 0.56, 0.54],
            ground: [0.5, 0.42, 0.3],
            fog: [0.93, 0.85, 0.72],
            fog_start: 34.0,
            fog_full: 250.0,
            fog_most: 0.75,
            sky_tint: [1.41, 1.28, 1.1],
        },
    }
}

/// Where the sun of a theme is: the way towards it.
#[cfg(test)]
pub(crate) fn sun_of(theme: u8) -> V3 {
    weather(theme).sun_dir
}

/// A model the page has built: not yet, built and empty (a look no solid
/// of a map has), or uploaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Up {
    Not,
    Empty,
    Is(ModelId),
}

impl Up {
    fn id(self) -> Option<ModelId> {
        match self {
            Up::Is(id) => Some(id),
            _ => None,
        }
    }
    fn done(self) -> bool {
        self != Up::Not
    }
}

/// What the page has uploaded: for each map its floor, its ground beyond
/// the fence, what stands out there and a model for each look; and the
/// shapes every map shares: the parts of a figure in each team's
/// clothes, the weapons, the small things.
pub struct Three {
    /// Skärgården's dress, and the meshes and triangles of the page's own
    /// that the frame before drew.
    pub skar: crate::skar::Skar,
    /// The player's own hands, and the weapons made for them.
    pub hands: crate::hands::Hands,
    /// The two teams' figures.
    pub teams: crate::lag::Teams,
    looks: [[[Up; models::LOOK_PARTS]; look::LOOKS]; MAPS.len()],
    /// The looks each map has solids of, a bit each, once worked out
    /// (none yet, 0): a look a map has none of is nothing, at once,
    /// without a look through all its solids for each of its parts
    /// (Arena 30: with five more looks that took a frame's room).
    look_mask: [u64; MAPS.len()],
    /// The faces of each that look away from the sun, which cast no
    /// shadow (`models::solids_by`), built with it.
    away: [[[Up; models::LOOK_PARTS]; look::LOOKS]; MAPS.len()],
    floors: [Up; MAPS.len()],
    outskirts: [Up; MAPS.len()],
    horizons: [[Up; models::HORIZON_PARTS]; MAPS.len()],
    marks: [Up; MAPS.len()],
    /// The sky of each map: its glow is where the map's sun is.
    domes: [Up; MAPS.len()],
    /// The shade on the floor about the foot of what stands on it.
    skirts: [[Up; models::SKIRT_PARTS]; MAPS.len()],
    parts: [[Up; part::PARTS]; figures::AGENTS],
    /// The same as seen from far off ([`FIGURE_FAR`]).
    far_parts: [[Up; part::PARTS]; figures::AGENTS],
    arms: [Up; weapons::WEAPONS.len()],
    /// The knives of other makes, by make (the first is the knife of
    /// `arms`, and is not used).
    blades: [Up; weapons::blade::KINDS],
    /// The butterfly knife's handles and its blade apart, for the hand:
    /// the blade turns between them (`crate::arms::butterfly`).
    butterfly: [Up; 2],
    cube: Up,
    flash: Up,
    ball: Up,
    /// A cloud of smoke's heap (`models::cloud`), and its shape for what
    /// it costs to draw.
    cloud: Up,
    lumpy: Shape,
    ring: Up,
    hole: Up,
    /// The grenades, by kind.
    /// The grenades', and after them a launcher's round (`nade::SHELL`).
    nades: [Up; nade::KINDS + 1],
    /// Where everyone is on their own: a vest with a helmet on the
    /// ground, and the wall of the ring.
    vest: Up,
    wall: Up,
    flame: Up,
    scorch: Up,
    /// The ball's corners and triangles, kept to reckon what the client
    /// charges for drawing one ([`Shape::charge`]).
    round: Shape,
    /// The hole's corners and triangles, for what a shot's hole costs.
    flat: Shape,
    /// The grid of the solids of the map whose looks are being built,
    /// and the weights of the solids of the look being built (map, look),
    /// kept from one of its parts to the next (`models::solids_by`).
    grid: Option<(usize, models::Grid)>,
    weights: Option<(usize, u8, Vec<usize>)>,
    /// The props' shapes (`props::shape`), shared by every map that has
    /// them.
    props: [Up; props::SHAPES],
    /// Whether to hold back what is dear to build: a map's skirts, the
    /// smoke's heap, a weapon or a knife of pieces, an agent's part as
    /// seen from far off. Set by the page in play after a frame that drew
    /// much (granskning 0087, fynd 1).
    pub hold: bool,
    /// Whether someone rides a bike (Arena 19): then a bike's shapes are
    /// built while the page holds back too, or the rider would sit on
    /// nothing (granskning 0088, fynd 6).
    pub ridden: bool,
    /// The factions the two teams of the match are of (Arena 24): their
    /// agents' parts are built as soon as the grenades' models are, before
    /// the other factions' and the sounds (`Three::worn_ready`).
    pub worn: [u8; 2],
    /// Every figure drawn, out of view too: for the tests of which part
    /// is drawn.
    #[cfg(test)]
    pub see_all: bool,
    /// Models built so far, out of all.
    pub built: usize,
    /// What a frame draws after its meshes, gathered while they are
    /// drawn (ABI 1.5): the lights and the glass.
    after: core::cell::RefCell<After>,
}

/// The point lights and the glass of a frame (SPEC appendix H), drawn
/// after its meshes: the brightest lights near the eye, and the glass
/// from the farthest to the nearest, so that each is laid over what is
/// behind it.
#[derive(Default)]
struct After {
    /// Each light with how much it is seen: brighter and nearer first.
    lights: Vec<(f32, Light)>,
    /// Each glass with how far it is from the eye.
    glass: Vec<(f32, ModelId, Glass)>,
    /// Where the eye is this frame.
    eye: V3,
    /// The eye, for how much of the view a light may reach.
    view: Option<Eye>,
    /// What the lights may cost this frame, in the client's units, and
    /// what the world's polygons cost at most in the window
    /// ([`world_parts`]).
    light_budget: f32,
    world: f32,
}

/// The most point lights a frame draws: each makes what it lights cost
/// more to draw (SPEC-9.3.3).
const MOST_LIGHTS: usize = 4;

/// The lights a frame draws of `lights` (each with its weight), the
/// heaviest first, at most [`MOST_LIGHTS`], none that lights nothing seen,
/// and as many as `budget` pays for: a light makes what it reaches cost a quarter more (SPEC-9.3.3),
/// and it may reach as much of the world's polygons in the window
/// (`world`, [`world_parts`]) as it covers of the view ([`covers`]).
fn chosen(lights: &mut [(f32, Light)], eye: Option<&Eye>, budget: f32, world: f32) -> Vec<Light> {
    lights.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut spent = 0.0;
    let mut out = Vec::new();
    for (_, l) in lights.iter() {
        if out.len() == MOST_LIGHTS {
            break;
        }
        let seen = covers(eye, l);
        let cost = 0.25 * world * seen;
        // One whose reach is all behind the eye lights nothing seen.
        if seen <= 0.0 || spent + cost > budget {
            continue;
        }
        spent += cost;
        out.push(*l);
    }
    out
}

/// How much of the view light `l` may reach, 0 to 1: nothing when its
/// reach is all behind the eye, the disc its reach makes in the window as
/// a part of it, and with the eye in its reach half the view: what is
/// beyond its reach there, the far half of what is seen, it does not
/// reach. In Arena's cases a fire about the eye adds about a fiftieth of
/// the frame's budget (`ielden`, `napalm`), where this reckons a
/// thirtieth.
fn covers(eye: Option<&Eye>, l: &Light) -> f32 {
    let Some(eye) = eye else {
        return 1.0;
    };
    let rel = sub(l.at, eye.at);
    if dot(rel, rel) <= l.reach * l.reach {
        return 0.5;
    }
    let ahead = dot(rel, eye.axes().2);
    if ahead + l.reach <= NEAR {
        return 0.0;
    }
    let r = eye.focal * l.reach / ahead.max(l.reach);
    let window = 4.0 * eye.centre[0] * eye.centre[1];
    (core::f32::consts::PI * r * r / window.max(1.0)).min(0.5)
}

impl Job {
    /// The map the model is of, if it is of one.
    fn map(self) -> Option<usize> {
        match self {
            Job::Floor(k)
            | Job::Outskirts(k)
            | Job::Horizon(k, _)
            | Job::Marks(k)
            | Job::Dome(k)
            | Job::Skirts(k, _)
            | Job::Look(k, _, _)
            | Job::Prop(k, _) => Some(k),
            _ => None,
        }
    }
}

/// Every model the page builds, in the order it builds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Job {
    Floor(usize),
    Outskirts(usize),
    Horizon(usize, usize),
    Marks(usize),
    Dome(usize),
    Skirts(usize, usize),
    Look(usize, u8, u8),
    /// A prop's shape (`props::shape`), of a map that has it.
    Prop(usize, usize),
    Part(usize, usize),
    /// The same as seen from far off (`figures::far_of`).
    FarPart(usize, usize),
    Arm(u8),
    Blade(u8),
    Butterfly(bool),
    Cube,
    Flash,
    Ball,
    Cloud,
    Ring,
    Hole,
    Nade(u8),
    Vest,
    Wall,
    Flame,
    Scorch,
}

/// How many models the map `k` is drawn with of its own: all but its
/// skirts, which it can be played without (they are shade on the floor),
/// and which come once what every map needs is up; and but its bikes'
/// shapes, which come after them (Arena 19).
const _: () = assert!(look::LOOKS <= 64, "a look a bit of `Three::look_mask`");
const OWN_JOBS: usize =
    4 + models::HORIZON_PARTS + look::LOOKS * models::LOOK_PARTS + props::SHAPES
        - 2 * (props::NEAR_SHAPES - props::shape::BIKE_PAINT);
const SHARED_JOBS: usize = 5 + 2 * (part::PARTS - 1) + FIRST_ARMS as usize;
/// The weapons there were before Arena 5, whose models come with what
/// every map needs; those that came then, and the knives of other makes,
/// come after it, with the grenades.
const FIRST_ARMS: u8 = 7;

/// The parts of each side's first agent (`figures`), but the head under
/// a helmet: what a map needs to be played. Until the other agents are
/// built, each is drawn as the first of its side ([`Three::body`]).
fn first_parts() -> impl Iterator<Item = Job> {
    [0, figures::TO_A_SIDE].into_iter().flat_map(|a| {
        (0..part::PARTS)
            .filter(|&p| p != part::HEAD_BARE)
            .map(move |p| Job::Part(a, p))
    })
}

/// The other parts of every agent of the two sides, built after what a
/// map needs; but a head under a helmet that is the agent's head (one who
/// wears nothing on it), which is drawn as the head ([`Three::body`]).
fn other_parts() -> impl Iterator<Item = Job> {
    agents_parts(0..2 * figures::TO_A_SIDE)
}

/// The parts of the factions' agents (Arena 24), after the grenades'
/// fire and smoke: until one is up, a figure is drawn as its faction's
/// first, or the blue side's.
fn faction_parts() -> impl Iterator<Item = Job> {
    agents_parts(2 * figures::TO_A_SIDE..figures::AGENTS)
}

/// The parts of `agents` that [`other_parts`] says.
fn agents_parts(agents: core::ops::Range<usize>) -> impl Iterator<Item = Job> {
    agents
        .flat_map(|a| (0..part::PARTS).map(move |p| Job::Part(a, p)))
        .filter(|j| !first_parts().any(|f| f == *j))
        .filter(|&j| j != Job::Part(0, part::HEAD_BARE))
        .filter(|&j| j != Job::Part(figures::TO_A_SIDE, part::HEAD_BARE))
        .filter(|j| match *j {
            Job::Part(a, p) if p == part::HEAD_BARE => {
                figures::shape_of(a, part::HEAD_BARE) != figures::shape_of(a, part::HEAD)
            }
            _ => true,
        })
}

/// The parts of `agents` as they are seen from far off: each that it
/// wears, but a head under a helmet that is its head.
fn far_parts_of(agents: core::ops::Range<usize>) -> impl Iterator<Item = Job> {
    agents
        .flat_map(|a| (0..part::PARTS).map(move |p| (a, p)))
        .filter(|&(a, p)| figures::shape_of(a, p).is_some())
        .filter(|&(a, p)| {
            p != part::HEAD_BARE
                || figures::shape_of(a, part::HEAD_BARE) != figures::shape_of(a, part::HEAD)
        })
        .map(|(a, p)| Job::FarPart(a, p))
}

/// Whether the lamp of explosive `left` ms from going off is lit: a
/// blink a second at first, five a second in its last second (Arena 27).
fn blink(left: i64) -> bool {
    let every = if left > 1_000 { 1_000 } else { 200 };
    left.rem_euclid(every) < every / 3
}

/// Whether prop shape `s` is a bike's (`props::shape::BIKE_PAINT`).
fn is_bike(s: usize) -> bool {
    s % props::NEAR_SHAPES >= props::shape::BIKE_PAINT
}

/// All the jobs, the map `first` first.
fn jobs(first: usize) -> impl Iterator<Item = Job> {
    let maps = (0..MAPS.len()).map(move |k| (first + k) % MAPS.len());
    let shared = [Job::Cube, Job::Flash, Job::Ball, Job::Ring, Job::Hole]
        .into_iter()
        .chain(first_parts())
        .chain((0..FIRST_ARMS).map(Job::Arm))
        // The factions' own weapons (Arena 25): the infiltrators begin
        // with theirs, and the others are bought at once. (After them the
        // weapons there were before come ten frames later: the cases that
        // show those run so much longer, granskning 0102, fynd 3.)
        .chain((weapons::SILENCED..weapons::WEAPONS.len() as u8).map(Job::Arm));
    let later = [
        Job::Cloud,
        Job::Part(0, part::HEAD_BARE),
        Job::Part(figures::TO_A_SIDE, part::HEAD_BARE),
    ]
    .into_iter()
    .chain((FIRST_ARMS..weapons::LAUNCHER).map(Job::Arm))
    .chain((1..weapons::blade::KINDS as u8).map(Job::Blade))
    .chain([Job::Butterfly(false), Job::Butterfly(true)])
    .chain((0..=nade::KINDS as u8).map(Job::Nade))
    // The launcher after what was there before it (Arena 18), and its
    // round.
    .chain((weapons::LAUNCHER..weapons::SILENCED).map(Job::Arm))
    // The six's other agents after the grenades' fire and smoke, so
    // that a match's factions come before them (`Three::worn`, granskning
    // 0099, fynd 3).
    .chain([Job::Vest, Job::Flame, Job::Scorch])
    .chain(other_parts());
    let own = |k: usize| {
        [
            Job::Floor(k),
            Job::Outskirts(k),
            Job::Marks(k),
            Job::Dome(k),
        ]
        .into_iter()
        .chain((0..models::HORIZON_PARTS).map(move |p| Job::Horizon(k, p)))
        .chain((0..(look::LOOKS * models::LOOK_PARTS) as u8).map(move |j| {
            Job::Look(
                k,
                j / models::LOOK_PARTS as u8,
                j % models::LOOK_PARTS as u8,
            )
        }))
        .chain(
            (0..props::SHAPES)
                .filter(|&s| !is_bike(s))
                .map(move |s| Job::Prop(k, s)),
        )
    };
    let skirts = |k: usize| (0..models::skirt_parts(&MAPS[k])).map(move |p| Job::Skirts(k, p));
    // A bike's shapes after what the map needs to be played and what
    // every map needs, before its skirts (Arena 19): what was built
    // before them is built in the frames it was, and a game on Staden
    // has its bikes a few seconds in.
    let bikes = move |k: usize| {
        (0..props::SHAPES)
            .filter(move |&s| is_bike(s))
            .map(move |s| Job::Prop(k, s))
    };
    let rest = maps
        .skip(1)
        .flat_map(move |k| own(k).chain(skirts(k)).chain(bikes(k)));
    // The first map's own, then what every map needs, then the first
    // map's skirts, then the others.
    // (The grenades, the new weapons and the knives of other makes come
    // after what the first map needs to be played: none is often in a
    // hand in the first seconds, and none is drawn until its model is
    // up.)
    // The agents' parts as they are seen from far off come after the rest
    // of what every map needs: until one is up, a figure's part is drawn
    // as near.
    own(first)
        .chain(shared)
        .chain(bikes(first))
        // The ring's wall, with what a map of the last one standing needs
        // to be played (Arena 19: on Staden it came too late after the
        // map's many own models).
        .chain([Job::Wall])
        .chain(skirts(first))
        .chain(later)
        // The factions' parts after the six's as they are seen far off:
        // a match's two come first on their own (`Three::worn`), and
        // where everyone is on their own nobody wears them (granskning
        // 0099, fynd 3).
        .chain(far_parts_of(0..2 * figures::TO_A_SIDE))
        .chain(faction_parts())
        .chain(far_parts_of(2 * figures::TO_A_SIDE..figures::AGENTS))
        .chain(rest)
}

impl Default for Three {
    fn default() -> Self {
        Self::new()
    }
}

impl Three {
    pub fn new() -> Three {
        Three {
            skar: crate::skar::Skar::new(),
            hands: crate::hands::Hands::new(),
            teams: crate::lag::Teams::new(),
            looks: [[[Up::Not; models::LOOK_PARTS]; look::LOOKS]; MAPS.len()],
            look_mask: [0; MAPS.len()],
            away: [[[Up::Not; models::LOOK_PARTS]; look::LOOKS]; MAPS.len()],
            floors: [Up::Not; MAPS.len()],
            outskirts: [Up::Not; MAPS.len()],
            horizons: [[Up::Not; models::HORIZON_PARTS]; MAPS.len()],
            marks: [Up::Not; MAPS.len()],
            domes: [Up::Not; MAPS.len()],
            skirts: [[Up::Not; models::SKIRT_PARTS]; MAPS.len()],
            parts: [[Up::Not; part::PARTS]; figures::AGENTS],
            far_parts: [[Up::Not; part::PARTS]; figures::AGENTS],
            arms: [Up::Not; weapons::WEAPONS.len()],
            blades: [Up::Not; weapons::blade::KINDS],
            butterfly: [Up::Not; 2],
            cube: Up::Not,
            flash: Up::Not,
            ball: Up::Not,
            cloud: Up::Not,
            lumpy: Shape {
                at: Vec::new(),
                tri: Vec::new(),
            },
            nades: [Up::Not; nade::KINDS + 1],
            vest: Up::Not,
            wall: Up::Not,
            flame: Up::Not,
            scorch: Up::Not,
            ring: Up::Not,
            hole: Up::Not,
            round: Shape::default(),
            flat: Shape::default(),
            grid: None,
            weights: None,
            props: [Up::Not; props::SHAPES],
            hold: false,
            ridden: false,
            worn: [arena_rules::faction::NONE; 2],
            #[cfg(test)]
            see_all: false,
            built: 0,
            after: core::cell::RefCell::new(After::default()),
        }
    }

    /// Whether every model is built, the map `first`'s first.
    #[cfg(test)]
    pub fn all_built(&self, first: usize) -> bool {
        jobs(first).all(|j| self.done(j))
    }

    /// Forget the agents' parts as seen from far off, so that every
    /// figure is drawn with its near ones, and draw every figure, in view
    /// or not: for the tests of which part is drawn.
    #[cfg(test)]
    pub fn without_far_parts(&mut self) {
        self.far_parts = [[Up::Not; part::PARTS]; figures::AGENTS];
        self.see_all = true;
    }

    /// A point light this frame at `at`, of `color`, reaching `reach`
    /// (SPEC-H.3.1), seen from `eye`: the brightest and nearest are drawn.
    fn shine(&self, at: V3, color: V3, reach: f32, eye: V3) {
        let d = away(eye, at);
        let bright = color[0].max(color[1]).max(color[2]);
        if bright <= 0.0 || d > reach + FAR {
            return;
        }
        let weight = bright * reach / (1.0 + d * d);
        self.after.borrow_mut().lights.push((
            weight,
            Light {
                at,
                color: color.map(|c| c.clamp(0.0, 64.0)),
                reach,
            },
        ));
    }

    /// A glass this frame (SPEC-H.3.2), drawn after the meshes with the
    /// others from the farthest from `eye` to the nearest.
    fn lay(&self, id: ModelId, g: &Glass, eye: V3) {
        let at = [g.matrix[3], g.matrix[7], g.matrix[11]];
        let mut g = *g;
        for c in &mut g.tint {
            *c = c.clamp(0.0, 64.0);
        }
        g.gloss = g.gloss.clamp(0.0, 1.0);
        g.opacity = g.opacity.clamp(0.0, 1.0);
        self.after.borrow_mut().glass.push((away(eye, at), id, g));
    }

    /// After the meshes: the layer in linear light (`look`), the lights,
    /// how light falls and the picture is finished on map `theme`, the
    /// images' relief (SPEC-I.2.1), and the glass gathered while they were
    /// drawn (SPEC-H.2.1).
    fn finish(
        &self,
        f: &mut Frame,
        theme: u8,
        dress: Option<(&Scene, &View, f32)>,
    ) -> Result<(), VyError> {
        let mut after = self.after.borrow_mut();
        let (after_budget, after_world) = (after.light_budget, after.world);
        let After {
            lights,
            glass,
            view,
            ..
        } = &mut *after;
        f.look(&dress.map_or_else(|| look_of(theme), |d| self.skar.look(d.2)))?;
        for l in chosen(lights, view.as_ref(), after_budget, after_world) {
            f.light(&l)?;
        }
        f.shade(&dress.map_or_else(|| shade_of(theme), |_| self.skar.shade()))?;
        f.grade(&dress.map_or_else(|| grade_of(theme), |_| self.skar.grade()))?;
        // (Nothing of the other maps' is seen on one in its own dress.)
        let reliefs = if dress.is_some() { &[][..] } else { &RELIEFS };
        for &(image, depth) in reliefs {
            f.relief(&Relief {
                image: ResourceId(image),
                depth,
            })?;
        }
        // What the hands are made of: every relief before the first matter,
        // and what bends after them.
        self.hands.reliefs(f)?;
        self.teams.reliefs(f)?;
        let mut own = self.hands.matters();
        own.extend(self.teams.matters());
        match dress {
            Some((_, v, _)) => self.skar.matters(f, v.now, &own)?,
            None => own.iter().try_for_each(|m| f.matter(m))?,
        }
        self.hands.bends(f)?;
        self.teams.bends(f)?;
        // (As many triangles as they cost: eight a triangle.)
        let fuel = ((self.hands.fuel() + self.teams.fuel()) / 8.0) as u64;
        tally(|t| t.drawn.fetch_add(fuel, Relaxed));
        if let Some((scene, v, _)) = dress {
            self.skar.grows(f, scene, &v.eye, v.now)?;
        }
        glass.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, id, g) in glass.iter() {
            f.glass(*id, g)?;
        }
        lights.clear();
        glass.clear();
        Ok(())
    }

    /// Whether `model` is the ball, as the client has it, and what the
    /// balls of a frame may cost, in windows: the clouds' own, the puffs
    /// on them, and the explosions'.
    #[cfg(test)]
    pub(crate) fn ball_is(&self, model: i32) -> bool {
        self.ball.id().is_some_and(|id| id.get() as i32 == model)
    }

    /// Whether `model` is a cloud of smoke's heap (`models::cloud`).
    #[cfg(test)]
    pub(crate) fn heap_is(&self, model: i32) -> bool {
        self.cloud.id().is_some_and(|id| id.get() as i32 == model)
    }

    #[cfg(test)]
    pub(crate) fn shares(eye: &Eye, scale: f32) -> [f32; 3] {
        let all = Shares::of(eye, scale);
        [all.smoke, all.puffs, all.blasts]
    }

    /// How many models there are to build.
    pub fn total() -> usize {
        jobs(0).count()
    }

    fn slot(&mut self, job: Job) -> &mut Up {
        match job {
            Job::Floor(k) => &mut self.floors[k],
            Job::Outskirts(k) => &mut self.outskirts[k],
            Job::Horizon(k, p) => &mut self.horizons[k][p],
            Job::Marks(k) => &mut self.marks[k],
            Job::Look(k, l, p) => &mut self.looks[k][usize::from(l)][usize::from(p)],
            Job::Prop(_, s) => &mut self.props[s],
            Job::Dome(k) => &mut self.domes[k],
            Job::Skirts(k, p) => &mut self.skirts[k][p],
            Job::Part(t, p) => &mut self.parts[t][p],
            Job::FarPart(t, p) => &mut self.far_parts[t][p],
            Job::Arm(a) => &mut self.arms[usize::from(a)],
            Job::Blade(k) => &mut self.blades[usize::from(k)],
            Job::Butterfly(b) => &mut self.butterfly[usize::from(b)],
            Job::Cube => &mut self.cube,
            Job::Flash => &mut self.flash,
            Job::Ball => &mut self.ball,
            Job::Cloud => &mut self.cloud,
            Job::Ring => &mut self.ring,
            Job::Hole => &mut self.hole,
            Job::Nade(k) => &mut self.nades[usize::from(k)],
            Job::Vest => &mut self.vest,
            Job::Wall => &mut self.wall,
            Job::Flame => &mut self.flame,
            Job::Scorch => &mut self.scorch,
        }
    }

    fn done(&self, job: Job) -> bool {
        // A map in its own dress is its floor alone: all of it is built as
        // that (`crate::skar`).
        if !matches!(job, Job::Floor(_)) && job.map().is_some_and(crate::skar::on) {
            return true;
        }
        let up = match job {
            Job::Floor(k) => self.floors[k],
            Job::Outskirts(k) => self.outskirts[k],
            Job::Horizon(k, p) => self.horizons[k][p],
            Job::Marks(k) => self.marks[k],
            // A look the map has none of, once that is known, is done
            // without a look through the jobs for each of its parts
            // (Arena 32: with six more looks and a ninth map, those looks
            // took a frame's room on Varvet).
            Job::Look(k, l, _) if self.look_mask[k] != 0 && self.look_mask[k] & 1u64 << l == 0 => {
                return true
            }
            Job::Look(k, l, p) => self.looks[k][usize::from(l)][usize::from(p)],
            // A shape the map has no prop of is none of its own; but a
            // race's track has the bikes everyone rides (Arena 32).
            Job::Prop(k, s)
                if !props::uses(&MAPS[k], s) && !(is_bike(s) && MAPS[k].plays(mode::RACE)) =>
            {
                return true
            }
            Job::Prop(_, s) => self.props[s],
            Job::Dome(k) => self.domes[k],
            Job::Skirts(k, p) => self.skirts[k][p],
            Job::Part(t, p) => self.parts[t][p],
            Job::FarPart(t, p) => self.far_parts[t][p],
            Job::Arm(a) => self.arms[usize::from(a)],
            Job::Blade(k) => self.blades[usize::from(k)],
            Job::Butterfly(b) => self.butterfly[usize::from(b)],
            Job::Cube => self.cube,
            Job::Flash => self.flash,
            Job::Ball => self.ball,
            Job::Cloud => self.cloud,
            Job::Ring => self.ring,
            Job::Hole => self.hole,
            Job::Nade(k) => self.nades[usize::from(k)],
            Job::Vest => self.vest,
            Job::Wall => self.wall,
            Job::Flame => self.flame,
            Job::Scorch => self.scorch,
        };
        up.done()
    }

    /// The model of weapon `wid`, of make `make` if it is the knife.
    fn arm(&self, wid: u8, make: u8) -> Option<ModelId> {
        if wid == weapons::KNIFE && make > 0 {
            if let Some(id) = self.blades[usize::from(make).min(weapons::blade::KINDS - 1)].id() {
                return Some(id);
            }
        }
        // Nothing for what is no weapon.
        self.arms.get(usize::from(wid)).and_then(|up| up.id())
    }

    /// Whether weapon `id`'s model is uploaded, the knife's of make
    /// `make`: then the shop shows it ([`Showcase`]).
    pub fn has_arm(&self, id: u8, make: u8) -> bool {
        self.arm(id, make).is_some() && self.cube.id().is_some()
    }

    /// The shop's picture ([`Showcase`]): its card, unlit, a little
    /// larger than its place so that the panel's edge round it is the
    /// panel's; and the weapon, side on with the barrel to the right, as
    /// large as the place allows, turned to and fro by a sixth of a
    /// quarter turn either way. The scene's sun lights it as it lights
    /// the world from where the eye looks, and more so when the sun is
    /// before the eye and the side seen is in its shadow.
    fn showcase(&self, f: &mut Frame, v: &View, sun: V3) -> Result<(), VyError> {
        let Some(s) = v.showcase else {
            return Ok(());
        };
        let (Some(gun), Some(card)) = (self.arm(s.id, s.make), self.cube.id()) else {
            return Ok(());
        };
        let eye = &v.eye;
        let world = eye.world();
        // A place in the window, at a depth along the eye's line.
        let across = |x: f32, depth: f32| (x - eye.centre[0]) * depth / eye.focal;
        let up = |y: f32| -(y - eye.centre[1]);
        let r = s.r;
        let (d, k) = (SHOWCASE_BACK, SHOWCASE_BACK / eye.focal);
        let mid = [across(r.x + r.w / 2.0, d), up(r.y + r.h / 2.0) * k, d];
        let card_m = mul(
            &world,
            &mul(
                &shift(mid),
                &crate::math::sized([(r.w + 6.0) * k, (r.h + 6.0) * k, 0.001]),
            ),
        );
        let mut m = Mesh::new(card_m);
        m.unlit = true;
        m.casts = false;
        m.receives = false;
        m.tint = s.back.map(|c| f32::from(c) / 255.0);
        put(f, card, &m)?;
        // The weapon: its side's bounds, fitted to the place.
        let flats = crate::arms::side(&crate::arms::pieces_of(s.id, s.make));
        let [z0, y0, z1, y1] = crate::arms::bounds(&flats);
        let (w, h) = ((z1 - z0).max(0.01), (y1 - y0).max(0.01));
        let d = SHOWCASE_AT;
        let k = d / eye.focal;
        let fit = ((r.w - 44.0) / w).min((r.h - 24.0) / h) * k;
        let at = [across(r.x + r.w / 2.0, d), up(r.y + r.h / 2.0) * k, d];
        let sway = 0.26 * sin(v.now as f32 / 1000.0 * 0.9);
        let sun = unit(sun, [0.0, 1.0, 0.0]);
        let ahead = eye.axes().2;
        let behind = dot(sun, ahead).max(0.0);
        let model = mul(
            &shift(at),
            &mul(
                &turn_y(TAU / 4.0 + sway),
                &mul(
                    &crate::math::sized([fit, fit, fit]),
                    &shift([0.0, -(y0 + y1) / 2.0, -(z0 + z1) / 2.0]),
                ),
            ),
        );
        let mut m = Mesh::new(mul(&world, &model));
        m.image = Some(ResourceId(image::METAL));
        m.gloss = 0.5;
        m.casts = false;
        m.receives = false;
        let lift = 1.25 + 0.6 * behind;
        m.tint = [lift, lift, lift];
        put(f, gun, &m)
    }

    /// Whether the grenades are uploaded, and the fire of napalm.
    /// Whether a bike's shapes are up, near and far (Arena 32: in a race
    /// every figure rides one from the start, and the bikes are built
    /// with what the map needs, not after the sounds as on Staden).
    pub fn bikes_ready(&self) -> bool {
        (0..props::SHAPES)
            .filter(|&s| is_bike(s))
            .all(|s| self.props[s].done())
    }

    pub fn nades_ready(&self) -> bool {
        self.nades.iter().all(|u| u.done()) && self.flame.done() && self.scorch.done()
    }

    /// The agents of the factions [`Three::worn`].
    fn worn_agents(&self) -> impl Iterator<Item = core::ops::Range<usize>> + use<> {
        let worn = self.worn;
        worn.into_iter()
            .filter(|&f| f < arena_rules::faction::COUNT)
            .map(|f| {
                let first = 2 * figures::TO_A_SIDE + usize::from(f) * figures::TO_A_FACTION;
                first..first + figures::TO_A_FACTION
            })
    }

    /// Their parts as they are seen near, then far off.
    fn worn_jobs(&self) -> impl Iterator<Item = Job> + use<> {
        self.worn_agents()
            .flat_map(agents_parts)
            .chain(self.worn_agents().flat_map(far_parts_of))
    }

    /// The agent figure `i` is drawn as (Arena 24): its own ([`agent`])
    /// once all its parts are up; a faction's not yet up as the first of
    /// its faction when that one is, else as the agent its side had
    /// before the factions, so that the two teams are not drawn alike
    /// while their clothes load (granskning 0099, fynd 2).
    fn dressed(&self, c: &Client, i: usize) -> usize {
        let a = agent(c, i);
        if a < 2 * figures::TO_A_SIDE || self.agent_up(a) {
            return a;
        }
        let first = figures::first_of(a);
        if self.agent_up(first) {
            return first;
        }
        let team = c.world.fig[i.min(SLOTS - 1)].team();
        // (Two by two in a race, Arena 32.)
        figures::agent_of(usize::from(team % 2), i)
    }

    /// Whether every part agent `a` wears is uploaded (as it is seen near).
    fn agent_up(&self, a: usize) -> bool {
        agents_parts(a..a + 1).all(|j| self.done(j))
    }

    /// Whether the parts of the factions the match is of are uploaded, as
    /// they are seen near.
    pub fn worn_ready(&self) -> bool {
        self.worn_agents()
            .flat_map(agents_parts)
            .all(|j| self.done(j))
    }

    /// Whether everything the map `k` is drawn with is uploaded.
    pub fn ready(&self, k: usize) -> bool {
        jobs(k).take(OWN_JOBS + SHARED_JOBS).all(|j| self.done(j))
    }

    /// Build and upload the next model the map `first` needs, or any
    /// other; false when there is nothing left. A look that no solid of
    /// a map has makes no model, and the next is built at once: a map
    /// with few looks is not kept waiting for those of others.
    ///
    /// Without `others`, only what the map `first` and every map need:
    /// the models of the other maps wait (they are not drawn while this
    /// one is played, and building them takes a frame's room from it).
    pub fn build(&mut self, first: usize, others: bool) -> Result<bool, VyError> {
        loop {
            match self.build_one(first, others)? {
                Some(Up::Empty) => continue,
                Some(_) => return Ok(true),
                None => return Ok(false),
            }
        }
    }

    /// Build the next model, and say what came of it; none when every
    /// model is built.
    fn build_one(&mut self, first: usize, others: bool) -> Result<Option<Up>, VyError> {
        let dear = |j: &Job| {
            matches!(
                j,
                Job::Skirts(..)
                    | Job::Cloud
                    | Job::Arm(_)
                    | Job::Blade(_)
                    | Job::Butterfly(_)
                    | Job::FarPart(..)
            ) || (!self.ridden && matches!(j, Job::Prop(_, s) if is_bike(*s)))
                // A faction's agent not worn in this match (Arena 24).
                || matches!(j, Job::Part(a, _) if *a >= 2 * figures::TO_A_SIDE)
        };
        // (After what the map, the hands and the grenades need, before the
        // other factions' and the parts seen from far off.)
        // (Once the grenades are up, before the six's other parts:
        // granskning 0099, fynd 3. Far off only where there is room.)
        let worn = if self.nades_ready() {
            self.worn_jobs()
                .find(|j| !self.done(*j) && !(self.hold && matches!(j, Job::FarPart(..))))
        } else {
            None
        };
        let Some(job) = worn.or_else(|| {
            jobs(first).find(|j| {
                !self.done(*j)
                    && (others || j.map().is_none_or(|k| k == first))
                    && !(self.hold && dear(j))
            })
        }) else {
            return Ok(None);
        };
        if let Job::Floor(k) = job {
            if crate::skar::on(k) {
                if self.skar.builds()? {
                    *self.slot(job) = Up::Empty;
                    self.built += 1;
                }
                return Ok(Some(Up::Not));
            }
        }
        // An agent's part is read from the figures' file straight into
        // what is uploaded (`figures::figure_bytes`).
        if let Job::Prop(_, k) = job {
            *self.slot(job) = up(&props::prop_bytes(k))?;
            self.built += 1;
            return Ok(Some(*self.slot(job)));
        }
        if let Job::Part(a, p) | Job::FarPart(a, p) = job {
            let bytes = figures::figure_bytes(a, p, matches!(job, Job::FarPart(..)));
            let up = if bytes.len() <= 8 {
                Up::Empty
            } else {
                up(&bytes)?
            };
            *self.slot(job) = up;
            self.built += 1;
            return Ok(Some(up));
        }
        let model: Model = match job {
            Job::Floor(k) => {
                // A large map's floor in larger squares: fewer of them to
                // upload, as the client counts every byte of a model.
                let map = &MAPS[k];
                let cell = if map.hx > 40 * arena_rules::geo::M {
                    8.0
                } else {
                    4.0
                };
                models::floor(models::metres(map.hx), models::metres(map.hy), cell, 4.0)
            }
            Job::Outskirts(k) => {
                let map = &MAPS[k];
                models::outskirts(
                    models::metres(map.hx) + 2.0,
                    models::metres(map.hy) + 2.0,
                    170.0,
                    4.0,
                )
            }
            Job::Horizon(k, p) => {
                let map = &MAPS[k];
                // The village and the works have hills and firs about
                // them, the jungle its tall trees; nothing is seen out of
                // the factory's hall.
                if map.theme == 8 {
                    Model::new()
                } else {
                    models::horizon(
                        match map.theme {
                            11 => 6,
                            // (Lavinen's mountains in the snow, Arena 33.)
                            10 | 13 => 5,
                            9 => 4,
                            6.. => 3,
                            t => t % 3,
                        },
                        models::metres(map.hx),
                        models::metres(map.hy),
                        p,
                    )
                }
            }
            Job::Marks(k) => {
                // The zones' letters where the zone game is played.
                let z = MAPS[k].zones;
                let at = |p: (i32, i32)| [models::metres(p.0), models::metres(p.1)];
                let letters = MAPS[k].plays(mode::ZONES).then(|| [at(z[0]), at(z[1])]);
                models::markings(k, letters)
            }
            Job::Look(k, l, p) => {
                // A look the map has none of is nothing, at once; for one
                // it has, the map's grid and the look's weights are made
                // once and kept for its other parts.
                let map = &MAPS[k];
                if self.look_mask[k] == 0 {
                    self.look_mask[k] = map.solids.iter().fold(0, |m, s| m | 1u64 << s.look);
                }
                if self.look_mask[k] & 1u64 << l == 0 {
                    Model::new()
                } else {
                    if self.grid.as_ref().is_none_or(|g| g.0 != k) {
                        self.grid = Some((k, models::Grid::of(map.solids, map.props)));
                        self.weights = None;
                    }
                    let grid = &self.grid.as_ref().expect("made above").1;
                    if self.weights.as_ref().is_none_or(|w| (w.0, w.1) != (k, l)) {
                        self.weights =
                            Some((k, l, models::look_weights(map.solids, map.props, grid, l)));
                    }
                    let weights = &self.weights.as_ref().expect("made above").2;
                    let [toward, away] = models::solids_by(
                        map.solids,
                        map.props,
                        grid,
                        weights,
                        l,
                        p,
                        paint(l).1,
                        map.hx,
                        map.hy,
                        weather(map.theme).sun_dir,
                    );
                    // The faces away from the sun go up first, with the
                    // others, in the same frame.
                    self.away[k][usize::from(l)][usize::from(p)] = if away.triangles() == 0 {
                        Up::Empty
                    } else {
                        up(&away.to_bytes())?
                    };
                    toward
                }
            }
            Job::Dome(k) => models::dome(150.0, 32, 10, weather(MAPS[k].theme).sun_dir),
            Job::Skirts(k, p) => models::skirts(&MAPS[k], 4.0, p),
            Job::Part(a, p) | Job::FarPart(a, p) => models::figure_part(p, a),
            Job::Prop(..) => Model::new(),
            Job::Arm(a) => models::weapon(a),
            Job::Blade(k) => models::knife(k),
            Job::Butterfly(b) => models::butterfly(b),
            Job::Cube => models::cube(),
            Job::Flash => models::flash(),
            Job::Ball => models::sphere(),
            Job::Cloud => models::cloud(),
            Job::Nade(k) => models::grenade(k),
            Job::Ring => models::zone_ring(),
            Job::Hole => models::hole(),
            Job::Vest => models::vest(),
            Job::Wall => models::ring_wall(),
            Job::Flame => models::flame(),
            Job::Scorch => models::scorch(),
        };
        // A look no solid of the map has is an empty model: none is
        // uploaded.
        let up = if model.triangles() == 0 {
            Up::Empty
        } else {
            up(&model.to_bytes())?
        };
        if job == Job::Cloud {
            self.lumpy = Shape::of(&model);
        }
        if job == Job::Ball {
            self.round = Shape::of(&model);
        }
        if job == Job::Hole {
            self.flat = Shape::of(&model);
        }
        *self.slot(job) = up;
        self.built += 1;
        Ok(Some(up))
    }
}

/// How far off, in metres, weapons and gear on the ground are drawn: past
/// it one is a few pixels.
const DROPS_SEEN: f32 = 45.0;

/// How far off, in metres, a figure is drawn with its parts as they are
/// seen from far off (`figures::far_of`): six figures in view were a
/// sixth of a frame (granskning 0087, fynd 1).
pub const FIGURE_FAR: f32 = 12.0;
/// In a race (Arena 32), where twelve figures on six bikes ride in a
/// pack, a figure is drawn as from far off nearer, and so is a bike: the
/// pack in front was two thirds of a frame.
pub const RACE_FAR: f32 = 7.0;
pub const RACE_BIKE_FAR: f32 = 9.0;

/// The eye: where it is, which way it looks and how wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: V3,
    /// Radians: turned right from +z, and up.
    pub yaw: f32,
    pub pitch: f32,
    pub focal: f32,
    pub centre: [f32; 2],
}

impl Eye {
    /// Right, up and ahead, in the world.
    pub fn axes(&self) -> (V3, V3, V3) {
        let (sy, cy) = (sin(self.yaw), cos(self.yaw));
        let (sp, cp) = (sin(self.pitch), cos(self.pitch));
        let ahead = [sy * cp, sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [
            ahead[1] * right[2] - ahead[2] * right[1],
            ahead[2] * right[0] - ahead[0] * right[2],
            ahead[0] * right[1] - ahead[1] * right[0],
        ];
        (right, up, ahead)
    }

    /// World to eye.
    pub fn view(&self) -> M34 {
        let (r, u, a) = self.axes();
        let p = self.at;
        let dot = |v: V3| v[0] * p[0] + v[1] * p[1] + v[2] * p[2];
        [
            r[0],
            r[1],
            r[2],
            -dot(r),
            u[0],
            u[1],
            u[2],
            -dot(u),
            a[0],
            a[1],
            a[2],
            -dot(a),
        ]
    }

    /// Eye to world: what is placed in front of the eye.
    pub fn world(&self) -> M34 {
        let (r, u, a) = self.axes();
        let p = self.at;
        [
            r[0], u[0], a[0], p[0], r[1], u[1], a[1], p[1], r[2], u[2], a[2], p[2],
        ]
    }
}

/// A team's colour for the screen.
pub fn team_colour(team: u8) -> Color {
    if team == 0 {
        Color::rgb(0x6C, 0x9C, 0xFF)
    } else {
        Color::rgb(0xFF, 0x7A, 0x5C)
    }
}

/// A team's name.
pub fn team_name(team: u8) -> &'static str {
    TEAMS[usize::from(team.min(1))]
}

fn yaw_radians(yaw: u16) -> f32 {
    f32::from(yaw) / 65_536.0 * TAU
}

/// What the scene is drawn from, besides the client.
pub struct View {
    pub eye: Eye,
    /// The page's clock and the room's.
    pub now: i64,
    pub room: i64,
    /// How far through a stride the player's figure is, for the bob of
    /// the weapon, and how much it is in the air.
    pub stride: f32,
    pub air: f32,
    /// The weapon is being raised (0..1) or lowered for a reload.
    pub raise: f32,
    /// What is in the air about the eye.
    pub about: Air,
    /// The client has just warned that a picture cost more than a
    /// picture may (SPEC-5.3.3): the scene is drawn without what it can
    /// be drawn without, so that the next is not over too.
    pub spare: bool,
    /// How many of the window's own pixels there are to one of the
    /// page's (SPEC-6.3.1): what a frame may cost goes by the window's.
    pub scale: f32,
    /// The shop's picture of a weapon, if it shows one.
    pub showcase: Option<Showcase>,
}

/// How much a figure is in its sprint and its slide at `t` (each 0 to
/// 1), eased in and out: a sprint over 180 ms either way, a slide over
/// its first 100 ms and its last 150 (Arena 20). After a sprint the
/// breath is short of whole, and what ended last is taken for one.
pub fn run_pose(m: &arena_rules::motion::Motion, t: i64) -> (f32, f32) {
    use arena_rules::motion::{SLIDE_MS, STAMINA};
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let since = (t - m.since).max(0) as f32;
    let sprint = if m.sprint {
        ease(since / 180.0)
    } else if m.slide == i64::MAX && m.stamina_at(m.since) < STAMINA {
        1.0 - ease(since / 180.0)
    } else {
        0.0
    };
    let slide = if m.sliding_at(t) {
        let into = (t - m.slide) as f32;
        let left = (m.slide + SLIDE_MS - t) as f32;
        ease(into / 100.0).min(ease(left / 150.0))
    } else {
        0.0
    };
    (sprint, slide)
}

/// The shop's picture of weapon `id` (the knife of make `make`): its
/// model, turning a little to and fro, in front of a card of `back` in
/// the place `r` of the window, nearer the eye than anything else, and
/// the shop's panel drawn round it (`Showcase::fits`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Showcase {
    pub r: vy_sdk::Rect,
    pub id: u8,
    pub make: u8,
    pub back: [u8; 3],
}

/// How far in front of the eye the shop's picture is, and its card just
/// behind it: nearer than a wall the player stands against, further than
/// what the eye sees from (`NEAR`).
const SHOWCASE_AT: f32 = 0.1;
const SHOWCASE_BACK: f32 = 0.14;

/// What lies over the whole view, each 0 to 1: the grey of smoke about
/// the eye, the white of a blinding grenade, the light of an explosion
/// near by, and the dusk the start menu's view of the map is seen in.
///
/// None of it is drawn over the picture. It is the scene's own fog and
/// light, which cost nothing: a sheet over the window that is not opaque
/// costs a quarter of what a frame may cost to draw (SPEC-9.3.3 and the
/// raster budget of SPEC-5.3.3), and two of them over a world that takes
/// half were more than a frame may cost (granskning 0052, fynd 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    pub smoke: f32,
    pub blind: f32,
    pub glare: f32,
    pub dusk: f32,
}

impl Three {
    /// Draw the scene: the 3D part of the frame. It comes first in the
    /// list (SPEC-D.4.2).
    pub fn draw(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        {
            self.hands.clear();
            self.teams.clear();
            let mut after = self.after.borrow_mut();
            after.lights.clear();
            after.glass.clear();
            after.eye = v.eye.at;
            after.view = Some(v.eye);
        }
        let k = usize::from(c.world.map) % MAPS.len();
        let map = &MAPS[k];
        let mut w = weather(map.theme);
        // A map in its own dress has its own light, as light: here it is as
        // the eye sees it, as the others' is written.
        let dressed = crate::skar::on(k);
        if dressed {
            let [sun_dir, sun, sky, ground, fog] = self.skar.light();
            w.sun_dir = sun_dir;
            [w.sun, w.sky, w.ground, w.fog] = [sun, sky, ground, fog].map(unlin);
            [w.fog_start, w.fog_full, w.fog_most] = self.skar.haze();
        }
        let eye = &v.eye;
        let ahead = eye.axes().2;
        // The air about the eye, as fog: its colour between smoke's grey
        // and the white of a blinding, and as much of it as there is of
        // either. With all of it nothing is seen from a hand's width on;
        // with some, what is near is seen first.
        // The clouds in the view, and what the client charges for
        // drawing their balls. One cloud close by takes half of what
        // they may cost together ([`Shares`]); with more than that before
        // the eye the air this side of them thickens too: the fog comes
        // in to where the nearest of them begins and takes over from the
        // balls, which are then not drawn. What is nearer than the smoke
        // is still seen, and what a frame costs to draw stays within
        // what a frame may cost however the clouds lie.
        let clouds = self.smoke_in_view(v, c);
        let spent: f32 = clouds.iter().map(|k| k.cost).sum();
        // (Drawn sparely, the balls have no share at all.)
        let shares = if v.spare {
            Shares::NONE
        } else {
            Shares::of(eye, v.scale)
        };
        let thick = if v.spare {
            f32::from(u8::from(spent > SEEN))
        } else {
            ((spent - shares.smoke * 0.7) / (shares.smoke * 0.3)).clamp(0.0, 1.0)
        };
        // The lights have what the clouds leave of their share: all of
        // it with no smoke in the view, none when drawn sparely.
        {
            let scale = v.scale.clamp(0.5, 4.0);
            let pixels = 4.0 * eye.centre[0] * eye.centre[1] * scale * scale;
            let mut after = self.after.borrow_mut();
            after.light_budget = (shares.smoke - spent.min(shares.smoke)) * pixels;
            after.world = world_parts(eye, scale).1;
        }
        let air = v.about;
        // Smoke about the eye itself, and the white of a blinding: all of
        // either, and nothing is seen from a hand's width on; with some,
        // what is near is seen first.
        let inside = if c.faction() == arena_rules::faction::CHEMISTS {
            0.0
        } else {
            air.smoke.clamp(0.0, 1.0)
        };
        let blind = air.blind.clamp(0.0, 1.0);
        let smoke = inside.max(thick);
        let (grey, white) = (smoke * (1.0 - blind), blind);
        let veil = (grey + white).clamp(0.0, 1.0);
        let mut fog = w.fog;
        if veil > 0.0 {
            for (k, c) in fog.iter_mut().enumerate() {
                let over = ([0.6, 0.63, 0.65][k] * grey + white) / (grey + white);
                *c += (over - *c) * veil;
            }
        }
        let close = inside.max(blind);
        let keep = (1.0 - close) * (1.0 - close) * (1.0 - close);
        let mut fog_start = w.fog_start * keep;
        let mut fog_full = w.fog_full * keep + 0.05;
        if thick > 0.0 {
            // To where the nearest cloud in the view begins. The fog is
            // by how far a thing is along the look, not by how far from
            // the eye (SPEC-D.7.6): where it is full is a flat wall
            // across the look, farther from the eye towards the window's
            // edges. It stands as much nearer as the window's corners
            // ask, so that it hides what stands in that cloud wherever in
            // the window it is seen (granskning 0052, fynd V1).
            let corner = libm::sqrtf(
                1.0 + (eye.centre[0] * eye.centre[0] + eye.centre[1] * eye.centre[1])
                    / (eye.focal * eye.focal),
            );
            let wall = clouds
                .iter()
                .filter(|k| k.cost > SEEN)
                .map(|k| (away(eye.at, k.mid) - k.r).max(0.0))
                .fold(f32::MAX, f32::min);
            let wall = (wall / corner).max(0.3);
            if wall < fog_full {
                fog_full += (wall - fog_full) * thick;
            }
            // (And clear until close before it: what stands this side
            // of the smoke is seen as it is.)
            fog_start = fog_start.min(fog_full * 0.8);
        }
        // (Whatever it came to: the client refuses a scene whose fog does
        // not begin before it is full, SPEC-D.6.1, and a refused scene is
        // a frame without a picture.)
        let fog_full = fog_full.max(0.05);
        let fog_start = fog_start.clamp(0.0, fog_full * 0.98);
        let fog_most = w.fog_most + (1.0 - w.fog_most) * veil;
        // Whether the clouds themselves are still drawn.
        let hidden = inside >= 0.99 || thick >= 0.99;
        // The light of an explosion near by, and the dusk behind the
        // start menu, in the sun and the sky.
        let glare = air.glare.clamp(0.0, 1.0);
        let dark = air.dusk.clamp(0.0, 1.0);
        // (In its own dress the whole picture is darker, its sky too.)
        let dusk = if dressed { 0.0 } else { dark };
        let lit = |c: V3, more: f32, less: f32| {
            let k = (1.0 + more * glare) * (1.0 - less * dusk);
            [
                (c[0] * k).clamp(0.0, 2.0),
                (c[1] * k).clamp(0.0, 2.0),
                (c[2] * k).clamp(0.0, 2.0),
            ]
        };
        // In the dusk the haze is darker too.
        for c in &mut fog {
            *c *= 1.0 - 0.5 * dusk;
        }
        let fog = lin(fog).map(|c| c.clamp(0.0, 2.0));
        let clear = [fog[0].min(1.0), fog[1].min(1.0), fog[2].min(1.0)];
        let len = libm::sqrtf(
            w.sun_dir[0] * w.sun_dir[0] + w.sun_dir[1] * w.sun_dir[1] + w.sun_dir[2] * w.sun_dir[2],
        );
        let scene = Scene {
            view: eye.view(),
            focal: eye.focal,
            centre: eye.centre,
            near: NEAR,
            far: if dressed { FAR_OUT } else { FAR },
            sun_dir: [w.sun_dir[0] / len, w.sun_dir[1] / len, w.sun_dir[2] / len],
            // The weather's colours are as the eye sees them: in linear
            // light (ABI 1.5) they are light (`lin`), as the client reads
            // the images' and the vertices' colours.
            sun: lit(lin(w.sun), 1.2, 0.55),
            sky: lit(lin(w.sky), 2.0, 0.5),
            ground: lit(lin(w.ground), 2.0, 0.5),
            fog,
            fog_start,
            fog_full,
            fog_most,
            shadow_centre: [
                eye.at[0] + ahead[0] * 12.0,
                (eye.at[1] - 1.6).max(0.0),
                eye.at[2] + ahead[2] * 12.0,
            ],
            shadow_radius: 30.0,
            shadow_reach: 60.0,
            clear,
        };
        f.scene(&scene)?;
        let mesh = |f: &mut Frame, up: Up, m: Mesh| -> Result<(), VyError> {
            match up.id() {
                Some(id) => put(f, id, &m),
                None => Ok(()),
            }
        };

        let sun = w.sun_dir;
        let len = libm::sqrtf(sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]);
        let sun = [sun[0] / len, sun[1] / len, sun[2] / len];
        if dressed {
            self.skar.meshes(f, &scene, eye)?;
            for l in self.skar.lamps() {
                self.shine(l.at, l.color, l.reach, eye.at);
            }
        } else {
            // The sky around the eye, unlit, then the ground.
            let mut sky = Mesh::new(shift([eye.at[0], 0.0, eye.at[2]]));
            sky.image = Some(ResourceId(image::SKY));
            sky.tint = lit(w.sky_tint, 0.3, 0.5);
            sky.unlit = true;
            sky.casts = false;
            sky.receives = false;
            mesh(f, self.domes[k], sky)?;
            // The sun, where the light comes from: a disc of light before
            // the sky.
            if let Some(id) = self.ball.id() {
                let d = [w.sun_dir[0] / len, w.sun_dir[1] / len, w.sun_dir[2] / len];
                let mut sun = Mesh::new(mul(
                    &shift([
                        eye.at[0] + d[0] * 138.0,
                        eye.at[1] + d[1] * 138.0,
                        eye.at[2] + d[2] * 138.0,
                    ]),
                    &sized([5.0, 5.0, 5.0]),
                ));
                sun.tint = [2.0, 1.94, 1.7];
                sun.unlit = true;
                sun.casts = false;
                sun.receives = false;
                put(f, id, &sun)?;
            }
            let mut out = Mesh::new(Mesh::IDENTITY);
            out.image = Some(ResourceId(w.floor));
            out.tint = [0.82, 0.82, 0.82];
            out.casts = false;
            mesh(f, self.outskirts[k], out)?;
            // What stands out there: plain shapes, half lost in the haze.
            let mut far = Mesh::new(Mesh::IDENTITY);
            far.casts = false;
            far.receives = false;
            for part in self.horizons[k] {
                mesh(f, part, far)?;
            }
            let mut floor = Mesh::new(Mesh::IDENTITY);
            floor.image = Some(ResourceId(w.floor));
            floor.tint = w.floor_tint;
            floor.casts = false;
            // (The sea shines, Arena 31.)
            floor.gloss = if map.theme == arena_rules::maps::SEA_THEME {
                0.7
            } else {
                0.04
            };
            mesh(f, self.floors[k], floor)?;
            for part in self.skirts[k] {
                mesh(f, part, floor)?;
            }
            // What is painted on it.
            let mut marks = Mesh::new(Mesh::IDENTITY);
            marks.tint = [0.92, 0.92, 0.92];
            marks.casts = false;
            marks.gloss = 0.03;
            mesh(f, self.marks[k], marks)?;
            for l in 0..look::LOOKS as u8 {
                // (The mountain's slopes are snow, Arena 30.)
                let (img, _, tint, gloss) = match (MAPS[k].theme, look::ramp(l)) {
                    // (And Lavinen's, Arena 33.)
                    (10 | 13, Some(_)) => paint(look::SNOW),
                    // (The archipelago's slopes are granite, Arena 31.)
                    (11, Some(_)) => paint(look::GRANITE),
                    _ => paint(l),
                };
                let mut m = Mesh::new(Mesh::IDENTITY);
                m.image = Some(ResourceId(img));
                m.tint = tint;
                m.gloss = gloss;
                // A lamp shines, and casts no shadow (Arena 28).
                if l == look::LAMP {
                    m.unlit = true;
                    m.casts = false;
                }
                for part in self.looks[k][usize::from(l)] {
                    mesh(f, part, m)?;
                }
                let mut away = m;
                away.casts = false;
                for part in self.away[k][usize::from(l)] {
                    mesh(f, part, away)?;
                }
            }
            // The props, where they or their shadows may be seen: nothing of
            // one wholly outside the view (`props::reach`), and one far off
            // as its far shapes.
            let mut at = Vec::new();
            for p in map.props {
                let (mid, r) = props::reach(map, p, sun);
                if !in_view(eye, mid, r) {
                    continue;
                }
                let far = away(eye.at, mid) - r > props::FAR;
                props::places(map, p, &mut at);
                for &(k, tinted) in props::shapes_of(p) {
                    let k = if far { k + props::NEAR_SHAPES } else { k };
                    let Some(id) = self.props[k].id() else {
                        continue;
                    };
                    for &matrix in &at {
                        let mut m = Mesh::new(matrix);
                        if tinted {
                            m.tint = props::tint_of(p.tint);
                            m.gloss = 0.45;
                        } else {
                            m.gloss = 0.12;
                        }
                        put(f, id, &m)?;
                    }
                }
            }
        }

        // What breaks, while it stands (Arena 22): each by itself, of
        // boxes of its look, darker the more it has taken.
        if let Some(id) = self.cube.id() {
            let gone = c.gone();
            for (b, k) in map.break_ids() {
                if gone & 1 << b != 0 {
                    continue;
                }
                let s = map.solids[k];
                let lo = [
                    models::metres(s.x0),
                    models::metres(s.z0),
                    models::metres(s.y0),
                ];
                let hi = [
                    models::metres(s.x1),
                    models::metres(s.z1),
                    models::metres(s.y1),
                ];
                let mid = scale(add(lo, hi), 0.5);
                let size = sub(hi, lo);
                if !in_view(eye, mid, 0.5 * libm::sqrtf(dot(size, size))) {
                    continue;
                }
                let worn = 1.0 - 0.45 * f32::from(c.world.wear[b]) / 255.0;
                for (matrix, look, shade) in break_parts(s.look, lo, hi) {
                    let (img, _, tint, gloss) = paint(look);
                    let mut m = Mesh::new(matrix);
                    m.image = Some(ResourceId(img));
                    m.tint = scale(tint, worn * shade);
                    m.gloss = gloss;
                    put(f, id, &m)?;
                }
            }
        }

        // The other figures.
        vy_sdk::span!("figures");
        for i in 0..SLOTS {
            let fig = &c.world.fig[i];
            if !fig.present || i == usize::from(c.you) {
                continue;
            }
            // Those put out this round lie where they fell; before a round
            // nobody lies.
            if !fig.alive() && c.world.phase == Phase::Freeze {
                continue;
            }
            // A bot taken over is not drawn falling where a player now
            // stands.
            if !fig.alive() && c.taken[i] {
                continue;
            }
            // Nor one out of view, with its shadow and the light of its
            // shot about it (granskning 0087, fynd 1: the town's tower
            // sees most of it).
            let foot = c.drawn(i, v.room);
            let (mid, r) =
                props::with_shadow([foot[0], foot[1] + 0.9, foot[2]], 4.0, foot[1], 1.9, sun);
            #[cfg(test)]
            let out = !in_view(eye, mid, r) && !self.see_all;
            #[cfg(not(test))]
            let out = !in_view(eye, mid, r);
            if out {
                continue;
            }
            self.figure(f, c, i, v)?;
        }

        vy_sdk::span!("shots and things");
        // What shots leave: marks, puffs of blood, lines of light. They
        // are small, but the client charges a mesh the box in the window
        // about each of its triangles (SPEC-9.3.3): a line of light that
        // goes across the view is charged the box about the whole line
        // for each of its long sides, and one that is at the eye, where
        // the nearest the scene is drawn from cuts it, the window many
        // times over (granskning 0052, fynd V2). So nothing of them is
        // drawn at the eye, a line is drawn in short pieces, and they
        // have a share of the frame like the balls ([`Shares`]), reckoned
        // from where each is seen.
        let mut spent = 0.0;
        let sparks = shares.sparks;
        // The newest first: what does not fit in the share is left out,
        // and the shot just fired is the one to be seen.
        for k in c.marks.iter().rev() {
            let age = (v.now - k.since) as f32;
            if k.on == crate::client::NOWHERE && !k.blood {
                continue;
            }
            if away(eye.at, k.at) < NEAR_BY {
                continue;
            }
            if k.blood {
                let size = 0.08 + age / 220.0 * 0.25;
                let Some(cost) = cube_cost(eye, k.at, size) else {
                    continue;
                };
                if spent + cost > sparks {
                    continue;
                }
                spent += cost;
                if let Some(id) = self.cube.id() {
                    let mut g = Glass::new(mul(&shift(k.at), &sized([size, size, size])), 0.8);
                    g.tint = lin([0.7, 0.05, 0.04]);
                    self.lay(id, &g, eye.at);
                }
                continue;
            }
            let (chips, dust, metal) = struck(k.on);
            let chance = |b: u32| models::chance(k.since as u32, b);
            // The hole, on the face, turned at random; no wider than keeps
            // it to its face at an edge. On the ground it lies over the
            // shade at the foot of walls and over the paint.
            let (mid, wide) = crate::client::on_face(&c.ground(), k.at, k.n, 0.045);
            let across = 2.0 * wide;
            if across >= 0.02 {
                let lift = if k.on == crate::client::GROUND {
                    [mid[0], 0.023, mid[2]]
                } else {
                    add(mid, scale(k.n, 0.003))
                };
                let place = mul(
                    &facing(k.n, lift),
                    &mul(&turn_z(chance(5) * TAU), &sized([across / 2.0; 3])),
                );
                if self.hole.id().is_none() {
                    continue;
                }
                let cost = self.flat.charge(&place, eye);
                if spent + cost > sparks {
                    continue;
                }
                spent += cost;
                let mut m = Mesh::new(place);
                m.tint = chips;
                m.gloss = if metal { 0.4 } else { 0.04 };
                m.casts = false;
                mesh(f, self.hole, m)?;
            }
            // Dust thrown out of it, for a moment: three puffs that swell
            // fast, drift out and up, and fall in, and chips of the face
            // that fly out and drop.
            if age < PUFF_MS {
                if let Some(ball) = self.ball.id() {
                    let t = age / PUFF_MS;
                    for p in 0..3u32 {
                        let spread = [
                            chance(10 + p) - 0.5,
                            chance(20 + p) - 0.5,
                            chance(30 + p) - 0.5,
                        ];
                        let d = unit(add(k.n, scale(spread, 1.4)), k.n);
                        let out = 0.03 + 0.22 * (1.0 - (1.0 - t) * (1.0 - t));
                        let at = add(add(k.at, scale(d, out)), [0.0, 0.1 * t, 0.0]);
                        let fall = 1.0 - ((t - 0.55) / 0.45).clamp(0.0, 1.0);
                        let r =
                            (0.04 + 0.15 * libm::sqrtf(t)) * fall * (0.7 + 0.6 * chance(40 + p));
                        if r < 0.008 {
                            continue;
                        }
                        let cost = whole(eye, at, r);
                        if spent + cost > sparks {
                            break;
                        }
                        spent += cost;
                        let shade = 0.8 + 0.12 * chance(100 + p);
                        let mut g =
                            Glass::new(mul(&shift(at), &sized([r, r * 0.8, r])), 0.7 * fall);
                        g.tint = lin(scale(dust, shade));
                        g.unlit = false;
                        self.lay(ball, &g, eye.at);
                    }
                }
                let t = age / 1000.0;
                for p in 0..6u32 {
                    let spread = [
                        chance(110 + p) - 0.5,
                        chance(120 + p) - 0.5,
                        chance(130 + p) - 0.5,
                    ];
                    let d = unit(add(k.n, scale(spread, 2.2)), k.n);
                    let speed = 1.2 + 1.8 * chance(140 + p);
                    let at = add(add(k.at, scale(d, speed * t)), [0.0, -4.9 * t * t, 0.0]);
                    let size = 0.008 + 0.01 * chance(150 + p);
                    let Some(cost) = cube_cost(eye, at, size) else {
                        continue;
                    };
                    if spent + cost > sparks {
                        break;
                    }
                    spent += cost;
                    let spin = mul(&turn_x(t * 30.0 + p as f32), &turn_y(t * 20.0));
                    let mut m = Mesh::new(mul(&shift(at), &mul(&spin, &sized([size; 3]))));
                    m.tint = scale(chips, 0.7);
                    m.casts = false;
                    m.receives = false;
                    mesh(f, self.cube, m)?;
                }
            }
            // Sparks off metal: short streaks of light flying out and
            // falling.
            if metal && age < SPARK_MS {
                let t = age / SPARK_MS;
                for p in 0..7u32 {
                    let spread = [
                        chance(50 + p) - 0.5,
                        chance(60 + p) - 0.5,
                        chance(70 + p) - 0.5,
                    ];
                    let d = unit(add(k.n, scale(spread, 1.8)), k.n);
                    let speed = 0.6 + 0.8 * chance(80 + p);
                    let head = add(
                        add(k.at, scale(d, 0.02 + speed * t)),
                        [0.0, -0.5 * t * t, 0.0],
                    );
                    let tail = add(head, scale(d, -0.09 * (1.0 - t) - 0.015));
                    let Some(cost) = bar_cost(eye, tail, head) else {
                        continue;
                    };
                    if spent + cost > sparks {
                        break;
                    }
                    spent += cost;
                    if let Some(id) = self.cube.id() {
                        let mut g = Glass::new(bar(tail, head), 1.0 - t * 0.6);
                        g.tint = [5.0, 3.6, 1.4];
                        g.additive = true;
                        self.lay(id, &g, eye.at);
                    }
                }
            }
        }
        'lines: for t in &c.tracers {
            let Some((from, to)) = tracer(t, eye.at) else {
                continue;
            };
            let pieces = (libm::ceilf(away(from, to) / PIECE) as usize).clamp(1, 8);
            for k in 0..pieces {
                let at = |part: usize| {
                    let part = part as f32 / pieces as f32;
                    [
                        from[0] + (to[0] - from[0]) * part,
                        from[1] + (to[1] - from[1]) * part,
                        from[2] + (to[2] - from[2]) * part,
                    ]
                };
                let (a, b) = (at(k), at(k + 1));
                let Some(cost) = bar_cost(eye, a, b) else {
                    continue;
                };
                if spent + cost > sparks {
                    break 'lines;
                }
                spent += cost;
                if let Some(id) = self.cube.id() {
                    let mut g = Glass::new(bar(a, b), 0.9);
                    g.tint = [4.0, 3.4, 2.0];
                    g.additive = true;
                    self.lay(id, &g, eye.at);
                }
            }
        }

        self.zones(f, c, v)?;
        self.flag(f, c, v)?;
        self.race_things(f, c, v)?;
        self.storm(c, v)?;
        self.thrown(f, c, v, if hidden { &[] } else { &clouds }, &shares)?;
        self.mines(f, c, v)?;
        self.fires(f, c, v)?;

        vy_sdk::span!("hands");
        // The player's own weapon, last: in front of everything near;
        // and the shop's picture, in front of that.
        if c.alive() {
            self.held(f, c, v)?;
        }
        self.showcase(f, v, w.sun_dir)?;
        // Then, after every mesh: the picture in linear light, with its
        // glow, the lights of fire and shots, and what is see-through
        // or shines (ABI 1.5).
        let dress = dressed.then_some((&scene, v, dark));
        self.finish(f, map.theme, dress)
    }

    /// The id of weapon `id`'s model (the knife's of make `make`), once
    /// it is made.
    #[cfg(test)]
    pub(crate) fn arm_id(&self, id: u8, make: u8) -> Option<i32> {
        self.arm(id, make).map(|m| m.get() as i32)
    }

    /// The id of the model of a tongue of fire, once it is made.
    #[cfg(test)]
    pub(crate) fn flame_id(&self) -> Option<i32> {
        self.flame.id().map(|id| id.get() as i32)
    }

    /// Where napalm burns: the ground blackened under it, and tongues of
    /// fire on it, each flickering and turning a little, as many as it
    /// is wide; they sink in its last second. None within a metre of the
    /// eye, so that one who stands in it still sees, and none on the far
    /// side of a wall, where the fire does not burn (`Fire::reaches`).
    fn fires(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let (Some(flame), Some(scorch)) = (self.flame.id(), self.scorch.id()) else {
            return Ok(());
        };
        // Without what is gone, as the room burns (granskning 0095, fynd 5).
        let ground = c.ground();
        let t = v.now as f32 / 1_000.0;
        for (q, fire) in c.world.fires.iter().enumerate() {
            let r = fire.r(v.room);
            if r == 0 {
                continue;
            }
            let rm = models::metres(r);
            let mid = [
                models::metres(fire.p.0),
                models::metres(fire.p.2),
                models::metres(fire.p.1),
            ];
            let fade = ((fire.until - v.room) as f32 / 900.0).clamp(0.0, 1.0);
            let mut m = Mesh::new(mul(
                &shift([mid[0], mid[1] + 0.01, mid[2]]),
                &sized([rm * 1.05, 1.0, rm * 1.05]),
            ));
            m.casts = false;
            m.gloss = 0.0;
            put(f, scorch, &m)?;
            let n = (5.0 + rm * 6.0) as usize;
            for k in 0..n {
                let a = k as f32 * 2.399_963 + q as f32;
                let out = rm * 0.9 * libm::sqrtf((k as f32 + 0.5) / n as f32);
                let at = [mid[0] + out * sin(a), mid[1], mid[2] + out * cos(a)];
                if away(v.eye.at, at) < 1.0 {
                    continue;
                }
                let unit = arena_rules::geo::M as f32;
                let on = (
                    fire.p.0 + (out * sin(a) * unit) as i32,
                    fire.p.1 + (out * cos(a) * unit) as i32,
                );
                if !fire.reaches(&ground, on, fire.p.2) {
                    continue;
                }
                let kf = k as f32;
                let flick = 0.72 + 0.28 * sin(t * 11.0 + kf * 1.9) * sin(t * 6.7 + kf * 0.7);
                let tall = (0.7 + 0.7 * models::chance(k as u32, q as u32 + 11)) * flick * fade;
                let wide =
                    (0.35 + 0.25 * models::chance(k as u32, q as u32 + 23)) * (0.6 + 0.4 * fade);
                let mut g = Glass::new(
                    mul(
                        &shift(at),
                        &mul(
                            &turn_y(a + 0.4 * sin(t * 1.3 + kf)),
                            &sized([wide, tall, wide]),
                        ),
                    ),
                    0.9,
                );
                g.tint = [3.0, 2.4, 2.2];
                g.additive = true;
                self.lay(flame, &g, v.eye.at);
            }
            // Its light on the ground and the walls about it, flickering.
            let flick = 0.8 + 0.2 * sin(t * 9.0 + q as f32) * sin(t * 5.3);
            let k = fade * flick;
            self.shine(
                [mid[0], mid[1] + 0.7, mid[2]],
                [5.0 * k, 2.3 * k, 0.7 * k],
                rm + 4.0,
                v.eye.at,
            );
        }
        Ok(())
    }

    /// Where everyone is on their own, the wall of the ring: bars of
    /// violet light as high as the houses, about the ring as it is now.
    fn storm(&self, c: &Client, v: &View) -> Result<(), VyError> {
        let w = &c.world;
        if w.setup.mode != mode::LAST || !matches!(w.phase, Phase::Play | Phase::RoundEnd) {
            return Ok(());
        }
        let Some(id) = self.wall.id() else {
            return Ok(());
        };
        let room = c.room_now(v.now);
        let (mid, r) = w.storm.ring(room);
        // Not while it is wider than the map: then it stands outside it.
        let map = c.map();
        let corner = arena_rules::geo::isqrt(i64::from(map.hx).pow(2) + i64::from(map.hy).pow(2));
        if i64::from(r) > corner {
            return Ok(());
        }
        let r = models::metres(r);
        if r <= 0.05 {
            return Ok(());
        }
        let at = [models::metres(mid.0), -0.2, models::metres(mid.1)];
        let beat = 1.0 + 0.15 * sin(v.now as f32 / 420.0);
        let mut g = Glass::new(mul(&shift(at), &sized([r, 40.0, r])), 0.55);
        g.tint = lin([0.72 * beat, 0.44 * beat, 1.3 * beat]);
        self.lay(id, &g, v.eye.at);
        Ok(())
    }

    /// The two zones of the zone game: a ring on the ground about each
    /// and a thin post in its middle, white while nobody takes it, the
    /// attackers' colour while it is being taken and amber while both
    /// teams stand in it.
    fn zones(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let w = &c.world;
        if w.setup.mode != mode::ZONES {
            return Ok(());
        }
        let map = c.map();
        let r = models::metres(ZONE_R);
        for k in 0..2 {
            let z = map.zones[k];
            let at = [models::metres(z.0), 0.0, models::metres(z.1)];
            let held = c.zone_held(k, v.now);
            let tint = if w.zone_up[k] {
                // It beats while it is being taken.
                let beat = 1.0 + 0.5 * sin(v.now as f32 / 160.0);
                let t = if w.attack == 0 {
                    [0.42, 0.61, 1.0]
                } else {
                    [1.0, 0.48, 0.36]
                };
                [t[0] * beat, t[1] * beat, t[2] * beat]
            } else if held > 0.0 {
                [1.0, 0.78, 0.25]
            } else {
                [0.92, 0.92, 0.9]
            };
            if let Some(id) = self.ring.id() {
                let mut m = Mesh::new(mul(&shift(at), &sized([r, 1.0, r])));
                m.tint = tint;
                m.unlit = true;
                m.casts = false;
                m.receives = false;
                put(f, id, &m)?;
            }
            if let Some(id) = self.cube.id() {
                let mut m = Mesh::new(mul(&shift([at[0], 3.0, at[2]]), &sized([0.07, 6.0, 0.07])));
                m.tint = tint;
                m.unlit = true;
                m.casts = false;
                m.receives = false;
                put(f, id, &m)?;
            }
        }
        Ok(())
    }

    /// What lies on the track in a race (Arena 32): the coins that lie,
    /// gold and turning; the item boxes that lie, turning over and over
    /// in changing colours; and the oil, black and shining (on skis ice).
    fn race_things(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let track = c.track();
        let w = &c.world;
        if !c.race() {
            return Ok(());
        }
        let (Some(cube), Some(ball)) = (self.cube.id(), self.ball.id()) else {
            return Ok(());
        };
        let t = v.room as f32 / 1000.0;
        let at = |p: (i32, i32, i32), up: f32| {
            [
                models::metres(p.0),
                models::metres(p.2) + up,
                models::metres(p.1),
            ]
        };
        let near = |p: V3, r: f32| away(v.eye.at, p) < 70.0 && in_view(&v.eye, p, r);
        for (k, &p) in track.coins.iter().enumerate() {
            let p = at(p, 0.7 + 0.08 * sin(3.0 * t + k as f32));
            if w.race.coin_at[k] != 0 || !near(p, 0.4) {
                continue;
            }
            let mut m = Mesh::new(mul(
                &mul(&shift(p), &turn_y(2.4 * t + k as f32)),
                &sized([0.5, 0.5, 0.08]),
            ));
            m.tint = [1.7, 1.25, 0.32];
            m.gloss = 0.9;
            m.casts = false;
            put(f, cube, &m)?;
        }
        for (k, &p) in track.boxes.iter().enumerate() {
            let p = at(p, 0.9);
            if w.race.box_at[k] != 0 || !near(p, 0.7) {
                continue;
            }
            let hue = 0.8 * t + k as f32 * 0.7;
            let mut m = Mesh::new(mul(
                &mul(&shift(p), &mul(&turn_y(1.1 * t + k as f32), &turn_x(0.6))),
                &sized([0.75, 0.75, 0.75]),
            ));
            m.tint = [
                1.0 + 0.8 * sin(hue),
                1.0 + 0.8 * sin(hue + 2.1),
                1.0 + 0.8 * sin(hue + 4.2),
            ];
            m.gloss = 0.6;
            m.casts = false;
            put(f, cube, &m)?;
        }
        for o in w.race.oil.iter().filter(|o| o.lies(v.room)) {
            let p = at(o.p, 0.02);
            if !near(p, 1.6) {
                continue;
            }
            let mut m = Mesh::new(mul(&shift(p), &sized([3.0, 0.03, 3.0])));
            // (On skis it is ice, pale blue on the snow, Arena 33.)
            m.tint = if track.skis {
                [0.62, 0.84, 1.1]
            } else {
                [0.05, 0.05, 0.06]
            };
            m.gloss = 1.0;
            m.casts = false;
            put(f, ball, &m)?;
        }
        Ok(())
    }

    /// The flag (Arena 26): on its pole where it stands or lies, and on the
    /// back of the one who carries it, the pole over its shoulder; not on
    /// the figure the eye is in. Its cloth stirs.
    fn flag(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let w = &c.world;
        if w.setup.mode != mode::FLAG {
            return Ok(());
        }
        let Some(id) = self.cube.id() else {
            return Ok(());
        };
        let by = usize::from(w.flag.by);
        let eye_in = c.followed().unwrap_or(usize::from(c.you));
        // Carried, the pole stands on the back from the waist, a little
        // behind the way the carrier faces (granskning 0103, fynd 8);
        // standing or lying, it is the whole pole from the floor.
        let (foot, long) = if let Some(g) = w.fig.get(by).filter(|g| g.present && g.alive()) {
            if by == eye_in {
                return Ok(());
            }
            let p = c.drawn(by, v.room);
            let yaw = yaw_radians(g.yaw);
            let back = 0.3;
            (
                [p[0] - back * sin(yaw), p[1] + 0.85, p[2] - back * cos(yaw)],
                1.75,
            )
        } else {
            let at = [
                models::metres(w.flag.p.0),
                models::metres(w.flag.p.2),
                models::metres(w.flag.p.1),
            ];
            (at, 2.2)
        };
        if !in_view(&v.eye, [foot[0], foot[1] + long / 2.0, foot[2]], 2.0) {
            return Ok(());
        }
        let mut pole = Mesh::new(mul(
            &shift([foot[0], foot[1] + long / 2.0, foot[2]]),
            &sized([0.045, long, 0.045]),
        ));
        pole.tint = [0.62, 0.62, 0.66];
        pole.gloss = 0.5;
        put(f, id, &pole)?;
        // Across the way the eye looks at it, so that it is never seen
        // edge on, and stirring a little.
        let across = libm::atan2f(foot[0] - v.eye.at[0], foot[2] - v.eye.at[2]);
        let stir = 0.25 * sin(v.room as f32 / 420.0);
        let mut cloth = Mesh::new(mul(
            &shift([foot[0], foot[1] + long - 0.25, foot[2]]),
            &mul(
                &turn_y(across + stir),
                &mul(&shift([0.38, 0.0, 0.0]), &sized([0.72, 0.46, 0.03])),
            ),
        ));
        cloth.tint = [1.0, 0.74, 0.12];
        put(f, id, &cloth)?;
        Ok(())
    }

    /// A pack of explosive at `frame` (Arena 27): a block of it in tape,
    /// two wires and a lamp, lit or not. Made of the cube, as the flag is.
    fn c4_pack(&self, f: &mut Frame, frame: &M34, lit: bool) -> Result<(), VyError> {
        let Some(id) = self.cube.id() else {
            return Ok(());
        };
        let parts: [([f32; 3], [f32; 3], [f32; 3]); 5] = [
            ([0.0, 0.03, 0.0], [0.12, 0.06, 0.18], [0.74, 0.66, 0.46]),
            ([0.0, 0.03, 0.0], [0.125, 0.064, 0.03], [0.16, 0.16, 0.18]),
            ([0.03, 0.065, -0.04], [0.006, 0.006, 0.1], [0.8, 0.12, 0.1]),
            (
                [-0.03, 0.065, -0.04],
                [0.006, 0.006, 0.1],
                [0.12, 0.25, 0.8],
            ),
            ([0.0, 0.068, 0.04], [0.03, 0.012, 0.03], [0.1, 0.1, 0.1]),
        ];
        for (at, size, tint) in parts {
            let mut m = Mesh::new(mul(frame, &mul(&shift(at), &sized(size))));
            m.tint = tint;
            m.gloss = 0.2;
            m.casts = false;
            put(f, id, &m)?;
        }
        let mut lamp = Mesh::new(mul(
            frame,
            &mul(&shift([0.0, 0.078, 0.04]), &sized([0.012; 3])),
        ));
        lamp.tint = if lit {
            [4.0, 0.3, 0.2]
        } else {
            [0.35, 0.05, 0.04]
        };
        lamp.unlit = true;
        lamp.casts = false;
        put(f, id, &lamp)
    }

    /// The mines the player knows of (Arena 24): its own and its team's,
    /// lying where they lie, their light red and blinking once armed; and
    /// one of the other team's the room tells of near the player, its
    /// light faint (granskning 0100, fynd 4).
    fn mines(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let Some(id) = self.nades[usize::from(nade::MINE)].id() else {
            return Ok(());
        };
        let w = &c.world;
        let alone = w.setup.mode == arena_rules::mode::LAST;
        let team = c.me().map(|f| f.team());
        for mine in &w.mines[..w.n_mines] {
            let theirs = if alone {
                mine.by != w.you
            } else {
                Some(mine.team) != team
            };
            let at = crate::skar::lies(
                usize::from(w.map),
                [
                    models::metres(mine.p.0),
                    models::metres(mine.p.2),
                    models::metres(mine.p.1),
                ],
            );
            if away(v.eye.at, at) > DROPS_SEEN || !in_view(&v.eye, at, 0.5) {
                continue;
            }
            // Each its own way, by where it lies (fynd 9).
            let turn =
                (mine.p.0.wrapping_mul(31).wrapping_add(mine.p.1)).rem_euclid(628) as f32 / 100.0;
            let mut m = Mesh::new(mul(&shift(at), &turn_y(turn)));
            m.image = Some(ResourceId(image::METAL));
            m.gloss = 0.3;
            m.casts = false;
            put(f, id, &m)?;
            // Armed, its light blinks.
            if v.room >= mine.armed && (v.room / 500) % 2 == 0 {
                if let Some(ball) = self.ball.id() {
                    let light = mul(
                        &turn_y(turn),
                        &[
                            1.0, 0.0, 0.0, 0.104, 0.0, 1.0, 0.0, 0.02, 0.0, 0.0, 1.0, 0.0,
                        ],
                    );
                    let mut m =
                        Mesh::new(mul(&shift(at), &mul(&light, &sized([0.02, 0.02, 0.02]))));
                    m.tint = if theirs {
                        [0.9, 0.12, 0.09]
                    } else {
                        [3.0, 0.4, 0.3]
                    };
                    m.unlit = true;
                    m.casts = false;
                    put(f, ball, &m)?;
                }
            }
        }
        Ok(())
    }

    /// Grenades in the air and on the ground, the smoke of those that
    /// smoke, and the burst of those that went off a moment ago.
    fn thrown(
        &self,
        f: &mut Frame,
        c: &Client,
        v: &View,
        clouds: &[Smoke],
        shares: &Shares,
    ) -> Result<(), VyError> {
        let Some(ball) = self.ball.id() else {
            return Ok(());
        };
        let w = &c.world;
        for (k, n) in w.nades[..w.n_nades].iter().enumerate() {
            if v.room >= n.fuse {
                continue;
            }
            let at = crate::skar::lies(usize::from(w.map), c.nade_drawn(k, v.room));
            // Explosive set on the floor (Arena 27): its light blinks the
            // faster the nearer it is to going off.
            if n.kind == nade::C4 {
                let lit = blink(n.fuse - v.room);
                let frame = mul(
                    &shift([at[0], at[1] + 0.03, at[2]]),
                    &turn_y(k as f32 * 1.3),
                );
                self.c4_pack(f, &frame, lit)?;
                continue;
            }
            // A bike rolling on by itself: upright, the way it rolls
            // (Arena 24); where it stops the room lays it, and it falls.
            if n.kind == nade::BIKE_ROLL {
                let mid = [at[0], at[1] + 0.6, at[2]];
                // (Not while it is still about the eye of the one who
                // left it, granskning 0101, fynd 6.)
                let near = away(v.eye.at, mid) < 1.0;
                if near || away(v.eye.at, at) > DROPS_SEEN || !in_view(&v.eye, mid, 1.6) {
                    continue;
                }
                let yaw = arena_rules::trig::yaw_of(i64::from(n.v.0), i64::from(n.v.1));
                let base = mul(
                    &shift(at),
                    &mul(&turn_y(f32::from(yaw) / 65_536.0 * TAU), &turn_z(0.1)),
                );
                let far = away(v.eye.at, at) > props::FAR;
                let paint = arena_rules::ride::paint_of(n);
                if paint >= weapons::SKIS {
                    // Skis slide on lying (Arena 30).
                    let flat = mul(&shift(at), &turn_y(f32::from(yaw) / 65_536.0 * TAU));
                    self.skis(f, &flat, paint, Skis::Lying, far, !far)?;
                } else {
                    self.bike(f, &base, paint, 0.0, far, !far)?;
                }
                continue;
            }
            if away(v.eye.at, at) < NEAR_BY || !in_view(&v.eye, at, 0.5) {
                continue;
            }
            // A drone of the race: a red light that hums along
            // the track (Arena 32).
            if n.kind == nade::DRONE {
                // A radio-controlled drone: a dark body on four arms, a
                // rotor at the end of each, turning, and a light under it
                // that blinks.
                let yaw = arena_rules::trig::yaw_of(i64::from(n.v.0), i64::from(n.v.1));
                let frame = mul(&shift(at), &turn_y(f32::from(yaw) / 65_536.0 * TAU));
                if let Some(cube) = self.cube.id() {
                    let part = |size: [f32; 3], off: [f32; 3], turn: f32| {
                        let mut m = Mesh::new(mul(
                            &frame,
                            &mul(&shift(off), &mul(&turn_y(turn), &sized(size))),
                        ));
                        m.tint = [0.12, 0.13, 0.15];
                        m.gloss = 0.6;
                        m.casts = false;
                        m
                    };
                    put(f, cube, &part([0.26, 0.08, 0.26], [0.0, 0.0, 0.0], 0.0))?;
                    for a in [0.25f32, 0.75] {
                        put(
                            f,
                            cube,
                            &part([0.62, 0.03, 0.04], [0.0, 0.02, 0.0], a * TAU),
                        )?;
                    }
                    let spin = v.room as f32 / 9.0;
                    for (x, z) in [
                        (0.22f32, 0.22f32),
                        (-0.22, 0.22),
                        (0.22, -0.22),
                        (-0.22, -0.22),
                    ] {
                        let mut m = part([0.2, 0.01, 0.02], [x, 0.06, z], spin + x * z * 40.0);
                        m.tint = [0.5, 0.52, 0.55];
                        put(f, cube, &m)?;
                    }
                }
                let lit = (v.room / 250) % 2 == 0;
                let led = [at[0], at[1] - 0.06, at[2]];
                let mut m = Mesh::new(mul(&shift(led), &sized([0.07, 0.07, 0.07])));
                m.tint = if lit {
                    [3.4, 0.4, 0.3]
                } else {
                    [0.6, 0.1, 0.1]
                };
                m.unlit = true;
                m.casts = false;
                put(f, ball, &m)?;
                if lit {
                    self.shine(led, [2.6, 0.4, 0.2], 4.0, v.eye.at);
                }
                continue;
            }
            // A staff's bolt: a small violet light (Arena 25).
            if n.kind == nade::BOLT {
                if c.nade_lies(k) {
                    continue;
                }
                let mut m = Mesh::new(mul(&shift(at), &sized([0.16, 0.16, 0.16])));
                m.tint = [1.6, 1.1, 3.4];
                m.unlit = true;
                m.casts = false;
                put(f, ball, &m)?;
                self.shine(at, [1.2, 0.8, 3.0], 4.0, v.eye.at);
                continue;
            }
            // A mage's fireball: a ball of fire, nothing else (Arena 23).
            if n.kind == nade::FIREBALL {
                // (Lying, it has burst: the room says so in its next word.)
                if c.nade_lies(k) {
                    continue;
                }
                let mut m = Mesh::new(mul(&shift(at), &sized([0.45, 0.45, 0.45])));
                m.tint = [3.2, 1.5, 0.35];
                m.unlit = true;
                m.casts = false;
                put(f, ball, &m)?;
                self.shine(at, [3.0, 1.4, 0.4], 6.0, v.eye.at);
                continue;
            }
            // A chemist's gas is thrown in a smoke grenade's can.
            let model = if n.kind == nade::GAS {
                usize::from(nade::SMOKE)
            } else {
                usize::from(n.kind).min(nade::KINDS)
            };
            let Some(id) = self.nades[model].id() else {
                continue;
            };
            let lying = c.nade_lies(k);
            // A launcher's round flies nose first, and is gone where it
            // meets something (it bursts there).
            if n.kind == nade::SHELL {
                if lying {
                    continue;
                }
                let way = c.nade_way(k).unwrap_or(v.eye.axes().2);
                let mut m = Mesh::new(mul(&crate::math::facing(way, at), &sized([1.3, 1.3, 1.3])));
                m.image = Some(ResourceId(image::METAL));
                m.gloss = 0.4;
                m.casts = false;
                put(f, id, &m)?;
                continue;
            }
            // It tumbles in the air and lies on its side on the ground; a
            // little larger than it is, to be seen.
            let spin = if lying {
                turn_z(core::f32::consts::FRAC_PI_2)
            } else {
                let t = v.room as f32 / 1000.0 + k as f32;
                mul(&turn_x(t * 9.0), &turn_z(t * 5.0))
            };
            let lift = if lying { 0.03 } else { 0.0 };
            let mut m = Mesh::new(mul(
                &shift([at[0], at[1] + lift, at[2]]),
                &mul(&spin, &sized([1.4, 1.4, 1.4])),
            ));
            m.image = Some(ResourceId(image::METAL));
            m.gloss = 0.35;
            m.casts = false;
            put(f, id, &m)?;
        }
        // The weapons on the ground, on their sides, each its own way:
        // those in view and within `DROPS_SEEN` (granskning 0087, fynd 1:
        // the town's sixty-two, from its tower).
        for d in &w.drops[..w.n_drops] {
            let on = crate::skar::lies(
                usize::from(w.map),
                [
                    models::metres(d.p.0),
                    models::metres(d.p.2),
                    models::metres(d.p.1),
                ],
            );
            // A bike stands on its own, leaning a little, the way it was
            // left (Arena 19); and from far off as its far shapes.
            if d.weapon == weapons::gear::BIKE {
                let mid = [on[0], on[1] + 0.6, on[2]];
                if away(v.eye.at, on) > DROPS_SEEN || !in_view(&v.eye, mid, 1.6) {
                    continue;
                }
                let yaw = f32::from(d.mag) / 256.0 * TAU;
                // A pair of skis lies flat on the snow, its poles over it
                // (Arena 30).
                if d.spare >= weapons::SKIS {
                    let flat = mul(&shift(on), &turn_y(yaw));
                    let far = away(v.eye.at, on) > props::FAR;
                    self.skis(f, &flat, d.spare, Skis::Lying, far, !far)?;
                    continue;
                }
                // Over on its side, the bar and the pedal keep it a hand
                // over the ground.
                let lean = c.bike_lean(d, v.now);
                let up = 0.2 * ((lean - 0.1) / 1.32).clamp(0.0, 1.0);
                let base = mul(
                    &shift([on[0], on[1] + up, on[2]]),
                    &mul(&turn_y(yaw), &turn_z(lean)),
                );
                let far = away(v.eye.at, on) > props::FAR;
                self.bike(f, &base, d.spare, 0.0, far, !far)?;
                continue;
            }
            if away(v.eye.at, on) > DROPS_SEEN || !in_view(&v.eye, on, 1.0) {
                continue;
            }
            // Gear: a grenade stands as it is, a vest lies flat.
            if arena_rules::drops::is_gear(d.weapon) {
                let (up, lying) = if d.weapon == weapons::gear::VEST_HELMET {
                    (self.vest, true)
                } else if d.weapon == weapons::gear::NADE + nade::MINE {
                    // Mines lie flat (Arena 24).
                    (self.nades[usize::from(nade::MINE)], true)
                } else {
                    let k = usize::from(d.weapon - weapons::gear::NADE) % nade::KINDS;
                    (self.nades[k], false)
                };
                let Some(id) = up.id() else {
                    continue;
                };
                let at = [
                    models::metres(d.p.0),
                    models::metres(d.p.2) + if lying { 0.0 } else { 0.06 },
                    models::metres(d.p.1),
                ];
                let turn = f32::from(d.id.wrapping_mul(40_503)) / 65_536.0 * TAU;
                let mut m = Mesh::new(mul(&shift(at), &turn_y(turn)));
                m.casts = false;
                put(f, id, &m)?;
                continue;
            }
            let Some(id) = self.arm(d.weapon, 0) else {
                continue;
            };
            let at = [
                models::metres(d.p.0),
                models::metres(d.p.2) + 0.03,
                models::metres(d.p.1),
            ];
            if away(v.eye.at, at) < NEAR_BY {
                continue;
            }
            let turn = f32::from(d.id.wrapping_mul(40_503)) / 65_536.0 * TAU;
            let mut m = Mesh::new(mul(
                &shift(at),
                &mul(&turn_y(turn), &turn_z(core::f32::consts::FRAC_PI_2)),
            ));
            m.image = Some(ResourceId(image::METAL));
            m.gloss = 0.5;
            m.casts = false;
            put(f, id, &m)?;
        }
        // Smoke. Each cloud is a heap that holds the ball the room's rule
        // has it, and is no larger than it where figures stand, so that
        // it hides from the player what it hides from everyone
        // (`State::smoked`), whatever else is in the view. From inside a
        // cloud one sees the scene's own fog instead (`Air::smoke`), and
        // with the air all smoke there are none here.
        // It is a heap of lumps (`models::cloud`), and the ball until the
        // heap is built.
        for cloud in clouds {
            let (id, at) = match self.cloud.id() {
                Some(id) => (id, heap(cloud.mid, cloud.r)),
                None => (ball, puff(cloud.mid, cloud.r)),
            };
            let mut m = Mesh::new(at);
            m.tint = cloud_tint(c, cloud.k, [0.5, 0.5, 0.515]);
            m.casts = false;
            put(f, id, &m)?;
        }
        // Then small puffs on the clouds, to break their outline: on
        // those that are far off first, for as long as they are within
        // their share ([`Shares`]), and on none that comes near the eye.
        let ahead = v.eye.axes().2;
        let mut spent = 0.0;
        for cloud in clouds.iter().rev() {
            let s = cloud.r;
            let before = dot(sub(cloud.mid, v.eye.at), ahead) - 1.3 * s;
            if before < 0.5 {
                continue;
            }
            // Puffs about it, softer than it: a skirt of them low, where
            // smoke spreads along the ground, a ring of them about its
            // middle and a few on top; all turning slowly, each rising and
            // falling a little.
            let turn = v.room as f32 / 14_000.0 + cloud.k as f32 * 1.3;
            let drift = |n: f32| 0.05 * sin(v.room as f32 / 900.0 + n * 2.1 + cloud.k as f32);
            let place = |n: usize| {
                let (a, out, up, size, flat) = PUFFS[n];
                let a = a + turn;
                let nf = n as f32;
                let at = [
                    cloud.mid[0] + (out * cos(a) + drift(nf)) * s,
                    cloud.mid[1] + (up + drift(nf + 0.5)) * s,
                    cloud.mid[2] + (out * sin(a) + drift(nf + 1.0)) * s,
                ];
                (at, size * s, flat)
            };
            let cost: f32 = (0..PUFFS.len())
                .map(|n| {
                    let (at, size, _) = place(n);
                    whole(&v.eye, at, size)
                })
                .sum();
            if spent + cost > shares.puffs {
                break;
            }
            spent += cost;
            for (n, puff) in PUFFS.iter().enumerate() {
                let (at, size, flat) = place(n);
                // Lighter the higher they are.
                let shade = 0.5 + 0.08 * puff.2;
                // See-through at their edges (ABI 1.5): the cloud's own
                // heap under them stays whole, as the rules have it.
                let mut g = Glass::new(mul(&shift(at), &sized([size, size * flat, size])), 0.7);
                g.tint = lin(cloud_tint(c, cloud.k, [shade, shade, shade * 1.02]));
                g.unlit = false;
                g.receives = true;
                self.lay(ball, &g, v.eye.at);
            }
        }
        // The explosions, nearest first: a ball of fire that swells and
        // falls in, with a darker one growing about it. They are drawn
        // for as long as they are within their share ([`Shares`]): one
        // that is so near that its fire fills the window may not be, nor
        // those after it. Its light is on the whole scene by then
        // (`Air::glare`).
        let mut blasts: Vec<&crate::client::Blast> = c.blasts.iter().collect();
        nearest_first(&mut blasts, |b| away(v.eye.at, b.at));
        let mut spent = 0.0;
        for b in blasts {
            let age = (v.now - b.since) as f32;
            let mut balls: [Option<(V3, V3, V3, bool)>; 2] = [None, None];
            match b.kind {
                nade::HE => {
                    let t = age / crate::client::BLAST_MS as f32;
                    let swell = if t < 0.25 {
                        t / 0.25
                    } else {
                        1.0 - (t - 0.25) / 0.75
                    };
                    let core = 0.3 + 1.9 * swell;
                    balls[0] = Some((
                        [b.at[0], b.at[1] + 0.4, b.at[2]],
                        [core, core, core],
                        [2.2, 1.5 - t, 0.5 - 0.4 * t],
                        false,
                    ));
                    let smoke = 0.6 + 2.2 * t;
                    let dark = 0.3 - 0.1 * t;
                    balls[1] = Some((
                        [b.at[0] + 0.3, b.at[1] + 1.0 + t, b.at[2] - 0.2],
                        [smoke * 0.7, smoke * 0.6, smoke * 0.7],
                        [dark, dark * 0.95, dark * 0.9],
                        true,
                    ));
                }
                nade::FIRE => {
                    // A flat burst of fire along the floor, and no smoke.
                    let t = age / crate::client::BLAST_MS as f32;
                    let swell = if t < 0.2 {
                        t / 0.2
                    } else {
                        (1.0 - (t - 0.2) / 0.8).max(0.0)
                    };
                    let wide = 0.3 + 2.4 * swell;
                    balls[0] = Some((
                        [b.at[0], b.at[1] + 0.25, b.at[2]],
                        [wide, 0.3 + 0.9 * swell, wide],
                        [2.2, 1.2 - 0.6 * t, 0.35],
                        false,
                    ));
                }
                nade::FLASH if age < 140.0 => {
                    let s = 0.4 + age / 140.0;
                    balls[0] = Some((b.at, [s, s, s], [3.0, 3.0, 2.8], false));
                }
                // A staff's bolt bursts small and violet (Arena 25).
                nade::BOLT if age < 260.0 => {
                    let t = age / 260.0;
                    let s = 0.25 + 0.9 * t;
                    balls[0] = Some((b.at, [s, s, s], [1.4 - t, 0.9 - 0.6 * t, 2.6 - t], false));
                }
                _ => {}
            }
            for (at, size, tint, lit) in balls.into_iter().flatten() {
                // Far enough before the eye its cost is known from what
                // it covers; near, it is counted.
                let before = dot(sub(at, v.eye.at), ahead) - size[0];
                let cost = if before > 0.5 {
                    whole(&v.eye, at, size[0])
                } else {
                    self.round.charge(&mul(&shift(at), &sized(size)), &v.eye)
                };
                if spent + cost > shares.blasts {
                    continue;
                }
                spent += cost;
                // The fire adds its light to what is behind it, twice as
                // bright, so that it glows; the smoke lies over it.
                let mut g = Glass::new(mul(&shift(at), &sized(size)), if lit { 0.85 } else { 1.0 });
                g.tint = if lit {
                    lin(tint)
                } else {
                    scale(lin(tint), 2.0)
                };
                g.unlit = !lit;
                g.additive = !lit;
                self.lay(ball, &g, v.eye.at);
            }
            // Its light on all about it, for as long as it burns.
            let t = (age / crate::client::BLAST_MS as f32).clamp(0.0, 1.0);
            let k = (1.0 - t) * (1.0 - t);
            match b.kind {
                nade::HE => self.shine(
                    [b.at[0], b.at[1] + 0.8, b.at[2]],
                    [12.0 * k, 7.0 * k, 2.4 * k],
                    10.0,
                    v.eye.at,
                ),
                nade::FIRE => self.shine(
                    [b.at[0], b.at[1] + 0.5, b.at[2]],
                    [9.0 * k, 4.2 * k, 1.2 * k],
                    8.0,
                    v.eye.at,
                ),
                nade::FLASH if age < 220.0 => {
                    let k = 1.0 - age / 220.0;
                    self.shine(b.at, [24.0 * k, 24.0 * k, 22.0 * k], 14.0, v.eye.at)
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The clouds that are drawn in the view `v`, the nearest first, each
    /// with what its ball costs to draw: those that have something left
    /// of them and that the eye is not well inside (from there one sees
    /// the scene's fog).
    fn smoke_in_view(&self, v: &View, c: &Client) -> Vec<Smoke> {
        let mut all = Vec::new();
        if self.ball.id().is_none() {
            return all;
        }
        // A chemist sees through smoke, though not through gas (Arena 23).
        let chemist = c.faction() == arena_rules::faction::CHEMISTS;
        for (k, cloud) in c.world.clouds.iter().enumerate() {
            if cloud.until <= v.room || (chemist && !cloud.gas) {
                continue;
            }
            let age = (v.room - cloud.t0) as f32;
            let left = (cloud.until - v.room) as f32;
            // It rolls out of the grenade on the ground, quickly at first,
            // and thins away at its end.
            let rise = 1.0 - (age / 700.0).min(1.0);
            let grown = (1.0 - rise * rise * rise) * (left / 1_500.0).min(1.0);
            let full = models::metres(nade::CLOUD_R);
            let r = full * grown;
            let mid = [
                models::metres(cloud.p.0),
                models::metres(cloud.p.2),
                models::metres(cloud.p.1),
            ];
            if r < 0.05 || away(v.eye.at, mid) < full * 0.9 {
                continue;
            }
            // One that is not in the window at all costs its mesh; the
            // others are counted.
            // (As large as the heap reaches, which is more than the
            // ball did on its top: granskning 0085, fynd 4.)
            let [across, upward] = spans(
                &v.eye,
                [mid[0], mid[1] + 0.12 * r, mid[2]],
                r * models::HEAP_MOST,
            );
            // (Drawn sparely, one in the window is not counted either: it
            // is not drawn, and the air is thick instead.)
            let cost = if across == 0.0 || upward == 0.0 {
                0.0
            } else if v.spare {
                // (Any cost will do: there is no share to be within.)
                1.0
            } else if self.cloud.id().is_some() {
                self.lumpy.charge(&heap(mid, r), &v.eye)
            } else {
                self.round.charge(&puff(mid, r), &v.eye)
            };
            all.push(Smoke { mid, r, cost, k });
        }
        nearest_first(&mut all, |k| away(v.eye.at, k.mid));
        all
    }

    /// Figure `i`, placed for what it is doing (`rig::pose`).
    fn figure(&self, f: &mut Frame, c: &Client, i: usize, v: &View) -> Result<(), VyError> {
        let fig = &c.world.fig[i];
        let pace = &c.pace[i];
        let yaw = yaw_radians(fig.yaw);
        let alive = fig.alive();
        let wid = fig.weapon();
        // The way it goes, seen from the way it faces.
        let (sy, cy) = (sin(yaw), cos(yaw));
        let ahead = pace.vel[0] * sy + pace.vel[1] * cy;
        let right = pace.vel[0] * cy - pace.vel[1] * sy;
        let speed = if alive { pace.speed() } else { 0.0 };
        let run = if alive {
            run_pose(&fig.motion, v.room)
        } else {
            (0.0, 0.0)
        };
        // A passenger in a race sits on its rider's carrier, turned the
        // way it aims (Arena 32).
        let rider = i.wrapping_sub(1);
        let seat = alive
            && c.race()
            && i % 2 == 1
            && c.world.fig[rider].present
            && c.world.fig[rider].alive();
        let stance = Stance {
            speed,
            heading: if speed > 0.05 {
                libm::atan2f(right, ahead)
            } else {
                0.0
            },
            stride: pace.stride,
            low: c.low[i],
            air: pace.air,
            rise: pace.rise,
            landed: (v.now - c.down_at[i]).clamp(0, 10_000) as f32,
            pitch: f32::from(fig.pitch) / 65_536.0 * TAU,
            hold: if fig.riding() && c.on_skis(fig.hand) {
                Hold::Skis
            } else {
                hold(wid)
            },
            fired: (v.now - pace.fired_at).clamp(0, 10_000) as f32,
            hurt: (v.now - pace.hurt_at).clamp(0, 10_000) as f32,
            reloading: fig.has(flag::RELOADING),
            out: if alive {
                -1.0
            } else {
                (v.now - pace.out_at).clamp(0, 10_000) as f32
            },
            t: v.now as f32 / 1000.0 + i as f32 * 1.7,
            sprint: run.0,
            slide: run.1,
        };
        let (pose, at, yaw) = if seat {
            let bike = yaw_radians(c.world.fig[rider].yaw);
            let twist = libm::remainderf(yaw - bike, TAU);
            // (On skis it sits on a sled behind, Arena 33.)
            let sat = if c.skis() {
                rig::sledded(&stance, twist)
            } else {
                rig::seated(&stance, twist)
            };
            (sat, c.drawn(rider, v.room), bike)
        } else {
            (rig::pose(&stance), c.drawn(i, v.room), yaw)
        };
        // One who rides sideways drifts: the bike turns part of the way
        // towards where it goes and leans into it, most going straight
        // across and less and less towards back (Arena 21). It turns and
        // leans about the rider's head, so that the wheels slide out under
        // it and the head is drawn where it is hit (granskning 0094, fynd 5
        // and 6).
        let (drift, lean) = if alive && fig.riding() && speed > 1.0 {
            let heading = libm::atan2f(right, ahead);
            let much = ((speed - 1.0) / 4.0).min(1.0) * sin(heading);
            (0.4 * much, 0.18 * much)
        } else {
            (0.0, 0.0)
        };
        let head = [0.0, rig::bike::HEAD_UP, 0.0];
        let base = mul(
            &mul(&shift(at), &turn_y(yaw)),
            &mul(
                &mul(&shift(head), &mul(&turn_y(drift), &turn_z(-lean))),
                &shift(scale(head, -1.0)),
            ),
        );
        // An infiltrator in its shadow is a shimmer of the air, a little
        // plainer to its own team; one a war cry makes tougher glows red
        // (Arena 23).
        if alive && fig.fx & fx::SHADOW != 0 {
            if let Some(ball) = self.ball.id() {
                let own = c.me().is_some_and(|me| me.team() == fig.team());
                let mut g = Glass::new(
                    mul(
                        &shift([at[0], at[1] + 0.9, at[2]]),
                        &sized([0.55, 1.85, 0.55]),
                    ),
                    if own { 0.3 } else { 0.1 },
                );
                g.tint = [0.75, 0.82, 0.95];
                g.gloss = 0.8;
                self.lay(ball, &g, v.eye.at);
            }
            return Ok(());
        }
        if alive && fig.fx & fx::TOUGH != 0 {
            if let Some(ball) = self.ball.id() {
                let pulse = 0.18 + 0.08 * sin(v.room as f32 / 120.0);
                let mut g = Glass::new(
                    mul(
                        &shift([at[0], at[1] + 0.95, at[2]]),
                        &sized([0.95, 2.1, 0.95]),
                    ),
                    pulse,
                );
                g.tint = [1.6, 0.25, 0.1];
                g.additive = true;
                g.unlit = true;
                self.lay(ball, &g, v.eye.at);
            }
        }
        let flash = (v.now - pace.fired_at < 50).then_some(pace.fired_at);
        // Explosive in hand is drawn there, in place of the knife it moves
        // as (granskning 0104, fynd 9): no weapon's model is number MAX.
        let c4 = alive && fig.hand == weapons::C4_HAND;
        let arm = if c4 { (u8::MAX, 0) } else { (wid, fig.blade) };
        let off = away(v.eye.at, at);
        let far = off > if c.race() { RACE_FAR } else { FIGURE_FAR };
        // (A pack in a race is drawn simpler, and what a scope brings near is
        // near.)
        let zoom = (v.eye.focal * 0.7536 / v.eye.centre[1]).max(1.0);
        let seen = off * if c.race() { 1.7 } else { 1.0 } / zoom;
        let stood = self.teams.stand(&base, &pose, &stance, who(c, i), seen);
        self.posed(
            f,
            &pose,
            &base,
            self.dressed(c, i),
            arm,
            fig.has(flag::HELMET),
            flash,
            far,
            stood,
        )?;
        if c4 && pose.armed && !far {
            self.c4_pack(f, &mul(&base, &pose.weapon), false)?;
        }
        // The sled under a passenger on skis (Arena 33), the carrier under
        // one on a bike.
        if seat && c.skis() {
            let paint = c.world.fig[rider].hand.saturating_sub(weapons::BIKE_HAND);
            self.sled(f, &base, paint, far)?;
        } else if seat && !far {
            if let Some(id) = self.cube.id() {
                let mut m = Mesh::new(mul(
                    &base,
                    &mul(
                        &shift([0.0, rig::CARRIER[1] - 0.1, rig::CARRIER[2]]),
                        &sized([0.3, 0.04, 0.46]),
                    ),
                ));
                m.tint = [0.22, 0.22, 0.24];
                m.gloss = 0.5;
                put(f, id, &m)?;
            }
        }
        // Its bike under it, the cranks turning with its feet; or its
        // skis, and its poles in its hands (Arena 30).
        if alive && fig.riding() {
            let paint = fig.hand - weapons::BIKE_HAND;
            let far = away(v.eye.at, at) > if c.race() { RACE_BIKE_FAR } else { props::FAR };
            if c.on_skis(fig.hand) {
                let on = Skis::On(pace.stride, speed);
                self.skis(f, &base, paint, on, far, !far)?;
            } else {
                self.bike(f, &base, paint, rig::crank(pace.stride), far, !far)?;
            }
        }
        Ok(())
    }

    /// A figure in a pose, with its weapon; `far` off, as its parts seen
    /// from far off.
    #[allow(clippy::too_many_arguments)]
    fn posed(
        &self,
        f: &mut Frame,
        pose: &rig::Pose,
        base: &M34,
        agent: usize,
        (wid, make): (u8, u8),
        helmet: bool,
        flash: Option<i64>,
        far: bool,
        stood: bool,
    ) -> Result<(), VyError> {
        if !stood {
            self.body(f, agent, base, &pose.parts, helmet, true, far)?;
        }
        if !pose.armed {
            return Ok(());
        }
        if let Some(id) = self.arm(wid, make) {
            let gun = mul(base, &pose.weapon);
            let mut m = Mesh::new(gun);
            m.image = Some(ResourceId(image::METAL));
            m.gloss = 0.5;
            put(f, id, &m)?;
            // A flash at its muzzle when it has just fired.
            // (Not a silenced pistol's, granskning 0102, fynd 8.)
            let flashes = weapons::get(wid).magazine > 0 && !weapons::quiet(wid);
            if let Some(when) = flash.filter(|_| flashes) {
                if let Some(fl) = self.flash.id() {
                    let at = mul(&gun, &shift([0.0, 0.03, muzzle(wid)]));
                    let mut g = Glass::new(mul(&at, &models::flash_turn(when)), 1.0);
                    g.tint = [3.6, 3.0, 2.0];
                    g.additive = true;
                    let p = [at[3], at[7], at[11]];
                    let eye = self.after.borrow().eye;
                    self.lay(fl, &g, eye);
                    self.shine(p, [3.0, 2.2, 1.0], 4.0, eye);
                }
            }
        }
        Ok(())
    }

    /// The parts of a body of `agent` (`figures`), each placed by `parts`
    /// and all by `base`; under a helmet, the head without what the agent
    /// wears on it.
    #[allow(clippy::too_many_arguments)]
    fn body(
        &self,
        f: &mut Frame,
        agent: usize,
        base: &M34,
        parts: &[(usize, M34)],
        helmet: bool,
        casts: bool,
        far: bool,
    ) -> Result<(), VyError> {
        let agent = agent.min(figures::AGENTS - 1);
        // An agent not yet built is drawn as the first of its side, and a
        // head under a helmet not yet built as the head; one far off as
        // its parts seen from far off, those that are up.
        // A faction's agent (Arena 24) is drawn whole or not at all: until
        // all its parts are up, as the first of the faction, and before
        // that as the blue side's first. (A figure of half one agent and
        // half another was seen for a moment at the start of a match.)
        let agent = if agent < 2 * figures::TO_A_SIDE || self.agent_up(agent) {
            agent
        } else if self.agent_up(figures::first_of(agent)) {
            figures::first_of(agent)
        } else {
            0
        };
        let first = figures::first_of(agent);
        let side_first = if first < 2 * figures::TO_A_SIDE {
            first
        } else {
            0
        };
        let model = |a: usize, p: usize| {
            far.then(|| self.far_parts[a][p].id())
                .flatten()
                .or_else(|| self.parts[a][p].id())
                .or_else(|| self.parts[first][p].id())
                .or_else(|| self.parts[side_first][p].id())
        };
        let mut draw = |p: usize, m: &M34| -> Result<(), VyError> {
            // Under a helmet: the agent's own head without what it wears
            // on it, or its head when that is the same shape (one who
            // wears nothing on it), and only then the first's (granskning
            // 0085, fynd 3).
            let shown = if p == part::HEAD && helmet {
                let same = figures::shape_of(agent, part::HEAD_BARE)
                    == figures::shape_of(agent, part::HEAD);
                let head = if same { part::HEAD } else { part::HEAD_BARE };
                far.then(|| self.far_parts[agent][head].id())
                    .flatten()
                    .or_else(|| self.parts[agent][part::HEAD_BARE].id())
                    .or_else(|| same.then(|| self.parts[agent][part::HEAD].id()).flatten())
                    .or_else(|| model(first, part::HEAD_BARE))
                    .or_else(|| model(agent, part::HEAD))
            } else {
                model(agent, p)
            };
            let Some(id) = shown else {
                return Ok(());
            };
            let mut mesh = Mesh::new(mul(base, m));
            // Cloth has a weave; skin and leather have not.
            if !matches!(
                p,
                part::HEAD
                    | part::HEAD_BARE
                    | part::HAND
                    | part::HAND_ON_FORE
                    | part::BOOT
                    | part::HELMET
            ) {
                mesh.image = Some(ResourceId(image::CLOTH));
            }
            mesh.gloss = if p == part::HELMET { 0.3 } else { 0.06 };
            mesh.casts = casts;
            put(f, id, &mesh)
        };
        for (p, m) in parts {
            draw(*p, m)?;
            if *p == part::HEAD && helmet {
                draw(part::HELMET, m)?;
            }
        }
        Ok(())
    }

    /// The weapon in the player's hands, in front of the eye, with the
    /// bob of walking, the kick of a shot and the dip of a reload; and
    /// the arms that hold it.
    fn held(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        if c.riding() {
            return self.ridden(f, c, v);
        }
        let wid = c.weapon();
        if c.scoped && weapons::scoped(wid) {
            return Ok(());
        }
        let ground = 1.0 - v.air;
        // In a sprint the weapon is carried low and turned across the
        // body and bobs more; in a slide it leans (Arena 20).
        let (sprint, slide) = run_pose(&c.my_motion(v.room), v.room);
        let sprint = sprint * ground;
        let bob = [
            sin(v.stride) * 0.008 * ground * (1.0 + 1.2 * sprint),
            (cos(2.0 * v.stride) - 1.0) * 0.005 * ground * (1.0 + 1.5 * sprint) + 0.02 * v.air,
        ];
        let kick = (c.punch.1 / 900.0).min(0.06);
        // A weapon made with its own hands is loaded in them, in view: only
        // the others dip out of it.
        let reload = i64::from(weapons::get(wid).reload);
        let loading = (v.room < c.reload_until).then(|| {
            let left = (c.reload_until - v.room).min(reload);
            (reload - left) as f32 / reload.max(1) as f32
        });
        let fist = c.nade_in_hand().is_some() || c.hand == weapons::C4_HAND;
        let made = self.hands.loads_in_view(wid) && !fist;
        let dip = match loading {
            Some(_) if made => 0.0,
            _ => (1.0 - v.raise) * 0.22,
        };
        // Where the grip is held: a pistol further out, a long weapon
        // nearer the shoulder.
        let (right, down, ahead) = match hold(wid) {
            Hold::Blade => BLADE_AT,
            Hold::Short => (0.14, -0.16, 0.42),
            Hold::Long | Hold::Bike | Hold::Skis => (0.13, -0.16, 0.3),
        };
        let local = mul(
            &shift([right + bob[0], down + bob[1] - dip, ahead - kick]),
            &mul(&turn_x(-kick * 1.6 - dip * 1.4), &turn_y(-0.04)),
        );
        let local = if sprint > 0.0 || slide > 0.0 {
            mul(
                &local,
                &mul(
                    &shift([
                        -0.04 * sprint,
                        -0.03 * sprint - 0.02 * slide,
                        -0.02 * sprint,
                    ]),
                    &mul(
                        &turn_y(-0.5 * sprint),
                        &mul(
                            &turn_x(0.25 * sprint),
                            &turn_z(-0.35 * sprint + 0.22 * slide),
                        ),
                    ),
                ),
            )
        } else {
            local
        };
        // The knife swings: a quick slash goes across the view from the
        // right and the next from the left, the blade leading; the heavy
        // blow is drawn back and up and then driven forward and down.
        let local = match knife_swing(c, v.now) {
            Some(swing) => mul(&local, &swing),
            None => local,
        };
        // Looked over: turned to show one side and then the other, or
        // the knife played with in the fingers, each make in its ways.
        let make = c.me().map_or(0, |f| f.blade);
        let (local, in_hand, fold) = match c.inspect_state(v.now) {
            Some((k, t, chained)) => {
                let l = inspected(trick(wid, make, k), t, chained);
                (mul(&local, &l.hand), l.in_hand, l.fold)
            }
            None => (local, Mesh::IDENTITY, 0.0),
        };
        let world = v.eye.world();
        let place = mul(&world, &local);
        // A knife lies in the fist with its blade up (`blade_in_hand`):
        // the hand closes round its handle there, and a trick moves the
        // knife in the hand, the hand staying closed.
        let grip_frame = if hold(wid) == Hold::Blade {
            mul(&place, &blade_in_hand())
        } else {
            place
        };
        let drawn = mul(&grip_frame, &in_hand);
        // A grenade is held in the fist where the knife's would be, and
        // drawn back with the arm when it is held back to be thrown far.
        let back = c.charge(v.now).unwrap_or(0.0);
        let nade_frame = mul(
            &place,
            &mul(
                &shift([0.02 * back, -0.06 + 0.05 * back, -0.12 * back]),
                &turn_x(-0.5 * back),
            ),
        );
        let nade = c.nade_in_hand();
        // Explosive is held in the fist as a grenade is (Arena 27).
        let c4 = c.hand == weapons::C4_HAND;
        let (grip_frame, grips) = match nade {
            Some(_) => (nade_frame, [None, Some(round_nade())]),
            None if c4 => (nade_frame, [None, Some(round_nade())]),
            None => (grip_frame, grips(wid, make)),
        };
        // The arms: from shoulders beside the eye to the weapon.
        let you = self.dressed(c, usize::from(c.you));
        // How each hand holds, in the weapon's frame: where the wrist is,
        // and for a gun the way from it to the knuckles and the way the
        // palm faces (the fingers curl that way). The trigger hand is at
        // the grip, its palm to the left of it and its fingers round the
        // front; the other under the fore-end, palm up, its fingers round
        // the right of it. A knife's hand goes on along the forearm. (The
        // model is a left hand: the right one is it mirrored,
        // `models::part::HAND`.)
        let front = turned(&world, [0.0, 0.0, 1.0]);
        // The new hands, once they are there, and the weapon made for them
        // (of the knives the one every figure has).
        let ready = self.hands.ready();
        let own = ready && !fist && self.hands.has(wid) && (wid != weapons::KNIFE || make == 0);
        if ready {
            let does = Does {
                weapon: (!fist).then_some(wid),
                shot: v.now.saturating_sub(c.cases[0]),
                loading: loading.filter(|_| !fist),
                raise: v.raise,
                rounds: c.rounds().0,
                now: v.now,
                eye: world,
                lit: v.now < c.flash_until,
                shirt: lin(
                    figures::PALETTES[you][figures::stuff::SHIRT].map(|c| f32::from(c) / 255.0)
                ),
            };
            self.hands.hold(&grip_frame, &does, own.then_some(&drawn))?;
        }
        let old = if ready { [None, None] } else { grips };
        for (k, grip) in old.into_iter().enumerate() {
            let Some((wrist, how)) = grip else {
                continue;
            };
            let side = if k == 0 { -1.0 } else { 1.0 };
            let shoulder = at(
                &world,
                if k == 0 {
                    [-0.1, -0.3, 0.02]
                } else {
                    [0.22, -0.3, -0.06]
                },
            );
            let pole = turned(&world, [side * 0.8, -1.0, -0.2]);
            let wrist = at(&grip_frame, wrist);
            let (upper, fore) = rig::arm(shoulder, wrist, pole, front);
            let hand = match how {
                Some((to_knuckles, palm)) => crate::math::limb(
                    wrist,
                    unit(turned(&grip_frame, to_knuckles), [0.0, -1.0, 0.0]),
                    turned(&grip_frame, palm),
                ),
                None => mul(&fore, &shift([0.0, -rig::FORE, 0.0])),
            };
            let hand = if k == 1 {
                mul(&hand, &crate::math::sized([-1.0, 1.0, 1.0]))
            } else {
                hand
            };
            // The hand under a fore-end holds it as a fore-end is held,
            // and so does the hand round a knife's handle: every finger
            // round it and the thumb along it towards the blade. Only a
            // gun's trigger hand has its first finger along the trigger.
            let shape = if k == 0 || hold(wid) == Hold::Blade || nade.is_some() || c4 {
                part::HAND_ON_FORE
            } else {
                part::HAND
            };
            let parts = [
                (part::UPPER_ARM, rig::sided(upper, side)),
                (part::FOREARM, rig::sided(fore, side)),
                (shape, hand),
            ];
            self.body(f, you, &Mesh::IDENTITY, &parts, false, false, false)?;
        }
        if c4 {
            let frame = mul(&nade_frame, &mul(&shift([0.0, 0.01, 0.02]), &turn_x(-0.4)));
            self.c4_pack(f, &frame, false)?;
        } else if let Some(kind) = nade {
            if let Some(id) = self.nades[usize::from(kind).min(nade::KINDS - 1)].id() {
                // A mine is held flat on the palm, smaller than it would
                // look at the size of a grenade (Arena 24).
                let frame = if kind == nade::MINE {
                    mul(
                        &nade_frame,
                        &mul(
                            &shift([0.0, 0.02, 0.05]),
                            &mul(&turn_x(-0.35), &sized([0.55, 0.55, 0.55])),
                        ),
                    )
                } else {
                    nade_frame
                };
                let mut m = Mesh::new(frame);
                m.image = Some(ResourceId(image::METAL));
                m.gloss = 0.35;
                m.casts = false;
                put(f, id, &m)?;
            }
        } else if let Some(id) = self.arm(wid, make).filter(|_| !own) {
            let place = drawn;
            let shown = |at: M34| {
                let mut m = Mesh::new(at);
                m.image = Some(ResourceId(image::METAL));
                m.gloss = 0.55;
                m.casts = false;
                // Lit by its own flash for as long as that burns.
                if v.now < c.flash_until && weapons::get(wid).magazine > 0 && !weapons::quiet(wid) {
                    m.tint = [1.25, 1.12, 1.0];
                }
                m
            };
            // The butterfly knife: its blade turns between its handles.
            let apart = (self.butterfly[0].id(), self.butterfly[1].id());
            match apart {
                (Some(handles), Some(blade)) if wid == weapons::KNIFE && make == 7 => {
                    let pivot = crate::arms::PIVOT;
                    let turned = mul(
                        &place,
                        &mul(
                            &shift(pivot),
                            &mul(&turn_x(fold), &shift([-pivot[0], -pivot[1], -pivot[2]])),
                        ),
                    );
                    put(f, handles, &shown(place))?;
                    put(f, blade, &shown(turned))?;
                }
                _ => put(f, id, &shown(place))?,
            }
        }
        self.shot(f, c, v, wid, &place)
    }

    /// What a shot of the weapon in hand, at `place`, throws out and lights:
    /// its cases and its flash.
    fn shot(
        &self,
        f: &mut Frame,
        c: &Client,
        v: &View,
        wid: u8,
        place: &M34,
    ) -> Result<(), VyError> {
        // The cases of its last shots, thrown out to the right and up,
        // tumbling, and falling away.
        if weapons::get(wid).magazine > 0 && c.nade_in_hand().is_none() {
            if let Some(cube) = self.cube.id() {
                for (k, &when) in c.cases.iter().enumerate() {
                    let t = v.now.saturating_sub(when) as f32 / 1000.0;
                    if !(0.0..CASE_S).contains(&t) {
                        continue;
                    }
                    let port = [0.018, 0.035, 0.35 * muzzle(wid)];
                    let fly = [
                        port[0] + 1.5 * t,
                        port[1] + 1.3 * t - 4.9 * t * t,
                        port[2] - 0.35 * t,
                    ];
                    let spin = mul(&turn_y(t * 40.0 + k as f32), &turn_x(t * 25.0));
                    let mut m = Mesh::new(mul(
                        place,
                        &mul(&shift(fly), &mul(&spin, &sized([0.009, 0.009, 0.022]))),
                    ));
                    m.tint = [0.86, 0.66, 0.3];
                    m.gloss = 0.6;
                    m.casts = false;
                    put(f, cube, &m)?;
                }
            }
        }
        if v.now < c.flash_until && weapons::get(wid).magazine > 0 && !weapons::quiet(wid) {
            if let Some(fl) = self.flash.id() {
                let at = mul(place, &shift([0.0, 0.03, muzzle(wid)]));
                let mut g = Glass::new(mul(&at, &models::flash_turn(c.flash_until)), 1.0);
                g.tint = [3.6, 3.0, 2.0];
                g.additive = true;
                self.lay(fl, &g, v.eye.at);
                // The flash lights the hands, the gun and what is near.
                self.shine([at[3], at[7], at[11]], [3.5, 2.6, 1.2], 5.0, v.eye.at);
            }
        }
        Ok(())
    }
}

impl Three {
    /// A bike placed by `base`, the frame of its rider (`rig::bike`): of
    /// `paint` (`props::bike_paint`), its cranks turned by `turned`
    /// (`rig::crank`), as its far shapes when `far`, casting a shadow when
    /// `casts`.
    fn bike(
        &self,
        f: &mut Frame,
        base: &M34,
        paint: u8,
        turned: f32,
        far: bool,
        casts: bool,
    ) -> Result<(), VyError> {
        let frame = mul(base, &rig::BIKE_FRAME);
        let a = props::AXLE;
        let cranks = mul(
            &frame,
            &mul(
                &shift(a),
                &mul(&turn_z(turned), &shift([-a[0], -a[1], -a[2]])),
            ),
        );
        let shapes = [
            (props::shape::BIKE_PAINT, frame, true),
            (props::shape::BIKE_REST, frame, false),
            (props::shape::BIKE_CRANKS, cranks, false),
        ];
        for (k, at, painted) in shapes {
            let k = if far { k + props::NEAR_SHAPES } else { k };
            let Some(id) = self.props[k].id() else {
                continue;
            };
            let mut m = Mesh::new(at);
            if painted {
                m.tint = props::bike_paint(paint);
                m.gloss = 0.5;
            } else {
                m.gloss = 0.3;
            }
            m.casts = casts;
            put(f, id, &m)?;
        }
        Ok(())
    }

    /// The sled behind a skier in a race on skis (Lavinen, Arena 33),
    /// placed by `base`, the skier's frame: a tub in the paint of its
    /// skis (`props::bike_paint`), sides, a back to lean on, two runners
    /// turned up at the front, and two shafts from its front to the
    /// skier's waist. From far off the tub and its back.
    fn sled(&self, f: &mut Frame, base: &M34, paint: u8, far: bool) -> Result<(), VyError> {
        let Some(id) = self.cube.id() else {
            return Ok(());
        };
        let (front, back) = (rig::SLED_FRONT, rig::SLED_BACK);
        let (top, half) = (rig::SLED_TOP, rig::SLED_HALF);
        let (long, mid) = (front - back, (front + back) / 2.0);
        let tint = props::bike_paint(paint);
        let dark = [0.22, 0.22, 0.24];
        let mut boxes: Vec<(M34, [f32; 3], f32)> = Vec::new();
        let at = |c: V3, size: V3| mul(&shift(c), &sized(size));
        // The tub, and its back.
        boxes.push((
            at([0.0, (top + 0.1) / 2.0, mid], [2.0 * half, top - 0.1, long]),
            tint,
            0.4,
        ));
        boxes.push((
            at([0.0, 0.6, back + 0.03], [2.0 * half, 0.5, 0.06]),
            tint,
            0.4,
        ));
        if !far {
            for side in [-1.0f32, 1.0] {
                // A side, over the tub's edge.
                boxes.push((
                    at([side * (half - 0.025), top + 0.07, mid], [0.05, 0.14, long]),
                    tint,
                    0.4,
                ));
                // A runner, and its front turned up.
                let x = side * (half - 0.06);
                boxes.push((at([x, 0.05, mid - 0.05], [0.05, 0.05, long]), dark, 0.6));
                let tip = mul(
                    &shift([x, 0.15, front + 0.06]),
                    &mul(&turn_x(-0.9), &sized([0.05, 0.05, 0.3])),
                );
                boxes.push((tip, dark, 0.6));
                // A shaft from the front of the sled to the waist.
                let (a, b) = ([0.2 * side, top - 0.03, front], [0.17 * side, 0.88, -0.12]);
                let (dy, dz) = (b[1] - a[1], b[2] - a[2]);
                let len = libm::sqrtf(dy * dy + dz * dz);
                let shaft = mul(
                    &shift(scale(add(a, b), 0.5)),
                    &mul(&turn_x(-libm::atan2f(dy, dz)), &sized([0.035, 0.035, len])),
                );
                boxes.push((shaft, dark, 0.5));
            }
        }
        for (m, tint, gloss) in boxes {
            let mut mesh = Mesh::new(mul(base, &m));
            mesh.tint = tint;
            mesh.gloss = gloss;
            mesh.casts = !far;
            put(f, id, &mesh)?;
        }
        Ok(())
    }

    /// A pair of skis placed by `base`, the frame of the figure on them
    /// (`rig::skis`, Arena 30), of `paint` (`props::bike_paint`): when a
    /// figure is `on` them, the skis under its feet and each pole from its
    /// tip in the snow up to the hand (`rig::pole_tip`, `rig::ski_hand`);
    /// lying, the poles flat over the skis; worn by the player, the skis
    /// alone. As their far shapes when `far`, casting a shadow when
    /// `casts`.
    fn skis(
        &self,
        f: &mut Frame,
        base: &M34,
        paint: u8,
        on: Skis,
        far: bool,
        casts: bool,
    ) -> Result<(), VyError> {
        let put_shape = |f: &mut Frame, k: usize, at: M34, painted: bool| {
            let k = if far { k + props::NEAR_SHAPES } else { k };
            let Some(id) = self.props[k].id() else {
                return Ok(());
            };
            let mut m = Mesh::new(at);
            if painted {
                m.tint = props::bike_paint(paint);
                m.gloss = 0.5;
            } else {
                m.gloss = 0.3;
            }
            m.casts = casts;
            put(f, id, &m)
        };
        for side in [-1.0f32, 1.0] {
            let ski = mul(
                base,
                &mul(
                    &shift([side * rig::skis::APART, 0.0, 0.0]),
                    &rig::BIKE_FRAME,
                ),
            );
            put_shape(f, props::shape::SKI, ski, true)?;
            let pole = match on {
                Skis::On(stride, speed) => {
                    let tip = rig::pole_tip(stride, side, speed);
                    let hand = rig::ski_hand(stride, side, speed);
                    pole_frame(tip, hand)
                }
                // (Lying across the skis, along the figure's x.)
                Skis::Lying => mul(
                    &shift([-0.62, 0.035, 0.1 + side * 0.14]),
                    &turn_z(-TAU / 4.0),
                ),
                // (The player's own are drawn in its hands, `Three::skied`.)
                Skis::Worn => continue,
            };
            put_shape(f, props::shape::POLE, mul(base, &pole), false)?;
        }
        Ok(())
    }

    /// The player on skis, in the first person (Arena 30): the skis under
    /// its feet, which it sees looking down, the poles in its hands at
    /// the foot of the view, and the arms from the shoulders to them.
    fn skied(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let paint = c.hand.saturating_sub(weapons::BIKE_HAND);
        let speed = c.pace[usize::from(c.you)].speed();
        let feet = [
            v.eye.at[0],
            v.eye.at[1] - models::metres(arena_rules::shot::EYE as i32),
            v.eye.at[2],
        ];
        let frame = mul(&shift(feet), &turn_y(v.eye.yaw));
        self.skis(f, &frame, paint, Skis::Worn, false, false)?;
        let you = self.dressed(c, usize::from(c.you));
        let world = v.eye.world();
        let front = turned(&world, [0.0, 0.0, 1.0]);
        for (k, side) in [(0usize, -1.0f32), (1, 1.0)] {
            // (Higher and further ahead than a figure's hands, at the foot
            // of the view, as a bike's grips are: the pole from there
            // down and back, past the edge of it.)
            let go = (speed / 4.0).clamp(0.0, 1.0);
            let back = (0.5 - 0.5 * cos(v.stride)) * go;
            let up = models::metres(arena_rules::shot::EYE as i32);
            // (Lower, wider and further ahead than a bike's, so that the
            // grips are no dark plates before the eye: granskning 0108.)
            let grip = [
                side * 0.34,
                up + RIDDEN_GRIPS[0] - 0.13 - 0.08 * back,
                RIDDEN_GRIPS[1] + 0.08 - 0.22 * back,
            ];
            let reach = rig::skis::POLE - rig::skis::HELD;
            let tip = add(
                grip,
                scale(unit([side * 0.1, -1.0, -0.5], [0.0, -1.0, 0.0]), reach),
            );
            let pole = mul(&frame, &pole_frame(tip, grip));
            if let Some(id) = self.props[props::shape::POLE].id() {
                let mut m = Mesh::new(pole);
                m.gloss = 0.3;
                m.casts = false;
                put(f, id, &m)?;
            }
            // The thumb up along the pole, the palm in.
            let (wrist, how) = closed(grip, [0.0, 1.0, 0.0], [-side, 0.0, 0.0], side > 0.0);
            let Some((to_knuckles, palm)) = how else {
                continue;
            };
            let shoulder = at(&world, [side * 0.2, -0.3, -0.04]);
            let pole = turned(&world, [side * 0.8, -1.0, -0.2]);
            let wrist = at(&frame, wrist);
            let (upper, fore) = rig::arm(shoulder, wrist, pole, front);
            let hand = crate::math::limb(
                wrist,
                unit(turned(&frame, to_knuckles), [0.0, -1.0, 0.0]),
                turned(&frame, palm),
            );
            let hand = if k == 1 {
                mul(&hand, &sized([-1.0, 1.0, 1.0]))
            } else {
                hand
            };
            let parts = [
                (part::UPPER_ARM, rig::sided(upper, side)),
                (part::FOREARM, rig::sided(fore, side)),
                (part::HAND_ON_FORE, hand),
            ];
            self.body(f, you, &Mesh::IDENTITY, &parts, false, false, false)?;
        }
        Ok(())
    }

    /// The player on a bike, in the first person: its bar and grips at
    /// the foot of the view, with the top of its frame, and the hands
    /// closed round the grips, the arms from the shoulders to them. The
    /// bar sways a little as the cranks turn.
    fn ridden(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        if c.on_skis(c.hand) {
            return self.skied(f, c, v);
        }
        // The page's own hand, which has the bike at once (granskning
        // 0088, fynd 2).
        let paint = c.hand.saturating_sub(weapons::BIKE_HAND);
        let cranked = rig::crank(v.stride);
        let sway = 0.012 * sin(cranked) * (1.0 - v.air);
        let g = rig::bike::GRIP;
        let world = v.eye.world();
        let local = mul(
            &shift([0.0, RIDDEN_GRIPS[0] - g[1], RIDDEN_GRIPS[1] - g[2]]),
            &turn_z(sway),
        );
        let frame = mul(&world, &local);
        self.bike(f, &frame, paint, cranked, false, false)?;
        let you = self.dressed(c, usize::from(c.you));
        let front = turned(&world, [0.0, 0.0, 1.0]);
        for (k, side) in [(0usize, -1.0f32), (1, 1.0)] {
            // The thumb inwards along the grip, the palm down and ahead.
            let (wrist, how) = closed(
                [side * g[0], g[1], g[2]],
                [-side, 0.0, 0.0],
                [0.0, -0.86, 0.5],
                side > 0.0,
            );
            let Some((to_knuckles, palm)) = how else {
                continue;
            };
            let shoulder = at(&world, [side * 0.2, -0.3, -0.04]);
            let pole = turned(&world, [side * 0.8, -1.0, -0.2]);
            let wrist = at(&frame, wrist);
            let (upper, fore) = rig::arm(shoulder, wrist, pole, front);
            let hand = crate::math::limb(
                wrist,
                unit(turned(&frame, to_knuckles), [0.0, -1.0, 0.0]),
                turned(&frame, palm),
            );
            let hand = if k == 1 {
                mul(&hand, &sized([-1.0, 1.0, 1.0]))
            } else {
                hand
            };
            let parts = [
                (part::UPPER_ARM, rig::sided(upper, side)),
                (part::FOREARM, rig::sided(fore, side)),
                (part::HAND_ON_FORE, hand),
            ];
            self.body(f, you, &Mesh::IDENTITY, &parts, false, false, false)?;
        }
        Ok(())
    }
}

/// How a pair of skis is drawn (`Three::skis`, Arena 30): on a figure's
/// feet, `stride` through a push of its poles at `speed`; lying; or on
/// the player's own feet, its poles in its hands apart from them.
#[derive(Clone, Copy)]
enum Skis {
    On(f32, f32),
    Lying,
    Worn,
}

/// A pole's shapes' frame (`props::shape::POLE`, from its tip up its y)
/// with its tip at `tip` and its length on through `hand`, in the frame
/// both are in (Arena 30).
fn pole_frame(tip: V3, hand: V3) -> M34 {
    let y = unit(sub(hand, tip), [0.0, 1.0, 0.0]);
    let x = unit(cross(y, [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
    let z = cross(x, y);
    [
        x[0], y[0], z[0], tip[0], x[1], y[1], z[1], tip[1], x[2], y[2], z[2], tip[2],
    ]
}

/// Where the middle of a bike's grips is drawn in the first person: how
/// far under the eye and before it, in metres (`Three::ridden`).
const RIDDEN_GRIPS: [f32; 2] = [-0.22, 0.5];

/// Which agent (`figures`) figure `i` of the world is: of its side, the
/// one its place in the world's list says, so that it keeps its clothes
/// when others come and go, and every page sees the same (granskning
/// 0085, fynd 5). Where everyone is on their own, everyone else is of the
/// other side, and the player of the blue; where the teams are of
/// factions, of the team's faction.
pub(crate) fn agent(c: &Client, i: usize) -> usize {
    if c.world.setup.mode == mode::LAST {
        return figures::agent_of(usize::from(i != usize::from(c.you)), i);
    }
    // A team of a faction wears the faction's (Arena 24).
    let team = c.world.fig[i.min(SLOTS - 1)].team();
    figures::agent_of_faction(c.faction_of_team(team), usize::from(team % 2), i)
}

/// Who figure `i` of the world is (`crate::lag`): of its team, and where
/// everyone is on their own the player is of the blue and the rest of the
/// red.
fn who(c: &Client, i: usize) -> crate::lag::Who {
    let team = c.world.fig[i.min(SLOTS - 1)].team();
    let alone = c.world.setup.mode == mode::LAST;
    crate::lag::Who {
        team: if alone {
            usize::from(i != usize::from(c.you))
        } else {
            usize::from(team % 2)
        },
        faction: if alone {
            arena_rules::faction::NONE
        } else {
            c.faction_of_team(team)
        },
        place: i,
    }
}

/// How near the eye the scene is drawn from, and how far.
const NEAR: f32 = 0.03;
const FAR: f32 = 170.0;
/// Where the sky is a place's own (`crate::skar`): past it.
const FAR_OUT: f32 = 700.0;

/// What a frame costs the client to rasterize at most, in its own units
/// (a pixel of the window, as the window has them): 64 for each pixel, and
/// no less than for a window of 2^20 pixels (SPEC-5.3.3).
fn budget(pixels: f32) -> f32 {
    64.0 * pixels.max(1_048_576.0)
}

/// What the world costs the client to rasterize at most, in the same
/// units, with what is always on the screen, in the window of `eye` at
/// `scale` pixels to the page's one. Much of it is the same in every
/// window (the shadows above all), and the rest goes by the window's
/// pixels, more for a window that is wide and low, which sees more of
/// the map; a little more with the look raised or lowered, and a fifth
/// more through the scope, where everything far off is four times as
/// large. Measured from the dearest places of the three maps in 22
/// windows, and searched about two of them in five more by the review
/// (`docs/notes/arena-3.md`, granskning 0053); the tests
/// `the_world_costs_what_it_is_reckoned_to_at_most` and
/// `review_0053_the_world_costs_no_more_than_the_page_reckons_in_any_window`
/// have the numbers.
fn world(eye: &Eye, scale: f32) -> f32 {
    let (all, _) = world_parts(eye, scale);
    all
}

/// [`world`], and of it what goes by the window's pixels: the boxes the
/// world's polygons make in the window, which a light that reaches them
/// makes cost a quarter more (SPEC-9.3.3); the rest is mostly the
/// shadows, which no light changes.
fn world_parts(eye: &Eye, scale: f32) -> (f32, f32) {
    let (w, h) = (2.0 * eye.centre[0], 2.0 * eye.centre[1]);
    let pixels = w * h * scale * scale;
    // By the window's shape: more in one that is wide and low, and a
    // little more in one that is tall and narrow.
    let shape = w / h.max(1.0);
    let wide = 1.0 + 0.175 * (shape - 1.8).max(0.0) + 0.06 * (1.3 - shape).max(0.0);
    let window = 16.3 * wide * pixels;
    let level = 30.5e6 + window + 1.0e6 * (scale * scale - 1.0);
    // The way up and down a screen holds without the scope is 74
    // degrees (`Arena::eye`).
    let scoped = eye.focal * 0.7536 > 1.5 * eye.centre[1];
    let k = 1.045 * if scoped { 1.22 } else { 1.0 };
    (level * k, window * k)
}

/// What the balls and what shots leave may cost the client to draw in a
/// frame, in windows: the clouds' own balls, the puffs on them, the
/// explosions, and the marks, blood and lines of light. Each has a share,
/// and what would be over it is not drawn: [`Three::draw`] says what is
/// seen instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shares {
    pub smoke: f32,
    pub puffs: f32,
    pub blasts: f32,
    pub sparks: f32,
}

impl Shares {
    /// Nothing: after the client's warning.
    const NONE: Shares = Shares {
        smoke: 0.0,
        puffs: 0.0,
        blasts: 0.0,
        sparks: 0.0,
    };

    /// The shares in the window of `eye` at `scale` pixels to the page's
    /// one: what is left of a frame's budget when the world has had its
    /// most ([`world`]), the picture in linear light, the score table and
    /// the other things on the screen theirs, and a fiftieth is kept. In
    /// 1280 x 800 that is 12 windows of the frame's 64, in 1920 x 1080 twice
    /// that, so that
    /// every cloud is drawn as it is; in a window that is wide and low,
    /// or through the scope, it is a few. Never less than three: what
    /// that may come to cost is what the client's warning is for
    /// (`View::spare`).
    pub(crate) fn of(eye: &Eye, scale: f32) -> Shares {
        let scale = scale.clamp(0.5, 4.0);
        let pixels = (4.0 * eye.centre[0] * eye.centre[1] * scale * scale).max(1.0);
        let all = budget(pixels);
        let screen = 1.5e6 * scale * scale;
        // The picture in linear light: two units a pixel and its op
        // (SPEC-9.3.3).
        let look = 2.0 * pixels + 64.0;
        let left =
            ((all - world(eye, scale) - screen - look - all / 50.0) / pixels).clamp(3.0, 36.0);
        Shares {
            smoke: 0.62 * left,
            puffs: 0.10 * left,
            blasts: 0.15 * left,
            sparks: 0.13 * left,
        }
    }
}

/// What shots leave and grenades in the air are not drawn nearer the
/// eye than this, in metres: there the nearest the scene is drawn from
/// cuts them, and a thing a hand wide is charged as much as a cloud.
const NEAR_BY: f32 = 0.8;
/// A ball that costs less than this is not in the view.
const SEEN: f32 = 0.002;
/// What a ball that is whole before the eye costs at most, from the box
/// about it in the window ([`whole`]): [`WHOLE`] times the box, [`EDGE`]
/// pixels for each pixel of its width and its height, and [`FLAT`]. Every
/// triangle of both its sides is charged the box about itself, and a
/// pixel or two more each way (SPEC-9.3.3); measured over balls all about
/// the eye that is five and a half boxes about the ball at most, with
/// these for the edges. The test `a_whole_ball_costs_what_it_covers_at_most`
/// holds it.
const WHOLE: f32 = 6.0;
const EDGE: f32 = 150.0;
const FLAT: f32 = 3_000.0;

/// The corners and the triangles of a model: what the page needs to
/// reckon what the client charges for drawing it.
#[derive(Default)]
struct Shape {
    at: Vec<V3>,
    tri: Vec<[u16; 3]>,
}

impl Shape {
    fn of(model: &Model) -> Shape {
        Shape {
            at: model.positions.clone(),
            tri: model
                .indices
                .chunks_exact(3)
                .map(|t| [t[0], t[1], t[2]])
                .collect(),
        }
    }

    /// What the client charges for drawing the model placed by `m` and
    /// seen from `eye`, in windows: for the mesh, and for every pixel of
    /// the box in the window about each polygon that clipping against
    /// near and far leaves of one of its triangles (SPEC-9.3.3,
    /// SPEC-D.7.1). The same sum the client makes, with every box a pixel
    /// wider each way: the client counts in the window's own pixels and
    /// in its own arithmetic, and the page's count is not to come out
    /// under it.
    fn charge(&self, m: &M34, eye: &Eye) -> f32 {
        let to_eye = mul(&eye.view(), m);
        let (w, h) = (2.0 * eye.centre[0], 2.0 * eye.centre[1]);
        let seen = |e: V3| {
            let by = eye.focal / e[2];
            [eye.centre[0] + e[0] * by, eye.centre[1] - e[1] * by]
        };
        let within = |e: &V3| e[2] >= NEAR && e[2] <= FAR;
        // Each corner in the eye's space, and where it is seen when it
        // is between near and far.
        let mut corners: Vec<(V3, [f32; 2])> = Vec::with_capacity(self.at.len());
        for p in &self.at {
            let e = at(&to_eye, *p);
            corners.push((e, if within(&e) { seen(e) } else { [0.0; 2] }));
        }
        // The pixels of the box about what is seen between `lo` and
        // `hi`, a pixel wider each way and kept to the window. (Kept to
        // the window first: a whole number of pixels is then at hand
        // without the library's floor and ceiling, which a page pays
        // for by the step.)
        let boxed = |lo: [f32; 2], hi: [f32; 2]| {
            let side = |lo: f32, hi: f32, size: f32| {
                if hi < -2.0 || lo > size + 2.0 {
                    return 0.0;
                }
                let from = (lo.clamp(1.0, size) as i32 - 1) as f32;
                let to = ((hi.clamp(0.0, size) as i32 + 3) as f32).min(size);
                to - from
            };
            side(lo[0], hi[0], w) * side(lo[1], hi[1], h)
        };
        let mut sum = 64.0f32;
        for t in &self.tri {
            let (a, b, c) = (
                &corners[usize::from(t[0])],
                &corners[usize::from(t[1])],
                &corners[usize::from(t[2])],
            );
            if within(&a.0) && within(&b.0) && within(&c.0) {
                // Nothing is cut: the box about its three corners.
                let lo = [
                    a.1[0].min(b.1[0]).min(c.1[0]),
                    a.1[1].min(b.1[1]).min(c.1[1]),
                ];
                let hi = [
                    a.1[0].max(b.1[0]).max(c.1[0]),
                    a.1[1].max(b.1[1]).max(c.1[1]),
                ];
                sum += boxed(lo, hi);
                continue;
            }
            // The polygon that clipping leaves has the corners that are
            // within, and where its sides cross near and far.
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            let mut take = |p: [f32; 2]| {
                for k in 0..2 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            };
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if within(&from.0) {
                    take(from.1);
                }
                let (a, b) = (from.0, to.0);
                for limit in [NEAR, FAR] {
                    if (a[2] < limit) != (b[2] < limit) {
                        let part = (limit - a[2]) / (b[2] - a[2]);
                        take(seen([
                            a[0] + (b[0] - a[0]) * part,
                            a[1] + (b[1] - a[1]) * part,
                            limit,
                        ]));
                    }
                }
            }
            if lo[0] <= hi[0] {
                sum += boxed(lo, hi);
            }
        }
        sum / (w * h).max(1.0)
    }
}

/// Where a cloud's ball of size `r` about `mid` is placed: a little
/// flatter than it is wide, and a little up.
fn puff(mid: V3, r: f32) -> M34 {
    mul(
        &shift([mid[0], mid[1] + 0.12 * r, mid[2]]),
        &sized([r, r * 0.82, r]),
    )
}

/// The puffs about a cloud of smoke, in its unit: the angle about it
/// they are at, how far out and how high, how large, and how much flatter
/// than round. Five low and wide, four about its middle, three on top.
const PUFFS: [(f32, f32, f32, f32, f32); 12] = [
    (0.0, 1.0, -0.2, 0.5, 0.55),
    (1.257, 0.98, -0.22, 0.48, 0.55),
    (2.513, 1.02, -0.2, 0.52, 0.55),
    (3.770, 0.97, -0.22, 0.49, 0.55),
    (5.027, 1.0, -0.2, 0.5, 0.55),
    (0.628, 0.78, 0.3, 0.46, 0.8),
    (2.199, 0.8, 0.28, 0.44, 0.8),
    (3.770, 0.76, 0.32, 0.46, 0.8),
    (5.341, 0.79, 0.3, 0.45, 0.8),
    (0.35, 0.34, 0.72, 0.42, 0.85),
    (2.44, 0.36, 0.7, 0.4, 0.85),
    (4.54, 0.33, 0.74, 0.41, 0.85),
];

/// Where the heap of a cloud of smoke (`models::cloud`) is drawn: where
/// the ball was, which it holds most of.
fn heap(mid: V3, r: f32) -> M34 {
    puff(mid, r)
}

/// The colour of cloud `k`, grey as `grey` is: a chemist's gas sickly
/// green instead (Arena 23).
fn cloud_tint(c: &Client, k: usize, grey: V3) -> V3 {
    if c.world.clouds.get(k).is_some_and(|w| w.gas) {
        [grey[0] * 0.8, grey[1] * 1.0, grey[0] * 0.55]
    } else {
        grey
    }
}

/// A cloud of smoke as it is drawn: its middle, its size now, what its
/// ball costs to draw, in windows, and its place in the room's list.
#[derive(Clone, Copy, Debug)]
struct Smoke {
    mid: V3,
    r: f32,
    cost: f32,
    k: usize,
}

fn away(a: V3, b: V3) -> f32 {
    libm::sqrtf(
        (a[0] - b[0]) * (a[0] - b[0])
            + (a[1] - b[1]) * (a[1] - b[1])
            + (a[2] - b[2]) * (a[2] - b[2]),
    )
}

/// The part of the window's width and of its height that a ball of
/// radius `s` at `at` spans at most, each 0 to 1: the sides of the box in
/// the window about everything of it that is before the eye. Nothing
/// when it is behind the eye or beside the window; all of it when the eye
/// is in the ball or nearly.
///
/// Seen from outside, a ball lies within a cone about the way to its
/// middle, of half the angle whose sine is `s` over how far off it is. A
/// point's place across the window is the tangent of its angle about the
/// eye's upright, and its place up the window the tangent of its angle
/// about the eye's level line, so the box is where those two angles go in
/// the cone: each the cone's own half-angle either way, more for a cone
/// that leans towards the line the angle is taken about.
fn spans(eye: &Eye, at: V3, s: f32) -> [f32; 2] {
    let (right, up, ahead) = eye.axes();
    let d = [at[0] - eye.at[0], at[1] - eye.at[1], at[2] - eye.at[2]];
    let dot = |a: V3| d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
    let (x, y, z) = (dot(right), dot(up), dot(ahead));
    let far = libm::sqrtf(x * x + y * y + z * z);
    if far <= s * 1.1 {
        return [1.0; 2];
    }
    let sine = s / far;
    // The part of a side of the window, `size` long with the view's
    // middle at `c`, between the angles `mid - half` and `mid + half`.
    let part = |mid: f32, lean: f32, c: f32, size: f32| {
        if sine >= lean {
            return 1.0;
        }
        let half = libm::asinf(sine / lean);
        // Nearly a quarter turn: beyond it nothing is before the eye.
        let most = 1.55f32;
        let (lo, hi) = (mid - half, mid + half);
        if lo > most || hi < -most {
            return 0.0;
        }
        let from = (c + eye.focal * libm::tanf(lo.max(-most))).clamp(0.0, size);
        let to = (c + eye.focal * libm::tanf(hi.min(most))).clamp(0.0, size);
        ((to - from) / size.max(1.0)).clamp(0.0, 1.0)
    };
    let (w, h) = (2.0 * eye.centre[0], 2.0 * eye.centre[1]);
    let across = part(
        libm::atan2f(x, z),
        libm::sqrtf(x * x + z * z) / far,
        eye.centre[0],
        w,
    );
    let upward = part(
        libm::atan2f(y, z),
        libm::sqrtf(y * y + z * z) / far,
        eye.centre[1],
        h,
    );
    [across, upward]
}

/// What a ball of radius `s` at `at` that is whole before the eye costs
/// the client to draw at most, in windows, from the box about it in the
/// window ([`WHOLE`]). A ball that comes near the eye is cut by the
/// nearest the scene is drawn from and costs what [`Shape::charge`]
/// counts, which may be much more.
fn whole(eye: &Eye, at: V3, s: f32) -> f32 {
    let (w, h) = (2.0 * eye.centre[0], 2.0 * eye.centre[1]);
    let [across, upward] = spans(eye, at, s);
    if across == 0.0 || upward == 0.0 {
        // The mesh itself, as every opcode.
        return 64.0 / (w * h).max(1.0);
    }
    let (bw, bh) = (across * w, upward * h);
    (WHOLE * bw * bh + EDGE * (bw + bh) + FLAT) / (w * h).max(1.0)
}

/// Put the few things of `all` in order, the one with the least `far`
/// first. (By hand: the library's sort is thirteen kilobytes of a page
/// that sorts a few dozen things.)
fn nearest_first<T>(all: &mut [T], far: impl Fn(&T) -> f32) {
    for i in 1..all.len() {
        let mut k = i;
        while k > 0 && far(&all[k]) < far(&all[k - 1]) {
            all.swap(k, k - 1);
            k -= 1;
        }
    }
}

/// A mesh as the client takes it: a tint within 0 to 2 a channel and a
/// gloss within 0 to 1 (SPEC-D.5.4). What is brighter than that is as
/// bright as can be.
fn within(m: &Mesh) -> Mesh {
    let mut m = *m;
    // The tint is a colour as the eye sees it: as light in the layer's
    // linear light (`lin`).
    m.tint = lin(m.tint);
    for c in &mut m.tint {
        *c = c.clamp(0.0, 2.0);
    }
    m.gloss = m.gloss.clamp(0.0, 1.0);
    m
}

/// Put a mesh in the frame's list. Everything the page draws in the
/// world goes through here, so that a colour worked out too bright (the
/// fire of an explosion, the sun) never costs the frame; and its
/// triangles are counted ([`drawn`]).
fn put(f: &mut Frame, id: ModelId, m: &Mesh) -> Result<(), VyError> {
    tally(|t| {
        if let Some(n) = t.triangles.get(id.get() as usize) {
            t.drawn.fetch_add(u64::from(n.load(Relaxed)), Relaxed);
        }
        t.meshes.fetch_add(1, Relaxed);
    });
    f.mesh(id, &within(m))
}

/// The triangles of each model the page has uploaded, by its id, and
/// those of the meshes put since [`drawn`] was last asked: the client
/// charges a frame for each (SPEC-9.3.4), and with the rest of a frame's
/// work they say how much room it leaves.
struct Tally {
    triangles: [AtomicU32; 8192],
    drawn: AtomicU64,
    meshes: AtomicU64,
}

/// The page has one. The tests run many pages at once, a page a thread, and
/// what one draws is nothing to the others.
#[cfg(not(test))]
static TALLY: Tally = Tally::new();
#[cfg(test)]
std::thread_local! {
    static TALLY: Tally = const { Tally::new() };
}

impl Tally {
    const fn new() -> Self {
        Self {
            triangles: [const { AtomicU32::new(0) }; 8192],
            drawn: AtomicU64::new(0),
            meshes: AtomicU64::new(0),
        }
    }
}

fn tally<R>(f: impl FnOnce(&Tally) -> R) -> R {
    #[cfg(not(test))]
    return f(&TALLY);
    #[cfg(test)]
    TALLY.with(f)
}

/// Upload a model of `m3` bytes, and keep its triangles.
fn up(bytes: &[u8]) -> Result<Up, VyError> {
    let id = m3::upload(bytes)?;
    let tris = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) / 3;
    tally(|t| {
        if let Some(n) = t.triangles.get(id.get() as usize) {
            n.store(tris, Relaxed);
        }
    });
    Ok(Up::Is(id))
}

/// The meshes put since this was last asked and their triangles: those of
/// the frame before, asked at the start of a frame.
pub fn drawn() -> (u64, u64) {
    tally(|t| (t.meshes.swap(0, Relaxed), t.drawn.swap(0, Relaxed)))
}

/// How the knife in the player's hand is moved by its latest swing, if
/// it is still swinging: a quick slash across the view, from the right
/// and from the left in turn, or the heavy blow, drawn back and driven
/// forward.
fn knife_swing(c: &Client, now: i64) -> Option<M34> {
    if !weapons::melee(c.weapon()) || c.nade_in_hand().is_some() {
        return None;
    }
    let len = if c.swing_heavy {
        crate::client::BLOW_MS
    } else {
        crate::client::SLASH_MS
    } as f32;
    let age = (now - c.swing_at) as f32;
    if !(0.0..len).contains(&age) {
        return None;
    }
    let t = age / len;
    let out = sin(t * core::f32::consts::PI);
    if c.swing_heavy {
        // Back and up for the first third, then forward and down, and
        // back to where it was held.
        let (back, thrust) = if t < 0.35 {
            let k = t / 0.35;
            (k, 0.0)
        } else if t < 0.6 {
            let k = (t - 0.35) / 0.25;
            (1.0 - k, k)
        } else {
            (0.0, 1.0 - (t - 0.6) / 0.4)
        };
        Some(mul(
            &shift([
                -0.04 * thrust,
                0.07 * back - 0.03 * thrust,
                -0.1 * back + 0.24 * thrust,
            ]),
            &mul(&turn_x(-0.9 * back + 0.5 * thrust), &turn_z(0.3 * back)),
        ))
    } else {
        // Across: from the right to the left, or the other way.
        let side = if c.swings % 2 == 1 { 1.0 } else { -1.0 };
        let ease = t * t * (3.0 - 2.0 * t);
        let x = side * (0.1 - 0.3 * ease);
        Some(mul(
            &shift([x, 0.03 * out, 0.1 * out]),
            &mul(
                &turn_y(side * (0.9 - 1.8 * ease)),
                &mul(&turn_z(-side * 0.9 * out), &turn_x(0.5 * out)),
            ),
        ))
    }
}

/// A way of looking a weapon over (`Client::inspect`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Trick {
    /// Brought up and turned to show its left side, then its right, and
    /// back.
    Sides,
    /// The same of a knife, held up as a knife is for its other tricks.
    Show,
    /// Rolled over with the forearm to the back of the blade and back,
    /// twice, the knife fast in the fist.
    Roll,
    /// Flicked down with the wrist to the point before the eye, and
    /// back, the knife fast in the fist.
    Flick,
    /// Spun round a finger in its ring, this many times; backwards for
    /// fewer than none.
    Ring(i8),
    /// The butterfly knife flipped shut and open again, this many times.
    Flip(u8),
}

/// The `k`th trick of weapon `wid`, of make `make` if it is the knife:
/// each knife has its own, the butterfly knife and the curved one most.
pub(crate) fn trick(wid: u8, make: u8, k: u8) -> Trick {
    if hold(wid) != Hold::Blade {
        return Trick::Sides;
    }
    // No knife leaves the hand: none is thrown up or turned in the
    // fingers (the owner, Arena 19). The curved knife hangs on a finger
    // in its ring, and the butterfly knife's handles stay in the fist.
    let ways: &[Trick] = match make {
        1 => &[Trick::Flick, Trick::Roll],
        2 => &[Trick::Show, Trick::Roll],
        3 => &[Trick::Ring(2), Trick::Ring(-3), Trick::Flick],
        4 => &[Trick::Roll, Trick::Flick],
        5 => &[Trick::Show, Trick::Flick],
        // (The machete looks over in three, the hunting knife's two in
        // between: granskning 0089, fynd 3.)
        6 => &[Trick::Flick, Trick::Show, Trick::Roll],
        7 => &[Trick::Flip(1), Trick::Flip(3), Trick::Show],
        _ => &[Trick::Roll, Trick::Show],
    };
    ways[usize::from(k) % ways.len()]
}

/// A weapon looked over: where the hand is, as a move of the weapon's
/// frame, and where a knife is in the hand, as a move in the knife's own
/// frame (`blade_in_hand`), which the hand does not follow: only the
/// curved knife's ring trick moves it there (round a finger) and the
/// butterfly knife's flip (its handles a little out along the fist).
/// `fold` is how far the butterfly knife's blade has turned from open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Looked {
    pub hand: M34,
    pub in_hand: M34,
    pub fold: f32,
}

/// The weapon in hand looked over by `trick`, `t` of the way (0 to 1).
/// Each trick is done by [`crate::client::INSPECT_CHAIN`] of its time
/// and the weapon back where the trick began, held up, where the next
/// may follow without a jump (granskning 0063, fynd 7); one that follows
/// (`chained`) is not brought up first.
pub(crate) fn inspected(trick: Trick, t: f32, chained: bool) -> Looked {
    let ease = |a: f32| a * a * (3.0 - 2.0 * a);
    // `a` to `b` of the way: 0 before, 1 after, eased between.
    let span = |a: f32, b: f32| ease(((t - a) / (b - a)).clamp(0.0, 1.0));
    // Up and out of the way of the eye in the first tenth and back in
    // the last.
    let rise = if chained {
        1.0
    } else {
        ease((t / 0.12).min(1.0))
    };
    let up = rise * ease(((1.0 - t) / 0.12).min(1.0));
    // A knife is held up before the eye, the fist turned in so that the
    // blade's side is seen.
    let lifted = mul(
        &shift([LIFT[0] * up, LIFT[1] * up, LIFT[2] * up]),
        &mul(&turn_y(LIFT_TURN[0] * up), &turn_z(LIFT_TURN[1] * up)),
    );
    // Left side, a hold, right side, a hold, and back to the middle.
    let side = || {
        let s = if t < 0.45 {
            span(0.1, 0.3)
        } else {
            1.0 - 2.0 * span(0.45, 0.62)
        };
        s * (1.0 - span(0.66, 0.84)) * up
    };
    let hand = |hand: M34| Looked {
        hand,
        in_hand: Mesh::IDENTITY,
        fold: 0.0,
    };
    match trick {
        Trick::Sides => {
            let side = side();
            hand(mul(
                &shift([-0.06 * up, 0.03 * up, 0.12 * up]),
                &mul(&turn_y(0.75 * side + 0.15 * up), &turn_z(-0.45 * side)),
            ))
        }
        // The fist turned to show one side of the blade and the other.
        Trick::Show => {
            let side = side();
            hand(mul(
                &lifted,
                &mul(&turn_y(0.9 * side), &turn_z(0.25 * side)),
            ))
        }
        // The forearm rolls the fist over to the back of the blade and
        // back, twice.
        Trick::Roll => {
            let roll = (span(0.1, 0.25) - span(0.3, 0.45) + span(0.5, 0.65) - span(0.7, 0.85)) * up;
            hand(mul(&lifted, &turn_z(-ROLL * roll)))
        }
        // The wrist tips the point down before the eye, holds it, and
        // brings it up again.
        Trick::Flick => {
            let over = (span(0.15, 0.32) - span(0.55, 0.72)) * up;
            hand(mul(&lifted, &turn_x(FLICK * over)))
        }
        Trick::Ring(n) => {
            // Let down in the fist to the ring at the handle's end, a
            // finger through it, and spun round it with the blade before
            // the eye; and taken up again by the end.
            let ring = crate::arms::RING;
            let a = f32::from(n) * TAU * span(0.15, 0.8);
            let k = up * (span(0.02, 0.14) - span(0.8, 0.86));
            let round = mul(
                &shift(ring),
                &mul(&turn_x(a), &shift([-ring[0], -ring[1], -ring[2]])),
            );
            Looked {
                hand: mul(&lifted, &turn_y(0.5 * k)),
                in_hand: mul(&shift(scale(ring, -k)), &round),
                fold: 0.0,
            }
        }
        Trick::Flip(n) => {
            let along = span(0.12, 0.8);
            let turns = f32::from(n) * along;
            // The wrist rolls the handles over with each half turn, and
            // the fist lets them out along its length while the blade
            // goes round, so that the blade passes the handles' end clear
            // of the wrist.
            let roll = 0.5 * sin(turns * TAU);
            let out = FLIP_OUT * ease((along * 6.0).min((1.0 - along) * 6.0).clamp(0.0, 1.0));
            Looked {
                hand: mul(&lifted, &turn_z(roll)),
                in_hand: shift([0.0, 0.0, out]),
                fold: turns * TAU,
            }
        }
    }
}

/// How far a knife is rolled over (`Trick::Roll`) and flicked down
/// (`Trick::Flick`), in radians.
const ROLL: f32 = 1.2;
const FLICK: f32 = 0.6;

/// How far the butterfly knife's handles go out of the fist while it is
/// flipped, in metres.
const FLIP_OUT: f32 = 0.06;

/// Where the knife's fist is held, right, down and ahead of the eye.
pub(crate) const BLADE_AT: (f32, f32, f32) = (0.15, -0.19, 0.38);
/// How far the fist is brought up and in when a knife is looked over,
/// and turned (about up, and about ahead).
const LIFT: V3 = [-0.07, 0.07, 0.0];
const LIFT_TURN: [f32; 2] = [-0.5, 0.3];

/// How a knife lies in the fist, from the frame its hand is held in
/// (`Hold::Blade`): its blade up and forward, leaning in towards the
/// middle of the view, and rolled so that its side is seen.
pub(crate) fn blade_in_hand() -> M34 {
    mul(
        &turn_z(BLADE_TILT[2]),
        &mul(&turn_x(-BLADE_TILT[0]), &turn_z(BLADE_TILT[1])),
    )
}
/// Up from ahead, rolled about its length, leaning to the left.
const BLADE_TILT: [f32; 3] = [0.95, -0.5, 0.3];

/// How weapon `wid` is held.
fn hold(wid: u8) -> Hold {
    match wid {
        weapons::KNIFE | weapons::AXE => Hold::Blade,
        weapons::BIKE => Hold::Bike,
        weapons::PISTOL | weapons::HEAVY_PISTOL | weapons::REVOLVER | weapons::SILENCED => {
            Hold::Short
        }
        _ => Hold::Long,
    }
}

/// How a hand holds, in the weapon's frame: where the wrist is, and for a
/// gun the way from it to the knuckles and the way the palm faces.
type Grip = (V3, Option<(V3, V3)>);

/// How the player's two hands hold weapon `wid` in the first person, the
/// other hand first and the trigger hand second (`Three::held`). A gun's
/// hands are put so that what they close round, the hole of the fist
/// (`models::FIST`), is its grip and its fore-end (`arms::grip`,
/// `arms::fore`), and so that it runs through the hole as a grip runs
/// across a palm (`models::GRIP_SLANT`).
/// A hand closed round what runs through `at` towards `top` (the way its
/// thumb is), its palm facing `palm` (square to `top`): the right hand
/// (the model mirrored) or the left. In the hand's frame what it holds
/// runs towards the thumb along (∓1, −GRIP_SLANT, 0); the way to the
/// knuckles follows from that and from the palm.
fn closed(at: V3, top: V3, palm: V3, right: bool) -> Grip {
    let g = unit(top, [0.0, 1.0, 0.0]);
    let z = unit(sub(palm, scale(g, dot(palm, g))), [-1.0, 0.0, 0.0]);
    let k = models::GRIP_SLANT;
    let across = cross(z, g);
    let across = if right { scale(across, -1.0) } else { across };
    let to_knuckles = unit(add(scale(g, k), across), [0.0, 0.0, 1.0]);
    let y = scale(to_knuckles, -1.0);
    let (fy, fz) = models::FIST;
    let wrist = sub(at, add(scale(y, fy), scale(z, fz)));
    (wrist, Some((to_knuckles, z)))
}

/// The middle of a grenade, in its own frame (`models::grenade`): what
/// the hand that holds it closes round.
pub(crate) const NADE_MIDDLE: V3 = [0.0, 0.036, 0.0];

/// The right hand closed round a grenade, upright in the fist, in the
/// grenade's frame.
pub(crate) fn round_nade() -> Grip {
    closed(NADE_MIDDLE, [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], true)
}

fn grips(wid: u8, make: u8) -> [Option<Grip>; 2] {
    let (grip_at, rake) = crate::arms::grip(wid);
    let raked = |v: V3| crate::math::turned(&turn_x(rake), v);
    let trigger = closed(grip_at, raked([0.0, 1.0, 0.0]), [-1.0, 0.0, 0.0], true);
    match hold(wid) {
        Hold::Long => [
            Some(closed(
                crate::arms::fore(wid),
                [0.0, 0.0, 1.0],
                [0.0, 1.0, 0.0],
                false,
            )),
            Some(trigger),
        ],
        Hold::Short => [None, Some(trigger)],
        // The knife's handle, in the knife's frame: along it, or for the
        // curved knife tilted up as its handle is (`arms::knife`). The
        // fist closes round it with the thumb towards the blade.
        Hold::Blade => {
            let along = if make == 3 {
                [
                    0.0,
                    sin(crate::arms::CURVED_HANDLE),
                    cos(crate::arms::CURVED_HANDLE),
                ]
            } else {
                [0.0, 0.0, 1.0]
            };
            [None, Some(closed([0.0; 3], along, [-1.0, 0.0, 0.0], true))]
        }
        // A bike's hands are on its grips (`Three::ridden`), and a skier's
        // on its poles (`Three::skied`).
        Hold::Bike | Hold::Skis => [None, None],
    }
}

/// How far before its grip the muzzle of weapon `wid` is.
fn muzzle(wid: u8) -> f32 {
    match wid {
        weapons::PISTOL => 0.18,
        weapons::HEAVY_PISTOL => 0.23,
        weapons::REVOLVER => 0.23,
        weapons::SILENCED => 0.37,
        weapons::SMG => 0.38,
        weapons::SNIPER => 0.92,
        weapons::AUTO_RIFLE => 0.68,
        weapons::LMG => 0.84,
        weapons::HUNTER => 0.84,
        weapons::LAUNCHER => 0.42,
        weapons::STAFF => 0.8,
        weapons::RAIL => 0.86,
        weapons::AXE => 0.5,
        _ => 0.64,
    }
}

/// How thick a line of light is, in metres, and how long the pieces
/// are that it is drawn in.
const LINE: f32 = 0.012;
const PIECE: f32 = 0.75;

/// The stretch of a tracer that is drawn, from its back to its front:
/// the front of the shot's way, six metres of it at most, and none of it
/// that is within [`NEAR_BY`] of the eye `eye`.
fn tracer(t: &Tracer, eye: V3) -> Option<(V3, V3)> {
    let d = sub(t.to, t.from);
    let len = libm::sqrtf(dot(d, d));
    if len < 0.3 {
        return None;
    }
    let along = [d[0] / len, d[1] / len, d[2] / len];
    // Only the front of a long line shows, as a streak flying: from
    // `shown` before its end to `kept` before its end.
    let mut shown = len.min(6.0);
    let mut kept = 0.0f32;
    // Where on it, counted back from its end, it is nearest the eye, and
    // how near. Within reach of the eye, the stretch about that place is
    // left out: what is left is the longer of the two ends.
    let back = dot(sub(t.to, eye), along).clamp(0.0, shown);
    let before = |back: f32| {
        [
            t.to[0] - along[0] * back,
            t.to[1] - along[1] * back,
            t.to[2] - along[2] * back,
        ]
    };
    let off = away(before(back), eye);
    if off < NEAR_BY {
        let half = libm::sqrtf(NEAR_BY * NEAR_BY - off * off);
        let (behind, ahead) = ((shown - back - half).max(0.0), (back - half).max(0.0));
        if ahead >= behind {
            shown = ahead;
        } else {
            kept = back + half;
        }
    }
    if shown - kept < 0.3 {
        return None;
    }
    Some((before(shown), before(kept)))
}

/// A thin cube from `a` to `b`.
fn bar(a: V3, b: V3) -> M34 {
    let d = sub(b, a);
    let len = libm::sqrtf(dot(d, d)).max(1e-6);
    let yaw = libm::atan2f(d[0], d[2]);
    let pitch = libm::asinf((d[1] / len).clamp(-1.0, 1.0));
    let mid = [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        (a[2] + b[2]) / 2.0,
    ];
    mul(
        &mul(&shift(mid), &mul(&turn_y(yaw), &turn_x(-pitch))),
        &sized([LINE, LINE, len]),
    )
}

/// Whether anything of a ball about `mid` of radius `r` is within the
/// view of `eye`: before it, and within the sides of its window.
fn in_view(eye: &Eye, mid: V3, r: f32) -> bool {
    let (right, up, ahead) = eye.axes();
    let d = sub(mid, eye.at);
    let z = dot(d, ahead);
    if z < -r {
        return false;
    }
    // The window's sides, a plane each through the eye: the ball is out
    // when it is wholly beyond one.
    let (sx, sy) = (eye.centre[0] / eye.focal, eye.centre[1] / eye.focal);
    let side =
        |along: f32, slope: f32| (along.abs() - slope * z) / libm::sqrtf(1.0 + slope * slope) <= r;
    side(dot(d, right), sx) && side(dot(d, up), sy)
}

/// Where the point `p` is seen in the window of `eye`, and how far
/// before the eye it is along the look, in metres.
fn seen(eye: &Eye, p: V3) -> ([f32; 2], f32) {
    let (right, up, ahead) = eye.axes();
    let d = sub(p, eye.at);
    let z = dot(d, ahead);
    let by = eye.focal / z.max(1e-3);
    (
        [
            eye.centre[0] + dot(d, right) * by,
            eye.centre[1] - dot(d, up) * by,
        ],
        z,
    )
}

/// What a cube costs the client to draw at most, in windows, when all of
/// it is seen within `reach` pixels of the places `a` and `b` in the
/// window: its twelve triangles are charged the box about themselves
/// each, which is within the box about the cube, and a pixel or two more
/// each way (SPEC-9.3.3).
fn boxed_cube(eye: &Eye, a: [f32; 2], b: [f32; 2], reach: f32) -> f32 {
    let (w, h) = (2.0 * eye.centre[0], 2.0 * eye.centre[1]);
    let side = |a: f32, b: f32, size: f32| {
        let lo = (a.min(b) - reach - 3.0).clamp(0.0, size);
        let hi = (a.max(b) + reach + 3.0).clamp(0.0, size);
        hi - lo
    };
    (12.0 * side(a[0], b[0], w) * side(a[1], b[1], h) + 64.0) / (w * h).max(1.0)
}

/// How near the eye, along the look, the reckoning of a small thing by
/// where it is seen holds; nearer, it is not drawn.
const BEFORE: f32 = 0.3;

/// How many pixels from where its middle is seen, at `p` in the window
/// and `z` before the eye, a thing within `r` metres of that middle is
/// seen at most: more the farther from the middle of the view, where a
/// step towards the eye moves it across the window too.
fn reach(eye: &Eye, p: [f32; 2], z: f32, r: f32) -> f32 {
    let (dx, dy) = (p[0] - eye.centre[0], p[1] - eye.centre[1]);
    let lean = libm::sqrtf(1.0 + (dx * dx + dy * dy) / (eye.focal * eye.focal));
    eye.focal * r / (z - r) * lean
}

/// What a piece of a line of light from `a` to `b` costs to draw at
/// most, in windows; nothing of it is drawn (`None`) when an end of it is
/// not well before the eye.
fn bar_cost(eye: &Eye, a: V3, b: V3) -> Option<f32> {
    let ((pa, za), (pb, zb)) = (seen(eye, a), seen(eye, b));
    let z = za.min(zb);
    if z - LINE < BEFORE {
        return None;
    }
    let far = reach(eye, pa, z, LINE).max(reach(eye, pb, z, LINE));
    Some(boxed_cube(eye, pa, pb, far))
}

/// What a cube `size` wide about `at` costs to draw at most, in windows;
/// it is not drawn (`None`) when it is not well before the eye.
fn cube_cost(eye: &Eye, at: V3, size: f32) -> Option<f32> {
    let (p, z) = seen(eye, at);
    // Half its diagonal: everything of it is within that of its middle.
    let r = size * 0.87;
    if z - r < BEFORE {
        return None;
    }
    Some(boxed_cube(eye, p, p, reach(eye, p, z, r)))
}

/// What a shot's hole is tinted by where it took, what its dust is
/// tinted by, and whether it struck sparks: chips of brick are red, of
/// wood pale, of painted metal bright.
fn struck(on: u8) -> (V3, V3, bool) {
    match on {
        look::BRICK | look::HOUSE_BRICK => ([1.1, 0.68, 0.52], [0.62, 0.42, 0.34], false),
        look::CRATE | look::WOOD | look::FLOOR | look::DOOR | look::BARRICADE | look::RACK => {
            ([1.3, 1.1, 0.8], [0.6, 0.52, 0.4], false)
        }
        look::CONTAINER_BLUE
        | look::CONTAINER_RED
        | look::CONTAINER_GREEN
        | look::METAL
        | look::ROOF
        | look::WELDED..=look::LAMP => ([1.35, 1.35, 1.4], [0.5, 0.48, 0.46], true),
        look::SANDSTONE => ([1.15, 1.0, 0.78], [0.74, 0.64, 0.48], false),
        look::LEAVES | look::HAY | look::JUNGLE | look::FIRS | look::PINES => {
            ([0.85, 0.8, 0.5], [0.5, 0.52, 0.32], false)
        }
        // Chips of granite, pale, and red boards.
        look::GRANITE => ([1.2, 1.1, 1.05], [0.7, 0.64, 0.6], false),
        look::FALU => ([1.2, 0.8, 0.7], [0.6, 0.4, 0.36], false),
        look::WATER => ([0.8, 0.9, 0.9], [0.7, 0.8, 0.82], false),
        look::SNOW | look::ICE => ([1.2, 1.22, 1.26], [0.86, 0.88, 0.92], false),
        look::CABLE | look::GONDOLA => ([1.35, 1.35, 1.4], [0.5, 0.48, 0.46], true),
        crate::client::GROUND => ([0.85, 0.82, 0.78], [0.36, 0.34, 0.31], false),
        _ => ([1.0, 0.98, 0.94], [0.56, 0.54, 0.51], false),
    }
}

/// How long the dust of a shot's hole is drawn, and its sparks, in ms.
const PUFF_MS: f32 = 420.0;
const SPARK_MS: f32 = 160.0;
/// How long the player's own spent case is seen, in seconds.
const CASE_S: f32 = 0.45;

/// The map being played, by name.
pub fn map_name(c: &Client) -> &'static str {
    maps::get(c.world.map).name
}

/// The weapon's name.
pub fn weapon_name(id: u8) -> &'static str {
    if id == nade::AS_WEAPON {
        "Spränggranat"
    } else if id == weapons::STORM {
        "Ringen"
    } else if id == weapons::BLAST {
        "Sprängdeg"
    } else if id == weapons::MINED {
        "Mina"
    } else if id == weapons::BURNT {
        "Eld"
    } else if id == weapons::BIKE {
        "Cykel"
    } else {
        weapons::get(id).name
    }
}

/// The name of weapon `id` on `map`: on the snow a bike is a pair of
/// skis (`weapons::SKIS`, Arena 30).
pub fn weapon_name_on(id: u8, map: &arena_rules::maps::Map) -> &'static str {
    let skis = map.theme == arena_rules::maps::SNOW_THEME || map.track.is_some_and(|t| t.skis);
    if id == weapons::BIKE && skis {
        "Skidor"
    } else {
        weapon_name(id)
    }
}

/// Whether figure `i` is a bot, for the score table.
pub fn is_bot(c: &Client, i: usize) -> bool {
    c.world.fig[i].has(flag::BOT)
}

#[cfg(test)]
pub(crate) mod tests {

    /// How many models of maps other than `map` are built.
    pub(crate) fn other_maps_built(three: &Three, map: usize) -> usize {
        jobs(map)
            .filter(|j| j.map().is_some_and(|k| k != map) && three.done(*j))
            // (A shape of a prop that a map has none of is no model of
            // its own: it counts as done.)
            .filter(|j| !matches!(*j, Job::Prop(k, s) if !props::uses(&MAPS[k], s)))
            // (And a map in its own dress is its floor alone.)
            .filter(|j| matches!(j, Job::Floor(_)) || !j.map().is_some_and(crate::skar::on))
            .count()
    }
    use super::*;

    /// The client refuses a mesh whose tint is not within 0 to 2 a
    /// channel or whose gloss is not within 0 to 1 (SPEC-D.5.4), and a
    /// refused mesh costs the page its frame. The fire of an explosion
    /// and the light of a blinding grenade are worked out brighter than
    /// that: what goes into the list is brought within.
    #[test]
    fn a_mesh_is_brought_within_what_the_client_takes() {
        let mut m = Mesh::new(Mesh::IDENTITY);
        m.tint = [2.2, -0.1, 1.0];
        m.gloss = 1.4;
        let w = within(&m);
        assert_eq!(w.tint, [2.0, 0.0, 1.0]);
        assert_eq!(w.gloss, 1.0);
        // What is within is as it was, the tint as light (ABI 1.5): a
        // colour as the eye sees it to the power 2.2.
        m.tint = [0.0, 1.0, 0.5];
        m.gloss = 0.55;
        let w = within(&m);
        assert_eq!(w.tint, [0.0, 1.0, libm::powf(0.5, 2.2)]);
        assert_eq!(w.gloss, 0.55);
    }

    /// What the client charges for the model placed by `m`, in windows,
    /// in a window of `scale` physical pixels to the page's one: as
    /// SPEC-9.3.3 and SPEC-D.7.1 say it, a step at a time and in `f64`.
    /// Each triangle is clipped against near and then far and keeps the
    /// order of its corners; the box about what is left is the columns
    /// from the floor of its least x to the ceiling of its greatest and
    /// one more, and the rows likewise, kept to the window.
    pub(crate) fn charged_by_the_client(model: &Model, m: &M34, eye: &Eye, scale: f64) -> f64 {
        let view = eye.view();
        let place = |m: &M34, p: [f64; 3]| {
            let r = |k: usize| {
                f64::from(m[4 * k]) * p[0]
                    + f64::from(m[4 * k + 1]) * p[1]
                    + f64::from(m[4 * k + 2]) * p[2]
                    + f64::from(m[4 * k + 3])
            };
            [r(0), r(1), r(2)]
        };
        let (cx, cy, focal) = (
            f64::from(eye.centre[0]),
            f64::from(eye.centre[1]),
            f64::from(eye.focal),
        );
        let (w, h) = ((2.0 * cx * scale).round(), (2.0 * cy * scale).round());
        let clip = |poly: Vec<[f64; 3]>, limit: f64, keep_over: bool| {
            let inside = |p: &[f64; 3]| {
                if keep_over {
                    p[2] >= limit
                } else {
                    p[2] <= limit
                }
            };
            let mut out = Vec::new();
            for k in 0..poly.len() {
                let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                if inside(&a) {
                    out.push(a);
                }
                if inside(&a) != inside(&b) {
                    let t = (limit - a[2]) / (b[2] - a[2]);
                    out.push([
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                    ]);
                }
            }
            out
        };
        let mut sum = 64.0f64;
        for t in model.indices.chunks_exact(3) {
            let corner = |i: u16| {
                let p = model.positions[usize::from(i)];
                let world = place(m, [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
                place(&view, world)
            };
            let poly = alloc::vec![corner(t[0]), corner(t[1]), corner(t[2])];
            let poly = clip(clip(poly, f64::from(NEAR), true), f64::from(FAR), false);
            if poly.is_empty() {
                continue;
            }
            let xs = poly.iter().map(|e| scale * (cx + focal * e[0] / e[2]));
            let ys = poly.iter().map(|e| scale * (cy - focal * e[1] / e[2]));
            let (x0, x1) = (
                xs.clone().fold(f64::MAX, f64::min).floor().clamp(0.0, w),
                (xs.fold(f64::MIN, f64::max).ceil() + 1.0).clamp(0.0, w),
            );
            let (y0, y1) = (
                ys.clone().fold(f64::MAX, f64::min).floor().clamp(0.0, h),
                (ys.fold(f64::MIN, f64::max).ceil() + 1.0).clamp(0.0, h),
            );
            sum += (x1 - x0) * (y1 - y0);
        }
        sum / (w * h)
    }

    /// Balls all about an eye, near and far, before it, beside it,
    /// behind it and about it: where each is, how big, and whether it is
    /// whole before the eye by half a metre.
    fn balls_about(eye: &Eye, n: usize) -> Vec<(V3, f32, bool)> {
        let ahead = eye.axes().2;
        let mut dice = 0x2545_F491u32;
        let mut next = || {
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            (dice >> 8) as f32 / (1u32 << 24) as f32
        };
        (0..n)
            .map(|_| {
                let s = 0.3 + 3.4 * next();
                let far = s * (0.6 + 7.0 * next() * next());
                let (turn, lift) = (next() * TAU, (next() - 0.5) * 1.6);
                let dir = [
                    libm::cosf(lift) * libm::sinf(turn),
                    libm::sinf(lift),
                    libm::cosf(lift) * libm::cosf(turn),
                ];
                let at = [
                    eye.at[0] + dir[0] * far,
                    eye.at[1] + dir[1] * far,
                    eye.at[2] + dir[2] * far,
                ];
                (at, s, dot(sub(at, eye.at), ahead) - s > 0.5)
            })
            .collect()
    }

    fn an_eye() -> Eye {
        Eye {
            at: [3.0, 1.6, -2.0],
            yaw: 0.7,
            pitch: -0.2,
            focal: 531.0,
            centre: [640.0, 400.0],
        }
    }

    /// The page counts what the client will charge for a ball before it
    /// draws it (granskning 0052, fynd U3): never less than the client
    /// counts, in a window of any scale, and not much more. Tried with
    /// balls all about the eye, also ones the eye is in and ones that the
    /// nearest the scene is drawn from cuts, which cost the most.
    #[test]
    fn the_page_counts_what_the_client_charges_for_a_ball() {
        let model = models::sphere();
        let shape = Shape::of(&model);
        let eye = an_eye();
        let (mut most, mut cut, mut over, mut beside) = (0.0f64, 0, 0.0f64, 0);
        for (at, s, whole) in balls_about(&eye, 500) {
            let m = puff(at, s);
            let counted = f64::from(shape.charge(&m, &eye));
            let mut least = f64::MAX;
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let charged = charged_by_the_client(&model, &m, &eye, scale);
                assert!(
                    counted >= charged,
                    "a ball of {s} at {at:?}, scale {scale}: counted {counted}, charged {charged}"
                );
                least = least.min(charged);
            }
            assert!(
                counted <= least * 1.15 + 0.03,
                "a ball of {s} at {at:?}: counted {counted}, charged {least}"
            );
            // One whose box in the window is nothing costs its mesh and
            // no more: such a cloud is not counted at all.
            let [across, upward] = spans(&eye, [at[0], at[1] + 0.12 * s, at[2]], s);
            if across == 0.0 || upward == 0.0 {
                assert!(
                    counted < f64::from(SEEN),
                    "a ball of {s} at {at:?}: {counted}"
                );
                beside += 1;
            }
            most = most.max(counted);
            over = over.max(counted - least);
            cut += usize::from(!whole && counted > 0.01);
        }
        // Some of them cost a good deal, many are cut, and many are not
        // in the window.
        assert!(
            most > 4.0 && cut > 100 && beside > 100,
            "{most} {cut} {over} {beside}"
        );
    }

    /// A ball that is whole before the eye costs what the box about it
    /// in the window says at most ([`whole`]), which is cheap to know:
    /// the puffs on the clouds and the explosions that are not near are
    /// reckoned by it.
    #[test]
    fn a_whole_ball_costs_what_it_covers_at_most() {
        let model = models::sphere();
        let shape = Shape::of(&model);
        let eye = an_eye();
        let (mut tried, mut nearest) = (0, f32::MAX);
        for (at, s, is_whole) in balls_about(&eye, 2_000) {
            if !is_whole {
                continue;
            }
            for size in [[s, s * 0.82, s], [s, s, s], [s * 0.7, s * 0.6, s * 0.7]] {
                let counted = shape.charge(&mul(&shift(at), &sized(size)), &eye);
                let reckoned = whole(&eye, at, s);
                assert!(
                    reckoned >= counted,
                    "a ball of {s} at {at:?}: reckoned {reckoned}, counted {counted}"
                );
                if counted > 0.05 {
                    nearest = nearest.min(reckoned / counted);
                }
            }
            tried += 1;
        }
        // And the reckoning is not far over for the ones that cost.
        assert!(tried > 300 && nearest < 1.6, "{tried} {nearest}");
    }

    /// A line of light is drawn as the front six metres of the shot's
    /// way, and none of it within reach of the eye, where the nearest the
    /// scene is drawn from would cut it and the client charge the window
    /// for every piece (granskning 0052, fynd V2). Lines all about an
    /// eye: what is drawn of each keeps off the eye, lies on the line,
    /// and is all of the front six metres when the line goes nowhere
    /// near.
    #[test]
    fn a_line_of_light_is_not_drawn_at_the_eye() {
        let eye = [3.0, 1.6, -2.0];
        let mut dice = 0x1234_5678u32;
        let mut next = || {
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            (dice >> 8) as f32 / (1u32 << 24) as f32
        };
        let (mut whole, mut cut, mut gone) = (0, 0, 0);
        for _ in 0..600 {
            // Through a place within two metres of the eye, any way.
            let by = [
                eye[0] + (next() - 0.5) * 4.0 * next(),
                eye[1] + (next() - 0.5) * 2.0 * next(),
                eye[2] + (next() - 0.5) * 4.0 * next(),
            ];
            let (turn, lift) = (next() * TAU, (next() - 0.5) * 1.2);
            let dir = [
                libm::cosf(lift) * libm::sinf(turn),
                libm::sinf(lift),
                libm::cosf(lift) * libm::cosf(turn),
            ];
            let (before, after) = (next() * 20.0, next() * 20.0);
            let t = Tracer {
                from: [
                    by[0] - dir[0] * before,
                    by[1] - dir[1] * before,
                    by[2] - dir[2] * before,
                ],
                to: [
                    by[0] + dir[0] * after,
                    by[1] + dir[1] * after,
                    by[2] + dir[2] * after,
                ],
                since: 0,
            };
            let len = before + after;
            let Some((a, b)) = tracer(&t, eye) else {
                gone += 1;
                continue;
            };
            let (mid, along) = (
                [
                    (a[0] + b[0]) / 2.0,
                    (a[1] + b[1]) / 2.0,
                    (a[2] + b[2]) / 2.0,
                ],
                sub(b, a),
            );
            let length = libm::sqrtf(dot(along, along));
            assert!(length >= 0.3 && length <= len.min(6.0) + 1e-3);
            // The bar that is drawn of it is that long and lies there.
            let m = bar(a, b);
            let drawn = [m[2], m[6], m[10]];
            assert!(away(drawn, along) < 1e-3 && away([m[3], m[7], m[11]], mid) < 1e-4);
            for k in 0..=20 {
                let part = k as f32 / 20.0 - 0.5;
                let p = [
                    mid[0] + along[0] * part,
                    mid[1] + along[1] * part,
                    mid[2] + along[2] * part,
                ];
                assert!(
                    away(p, eye) >= NEAR_BY - 1e-3,
                    "{t:?}: drawn {} from the eye",
                    away(p, eye)
                );
                // On the line, in its front six metres.
                let back = dot(sub(t.to, p), dir);
                assert!(back >= -1e-3 && back <= len.min(6.0) + 1e-3);
                let on = [
                    t.to[0] - dir[0] * back,
                    t.to[1] - dir[1] * back,
                    t.to[2] - dir[2] * back,
                ];
                assert!(away(on, p) < 1e-2, "{t:?}: {} off the line", away(on, p));
            }
            if (length - len.min(6.0)).abs() < 1e-3 {
                whole += 1;
            } else {
                cut += 1;
            }
        }
        assert!(whole > 100 && cut > 50, "{whole} {cut} {gone}");
    }

    /// What shots leave is reckoned by where it is seen: a piece of a
    /// line of light by the box about its two ends, a mark or a puff of
    /// blood by the box about its middle. Each is drawn only when the
    /// reckoning says what it costs, and then it costs that at most, as
    /// the page counts a cube triangle by triangle (which is never under
    /// what the client charges). Tried with pieces and cubes all about
    /// an eye, also through the scope.
    #[test]
    fn what_a_shot_leaves_costs_what_its_box_says_at_most() {
        let cube = Shape::of(&models::cube());
        let mut dice = 0x0BAD_5EEDu32;
        let mut next = || {
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            (dice >> 8) as f32 / (1u32 << 24) as f32
        };
        let (mut bars, mut cubes, mut not_drawn, mut closest) = (0, 0, 0, f32::MAX);
        for round in 0..3_000 {
            let mut eye = an_eye();
            if round % 4 == 0 {
                eye.focal *= 4.0;
            }
            let at = eye.at;
            let about = |far: f32, next: &mut dyn FnMut() -> f32| {
                let (turn, lift) = (next() * TAU, (next() - 0.5) * 2.0);
                let d = 0.1 + far * next() * next();
                let eye = Eye { at, ..an_eye() };
                [
                    eye.at[0] + libm::cosf(lift) * libm::sinf(turn) * d,
                    eye.at[1] + libm::sinf(lift) * d,
                    eye.at[2] + libm::cosf(lift) * libm::cosf(turn) * d,
                ]
            };
            // A piece of a line: two places at most a piece apart.
            let a = about(20.0, &mut next);
            let to = about(20.0, &mut next);
            let d = sub(to, a);
            let len = libm::sqrtf(dot(d, d)).max(1e-3);
            let part = (PIECE * (0.2 + 0.8 * next()) / len).min(1.0);
            let b = [a[0] + d[0] * part, a[1] + d[1] * part, a[2] + d[2] * part];
            match bar_cost(&eye, a, b) {
                Some(reckoned) => {
                    let counted = cube.charge(&bar(a, b), &eye);
                    assert!(
                        reckoned >= counted,
                        "a piece from {a:?} to {b:?}: reckoned {reckoned}, counted {counted}"
                    );
                    if counted > 0.001 {
                        closest = closest.min(reckoned / counted);
                    }
                    bars += 1;
                }
                None => not_drawn += 1,
            }
            // A mark or a puff of blood.
            let at = about(12.0, &mut next);
            let size = 0.07 + 0.26 * next();
            match cube_cost(&eye, at, size) {
                Some(reckoned) => {
                    let m = mul(&shift(at), &sized([size, size, size]));
                    let counted = cube.charge(&m, &eye);
                    assert!(
                        reckoned >= counted,
                        "a cube of {size} at {at:?}: reckoned {reckoned}, counted {counted}"
                    );
                    cubes += 1;
                }
                None => not_drawn += 1,
            }
        }
        assert!(
            bars > 800 && cubes > 800 && not_drawn > 800 && closest < 3.0,
            "{bars} {cubes} {not_drawn} {closest}"
        );
    }

    /// What the world is reckoned to cost at most ([`world`]) is what it
    /// was measured to cost through the client, or more: the dearest of
    /// 42 views, the fourteen dearest places and ways to look of each
    /// map, in each of 22 windows, level and without the scope. The
    /// numbers are the client's, in hundredths of its budget; when the
    /// maps or the client's way of counting change they are to be
    /// measured again (`docs/notes/arena-2.md` says how).
    #[test]
    fn the_world_costs_what_it_is_reckoned_to_at_most() {
        let measured: [(f32, f32, f32, f32); 22] = [
            (800.0, 600.0, 1.0, 56.53),
            (1024.0, 768.0, 1.0, 61.31),
            (1280.0, 720.0, 1.0, 64.42),
            (1280.0, 800.0, 1.0, 65.54),
            (1366.0, 768.0, 1.0, 66.65),
            (1600.0, 900.0, 1.0, 55.00),
            (1920.0, 1080.0, 1.0, 45.81),
            (2560.0, 1440.0, 1.0, 36.64),
            (3440.0, 1440.0, 1.0, 36.35),
            (1920.0, 540.0, 1.0, 74.02),
            (2048.0, 512.0, 1.0, 76.33),
            (1600.0, 600.0, 1.0, 68.84),
            (2560.0, 720.0, 1.0, 54.58),
            (800.0, 1000.0, 1.0, 63.22),
            (960.0, 1080.0, 1.0, 67.50),
            (640.0, 400.0, 2.0, 69.54),
            (960.0, 540.0, 2.0, 47.83),
            (1280.0, 720.0, 2.0, 37.78),
            (960.0, 270.0, 2.0, 78.02),
            (1024.0, 640.0, 1.25, 66.32),
            (1280.0, 720.0, 1.5, 46.66),
            (854.0, 480.0, 1.5, 66.11),
        ];
        let mut tightest = f32::MAX;
        for (w, h, scale, part) in measured {
            let eye = Eye {
                centre: [w / 2.0, h / 2.0],
                focal: h / 2.0 / 0.7536,
                ..an_eye()
            };
            let cost = part / 100.0 * budget(w * h * scale * scale);
            // Without what the reckoning adds for the look raised or
            // lowered, which these were not.
            let reckoned = world(&eye, scale) / 1.045;
            assert!(
                reckoned >= cost,
                "{w} x {h} at {scale}: reckoned {reckoned}, measured {cost}"
            );
            tightest = tightest.min(reckoned / cost);
            // And through the scope, a fifth more.
            let scoped = Eye {
                focal: eye.focal * 4.0,
                ..eye
            };
            assert!((world(&scoped, scale) / world(&eye, scale) - 1.22).abs() < 1e-3);
        }
        assert!(tightest < 1.03, "{tightest}");
    }

    /// The shares follow the window: about fourteen windows in 1280 x 800
    /// as they were when they were fixed numbers, twice that in a window
    /// of twice the pixels, where the world takes less of the frame, and
    /// few in a window that is wide and low, at two pixels to the page's
    /// one in a small window, and through the scope.
    #[test]
    fn the_shares_follow_the_window() {
        let at = |w: f32, h: f32, scale: f32, zoom: f32| {
            let eye = Eye {
                centre: [w / 2.0, h / 2.0],
                focal: h / 2.0 / 0.7536 * zoom,
                ..an_eye()
            };
            let all = Shares::of(&eye, scale);
            let sum = all.smoke + all.puffs + all.blasts + all.sparks;
            assert!((3.0..=36.0).contains(&sum), "{w} x {h}: {sum}");
            assert!(all.smoke > all.blasts && all.blasts > all.sparks && all.sparks > all.puffs);
            sum
        };
        let usual = at(1280.0, 800.0, 1.0, 1.0);
        // Two windows fewer than before ABI 1.5: the picture in linear
        // light costs two units a pixel (SPEC-9.3.3).
        assert!((12.0..13.2).contains(&usual), "{usual}");
        let big = at(1920.0, 1080.0, 1.0, 1.0);
        assert!((25.0..28.0).contains(&big), "{big}");
        assert!(at(2560.0, 1440.0, 1.0, 1.0) > big);
        let low = at(2048.0, 512.0, 1.0, 1.0);
        assert!((3.0..8.0).contains(&low), "{low}");
        let dense = at(640.0, 400.0, 2.0, 1.0);
        assert!(dense < usual && dense > 5.0, "{dense}");
        let scoped = at(1280.0, 800.0, 1.0, 4.0);
        assert!((3.0..5.0).contains(&scoped), "{scoped}");
        // The same picture at twice the pixels each way has more room,
        // not less.
        assert!(at(1280.0, 800.0, 2.0, 1.0) > usual);
    }

    /// The owner: the hands held the weapon the wrong way, the fingers
    /// round nothing beside the grip. Each gun's trigger hand closes round
    /// its grip, and a long gun's other hand round its fore-end: the hole
    /// of the fist lies where `arms` says, whichever way the hand is
    /// turned and whether the model is mirrored for the right hand.
    #[test]
    fn the_hands_close_round_the_grip_and_the_fore_end() {
        let hole = [0.0, models::FIST.0, models::FIST.1];
        // (The guns: a blade is held as the knife, Arena 25.)
        for wid in (1..weapons::WEAPONS.len() as u8).filter(|&w| !weapons::melee(w)) {
            let [other, trigger] = grips(wid, 0);
            let held = |g: Grip, mirrored: bool| -> V3 {
                let (wrist, how) = g;
                let (to_knuckles, palm) = how.expect("a gun's hand closes");
                let hand = crate::math::limb(wrist, unit(to_knuckles, [0.0, -1.0, 0.0]), palm);
                let hand = if mirrored {
                    mul(&hand, &crate::math::sized([-1.0, 1.0, 1.0]))
                } else {
                    hand
                };
                at(&hand, hole)
            };
            let near = |a: V3, b: V3| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
            let g = held(trigger.expect("a trigger hand"), true);
            assert!(near(g, crate::arms::grip(wid).0), "{wid}: {g:?}");
            match (hold(wid), other) {
                (Hold::Long, Some(o)) => {
                    let f = held(o, false);
                    assert!(near(f, crate::arms::fore(wid)), "{wid}: {f:?}");
                }
                (Hold::Short, None) => {}
                (h, o) => panic!("{wid}: {h:?} {o:?}"),
            }
        }
    }

    /// The owner: the knife and its looks were silly, the hand open
    /// beside the knife. The hand closes round every knife's handle, the
    /// hole of its fist on the handle's middle, the handle running through
    /// it as a grip runs across a palm, the thumb's end towards the blade;
    /// and only one hand holds it. A grenade is held in the fist too.
    #[test]
    fn the_hand_closes_round_the_knife_s_handle() {
        let hole = [0.0, models::FIST.0, models::FIST.1];
        let thumbward = [-1.0, -models::GRIP_SLANT, 0.0];
        for make in 0..weapons::blade::KINDS as u8 {
            let [other, trigger] = grips(weapons::KNIFE, make);
            assert!(other.is_none(), "{make}");
            let (wrist, how) = trigger.expect("a hand round the handle");
            let (to_knuckles, palm) = how.expect("closed");
            let hand = mul(
                &crate::math::limb(wrist, unit(to_knuckles, [0.0, -1.0, 0.0]), palm),
                &sized([-1.0, 1.0, 1.0]),
            );
            let middle = at(&hand, hole);
            assert!(middle.iter().all(|v| v.abs() < 1e-4), "{make}: {middle:?}");
            let along = unit(
                sub(at(&hand, add(hole, scale(thumbward, 0.05))), middle),
                [0.0; 3],
            );
            let handle = if make == 3 {
                let a = crate::arms::CURVED_HANDLE;
                [0.0, libm::sinf(a), libm::cosf(a)]
            } else {
                [0.0, 0.0, 1.0]
            };
            assert!(dot(along, handle) > 0.9999, "{make}: {along:?}");
        }
        // And a grenade in the hand: the fist round its middle.
        let (wrist, how) = round_nade();
        let (to_knuckles, palm) = how.expect("closed");
        let hand = mul(
            &crate::math::limb(wrist, unit(to_knuckles, [0.0, -1.0, 0.0]), palm),
            &sized([-1.0, 1.0, 1.0]),
        );
        let middle = at(&hand, hole);
        assert!(
            (0..3).all(|i| (middle[i] - NADE_MIDDLE[i]).abs() < 1e-4),
            "{middle:?}"
        );
    }

    /// The owner: the hands looked painted by a child. A grip lies across
    /// a palm slanted, from the heel of the hand to the root of the first
    /// finger (`models::GRIP_SLANT`): each hand is turned so that the line
    /// that runs slanted through its fist is the line of its grip or its
    /// fore-end, the thumb's end of it towards the top of the grip and
    /// the front of the fore-end.
    #[test]
    fn a_grip_runs_across_the_palm_as_in_a_hand() {
        let hole = [0.0, models::FIST.0, models::FIST.1];
        let thumbward = [-1.0, -models::GRIP_SLANT, 0.0];
        let along = |g: Grip, mirrored: bool| -> V3 {
            let (wrist, how) = g;
            let (to_knuckles, palm) = how.expect("a gun's hand closes");
            let hand = crate::math::limb(wrist, unit(to_knuckles, [0.0, -1.0, 0.0]), palm);
            let hand = if mirrored {
                mul(&hand, &sized([-1.0, 1.0, 1.0]))
            } else {
                hand
            };
            unit(
                sub(
                    at(&hand, add(hole, scale(thumbward, 0.05))),
                    at(&hand, hole),
                ),
                [0.0; 3],
            )
        };
        // (The guns: a blade is held as the knife, Arena 25.)
        for wid in (1..weapons::WEAPONS.len() as u8).filter(|&w| !weapons::melee(w)) {
            let [other, trigger] = grips(wid, 0);
            let rake = crate::arms::grip(wid).1;
            let up = crate::math::turned(&turn_x(rake), [0.0, 1.0, 0.0]);
            let a = along(trigger.expect("a trigger hand"), true);
            assert!(dot(a, up) > 0.9999, "{wid}: {a:?}");
            if let Some(o) = other {
                let f = along(o, false);
                assert!(dot(f, [0.0, 0.0, 1.0]) > 0.9999, "{wid}: {f:?}");
            }
        }
    }

    /// The fingers that close round a grip lie on it: from the middle
    /// joint to the tip, none sinks into a grip as deep as a pistol's
    /// more than a little, nor stands off it, at any finger's place along
    /// the slanted grip; the first finger too when it goes round a
    /// fore-end (`models::ROUND_FIRST`).
    #[test]
    fn the_fingers_lie_round_the_grip() {
        let (yc, zc) = models::FIST;
        let (a, b) = (0.025f32, 0.016f32);
        let mut fingers: Vec<models::Finger> = models::FINGERS[1..].to_vec();
        fingers.push(models::Finger {
            bends: models::ROUND_FIRST,
            ..models::FINGERS[0]
        });
        for f in &fingers {
            let j = f.joints();
            let half = |p: V3, q: V3| scale(add(p, q), 0.5);
            for p in [j[1], half(j[1], j[2]), j[2], half(j[2], j[3]), j[3]] {
                let (dy, dz) = (p[1] - (yc + models::GRIP_SLANT * p[0]), p[2] - zc);
                let rho = libm::sqrtf((dy / a) * (dy / a) + (dz / b) * (dz / b));
                let ang = libm::atan2f(dz / b, dy / a);
                let (ca, sb) = (a * cos(ang), b * sin(ang));
                let local = libm::sqrtf(ca * ca + sb * sb);
                let gap = (rho - 1.0) * local - f.r;
                assert!((-0.004..0.009).contains(&gap), "{}: {p:?} {gap}", f.x);
            }
        }
    }

    #[test]
    fn the_nearest_comes_first() {
        let mut all = [5.0f32, -1.0, 3.5, 3.5, 0.0, 9.0];
        nearest_first(&mut all, |x| *x);
        assert_eq!(all, [-1.0, 0.0, 3.5, 3.5, 5.0, 9.0]);
        let mut none: [f32; 0] = [];
        nearest_first(&mut none, |x| *x);
    }
}

#[cfg(test)]
#[path = "review_0075.rs"]
mod review_0075;

#[cfg(test)]
#[path = "review_0079.rs"]
mod review_0079;
