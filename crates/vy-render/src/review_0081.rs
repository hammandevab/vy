//! Granskning 0081 (frysningen av ABI 1.5, SPEC bilaga H): tests the
//! reviewer wrote, each named for the finding on
//! `docs/reviews/0081-frysning-1.5.md` it shows. They test the code as it
//! is; where the code and SPEC.md part, or where the text can be read two
//! ways, the comment says so. The formulas are worked out here in `f64`
//! straight from the sentences, not from the reference.

use vy_dl::{DisplayList, Light, Look, Mesh, Scene};

use crate::raster::render;
use crate::scene3d::{bloom, tone, LINEAR_MOST};
use crate::{ImageCache, Model, RgbaImage, TextEngine};

const SIDE: u32 = 32;

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// An eye at the origin along +z, 32 x 32 at focal 32: at z = 5 a pixel is
/// 5/32 of a metre. No sun, sky, ground or fog, and black `clear`.
fn dark() -> Scene {
    Scene {
        view: IDENTITY,
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.0, 0.0, -1.0],
        sun: [0.0; 3],
        sky: [0.0; 3],
        ground: [0.0; 3],
        fog: [0.0; 3],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 5.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.0; 3],
    }
}

/// A wall at z = 5 over the whole window, facing the eye, in `rgb`.
fn wall(rgb: [u8; 3]) -> Model {
    Model {
        positions: vec![
            [-9.0, -9.0, 5.0],
            [9.0, -9.0, 5.0],
            [9.0, 9.0, 5.0],
            [-9.0, 9.0, 5.0],
        ],
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![rgb; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    }
}

fn lit(gloss: f32) -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss,
        flags: 0,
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

/// The reference's picture of one wall drawn as `mesh`, then `look` and
/// `lights`.
fn picture(
    sc: &Scene,
    rgb: [u8; 3],
    mesh: Mesh,
    look: Option<Look>,
    lights: &[Light],
) -> RgbaImage {
    let mut images = ImageCache::empty(0);
    images.models.add(wall(rgb)).unwrap();
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(sc).unwrap();
    dl.mesh(&mesh, 2, 4).unwrap();
    if let Some(l) = look {
        dl.look(&l).unwrap();
    }
    for l in lights {
        dl.light(l).unwrap();
    }
    dl.end().unwrap();
    render(dl.bytes(), SIDE, SIDE, 1.0, &mut TextEngine::new(), &images)
        .unwrap()
        .image
}

/// The point of the wall at the middle of pixel `(x, y)` (SPEC-D.7.1,
/// SPEC-D.7.2: the colour is worked out there).
fn point(x: u32, y: u32) -> [f64; 3] {
    let z = 5.0;
    [
        (f64::from(x) + 0.5 - 16.0) * z / 32.0,
        (16.0 - (f64::from(y) + 0.5)) * z / 32.0,
        z,
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    if n == 0.0 {
        [0.0; 3]
    } else {
        a.map(|v| v / n)
    }
}

/// SPEC-H.3.5 in `f64`, from the sentence: the curve, sRGB and
/// `⌊s · 255 + ½⌋`.
fn curve(q: f64) -> u8 {
    let y = (q * (2.51 * q + 0.03) / (q * (2.43 * q + 0.59) + 0.14)).clamp(0.0, 1.0);
    let s = if y <= 0.003_130_8 {
        12.92 * y
    } else {
        1.055 * y.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5).floor() as u8
}

/// Fynd 1 (SPEC-H.3.3). The sky's reflection, `gloss · F · (sky · (½ +
/// ½·r.y) + ground · (½ − ½·r.y))`, is given to "varje MESH och GLASS som
/// inte är olyst ... därtill". The sentence says neither that it needs a
/// `LOOK` nor whether it comes before the fog or after it; H.3.1 says of
/// the lights "till färgen i SPEC-D.7.4 läggs", which puts them before
/// D.7.6's fog. The reference (and the GPU, `gl3d.rs` FRAGMENT) adds the
/// sky only with a `LOOK`, and before the fog. This shows both, and that
/// the value is the sentence's: a black glossy wall under a white sky.
#[test]
fn review_0081_the_sky_shines_only_with_a_look_and_before_the_fog() {
    let mut sc = dark();
    sc.sky = [1.0; 3];
    let gloss = 1.0f64;
    let with = picture(&sc, [0; 3], lit(gloss as f32), Some(plain()), &[]);
    // H.3.3 at every pixel's middle: the wall is black, so only the sky's
    // reflection is left; F and r from the sentence.
    let n = [0.0, 0.0, -1.0];
    let mut worst = 0i32;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let v = unit(point(x, y).map(|c| -c));
            let nv = dot(n, v);
            let r: [f64; 3] = core::array::from_fn(|i| 2.0 * nv * n[i] - v[i]);
            let f = 0.04 + (gloss - 0.04).max(0.0) * (1.0 - nv.max(0.0)).powi(5);
            let c = gloss * f * (0.5 + 0.5 * r[1]);
            let got = with.pixel(x, y).unwrap()[0];
            worst = worst.max((i32::from(got) - i32::from(curve(c))).abs());
        }
    }
    assert!(
        worst <= 1,
        "the sky's reflection is H.3.3's: off by {worst}"
    );
    let middle = with.pixel(16, 16).unwrap()[0];
    assert!(middle > 0, "the sky shines in the wall with a LOOK");

    // Without a LOOK, in a list that has a 1.5 op (a light that reaches
    // nothing), there is no reflection: the wall stays black.
    let far = Light {
        at: [100.0, 100.0, 100.0],
        color: [1.0; 3],
        reach: 1.0,
    };
    let without = picture(&sc, [0; 3], lit(gloss as f32), None, &[far]);
    assert_eq!(
        without.pixel(16, 16),
        Some([0, 0, 0, 255]),
        "no LOOK, no sky"
    );

    // In full fog of black (t = 1 at z = 5) the reflection is fogged away:
    // it was added before the fog. Added after, the pixel would be
    // `middle`.
    let mut foggy = sc;
    foggy.fog_start = 0.0;
    foggy.fog_full = 1.0;
    foggy.fog_most = 1.0;
    let fogged = picture(&foggy, [0; 3], lit(gloss as f32), Some(plain()), &[]);
    assert_eq!(fogged.pixel(16, 16), Some([0, 0, 0, 255]), "fogged away");
}

