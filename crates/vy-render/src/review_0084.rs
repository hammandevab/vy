//! Granskning 0084 (motor 2, ABI 1.6, SPEC bilaga I): tests the reviewer
//! wrote, each named for the finding on `docs/reviews/0084-motor-2.md` it
//! shows, or for what it confirms. They test the code as it is. The
//! formulas are worked out here in `f64` straight from the sentences of
//! SPEC-I.3.1 to SPEC-I.3.8, not from the reference; where the reference
//! is only an input (the pass's depths, to try the shadow in corners on
//! its own), the comment says so.

use std::time::Instant;

use vy_dl::{Grade, Look, Mesh, Op, Relief, Scene, Shade};

use crate::scene3d::{charge, draw, finished, layer, occlusion, shafts, sharpened, Depths};
use crate::{ImageCache, Model, RgbaImage};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The logical window: 64 x 48, the line of sight through (32, 24).
const LOGICAL: (f64, f64) = (64.0, 48.0);

/// An eye at the origin along +z, focal 40, a sun from above and behind,
/// or ahead of the eye when `ahead`.
fn eye(ahead: bool) -> Scene {
    Scene {
        view: IDENTITY,
        focal: 40.0,
        centre: [32.0, 24.0],
        near: 0.5,
        far: 100.0,
        // Ahead, the sun's point in the window is not on a pixel's edge:
        // at (0.25, 0.3, 1) it is (42, 12), and a step of the shafts that
        // lands on an edge falls on either side of it (see the review).
        sun_dir: if ahead {
            [0.2537, 0.3121, 1.0]
        } else {
            [0.3, 0.8, -0.4]
        },
        sun: [1.0; 3],
        sky: [0.4; 3],
        ground: [0.2; 3],
        fog: [0.0; 3],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 6.0],
        shadow_radius: 12.0,
        shadow_reach: 30.0,
        clear: [0.0; 3],
    }
}

