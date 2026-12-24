//! ABI 1.9 (SPEC bilaga L.6 and L.7, ritstil): the GPU draws a `TOON` as
//! the reference does, within SPEC-11.3.3's tolerance: the tones and the
//! shadow side's colour, the hard gloss, the sky's light made flat, and the
//! lines from the pass before the layer, with a `SHADE` and without, one,
//! two and three pixels wide, behind and before what is unlit and what is
//! seen through (SPEC-L.7.4). The cases: boxes, one turned, and a ball on
//! a floor before a wall, in linear light. Drawn by `motor2::run`.

use vy_abi::m3;
use vy_dl::{DisplayList, Glass, Grade, Look, Mesh, Scene, Shade, Toon};
use vy_render::{ImageCache, Model};

use crate::Case;

/// A model of `positions`, `normals` and `indices`, all of `color`.
fn model(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u16>,
    color: [u8; 3],
) -> Model {
    let n = positions.len();
    Model {
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![color; n],
        len: 8 + 36 * n as u64 + 2 * indices.len() as u64,
        positions,
        normals,
        indices,
        skin: None,
    }
}

/// A quad through four corners, facing `normal`.
fn quad(corners: [[f32; 3]; 4], normal: [f32; 3], color: [u8; 3]) -> Model {
    model(
        corners.to_vec(),
        vec![normal; 4],
        vec![0, 1, 2, 0, 2, 3],
        color,
    )
}

/// A box of side 1 standing on y = 0, centred on x and z, each face its
/// own four corners, so its edges are folds of 90 degrees.
fn cube(color: [u8; 3]) -> Model {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    // Each face: its normal and two axes along it.
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    ];
    for (n, a, b) in faces {
        let first = positions.len() as u16;
        for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p: [f32; 3] =
                core::array::from_fn(|i| 0.5 * n[i] + 0.5 * s * a[i] + 0.5 * t * b[i]);
            positions.push([p[0], p[1] + 0.5, p[2]]);
            normals.push(n);
        }
        indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    model(positions, normals, indices, color)
}

/// A ball of radius 1 round the origin, its normals smooth: 24 rings of 32.
fn ball(color: [u8; 3]) -> Model {
    let (rings, around) = (24u16, 32u16);
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for r in 0..=rings {
        let phi = std::f32::consts::PI * f32::from(r) / f32::from(rings);
        for a in 0..=around {
            let theta = 2.0 * std::f32::consts::PI * f32::from(a) / f32::from(around);
            positions.push([phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()]);
        }
    }
    let row = around + 1;
    for r in 0..rings {
        for a in 0..around {
            let (p, q) = (r * row + a, (r + 1) * row + a);
            indices.extend([p, p + 1, q, p + 1, q + 1, q]);
        }
    }
    let normals = positions.clone();
    model(positions, normals, indices, color)
}

pub(crate) fn images() -> ImageCache {
    let mut images = ImageCache::from_bytes(Vec::new());
    for m in models() {
        images.models.add(m).unwrap();
    }
    images
}

/// The floor, the wall, a box and a ball, in the order of their ids.
pub(crate) fn models() -> [Model; 4] {
    [
        quad(
            [
                [-6.0, 0.0, -6.0],
                [6.0, 0.0, -6.0],
                [6.0, 0.0, 6.0],
                [-6.0, 0.0, 6.0],
            ],
            [0.0, 1.0, 0.0],
            [150, 170, 110],
        ),
        quad(
            [
                [-6.0, 0.0, 3.0],
                [6.0, 0.0, 3.0],
                [6.0, 4.0, 3.0],
                [-6.0, 4.0, 3.0],
            ],
            [0.0, 0.0, -1.0],
            [200, 180, 150],
        ),
        cube([190, 110, 80]),
        ball([110, 150, 210]),
    ]
}

