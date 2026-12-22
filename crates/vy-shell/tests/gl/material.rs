//! ABI 1.9 (SPEC bilaga L.18 and L.19, material): the GPU draws a
//! `MATTER` as the reference does, within SPEC-11.3.3's tolerance: the
//! map's red as the gloss and its blue as a glow in the surface's own
//! colour. ritstil.rs's boxes and ball with an image, on its floor before
//! its wall. Drawn by `motor2::run`.

use vy_dl::{DisplayList, Look, Matter};
use vy_render::{ImageCache, RgbaImage};

use crate::motor2::Case;
use crate::ritstil::{mesh, scene, IDENTITY};

fn png(rgb: [u8; 3]) -> Vec<u8> {
    let mut img = RgbaImage::new(4, 4);
    for px in img.data.chunks_exact_mut(4) {
        px.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
    }
    img.encode_png().unwrap()
}

/// Image 1 the colour, 2 a map that glows half and shines not, 3 one that
/// shines and glows a little.
fn images() -> ImageCache {
    let mut images = ImageCache::from_bytes(vec![
        png([230, 220, 200]),
        png([0, 0, 128]),
        png([255, 0, 40]),
        png([255, 230, 0]),
    ]);
    for id in 1..=4 {
        images.ensure(id);
    }
    for m in crate::ritstil::models() {
        images.models.add(m).unwrap();
    }
    images
}

/// The floor, the wall, a box with image 1 and a ball with image 1, a
/// `LOOK` and `matter`.
fn list(matter: Matter) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(2, IDENTITY, 0.1), 2, 4).unwrap();
    let mut boxed = mesh(
        3,
        [1.0, 0.0, 0.0, -1.6, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.2],
        0.6,
    );
    boxed.image = 1;
    dl.mesh(&boxed, 12, 24).unwrap();
    let mut ball = mesh(
        4,
        [0.7, 0.0, 0.0, 0.8, 0.0, 0.7, 0.7, 0.0, 0.0, 0.0, 0.7, -0.6],
        0.8,
    );
    ball.image = 1;
    dl.mesh(&ball, 24 * 32 * 2, 25 * 33).unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.4,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    dl.matter(&matter).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of MATTER.
pub(crate) fn cases() -> Vec<Case> {
    vec![
        (
            "a glow and no gloss",
            list(Matter {
                image: 1,
                map: 2,
                glow: 3.0,
            }),
            images(),
        ),
        (
            "the gloss and a little glow",
            list(Matter {
                image: 1,
                map: 3,
                glow: 6.0,
            }),
            images(),
        ),
        (
            "metal that shines",
            list(Matter {
                image: 1,
                map: 4,
                glow: 0.0,
            }),
            images(),
        ),
    ]
}
