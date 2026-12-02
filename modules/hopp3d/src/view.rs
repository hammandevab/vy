//! What the game's world and the 3D layer share of Hopp's eye: points,
//! boxes, the square root, the camera's tilt, and the waves and turns
//! things move by. Hopp's own view.rs also projects and orders boxes for
//! its paths; the 3D layer does both itself.
//!
//! Everything is `f32` addition, multiplication and division in a fixed
//! order, which WebAssembly and every native target compute alike: the
//! same world gives the same picture, bit for bit (SPEC-2.1.5).

/// A point or direction: x to the right, y up, z away from the eye.
pub type V3 = [f32; 3];

/// The sine and cosine of the camera's tilt: 8, 15, 17 is a right
/// triangle, so the two are exact.
pub const TILT_SIN: f32 = 8.0 / 17.0;
/// See [`TILT_SIN`].
pub const TILT_COS: f32 = 15.0 / 17.0;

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
