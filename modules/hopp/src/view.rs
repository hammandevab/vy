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
pub const FAR: f32 = 80.0;
/// Two boxes this close along an axis touch.
const TOUCH: f32 = 1.0e-3;
/// Most boxes [`order`] sorts.
pub const MAX_BOXES: usize = 64;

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

/// The order to draw `boxes` in, the hidden before what hides them (the
/// painter's algorithm, on whole boxes): the indices in `out`. A box
/// comes after every box it alone can hide; among those that are free the
/// lowest index goes first, so the order is one total order. Boxes that
/// hide each other in a ring, which no order satisfies, are drawn lowest
/// index first; the level has none. Boxes past [`MAX_BOXES`] are left out.
pub fn order(boxes: &[Aabb], eye: V3, out: &mut Vec<u16>) {
    let n = boxes.len().min(MAX_BOXES);
    // first[i]: the boxes that must be drawn before box i.
    let mut first = [0u64; MAX_BOXES];
    for i in 0..n {
        for j in i + 1..n {
            let (ij, ji) = (
                hides(&boxes[i], &boxes[j], eye),
                hides(&boxes[j], &boxes[i], eye),
            );
            if ij && !ji {
                first[j] |= 1 << i;
            } else if ji && !ij {
                first[i] |= 1 << j;
            }
        }
    }
    out.clear();
    let mut placed = 0u64;
    for _ in 0..n {
        let free = (0..n).find(|&i| placed >> i & 1 == 0 && first[i] & !placed == 0);
        let next = free.unwrap_or_else(|| (!placed).trailing_zeros() as usize);
        placed |= 1 << next;
        out.push(next as u16);
    }
}
