//! The eye of the page: its square root, the camera and its projection,
//! clipping at the near plane, and the order boxes are drawn in.
//!
//! The camera looks along +z, tilted down by one fixed angle whose sine
//! and cosine are the constants 8/17 and 15/17, so the page needs no
//! trigonometry at all. Everything is `f32` addition, multiplication and
//! division in a fixed order, which WebAssembly and every native target
//! compute alike: the same world gives the same picture, bit for bit
//! (SPEC-2.1.5).

use alloc::vec::Vec;

/// A point or direction: x to the right, y up, z away from the eye.
pub type V3 = [f32; 3];

/// The sine and cosine of the camera's tilt: 8, 15, 17 is a right
/// triangle, so the two are exact.
pub const TILT_SIN: f32 = 8.0 / 17.0;
/// See [`TILT_SIN`].
pub const TILT_COS: f32 = 15.0 / 17.0;
/// Nothing nearer the eye than this is drawn.
pub const NEAR: f32 = 0.5;
/// Nothing further from the eye than this is drawn.
pub const FAR: f32 = 90.0;
/// Two boxes this close along an axis touch.
const TOUCH: f32 = 1.0e-3;
/// Most boxes [`order`] sorts.
pub const MAX_BOXES: usize = 128;

/// The square root: a first guess from the bits, then four steps of
/// Newton's method.
pub fn sqrt(v: f32) -> f32 {
    if v <= 0.0 {
        return 0.0;
    }
    let mut x = f32::from_bits((v.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..4 {
        x = 0.5 * (x + v / x);
    }
    x
}

/// A box with its sides along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    /// The corner with the smallest coordinates.
    pub min: V3,
    /// The corner with the largest.
    pub max: V3,
}

/// Where the eye is and how it projects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The eye, in the world.
    pub eye: V3,
    /// Pixels a unit at distance one covers.
    pub focal: f32,
    /// Where the line of sight meets the window.
    pub centre: (f32, f32),
}

impl Camera {
    /// `p` as the eye sees it: x right, y up, z along the line of sight.
    pub fn to_eye(self, p: V3) -> V3 {
        let (x, y, z) = (p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]);
        [x, y * TILT_COS + z * TILT_SIN, z * TILT_COS - y * TILT_SIN]
    }

    /// The corners of a box along the axes as the eye sees them, numbered
    /// as a box's corners are (bit 0 across, bit 1 up, bit 2 away): what
    /// [`Camera::to_eye`] gives for each, with the products they share
    /// worked out once.
    pub fn box_to_eye(self, min: V3, max: V3) -> [V3; 8] {
        let x = [min[0] - self.eye[0], max[0] - self.eye[0]];
        let y = [min[1] - self.eye[1], max[1] - self.eye[1]];
        let z = [min[2] - self.eye[2], max[2] - self.eye[2]];
        let (yc, ys) = (y.map(|v| v * TILT_COS), y.map(|v| v * TILT_SIN));
        let (zc, zs) = (z.map(|v| v * TILT_COS), z.map(|v| v * TILT_SIN));
        let mut out = [[0.0f32; 3]; 8];
        for (n, corner) in out.iter_mut().enumerate() {
            let (i, j, k) = (n & 1, n >> 1 & 1, n >> 2 & 1);
            *corner = [x[i], yc[j] + zs[k], zc[k] - ys[j]];
        }
        out
    }

    /// Where a point in the eye's space, at `NEAR` or beyond, lands in the
    /// window.
    pub fn to_window(self, e: V3) -> (f32, f32) {
        let k = self.focal / e[2];
        (self.centre.0 + e[0] * k, self.centre.1 - e[1] * k)
    }
}

/// The part of a polygon of at most four corners, in the eye's space,
/// that is at `NEAR` or beyond: its corners in `out`, and how many (none
/// when all of it is nearer).
pub fn clip_near(poly: &[V3], out: &mut [V3; 6]) -> usize {
    debug_assert!(poly.len() <= 4);
    let mut n = 0;
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (a_in, b_in) = (a[2] >= NEAR, b[2] >= NEAR);
        if a_in {
            out[n] = a;
            n += 1;
        }
        if a_in != b_in {
            let t = (NEAR - a[2]) / (b[2] - a[2]);
            out[n] = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, NEAR];
            n += 1;
        }
    }
    n
}

/// True when `b` can hide a part of `a` from `eye` and `a` no part of `b`
/// by the same token: a plane across one of the axes lies between the two
/// boxes, with the eye on `b`'s side of it.
pub fn hides(a: &Aabb, b: &Aabb, eye: V3) -> bool {
    (0..3).any(|k| {
        (a.max[k] <= b.min[k] + TOUCH && eye[k] > a.max[k])
            || (b.max[k] <= a.min[k] + TOUCH && eye[k] < a.min[k])
    })
}

/// Where a box lands in the window: left, top, right, bottom.
pub type Span = [f32; 4];

