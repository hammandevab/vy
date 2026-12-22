//! ABI 1.9 (SPEC bilaga L.24 and L.25, skugga långt bort): the GPU draws a
//! `FAR`'s shadow map and reads it where the first does not reach, as the
//! reference does, within SPEC-11.3.3's tolerance. ritstil.rs's floor,
//! wall, boxes and ball, the first map 1.5 round the box on the left, so
//! that the turned box and the ball have their shadows from the second.
//! In plain light, and in linear light with soft shadows. Drawn by
//! [`crate::motor2::run`].

use vy_dl::{DisplayList, Far, Look, Scene, Shade};

use crate::ritstil::{images, mesh, IDENTITY};
use crate::Case;

fn scene() -> Scene {
    Scene {
        shadow_centre: [-1.6, 0.5, 0.2],
        shadow_radius: 1.5,
        shadow_reach: 6.0,
        ..crate::ritstil::scene()
    }
}

/// The floor, the wall, a box, a turned box and a ball, `look` with soft
/// shadows, and the `FAR`.
fn list(look: bool) -> Vec<u8> {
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
            [0.7, 0.0, 0.0, 0.2, 0.0, 0.7, 0.0, 0.7, 0.0, 0.0, 0.7, -0.6],
            0.6,
        ),
        24 * 32 * 2,
        25 * 33,
    )
    .unwrap();
    if look {
        dl.look(&Look {
            exposure: 1.1,
            bloom: 0.4,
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
    dl.far(&Far {
        centre: [0.0, 0.5, 0.5],
        radius: 7.0,
        reach: 20.0,
    })
    .unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of FAR.
pub fn cases() -> Vec<Case> {
    vec![
        ("the far map in plain light", list(false), images()),
        (
            "the far map in linear light, with soft shadows",
            list(true),
            images(),
        ),
    ]
}
