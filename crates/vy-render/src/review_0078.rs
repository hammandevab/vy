//! Granskning 0078 (ABI 1.5, bilaga H): tests the reviewer wrote, each
//! named for the finding on `docs/reviews/0078-abi-1.5-ljus-och-glas.md`
//! it shows. They tested the code as it was; where the code and SPEC.md
//! parted, the comment says what the sentence gives, and "Rättat" what was
//! done after.

use vy_abi::m3;
use vy_dl::{DisplayList, Glass, Look, Mesh, Scene};

use crate::raster::{render, render_limited};
use crate::scene3d::{bloom, tone};
use crate::{ImageCache, LayerFate, Model, RgbaImage, TextEngine};

const SIDE: u32 = 32;

fn quad(corners: [[f32; 3]; 4], rgb: [u8; 3]) -> Model {
    Model {
        positions: corners.to_vec(),
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        colors: vec![rgb; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    }
}

/// A wall facing the eye at `z`, over the whole window.
fn wall(z: f32, rgb: [u8; 3]) -> Model {
    quad(
        [
            [-9.0, -9.0, z],
            [9.0, -9.0, z],
            [9.0, 9.0, z],
            [-9.0, 9.0, z],
        ],
        rgb,
    )
}

/// An eye at the origin along +z, 32 x 32, no light, no fog, black clear.
fn dark() -> Scene {
    Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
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

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn unlit_mesh(model: u32) -> Mesh {
    Mesh {
        model,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: m3::UNLIT as u8,
    }
}

fn pane(model: u32, image: u16, tint: [f32; 3], opacity: f32, flags: i32) -> Glass {
    Glass {
        model,
        matrix: IDENTITY,
        image,
        tint,
        gloss: 0.0,
        opacity,
        flags: flags as u8,
    }
}

fn list(sc: &Scene, meshes: &[Mesh], look: Option<Look>, glass: &[Glass]) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(sc).unwrap();
    for m in meshes {
        dl.mesh(m, 2, 4).unwrap();
    }
    if let Some(l) = look {
        dl.look(&l).unwrap();
    }
    for g in glass {
        dl.glass(g, 2, 4).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

fn picture(list: &[u8], images: &ImageCache) -> RgbaImage {
    render(list, SIDE, SIDE, 1.0, &mut TextEngine::new(), images)
        .unwrap()
        .image
}

fn plain(exposure: f32) -> Look {
    Look {
        exposure,
        bloom: 0.0,
        bloom_from: 1.0,
        haze: 0.0,
    }
}

/// Fynd 2. SPEC-H.3.2 says `c` is the colour SPEC-D.7.3 to D.7.6 give, and
/// D.7.6 ends "Varje kanal kläms sedan till 0–1". Without a `LOOK` a pane
/// of white with `tint` 3 over black at opacity ¼ is then `1 · ¼` = 64.
/// The reference laid the colour unclamped, `3 · ¼`, and got 191, and the
/// GPU path the same. Rättat: both hold `c` to 0–1 first.
#[test]
fn review_0078_glass_without_a_look_is_laid_clamped() {
    let mut images = ImageCache::empty(0);
    images.models.add(wall(5.0, [0; 3])).unwrap();
    images.models.add(wall(3.0, [255; 3])).unwrap();
    let l = list(
        &dark(),
        &[unlit_mesh(1)],
        None,
        &[pane(2, 0, [3.0; 3], 0.25, m3::UNLIT)],
    );
    let got = picture(&l, &images).pixel(16, 16).unwrap()[0];
    let by_the_sentence = (1.0f32.min(3.0) * 0.25 * 255.0 + 0.5).floor() as u8;
    assert_eq!(by_the_sentence, 64);
    assert_eq!(got, by_the_sentence, "the clamped 1 · ¼, not 3 · ¼");
}

/// Fynd 3. The light of a sample was not bounded above in linear light
/// (SPEC-H.3.3). 4 000 added panes of white with `tint` 64 lay 256 000 in a
/// sample; at the least exposure, 2^-20, the reference drew the curve of
/// 0.244. A half float holds at most 65 504: a GPU that keeps the frame in
/// half floats gets +Inf there, and the curve of +Inf is NaN. Rättat:
/// SPEC-H.3.3 holds a sample to 0–65 504, the reference with it, and the
/// GPU reads what went past as 65 504.
#[test]
fn review_0078_added_glass_stops_at_what_a_half_float_holds() {
    let mut images = ImageCache::empty(0);
    images.models.add(wall(5.0, [0; 3])).unwrap();
    // A small pane at the middle, so that 4 000 of them stay cheap.
    images
        .models
        .add(quad(
            [
                [-0.3, -0.3, 3.0],
                [0.3, -0.3, 3.0],
                [0.3, 0.3, 3.0],
                [-0.3, 0.3, 3.0],
            ],
            [255; 3],
        ))
        .unwrap();
    let panes = vec![pane(2, 0, [64.0; 3], 1.0, m3::UNLIT | m3::ADDITIVE); 4000];
    let l = list(
        &dark(),
        &[unlit_mesh(1)],
        Some(plain(m3::EXPOSURE.0)),
        &panes,
    );
    let rendered = render(&l, SIDE, SIDE, 1.0, &mut TextEngine::new(), &images).unwrap();
    assert!(!rendered.report.truncated, "all 4 000 fit the budget");
    let got = rendered.image.pixel(16, 16).unwrap()[0];
    let sample = 4000.0 * 64.0;
    assert!(sample > 65_504.0);
    let at_most_a_half = tone(65_504.0 * m3::EXPOSURE.0);
    assert_eq!(got, at_most_a_half);
    assert!(
        got.abs_diff(tone(sample * m3::EXPOSURE.0)) > 16,
        "{got}: not the curve of all of it"
    );
}

/// Fynd 4. A `LOOK` costs two units a pixel (SPEC-9.3.3), so a layer with
/// one costs more units than the window has pixels whatever it holds, and
/// a window without a GPU leaves it out every frame (SPEC-11.3.4): here a
/// `SCENE` and a `LOOK` and nothing to draw. What it left was not `clear`
/// (SPEC-D.7.8 says the layer's area is filled with it) but the curve of
/// `clear`, with the whole frame in linear light and the glow made to get
/// there: in release on the reviewer's machine 0.39 s a frame at
/// 1920 x 1080 and 1.7 s at 3840 x 2160, against 5 and 20 ms for the
/// same list without the `LOOK`. Rättat: left out is `clear`, made at once;
/// that a `LOOK` needs a GPU in a window is now in SPEC-11.3.4.
#[test]
fn review_0078_a_look_is_left_out_of_every_window_without_a_gpu() {
    let images = ImageCache::empty(0);
    let mut sc = dark();
    sc.clear = [0.5; 3];
    let l = list(&sc, &[], Some(plain(1.0)), &[]);
    let (r, fate) = render_limited(
        &l,
        SIDE,
        SIDE,
        1.0,
        &mut TextEngine::new(),
        &images,
        Some(u64::from(SIDE * SIDE)),
    )
    .unwrap();
    assert_eq!(fate, LayerFate::LeftOut, "nothing but a LOOK, left out");
    let clear_bytes = (0.5f32 * 255.0).round() as u8;
    let p = r.image.pixel(5, 5).unwrap()[0];
    assert_eq!(p, clear_bytes, "{p}: clear, not the curve of clear");
    assert_ne!(p, tone(0.5));
    // Without the LOOK the same list is light enough, and drawn.
    let l = list(&sc, &[], None, &[]);
    let (r, fate) = render_limited(
        &l,
        SIDE,
        SIDE,
        1.0,
        &mut TextEngine::new(),
        &images,
        Some(u64::from(SIDE * SIDE)),
    )
    .unwrap();
    assert_eq!(fate, LayerFate::Drawn);
    assert_eq!(r.image.pixel(5, 5).unwrap()[0], clear_bytes);
}

/// The glow as SPEC-H.3.4 says it, in f64 and written from the sentence
/// alone, against the reference's [`bloom`], on a window of odd sides so
/// that every size has an index outside.
#[test]
fn review_0078_the_glow_is_the_sentence() {
    let (w, h) = (37usize, 23usize);
    let mut seed = 0x9E37_79B9u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed % 4000) / 1000.0
    };
    let p: Vec<[f64; 3]> = (0..w * h).map(|_| [next(), next(), next()]).collect();
    let from = 1.25;
    // B0, then five sizes, each the mean of 2 x 2, an index outside the last.
    let mut sizes: Vec<(Vec<[f64; 3]>, usize, usize)> = vec![(
        p.iter().map(|c| c.map(|v| (v - from).max(0.0))).collect(),
        w,
        h,
    )];
    for _ in 0..5 {
        let (prev, b, hh) = sizes.last().unwrap().clone();
        let (nb, nh) = (b.div_ceil(2), hh.div_ceil(2));
        let at = |i: usize, j: usize| prev[j.min(hh - 1) * b + i.min(b - 1)];
        let next: Vec<[f64; 3]> = (0..nb * nh)
            .map(|k| {
                let (i, j) = (k % nb, k / nb);
                let q = [
                    at(2 * i, 2 * j),
                    at(2 * i + 1, 2 * j),
                    at(2 * i, 2 * j + 1),
                    at(2 * i + 1, 2 * j + 1),
                ];
                core::array::from_fn(|c| (q[0][c] + q[1][c] + q[2][c] + q[3][c]) / 4.0)
            })
            .collect();
        sizes.push((next, nb, nh));
    }
    // Each of sizes 1 to 5 blurred, rows then columns, the nearest outside.
    let wts = [1.0, 4.0, 6.0, 4.0, 1.0].map(|v: f64| v / 16.0);
    let blurred: Vec<(Vec<[f64; 3]>, usize, usize)> = sizes[1..]
        .iter()
        .map(|(img, b, hh)| {
            let (b, hh) = (*b as i64, *hh as i64);
            let pass = |src: &[[f64; 3]], along_x: bool| -> Vec<[f64; 3]> {
                (0..b * hh)
                    .map(|k| {
                        let (x, y) = (k % b, k / b);
                        let mut o = [0.0; 3];
                        for (t, wt) in wts.iter().enumerate() {
                            let off = t as i64 - 2;
                            let (xx, yy) = if along_x {
                                ((x + off).clamp(0, b - 1), y)
                            } else {
                                (x, (y + off).clamp(0, hh - 1))
                            };
                            let s = src[(yy * b + xx) as usize];
                            for (oc, sc) in o.iter_mut().zip(s) {
                                *oc += sc * wt;
                            }
                        }
                        o
                    })
                    .collect()
            };
            let rows = pass(img, true);
            (pass(&rows, false), b as usize, hh as usize)
        })
        .collect();
    let f32_pixels: Vec<[f32; 3]> = p.iter().map(|c| c.map(|v| v as f32)).collect();
    let got = bloom(&f32_pixels, w, h, from as f32);
    let mut worst = 0.0f64;
    for y in 0..h {
        for x in 0..w {
            let mut g = [0.0; 3];
            for (k, (img, b, hh)) in blurred.iter().enumerate() {
                let s = f64::from(1u32 << (k + 1));
                let xx = ((x as f64 + 0.5) / s - 0.5).clamp(0.0, (*b - 1) as f64);
                let yy = ((y as f64 + 0.5) / s - 0.5).clamp(0.0, (*hh - 1) as f64);
                let (x0, y0) = (xx.floor() as usize, yy.floor() as usize);
                let (ax, ay) = (xx - x0 as f64, yy - y0 as f64);
                let at = |i: usize, j: usize| img[j.min(hh - 1) * b + i.min(b - 1)];
                for (c, gc) in g.iter_mut().enumerate() {
                    let top = at(x0, y0)[c] * (1.0 - ax) + at(x0 + 1, y0)[c] * ax;
                    let bottom = at(x0, y0 + 1)[c] * (1.0 - ax) + at(x0 + 1, y0 + 1)[c] * ax;
                    *gc += (top * (1.0 - ay) + bottom * ay) / 5.0;
                }
            }
            for (gc, rc) in g.iter().zip(got[y * w + x]) {
                worst = worst.max((gc - f64::from(rc)).abs());
            }
        }
    }
    assert!(
        worst < 1e-5,
        "the reference's glow is {worst} from the sentence"
    );
}

/// SPEC-H.3.2 with an image: `α` is the image's alpha read as its colour,
/// `b / 255`. A white pane with an alpha of 64 at full opacity over black,
/// without a `LOOK`, lays 64 / 255 of white. (The builder's
/// `spec_h_3_2_glass_lies_over_what_is_behind_it` ends in a comment about
/// this case and no code.)
#[test]
fn review_0078_glass_reads_the_images_alpha() {
    let mut images = ImageCache::empty(1);
    let mut img = RgbaImage::new(4, 4);
    for p in img.data.chunks_exact_mut(4) {
        p.copy_from_slice(&[255, 255, 255, 64]);
    }
    assert!(images.set_decoded(1, img));
    images.models.add(wall(5.0, [0; 3])).unwrap();
    images.models.add(wall(3.0, [255; 3])).unwrap();
    let l = list(
        &dark(),
        &[unlit_mesh(1)],
        None,
        &[pane(2, 1, [1.0; 3], 1.0, m3::UNLIT)],
    );
    assert_eq!(picture(&l, &images).pixel(16, 16), Some([64, 64, 64, 255]));
}
