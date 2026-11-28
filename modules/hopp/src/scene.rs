//! What the world looks like: the sea and the sky behind everything, the
//! islands, and what stands and grows on them.
//!
//! Everything here is drawn from tables and from [`hash`], never from a
//! state of its own: where the waves, the clouds, the flowers and the
//! grass are is a function of the place and of the game's clock, so a
//! frame can be drawn again and come out the same (SPEC-2.1.5), and a
//! game at rest has a picture at rest (SPEC-6.2.2).
//!
//! How much is drawn is the pen's level, 1 to 5 ([`Pen::q`]). What is
//! plentiful and small (tiles, flowers, grass, glitter) stops when the
//! pen is out of room ([`Pen::room`]).

use crate::gfx::{
    between, fog, glass, lit, mix, solid, Pen, Rgb, BACK, BOTTOM, FRONT, HAZE, LEFT, RIGHT, RING16,
    RING8, SHADE, TOP,
};
use crate::view::{hash, swing, wave, Aabb, TILT_COS, TILT_SIN, V3};
use crate::world::{Kind, Slab, World, COINS, FALL_Y, SLABS};
use vy_sdk::math::{floor, round};
use vy_sdk::prelude::*;

/// The height of the sea and of the clouds over it, far under the
/// islands: the figure is put back long before it has fallen that far.
pub const SEA_Y: f32 = -26.0;
/// See [`SEA_Y`].
pub const CLOUD_Y: f32 = -15.0;
/// The sea's colour under the eye; further off it goes over into the air.
const SEA: Rgb = (0x2E, 0x8A, 0xD4);
const SEA_FAR: Rgb = (0x86, 0xC6, 0xF0);
/// How far off the sea has taken the air's colour, and where it ends.
const SEA_HAZE_AT: f32 = 240.0;
const SEA_END: f32 = 700.0;
/// The waves' crests are this far apart.
const WAVE: f32 = 3.0;
const SKY_HIGH: Rgb = (0x74, 0xC4, 0xFF);
const SKY_LOW: Rgb = (0xDD, 0xF2, 0xFF);
const SUN: Rgb = (0xFF, 0xF1, 0xB8);
const CLOUD: Rgb = (0xFF, 0xFF, 0xFF);
const CLOUD_SHADE: Rgb = (0xD0, 0xE4, 0xF6);
const GLINT: Rgb = (0xF4, 0xFB, 0xFF);
/// The air over what lies at the height of the low islands.
const LOW_AIR: f32 = 0.42;
/// Islands with their top below this are the low ones: under where a
/// figure that fell is put back, so the figure is never under them.
const LOW: f32 = FALL_Y;

const SHADOW: Color = Color::rgba(0x10, 0x16, 0x30, 0x48);
const SHADE_SOFT: Color = Color::rgba(0x10, 0x16, 0x30, 0x30);
const POLE: Rgb = (0x3A, 0x3D, 0x66);
const FLAG_ON: Rgb = (0xFF, 0x6F, 0xA3);
const FLAG_OFF: Rgb = (0xF4, 0xF6, 0xFF);
const BARK: Rgb = (0x8E, 0x5E, 0x48);
const LEAF_DARK: Rgb = (0x2A, 0x90, 0x6C);
const LEAF_LIGHT: Rgb = (0x58, 0xC8, 0x92);
const BLOOM_DARK: Rgb = (0xF0, 0x78, 0xA8);
const BLOOM_LIGHT: Rgb = (0xFF, 0xB8, 0xD2);
const PETALS: [Rgb; 4] = [
    (0xFF, 0xFF, 0xFF),
    (0xFF, 0xE0, 0x66),
    (0xFF, 0x9E, 0xC2),
    (0xFF, 0xFF, 0xFF),
];
const BLADES: [Rgb; 2] = [(0x4C, 0xB8, 0x8C), (0x9C, 0xE8, 0xC4)];
const STEEL: Rgb = (0x5A, 0x5F, 0x80);
const FLAME: Rgb = (0xFF, 0x9A, 0x3C);
const FLAME_CORE: Rgb = (0xFF, 0xE9, 0x9C);

/// The colours of an island: the edge of its top, the top, the darker
/// squares on it, the lip over its sides, the sides, the rock under it.
pub struct Earth {
    edge: Rgb,
    /// The top; a test looks for it.
    pub top: Rgb,
    tile: Rgb,
    lip: Rgb,
    wall: Rgb,
    rock: Rgb,
}

/// The colours of the islands of earth.
pub const GRASS: Earth = Earth {
    edge: (0x8E, 0xE2, 0xBE),
    top: (0x6E, 0xD3, 0xA8),
    tile: (0x60, 0xC6, 0x9A),
    lip: (0x3C, 0xA7, 0x7E),
    wall: (0x6C, 0x70, 0xB2),
    rock: (0x5E, 0x60, 0x96),
};
const CRYSTAL: Earth = Earth {
    edge: (0xFF, 0xD7, 0x5E),
    top: (0xC9, 0xB8, 0xFF),
    tile: (0xB6, 0xA2, 0xF5),
    lip: (0xF0, 0xB4, 0x2A),
    wall: (0x83, 0x6D, 0xDA),
    rock: (0x6A, 0x58, 0xB6),
};
const MOVER_EDGE: Rgb = (0xFF, 0xD2, 0x94);
const MOVER_TOP: Rgb = (0xFF, 0xB4, 0x54);
const MOVER_MARK: Rgb = (0xFF, 0xF0, 0xD0);
const MOVER_RIM: Rgb = (0xE8, 0x8C, 0x36);
const SPRING_TOP: Rgb = (0xFF, 0x6F, 0xA3);
const SPRING_RING: Rgb = (0xFF, 0xE3, 0xEC);
const SPRING_BASE: Rgb = (0xB8, 0x44, 0x6F);
const SPRING_COIL: Rgb = (0xF4, 0xF6, 0xFF);

/// How tall the lip of grass over an island's sides is.
const LIP: f32 = 0.16;
/// How far in from the edge the top's own colour begins.
const EDGE: f32 = 0.14;

/// An island that is only there to be seen.
pub struct Isle {
    /// Its middle across.
    pub x: f32,
    /// The height of its top.
    pub top: f32,
    /// Its middle away.
    pub z: f32,
    /// Its size across.
    pub w: f32,
    /// Its size away.
    pub d: f32,
}