fn quad(corners: [[f32; 3]; 4], n: [f32; 3]) -> Model {
    Model {
        positions: corners.to_vec(),
        normals: vec![n; 4],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        colors: vec![[255; 3]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    }
}

/// A corner of a room: a floor at y = -1, a back wall at z = 8, a side
/// wall at x = -2, and a small panel at z = 5 whose normal points away
/// from the eye (the pass turns it towards the eye, SPEC-I.3.1).
fn room() -> Vec<Model> {
    vec![
        quad(
            [
                [-10.0, -1.0, 1.0],
                [10.0, -1.0, 1.0],
                [10.0, -1.0, 30.0],
                [-10.0, -1.0, 30.0],
            ],
            [0.0, 1.0, 0.0],
        ),
        quad(
            [
                [-3.0, -1.0, 8.0],
                [3.0, -1.0, 8.0],
                [3.0, 2.0, 8.0],
                [-3.0, 2.0, 8.0],
            ],
            [0.0, 0.0, -1.0],
        ),
        quad(
            [
                [-2.0, -1.0, 4.0],
                [-2.0, -1.0, 8.0],
                [-2.0, 2.0, 8.0],
                [-2.0, 2.0, 4.0],
            ],
            [1.0, 0.0, 0.0],
        ),
        quad(
            [
                [1.0, 0.0, 5.0],
                [2.0, 0.0, 5.0],
                [2.0, 1.0, 5.0],
                [1.0, 1.0, 5.0],
            ],
            [0.0, 0.0, 1.0],
        ),
    ]
}

fn lit(model: u32) -> Mesh {
    Mesh {
        model,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: 0b110,
    }
}

fn plain() -> Look {
    Look {
        exposure: 1.0,
        bloom: 0.0,
        bloom_from: 1.0,
        haze: 0.0,
    }
}

fn cache(models: Vec<Model>, images: Vec<RgbaImage>) -> ImageCache {
    let mut cache = ImageCache::empty(images.len());
    for m in models {
        cache.models.add(m).unwrap();
    }
    for (i, img) in images.into_iter().enumerate() {
        assert!(cache.set_decoded(i as u16 + 1, img));
    }
    cache
}

/// The room's ops: its four meshes, a LOOK and `shade`.
fn room_ops(sc: Scene, shade: Shade) -> Vec<Op> {
    let mut ops = vec![Op::Scene(sc)];
    for m in 1..=4 {
        ops.push(Op::Mesh(lit(m)));
    }
    ops.push(Op::Look(plain()));
    ops.push(Op::Shade(shade));
    ops
}

/// What the pass (SPEC-I.3.1) should find at pixel `(x, y)` of the room at
/// scale `s`, worked out with the ray: the depth and the normal turned
/// towards the eye, `None` for no surface; and whether the pixel's centre
/// lies so near an edge that either answer is right.
fn room_surface(x: usize, y: usize, s: f64) -> (Option<(f64, [f64; 3])>, bool) {
    let (f, cx, cy) = (40.0, 32.0, 24.0);
    let d = [
        ((x as f64 + 0.5) / s - cx) / f,
        (cy - (y as f64 + 0.5) / s) / f,
        1.0,
    ];
    let eps = 2e-3;
    let mut near_edge = false;
    let mut inside = |v: f64, lo: f64, hi: f64| {
        if (v - lo).abs() < eps || (v - hi).abs() < eps {
            near_edge = true;
        }
        v >= lo && v <= hi
    };
    let mut hits: Vec<(f64, [f64; 3])> = Vec::new();
    if d[1] < 0.0 {
        let t = -1.0 / d[1];
        if inside(t * d[0], -10.0, 10.0) && inside(t, 1.0, 30.0) {
            hits.push((t, [0.0, 1.0, 0.0]));
        }
    }
    {
        let t = 8.0;
        if inside(t * d[0], -3.0, 3.0) && inside(t * d[1], -1.0, 2.0) {
            hits.push((t, [0.0, 0.0, -1.0]));
        }
    }
    if d[0] < 0.0 {
        let t = -2.0 / d[0];
        if inside(t, 4.0, 8.0) && inside(t * d[1], -1.0, 2.0) {
            hits.push((t, [1.0, 0.0, 0.0]));
        }
    }
    {
        let t = 5.0;
        if inside(t * d[0], 1.0, 2.0) && inside(t * d[1], 0.0, 1.0) {
            // Its normal (0, 0, 1) points away from the eye: N · P > 0.
            hits.push((t, [0.0, 0.0, -1.0]));
        }
    }
    hits.retain(|h| h.0 >= 0.5 && h.0 <= 100.0);
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    if hits.len() >= 2 && (hits[1].0 - hits[0].0).abs() < 1e-3 {
        near_edge = true;
    }
    (hits.first().copied(), near_edge)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normed(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 {
        v.map(|c| c / l)
    } else {
        v
    }
}

/// SPEC-I.3.2 and SPEC-I.3.3 in `f64`, on the depths and normals `z` and
/// `n` of a pass: the smoothed shadow in corners of every pixel.
#[allow(clippy::too_many_arguments)]
fn corners_by_the_sentence(
    z: &[f64],
    n: &[[f64; 3]],
    sc: &Scene,
    w: usize,
    h: usize,
    s: f64,
    radius: f64,
    strength: f64,
) -> Vec<f64> {
    const ORDER: [u32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    let (f, cx, cy) = (
        f64::from(sc.focal),
        f64::from(sc.centre[0]),
        f64::from(sc.centre[1]),
    );
    let mut a = vec![1.0f64; w * h];
    for y in 0..h {
        for x in 0..w {
            let zz = z[y * w + x];
            if !zz.is_finite() {
                continue;
            }
            // Within r = min(ao_radius, z / 4) (SPEC-I.3.2 after granskning
            // 0084).
            let radius = radius.min(zz / 4.0);
            let p = [
                ((x as f64 + 0.5) / s - cx) * zz / f,
                (cy - (y as f64 + 0.5) / s) * zz / f,
                zz,
            ];
            let nn = n[y * w + x];
            let axis = if nn[1].abs() < 0.9 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let t = normed(cross(axis, nn));
            let b = cross(nn, t);
            let phi = std::f64::consts::TAU * f64::from(ORDER[4 * (y % 4) + (x % 4)]) / 16.0;
            let t2: [f64; 3] = core::array::from_fn(|i| t[i] * phi.cos() + b[i] * phi.sin());
            let b2 = cross(nn, t2);
            let mut hidden = 0;
            for i in 0..16 {
                let q = (i as f64 + 0.5) / 16.0;
                let al = 2.399963 * i as f64;
                let d = [q.sqrt() * al.cos(), q.sqrt() * al.sin(), (1.0 - q).sqrt()];
                let k = ((5 * i) % 16) as f64 + 0.5;
                let l = 0.1 + 0.9 * (k / 16.0) * (k / 16.0);
                let pt: [f64; 3] = core::array::from_fn(|c| {
                    p[c] + radius * l * (d[0] * t2[c] + d[1] * b2[c] + d[2] * nn[c])
                });
                if pt[2] < f64::from(sc.near) {
                    continue;
                }
                let xx = s * (cx + f * pt[0] / pt[2]);
                let yy = s * (cy - f * pt[1] / pt[2]);
                if !(xx >= 0.0 && yy >= 0.0 && xx < w as f64 && yy < h as f64) {
                    continue;
                }
                let zq = z[yy.floor() as usize * w + xx.floor() as usize];
                if zq.is_finite() && pt[2] - zq > radius / 50.0 && zz - zq < radius {
                    hidden += 1;
                }
            }
            a[y * w + x] = 1.0 - strength * f64::from(hidden) / 16.0;
        }
    }
    // SPEC-I.3.3.
    let mut out = vec![1.0f64; w * h];
    for y in 0..h {
        for x in 0..w {
            let zz = z[y * w + x];
            if !zz.is_finite() {
                continue;
            }
            let (mut sum, mut count) = (0.0, 0.0);
            for j in -1i64..=2 {
                for i in -1i64..=2 {
                    let (xx, yy) = (x as i64 + i, y as i64 + j);
                    if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
                        continue;
                    }
                    let zq = z[yy as usize * w + xx as usize];
                    if zq.is_finite() && (zq - zz).abs() <= zz / 16.0 {
                        sum += a[yy as usize * w + xx as usize];
                        count += 1.0;
                    }
                }
            }
            out[y * w + x] = sum / count;
        }
    }
    out
}

/// SPEC-I.3.1 to SPEC-I.3.3: at scales 1 and 1.5 the pass holds, at every
/// pixel whose centre is not on an edge, the depth and the normal (turned
/// towards the eye) the ray gives; and the shadow in corners worked out
/// from the sentences on the pass's depths is the reference's.
#[test]
fn review_0084_the_pass_and_the_corners_are_the_sentences() {
    for s in [1.0f32, 1.5] {
        let (w, h) = (
            (LOGICAL.0 * f64::from(s)) as usize,
            (LOGICAL.1 * f64::from(s)) as usize,
        );
        let images = cache(room(), Vec::new());
        let shade = Shade {
            ao_radius: 1.0,
            ao_strength: 1.0,
            soft: 0,
            sharp: 1,
            shafts: 0.0,
        };
        let ops = room_ops(eye(false), shade);
        let layer = layer(&ops, &images).expect("a layer");
        let dp = Depths::draw(&layer.meshes, layer.scene, w, h, s, Some(&layer));
        // The pass against the ray.
        let (mut checked, mut wrong) = (0, Vec::new());
        for y in 0..h {
            for x in 0..w {
                let (want, edge) = room_surface(x, y, f64::from(s));
                if edge {
                    continue;
                }
                checked += 1;
                let px = y * w + x;
                let got = dp.z[px];
                match want {
                    None if got.is_infinite() => {}
                    Some((z, n))
                        if (f64::from(got) - z).abs() <= 1e-4 * z
                            && (0..3).all(|i| (f64::from(dp.n[px][i]) - n[i]).abs() < 1e-5) => {}
                    _ => wrong.push((x, y, want, got, dp.n[px])),
                }
            }
        }
        assert!(checked > w * h * 9 / 10, "{checked}");
        assert!(
            wrong.is_empty(),
            "scale {s}: {:?}",
            &wrong[..wrong.len().min(5)]
        );

        // The corners from the sentences, on the pass's depths.
        let z: Vec<f64> =
            dp.z.iter()
                .map(|&v| {
                    if v.is_finite() {
                        f64::from(v)
                    } else {
                        f64::INFINITY
                    }
                })
                .collect();
        let n: Vec<[f64; 3]> = dp.n.iter().map(|v| v.map(f64::from)).collect();
        let want = corners_by_the_sentence(&z, &n, layer.scene, w, h, f64::from(s), 1.0, 1.0);
        let got = occlusion(&dp, layer.scene, w, h, s, 1.0, 1.0);
        let off = want
            .iter()
            .zip(&got)
            .filter(|(a, b)| (**a - f64::from(**b)).abs() > 1e-4)
            .count();
        let most = want
            .iter()
            .zip(&got)
            .map(|(a, b)| (a - f64::from(*b)).abs())
            .fold(0.0, f64::max);
        // Measured: none off, the most 3e-8. A point that could fall on the
        // other side of a comparison in `f32` moves a pixel by 1/16 before
        // smoothing and 1/256 or so after.
        assert!(
            off * 200 <= w * h && most <= 1.0 / 16.0,
            "scale {s}: {off} off, most {most}"
        );
        // And the corners are there: the floor by the back wall is darker
        // than the floor in the open.
        let at = |x: usize, y: usize| got[y * w + x];
        let corner = (0..w * h)
            .filter(|&p| z[p].is_finite() && got[p] < 0.9)
            .count();
        assert!(
            corner > 0 && at(w - 1, h - 1) > 0.95,
            "{corner} {}",
            at(w - 1, h - 1)
        );
    }
}

/// SPEC-I.3.7 in `f64` on the pass's depths: the shafts of every pixel,
/// before the exposure, `shafts` and the sun.
fn shafts_by_the_sentence(z: &[f32], sc: &Scene, w: usize, h: usize, s: f64) -> Vec<f64> {
    let (f, cx, cy) = (
        f64::from(sc.focal),
        f64::from(sc.centre[0]),
        f64::from(sc.centre[1]),
    );
    let l = normed(sc.sun_dir.map(f64::from));
    let q = [s * (cx + f * l[0] / l[2]), s * (cy - f * l[1] / l[2])];
    let m = |x: f64, y: f64| -> f64 {
        if !(x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64) {
            return 0.0;
        }
        let (px, py) = (x.floor() as usize, y.floor() as usize);
        if z[py * w + px].is_finite() {
            return 0.0;
        }
        let v = normed([
            ((px as f64 + 0.5) / s - cx) / f,
            (cy - (py as f64 + 0.5) / s) / f,
            1.0,
        ]);
        (v[0] * l[0] + v[1] * l[1] + v[2] * l[2]).max(0.0).powi(128)
    };
    let mut out = vec![0.0; w * h];
    for y in 0..h {
        for x in 0..w {
            let c = [x as f64 + 0.5, y as f64 + 0.5];
            let sum: f64 = (0..32)
                .map(|i| {
                    let t = f64::from(i) / 40.0;
                    0.96f64.powi(i) * m(c[0] + (q[0] - c[0]) * t, c[1] + (q[1] - c[1]) * t)
                })
                .sum();
            out[y * w + x] = sum / 32.0;
        }
    }
    out
}

/// SPEC-I.3.7: with the sun ahead of the eye, the reference's shafts are
/// the sentence's, at scales 1 and 1.5.
#[test]
fn review_0084_the_shafts_are_the_sentence() {
    for s in [1.0f32, 1.5] {
        let (w, h) = (
            (LOGICAL.0 * f64::from(s)) as usize,
            (LOGICAL.1 * f64::from(s)) as usize,
        );
        let images = cache(room(), Vec::new());
        let shade = Shade {
            ao_radius: 1.0,
            ao_strength: 0.0,
            soft: 0,
            sharp: 1,
            shafts: 1.0,
        };
        let ops = room_ops(eye(true), shade);
        let layer = layer(&ops, &images).expect("a layer");
        let dp = Depths::draw(&layer.meshes, layer.scene, w, h, s, Some(&layer));
        let got = shafts(&dp, layer.scene, w, h, s).expect("the sun is ahead");
        let want = shafts_by_the_sentence(&dp.z, layer.scene, w, h, f64::from(s));
        let most = want.iter().map(|v| v.abs()).fold(0.0, f64::max);
        assert!(most > 0.01, "the shafts are there: {most}");
        let off = want
            .iter()
            .zip(&got)
            .filter(|(a, b)| (**a - f64::from(**b)).abs() > 1e-4 * most.max(1e-3))
            .count();
        let worst = want
            .iter()
            .zip(&got)
            .enumerate()
            .map(|(p, (a, b))| ((a - f64::from(*b)).abs(), p, *a, *b))
            .fold((0.0, 0, 0.0, 0.0f32), |m, v| if v.0 > m.0 { v } else { m });
        assert!(
            off * 200 <= w * h,
            "scale {s}: {off} of {} off, the worst {worst:?}",
            w * h
        );
    }
}

/// SPEC-H.3.5 and SPEC-I.3.8 in `f64`: the picture's colour and its
/// sharpening, from the curve's input `q` of every pixel to the bytes.
fn grade_by_the_sentence(q: &[[f64; 3]], g: &Grade, w: usize, h: usize) -> Vec<[u8; 3]> {
    let curve = |x: f64| {
        let x = x.max(0.0);
        (x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
    };
    let srgb = |y: f64| {
        if y <= 0.003_130_8 {
            12.92 * y
        } else {
            1.055 * y.powf(1.0 / 2.4) - 0.055
        }
    };
    let (sat, con, warm, vig) = (
        f64::from(g.saturation),
        f64::from(g.contrast),
        f64::from(g.warmth),
        f64::from(g.vignette),
    );
    let (hw, hh) = (w as f64 / 2.0, h as f64 / 2.0);
    let s: Vec<[f64; 3]> = (0..w * h)
        .map(|p| {
            let (x, y) = ((p % w) as f64, (p / w) as f64);
            let mut c = q[p].map(curve);
            c[0] *= 1.0 + 0.1 * warm;
            c[2] *= 1.0 - 0.1 * warm;
            let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            let dark =
                1.0 - vig * ((x + 0.5 - hw).powi(2) + (y + 0.5 - hh).powi(2)) / (hw * hw + hh * hh);
            c.map(|v| {
                let v = (lum + sat * (v - lum)).clamp(0.0, 1.0);
                (0.5 + con * (srgb(v) - 0.5)) * dark
            })
        })
        .collect();
    let at = |x: i64, y: i64| {
        s[(y.clamp(0, h as i64 - 1) as usize) * w + x.clamp(0, w as i64 - 1) as usize]
    };
    let k = f64::from(g.sharpen);
    (0..w * h)
        .map(|p| {
            let (x, y) = ((p % w) as i64, (p / w) as i64);
            core::array::from_fn(|c| {
                let m =
                    (at(x - 1, y)[c] + at(x + 1, y)[c] + at(x, y - 1)[c] + at(x, y + 1)[c]) / 4.0;
                let v = (s[p][c] + k * (s[p][c] - m)).clamp(0.0, 1.0);
                (v * 255.0 + 0.5).floor() as u8
            })
        })
        .collect()
}

/// SPEC-I.3.8: the reference's colour and sharpening are the sentence's,
/// within one level, for light from none to past a half float, with the
/// strongest values the call allows (contrast 2 takes `s` outside 0–1
/// before the sharpening, which holds it to 0–1 only at the end).
#[test]
fn review_0084_the_picture_is_finished_as_the_sentence_says() {
    let (w, h) = (37usize, 23usize);
    // Light from none to 70 000, by a fixed sequence.
    let mut seed = 0x9e37_79b9u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let q: Vec<[f32; 3]> = (0..w * h)
        .map(|_| {
            core::array::from_fn(|_| match next() % 8 {
                0 => 0.0,
                1 => 70_000.0,
                k => (next() % 10_000) as f32 / 10_000.0 * k as f32 * 0.4,
            })
        })
        .collect();
    for g in [
        Grade {
            saturation: 1.1,
            contrast: 1.08,
            warmth: 0.2,
            vignette: 0.22,
            sharpen: 0.35,
        },
        Grade {
            saturation: 2.0,
            contrast: 2.0,
            warmth: -1.0,
            vignette: 1.0,
            sharpen: 1.0,
        },
        Grade {
            saturation: 0.0,
            contrast: 0.5,
            warmth: 1.0,
            vignette: 0.0,
            sharpen: 0.0,
        },
    ] {
        let done: Vec<[f32; 3]> = (0..w * h)
            .map(|p| finished(q[p], &g, p % w, p / w, w, h))
            .collect();
        let got = sharpened(&done, g.sharpen, w, h);
        let want = grade_by_the_sentence(
            &q.iter().map(|c| c.map(f64::from)).collect::<Vec<_>>(),
            &g,
            w,
            h,
        );
        let worst = got
            .iter()
            .zip(&want)
            .flat_map(|(a, b)| (0..3).map(move |c| a[c].abs_diff(b[c])))
            .max()
            .unwrap();
        assert!(worst <= 1, "{g:?}: {worst} levels");
    }
}

/// A floor of 256 x 256 texels, tiled, seen from 1.6 m up and far along
/// +z, so that its image is drawn out more the farther it is; it receives
/// the sun's shadow, and a post casts one on it. With `shade`, and a
/// `RELIEF` of the floor's image when `relief`.
fn floor_ops(shade: Option<Shade>, relief: bool) -> (Vec<Op>, ImageCache) {
    let side = 256u32;
    let mut img = RgbaImage::new(side, side);
    for (i, px) in img.data.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % side, i as u32 / side);
        let v = if (x / 8 + y / 8) % 2 == 0 { 200 } else { 40 };
        px.copy_from_slice(&[v, v, v, (x * 7 + y * 3) as u8]);
    }
    let floor = Model {
        positions: vec![
            [-40.0, -1.6, 0.6],
            [40.0, -1.6, 0.6],
            [40.0, -1.6, 90.0],
            [-40.0, -1.6, 90.0],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0], [40.0, 0.0], [40.0, 45.0], [0.0, 45.0]],
        colors: vec![[255; 3]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    };
    let post = quad(
        [
            [-0.5, -1.6, 6.0],
            [0.5, -1.6, 6.0],
            [0.5, 3.0, 6.0],
            [-0.5, 3.0, 6.0],
        ],
        [0.0, 0.0, -1.0],
    );
    let images = cache(vec![floor, post], vec![img]);
    let mut sc = eye(false);
    sc.far = 120.0;
    sc.shadow_centre = [0.0, -1.6, 20.0];
    sc.shadow_radius = 30.0;
    sc.shadow_reach = 60.0;
    let mut floor = lit(1);
    floor.image = 1;
    let mut ops = vec![Op::Scene(sc), Op::Mesh(floor), Op::Mesh(lit(2))];
    ops.push(Op::Look(plain()));
    if let Some(sh) = shade {
        ops.push(Op::Shade(sh));
    }
    if relief {
        ops.push(Op::Relief(Relief {
            image: 1,
            depth: 0.05,
        }));
    }
    (ops, images)
}

/// The least of `runs` times of `f`, in seconds.
fn least_time(runs: usize, mut f: impl FnMut()) -> f64 {
    (0..runs)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64()
        })
        .fold(f64::INFINITY, f64::min)
}

