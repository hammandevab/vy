//! ABI 1.9 (SPEC bilaga L.26 and L.27, genomsken): the GPU draws the sun's
//! light through a `SHEER`'s backs as the reference does, within
//! SPEC-11.3.3's tolerance, with the shadow read against the normal.
//! ritstil.rs's floor, a sail of canvas standing on it between the eye and
//! a low sun ahead, and the ball, translucent too; then with soft shadows
//! and a box behind the sail shading part of it. Drawn by
//! [`crate::motor2::run`].

use vy_dl::{DisplayList, Look, Scene, Shade, Sheer};
use vy_render::{ImageCache, Model, RgbaImage};

use crate::ritstil::{mesh, IDENTITY};
use crate::Case;

fn scene() -> Scene {
    Scene {
        sun_dir: [0.25, 0.35, 1.0],
        ..crate::ritstil::scene()
    }
}

/// Image 1 a light canvas; models 1 to 4 ritstil.rs's, 5 the sail.
fn images() -> ImageCache {
    let mut canvas = RgbaImage::new(8, 8);
    for (i, px) in canvas.data.chunks_exact_mut(4).enumerate() {
        let g = if (i % 8 + i / 8) % 4 == 0 { 220 } else { 238 };
        px.copy_from_slice(&[g, g - 8, g - 26, 255]);
    }
    let mut images = ImageCache::from_bytes(vec![canvas.encode_png().unwrap()]);
    images.ensure(1);
    for m in crate::ritstil::models() {
        images.models.add(m).unwrap();
    }
    images
        .models
        .add(Model {
            positions: vec![
                [-1.8, 0.2, 0.6],
                [1.2, 0.2, 0.6],
                [1.2, 2.6, 0.9],
                [-1.8, 2.6, 0.9],
            ],
            normals: vec![[0.0, -0.124, -0.992]; 4],
            uvs: vec![[0.0, 2.0], [2.0, 2.0], [2.0, 0.0], [0.0, 0.0]],
            colors: vec![[255; 3]; 4],
            len: 8 + 36 * 4 + 2 * 6,
            skin: None,
            indices: vec![0, 1, 2, 0, 2, 3],
        })
        .unwrap();
    images
}

/// The floor, the sail and the ball of image 1, `shaded` a box behind the
/// sail and soft shadows, the `LOOK` and the `SHEER`.
fn list(shaded: bool) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    let mut sail = mesh(5, IDENTITY, 0.0);
    sail.image = 1;
    dl.mesh(&sail, 2, 4).unwrap();
    let mut ball = mesh(
        4,
        [0.5, 0.0, 0.0, 1.9, 0.0, 0.5, 0.0, 0.5, 0.0, 0.0, 0.5, -0.8],
        0.3,
    );
    ball.image = 1;
    dl.mesh(&ball, 24 * 32 * 2, 25 * 33).unwrap();
    if shaded {
        dl.mesh(
            &mesh(
                3,
                [1.2, 0.0, 0.0, -0.9, 0.0, 1.6, 0.0, 0.0, 0.0, 0.0, 0.3, 2.0],
                0.2,
            ),
            12,
            24,
        )
        .unwrap();
    }
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.4,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    if shaded {
        dl.shade(&Shade {
            ao_radius: 0.5,
            ao_strength: 0.0,
            soft: 2,
            sharp: 1,
            shafts: 0.0,
        })
        .unwrap();
    }
    dl.sheer(&Sheer {
        image: 1,
        amount: 1.2,
    })
    .unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of SHEER.
pub fn cases() -> Vec<Case> {
    vec![
        ("a sail and a ball against the sun", list(false), images()),
        (
            "a box shading part of the sail, soft shadows",
            list(true),
            images(),
        ),
    ]
}