const fn isle_at(x: f32, top: f32, z: f32, w: f32, d: f32) -> Isle {
    Isle { x, top, z, w, d }
}

/// How thick an island that is only seen is.
const ISLE_THICK: f32 = 0.6;
/// The first [`NEAR_ISLES`] are beside the way, where no jump lands on
/// them (a test measures it); the rest lie far below it.
pub const NEAR_ISLES: usize = 12;
/// The islands that are only there to be seen.
pub const ISLES: [Isle; 24] = [
    isle_at(-10.0, -1.2, 6.0, 2.6, 2.6),
    isle_at(10.5, 0.4, 3.5, 2.2, 3.0),
    isle_at(-10.5, 0.6, 15.0, 3.0, 2.4),
    isle_at(14.1, 2.4, 20.0, 2.8, 2.8),
    isle_at(-11.0, 3.8, 33.0, 3.2, 2.6),
    isle_at(12.5, 4.4, 30.0, 2.0, 2.0),
    isle_at(-5.6, 5.2, 41.0, 2.6, 2.6),
    isle_at(12.5, 7.4, 44.0, 3.0, 3.0),
    isle_at(-9.0, 7.0, 52.0, 3.4, 3.0),
    isle_at(3.0, 8.4, 58.0, 4.0, 3.0),
    isle_at(16.0, -2.0, 12.0, 2.0, 2.0),
    isle_at(-14.0, 1.5, 24.0, 2.4, 2.4),
    isle_at(-13.0, -10.0, 10.0, 6.0, 5.0),
    isle_at(9.0, -11.5, 16.0, 7.0, 6.0),
    isle_at(-4.0, -12.5, 30.0, 8.0, 6.0),
    isle_at(17.0, -10.5, 34.0, 6.0, 6.0),
    isle_at(-19.0, -11.0, 40.0, 7.0, 7.0),
    isle_at(6.0, -13.0, 50.0, 9.0, 7.0),
    isle_at(-9.0, -10.5, 58.0, 6.0, 5.0),
    isle_at(20.0, -12.0, 60.0, 8.0, 6.0),
    isle_at(-22.0, -12.5, 70.0, 8.0, 8.0),
    isle_at(3.0, -11.0, 74.0, 7.0, 6.0),
    isle_at(14.0, -13.0, 84.0, 9.0, 8.0),
    isle_at(-10.0, -12.0, 88.0, 8.0, 6.0),
];

/// A tree: where it stands, how big it is, whether it is in bloom, the
/// lowest level it is drawn at, and the island of [`ISLES`] it stands on
/// when it is not on the way.
pub struct Tree {
    /// Its foot.
    pub at: V3,
    /// Its size; one is about as tall as the figure and a half.
    pub size: f32,
    bloom: bool,
    /// The lowest level it is drawn at.
    pub from: u8,
    isle: u8,
}

const fn tree_at(at: V3, size: f32, bloom: bool, from: u8, isle: u8) -> Tree {
    Tree {
        at,
        size,
        bloom,
        from,
        isle,
    }
}

/// The trees on the way are things of their own in the order of drawing,
/// for the figure runs around them (and through them: they are not in
/// the rules). They stand at the far corners, where the figure is seldom
/// behind them.
pub const WAY_TREES: usize = 9;
const ON_THE_WAY: u8 = u8::MAX;
/// The trees: on the islands of the way (from level 2), on those beside
/// it (3) and on those far below (4). A tree that is not on the way is
/// drawn with its island; of two on one island the far one stands first.
pub const TREES: [Tree; 28] = [
    tree_at([2.4, 0.0, 2.4], 1.15, false, 2, ON_THE_WAY),
    tree_at([-2.5, 0.0, 0.6], 0.9, false, 2, ON_THE_WAY),
    tree_at([2.5, 0.0, -1.0], 0.75, true, 2, ON_THE_WAY),
    tree_at([2.0, 1.4, 21.9], 1.0, false, 2, ON_THE_WAY),
    tree_at([-2.05, 1.4, 19.4], 0.7, true, 2, ON_THE_WAY),
    tree_at([0.4, 3.5, 31.75], 0.85, false, 2, ON_THE_WAY),
    tree_at([4.6, 6.6, 35.4], 0.7, false, 2, ON_THE_WAY),
    tree_at([1.6, 6.6, 48.7], 1.1, true, 2, ON_THE_WAY),
    tree_at([5.6, 6.6, 48.7], 1.1, true, 2, ON_THE_WAY),
    tree_at([-10.0, -1.2, 6.3], 1.0, false, 3, 0),
    tree_at([-10.9, 0.6, 15.3], 1.2, true, 3, 2),
    tree_at([14.4, 2.4, 20.4], 1.1, false, 3, 3),
    tree_at([-11.3, 3.8, 33.2], 1.0, false, 3, 4),
    tree_at([12.7, 7.4, 44.3], 1.2, true, 3, 7),
    tree_at([-9.2, 7.0, 52.3], 1.3, false, 3, 8),
    tree_at([4.2, 8.4, 58.4], 0.8, true, 3, 9),
    tree_at([2.4, 8.4, 58.2], 1.2, false, 3, 9),
    tree_at([-14.0, 1.5, 24.2], 0.9, false, 3, 11),
    tree_at([-14.0, -10.0, 10.5], 2.0, false, 4, 12),
    tree_at([10.0, -11.5, 17.0], 2.2, false, 4, 13),
    tree_at([7.5, -11.5, 15.0], 1.6, true, 4, 13),
    tree_at([-5.0, -12.5, 31.0], 2.4, false, 4, 14),
    tree_at([18.0, -10.5, 35.0], 2.0, true, 4, 15),
    tree_at([-20.0, -11.0, 41.0], 2.2, false, 4, 16),
    tree_at([7.0, -13.0, 51.0], 2.5, false, 4, 17),
    tree_at([4.0, -13.0, 49.0], 1.8, true, 4, 17),
    tree_at([21.0, -12.0, 61.0], 2.2, false, 4, 19),
    tree_at([3.5, -11.0, 74.5], 2.4, false, 4, 21),
];

/// What the islands of the way need to know of the game.
pub struct Stage<'a> {
    /// The game.
    pub world: &'a World,
    /// The platform the figure's shadow falls on and how far down it is.
    pub under: Option<(usize, f32)>,
    /// How far out the spring is, 0 to 1, after it has thrown.
    pub pop: f32,
}

