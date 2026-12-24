//! Vectors, matrices and shapes: what the page builds its models and
//! places them with. Everything is `f32` in a fixed order, with `libm` for
//! the sine, cosine and square root, so that every machine gets the same
//! numbers (SPEC §2, principle 5).

use vy_sdk::m3::Model;

pub(crate) use vy_sdk::asset::{mul, IDENTITY, M34};

pub(crate) type V3 = [f32; 3];

pub(crate) const PI: f32 = core::f32::consts::PI;
pub(crate) const TAU: f32 = core::f32::consts::TAU;

pub(crate) fn sin(x: f32) -> f32 {
    libm::sinf(x)
}

pub(crate) fn cos(x: f32) -> f32 {
    libm::cosf(x)
}

pub(crate) fn sqrt(x: f32) -> f32 {
    libm::sqrtf(x)
}

pub(crate) fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn length(a: V3) -> f32 {
    sqrt(dot(a, a))
}

/// `a` of length 1, or `a` itself when it has none.
pub(crate) fn unit(a: V3) -> V3 {
    let l = length(a);
    if l > 0.0 {
        scale(a, 1.0 / l)
    } else {
        a
    }
}

pub(crate) fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}

/// `m · (p, 1)`.
pub(crate) fn apply(m: &M34, p: V3) -> V3 {
    [
        m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
        m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
        m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11],
    ]
}

/// The matrix whose columns are `x`, `y` and `z` and that moves the
/// origin to `at`.
pub(crate) fn columns(x: V3, y: V3, z: V3, at: V3) -> M34 {
    [
        x[0], y[0], z[0], at[0], x[1], y[1], z[1], at[1], x[2], y[2], z[2], at[2],
    ]
}

/// A turn of `a` radians about y (from +z towards +x), then a move to
/// `at`.
pub(crate) fn place(at: V3, a: f32) -> M34 {
    let (s, c) = (sin(a), cos(a));
    columns([c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c], at)
}

