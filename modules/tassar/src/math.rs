//! Points, boxes and the 3 x 4 matrices the 3D layer places models with.
//!
//! Everything is `f32` arithmetic in a fixed order and `libm`'s functions,
//! which are plain Rust: the same keys give the same game and the same
//! picture on every machine (SPEC-2.1.5).

/// A point or direction: x to the right, y up, z away from the eye.
pub type V3 = [f32; 3];

/// A matrix of 3 rows and 4 columns, row by row, as `MESH` has it
/// (SPEC-D.5.4): the last column moves.
pub type M34 = [f32; 12];

pub fn sqrt(v: f32) -> f32 {
    libm::sqrtf(v.max(0.0))
}

pub fn sin(v: f32) -> f32 {
    libm::sinf(v)
}

pub fn cos(v: f32) -> f32 {
    libm::cosf(v)
}

/// The angle of the direction (`x`, `z`) from straight ahead, turning to
/// the right: 0 is +z, a quarter turn is +x.
pub fn heading(x: f32, z: f32) -> f32 {
    libm::atan2f(x, z)
}

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// `v` moved towards `to` by at most `step`.
pub fn approach(v: f32, to: f32, step: f32) -> f32 {
    if v < to {
        (v + step).min(to)
    } else {
        (v - step).max(to)
    }
}

/// A box with its sides along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: V3,
    pub max: V3,
}

impl Aabb {
    /// The two boxes share more than a face: they overlap by more than
    /// `SKIN` along every axis.
    pub fn overlaps(&self, o: &Aabb) -> bool {
        (0..3).all(|k| self.min[k] < o.max[k] - SKIN && self.max[k] > o.min[k] + SKIN)
    }
}

/// What two boxes may share and still only touch.
pub const SKIN: f32 = 1e-4;

pub const IDENTITY: M34 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// `a · b`: `b` first, then `a`.
pub fn mul(a: &M34, b: &M34) -> M34 {
    let mut out = [0.0f32; 12];
    for r in 0..3 {
        for c in 0..4 {
            let mut v = a[r * 4] * b[c] + a[r * 4 + 1] * b[4 + c] + a[r * 4 + 2] * b[8 + c];
            if c == 3 {
                v += a[r * 4 + 3];
            }
            out[r * 4 + c] = v;
        }
    }
    out
}

pub fn shift(t: V3) -> M34 {
    [
        1.0, 0.0, 0.0, t[0], 0.0, 1.0, 0.0, t[1], 0.0, 0.0, 1.0, t[2],
    ]
}

pub fn sized(s: V3) -> M34 {
    [
        s[0], 0.0, 0.0, 0.0, 0.0, s[1], 0.0, 0.0, 0.0, 0.0, s[2], 0.0,
    ]
}

/// A turn about x: positive tips what points up towards +z.
pub fn turn_x(a: f32) -> M34 {
    let (s, c) = (sin(a), cos(a));
    [1.0, 0.0, 0.0, 0.0, 0.0, c, -s, 0.0, 0.0, s, c, 0.0]
}

/// A turn about y: positive turns what points along +z towards +x.
pub fn turn_y(a: f32) -> M34 {
    let (s, c) = (sin(a), cos(a));
    [c, 0.0, s, 0.0, 0.0, 1.0, 0.0, 0.0, -s, 0.0, c, 0.0]
}

/// A turn about z: positive tips what points up towards -x.
pub fn turn_z(a: f32) -> M34 {
    let (s, c) = (sin(a), cos(a));
    [c, -s, 0.0, 0.0, s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]
}

/// The point `p` as `m` places it.
pub fn place(m: &M34, p: V3) -> V3 {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
        m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
        m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11],
    ]
}

/// The direction `d` as `m` turns it.
pub fn turn(m: &M34, d: V3) -> V3 {
    [
        m[0] * d[0] + m[1] * d[1] + m[2] * d[2],
        m[4] * d[0] + m[5] * d[1] + m[6] * d[2],
        m[8] * d[0] + m[9] * d[1] + m[10] * d[2],
    ]
}

/// A number that looks drawn by chance from `n`, the same for the same
/// `n` on every machine: where the page wants things scattered.
pub fn hash(mut n: u32) -> u32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7FEB_352D);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846C_A68B);
    n ^ (n >> 16)
}

/// `hash(n)` as a number from 0 up to 1.
pub fn chance(n: u32) -> f32 {
    (hash(n) >> 8) as f32 / 16_777_216.0
}