/// How far the rock under an island of this size hangs.
pub fn keel_depth(w: f32, d: f32) -> f32 {
    0.55 + 0.7 * w.min(d)
}

/// The box of platform `i` with everything that hangs under it.
pub fn slab_box(i: usize, b: &Aabb) -> Aabb {
    let s = &SLABS[i];
    let under = match s.kind {
        Kind::Ground | Kind::Goal => keel_depth(s.w, s.d),
        Kind::Mover => 1.25,
        Kind::Spring => 0.0,
    };
    Aabb {
        min: [b.min[0], b.min[1] - under, b.min[2]],
        max: b.max,
    }
}

/// The slab of island `n` of [`ISLES`], without its rock.
fn isle_slab(n: usize) -> Aabb {
    let i = &ISLES[n];
    Aabb {
        min: [i.x - i.w / 2.0, i.top - ISLE_THICK, i.z - i.d / 2.0],
        max: [i.x + i.w / 2.0, i.top, i.z + i.d / 2.0],
    }
}

/// The box of island `n` of [`ISLES`], with its rock and its trees.
pub fn isle_box(n: usize) -> Aabb {
    let mut b = isle_slab(n);
    b.min[1] -= keel_depth(ISLES[n].w, ISLES[n].d);
    for t in &TREES[WAY_TREES..] {
        if usize::from(t.isle) == n {
            b.max[1] = b.max[1].max(t.at[1] + 1.55 * t.size);
        }
    }
    b
}

/// The box of tree `n`.
pub fn tree_box(n: usize) -> Aabb {
    let t = &TREES[n];
    let r = 0.54 * t.size;
    Aabb {
        min: [t.at[0] - r, t.at[1], t.at[2] - r],
        max: [t.at[0] + r, t.at[1] + 1.55 * t.size, t.at[2] + r],
    }
}

/// Where the flag of platform `i` stands.
pub fn flag_foot(i: usize) -> V3 {
    let s = &SLABS[i];
    [s.x - s.w / 2.0 + 0.5, s.top, s.z + s.d / 2.0 - 0.5]
}

/// The box of the flag of platform `i`.
pub fn flag_box(i: usize) -> Aabb {
    let [x, y, z] = flag_foot(i);
    Aabb {
        min: [x - 0.06, y, z - 0.06],
        max: [x + 0.64, y + 1.3, z + 0.06],
    }
}

/// How far ahead of the eye the bottom of the window sees a level
/// `high` below the eye.
fn nearest(pen: &Pen, high: f32) -> f32 {
    let s = (pen.cam.centre.1 - pen.size.1) / pen.cam.focal;
    high * (TILT_COS + s * TILT_SIN) / (TILT_SIN - s * TILT_COS)
}

/// A number of the square (`i`, `j`) of a grid that looks drawn by
/// chance; `salt` tells the grids apart.
fn grid(i: i32, j: i32, salt: u32) -> u32 {
    hash((i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA6B) ^ salt)
}

/// Eight bits of `n` as a number from 0 up to 1.
fn part(n: u32, shift: u32) -> f32 {
    (n >> shift & 0xFF) as f32 / 256.0
}

/// Everything behind the islands: the sky where the window is tall
/// enough to see it, the sea, its glitter and the clouds over it.
pub fn backdrop(pen: &mut Pen, clock_ms: i32) -> Result<(), VyError> {
    let (w, h) = pen.size;
    // The horizon is where the line of sight is level; the eye looks
    // down, so in a wide window it lies above the top.
    let horizon = pen.cam.centre.1 - pen.cam.focal * (TILT_SIN / TILT_COS);
    let top = pen.snap(horizon.clamp(0.0, h));
    if top > 0.0 {
        let n = 2 + 2 * i32::from(pen.q);
        for i in 0..n {
            let (a, b) = (top * i as f32 / n as f32, top * (i + 1) as f32 / n as f32);
            let c = mix(SKY_HIGH, SKY_LOW, i as f32 / (n - 1) as f32);
            pen.rect(0.0, a, w, b - a, solid(c))?;
        }
        let r = 0.07 * w.min(h);
        let at = (w * 0.74, top - r * 1.9);
        if pen.q >= 3 {
            pen.round(at, r * 1.5, r * 1.5, &RING16, glass(SUN, 0x50))?;
            pen.round(at, r, r, &RING16, solid(SUN))?;
        } else {
            pen.round(at, r, r, &RING8, solid(SUN))?;
        }
    }
    sea(pen, clock_ms, top)?;
    if pen.q >= 3 {
        glints(pen, clock_ms)?;
    }
    if pen.q >= 2 {
        clouds(pen, clock_ms)?;
    }
    Ok(())
}

/// The sea: bands across the window, each the water between two crests
/// that lie still in the world, so they come towards the eye as it moves
/// on. Far off, where the crests would be closer than a band may be thin,
/// every second, fourth, eighth is used instead.
fn sea(pen: &mut Pen, clock_ms: i32, top: f32) -> Result<(), VyError> {
    let (w, h) = pen.size;
    let cam = pen.cam;
    // The thinnest a band may be: in a window higher than 800 as much
    // more, so a tall window has no more bands than that one.
    let least =
        [40.0, 20.0, 10.0, 6.0, 3.0][usize::from(pen.q.clamp(1, 5) - 1)] * (h / 800.0).max(1.0);
    let high = cam.eye[1] - SEA_Y;
    // The row of the window a place on the sea `dz` ahead of the eye is on.
    let row = |dz: f32| {
        let (ey, ez) = (
            dz * TILT_SIN - high * TILT_COS,
            dz * TILT_COS + high * TILT_SIN,
        );
        cam.centre.1 - cam.focal * ey / ez
    };
    let mut k = floor((cam.eye[2] + nearest(pen, high)) / WAVE) as i32;
    let mut step = 1i32;
    let mut below = h;
    loop {
        let next = (k.div_euclid(step) + 1) * step;
        let dz = next as f32 * WAVE - cam.eye[2];
        let y = if dz >= SEA_END {
            top
        } else {
            pen.snap(row(dz)).clamp(top, below)
        };
        if below - y < least && y > top && step < 1 << 12 {
            step *= 2;
            continue;
        }
        let mid = (k + next) as f32 * 0.5 * WAVE - cam.eye[2];
        let t = (mid / SEA_HAZE_AT).clamp(0.0, 1.0);
        let lane = next.div_euclid(step);
        let light = if lane & 1 == 0 { 1.0 } else { 0.93 }
            + 0.035 * swing(clock_ms.wrapping_add(lane.wrapping_mul(613)), 4200);
        let c = mix(lit(SEA, light), HAZE, t * (2.0 - t));
        pen.rect(0.0, y, w, below - y, solid(c))?;
        below = y;
        k = next;
        if y <= top {
            return Ok(());
        }
    }
}