/// Fynd 3 (SPEC-9.3.3, SPEC-I.2.7, hotanalysen punkt 3): the client's
/// measure does not follow the work of appendix I. `soft`, `sharp` and a
/// `RELIEF` cost nothing per pixel, but each makes every pixel already
/// paid for dearer: the same floor with `soft` 4, `sharp` 16 and a relief
/// is charged 64 units more than with `soft` 0 and `sharp` 1, and the
/// reference takes 2.5 to 2.7 times as long to draw it (measured: 41 and
/// 103 to 108 ms at 640 x 400). And the shadow in corners with the shafts are charged a
/// unit a pixel and the pass, about 4 % more units than the layer without
/// a `SHADE`, for some 40 to 55 % more time: a unit of theirs takes ten
/// to thirteen times a unit of the rest. Timed with the reference in this
/// process; run with `--release -- --ignored`.
#[test]
#[ignore = "granskning 0084, fynd 3"]
fn review_0084_the_measure_does_not_follow_the_work_of_appendix_i() {
    let (w, h, s) = (640u32, 400u32, 1.0f32);
    let budget = u64::from(w * h) * 64;
    let mild = Shade {
        ao_radius: 1.0,
        ao_strength: 0.0,
        soft: 0,
        sharp: 1,
        shafts: 0.0,
    };
    let hard = Shade {
        soft: 4,
        sharp: 16,
        ..mild
    };
    let full = Shade {
        ao_strength: 1.0,
        shafts: 4.0,
        ..mild
    };
    let mut rows = Vec::new();
    for (what, shade, relief) in [
        ("none", None, false),
        ("mild", Some(mild), false),
        ("hard", Some(hard), true),
        ("corners and shafts", Some(full), false),
    ] {
        let (ops, images) = floor_ops(shade, relief);
        let layer = layer(&ops, &images).expect("a layer");
        let c = charge(&layer, w, h, s, budget);
        assert_eq!(c.cut, None);
        let t = least_time(3, || {
            std::hint::black_box(draw(&layer, w, h, s, c.meshes));
        });
        rows.push((what, c.units, t));
    }
    eprintln!("{rows:?}");
    let (_, none_units, none_t) = rows[0];
    let (_, mild_units, mild_t) = rows[1];
    let (_, hard_units, hard_t) = rows[2];
    let (_, full_units, full_t) = rows[3];
    // The measure: soft 4, sharp 16 and a relief cost the RELIEF's op.
    assert_eq!(hard_units, mild_units + crate::raster::OP_UNITS);
    // The time: fails today, at 2.5 to 2.7 times.
    assert!(
        hard_t <= 1.25 * mild_t,
        "soft 4, sharp 16 and a relief: {:.2} times the time for the same units",
        hard_t / mild_t
    );
    // The corners and the shafts against the rest: fails today, at ten
    // to thirteen times.
    let per_unit = none_t / none_units as f64;
    let added = (full_t - none_t) / (full_units - none_units) as f64;
    assert!(
        added <= 2.0 * per_unit,
        "a unit of the corners and shafts takes {:.1} times a unit of the rest",
        added / per_unit
    );
}