/// World to eye for an eye at `eye` looking at `target`: the eye's x is
/// right, y up and z along the line of sight (SPEC-D.6.1).
pub(crate) fn look(eye: V3, target: V3) -> M34 {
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

/// A hash of three numbers in 0–1, for sparks that fly the same way in
/// every run.
pub(crate) fn chance(a: u32, b: u32, k: u32) -> f32 {
    let mut v =
        a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    (v & 0xFFFF) as f32 / 65_535.0
}

/// A box from `lo` to `hi` with flat faces, its image laid `tex` times a
/// metre along each face.
pub(crate) fn cuboid(m: &mut Model, lo: V3, hi: V3, rgb: [u8; 3], tex: f32) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let faces: [(V3, [V3; 4]); 6] = [
        (
            [1.0, 0.0, 0.0],
            [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        ),
        (
            [-1.0, 0.0, 0.0],
            [[x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]],
        ),
        (
            [0.0, 1.0, 0.0],
            [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        ),
        (
            [0.0, -1.0, 0.0],
            [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
        ),
        (
            [0.0, 0.0, 1.0],
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        ),
        (
            [0.0, 0.0, -1.0],
            [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
        ),
    ];
    for (n, quad) in faces {
        // The face's own two directions, for its image coordinates.
        let (du, dv) = (sub(quad[3], quad[0]), sub(quad[1], quad[0]));
        let (lu, lv) = (length(du), length(dv));
        let uv = [[0.0, lv], [0.0, 0.0], [lu, 0.0], [lu, lv]];
        let v: [u16; 4] = core::array::from_fn(|i| {
            m.vertex(quad[i], n, [uv[i][0] * tex, uv[i][1] * tex], rgb)
                .unwrap_or(0)
        });
        m.triangle(v[0], v[1], v[2]);
        m.triangle(v[0], v[2], v[3]);
    }
}

/// A house's four walls from `lo` to `hi`, without top or bottom (the
/// roof covers it), each with a painted front once from the ground to the
/// eaves and as many times across as keeps it near `aspect` (its width
/// over its height): a row of house fronts.
pub(crate) fn front(m: &mut Model, lo: V3, hi: V3, aspect: f32, rgb: [u8; 3]) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let walls: [(V3, [V3; 4]); 4] = [
        (
            [1.0, 0.0, 0.0],
            [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        ),
        (
            [-1.0, 0.0, 0.0],
            [[x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]],
        ),
        (
            [0.0, 0.0, 1.0],
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        ),
        (
            [0.0, 0.0, -1.0],
            [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
        ),
    ];
    for (n, quad) in walls {
        let width = length(sub(quad[3], quad[0]));
        let height = length(sub(quad[1], quad[0]));
        let times = libm::roundf(width / (height * aspect)).max(1.0);
        // The image's top row at the eaves, its bottom at the ground.
        let uv = [[0.0, 1.0], [0.0, 0.0], [times, 0.0], [times, 1.0]];
        let v: [u16; 4] = core::array::from_fn(|i| m.vertex(quad[i], n, uv[i], rgb).unwrap_or(0));
        m.triangle(v[0], v[1], v[2]);
        m.triangle(v[0], v[2], v[3]);
    }
}

/// A body of revolution about y: `rings` of (height, radius, colour),
/// from the bottom up, with `around` sides; its image goes once round and
/// `tex` times a metre up. The ends are closed.
pub(crate) fn lathe(m: &mut Model, at: V3, rings: &[(f32, f32, [u8; 3])], around: u16, tex: f32) {
    let first = m.vertices() as u16;
    for (i, &(y, r, rgb)) in rings.iter().enumerate() {
        // The slope of the side, for the normals.
        let (ya, ra) = if i > 0 {
            (rings[i - 1].0, rings[i - 1].1)
        } else {
            (y, r)
        };
        let (yb, rb) = if i + 1 < rings.len() {
            (rings[i + 1].0, rings[i + 1].1)
        } else {
            (y, r)
        };
        let (dy, dr) = (yb - ya, rb - ra);
        for k in 0..=around {
            let a = TAU * k as f32 / around as f32;
            let (s, c) = (sin(a), cos(a));
            let n = unit([c * dy, -dr, s * dy]);
            m.vertex(
                add(at, [r * c, y, r * s]),
                n,
                [k as f32 / around as f32, y * tex],
                rgb,
            );
        }
    }
    let row = around + 1;
    for i in 0..rings.len() as u16 - 1 {
        for k in 0..around {
            let a = first + i * row + k;
            let (b, c, d) = (a + 1, a + row, a + row + 1);
            m.triangle(a, c, b);
            m.triangle(b, c, d);
        }
    }
    for (i, up) in [(0usize, -1.0f32), (rings.len() - 1, 1.0)] {
        let (y, r, rgb) = rings[i];
        if r <= 0.0 {
            continue;
        }
        let centre = m
            .vertex(add(at, [0.0, y, 0.0]), [0.0, up, 0.0], [0.5, 0.5], rgb)
            .unwrap_or(0);
        for k in 0..around {
            let a = TAU * k as f32 / around as f32;
            let b = TAU * (k + 1) as f32 / around as f32;
            let p = |a: f32| add(at, [r * cos(a), y, r * sin(a)]);
            let va = m.vertex(p(a), [0.0, up, 0.0], [0.5, 0.5], rgb).unwrap_or(0);
            let vb = m.vertex(p(b), [0.0, up, 0.0], [0.5, 0.5], rgb).unwrap_or(0);
            if up > 0.0 {
                m.triangle(va, centre, vb);
            } else {
                m.triangle(vb, centre, va);
            }
        }
    }
}

/// A grid of `nu` x `nv` cells: `point(u, v)` in 0–1 gives each vertex's
/// position, normal, image coordinate and colour.
pub(crate) fn grid(
    m: &mut Model,
    nu: u16,
    nv: u16,
    point: impl Fn(f32, f32) -> (V3, V3, [f32; 2], [u8; 3]),
) {
    let first = m.vertices() as u16;
    for j in 0..=nv {
        for i in 0..=nu {
            let (p, n, uv, rgb) = point(i as f32 / nu as f32, j as f32 / nv as f32);
            m.vertex(p, n, uv, rgb);
        }
    }
    for j in 0..nv {
        for i in 0..nu {
            let a = first + j * (nu + 1) + i;
            let (b, c, d) = (a + 1, a + nu + 1, a + nu + 2);
            m.triangle(a, c, b);
            m.triangle(b, c, d);
        }
    }
}

/// A sphere of radius 1 about the origin.
pub(crate) fn ball(m: &mut Model, rings: u16, around: u16, rgb: [u8; 3]) {
    grid(m, around, rings, |u, v| {
        let (th, ph) = (PI * v, TAU * u);
        let p = [sin(th) * cos(ph), cos(th), sin(th) * sin(ph)];
        (p, p, [u, v], rgb)
    });
}

/// A square of side 1 about the origin in x and y, facing −z.
pub(crate) fn square(m: &mut Model, rgb: [u8; 3]) {
    let n = [0.0, 0.0, -1.0];
    let v: [u16; 4] = core::array::from_fn(|i| {
        let (x, y) = ([-0.5, 0.5, 0.5, -0.5][i], [-0.5, -0.5, 0.5, 0.5][i]);
        m.vertex([x, y, 0.0], n, [x + 0.5, 0.5 - y], rgb)
            .unwrap_or(0)
    });
    m.triangle(v[0], v[1], v[2]);
    m.triangle(v[0], v[2], v[3]);
}