/// Glitter on the sea: in each square of a grid that lies still on the
/// water, at most one streak of light that comes and goes.
fn glints(pen: &mut Pen, clock_ms: i32) -> Result<(), VyError> {
    let (cell, reach, share) = match pen.q {
        3 => (6.0, 70.0, 0.45),
        4 => (4.5, 110.0, 0.45),
        _ => (3.6, 140.0, 0.6),
    };
    let cam = pen.cam;
    let high = cam.eye[1] - SEA_Y;
    let first = floor((cam.eye[2] + nearest(pen, high)) / cell) as i32;
    let last = floor((cam.eye[2] + reach) / cell) as i32;
    for j in first..=last {
        let dz = (j as f32 + 0.5) * cell - cam.eye[2];
        let ez = dz * TILT_COS + high * TILT_SIN;
        // From where a streak would be under two pixels long there is
        // nothing more to see, and there is only so much room.
        if 0.9 * cam.focal < 2.0 * ez || !pen.backdrop_room() {
            return Ok(());
        }
        let half = (pen.size.0 * 0.5 + 24.0) * ez / cam.focal;
        let from = floor((cam.eye[0] - half) / cell) as i32;
        let to = floor((cam.eye[0] + half) / cell) as i32;
        pen.walked(to.saturating_sub(from).unsigned_abs() + 1);
        for i in from..=to {
            let n = grid(i, j, 0x51);
            if part(n, 0) > share {
                continue;
            }
            let glow = wave(
                clock_ms.wrapping_add((n >> 8 & 0xFFF) as i32),
                1500 + (n >> 20 & 0x3FF) as i32,
            );
            if glow < 0.5 {
                continue;
            }
            if !pen.backdrop_room() {
                return Ok(());
            }
            let p = [
                (i as f32 + part(n, 4)) * cell,
                SEA_Y,
                (j as f32 + part(n, 12)) * cell,
            ];
            let e = cam.to_eye(p);
            let (x, y) = cam.to_window(e);
            let wide = (0.5 + glow) * 0.9 * cam.focal / e[2];
            let c = mix(GLINT, SEA_FAR, (dz / reach).clamp(0.0, 1.0) * 0.7);
            pen.rect(x - wide / 2.0, y, wide, (wide * 0.14).max(1.0), solid(c))?;
        }
    }
    Ok(())
}

/// The clouds, between the sea and the islands: in some squares of a
/// grid that drifts with the wind, a cloud of a few round shapes. The
/// far ones first.
fn clouds(pen: &mut Pen, clock_ms: i32) -> Result<(), VyError> {
    const CELL: f32 = 15.0;
    let share = [0.0, 0.3, 0.45, 0.5, 0.55][usize::from(pen.q.clamp(1, 5) - 1)];
    let cam = pen.cam;
    let wind = clock_ms as f32 * 0.0007;
    let high = cam.eye[1] - CLOUD_Y;
    let first = floor((cam.eye[2] + nearest(pen, high) - CELL) / CELL) as i32;
    let last = floor((cam.eye[2] + 170.0) / CELL) as i32;
    for j in (first..=last).rev() {
        let dz = (j as f32 + 0.5) * CELL - cam.eye[2];
        let ez = (dz * TILT_COS + high * TILT_SIN).max(1.0);
        // A row whose largest cloud would be under eight pixels wide is
        // left out, and there is only so much room.
        if 10.0 * cam.focal < 8.0 * ez {
            continue;
        }
        if !pen.backdrop_room() {
            return Ok(());
        }
        let half = pen.size.0 * 0.5 * ez / cam.focal + 12.0;
        let mid = cam.eye[0] - wind;
        let from = floor((mid - half) / CELL) as i32;
        let to = floor((mid + half) / CELL) as i32;
        pen.walked(to.saturating_sub(from).unsigned_abs() + 1);
        for i in from..=to {
            let n = grid(i, j, 0xC1);
            if part(n, 0) >= share {
                continue;
            }
            if !pen.backdrop_room() {
                return Ok(());
            }
            let p = [
                (i as f32 + 0.2 + 0.6 * part(n, 8)) * CELL + wind,
                CLOUD_Y + (part(n, 16) - 0.5) * 4.0,
                (j as f32 + 0.2 + 0.6 * part(n, 24)) * CELL,
            ];
            let e = cam.to_eye(p);
            if e[2] < 4.0 {
                continue;
            }
            let (x, y) = cam.to_window(e);
            let s = (5.0 + 5.0 * part(n, 12)) * cam.focal / e[2];
            let t = ((e[2] - 30.0) / 150.0).clamp(0.0, 0.85);
            let white = solid(mix(CLOUD, HAZE, t));
            let shade = solid(mix(CLOUD_SHADE, HAZE, t));
            pen.pill(x - 0.50 * s, y - 0.10 * s, s, 0.22 * s, shade)?;
            pen.pill(x - 0.46 * s, y - 0.17 * s, 0.92 * s, 0.22 * s, white)?;
            pen.pill(x - 0.28 * s, y - 0.30 * s, 0.42 * s, 0.20 * s, white)?;
            if pen.q >= 4 {
                pen.pill(x + 0.06 * s, y - 0.25 * s, 0.28 * s, 0.14 * s, white)?;
            }
        }
    }
    Ok(())
}

