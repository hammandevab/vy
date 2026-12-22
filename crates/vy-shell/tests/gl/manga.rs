//! ABI 1.9 (SPEC bilaga L.16 and L.17, många av samma): the GPU draws a
//! `MANY` as the reference does, within SPEC-11.3.3's tolerance: each
//! instance as a `MESH` with its matrix and tint, casting and receiving
//! shadows. ritstil.rs's floor and wall with a row of boxes and a ring of
//! balls. Drawn by `motor2::run`.

use vy_dl::{DisplayList, Look, Many};

use crate::motor2::Case;
use crate::ritstil::{images, mesh, scene, IDENTITY};

/// The floor and the wall, a `LOOK`, then `many`.
fn list(many: &[Many]) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(2, IDENTITY, 0.1), 2, 4).unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.3,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    for m in many {
        let (t, v) = if m.model == 3 {
            (12, 24)
        } else {
            (24 * 32 * 2, 25 * 33)
        };
        dl.many(m, t, v).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of MANY.
pub(crate) fn cases() -> Vec<Case> {
    let boxes = Many {
        model: 3,
        image: 0,
        gloss: 0.2,
        flags: 6,
        instances: (0..7)
            .map(|i| {
                let x = -3.0 + i as f32;
                let s = 0.4 + 0.08 * i as f32;
                (
                    [s, 0.0, 0.0, x, 0.0, s, 0.0, 0.0, 0.0, 0.0, s, 0.5],
                    [1.0, 1.0 - 0.1 * i as f32, 0.6 + 0.1 * i as f32],
                )
            })
            .collect(),
    };
    let balls = Many {
        model: 4,
        image: 0,
        gloss: 0.6,
        flags: 6,
        instances: (0..12)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 12.0;
                let (x, z) = (2.2 * a.cos(), 1.0 + 1.6 * a.sin());
                (
                    [0.25, 0.0, 0.0, x, 0.0, 0.25, 0.0, 0.25, 0.0, 0.0, 0.25, z],
                    [0.6 + 0.4 * a.cos().abs(), 0.8, 1.0],
                )
            })
            .collect(),
    };
    vec![
        (
            "a row of boxes",
            list(std::slice::from_ref(&boxes)),
            images(),
        ),
        (
            "a ring of balls and the boxes",
            list(&[balls, boxes]),
            images(),
        ),
    ]
}