/// A set of the numbers below [`MAX_BOXES`].
#[derive(Clone, Copy)]
struct Set([u64; MAX_BOXES / 64]);

impl Set {
    const NONE: Self = Self([0; MAX_BOXES / 64]);

    fn put(&mut self, i: usize) {
        self.0[i >> 6] |= 1 << (i & 63);
    }

    fn has(self, i: usize) -> bool {
        self.0[i >> 6] >> (i & 63) & 1 == 1
    }

    /// True when every number here is in `other` too.
    fn within(self, other: Self) -> bool {
        (self.0[0] & !other.0[0]) | (self.0[1] & !other.0[1]) == 0
    }
}

/// How far along the line of sight from `eye` the middle of `b` is.
fn along(b: &Aabb, eye: V3) -> f32 {
    let y = (b.min[1] + b.max[1]) / 2.0 - eye[1];
    let z = (b.min[2] + b.max[2]) / 2.0 - eye[2];
    z * TILT_COS - y * TILT_SIN
}

/// The order to draw `boxes` in, the hidden before what hides them (the
/// painter's algorithm, on whole boxes): the indices in `out`. A box
/// comes after every box it alone can hide; of two that reach into each
/// other (the figure in a tree, or by the beacon), which no plane tells
/// apart, the one whose middle is further off comes first. Among those
/// that are free the lowest index goes first, so the order is one total
/// order. Boxes that hide each other in a ring, which no order
/// satisfies, are drawn lowest index first; the level has none. Boxes
/// past [`MAX_BOXES`] are left out.
///
/// With `spans`, where each box lands in the window, two boxes that do
/// not meet there are not compared: neither can cover the other, so
/// their order is free, and most pairs are of that kind.
pub fn order(boxes: &[Aabb], spans: Option<&[Span]>, eye: V3, out: &mut Vec<u16>) {
    let n = boxes.len().min(MAX_BOXES);
    // first[i]: the boxes that must be drawn before box i.
    let mut first = [Set::NONE; MAX_BOXES];
    for i in 0..n {
        for j in i + 1..n {
            if let Some(s) = spans {
                let (a, b) = (&s[i], &s[j]);
                if a[2] < b[0] || b[2] < a[0] || a[3] < b[1] || b[3] < a[1] {
                    continue;
                }
            }
            let (ij, ji) = (
                hides(&boxes[i], &boxes[j], eye),
                hides(&boxes[j], &boxes[i], eye),
            );
            if ij && !ji {
                first[j].put(i);
            } else if ji && !ij {
                first[i].put(j);
            } else if !ij && !ji {
                // They reach into each other: the one whose middle is
                // further along the line of sight first.
                let (di, dj) = (along(&boxes[i], eye), along(&boxes[j], eye));
                if di > dj {
                    first[j].put(i);
                } else if dj > di {
                    first[i].put(j);
                }
            }
        }
    }
    out.clear();
    let mut placed = Set::NONE;
    // Everything below `low` is placed.
    let mut low = 0;
    for _ in 0..n {
        while low < n && placed.has(low) {
            low += 1;
        }
        let free = (low..n).find(|&i| !placed.has(i) && first[i].within(placed));
        let next = free.unwrap_or(low);
        placed.put(next);
        out.push(next as u16);
    }
}

/// The cosine and sine of the angle that is `t` of a whole turn of
/// `period`: a parabola through the quarter turns, bent once more towards
/// the sine (at most a thousandth off). Additions and multiplications in
/// a fixed order, so every machine turns things alike.
pub fn turn(t: i32, period: i32) -> (f32, f32) {
    // The sine of `u` turns, `u` from -0.5 to 0.5.
    let sine = |u: f32| {
        let y = 8.0 * u - 16.0 * u * u.abs();
        0.225 * (y * y.abs() - y) + y
    };
    let u = t.rem_euclid(period) as f32 / period as f32 - 0.5;
    let quarter = if u + 0.25 >= 0.5 { u - 0.75 } else { u + 0.25 };
    // `u` is the angle less half a turn, which turns both signs.
    (-sine(quarter), -sine(u))
}

/// A wave from 0 up to 1 and back, once in `period` of `t`.
pub fn wave(t: i32, period: i32) -> f32 {
    let p = t.rem_euclid(period) as f32 / period as f32;
    if p < 0.5 {
        2.0 * p
    } else {
        2.0 - 2.0 * p
    }
}

/// A swing from -1 to 1 and back, once in `period` of `t`, slow at the
/// ends as a pendulum is.
pub fn swing(t: i32, period: i32) -> f32 {
    let w = wave(t, period);
    2.0 * w * w * (3.0 - 2.0 * w) - 1.0
}

/// A number that looks drawn by chance from `n`, the same for the same
/// `n` on every machine: what the page uses where it wants things
/// scattered, since the host's `random` would make no two runs alike.
pub fn hash(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7FEB_352D);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846C_A68B);
    n ^ (n >> 16)
}
