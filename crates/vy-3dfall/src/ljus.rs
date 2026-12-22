//! The 3D layers of ABI 1.1 and 1.5 that the GL test
//! (`crates/vy-shell/tests/gl.rs`) draws on the GPU and with the reference:
//! walls past the budget (SPEC-D.4.1), and light and glass (SPEC appendix
//! H). Kept here, beside the later cases, so that the window's crate stays
//! under SPEC-12.3.1's cap.

use vy_dl::DisplayList;
use vy_render::{ImageCache, RgbaImage};

/// Two hundred walls over a 640 x 400 window, each a little nearer,
/// half of them lit, and a rectangle after them: half again the
/// frame's budget (SPEC-D.4.1).
pub fn walls() -> (Vec<u8>, ImageCache) {
    let mut images = ImageCache::empty(0);
    images
        .models
        .add(vy_render::Model {
            positions: vec![
                [-9.0, -9.0, 0.0],
                [9.0, -9.0, 0.0],
                [9.0, 9.0, 0.0],
                [-9.0, 9.0, 0.0],
            ],
            normals: vec![[0.0, 0.0, -1.0]; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![[200, 120, 60]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            len: 8 + 4 * 36 + 12,
            skin: None,
        })
        .unwrap();
    let scene = vy_dl::Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        focal: 320.0,
        centre: [320.0, 200.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.3, 0.6, -1.0],
        sun: [0.6, 0.6, 0.55],
        sky: [0.3, 0.32, 0.36],
        ground: [0.2, 0.2, 0.22],
        fog: [0.8, 0.85, 0.9],
        fog_start: 30.0,
        fog_full: 60.0,
        fog_most: 0.5,
        shadow_centre: [0.0, 0.0, 10.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1, 0.1, 0.1],
    };
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene).unwrap();
    for i in 0..200u8 {
        let t = f32::from(i) / 200.0;
        let mesh = vy_dl::Mesh {
            model: 1,
            matrix: [
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                8.0 - f32::from(i) * 0.02,
            ],
            image: 0,
            tint: [t, 0.6, 1.0 - t],
            gloss: 0.0,
            flags: if i % 2 == 0 {
                vy_abi::m3::UNLIT as u8
            } else {
                0
            },
        };
        dl.mesh(&mesh, 2, 4).unwrap();
    }
    dl.rect(10.0, 10.0, 40.0, 40.0, 0.0, 0xFFFF_FFFF).unwrap();
    dl.end().unwrap();
    (dl.bytes().to_vec(), images)
}