/// Fynd 2 (SPEC-I.3.1, SPEC-I.3.2): `N` is `R · n`, not normed, and
/// SPEC-D.6.1 lets `view` be any finite matrix. With `view` the same eye
/// at half the scale (and `near`, `far` and `ao_radius` halved with it)
/// every point, depth and pixel of the pass is the same picture at half
/// the size, but the shadow in corners is not: `N` is half as long, so the
/// points round a pixel lie half as far along the normal, and on the floor
/// `|N.y| = 0.5 < 0.9` picks `A = (0, 1, 0)`, parallel to `N`, and `T` is
/// the zero vector (on a GPU, `normalize` of it is undefined). The
/// reference follows the sentences in both, so this is the text's: with
/// `N` normed the two would be one picture. Measured here: 315 of 3 072
/// pixels more than 1/32 apart. On the GPU (Mesa) the zero `T` is not a
/// number and every point is passed over: the GPU and the reference then
/// part by more than SPEC-11.3.3 allows, 0.627 % of the pixels more than
/// 16 off (`crates/vy-3dfall/src/motor2.rs`, run by `vy-shell`'s `tests/gl.rs`).
#[test]
fn review_0084_the_corners_change_with_the_scale_of_the_view() {
    let (w, h, s) = (64usize, 48usize, 1.0f32);
    let images = cache(room(), Vec::new());
    let shade = |r: f32| Shade {
        ao_radius: r,
        ao_strength: 1.0,
        soft: 0,
        sharp: 1,
        shafts: 0.0,
    };
    let whole = eye(false);
    let mut half = whole;
    for (i, v) in half.view.iter_mut().enumerate() {
        if i % 4 != 3 {
            *v *= 0.5;
        }
    }
    half.near *= 0.5;
    half.far *= 0.5;
    let mut got = Vec::new();
    for (sc, r) in [(whole, 1.0f32), (half, 0.5)] {
        let ops = room_ops(sc, shade(r));
        let layer = layer(&ops, &images).expect("a layer");
        let dp = Depths::draw(&layer.meshes, layer.scene, w, h, s, Some(&layer));
        let a = occlusion(&dp, layer.scene, w, h, s, r, 1.0);
        // The reference is the sentence in both.
        let z: Vec<f64> =
            dp.z.iter()
                .map(|&v| {
                    if v.is_finite() {
                        f64::from(v)
                    } else {
                        f64::INFINITY
                    }
                })
                .collect();
        let n: Vec<[f64; 3]> = dp.n.iter().map(|v| v.map(f64::from)).collect();
        let want = corners_by_the_sentence(&z, &n, layer.scene, w, h, 1.0, f64::from(r), 1.0);
        let off = want
            .iter()
            .zip(&a)
            .filter(|(x, y)| (**x - f64::from(**y)).abs() > 1e-4)
            .count();
        assert!(off * 100 <= w * h, "{off} off the sentence");
        // The pass itself is the same picture at half the depth.
        got.push((dp.z.clone(), a));
    }
    let (zw, aw) = &got[0];
    let (zh, ah) = &got[1];
    assert!(zw
        .iter()
        .zip(zh)
        .all(|(a, b)| (a.is_infinite() && b.is_infinite()) || (a * 0.5 - b).abs() <= 1e-4 * a));
    let differ = aw
        .iter()
        .zip(ah)
        .filter(|(a, b)| (**a - **b).abs() > 1.0 / 32.0)
        .count();
    assert_eq!(differ, 0, "{differ} of {} pixels darker or lighter", w * h);
}

