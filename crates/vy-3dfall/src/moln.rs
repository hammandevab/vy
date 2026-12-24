//! ABI 1.9 (SPEC bilaga L.30 and L.31, molnskugga): the GPU takes the sun
//! from what receives shadow where a `CLOUDS`'s image is dark, as the
//! reference does, within SPEC-11.3.3's tolerance. ritstil.rs's floor and
//! wall with a box and a ball under drifting clouds and the sun from the
//! side, in plain light; then in linear light with soft shadows, and
//! with nothing that casts, so that the clouds stand alone. Drawn by
//! [`crate::motor2::run`].

use vy_dl::{Clouds, DisplayList, Look, Shade};
use vy_render::{ImageCache, RgbaImage};

use crate::ritstil::{mesh, scene, IDENTITY};
use crate::Case;

/// Image 1 soft clouds, 64 x 64: light where the sun comes through.
fn images() -> ImageCache {
    let mut sky = RgbaImage::new(64, 64);
    for (i, px) in sky.data.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % 64) as f32, (i / 64) as f32);
        let t = core::f32::consts::TAU / 64.0;
        let cloud = (t * x).sin() * (2.0 * t * y).cos() + 0.6 * (3.0 * t * (x + y)).sin();
        let v = (128.0 + 100.0 * cloud).clamp(0.0, 255.0) as u8;
        px.copy_from_slice(&[v, v, v.saturating_add(10), 255]);
    }
    let mut images = ImageCache::from_bytes(vec![sky.encode_png().unwrap()]);
    images.ensure(1);
    for m in crate::ritstil::models() {
        images.models.add(m).unwrap();
    }
    images
}

/// The floor and the wall, and `casting` the box and the ball, a `LOOK`
/// when `linear`, soft shadows with it, and the clouds.
fn list(linear: bool, casting: bool) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(2, IDENTITY, 0.1), 2, 4).unwrap();
    if casting {
        dl.mesh(
            &mesh(
                3,
                [0.6, 0.0, 0.0, -1.0, 0.0, 0.6, 0.0, 0.3, 0.0, 0.0, 0.6, 0.0],
                0.2,
            ),
            12,
            24,
        )
        .unwrap();
        dl.mesh(
            &mesh(
                4,
                [0.5, 0.0, 0.0, 1.2, 0.0, 0.5, 0.0, 0.5, 0.0, 0.0, 0.5, -0.4],
                0.4,
            ),
            24 * 32 * 2,
            25 * 33,
        )
        .unwrap();
    }
    if linear {
        dl.look(&Look {
            exposure: 1.1,
            bloom: 0.3,
            bloom_from: 1.0,
            haze: 0.6,
        })
        .unwrap();
        dl.shade(&Shade {
            ao_radius: 0.5,
            ao_strength: 0.0,
            soft: 2,
            sharp: 1,
            shafts: 0.0,
        })
        .unwrap();
    }
    dl.clouds(&Clouds {
        image: 1,
        scale: 3.5,
        x: 0.3,
        z: 0.65,
        strength: 0.75,
    })
    .unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of CLOUDS.
pub fn cases() -> Vec<Case> {
    vec![
        ("clouds over a box and a ball", list(false, true), images()),
        (
            "in linear light with soft shadows",
            list(true, true),
            images(),
        ),
        (
            "clouds with nothing that casts",
            list(true, false),
            images(),
        ),
    ]
}