pub(crate) fn scene() -> Scene {
    // The eye at (0, 1.5, -5) looking at (0, 0.8, 0), as hud.rs has it.
    Scene {
        view: [
            1.0, 0.0, 0.0, 0.0, 0.0, 0.9903, 0.1386, -0.7925, 0.0, -0.1386, 0.9903, 5.1594,
        ],
        focal: 420.0,
        centre: [320.0, 200.0],
        near: 0.3,
        far: 60.0,
        sun_dir: [0.6, 0.8, -0.5],
        sun: [1.4, 1.25, 1.05],
        sky: [0.45, 0.55, 0.75],
        ground: [0.35, 0.3, 0.25],
        fog: [0.75, 0.8, 0.9],
        fog_start: 20.0,
        fog_full: 60.0,
        fog_most: 0.3,
        shadow_centre: [0.0, 0.0, 0.0],
        shadow_radius: 6.0,
        shadow_reach: 20.0,
        clear: [0.55, 0.7, 0.9],
    }
}

pub(crate) fn mesh(model: u32, matrix: [f32; 12], gloss: f32) -> Mesh {
    Mesh {
        model,
        matrix,
        image: 0,
        tint: [1.0; 3],
        gloss,
        flags: 6,
    }
}

/// The floor, the wall, a box, a box turned 30 degrees and twice as high,
/// and a ball, then a `LOOK`, `rest` and the `TOON`.
fn list(toon: Toon, bloom: f32, rest: impl FnOnce(&mut DisplayList)) -> Vec<u8> {
    let (c, s) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(2, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(
        &mesh(
            3,
            [1.0, 0.0, 0.0, -1.6, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.2],
            0.2,
        ),
        12,
        24,
    )
    .unwrap();
    dl.mesh(
        &mesh(
            3,
            [c, 0.0, s, 1.5, 0.0, 2.0, 0.0, 0.0, -s, 0.0, c, 1.2],
            0.2,
        ),
        12,
        24,
    )
    .unwrap();
    dl.mesh(
        &mesh(
            4,
            [0.7, 0.0, 0.0, 0.0, 0.0, 0.7, 0.0, 0.7, 0.0, 0.0, 0.7, -0.6],
            0.6,
        ),
        24 * 32 * 2,
        25 * 33,
    )
    .unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    rest(&mut dl);
    dl.toon(&toon).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The floor nine times as wide, which the eye sees at a slant almost to
/// the horizon, with a box near and one far off on it: the depth grows
/// quickly there, and only the boxes have lines (SPEC-L.7.3).
fn horizon(toon: Toon) -> Vec<u8> {
    let wide = [9.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 9.0, 0.0];
    let at = |x: f32, z: f32, k: f32| [k, 0.0, 0.0, x, 0.0, k, 0.0, 0.0, 0.0, 0.0, k, z];
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, wide, 0.0), 2, 4).unwrap();
    dl.mesh(&mesh(3, at(-1.4, 1.0, 1.0), 0.0), 12, 24).unwrap();
    dl.mesh(&mesh(3, at(5.0, 30.0, 3.0), 0.0), 12, 24).unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.0,
        bloom_from: 1.0,
        haze: 0.0,
    })
    .unwrap();
    dl.toon(&toon).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// A box and a ball on the floor before the wall; an unlit box first in the
