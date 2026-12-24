//! ABI 1.9 (SPEC bilaga L.14 and L.15, vatten): the GPU draws a `WATER` as
//! the reference does, within SPEC-11.3.3's tolerance: the waves' normal,
//! the mirror of the sky and the sun's glitter, with the shadow of what
//! stands in it. ritstil.rs's floor drawn as water under a box and a ball,
//! the sun low ahead. Drawn by `motor2::run`.

use vy_dl::{DisplayList, Look, Scene, Water};

use crate::ritstil::{images, mesh, IDENTITY};
use crate::Case;

fn scene() -> Scene {
    Scene {
        sun_dir: [0.15, 0.25, 1.0],
        ..crate::ritstil::scene()
    }
}

/// A box and a ball, a `LOOK` and the floor as `water`.
fn list(water: Water) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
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
            4,
            [0.7, 0.0, 0.0, 0.8, 0.0, 0.7, 0.0, 0.5, 0.0, 0.0, 0.7, 0.6],
            0.6,
        ),
        24 * 32 * 2,
        25 * 33,
    )
    .unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.4,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    dl.water(&water, 2, 4).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of WATER.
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
    let calm = Water {
        waves: [[0.0, 1.0, 0.0, 0.0]; 4],
        ..water
    };
    vec![
        ("three waves, the sun's glitter", list(water), images()),
        ("calm water, a mirror of the sky", list(calm), images()),
        (
            "the waves later",
            list(Water { time: 4.2, ..water }),
            images(),
        ),
        // SPEC-L.14.2: as late as a page may say, and turned some thousand
        // times round: nothing a card's own f32 can take the wave from.
        (
            "the waves after eleven days",
            list(Water {
                time: 1_000_000.3,
                waves: [
                    [900.3, 1.6, 0.03, 0.9],
                    [1.9, 0.7, 0.012, 7.6],
                    [-0.8, 2.9, 0.04, -1.3],
                    [0.0, 1.0, 0.0, 0.0],
                ],
                ..water
            }),
            images(),
        ),
    ]
}