/// The rock under an island: a wide piece and under it a narrow one that
/// leans a little, each island its own way. The low piece first: the eye
/// is above.
fn keel(
    pen: &mut Pen,
    min: V3,
    max: V3,
    seed: u32,
    rock: Rgb,
    depth: f32,
    q: u8,
) -> Result<(), VyError> {
    let m = (max[0] - min[0]).min(max[2] - min[2]);
    let (h1, in1) = (0.25 + 0.28 * m, 0.2 * m);
    let (h2, in2) = (0.3 + 0.42 * m, 0.42 * m);
    let n = hash(seed);
    let lean = [(part(n, 0) - 0.5) * 0.2 * m, (part(n, 8) - 0.5) * 0.2 * m];
    let top = [min[0], max[0], min[2], max[2], min[1]];
    let mid = [
        min[0] + in1,
        max[0] - in1,
        min[2] + in1,
        max[2] - in1,
        min[1] - h1,
    ];
    let low = [
        min[0] + in2 + lean[0],
        max[0] - in2 + lean[0],
        min[2] + in2 + lean[1],
        max[2] - in2 + lean[1],
        min[1] - h1 - h2,
    ];
    let light = |k: f32| SHADE.map(|s| s * k);
    // Two pieces where they can be told apart, one where they cannot.
    if q >= 3 && m * pen.fine(depth) >= 60.0 {
        pen.hexa(&between(low, mid), rock, &light(0.76), depth, 1 << TOP)?;
        pen.hexa(&between(mid, top), rock, &light(0.94), depth, 1 << TOP)?;
    } else {
        pen.hexa(&between(low, top), rock, &light(0.86), depth, 1 << TOP)?;
    }
    Ok(())
}

/// The sides of an island's slab, with a lip of grass over them.
fn walls(pen: &mut Pen, min: V3, max: V3, earth: &Earth, depth: f32, q: u8) -> Result<(), VyError> {
    let skip = 1 << TOP | 1 << BOTTOM;
    // The lip is left out where it would be thinner than two pixels.
    if q < 2 || LIP * pen.fine(depth) < 2.0 {
        return pen.block(min, max, earth.wall, depth, skip);
    }
    let y = max[1] - LIP;
    pen.block(min, [max[0], y, max[2]], earth.wall, depth, skip)?;
    pen.block([min[0], y, min[2]], max, earth.lip, depth, skip)
}

/// The grass that hangs from the lip, over the sides the eye sees: a row
/// of points, each its own length.
fn teeth(
    pen: &mut Pen,
    min: V3,
    max: V3,
    lip: Rgb,
    seed: u32,
    depth: f32,
    q: u8,
) -> Result<(), VyError> {
    let pitch = if q >= 5 { 0.45 } else { 1.0 };
    let y = max[1] - LIP;
    let eye = pen.cam.eye;
    // The side: seen or not, which face of a box it is, the axis it runs
    // along, and where it is on the other.
    let sides = [
        (eye[2] < min[2], FRONT, 0, min[2]),
        (eye[2] > max[2], BACK, 0, max[2]),
        (eye[0] < min[0], LEFT, 2, min[0]),
        (eye[0] > max[0], RIGHT, 2, max[0]),
    ];
    for (seen, face, along, fixed) in sides {
        if !seen {
            continue;
        }
        let color = pen.tone(lit(lip, SHADE[face]), depth);
        let (from, to) = (min[along], max[along]);
        let n = round((to - from) / pitch).max(1.0) as u32;
        let step = (to - from) / n as f32;
        for t in 0..n {
            if !pen.room() {
                return Ok(());
            }
            let r = hash(seed ^ (face as u32) << 12 ^ t);
            let a = from + t as f32 * step;
            let drop = 0.09 + 0.15 * part(r, 0);
            let tip = a + step * (0.3 + 0.4 * part(r, 8));
            let at = |v: f32, y: f32| {
                if along == 0 {
                    [v, y, fixed]
                } else {
                    [fixed, y, v]
                }
            };
            pen.flat(
                &[
                    at(a + 0.06 * step, y),
                    at(a + 0.94 * step, y),
                    at(tip, y - drop),
                ],
                color,
                0.0,
            )?;
        }
    }
    Ok(())
}

