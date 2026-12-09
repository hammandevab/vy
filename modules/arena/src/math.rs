//! Points and the 3 x 4 matrices the 3D layer places models with.
//!
//! `f32` arithmetic in a fixed order and `libm`'s functions, which are
//! plain Rust: the same world gives the same picture on every machine
//! (SPEC-2.1.5). Only the picture is made of these; where things are is
//! decided in whole numbers by the rules.

/// A point or direction: x to the right, y up, z away from the eye.
pub type V3 = [f32; 3];

/// A matrix of 3 rows and 4 columns, row by row, as `MESH` has it
/// (SPEC-D.5.4): the last column moves.
pub type M34 = [f32; 12];

pub fn sin(v: f32) -> f32 {
    libm::sinf(v)
}

pub fn cos(v: f32) -> f32 {
    libm::cosf(v)
}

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

/// A turn about z: positive turns what points along +x towards +y.
pub fn turn_z(a: f32) -> M34 {
    let (s, c) = (sin(a), cos(a));
    [c, -s, 0.0, 0.0, s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]
}

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn len(a: V3) -> f32 {
    libm::sqrtf(dot(a, a))
}

/// `a` with the length one; `or` when it has no length.
pub fn unit(a: V3, or: V3) -> V3 {
    let l = len(a);
    if l > 1e-6 {
        scale(a, 1.0 / l)
    } else {
        or
    }
}

/// Where `m` takes the point `p`.
pub fn at(m: &M34, p: V3) -> V3 {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
        m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
        m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11],
    ]
}

/// Where `m` takes the direction `d`: turned, not moved.
pub fn turned(m: &M34, d: V3) -> V3 {
    [
        m[0] * d[0] + m[1] * d[1] + m[2] * d[2],
        m[4] * d[0] + m[5] * d[1] + m[6] * d[2],
        m[8] * d[0] + m[9] * d[1] + m[10] * d[2],
    ]
}

/// A limb that hangs from `from` along `down` (of length one): what is
/// built along −y from its joint comes to lie along `down`, its front
/// (+z) as near `front` as that allows.
pub fn limb(from: V3, down: V3, front: V3) -> M34 {
    let y = scale(down, -1.0);
    let z = unit(sub(front, scale(y, dot(front, y))), [0.0, 0.0, 1.0]);
    let x = cross(y, z);
    [
        x[0], y[0], z[0], from[0], x[1], y[1], z[1], from[1], x[2], y[2], z[2], from[2],
    ]
}

/// What turns +z to `n` (a unit long) and moves the origin to `at`: a
/// flat thing in the xy plane laid on a face that faces `n`.
pub fn facing(n: V3, at: V3) -> M34 {
    let up = if n[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let x = unit(cross(up, n), [1.0, 0.0, 0.0]);
    let y = cross(n, x);
    [
        x[0], y[0], n[0], at[0], x[1], y[1], n[1], at[1], x[2], y[2], n[2], at[2],
    ]
}

/// A limb of two parts, `a` and `b` long, from `from` to `to`: where its
/// middle joint is, bent towards `pole`. A reach longer than the limb is
/// a straight limb.
pub fn joint(from: V3, to: V3, a: f32, b: f32, pole: V3) -> V3 {
    let v = sub(to, from);
    let d = len(v).clamp(1e-4, a + b - 1e-4);
    let dir = unit(v, [0.0, -1.0, 0.0]);
    // Along the reach to under the joint, and out to it.
    let along = (a * a - b * b + d * d) / (2.0 * d);
    let out = libm::sqrtf((a * a - along * along).max(0.0));
    let side = unit(sub(pole, scale(dir, dot(pole, dir))), [0.0, 0.0, 1.0]);
    add(from, add(scale(dir, along), scale(side, out)))
}
