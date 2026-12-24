//! Places in a 3D scene: points, turns and moves, for a page that draws
//! with [`crate::m3`].
//!
//! The world is as SPEC-D.6.1 has it: x to the right, y up and z away from
//! the eye, in whatever unit the page likes; a metre suits the lights and
//! the shadows. A matrix is 3 x 4, row by row, and takes a model's points
//! to the world's; its fourth column is where the model's origin goes.
//! Everything is worked out with [`crate::math`], the same on every
//! machine.

pub use crate::asset::{mul, IDENTITY, M34};
use crate::math::{cos, sin, sqrt};

/// A point or a way: x, y and z.
pub type V3 = [f32; 3];

/// Half a turn, in radians.
pub const PI: f32 = core::f32::consts::PI;
/// A whole turn.
pub const TAU: f32 = core::f32::consts::TAU;

/// `a + b`.
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a − b`.
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a` times `k`.
pub fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// The scalar product.
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The vector product: x cross y is z.
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// How long `a` is.
pub fn length(a: V3) -> f32 {
    sqrt(dot(a, a))
}

/// `a` of length 1, or `a` itself when it has none.
pub fn unit(a: V3) -> V3 {
    let l = length(a);
    if l > 0.0 {
        scale(a, 1.0 / l)
    } else {
        a
    }
}

/// The point `t` of the way from `a` to `b`.
pub fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}

/// `m · (p, 1)`.
pub fn apply(m: &M34, p: V3) -> V3 {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
        m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
        m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11],
    ]
}

/// The matrix whose columns are `x`, `y` and `z` and that moves the
/// origin to `at`.
pub fn columns(x: V3, y: V3, z: V3, at: V3) -> M34 {
    [
        x[0], y[0], z[0], at[0], x[1], y[1], z[1], at[1], x[2], y[2], z[2], at[2],
    ]
}

/// A turn of `a` radians about y (from +z towards +x), then a move to
/// `at`.
pub fn place(at: V3, a: f32) -> M34 {
    let (s, c) = (sin(a), cos(a));
    columns([c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c], at)
}

/// `place` with the model `k` times as large.
pub fn place_sized(at: V3, a: f32, k: f32) -> M34 {
    let (s, c) = (k * sin(a), k * cos(a));
    columns([c, 0.0, -s], [0.0, k, 0.0], [s, 0.0, c], at)
}

/// A move to `at` of a model stretched to `size` along each axis: a shape
/// of radius or side 1 ([`crate::shapes`]) at any size.
pub fn stretch(at: V3, size: V3) -> M34 {
    let mut m = IDENTITY;
    (m[0], m[5], m[10]) = (size[0], size[1], size[2]);
    (m[3], m[7], m[11]) = (at[0], at[1], at[2]);
    m
}

/// The way `yaw` faces on the ground, as [`place`] turns: 0 is +z, a
/// quarter turn +x.
pub fn ahead(yaw: f32) -> V3 {
    [sin(yaw), 0.0, cos(yaw)]
}

/// The turn that faces along `d` on the ground, −π to π: [`ahead`] back.
pub fn yaw_of(d: V3) -> f32 {
    crate::math::atan2(d[0], d[2])
}

/// The shortest turn from `a` to `b`, −π to π.
pub fn turn(a: f32, b: f32) -> f32 {
    let mut d = (b - a) % TAU;
    if d > PI {
        d -= TAU;
    }
    if d < -PI {
        d += TAU;
    }
    d
}

/// World to eye for an eye at `eye` looking at `target`: the eye's x is
/// right, y up and z along the line of sight (SPEC-D.6.1).
pub fn look(eye: V3, target: V3) -> M34 {
    let f = unit(sub(target, eye));
    let r = unit(cross([0.0, 1.0, 0.0], f));
    let u = cross(f, r);
    [
        r[0],
        r[1],
        r[2],
        -dot(r, eye),
        u[0],
        u[1],
        u[2],
        -dot(u, eye),
        f[0],
        f[1],
        f[2],
        -dot(f, eye),
    ]
}

/// A number in 0–1 that looks thrown but follows from `a`, `b` and `k`: for
/// sparks that fly and stones that lie the same way in every run (SPEC §2,
/// principle 5).
pub fn chance(a: u32, b: u32, k: u32) -> f32 {
    let mut v =
        a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    (v & 0xFFFF) as f32 / 65_535.0
}