/// SPEC-H.3.1, worked out from the sentence at every pixel of a white wall
/// with gloss ½ under one coloured light, without and with a `LOOK`:
/// `color · w · (bas · max(0, n·l) + gloss · max(0, n·h)^(8 + 120·gloss))`
/// with `w = max(0, 1 − (d / reach)^4)^2 / (1 + d^2)`. The reference is the
/// sentence to within one level in every pixel.
#[test]
fn review_0081_a_light_is_the_sentence() {
    let li = Light {
        at: [0.3, -0.2, 4.2],
        color: [0.8, 0.5, 3.0],
        reach: 2.5,
    };
    let gloss = 0.5f64;
    let n = [0.0, 0.0, -1.0];
    let by_the_sentence = |x: u32, y: u32| -> [f64; 3] {
        let p = point(x, y);
        let at = li.at.map(f64::from);
        let to: [f64; 3] = core::array::from_fn(|i| at[i] - p[i]);
        let d = dot(to, to).sqrt();
        let l = unit(to);
        let v = unit(p.map(|c| -c));
        let h = unit(core::array::from_fn(|i| l[i] + v[i]));
        let w = (1.0 - (d / f64::from(li.reach)).powi(4)).max(0.0).powi(2) / (1.0 + d * d);
        let nl = dot(n, l);
        core::array::from_fn(|i| {
            if nl > 0.0 {
                f64::from(li.color[i])
                    * w
                    * (nl + gloss * dot(n, h).max(0.0).powf(8.0 + 120.0 * gloss))
            } else {
                0.0
            }
        })
    };
    let plain_8 = picture(&dark(), [255; 3], lit(gloss as f32), None, &[li]);
    let linear = picture(&dark(), [255; 3], lit(gloss as f32), Some(plain()), &[li]);
    let (mut worst, mut lit_pixels) = (0i32, 0);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let c = by_the_sentence(x, y);
            let a = plain_8.pixel(x, y).unwrap();
            let b = linear.pixel(x, y).unwrap();
            for i in 0..3 {
                // Without a LOOK: held to 0–1 and rounded (SPEC-D.7.6,
                // D.7.2); four equal samples. With one: the curve.
                let want8 = (c[i].clamp(0.0, 1.0) * 255.0 + 0.5).floor() as i32;
                worst = worst.max((i32::from(a[i]) - want8).abs());
                worst = worst.max((i32::from(b[i]) - i32::from(curve(c[i]))).abs());
                if a[i] > 0 {
                    lit_pixels += 1;
                }
            }
        }
    }
    assert!(lit_pixels > 1000, "the light reaches much of the wall");
    assert!(worst <= 1, "off by {worst}");
}

