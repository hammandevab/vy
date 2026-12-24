//! ABI 1.9 (SPEC bilaga L.20 and L.21, urklipp): the GPU cuts a `CUT`'s
//! holes as the reference does, within SPEC-11.3.3's tolerance, in the
//! picture, the pass before the layer and the shadow map: a fence of bars
//! standing on ritstil.rs's floor before its wall, and a roof of leaves
//! above it whose shadow falls through its holes. In plain light; in
//! linear light with the shadow in corners, soft shadows and sharp images;
//! and as a drawing with lines, the fence three instances of a `MANY`.
//! Drawn by `motor2::run`.

use vy_dl::{Cut, DisplayList, Look, Many, Shade, Toon};
use vy_render::{ImageCache, Model, RgbaImage};

use crate::ritstil::{mesh, scene, IDENTITY};
use crate::Case;

/// A quad through four corners facing `normal`, the image from its first
/// corner (u 0, v 1) to its third (u 1, v 0), repeated `repeat` times.
fn quad(corners: [[f32; 3]; 4], normal: [f32; 3], repeat: f32) -> Model {
    let r = repeat;
    Model {
        positions: corners.to_vec(),
        normals: vec![normal; 4],
        uvs: vec![[0.0, r], [r, r], [r, 0.0], [0.0, 0.0]],
        colors: vec![[255; 3]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// A 64 x 64 image of `rgb` whose alpha is 255 where `there` says.
fn png(rgb: [u8; 3], there: impl Fn(i32, i32) -> bool) -> Vec<u8> {
    let mut img = RgbaImage::new(64, 64);
    for (i, px) in img.data.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % 64) as i32, (i / 64) as i32);
        let a = if there(x, y) { 255 } else { 0 };
        px.copy_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
    }
    img.encode_png().unwrap()
}

/// Image 1 a lattice of bars crossing at a slant, image 2 round leaves on
/// a grid, each moved a little by its place. Models 1 to 4 ritstil.rs's,
/// 5 the fence standing at z = 0 and 6 the roof 3.2 above the floor.
/// The images laid `times` as many times over the fence and the roof.
fn images(times: f32) -> ImageCache {
    let lattice = png([150, 110, 70], |x, y| {
        (x + y).rem_euclid(21) < 6 || (x - y).rem_euclid(21) < 6
    });
    let leaves = png([80, 140, 60], |x, y| {
        (0..4).any(|i| {
            (0..4).any(|j| {
                let cx = 8 + 16 * i + (i * 7 + j * 3) % 5 - 2;
                let cy = 8 + 16 * j + (i * 3 + j * 5) % 5 - 2;
                (x - cx).pow(2) + (y - cy).pow(2) < 36
            })
        })
    });
    let mut images = ImageCache::from_bytes(vec![lattice, leaves]);
    images.ensure(1);
    images.ensure(2);
    for m in crate::ritstil::models() {
        images.models.add(m).unwrap();
    }
    images
        .models
        .add(quad(
            [
                [-1.5, 0.0, 0.0],
                [1.5, 0.0, 0.0],
                [1.5, 2.4, 0.0],
                [-1.5, 2.4, 0.0],
            ],
            [0.0, 0.0, -1.0],
            2.0 * times,
        ))
        .unwrap();
    images
        .models
        .add(quad(
            [
                [-1.0, 3.2, -2.0],
                [3.0, 3.2, -2.0],
                [3.0, 3.2, 1.0],
                [-1.0, 3.2, 1.0],
            ],
            [0.0, -1.0, 0.0],
            3.0 * times,
        ))
        .unwrap();
    images
}

/// How the layer is drawn: in plain light, in linear light with the
/// shading, or as a drawing with the fence as a `MANY`.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Plain,
    Shaded,
    Drawn,
}

fn list(way: Way) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(2, IDENTITY, 0.1), 2, 4).unwrap();
    let mut fence = mesh(5, IDENTITY, 0.2);
    fence.image = 1;
    if way != Way::Drawn {
        dl.mesh(&fence, 2, 4).unwrap();
    }
    let mut roof = mesh(6, IDENTITY, 0.0);
    roof.image = 2;
    dl.mesh(&roof, 2, 4).unwrap();
    if way != Way::Plain {
        dl.look(&Look {
            exposure: 1.1,
            bloom: 0.3,
            bloom_from: 1.0,
            haze: 0.6,
        })
        .unwrap();
    }
    match way {
        Way::Plain => {}
        Way::Shaded => dl
            .shade(&Shade {
                ao_radius: 0.6,
                ao_strength: 0.8,
                soft: 2,
                sharp: 4,
                shafts: 0.0,
            })
            .unwrap(),
        Way::Drawn => dl
            .toon(&Toon {
                bands: 3,
                soft: 0.08,
                shadow: [0.55, 0.45, 0.65],
                flat: 0.6,
                ink: 1.0,
                ink_rgb: [0.03, 0.025, 0.04],
                edge: 0.03,
                crease: 50.0,
            })
            .unwrap(),
    }
    dl.cut(&Cut {
        image: 1,
        edge: 0.5,
    })
    .unwrap();
    dl.cut(&Cut {
        image: 2,
        edge: 0.4,
    })
    .unwrap();
    if way == Way::Drawn {
        let at = |x: f32, z: f32| [0.6, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z];
        dl.many(
            &Many {
                model: 5,
                image: 1,
                gloss: 0.2,
                flags: 6,
                instances: vec![
                    (at(-1.6, 0.0), [1.0; 3]),
                    (at(0.0, 0.6), [0.9, 1.0, 0.9]),
                    (at(1.6, 0.0), [1.0, 0.9, 0.9]),
                ],
            },
            2,
            4,
        )
        .unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of CUT.
pub fn cases() -> Vec<Case> {
    vec![
        (
            "a fence and leaves in plain light",
            list(Way::Plain),
            images(1.0),
        ),
        (
            "in linear light, with the shadow in corners, soft shadows and sharp images",
            list(Way::Shaded),
            images(1.0),
        ),
        (
            "as a drawing with lines, the fence as many",
            list(Way::Drawn),
            images(1.0),
        ),
        // SPEC-L.21.1: the smaller sizes, each with its own edge.
        (
            "the fence and the leaves seven times finer",
            list(Way::Shaded),
            images(7.0),
        ),
    ]
}
