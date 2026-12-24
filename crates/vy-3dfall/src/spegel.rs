//! ABI 1.9 (SPEC bilaga L.22 and L.23, spegling): the GPU draws a
//! `MIRROR`'s image and the water that reads it as the reference does,
//! within SPEC-11.3.3's tolerance. ritstil.rs's floor drawn as water at
//! y = 0 before its wall, with a box, a tall box turned and a ball standing
//! in it, and a box under it that the mirror leaves out. Still water, the
//! waves moving the image, and with a point light and tones. Drawn by
//! `motor2::run`.

use vy_dl::{DisplayList, Light, Look, Mirror, Scene, Toon, Water};

use crate::ritstil::{images, mesh, IDENTITY};
use crate::Case;

fn scene() -> Scene {
    Scene {
        sun_dir: [0.4, 0.6, 0.7],
        ..crate::ritstil::scene()
    }
}

/// The wall, the boxes, the ball and a box under the water, a `LOOK`,
/// `rest`, the `MIRROR` and the floor as `water`.
fn list(water: Water, mirror: Mirror, rest: impl FnOnce(&mut DisplayList)) -> Vec<u8> {
    let (c, s) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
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
            [0.7, 0.0, 0.0, 0.2, 0.0, 0.7, 0.0, 0.5, 0.0, 0.0, 0.7, -0.4],
            0.6,
        ),
        24 * 32 * 2,
        25 * 33,
    )
    .unwrap();
    dl.mesh(
        &mesh(
            3,
            [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.5, 0.0, 0.0, 1.0, -1.5],
            0.2,
        ),
        12,
        24,
    )
    .unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.4,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    rest(&mut dl);
    dl.mirror(&mirror).unwrap();
    dl.water(&water, 2, 4).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of MIRROR.
pub fn cases() -> Vec<Case> {
    let water = Water {
        model: 1,
        matrix: IDENTITY,
        colour: [0.04, 0.1, 0.13],
        time: 1.3,
        waves: [
            [0.3, 1.6, 0.03, 0.9],
            [1.9, 0.7, 0.012, 0.6],
            [-0.8, 2.9, 0.04, 1.3],
            [0.0, 1.0, 0.0, 0.0],
        ],
    };
    let still = Water {
        waves: [[0.0, 1.0, 0.0, 0.0]; 4],
        ..water
    };
    let plane = |ripple| Mirror {
        height: 0.0,
        ripple,
    };
    vec![
        (
            "still water mirrors the boxes, the ball and the wall",
            list(still, plane(0.0), |_| {}),
            images(),
        ),
        (
            "waves move the mirror's image",
            list(water, plane(8.0), |_| {}),
            images(),
        ),
        (
            "with a light and tones",
            list(water, plane(4.0), |dl| {
                dl.light(&Light {
                    at: [0.5, 1.2, -1.2],
                    color: [2.0, 1.4, 0.8],
                    reach: 4.0,
                })
                .unwrap();
                dl.toon(&Toon {
                    bands: 3,
                    soft: 0.08,
                    shadow: [0.55, 0.45, 0.65],
                    flat: 0.6,
                    ink: 0.0,
                    ink_rgb: [0.03, 0.025, 0.04],
                    edge: 0.03,
                    crease: 50.0,
                })
                .unwrap();
            }),
            images(),
        ),
    ]
}