/// list, that hides some of the ball and its line, and an unlit wall far
/// behind; and three panes: one before all on the left, one between the
/// ball and the wall, and one of light across the box (SPEC-L.7.4).
fn through(toon: Toon) -> Vec<u8> {
    let at = |x: f32, y: f32, z: f32, k: [f32; 3]| {
        [k[0], 0.0, 0.0, x, 0.0, k[1], 0.0, y, 0.0, 0.0, k[2], z]
    };
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&Scene {
        sun_dir: [0.1, 0.3, 1.0],
        ..scene()
    })
    .unwrap();
    for m in [
        Mesh {
            tint: [0.4, 1.2, 0.5],
            flags: m3::UNLIT as u8,
            ..mesh(3, at(0.45, 0.2, -1.6, [0.5, 0.7, 0.2]), 0.0)
        },
        Mesh {
            tint: [0.5, 0.4, 0.8],
            flags: m3::UNLIT as u8,
            ..mesh(2, at(0.0, -2.0, 3.0, [3.0, 3.0, 3.0]), 0.0)
        },
    ] {
        let n = if m.model == 3 { (12, 24) } else { (2, 4) };
        dl.mesh(&m, n.0, n.1).unwrap();
    }
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(3, at(-1.4, 0.0, 0.2, [1.0; 3]), 0.2), 12, 24)
        .unwrap();
    dl.mesh(
        &mesh(4, at(0.3, 0.7, -0.4, [0.7; 3]), 0.5),
        24 * 32 * 2,
        25 * 33,
    )
    .unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.3,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    // The sun is before the eye in this one: its shafts lie over the panes
    // and not over the lines.
    dl.shade(&Shade {
        ao_radius: 0.5,
        ao_strength: 0.4,
        soft: 1,
        sharp: 2,
        shafts: 0.9,
    })
    .unwrap();
    dl.toon(&toon).unwrap();
    let pane = |x: f32, z: f32, k: f32, tint: [f32; 3], opacity: f32, flags: i32| Glass {
        model: 2,
        matrix: at(x, 0.0, z - 3.0 * k, [0.1 * k, 0.5 * k, k]),
        image: 0,
        tint,
        gloss: 0.0,
        opacity,
        flags: flags as u8,
    };
    for g in [
        pane(-1.5, -2.0, 1.0, [0.5, 0.8, 1.2], 0.5, m3::UNLIT),
        pane(0.9, 1.0, 1.6, [1.2, 0.5, 0.4], 0.6, m3::UNLIT),
        pane(
            -0.9,
            -1.8,
            0.8,
            [0.9, 0.6, 0.2],
            0.7,
            m3::UNLIT | m3::ADDITIVE,
        ),
    ] {
        dl.glass(&g, 2, 4).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

pub(crate) const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The cases of TOON.
pub fn cases() -> Vec<Case> {
    let drawn = Toon {
        bands: 3,
        soft: 0.08,
        shadow: [0.55, 0.45, 0.65],
        flat: 0.6,
        ink: 0.0,
        ink_rgb: [0.03, 0.025, 0.04],
        edge: 0.03,
        crease: 50.0,
    };
    let tones = list(drawn, 0.0, |_| {});
    let lines = list(
        Toon {
            ink: 1.0,
            soft: 0.0,
            ..drawn
        },
        0.4,
        |_| {},
    );
    let two_wide = list(
        Toon {
            ink: 2.0,
            bands: 2,
            crease: 0.0,
            ..drawn
        },
        0.0,
        |_| {},
    );
    let shaded = list(
        Toon {
            ink: 3.0,
            bands: 4,
            ..drawn
        },
        0.4,
        |dl| {
            dl.shade(&Shade {
                ao_radius: 0.5,
                ao_strength: 0.8,
                soft: 2,
                sharp: 4,
                shafts: 0.0,
            })
            .unwrap();
            dl.grade(&Grade {
                saturation: 1.1,
                contrast: 1.05,
                warmth: 0.1,
                vignette: 0.2,
                sharpen: 0.3,
            })
            .unwrap();
        },
    );
    vec![
        ("tones and the shadow side, no lines", tones, images()),
        ("lines one pixel wide, with the glow", lines, images()),
        ("lines two wide, edges only, two tones", two_wide, images()),
        (
            "lines three wide with a SHADE and a GRADE",
            shaded,
            images(),
        ),
        (
            "a floor to the horizon, lines two wide",
            horizon(Toon {
                ink: 2.0,
                edge: 0.015,
                ..drawn
            }),
            images(),
        ),
        (
            "lines behind and before the unlit and the seen through",
            through(Toon { ink: 3.0, ..drawn }),
            images(),
        ),
    ]
}
