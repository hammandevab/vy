//! ABI 1.9 (SPEC bilaga L.12 and L.13, luft): the GPU draws an `AIR` as
//! the reference does, within SPEC-11.3.3's tolerance: the fog and the
//! haze towards the sun thinned out with height. The scene is
//! `ritstil.rs`'s, boxes and a ball on a floor before a wall, with a thick
//! fog. Drawn by `motor2::run`.

use vy_dl::{Air, DisplayList, Look, Scene};

use crate::motor2::Case;
use crate::ritstil::{images, mesh, IDENTITY};

/// ritstil.rs's scene with a fog that is thick from the eye on, and the
/// sun low ahead.
fn scene() -> Scene {
    Scene {
        fog: [0.85, 0.6, 0.45],
        fog_start: 0.0,
        fog_full: 12.0,
        fog_most: 0.9,
        sun_dir: [0.3, 0.3, 1.0],
        ..crate::ritstil::scene()
    }
}

/// The floor, the wall, a box twice as high and a ball, a `LOOK` and the
/// `AIR`.
fn list(air: Air, haze: f32) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(2, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(
        &mesh(
            3,
            [1.0, 0.0, 0.0, 1.5, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.2],
            0.2,
        ),
        12,
        24,
    )
    .unwrap();
    dl.mesh(
        &mesh(
            4,
            [0.7, 0.0, 0.0, -0.8, 0.0, 0.7, 0.0, 0.7, 0.0, 0.0, 0.7, -0.6],
            0.6,
        ),
        24 * 32 * 2,
        25 * 33,
    )
    .unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.3,
        bloom_from: 1.0,
        haze,
    })
    .unwrap();
    dl.air(&air).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of AIR.
pub(crate) fn cases() -> Vec<Case> {
    let low = list(
        Air {
            base: 0.3,
            falloff: 0.8,
        },
        0.0,
    );
    let hazy = list(
        Air {
            base: 1.0,
            falloff: 2.5,
        },
        2.0,
    );
    vec![
        ("fog low on the floor, thin over the box", low, images()),
        ("haze towards the sun thinned with height", hazy, images()),
    ]
}
