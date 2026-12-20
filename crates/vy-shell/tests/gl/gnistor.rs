//! ABI 1.9 (SPEC bilaga L.4 and L.5): the GPU draws a `SPARKS` and a
//! `TRAIL` from the vertices the client makes of them, as the reference
//! does, within SPEC-11.3.3's tolerance. The cases: sparks of a soft
//! round image adding their light over a lit floor and a wall, in plain
//! light; the same laid over in linear light with the glow, with a grid of
//! cells and turned sparks; a fading trail of a sword's swing among glass;
//! and 64 SPARKS of 256 sparks each. Drawn by `motor2::run`.

use vy_dl::{DisplayList, Glass, Look, Mesh, Scene, Shade, Spark, Sparks, Trail, TrailPoint};
use vy_render::{ImageCache, Model, RgbaImage};

use crate::motor2::Case;

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A quad of `color` through four corners, facing `normal`.
fn quad(corners: [[f32; 3]; 4], normal: [f32; 3], color: [u8; 3]) -> Model {
    Model {
        positions: corners.to_vec(),
        normals: vec![normal; 4],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        colors: vec![color; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    }
}

/// A 64 x 64 image of 2 x 2 cells: in each a round spot, soft at its
/// edge, white in cell 0 and tinted in the others, its alpha falling off
/// from the middle. Resource 1.
fn spots() -> Vec<u8> {
    let mut img = RgbaImage::new(64, 64);
    for y in 0..64u32 {
        for x in 0..64u32 {
            let (cx, cy) = (x % 32, y % 32);
            let cell = (y / 32) * 2 + x / 32;
            let d =
                (((cx as f32 - 15.5).powi(2) + (cy as f32 - 15.5).powi(2)).sqrt() / 15.5).min(1.0);
            let a = ((1.0 - d) * (1.0 - d) * 255.0).round() as u8;
            let rgb = [
                [255, 255, 255],
                [255, 200, 120],
                [160, 210, 255],
                [255, 140, 60],
            ][cell as usize];
            let at = ((y * 64 + x) * 4) as usize;
            img.data[at..at + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
        }
    }
    img.encode_png().unwrap()
}

/// A 32 x 32 image along a band: its alpha falls off across it, `v` 0 and
/// 1 at its edges. Resource 2.
fn band() -> Vec<u8> {
    let mut img = RgbaImage::new(32, 32);
    for y in 0..32u32 {
        let v = (y as f32 + 0.5) / 32.0;
        let a = ((1.0 - (2.0 * v - 1.0).abs()).sqrt() * 255.0).round() as u8;
        for x in 0..32u32 {
            let at = ((y * 32 + x) * 4) as usize;
            img.data[at..at + 4].copy_from_slice(&[255, 255, 255, a]);
        }
    }
    img.encode_png().unwrap()
}

fn images() -> ImageCache {
    let mut images = ImageCache::from_bytes(vec![spots(), band()]);
    images.decode(1).unwrap();
    images.decode(2).unwrap();
    images
        .models
        .add(quad(
            [
                [-6.0, 0.0, -6.0],
                [6.0, 0.0, -6.0],
                [6.0, 0.0, 6.0],
                [-6.0, 0.0, 6.0],
            ],
            [0.0, 1.0, 0.0],
            [120, 110, 90],
        ))
        .unwrap();
    images
        .models
        .add(quad(
            [
                [-6.0, 0.0, 3.0],
                [6.0, 0.0, 3.0],
                [6.0, 4.0, 3.0],
                [-6.0, 4.0, 3.0],
            ],
            [0.0, 0.0, -1.0],
            [90, 100, 120],
        ))
        .unwrap();
    images
}

fn scene() -> Scene {
    // The eye at (0, 1.5, -5) looking at (0, 0.8, 0), as hud.rs has it.
    Scene {
        view: [
            1.0, 0.0, 0.0, 0.0, 0.0, 0.9903, 0.1386, -0.7925, 0.0, -0.1386, 0.9903, 5.1594,
        ],
        focal: 420.0,
        centre: [320.0, 200.0],
        near: 0.3,
        far: 60.0,
        sun_dir: [0.5, 0.8, -0.4],
        sun: [1.2, 1.0, 0.8],
        sky: [0.35, 0.4, 0.5],
        ground: [0.3, 0.25, 0.2],
        fog: [0.8, 0.7, 0.6],
        fog_start: 20.0,
        fog_full: 60.0,
        fog_most: 0.3,
        shadow_centre: [0.0, 0.0, 0.0],
        shadow_radius: 6.0,
        shadow_reach: 20.0,
        clear: [0.6, 0.6, 0.7],
    }
}

fn mesh(model: u32) -> Mesh {
    Mesh {
        model,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.3,
        flags: 6,
    }
}

/// `count` sparks in a burst round (0, 1, 0), from a seed: where each is
/// and how it is turned is a function of its number alone.
fn burst(count: usize, seed: u32, cells: u8) -> Vec<Spark> {
    let hash = |i: u32, k: u32| {
        let mut h = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B) ^ seed;
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        (h & 0xFFFF) as f32 / 65_535.0
    };
    (0..count as u32)
        .map(|i| {
            let (a, b, r) = (hash(i, 1), hash(i, 2), hash(i, 3));
            let theta = a * std::f32::consts::TAU;
            let up = b * 2.0 - 1.0;
            let flat = (1.0 - up * up).sqrt();
            let reach = 0.2 + 1.3 * r;
            Spark {
                at: [
                    reach * flat * theta.cos(),
                    1.0 + reach * up,
                    reach * flat * theta.sin(),
                ],
                size: 0.06 + 0.12 * hash(i, 4),
                rgba: [
                    255,
                    (150.0 + 100.0 * hash(i, 5)) as u8,
                    60,
                    (80.0 + 175.0 * hash(i, 6)) as u8,
                ],
                cell: (i % u32::from(cells * cells)) as u8,
                zero: 0,
                turn: (hash(i, 7) * 65_535.0) as u16,
            }
        })
        .collect()
}

/// An arc of a sword's swing: `count` points round (0, 1, 0), fading from
/// the blade to its tail.
fn swing(count: usize) -> Vec<TrailPoint> {
    (0..count)
        .map(|i| {
            let t = i as f32 / (count - 1) as f32;
            let a = -1.2 + 2.0 * t;
            TrailPoint {
                at: [1.1 * a.sin(), 1.0 + 0.8 * a.cos(), -0.3 + 0.4 * t],
                width: 0.05 + 0.3 * t,
                rgba: [200, 225, 255, (255.0 * t * t) as u8],
            }
        })
        .collect()
}

/// A list of the floor and the wall with `rest` after them, with a look
/// and a shade when `linear`.
fn list(linear: bool, rest: impl FnOnce(&mut DisplayList)) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1), 2, 4).unwrap();
    dl.mesh(&mesh(2), 2, 4).unwrap();
    if linear {
        dl.look(&Look {
            exposure: 1.2,
            bloom: 0.35,
            bloom_from: 1.2,
            haze: 0.6,
        })
        .unwrap();
        dl.shade(&Shade {
            ao_radius: 0.5,
            ao_strength: 0.8,
            soft: 2,
            sharp: 4,
            shafts: 0.0,
        })
        .unwrap();
    }
    rest(&mut dl);
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of SPARKS and TRAIL.
pub(crate) fn cases() -> Vec<Case> {
    let adding = list(false, |dl| {
        dl.sparks(&Sparks {
            image: 1,
            tint: [2.5, 1.2, 0.5],
            cells: 1,
            flags: vy_abi::m3::ADDITIVE as u8,
            sparks: burst(400, 7, 1),
        })
        .unwrap();
    });
    let laid_over = list(true, |dl| {
        dl.sparks(&Sparks {
            image: 1,
            tint: [3.0, 2.0, 1.2],
            cells: 2,
            flags: 0,
            sparks: burst(300, 11, 2),
        })
        .unwrap();
    });
    let trail = list(true, |dl| {
        dl.glass(
            &Glass {
                model: 2,
                matrix: [0.2, 0.0, 0.0, 0.5, 0.0, 0.4, 0.0, 0.2, 0.0, 0.0, 1.0, -3.5],
                image: 0,
                tint: [0.4, 0.8, 1.0],
                gloss: 0.0,
                opacity: 0.5,
                flags: vy_abi::m3::UNLIT as u8,
            },
            2,
            4,
        )
        .unwrap();
        dl.trail(&Trail {
            image: 2,
            tint: [1.3, 1.7, 2.4],
            flags: vy_abi::m3::ADDITIVE as u8,
            points: swing(48),
        })
        .unwrap();
        dl.trail(&Trail {
            image: 0,
            tint: [1.0; 3],
            flags: 0,
            points: swing(8)
                .into_iter()
                .map(|mut p| {
                    p.at[1] -= 0.6;
                    p
                })
                .collect(),
        })
        .unwrap();
    });
    let many = list(false, |dl| {
        for k in 0..64 {
            dl.sparks(&Sparks {
                image: if k % 2 == 0 { 1 } else { 0 },
                tint: [1.5, 1.0, 0.6],
                cells: 1,
                flags: if k % 3 == 0 {
                    0
                } else {
                    vy_abi::m3::ADDITIVE as u8
                },
                sparks: burst(256, k, 1),
            })
            .unwrap();
        }
    });
    vec![
        ("sparks adding their light in plain light", adding, images()),
        (
            "sparks laid over in linear light, in cells and turned",
            laid_over,
            images(),
        ),
        ("a fading trail among glass", trail, images()),
        ("64 SPARKS of 256 sparks", many, images()),
    ]
}
