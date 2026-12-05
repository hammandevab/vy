//! The shapes of the arena, worked out by the page: the floor, the walls,
//! a figure, a shot and the ring. Nothing is drawn by hand or fetched.
//!
//! Lengths are metres. A figure and the things that take a player's
//! colour are built pale, and tinted when they are drawn.

use crate::math::{cos, sin, sqrt, V3};
use arena_rules::geo::{HALF, M, WALLS};
use vy_sdk::m3::Model;

/// How tall the walls stand.
pub const WALL_HEIGHT: f32 = 2.3;

type Rgb = [u8; 3];

const TAU: f32 = core::f32::consts::TAU;

fn corner(m: &mut Model, p: V3, n: V3, c: Rgb) -> u16 {
    m.vertex(p, n, [0.0, 0.0], c).unwrap_or(0)
}

/// A flat four-sided face, its corners in order round it.
fn face(m: &mut Model, p: [V3; 4], n: V3, c: Rgb) {
    let i = p.map(|v| corner(m, v, n, c));
    m.triangle(i[0], i[1], i[2]);
    m.triangle(i[0], i[2], i[3]);
}

/// A box from `lo` to `hi`, its top `top` and its sides `side`. It has
/// no underside: nothing here is seen from below.
fn cuboid(m: &mut Model, lo: V3, hi: V3, side: Rgb, top: Rgb) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    face(
        m,
        [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        [0.0, 1.0, 0.0],
        top,
    );
    face(
        m,
        [[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]],
        [0.0, 0.0, -1.0],
        side,
    );
    face(
        m,
        [[x1, y0, z1], [x1, y1, z1], [x0, y1, z1], [x0, y0, z1]],
        [0.0, 0.0, 1.0],
        side,
    );
    face(
        m,
        [[x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]],
        [-1.0, 0.0, 0.0],
        side,
    );
    face(
        m,
        [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        [1.0, 0.0, 0.0],
        side,
    );
}

/// A shape turned about the y axis: `profile` is its outline from the
/// bottom up, as radius, height and colour.
fn lathe(m: &mut Model, profile: &[(f32, f32, Rgb)], around: usize) {
    let n = profile.len();
    let mut first = 0u16;
    for (k, &(r, y, c)) in profile.iter().enumerate() {
        // The outline's direction here, from its neighbours; the surface
        // faces square to it.
        let (r0, y0, _) = profile[k.saturating_sub(1)];
        let (r1, y1, _) = profile[(k + 1).min(n - 1)];
        let (dr, dy) = (r1 - r0, y1 - y0);
        let len = sqrt(dr * dr + dy * dy).max(1e-6);
        let (nr, ny) = (dy / len, -dr / len);
        for j in 0..=around {
            let a = TAU * j as f32 / around as f32;
            let (s, co) = (sin(a), cos(a));
            let i = corner(m, [r * co, y, r * s], [nr * co, ny, nr * s], c);
            if k == 0 && j == 0 {
                first = i;
            }
        }
    }
    let row = (around + 1) as u16;
    for k in 0..(n - 1) as u16 {
        for j in 0..around as u16 {
            let a = first + k * row + j;
            let b = a + row;
            m.triangle(a, b, b + 1);
            m.triangle(a, b + 1, a + 1);
        }
    }
}

/// The floor: tiles of two metres in two greys, and the dark ground the
/// arena stands on.
pub fn floor() -> Model {
    let mut m = Model::new();
    let half = (HALF / M) as f32;
    let far = 140.0;
    face(
        &mut m,
        [
            [-far, -0.06, -far],
            [-far, -0.06, far],
            [far, -0.06, far],
            [far, -0.06, -far],
        ],
        [0.0, 1.0, 0.0],
        [44, 48, 62],
    );
    let tiles = (half as i32) / 2 * 2;
    let mut z = -tiles;
    while z < tiles {
        let mut x = -tiles;
        while x < tiles {
            let pale = ((x + z) / 2) % 2 == 0;
            let c = if pale {
                [142, 150, 170]
            } else {
                [126, 134, 156]
            };
            let (x0, z0) = (x as f32, z as f32);
            face(
                &mut m,
                [
                    [x0, 0.0, z0],
                    [x0, 0.0, z0 + 2.0],
                    [x0 + 2.0, 0.0, z0 + 2.0],
                    [x0 + 2.0, 0.0, z0],
                ],
                [0.0, 1.0, 0.0],
                c,
            );
            x += 2;
        }
        z += 2;
    }
    m
}

/// The walls of the arena and the kerb round its floor.
pub fn walls() -> Model {
    let mut m = Model::new();
    let metres = |v: i32| v as f32 / M as f32;
    for (i, w) in WALLS.iter().enumerate() {
        // The block in the middle is the tallest and the darkest.
        let (h, side, top) = if i == 0 {
            (WALL_HEIGHT + 0.9, [86, 94, 122], [128, 138, 170])
        } else {
            (WALL_HEIGHT, [104, 114, 142], [150, 160, 188])
        };
        cuboid(
            &mut m,
            [metres(w.x0), 0.0, metres(w.y0)],
            [metres(w.x1), h, metres(w.y1)],
            side,
            top,
        );
    }
    let half = metres(HALF);
    let (t, h) = (0.6, 0.5);
    let (side, top) = ([92, 98, 120], [132, 140, 164]);
    cuboid(
        &mut m,
        [-half - t, 0.0, half],
        [half + t, h, half + t],
        side,
        top,
    );
    cuboid(
        &mut m,
        [-half - t, 0.0, -half - t],
        [half + t, h, -half],
        side,
        top,
    );
    cuboid(&mut m, [-half - t, 0.0, -half], [-half, h, half], side, top);
    cuboid(&mut m, [half, 0.0, -half], [half + t, h, half], side, top);
    m
}

/// A figure, facing +z: a round body that floats a hand above the floor,
/// a head with a dark visor, and its blaster at its right side.
pub fn figure() -> Model {
    let mut m = Model::new();
    let dark = [74, 78, 92];
    let pale = [236, 236, 240];
    let head = [250, 250, 252];
    lathe(
        &mut m,
        &[
            (0.24, 0.12, dark),
            (0.40, 0.16, dark),
            (0.44, 0.28, dark),
            (0.38, 0.40, dark),
            (0.37, 0.41, pale),
            (0.42, 0.62, pale),
            (0.43, 0.94, pale),
            (0.38, 1.18, pale),
            (0.27, 1.30, pale),
            (0.25, 1.31, dark),
            (0.25, 1.36, dark),
            (0.27, 1.37, head),
            (0.31, 1.52, head),
            (0.28, 1.68, head),
            (0.17, 1.80, head),
            (0.0, 1.84, head),
        ],
        18,
    );
    let visor = [22, 26, 40];
    cuboid(
        &mut m,
        [-0.20, 1.47, 0.20],
        [0.20, 1.63, 0.325],
        visor,
        visor,
    );
    let metal = [60, 64, 76];
    cuboid(
        &mut m,
        [0.36, 0.84, -0.10],
        [0.52, 1.02, 0.62],
        metal,
        [86, 90, 104],
    );
    cuboid(&mut m, [0.40, 0.88, 0.62], [0.48, 0.98, 0.80], pale, pale);
    cuboid(
        &mut m,
        [-0.015, 1.80, -0.015],
        [0.015, 2.06, 0.015],
        metal,
        metal,
    );
    cuboid(&mut m, [-0.04, 2.04, -0.04], [0.04, 2.12, 0.04], pale, pale);
    m
}

/// A ball of radius one, for shots and for the flash where one hits.
pub fn ball() -> Model {
    let mut m = Model::new();
    let white = [255, 255, 255];
    let mut outline = [(0.0, 0.0, white); 7];
    for (k, p) in outline.iter_mut().enumerate() {
        let a = core::f32::consts::PI * (k as f32 / 6.0 - 0.5);
        *p = (cos(a).max(0.0), sin(a), white);
    }
    lathe(&mut m, &outline, 10);
    m
}

/// The ring's edge: an upright band of radius one and height one, to be
/// sized to the ring.
pub fn band() -> Model {
    let mut m = Model::new();
    let white = [255, 255, 255];
    lathe(&mut m, &[(1.0, 0.0, white), (1.0, 1.0, white)], 96);
    m
}

/// A flat ring on the floor from radius `inner` to `outer`.
pub fn washer(inner: f32, outer: f32, around: usize) -> Model {
    let mut m = Model::new();
    let white = [255, 255, 255];
    let up = [0.0, 1.0, 0.0];
    for j in 0..around {
        let a0 = TAU * j as f32 / around as f32;
        let a1 = TAU * (j + 1) as f32 / around as f32;
        let (s0, c0, s1, c1) = (sin(a0), cos(a0), sin(a1), cos(a1));
        face(
            &mut m,
            [
                [inner * c0, 0.0, inner * s0],
                [outer * c0, 0.0, outer * s0],
                [outer * c1, 0.0, outer * s1],
                [inner * c1, 0.0, inner * s1],
            ],
            up,
            white,
        );
    }
    m
}
