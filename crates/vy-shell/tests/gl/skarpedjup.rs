//! ABI 1.9 (SPEC bilaga L.8 and L.9, skärpedjup): the GPU draws a `FOCUS`
//! as the reference does, within SPEC-11.3.3's tolerance: the distance
//! from the pass before the layer, the soft part made in the glow's sizes
//! with its weights, blurred and read bilinearly, before the glow. The
//! scene is `ritstil.rs`'s: boxes, one turned, and a ball on a floor before
//! a wall, in linear light. Drawn by `motor2::run`.

use vy_dl::{DisplayList, Focus, Grade, Look, Shade, Toon};

use crate::motor2::Case;
use crate::ritstil::{images, mesh, scene, IDENTITY};

/// The floor, the wall, a box, a box turned 30 degrees and twice as high,
/// and a ball, then a `LOOK`, `rest` and the `FOCUS`.
fn list(focus: Focus, bloom: f32, rest: impl FnOnce(&mut DisplayList)) -> Vec<u8> {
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
            [0.7, 0.0, 0.0, 0.0, 0.0, 0.7, 0.0, 0.7, 0.0, 0.0, 0.7, -0.6],
            0.6,
        ),
        24 * 32 * 2,
        25 * 33,
    )
    .unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    rest(&mut dl);
    dl.focus(&focus).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of FOCUS.
pub(crate) fn cases() -> Vec<Case> {
    // The ball is about 4.4 from the eye, the boxes 5 to 6.5, the wall 8.
    let ball = Focus {
        distance: 4.4,
        sharp: 0.4,
        range: 3.0,
        blur: 1.0,
        size: 3,
    };
    let soft_ball = list(ball, 0.4, |_| {});
    let wall = list(
        Focus {
            distance: 8.0,
            sharp: 0.5,
            range: 2.0,
            blur: 0.8,
            size: 2,
        },
        0.0,
        |_| {},
    );
    let drawn = list(Focus { size: 1, ..ball }, 0.4, |dl| {
        dl.toon(&Toon {
            bands: 3,
            soft: 0.08,
            shadow: [0.55, 0.45, 0.65],
            flat: 0.6,
            ink: 1.5,
            ink_rgb: [0.03, 0.025, 0.04],
            edge: 0.03,
            crease: 50.0,
        })
        .unwrap();
    });
    let graded = list(
        Focus {
            size: 4,
            blur: 0.6,
            ..ball
        },
        0.4,
        |dl| {
            dl.shade(&Shade {
                ao_radius: 0.5,
                ao_strength: 0.8,
                soft: 2,
                sharp: 4,
                shafts: 0.0,
            })
            .unwrap();
            dl.grade(&Grade {
                saturation: 1.1,
                contrast: 1.05,
                warmth: 0.1,
                vignette: 0.2,
                sharpen: 0.3,
            })
            .unwrap();
        },
    );
    vec![
        (
            "sharp at the ball, soft behind, with the glow",
            soft_ball,
            images(),
        ),
        ("sharp at the wall, soft before it", wall, images()),
        ("a drawing with lines, soft in size 1", drawn, images()),
        (
            "size 4 half soft with a SHADE and a GRADE",
            graded,
            images(),
        ),
    ]
}
