//! Shapes built in the page: boxes, round bodies, sheets and rings, laid
//! into a [`Model`] that is uploaded once ([`crate::m3::upload`]). What an
//! artist has drawn comes in as an asset instead ([`crate::figure`]).
//!
//! A model holds at most 65 536 vertices (SPEC-D.5.1); a vertex past that
//! is not laid, and the model is refused when it is uploaded.

use crate::m3::Model;
use crate::math::{cos, sin};
use crate::space::{add, length, sub, unit, PI, TAU, V3};

/// A box from `lo` to `hi` with flat faces, its image laid `tex` times a
/// metre along each face.
pub fn cuboid(m: &mut Model, lo: V3, hi: V3, rgb: [u8; 3], tex: f32) {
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

/// A body of revolution about y: `rings` of (height, radius, colour),
/// from the bottom up, with `around` sides; its image goes once round and
/// `tex` times a metre up. The ends are closed. Fewer than two rings are
/// nothing.
pub fn lathe(m: &mut Model, at: V3, rings: &[(f32, f32, [u8; 3])], around: u16, tex: f32) {
    if rings.len() < 2 || around == 0 {
        return;
    }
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

/// A sheet of `nu` x `nv` cells, at least one: `point(u, v)` in 0–1 gives
/// each vertex's position, normal, image coordinate and colour. A ground
/// with hills, a sail, a wall round a ring.
pub fn grid(
    m: &mut Model,
    nu: u16,
    nv: u16,
    point: impl Fn(f32, f32) -> (V3, V3, [f32; 2], [u8; 3]),
) {
    let (nu, nv) = (nu.max(1), nv.max(1));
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
pub fn ball(m: &mut Model, rings: u16, around: u16, rgb: [u8; 3]) {
    grid(m, around, rings, |u, v| {
        let (th, ph) = (PI * v, TAU * u);
        let p = [sin(th) * cos(ph), cos(th), sin(th) * sin(ph)];
        (p, p, [u, v], rgb)
    });
}

/// A square of side 1 about the origin in x and y, facing −z.
pub fn square(m: &mut Model, rgb: [u8; 3]) {
    let n = [0.0, 0.0, -1.0];
    let v: [u16; 4] = core::array::from_fn(|i| {
        let (x, y) = ([-0.5, 0.5, 0.5, -0.5][i], [-0.5, -0.5, 0.5, 0.5][i]);
        m.vertex([x, y, 0.0], n, [x + 0.5, 0.5 - y], rgb)
            .unwrap_or(0)
    });
    m.triangle(v[0], v[1], v[2]);
    m.triangle(v[0], v[2], v[3]);
}

/// A flat ring about the origin on the ground, facing up, from `inner` out
/// to 1 and from the turn `from` round to `to` (0 at +z, towards +x, as
/// [`crate::space::ahead`]): a whole ring, a disc with `inner` 0, or a fan.
pub fn ring(m: &mut Model, inner: f32, from: f32, to: f32, around: u16, rgb: [u8; 3]) {
    let first = m.vertices() as u16;
    for i in 0..=around {
        let a = from + (to - from) * f32::from(i) / f32::from(around.max(1));
        for r in [inner, 1.0] {
            let p = [r * sin(a), 0.0, r * cos(a)];
            let uv = [0.5 + 0.5 * p[0], 0.5 - 0.5 * p[2]];
            m.vertex(p, [0.0, 1.0, 0.0], uv, rgb);
        }
    }
    for i in 0..around {
        let a = first + 2 * i;
        m.triangle(a, a + 1, a + 3);
        m.triangle(a, a + 3, a + 2);
    }
}