/// Fynd 5: the threat analysis was written before `sharpen` came into
/// `GRADE` (the `spec:` commit 866ab15) and was not brought up to date:
/// it says `GRADE` is 17 bytes, which SPEC-I.2.5, `vy_dl::GRADE_BYTES` and
/// `docs/ABI-1.6.md` give as 21, and its `dl_grade` and its ranges have
/// no `sharpen`. It also names `spec_i_2_6_*` tests in `vy-dl`, which has
/// none.
#[test]
fn review_0084_the_threat_analysis_has_the_grade_of_the_appendix() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let threat = std::fs::read_to_string(root.join("docs/reviews/hotanalys-motor-2.md")).unwrap();
    let spec = std::fs::read_to_string(root.join("SPEC.md")).unwrap();
    assert!(spec.contains(
        "| 0x10 | `GRADE` | saturation, contrast, warmth, vignette, sharpen: f32 | 21 | 1.6 |"
    ));
    assert_eq!(vy_dl::GRADE_BYTES, 21);
    let dl = std::fs::read_to_string(root.join("crates/vy-dl/src/lib.rs")).unwrap();
    let mut wrong = Vec::new();
    if !threat.contains("`GRADE` (0x10, 21 byte)") {
        wrong.push("GRADE is not 21 bytes");
    }
    if !threat.contains("skärp") {
        wrong.push("no sharpen");
    }
    if threat.contains("spec_i_2_6_*` i `vy-dl`") && !dl.contains("fn spec_i_2_6") {
        wrong.push("spec_i_2_6_* in vy-dl, which has none");
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Fynd 6, Arena (not a defect of the code): its `GRADE` on the
/// grass of `bruket` (theme 7: warmth 0.2) takes the blue out. The
/// grass's bytes before the grade, (134, 124, 32) as the golden before
/// motor 2 has them, are the curve's of some light `q`; with Arena's
/// saturation 1.1 the blue falls below 0 and is held there, and the
/// contrast holds every channel under about 9 of 255 at 0. In the golden
/// after it, 45 % of the pixels have no blue at all.
#[test]
fn review_0084_arenas_grade_takes_the_blue_out_of_grass() {
    use crate::scene3d::{graded, tone};
    // The light whose curve is `byte`, by halving.
    let light = |byte: u8| {
        let (mut lo, mut hi) = (0.0f32, 64.0f32);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if tone(mid) < byte {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    };
    let q = [light(134), light(124), light(32)];
    assert_eq!(q.map(tone), [134, 124, 32]);
    let bruket = Grade {
        saturation: 1.1,
        contrast: 1.08,
        warmth: 0.2,
        vignette: 0.22,
        sharpen: 0.35,
    };
    // In the middle of the window, where the vignette is nothing.
    let got = graded(q, &bruket, 50, 50, 101, 101);
    assert_eq!(got[2], 0, "{got:?}");
    assert!(got[0] >= 130 && got[1] >= 115, "{got:?}");
    // And the contrast: 9 of 255 and less are 0.
    let dark = light(9);
    let neutral = Grade {
        saturation: 1.0,
        warmth: 0.0,
        ..bruket
    };
    assert_eq!(graded([dark; 3], &neutral, 50, 50, 101, 101), [0; 3]);
}
