//! ABI 1.9 (SPEC bilaga L.10 and L.11, kantljus): the GPU draws a `RIM` as
//! the reference does, within SPEC-11.3.3's tolerance: the edge in the
//! sun's colour where a surface of the image turns away from the eye with
//! the sun behind it, and nothing on the surfaces of other images. A ball
//! with a white image and a box without one on a floor, the sun low before
//! the eye, in linear light. Drawn by `motor2::run`.

use vy_dl::{DisplayList, Look, Rim, Scene, Toon};
use vy_render::{ImageCache, RgbaImage};

use crate::motor2::Case;
use crate::ritstil::{mesh, IDENTITY};

fn images() -> ImageCache {
    let mut white = RgbaImage::new(4, 4);
    white.data.fill(255);
    let png = white.encode_png().unwrap();
    let mut images = ImageCache::from_bytes(vec![png]);
    images.ensure(1);
    // The models of ritstil.rs, in its order: the floor, the wall, a box
    // and a ball.
    for m in crate::ritstil::models() {
        images.models.add(m).unwrap();
    }
    images
}

/// The eye at (0, 1.5, -5) looking at (0, 0.8, 0), the sun low ahead.
fn scene() -> Scene {
    Scene {
        sun_dir: [0.2, 0.35, 1.0],
        ..crate::ritstil::scene()
    }
}

/// The floor, a box and a ball with image 1, a `LOOK`, `rest` and the
/// `RIM` for image 1.
fn list(rim: Rim, rest: impl FnOnce(&mut DisplayList)) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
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
    let mut ball = mesh(
        4,
        [0.9, 0.0, 0.0, 0.4, 0.0, 0.9, 0.0, 0.9, 0.0, 0.0, 0.9, -0.4],
        0.3,
    );
    ball.image = 1;
    dl.mesh(&ball, 24 * 32 * 2, 25 * 33).unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.3,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    rest(&mut dl);
    dl.rim(&rim).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of RIM.
pub(crate) fn cases() -> Vec<Case> {
    let rim = Rim {
        image: 1,
        strength: 3.0,
        width: 0.45,
    };
    let plain = list(rim, |_| {});
    let wide = list(
        Rim {
            strength: 8.0,
            width: 1.0,
            ..rim
        },
        |_| {},
    );
    let drawn = list(rim, |dl| {
        dl.toon(&Toon {
            bands: 2,
            soft: 0.04,
            shadow: [0.6, 0.5, 0.8],
            flat: 0.7,
            ink: 1.5,
            ink_rgb: [0.03, 0.025, 0.04],
            edge: 0.02,
            crease: 50.0,
        })
        .unwrap();
    });
    vec![
        ("a rim on the ball in the backlight", plain, images()),
        ("a rim as wide as the ball, bright", wide, images()),
        ("a rim on a drawing with lines", drawn, images()),
    ]
}