/// A floor and a back wall, a textured box with an alpha, three point
/// lights, a pane of glass and an added glow, at 640 x 400: the layer
/// of ABI 1.5 with and without a `LOOK`.
/// `hot`: 2048 panes of flame at 64 added on top, past what a half
/// float holds (SPEC-H.3.3, granskning 0078, fynd 3).
pub fn light_and_glass(look: Option<vy_dl::Look>, hot: bool) -> (Vec<u8>, ImageCache) {
    // A 16 x 16 checker with a soft alpha, for the glass.
    let mut img = RgbaImage::new(16, 16);
    for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % 16, i / 16);
        let on = (x / 4 + y / 4) % 2 == 0;
        p.copy_from_slice(&[
            if on { 220 } else { 40 },
            120,
            if on { 60 } else { 200 },
            (40 + x * 13) as u8,
        ]);
    }
    let mut images = ImageCache::empty(1);
    assert!(images.set_decoded(1, img));
    let quad = |c: [[f32; 3]; 4], n: [f32; 3], rgb: [u8; 3]| vy_render::Model {
        positions: c.to_vec(),
        normals: vec![n; 4],
        uvs: vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
        colors: vec![rgb; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    };
    let floor = quad(
        [
            [-8.0, -1.0, 1.0],
            [8.0, -1.0, 1.0],
            [8.0, -1.0, 16.0],
            [-8.0, -1.0, 16.0],
        ],
        [0.0, 1.0, 0.0],
        [150, 140, 120],
    );
    let wall = quad(
        [
            [-8.0, -1.0, 9.0],
            [8.0, -1.0, 9.0],
            [8.0, 5.0, 9.0],
            [-8.0, 5.0, 9.0],
        ],
        [0.0, 0.0, -1.0],
        [90, 110, 160],
    );
    let pane = quad(
        [
            [-2.5, -1.0, 4.0],
            [-0.5, -1.0, 4.0],
            [-0.5, 1.5, 5.0],
            [-2.5, 1.5, 5.0],
        ],
        [0.0, 0.37, -0.93],
        [255, 255, 255],
    );
    let flame = quad(
        [
            [0.8, -1.0, 6.0],
            [2.2, -1.0, 6.0],
            [2.0, 1.2, 6.2],
            [1.0, 1.2, 6.2],
        ],
        [0.0, 0.0, -1.0],
        [255, 150, 40],
    );
    let mut stack = flame.clone();
    for k in 1..2048u16 {
        stack.positions.extend(&flame.positions);
        stack.normals.extend(&flame.normals);
        stack.uvs.extend(&flame.uvs);
        stack.colors.extend(&flame.colors);
        stack
            .indices
            .extend(flame.indices.iter().map(|i| i + 4 * k));
    }
    stack.len = 8 + 2048 * (4 * 36 + 12);
    for m in [floor, wall, pane, flame, stack] {
        images.models.add(m).unwrap();
    }
    let scene = vy_dl::Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        focal: 320.0,
        centre: [320.0, 200.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.3, 0.6, -1.0],
        sun: [0.5, 0.48, 0.44],
        sky: [0.25, 0.27, 0.32],
        ground: [0.15, 0.14, 0.13],
        fog: [0.6, 0.65, 0.7],
        fog_start: 8.0,
        fog_full: 30.0,
        fog_most: 0.5,
        shadow_centre: [0.0, 0.0, 8.0],
        shadow_radius: 12.0,
        shadow_reach: 20.0,
        clear: [0.1, 0.1, 0.12],
    };
    let mesh = |model: u32, gloss: f32, flags: i32| vy_dl::Mesh {
        model,
        matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        image: 0,
        tint: [1.0; 3],
        gloss,
        flags: flags as u8,
    };
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene).unwrap();
    dl.mesh(&mesh(1, 0.1, vy_abi::m3::RECEIVES), 2, 4).unwrap();
    dl.mesh(&mesh(2, 0.6, vy_abi::m3::RECEIVES), 2, 4).unwrap();
    if let Some(l) = look {
        dl.look(&l).unwrap();
    }
    for (at, color, reach) in [
        ([1.5, 0.0, 5.5], [6.0, 3.0, 0.8], 5.0),
        ([-3.0, 1.0, 7.0], [0.5, 1.0, 3.0], 4.0),
        ([4.0, 2.0, 8.5], [2.0, 2.0, 2.0], 3.0),
    ] {
        dl.light(&vy_dl::Light { at, color, reach }).unwrap();
    }
    dl.glass(
        &vy_dl::Glass {
            model: 3,
            matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            image: 1,
            tint: [1.0; 3],
            gloss: 0.8,
            opacity: 0.7,
            flags: vy_abi::m3::RECEIVES as u8,
        },
        2,
        4,
    )
    .unwrap();
    dl.glass(
        &vy_dl::Glass {
            model: 4,
            matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            image: 0,
            tint: [4.0, 3.0, 2.0],
            gloss: 0.0,
            opacity: 0.8,
            flags: (vy_abi::m3::UNLIT | vy_abi::m3::ADDITIVE) as u8,
        },
        2,
        4,
    )
    .unwrap();
    if hot {
        dl.glass(
            &vy_dl::Glass {
                model: 5,
                matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                image: 0,
                tint: [64.0; 3],
                gloss: 0.0,
                opacity: 1.0,
                flags: (vy_abi::m3::UNLIT | vy_abi::m3::ADDITIVE) as u8,
            },
            2,
            4,
        )
        .unwrap();
    }
    dl.rect(10.0, 10.0, 40.0, 40.0, 0.0, 0xFFFF_FFFF).unwrap();
    dl.end().unwrap();
    (dl.bytes().to_vec(), images)
}