/// The square of an island's top between `x0` and `x1`, `z0` and `z1`,
/// at height `y`: its corners the way a face's go.
fn square(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> [V3; 4] {
    [[x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]]
}

/// The darker squares of a top, every second one, `size` across or as
/// near to it as fits a whole number.
fn tiles(
    pen: &mut Pen,
    (x0, x1, z0, z1, y): (f32, f32, f32, f32, f32),
    size: f32,
    color: Color,
) -> Result<(), VyError> {
    let nx = round((x1 - x0) / size).max(1.0) as u32;
    let nz = round((z1 - z0) / size).max(1.0) as u32;
    let (sx, sz) = ((x1 - x0) / nx as f32, (z1 - z0) / nz as f32);
    for j in 0..nz {
        for i in 0..nx {
            if (i + j) & 1 == 0 {
                continue;
            }
            if !pen.room() {
                return Ok(());
            }
            let (ax, az) = (x0 + i as f32 * sx, z0 + j as f32 * sz);
            pen.flat(&square(ax, ax + sx, az, az + sz, y), color, 0.0)?;
        }
    }
    Ok(())
}

/// A round shadow on a top at height `y`, around (`x`, `z`), `r` wide,
/// and never past the edges in `within`.
fn blob(
    pen: &mut Pen,
    (x, y, z): (f32, f32, f32),
    r: f32,
    within: (f32, f32, f32, f32),
    color: Color,
) -> Result<(), VyError> {
    let (x0, x1, z0, z1) = within;
    let at = RING8.map(|(c, s)| [(x + c * r).clamp(x0, x1), y, (z + s * r).clamp(z0, z1)]);
    pen.flat(&at, color, 0.0)
}

/// How much grows on a top at a level: how large its squares are (none
/// when 0), and how many flowers and blades of grass there are to a
/// square unit.
fn lawn(q: u8) -> (f32, f32, f32) {
    match q {
        0 | 1 => (0.0, 0.0, 0.0),
        2 => (0.0, 0.15, 0.0),
        3 => (1.5, 0.4, 0.6),
        4 => (1.0, 0.8, 1.0),
        _ => (0.7, 1.3, 2.7),
    }
}

/// Flowers and grass on a top: where, is drawn from `seed`. The grass
/// sways, and leans away from `feet` where the figure stands in it.
fn sprinkle(
    pen: &mut Pen,
    (x0, x1, z0, z1, y): (f32, f32, f32, f32, f32),
    seed: u32,
    (flowers, blades): (f32, f32),
    depth: f32,
    feet: Option<V3>,
    clock_ms: i32,
) -> Result<(), VyError> {
    let area = (x1 - x0) * (z1 - z0);
    let place = |n: u32| {
        [
            x0 + (x1 - x0) * (0.05 + 0.9 * (n & 0xFFFF) as f32 / 65536.0),
            y,
            z0 + (z1 - z0) * (0.05 + 0.9 * (n >> 16) as f32 / 65536.0),
        ]
    };
    let petals = PETALS.map(|c| pen.tone(c, depth));
    for k in 0..(area * flowers) as u32 {
        if !pen.room() {
            return Ok(());
        }
        let n = hash(seed.wrapping_add(k.wrapping_mul(2).wrapping_add(1)));
        let mut p = place(n);
        p[1] += 0.05;
        pen.speck(p, 0.09, 2.0, petals[(n >> 7 & 3) as usize])?;
    }
    let greens = BLADES.map(|c| pen.tone(c, depth));
    for k in 0..(area * blades) as u32 {
        if !pen.room() {
            return Ok(());
        }
        let n = hash(seed.wrapping_add(k.wrapping_mul(2)) ^ 0x6A09_E667);
        let p = place(n);
        let Some((sx, sy, far)) = pen.point(p) else {
            continue;
        };
        let k = pen.px(far);
        let mut tall = (0.13 + 0.1 * part(n, 3)) * k * TILT_COS;
        let mut sway = 0.05 * k * swing(clock_ms.wrapping_add((n >> 9 & 0xFFF) as i32), 2400);
        if let Some(f) = feet {
            let (dx, dz) = (p[0] - f[0], p[2] - f[2]);
            let d2 = dx * dx + dz * dz;
            if d2 < 0.36 && f[1] - y < 0.3 {
                let press = 1.0 - d2 / 0.36;
                sway += if dx < 0.0 { -0.14 } else { 0.14 } * k * press;
                tall *= 1.0 - 0.5 * press;
            }
        }
        let half = (0.035 * k).max(0.8);
        pen.poly(
            &[(sx - half, sy), (sx + half, sy), (sx + sway, sy - tall)],
            greens[(n >> 5 & 1) as usize],
            0.0,
        )?;
    }
    Ok(())
}

/// The shadows of the trees that stand on a top.
fn tree_shadows(pen: &mut Pen, within: (f32, f32, f32, f32), y: f32, q: u8) -> Result<(), VyError> {
    let (x0, x1, z0, z1) = within;
    for t in &TREES {
        let [x, ty, z] = t.at;
        if t.from <= q && (ty - y).abs() < 0.01 && x > x0 && x < x1 && z > z0 && z < z1 {
            blob(
                pen,
                (x + 0.12 * t.size, y, z + 0.1 * t.size),
                0.52 * t.size,
                within,
                SHADE_SOFT,
            )?;
        }
    }
    Ok(())
}

/// The shadows of the coins over a top and of the figure, when it is
/// over this one.
fn cast(
    pen: &mut Pen,
    i: usize,
    within: (f32, f32, f32, f32),
    y: f32,
    stage: &Stage,
) -> Result<(), VyError> {
    let (x0, x1, z0, z1) = within;
    if pen.q >= 3 {
        for (n, c) in COINS.iter().enumerate() {
            let over = c[0] > x0 && c[0] < x1 && c[2] > z0 && c[2] < z1;
            if stage.world.taken >> n & 1 == 0 && over && c[1] > y && c[1] - y < 2.0 {
                blob(pen, (c[0], y, c[2]), 0.2, within, SHADE_SOFT)?;
            }
        }
    }
    if let Some((under, down)) = stage.under {
        if under == i {
            // Smaller the higher the figure is.
            let r = 0.36 * (1.0 - (down / 7.0).clamp(0.0, 0.65));
            let p = stage.world.pos;
            blob(pen, (p[0], y, p[2]), r, within, SHADOW)?;
        }
    }
    Ok(())
}

/// An island of earth: the rock under it, its sides, its top and what
/// grows there. `i` is its platform when it is one of the way.
#[allow(clippy::too_many_arguments)]
fn island(
    pen: &mut Pen,
    b: &Aabb,
    earth: &Earth,
    seed: u32,
    q: u8,
    way: Option<(usize, &Stage)>,
    clock_ms: i32,
) -> Result<(), VyError> {
    let (min, max) = (b.min, b.max);
    let y = max[1];
    let depth = pen.depth([(min[0] + max[0]) / 2.0, y, (min[2] + max[2]) / 2.0]);
    keel(pen, min, max, seed, earth.rock, depth, q)?;
    walls(pen, min, max, earth, depth, q)?;
    let px = pen.fine(depth);
    if q >= 4 && px >= 14.0 {
        teeth(pen, min, max, earth.lip, seed, depth, q)?;
    }
    let edge = if q >= 2 { earth.edge } else { earth.top };
    let whole = square(min[0], max[0], min[2], max[2], y);
    if !pen.face(&whole, pen.tone(edge, depth))? {
        // The eye is below the top.
        return Ok(());
    }
    let within = (min[0] + EDGE, max[0] - EDGE, min[2] + EDGE, max[2] - EDGE);
    let inner = (within.0, within.1, within.2, within.3, y);
    if q >= 2 {
        pen.flat(
            &square(within.0, within.1, within.2, within.3, y),
            pen.tone(earth.top, depth),
            0.0,
        )?;
    }
    let (size, flowers, blades) = lawn(q);
    // Squares, flowers and grass only where a unit is wide enough in the
    // window for them to be seen.
    if size > 0.0 && size * px >= 9.0 {
        tiles(pen, inner, size, pen.tone(earth.tile, depth))?;
    }
    if q >= 3 {
        tree_shadows(pen, within, y, q)?;
    }
    if let Some((i, stage)) = way {
        if SLABS[i].kind == Kind::Goal && q >= 2 {
            // A ring around the beacon; it beats once the figure is there.
            let s = &SLABS[i];
            let beat = if stage.world.reached {
                0.12 * wave(stage.world.clock_ms, 500)
            } else {
                0.0
            };
            let (out, inn) = (1.0 + beat, 0.82 + beat);
            let ring = |r: f32| square(s.x - r, s.x + r, s.z - r, s.z + r, y);
            pen.flat(&ring(out), pen.tone(earth.edge, depth), 0.0)?;
            pen.flat(&ring(inn), pen.tone(earth.top, depth), 0.0)?;
        }
        cast(pen, i, (min[0], max[0], min[2], max[2]), y, stage)?;
    }
    let feet = way.map(|(_, stage)| stage.world.pos);
    if flowers > 0.0 && grows(way) && px >= 9.0 {
        let blades = if px >= 16.0 { blades } else { 0.0 };
        sprinkle(pen, inner, seed, (flowers, blades), depth, feet, clock_ms)?;
    }
    Ok(())
}

/// Grass and flowers grow on earth, not on the last island's stone.
fn grows(way: Option<(usize, &Stage)>) -> bool {
    way.is_none_or(|(i, _)| SLABS[i].kind == Kind::Ground)
}

/// A platform that moves: a plate with arrows that point where it is
/// going, and under it what holds it up, with a flame.
fn mover(pen: &mut Pen, i: usize, b: &Aabb, s: &Slab, stage: &Stage) -> Result<(), VyError> {
    let (min, max) = (b.min, b.max);
    let (cx, cz) = ((min[0] + max[0]) / 2.0, (min[2] + max[2]) / 2.0);
    let y = max[1];
    let depth = pen.depth([cx, y, cz]);
    let clock = stage.world.clock_ms;
    let m = (max[0] - min[0]).min(max[2] - min[2]);
    let foot = min[1] - 0.35;
    if pen.q >= 2 {
        let flick = wave(clock.wrapping_add(i as i32 * 37), 140);
        let long = 0.45 + 0.3 * flick;
        let flame = |r: f32, long: f32| {
            between(
                [cx - 0.05, cx + 0.05, cz - 0.05, cz + 0.05, foot - long],
                [cx - r, cx + r, cz - r, cz + r, foot],
            )
        };
        pen.hexa(&flame(0.24, long), FLAME, &[1.0; 6], depth, 1 << TOP)?;
        if pen.q >= 3 {
            let core = flame(0.12, long * 0.6);
            pen.hexa(&core, FLAME_CORE, &[1.0; 6], depth, 1 << TOP)?;
        }
    }
    let (wide, thin) = (0.2 * m, 0.4 * m);
    let nozzle = between(
        [
            min[0] + thin,
            max[0] - thin,
            min[2] + thin,
            max[2] - thin,
            foot,
        ],
        [
            min[0] + wide,
            max[0] - wide,
            min[2] + wide,
            max[2] - wide,
            min[1],
        ],
    );
    pen.hexa(&nozzle, STEEL, &SHADE.map(|k| k * 0.8), depth, 1 << TOP)?;
    let band = y - 0.2;
    pen.block(min, [max[0], band, max[2]], STEEL, depth, 1 << TOP)?;
    pen.block(
        [min[0], band, min[2]],
        max,
        MOVER_RIM,
        depth,
        1 << TOP | 1 << BOTTOM,
    )?;
    let edge = if pen.q >= 2 { MOVER_EDGE } else { MOVER_TOP };
    if !pen.face(
        &square(min[0], max[0], min[2], max[2], y),
        solid(fog(edge, depth)),
    )? {
        return Ok(());
    }
    let within = (min[0], max[0], min[2], max[2]);
    if pen.q >= 2 {
        pen.flat(
            &square(
                min[0] + EDGE,
                max[0] - EDGE,
                min[2] + EDGE,
                max[2] - EDGE,
                y,
            ),
            solid(fog(MOVER_TOP, depth)),
            0.0,
        )?;
        // Two arrows along the way it goes: out in the first half of its
        // time, back in the second; dim while it rests at an end.
        let t = clock.rem_euclid(s.period_ms.max(1)) as f32 / s.period_ms.max(1) as f32;
        let out = if t < 0.5 { 1.0 } else { -1.0 };
        let there = if t < 0.5 { 2.0 * t } else { 2.0 - 2.0 * t };
        let moving = there > 0.1 && there < 0.9;
        let along_x = s.travel[0] != 0.0;
        let way = out
            * if s.travel[0] + s.travel[2] < 0.0 {
                -1.0
            } else {
                1.0
            };
        let half = 0.36 * m;
        for n in 0..2 {
            let beat = wave(clock.wrapping_sub(n * 220), 880);
            let glow = if moving { 0.35 + 0.65 * beat } else { 0.2 };
            let color = solid(fog(mix(MOVER_TOP, MOVER_MARK, glow), depth));
            let o = (n as f32 - 0.5) * 0.62 * half * way;
            // An arrow head: along, across, in parts of `half`.
            let shape = [
                (0.34, 0.0),
                (-0.06, 0.62),
                (-0.34, 0.62),
                (0.06, 0.0),
                (-0.34, -0.62),
                (-0.06, -0.62),
            ];
            let at = shape.map(|(a, c)| {
                let (a, c) = (o + a * half * way, c * half);
                if along_x {
                    [cx + a, y, cz + c]
                } else {
                    [cx + c, y, cz + a]
                }
            });
            pen.flat(&at, color, 0.0)?;
        }
    }
    cast(pen, i, within, y, stage)
}

/// The spring: a base, a coil and a pad that jumps out when it throws.
fn spring(pen: &mut Pen, i: usize, b: &Aabb, stage: &Stage) -> Result<(), VyError> {
    let (min, max) = (b.min, b.max);
    let (cx, cz) = ((min[0] + max[0]) / 2.0, (min[2] + max[2]) / 2.0);
    let depth = pen.depth([cx, max[1], cz]);
    let out = 0.34 * stage.pop;
    let y = max[1] + out;
    let base = min[1] + 0.2;
    let pad = y - 0.16;
    pen.block(min, [max[0], base, max[2]], SPRING_BASE, depth, 0)?;
    // The coil: three turns, wide and narrow.
    let turns: u8 = if pen.q >= 2 { 3 } else { 1 };
    let each = (pad - base) / f32::from(turns);
    for n in 0..turns {
        let r = if n & 1 == 0 { 0.36 } else { 0.26 };
        let tint = if n & 1 == 0 {
            SPRING_COIL
        } else {
            lit(SPRING_COIL, 0.8)
        };
        let (lo, hi) = (base + each * f32::from(n), base + each * f32::from(n + 1));
        pen.block(
            [cx - r, lo, cz - r],
            [cx + r, hi, cz + r],
            tint,
            depth,
            1 << BOTTOM,
        )?;
    }
    pen.block(
        [min[0], pad, min[2]],
        [max[0], y, max[2]],
        SPRING_TOP,
        depth,
        1 << TOP,
    )?;
    if !pen.face(
        &square(min[0], max[0], min[2], max[2], y),
        solid(fog(SPRING_TOP, depth)),
    )? {
        return Ok(());
    }
    if pen.q >= 2 {
        let ring = |inset: f32| {
            square(
                min[0] + inset,
                max[0] - inset,
                min[2] + inset,
                max[2] - inset,
                y,
            )
        };
        pen.flat(&ring(0.2), solid(fog(SPRING_RING, depth)), 0.0)?;
        pen.flat(&ring(0.38), solid(fog(SPRING_TOP, depth)), 0.0)?;
    }
    cast(
        pen,
        i,
        (min[0], max[0], min[2], max[2]),
        max[1] + out,
        stage,
    )
}

/// Platform `i` of the way, in its box `b`.
pub fn slab(pen: &mut Pen, i: usize, b: &Aabb, stage: &Stage) -> Result<(), VyError> {
    let s = &SLABS[i];
    let seed = i as u32 * 31 + 7;
    let clock = stage.world.clock_ms;
    match s.kind {
        Kind::Ground => island(pen, b, &GRASS, seed, pen.q, Some((i, stage)), clock),
        Kind::Goal => island(pen, b, &CRYSTAL, seed, pen.q, Some((i, stage)), clock),
        Kind::Mover => mover(pen, i, b, s, stage),
        Kind::Spring => spring(pen, i, b, stage),
    }
}

/// Island `n` of those that are only seen: one level plainer than the
/// islands of the way, and the low ones through more air.
pub fn isle(pen: &mut Pen, n: usize, clock_ms: i32) -> Result<(), VyError> {
    // Those beside the way are a level or two plainer than the way's
    // own, and never have its thick grass; those far below are bare.
    let q = if ISLES[n].top < LOW {
        pen.air = LOW_AIR;
        1
    } else {
        [1, 1, 2, 2, 2][usize::from(pen.q.clamp(1, 5) - 1)]
    };
    let mut drawn = island(
        pen,
        &isle_slab(n),
        &GRASS,
        n as u32 * 53 + 1009,
        q,
        None,
        clock_ms,
    );
    for (k, t) in TREES.iter().enumerate().skip(WAY_TREES) {
        if usize::from(t.isle) == n && t.from <= pen.q {
            drawn = drawn.and_then(|()| tree(pen, k, clock_ms));
        }
    }
    pen.air = 0.0;
    drawn
}

/// Tree `n`: a trunk and one to three pieces of crown that sway.
pub fn tree(pen: &mut Pen, n: usize, clock_ms: i32) -> Result<(), VyError> {
    let t = &TREES[n];
    let (s, [x, y, z]) = (t.size, t.at);
    let depth = pen.depth([x, y + 0.7 * s, z]);
    // How tall the tree is in the window says how much of it is drawn.
    let tall = s * pen.fine(depth);
    let pieces: u8 = match pen.q {
        0..=2 => 1,
        _ if tall < 20.0 => 1,
        3 => 2,
        _ if tall < 48.0 => 2,
        _ => 3,
    };
    let trunk = 0.42 * s;
    let crown = 1.05 * s;
    let each = crown / f32::from(pieces);
    let sway = if pen.q >= 3 {
        swing(clock_ms.wrapping_add(n as i32 * 733), 2800) * 0.035 * s
    } else {
        0.0
    };
    let (dark, light) = if t.bloom {
        (BLOOM_DARK, BLOOM_LIGHT)
    } else {
        (LEAF_DARK, LEAF_LIGHT)
    };
    let piece = |pen: &mut Pen, k: u8| {
        let f = f32::from(k) / f32::from(pieces);
        let half = s * (0.5 - 0.32 * f) * if pieces == 1 { 0.86 } else { 1.0 };
        let low = y + trunk + each * f32::from(k);
        let dx = sway * f32::from(k + 1);
        let tint = mix(dark, light, (f32::from(k) + 0.5) / f32::from(pieces));
        pen.block(
            [x + dx - half, low, z - half],
            [x + dx + half, low + each * 1.04, z + half],
            tint,
            depth,
            0,
        )
    };
    let mut drawn = Ok(());
    if tall >= 20.0 {
        drawn = pen.block(
            [x - 0.07 * s, y, z - 0.07 * s],
            [x + 0.07 * s, y + trunk + 0.04, z + 0.07 * s],
            BARK,
            depth,
            1 << TOP | 1 << BOTTOM,
        );
    }
    // From above the low pieces are behind the high ones, from below the
    // other way round.
    if pen.cam.eye[1] > y + trunk + crown * 0.5 {
        for k in 0..pieces {
            drawn = drawn.and_then(|()| piece(pen, k));
        }
    } else {
        for k in (0..pieces).rev() {
            drawn = drawn.and_then(|()| piece(pen, k));
        }
    }
    drawn
}

/// The flag of platform `i`: `on` when it marks the place to start again
/// from. Its cloth waves.
pub fn flag(pen: &mut Pen, i: usize, on: bool, clock_ms: i32) -> Result<(), VyError> {
    let [x, y, z] = flag_foot(i);
    let (Some(a), Some(b)) = (pen.point([x, y, z]), pen.point([x, y + 1.2, z])) else {
        return Ok(());
    };
    let width = (0.045 * pen.px(a.2)).max(2.0);
    pen.line(&[(a.0, a.1), (b.0, b.1)], solid(fog(POLE, a.2)), width)?;
    let color = if on { FLAG_ON } else { FLAG_OFF };
    // How far the cloth is lifted `u` of the way out.
    let lift = |u: f32| (wave(clock_ms.wrapping_sub((u * 380.0) as i32), 900) - 0.5) * 0.11 * u;
    if pen.q >= 3 {
        let (m, t) = (lift(0.5), lift(1.0));
        let inner = [
            [x, y + 1.2, z],
            [x + 0.3, y + 1.15 + m, z],
            [x + 0.3, y + 0.81 + m, z],
            [x, y + 0.76, z],
        ];
        let outer = [
            [x + 0.3, y + 1.15 + m, z],
            [x + 0.6, y + 1.08 + t, z],
            [x + 0.6, y + 0.86 + t, z],
            [x + 0.3, y + 0.81 + m, z],
        ];
        pen.flat(&inner, solid(fog(color, a.2)), 0.5)?;
        pen.flat(&outer, solid(fog(lit(color, 0.9), a.2)), 0.5)?;
        if on && pen.q >= 4 {
            pen.speck([x, y + 1.26, z], 0.1, 3.0, solid(fog(SUN, a.2)))?;
        }
        Ok(())
    } else {
        let t = lift(1.0);
        pen.flat(
            &[
                [x, y + 1.2, z],
                [x + 0.52, y + 0.98 + t, z],
                [x, y + 0.76, z],
            ],
            solid(fog(color, a.2)),
            0.0,
        )
    }
}