/// SPEC-H.3.5: the reference's curve is the sentence's, from 0 to past
/// where it is white, to within one level where `f32` and `f64` round a
/// value at the edge between two bytes differently.
#[test]
fn review_0081_the_curve_is_the_sentence() {
    let (mut off, mut worst) = (0, 0i32);
    let n = 200_000;
    for k in 0..n {
        let x = k as f32 * 0.0001;
        let d = (i32::from(tone(x)) - i32::from(curve(f64::from(x)))).abs();
        worst = worst.max(d);
        off += usize::from(d > 0);
    }
    for x in [65_504.0f32, 1e6, 64.0 * 65_504.0] {
        assert_eq!(tone(x), curve(f64::from(x)), "{x}");
    }
    assert!(worst <= 1, "off by {worst}");
    assert!(off * 1000 < n, "{off} of {n} values a level off");
}

/// Fynd 4 (grafikkortet, SPEC-11.3.3; inte bilagan). The glow's sizes are
/// not held to 65 504 by H.3.4, and the reference keeps them as they are:
/// with an exposure of 64 over samples at the most H.3.3 allows they reach
/// some 4 · 10^6. The GPU keeps them in 32-bit floats for that reason
/// (`gl3d.rs`, `target`), but reads every one of them through `IMAGE_ROWS`'s
/// `at`, which holds what it reads to 65 504: its `G` is at most 65 504.
/// With a small `bloom` that is more than 16 levels in nearly every pixel
/// that is dark itself. Here the reference's side: `G` past 65 504
/// everywhere, and what a `G` held to 65 504 would give at most. Rättat
/// (byggagenten): the GPU holds only its reads of the picture itself to
/// 65 504 (`frame` in `IMAGE_ROWS`), and reads the glow's sizes as they are.
#[test]
fn review_0081_the_glow_is_not_held_to_a_half_float() {
    let (w, h) = (64usize, 64usize);
    let bright = 64.0 * LINEAR_MOST;
    let pixels: Vec<[f32; 3]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if (20..44).contains(&x) && (20..44).contains(&y) {
                [bright; 3]
            } else {
                [0.0; 3]
            }
        })
        .collect();
    let g = bloom(&pixels, w, h, 0.0);
    let amount = 1e-5f32;
    let (mut dark_pixels, mut apart) = (0, 0);
    for (p, gl) in pixels.iter().zip(&g) {
        if p[0] > 0.0 {
            continue;
        }
        dark_pixels += 1;
        assert!(gl[0] > LINEAR_MOST, "the reference's glow: {}", gl[0]);
        let reference = tone(amount * gl[0]);
        let held = tone(amount * LINEAR_MOST);
        if i32::from(reference) - i32::from(held) > 16 {
            apart += 1;
        }
    }
    // SPEC-11.3.3 allows 0,5 % of the window more than 16 levels off;
    // here it is nearly every dark pixel.
    assert!(apart * 200 > w * h, "{apart} of {dark_pixels}");
    assert!(apart * 10 > dark_pixels * 9, "{apart} of {dark_pixels}");
}
